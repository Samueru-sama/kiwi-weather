//! Meteocons (MIT, see assets/icons/LICENSE-meteocons), embedded at build time.
//! Colour "fill" icons for conditions; monochrome glyphs, drawn white, for card headers.

use gtk::{gdk, glib};
use std::{cell::RefCell, collections::HashMap};

macro_rules! icon_set {
    ($fn:ident, $dir:literal, $($name:literal),* $(,)?) => {
        pub fn $fn(name: &str) -> Option<&'static [u8]> {
            match name {
                $($name => Some(include_bytes!(concat!("../assets/icons/", $dir, $name, ".svg"))),)*
                _ => None,
            }
        }
    };
}

icon_set!(
    bytes, "",
    "clear-day", "clear-night", "mostly-clear-day", "mostly-clear-night", "partly-cloudy-day",
    "partly-cloudy-night", "cloudy", "fog-day", "fog-night", "drizzle", "rain", "sleet", "snow",
    "thunderstorms-rain", "thunderstorms-hail",
);

icon_set!(
    mono_bytes, "mono/",
    "wind", "sunrise", "sunset", "uv-index", "thermometer", "thermometer-warmer", "raindrop",
    "humidity", "barometer", "mist", "moon-new", "moon-waxing-crescent", "moon-first-quarter",
    "moon-waxing-gibbous", "moon-full", "moon-waning-gibbous", "moon-last-quarter",
    "moon-waning-crescent",
);

thread_local! {
    static CACHE: RefCell<HashMap<String, gdk::Texture>> = RefCell::default();
    static MONO_CACHE: RefCell<HashMap<String, gdk::Texture>> = RefCell::default();
}

/// Colour condition icon, decoded once.
pub fn texture(name: &str) -> gdk::Texture {
    CACHE.with_borrow_mut(|c| {
        c.entry(name.to_owned())
            .or_insert_with(|| svg_texture(bytes(name).expect("unknown icon")))
            .clone()
    })
}

/// White monochrome glyph, decoded once.
pub fn mono(name: &str) -> gdk::Texture {
    MONO_CACHE.with_borrow_mut(|c| {
        c.entry(name.to_owned())
            .or_insert_with(|| {
                let svg = std::str::from_utf8(mono_bytes(name).expect("unknown glyph")).expect("utf-8 svg");
                svg_texture(svg.replace("currentColor", "#FFFFFF").as_bytes())
            })
            .clone()
    })
}

fn svg_texture(svg: &[u8]) -> gdk::Texture {
    gdk::Texture::from_bytes(&glib::Bytes::from(svg)).expect("bad svg")
}
