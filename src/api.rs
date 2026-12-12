use serde::{Deserialize, Serialize};
use std::time::Duration;

const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const GEOCODING_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const ARCHIVE_URL: &str = "https://archive-api.open-meteo.com/v1/archive";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub admin1: Option<String>,
    /// "My Location", which may stand where a saved city is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub here: bool,
}

impl Place {
    pub fn subtitle(&self) -> String {
        [self.admin1.as_deref(), self.country.as_deref()]
            .into_iter()
            .flatten()
            .filter(|s| *s != self.name)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug, Deserialize)]
pub struct Forecast {
    pub latitude: f64,
    pub longitude: f64,
    pub utc_offset_seconds: i32,
    pub current: Current,
    pub hourly: Hourly,
    pub daily: Daily,
}

#[derive(Debug, Deserialize)]
pub struct Current {
    /// Local time at the location, "YYYY-MM-DDTHH:MM".
    pub time: String,
    pub temperature_2m: f64,
    pub apparent_temperature: f64,
    pub relative_humidity_2m: f64,
    pub dew_point_2m: f64,
    pub is_day: u8,
    pub weather_code: u8,
    pub wind_speed_10m: f64,
    pub wind_direction_10m: f64,
    pub wind_gusts_10m: f64,
    pub pressure_msl: f64,
    pub uv_index: Option<f64>,
    pub visibility: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct Hourly {
    pub time: Vec<String>,
    pub temperature_2m: Vec<f64>,
    pub weather_code: Vec<u8>,
    pub precipitation_probability: Vec<Option<u8>>,
    pub is_day: Vec<u8>,
    pub wind_speed_10m: Vec<Option<f64>>,
    pub wind_direction_10m: Vec<Option<f64>>,
    pub uv_index: Vec<Option<f64>>,
    pub pressure_msl: Vec<Option<f64>>,
    pub apparent_temperature: Vec<Option<f64>>,
    pub relative_humidity_2m: Vec<Option<f64>>,
    pub dew_point_2m: Vec<Option<f64>>,
    /// Metres.
    pub visibility: Vec<Option<f64>>,
    pub wind_gusts_10m: Vec<Option<f64>>,
    /// Millimetres in the hour.
    pub precipitation: Vec<Option<f64>>,
}

#[derive(Debug, Deserialize)]
pub struct Daily {
    pub time: Vec<String>,
    pub weather_code: Vec<u8>,
    pub temperature_2m_max: Vec<f64>,
    pub temperature_2m_min: Vec<f64>,
    pub precipitation_probability_max: Vec<Option<u8>>,
    pub precipitation_sum: Vec<Option<f64>>,
    pub sunrise: Vec<String>,
    pub sunset: Vec<String>,
    /// Centimetres.
    pub snowfall_sum: Vec<Option<f64>>,
    pub moonrise: Vec<Option<String>>,
    pub moonset: Vec<Option<String>>,
    /// Position in the lunar cycle: 0 new, 0.5 full.
    pub moon_phase: Vec<Option<f64>>,
}

impl Forecast {
    /// Parse a forecast response. Every load path goes through here or `drop_past_days`.
    pub fn from_json(text: &str) -> Result<Forecast, serde_json::Error> {
        let mut f: Forecast = serde_json::from_str(text)?;
        f.drop_past_days();
        Ok(f)
    }

    /// The request asks for yesterday too (`past_days`), for the detail popovers' hourly data.
    /// Daily rows before today are dropped so daily index 0 is always today.
    pub fn drop_past_days(&mut self) {
        let today = self.current.time.get(..10).unwrap_or_default().to_string();
        let d = &mut self.daily;
        let n = d.time.iter().take_while(|t| t.as_str() < today.as_str()).count();
        macro_rules! drop_rows {
            ($($field:ident),*) => { $( d.$field.drain(..n.min(d.$field.len())); )* };
        }
        drop_rows!(
            time, weather_code, temperature_2m_max, temperature_2m_min, precipitation_probability_max,
            precipitation_sum, sunrise, sunset, snowfall_sum, moonrise, moonset, moon_phase
        );
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Archive {
    pub daily: ArchiveDaily,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ArchiveDaily {
    pub time: Vec<String>,
    pub temperature_2m_max: Vec<Option<f64>>,
    #[serde(default)]
    pub temperature_2m_min: Vec<Option<f64>>,
    #[serde(default)]
    pub precipitation_sum: Vec<Option<f64>>,
}

#[derive(Deserialize)]
struct GeoResponse {
    #[serde(default)]
    results: Vec<Place>,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into()
}

pub fn forecast(p: &Place) -> Result<Forecast, ureq::Error> {
    agent()
        .get(FORECAST_URL)
        .query("latitude", p.latitude.to_string())
        .query("longitude", p.longitude.to_string())
        .query(
            "current",
            "temperature_2m,apparent_temperature,relative_humidity_2m,dew_point_2m,is_day,\
             weather_code,wind_speed_10m,wind_direction_10m,wind_gusts_10m,pressure_msl,\
             uv_index,visibility",
        )
        .query(
            "hourly",
            "temperature_2m,weather_code,precipitation_probability,is_day,wind_speed_10m,\
             wind_direction_10m,uv_index,pressure_msl,apparent_temperature,relative_humidity_2m,\
             dew_point_2m,visibility,wind_gusts_10m,precipitation",
        )
        .query(
            "daily",
            "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,\
             precipitation_sum,sunrise,sunset,snowfall_sum,moonrise,moonset,moon_phase",
        )
        .query("timezone", "auto")
        .query("forecast_days", "10")
        .query("past_days", "1")
        .call()?
        .body_mut()
        .read_json()
        .map(|mut f: Forecast| {
            f.drop_past_days();
            f
        })
}

/// Daily highs, lows and precipitation for whole years `from..=to`, from the historical archive.
pub fn history(p: &Place, from: i32, to: i32) -> Result<Archive, ureq::Error> {
    agent()
        .get(ARCHIVE_URL)
        .query("latitude", p.latitude.to_string())
        .query("longitude", p.longitude.to_string())
        .query("start_date", format!("{from}-01-01"))
        .query("end_date", format!("{to}-12-31"))
        .query("daily", "temperature_2m_max,temperature_2m_min,precipitation_sum")
        .query("timezone", "auto")
        .call()?
        .body_mut()
        .read_json()
}

pub fn search(name: &str) -> Result<Vec<Place>, ureq::Error> {
    let r: GeoResponse = agent()
        .get(GEOCODING_URL)
        .query("name", name)
        .query("count", "8")
        .query("format", "json")
        .call()?
        .body_mut()
        .read_json()?;
    Ok(r.results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_day_is_dropped_by_date() {
        let f = Forecast::from_json(include_str!("../tests/fixtures/forecast.json")).unwrap();
        assert_eq!(f.daily.time[0], f.current.time[..10]);
        assert_eq!(f.daily.time.len(), 10);
        assert!(f.daily.moon_phase.len() == 10 && f.daily.sunrise.len() == 10);
        assert!(f.hourly.time[0] < f.current.time, "yesterday's hours stay");
        // A response without a past day loads unchanged.
        let again = Forecast::from_json(&serde_json::to_string(&strip_to_today(&f)).unwrap()).unwrap();
        assert_eq!(again.daily.time.len(), 10);
    }

    fn strip_to_today(f: &Forecast) -> serde_json::Value {
        let mut v: serde_json::Value = serde_json::from_str(include_str!("../tests/fixtures/forecast.json")).unwrap();
        for (_, arr) in v["daily"].as_object_mut().unwrap() {
            arr.as_array_mut().unwrap().remove(0);
        }
        assert_eq!(v["daily"]["time"][0], f.daily.time[0]);
        v
    }

    #[test]
    fn parses_geocoding() {
        let r: GeoResponse = serde_json::from_str(include_str!("../tests/fixtures/geocoding.json")).unwrap();
        assert_eq!(r.results[0].name, "Riga");
        assert_eq!(r.results[0].subtitle(), "Latvia");
        let empty: GeoResponse = serde_json::from_str(r#"{"generationtime_ms":0.1}"#).unwrap();
        assert!(empty.results.is_empty());
    }
}
