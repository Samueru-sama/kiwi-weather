//! Pure mapping from forecast data to what the UI shows.

use crate::api::Forecast;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sky {
    Clear,
    MostlyClear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Sleet,
    Snow,
    Storm,
    Hail,
}

/// Every WMO code Open-Meteo documents.
#[cfg(test)]
pub const WMO_CODES: [u8; 28] = [
    0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82, 85, 86,
    95, 96, 99,
];

impl Sky {
    pub fn from_wmo(code: u8) -> Sky {
        match code {
            0 => Sky::Clear,
            1 => Sky::MostlyClear,
            2 => Sky::PartlyCloudy,
            45 | 48 => Sky::Fog,
            51 | 53 | 55 => Sky::Drizzle,
            56 | 57 | 66 | 67 => Sky::Sleet,
            61 | 63 | 65 | 80 | 81 | 82 => Sky::Rain,
            71 | 73 | 75 | 77 | 85 | 86 => Sky::Snow,
            95 => Sky::Storm,
            96 | 99 => Sky::Hail,
            _ => Sky::Cloudy,
        }
    }

    pub fn icon(self, day: bool) -> &'static str {
        match (self, day) {
            (Sky::Clear, true) => "clear-day",
            (Sky::Clear, false) => "clear-night",
            (Sky::MostlyClear, true) => "mostly-clear-day",
            (Sky::MostlyClear, false) => "mostly-clear-night",
            (Sky::PartlyCloudy, true) => "partly-cloudy-day",
            (Sky::PartlyCloudy, false) => "partly-cloudy-night",
            (Sky::Cloudy, _) => "cloudy",
            (Sky::Fog, true) => "fog-day",
            (Sky::Fog, false) => "fog-night",
            (Sky::Drizzle, _) => "drizzle",
            (Sky::Rain, _) => "rain",
            (Sky::Sleet, _) => "sleet",
            (Sky::Snow, _) => "snow",
            (Sky::Storm, _) => "thunderstorms-rain",
            (Sky::Hail, _) => "thunderstorms-hail",
        }
    }

    /// CSS class for the window background gradient.
    pub fn css_class(self, day: bool) -> &'static str {
        match (self, day) {
            (Sky::Storm | Sky::Hail, _) => "sky-storm",
            (Sky::Clear | Sky::MostlyClear, true) => "sky-clear-day",
            (Sky::Clear | Sky::MostlyClear, false) => "sky-clear-night",
            (Sky::PartlyCloudy, true) => "sky-partly-day",
            (Sky::Cloudy, true) => "sky-cloudy-day",
            (Sky::Fog, true) => "sky-fog-day",
            (Sky::PartlyCloudy | Sky::Cloudy | Sky::Fog, false) => "sky-cloudy-night",
            (Sky::Drizzle | Sky::Rain | Sky::Sleet, true) => "sky-rain-day",
            (Sky::Drizzle | Sky::Rain | Sky::Sleet, false) => "sky-rain-night",
            (Sky::Snow, true) => "sky-snow-day",
            (Sky::Snow, false) => "sky-snow-night",
        }
    }

    #[cfg(test)]
    pub fn is_wet(self) -> bool {
        !matches!(self, Sky::Clear | Sky::MostlyClear | Sky::PartlyCloudy | Sky::Cloudy | Sky::Fog)
    }
}

pub const ALL_CSS_CLASSES: [&str; 11] = [
    "sky-clear-day",
    "sky-clear-night",
    "sky-partly-day",
    "sky-cloudy-day",
    "sky-fog-day",
    "sky-cloudy-night",
    "sky-rain-day",
    "sky-rain-night",
    "sky-snow-day",
    "sky-snow-night",
    "sky-storm",
];

pub fn description(code: u8) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mostly Clear",
        2 => "Partly Cloudy",
        3 => "Cloudy",
        45 => "Fog",
        48 => "Freezing Fog",
        51 => "Light Drizzle",
        53 => "Drizzle",
        55 => "Heavy Drizzle",
        56 | 57 => "Freezing Drizzle",
        61 => "Light Rain",
        63 => "Rain",
        65 => "Heavy Rain",
        66 | 67 => "Freezing Rain",
        71 => "Light Snow",
        73 => "Snow",
        75 => "Heavy Snow",
        77 => "Snow Grains",
        80 => "Light Showers",
        81 => "Showers",
        82 => "Heavy Showers",
        85 => "Snow Showers",
        86 => "Heavy Snow Showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with Hail",
        _ => "Unknown",
    }
}

/// Rounded temperature (given in °C) with a degree sign in the chosen unit, never "-0°".
pub fn deg(t: f64) -> String {
    format!("{}°", crate::units::temp(t).round() as i64)
}

/// Index of the current hour in the hourly arrays.
pub fn hourly_start(f: &Forecast) -> usize {
    let hour = &f.current.time[..13];
    f.hourly.time.iter().position(|t| t.starts_with(hour)).unwrap_or(0)
}

/// Position of `t` on a range bar spanning `min..max`, 0.0 to 1.0.
pub fn frac(t: f64, min: f64, max: f64) -> f64 {
    if max > min { ((t - min) / (max - min)).clamp(0.0, 1.0) } else { 0.5 }
}

pub fn uv_level(uv: f64) -> &'static str {
    match uv.round() as i64 {
        ..=2 => "Low",
        3..=5 => "Moderate",
        6..=7 => "High",
        8..=10 => "Very High",
        _ => "Extreme",
    }
}

/// 16-point compass name for a bearing, as macOS shows it.
pub fn compass(deg: f64) -> &'static str {
    const DIRS: [&str; 16] = [
        "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW",
    ];
    DIRS[((deg.rem_euclid(360.0) + 11.25) / 22.5) as usize % 16]
}

pub fn feels_like_text(actual: f64, feels: f64) -> &'static str {
    match feels - actual {
        d if d <= -2.0 => "Wind is making it feel colder.",
        d if d >= 2.0 => "Humidity is making it feel warmer.",
        _ => "Similar to the actual temperature.",
    }
}

pub fn visibility_text(meters: f64) -> &'static str {
    match meters {
        m if m >= 10_000.0 => "Perfectly clear view.",
        m if m >= 5_000.0 => "Light haze is reducing visibility.",
        m if m >= 1_000.0 => "Haze is affecting visibility.",
        _ => "Fog is limiting visibility.",
    }
}

/// Map a temperature to a range-bar colour, as RGB 0.0 to 1.0.
pub fn temp_color(t: f64) -> (f64, f64, f64) {
    const STOPS: [(f64, (f64, f64, f64)); 6] = [
        (-15.0, (0.36, 0.55, 1.00)),
        (0.0, (0.40, 0.80, 0.96)),
        (10.0, (0.55, 0.86, 0.47)),
        (20.0, (0.97, 0.82, 0.27)),
        (30.0, (0.97, 0.58, 0.24)),
        (40.0, (0.93, 0.32, 0.31)),
    ];
    let t = t.clamp(STOPS[0].0, STOPS[5].0);
    let i = STOPS.iter().rposition(|s| s.0 <= t).unwrap().min(4);
    let ((t0, a), (t1, b)) = (STOPS[i], STOPS[i + 1]);
    let k = (t - t0) / (t1 - t0);
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Forecast {
        Forecast::from_json(include_str!("../tests/fixtures/forecast.json")).unwrap()
    }

    #[test]
    fn every_code_has_assets_and_text() {
        for code in WMO_CODES {
            assert_ne!(description(code), "Unknown", "code {code}");
            for day in [true, false] {
                let sky = Sky::from_wmo(code);
                assert!(crate::icons::bytes(sky.icon(day)).is_some(), "icon for {code}");
                assert!(ALL_CSS_CLASSES.contains(&sky.css_class(day)), "css for {code}");
            }
        }
    }

    #[test]
    fn hourly_starts_at_current_hour() {
        let f = fixture();
        let i = hourly_start(&f);
        assert_eq!(&f.hourly.time[i][..13], &f.current.time[..13]);
    }

    #[test]
    fn helpers() {
        assert_eq!(deg(-0.4), "0°");
        assert_eq!(deg(-2.6), "-3°");
        assert_eq!(frac(5.0, 0.0, 10.0), 0.5);
        assert_eq!(frac(-5.0, 0.0, 10.0), 0.0);
        assert_eq!(frac(3.0, 3.0, 3.0), 0.5);
        assert_eq!(compass(124.0), "SE");
        assert_eq!(compass(111.0), "ESE");
        assert_eq!(compass(123.0), "ESE");
        assert_eq!(compass(350.0), "N");
        assert_eq!(compass(-10.0), "N");
        assert_eq!(uv_level(0.4), "Low");
        assert_eq!(uv_level(6.0), "High");
        let c = temp_color(-50.0);
        assert_eq!(c, (0.36, 0.55, 1.00));
        let c = temp_color(99.0);
        assert_eq!(c, (0.93, 0.32, 0.31));
    }
}
