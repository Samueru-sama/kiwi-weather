//! The GNOME Shell feed, published on D-Bus the way GNOME Weather feeds GNOME Shell. The user's
//! Kiwi extension (kiwi@kemma) draws from it: the top bar button and the date menu section, each
//! only when the app's settings ask for it.

use crate::api::Forecast;
use crate::settings::Settings;
use crate::sky::{self, Sky};
use crate::units;
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub const IFACE: &str = "com.github.KiwiWeather.ShellIntegration";
const XML: &str = r#"<node><interface name="com.github.KiwiWeather.ShellIntegration"><property name="Forecast" type="s" access="read"/></interface></node>"#;
const HOURS: usize = 5;
const KIWI_UUID: &str = "kiwi@kemma";
/// GNOME Shell's `ExtensionState.ACTIVE`.
const ACTIVE: f64 = 1.0;

/// Whether GNOME Shell is running the Kiwi extension.
pub fn kiwi_active() -> bool {
    let Ok(conn) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    conn.call_sync(
        Some("org.gnome.Shell"),
        "/org/gnome/Shell",
        "org.gnome.Shell.Extensions",
        "GetExtensionInfo",
        Some(&(KIWI_UUID,).to_variant()),
        Some(glib::VariantTy::new("(a{sv})").unwrap()),
        gio::DBusCallFlags::NO_AUTO_START,
        1000,
        gio::Cancellable::NONE,
    )
    .ok()
    .and_then(|v| glib::VariantDict::new(Some(&v.child_value(0))).lookup::<f64>("state").ok().flatten())
        == Some(ACTIVE)
}

/// Call `changed` when GNOME Shell turns the Kiwi extension on or off.
pub fn watch_kiwi(changed: impl Fn() + 'static) -> Option<gio::SignalSubscription> {
    let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    Some(conn.subscribe_to_signal(
        Some("org.gnome.Shell"),
        Some("org.gnome.Shell.Extensions"),
        Some("ExtensionStateChanged"),
        Some("/org/gnome/Shell"),
        Some(KIWI_UUID),
        gio::DBusSignalFlags::NONE,
        move |_| changed(),
    ))
}

pub struct Integration {
    conn: gio::DBusConnection,
    path: String,
    json: Rc<RefCell<String>>,
}

/// Export on the app's own object, whose bus name is the app ID.
pub fn export(app: &adw::Application) -> Option<Integration> {
    let conn = app.dbus_connection()?;
    let path = app.dbus_object_path()?.to_string();
    let info = gio::DBusNodeInfo::for_xml(XML).ok()?.lookup_interface(IFACE)?;
    let json = Rc::new(RefCell::new(String::new()));
    let reply = json.clone();
    conn.register_object(&path, &info)
        .property(move |_, _, _, _, _| reply.borrow().to_variant())
        .build()
        .map_err(|e| eprintln!("date menu feed: {e}"))
        .ok()?;
    Some(Integration { conn, path, json })
}

impl Integration {
    /// Publish `json`, or nothing when empty, and tell listeners if it changed.
    pub fn set(&self, json: String) {
        if *self.json.borrow() == json {
            return;
        }
        *self.json.borrow_mut() = json.clone();
        let changed = HashMap::from([("Forecast".to_string(), json.to_variant())]);
        let args = glib::Variant::tuple_from_iter([IFACE.to_variant(), changed.to_variant(), Vec::<String>::new().to_variant()]);
        if let Err(e) = self.conn.emit_signal(None, &self.path, "org.freedesktop.DBus.Properties", "PropertiesChanged", Some(&args)) {
            eprintln!("date menu feed: {e}");
        }
    }
}

/// What the Kiwi extension shows: the flags from the settings, the current weather for the top
/// bar, and the next five hours in the chosen metric for the date menu.
pub fn forecast_json(place: &str, f: &Forecast, s: &Settings) -> String {
    let metric = s.calendar_metric.as_str();
    let c = &f.current;
    let h = &f.hourly;
    let first = sky::hourly_start(f) + 1;
    let hours: Vec<serde_json::Value> = (first..(first + HOURS).min(h.time.len()))
        .map(|i| {
            let value = match metric {
                "precipitation" => format!("{}%", h.precipitation_probability[i].unwrap_or(0)),
                "wind" => (units::speed(h.wind_speed_10m[i].unwrap_or(0.0)).round() as i64).to_string(),
                _ => sky::deg(h.temperature_2m[i]),
            };
            serde_json::json!({
                "hour": h.time[i][11..13].parse::<u32>().unwrap_or(0),
                "icon": crate::tray::symbolic(Sky::from_wmo(h.weather_code[i]).icon(h.is_day[i] == 1)),
                "value": value,
            })
        })
        .collect();
    // The unit goes in the title, so five values fit across the menu.
    let title = match metric {
        "precipitation" => "Precipitation".to_string(),
        "wind" => format!("Wind ({})", units::speed_unit()),
        _ => "Temperature".to_string(),
    };
    serde_json::json!({
        "top_bar": s.top_bar,
        "date_menu": s.date_menu,
        "current": {
            "icon": crate::tray::symbolic(Sky::from_wmo(c.weather_code).icon(c.is_day == 1)),
            "temperature": sky::deg(c.temperature_2m),
        },
        "place": place,
        "title": title,
        "hours": hours,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(metric: &str) -> serde_json::Value {
        let f = Forecast::from_json(include_str!("../tests/fixtures/forecast.json")).unwrap();
        let s = Settings { top_bar: true, calendar_metric: metric.into(), ..Settings::default() };
        serde_json::from_str(&forecast_json("Riga", &f, &s)).unwrap()
    }

    #[test]
    fn next_five_hours_after_the_current_one() {
        let f = Forecast::from_json(include_str!("../tests/fixtures/forecast.json")).unwrap();
        let now: u32 = f.current.time[11..13].parse().unwrap();
        let v = feed("temperature");
        let hours = v["hours"].as_array().unwrap();
        assert_eq!(hours.len(), 5);
        assert_eq!(hours[0]["hour"], (now + 1) % 24);
        assert!(hours[0]["value"].as_str().unwrap().ends_with('°'));
        assert!(hours[0]["icon"].as_str().unwrap().starts_with("weather-"));
        assert_eq!(v["place"], "Riga");
        assert_eq!(v["title"], "Temperature");
        assert_eq!((v["top_bar"].as_bool(), v["date_menu"].as_bool()), (Some(true), Some(false)));
        assert!(v["current"]["temperature"].as_str().unwrap().ends_with('°'));
    }

    #[test]
    fn precipitation_and_wind_values() {
        assert!(feed("precipitation")["hours"][0]["value"].as_str().unwrap().ends_with('%'));
        let wind = feed("wind");
        assert_eq!(wind["title"], "Wind (km/h)");
        assert!(wind["hours"][0]["value"].as_str().unwrap().parse::<i64>().is_ok());
    }
}
