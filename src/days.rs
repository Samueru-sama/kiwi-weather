//! Per-day figures from hourly data, for the detail popovers. Pure; no GTK.

use crate::api::Forecast;
use crate::details::{hours, pressure_trend, Trend};
use crate::sky::{self, compass, deg, uv_level};
use crate::units;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Metric {
    Conditions,
    Wind,
    Uv,
    Precipitation,
    Visibility,
    Humidity,
    Pressure,
    /// These three have their own popover layouts in `detail.rs`.
    Sun,
    Moon,
    Averages,
}

impl Metric {
    pub fn title(self) -> &'static str {
        match self {
            Metric::Conditions => "Conditions",
            Metric::Wind => "Wind",
            Metric::Uv => "UV Index",
            Metric::Precipitation => "Precipitation",
            Metric::Visibility => "Visibility",
            Metric::Humidity => "Humidity",
            Metric::Pressure => "Pressure",
            Metric::Sun => "Sun",
            Metric::Moon => "Moon",
            Metric::Averages => "Averages",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Metric::Conditions => "thermometer",
            Metric::Wind => "wind",
            Metric::Uv => "uv-index",
            Metric::Precipitation => "raindrop",
            Metric::Visibility => "mist",
            Metric::Humidity => "humidity",
            Metric::Pressure => "barometer",
            Metric::Sun => "sunrise",
            Metric::Moon => "moon-full",
            Metric::Averages => "thermometer-warmer",
        }
    }
}

/// One hourly column of the forecast.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Col {
    Temp,
    Feels,
    Chance,
    Wind,
    Gusts,
    Direction,
    Uv,
    Precip,
    /// Kilometres.
    Visibility,
    Humidity,
    DewPoint,
    Pressure,
}

pub fn column(f: &Forecast, col: Col) -> Vec<Option<f64>> {
    let h = &f.hourly;
    match col {
        Col::Temp => h.temperature_2m.iter().map(|&v| Some(v)).collect(),
        Col::Feels => h.apparent_temperature.clone(),
        Col::Chance => h.precipitation_probability.iter().map(|v| v.map(f64::from)).collect(),
        Col::Wind => h.wind_speed_10m.clone(),
        Col::Gusts => h.wind_gusts_10m.clone(),
        Col::Direction => h.wind_direction_10m.clone(),
        Col::Uv => h.uv_index.clone(),
        Col::Precip => h.precipitation.clone(),
        Col::Visibility => h.visibility.iter().map(|v| v.map(|m| m / 1000.0)).collect(),
        Col::Humidity => h.relative_humidity_2m.clone(),
        Col::DewPoint => h.dew_point_2m.clone(),
        Col::Pressure => h.pressure_msl.clone(),
    }
}

pub fn today(f: &Forecast) -> &str {
    &f.current.time[..10]
}

/// Dates with hourly data, in order ("YYYY-MM-DD"); yesterday comes first when loaded.
pub fn dates(f: &Forecast) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for t in &f.hourly.time {
        let d = &t[..10];
        if out.last().map(String::as_str) != Some(d) {
            out.push(d.to_string());
        }
    }
    out
}

/// (hour of day, value) for one column on one date, placed by the parsed hour.
pub fn day_points(f: &Forecast, date: &str, col: Col) -> Vec<(f64, Option<f64>)> {
    let values = column(f, col);
    f.hourly
        .time
        .iter()
        .zip(values)
        .filter(|(t, _)| t.starts_with(date))
        .filter_map(|(t, v)| Some((hours(date, t)?, v)))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub min: f64,
    pub max: f64,
    pub avg: f64,
    pub sum: f64,
}

pub fn stats(points: &[(f64, Option<f64>)]) -> Option<Stats> {
    let vals: Vec<f64> = points.iter().filter_map(|p| p.1).collect();
    if vals.is_empty() {
        return None;
    }
    let sum: f64 = vals.iter().sum();
    Some(Stats {
        min: vals.iter().copied().fold(f64::INFINITY, f64::min),
        max: vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        avg: sum / vals.len() as f64,
        sum,
    })
}

pub fn day_stats(f: &Forecast, date: &str, col: Col) -> Option<Stats> {
    stats(&day_points(f, date, col))
}

/// Value range of a column over every loaded day, so charts keep one scale while paging.
pub fn range(f: &Forecast, col: Col) -> Option<(f64, f64)> {
    let vals: Vec<f64> = column(f, col).into_iter().flatten().collect();
    if vals.is_empty() {
        return None;
    }
    Some((vals.iter().copied().fold(f64::INFINITY, f64::min), vals.iter().copied().fold(f64::NEG_INFINITY, f64::max)))
}

/// The date before `date` among the loaded dates, if any.
pub fn previous(f: &Forecast, date: &str) -> Option<String> {
    let all = dates(f);
    let i = all.iter().position(|d| d == date)?;
    i.checked_sub(1).map(|j| all[j].clone())
}

enum Tense {
    Past,
    Present,
    Future,
}

fn tense(f: &Forecast, date: &str) -> Tense {
    match date.cmp(today(f)) {
        std::cmp::Ordering::Less => Tense::Past,
        std::cmp::Ordering::Equal => Tense::Present,
        std::cmp::Ordering::Greater => Tense::Future,
    }
}

/// "Today", "Yesterday", "Tomorrow" or "On Monday".
pub fn day_word(f: &Forecast, date: &str) -> String {
    let all = dates(f);
    let (i, t) = (all.iter().position(|d| d == date), all.iter().position(|d| d == today(f)));
    match (i, t) {
        (Some(i), Some(t)) if i == t => "Today".into(),
        (Some(i), Some(t)) if i + 1 == t => "Yesterday".into(),
        (Some(i), Some(t)) if i == t + 1 => "Tomorrow".into(),
        _ => format!("On {}", weekday(date)),
    }
}

/// English weekday name for "YYYY-MM-DD".
pub fn weekday(date: &str) -> &'static str {
    const NAMES: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let p = |r: std::ops::Range<usize>| date.get(r).and_then(|s| s.parse::<i64>().ok()).unwrap_or(1);
    let (y, m, d) = (p(0..4), p(5..7), p(8..10));
    // Sakamoto's method; 0 = Sunday.
    const T: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    let dow = (y + y / 4 - y / 100 + y / 400 + T[(m.clamp(1, 12) - 1) as usize] + d).rem_euclid(7);
    NAMES[((dow + 6) % 7) as usize]
}

fn verb(t: &Tense) -> &'static str {
    match t {
        Tense::Past => "were",
        Tense::Present => "are",
        Tense::Future => "will be",
    }
}

fn verb_one(t: &Tense) -> &'static str {
    match t {
        Tense::Past => "was",
        Tense::Present => "is",
        Tense::Future => "will be",
    }
}

fn r(v: f64) -> i64 {
    v.round() as i64
}

/// Words for visibility in kilometres.
pub fn visibility_word(km: f64) -> &'static str {
    match km {
        k if k >= 10.0 => "perfectly clear",
        k if k >= 5.0 => "slightly hazy",
        k if k >= 1.0 => "hazy",
        _ => "foggy",
    }
}

/// Large value and the line under it, for the popover header.
pub fn headline(f: &Forecast, metric: Metric, date: &str, feels: bool) -> (String, String) {
    let c = &f.current;
    let now = date == today(f);
    let no_data = || ("--".to_string(), "No data".to_string());
    match metric {
        Metric::Sun | Metric::Moon | Metric::Averages => (String::new(), String::new()),
        Metric::Conditions if now && feels => (deg(c.apparent_temperature), format!("Actual: {}", deg(c.temperature_2m))),
        Metric::Conditions if now => {
            (deg(c.temperature_2m), format!("H:{}  L:{}", deg(f.daily.temperature_2m_max[0]), deg(f.daily.temperature_2m_min[0])))
        }
        Metric::Conditions => match day_stats(f, date, if feels { Col::Feels } else { Col::Temp }) {
            Some(s) => (
                format!("{} {}", deg(s.max), deg(s.min)),
                if feels { format!("Feels like, {}", units::temp_unit()) } else { units::temp_name().into() },
            ),
            None => no_data(),
        },
        Metric::Wind if now => (
            format!("{} {}", units::speed_text(c.wind_speed_10m), compass(c.wind_direction_10m)),
            format!("Gusts: {}", units::speed_text(c.wind_gusts_10m)),
        ),
        Metric::Wind => match (day_stats(f, date, Col::Wind), day_stats(f, date, Col::Gusts)) {
            (Some(w), g) => (
                format!("{}–{}", r(units::speed(w.min)), units::speed_text(w.max)),
                g.map_or(String::new(), |g| format!("Gusts up to {}", units::speed_text(g.max))),
            ),
            _ => no_data(),
        },
        Metric::Uv => {
            let v = if now { c.uv_index } else { day_stats(f, date, Col::Uv).map(|s| s.max) };
            match v {
                Some(v) => (format!("{} {}", r(v), uv_level(v)), "World Health Organization UVI".into()),
                None => no_data(),
            }
        }
        Metric::Precipitation => match day_stats(f, date, Col::Precip) {
            Some(s) => (mm(s.sum), "Total for the day".into()),
            None => no_data(),
        },
        Metric::Visibility => {
            let v = if now { c.visibility.map(|m| m / 1000.0) } else { day_stats(f, date, Col::Visibility).map(|s| s.min) };
            match v {
                Some(km) => (km_text(km), capitalise(visibility_word(km))),
                None => no_data(),
            }
        }
        Metric::Humidity if now => (format!("{}%", r(c.relative_humidity_2m)), format!("Dew point: {}", deg(c.dew_point_2m))),
        Metric::Humidity => match (day_stats(f, date, Col::Humidity), day_stats(f, date, Col::DewPoint)) {
            (Some(h), d) => (format!("{}%", r(h.avg)), d.map_or("Average".into(), |d| format!("Average; dew point {} to {}", deg(d.min), deg(d.max)))),
            _ => no_data(),
        },
        Metric::Pressure if now => {
            let trend = match pressure_trend(f, sky::hourly_start(f)) {
                Trend::Rising => "Rising",
                Trend::Falling => "Falling",
                Trend::Steady => "Steady",
            };
            (units::pressure_text(c.pressure_msl), trend.into())
        }
        Metric::Pressure => match day_stats(f, date, Col::Pressure) {
            Some(s) => (units::pressure_text(s.avg), "Average".into()),
            None => no_data(),
        },
    }
}

/// Precipitation given in mm, shown in the chosen unit.
pub fn mm(v: f64) -> String {
    units::precip_text(v)
}

/// Distance given in km, shown in the chosen unit.
pub fn km_text(km: f64) -> String {
    units::distance_text(km)
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |first| first.to_uppercase().collect::<String>() + c.as_str())
}

/// The "Daily Summary" paragraph. Empty when the popover has none.
pub fn summary(f: &Forecast, metric: Metric, date: &str) -> String {
    let t = tense(f, date);
    let day = day_word(f, date);
    let c = &f.current;
    match metric {
        Metric::Conditions | Metric::Sun | Metric::Moon | Metric::Averages => String::new(),
        Metric::Wind => match (day_stats(f, date, Col::Wind), day_stats(f, date, Col::Gusts)) {
            (Some(w), g) => {
                let gusts = g.map_or(String::new(), |g| format!(", with gusts up to {}", units::speed_text(g.max)));
                let range = format!("{day}, wind speeds {} {} to {}{gusts}.", verb(&t), r(units::speed(w.min)), units::speed_text(w.max));
                match t {
                    Tense::Present => format!(
                        "Wind is currently {} from the {}. {range}",
                        units::speed_text(c.wind_speed_10m),
                        compass(c.wind_direction_10m)
                    ),
                    _ => range,
                }
            }
            _ => "No data.".into(),
        },
        Metric::Uv => {
            let points = day_points(f, date, Col::Uv);
            let high: Vec<f64> = points.iter().filter(|p| p.1.is_some_and(|v| v.round() >= 3.0)).map(|p| p.0).collect();
            match (stats(&points), high.first(), high.last()) {
                (None, ..) => "No data.".into(),
                (Some(_), Some(a), Some(b)) => format!("Use sun protection {:02}:00–{:02}:00.", *a as i64, (*b as i64 + 1) % 24),
                (Some(s), ..) => format!("{} levels all day.", uv_level(s.max)),
            }
        }
        Metric::Precipitation => match day_stats(f, date, Col::Precip) {
            None => "No data.".into(),
            Some(s) => {
                let amount = match (s.sum < 0.05, &t) {
                    (true, Tense::Past) => format!("{day}, there was no precipitation."),
                    (true, _) => format!("{day}, no precipitation is expected."),
                    (false, Tense::Past) => format!("{day}, {} fell.", mm(s.sum)),
                    (false, _) => format!("{day}, {} is expected.", mm(s.sum)),
                };
                let chance = day_points(f, date, Col::Chance)
                    .into_iter()
                    .filter_map(|(h, v)| v.map(|v| (h, v)))
                    .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.total_cmp(&a.0)));
                match chance {
                    Some((h, p)) if p >= 10.0 => format!("{amount} The chance is highest around {:02}:00, at {}%.", h as i64, r(p)),
                    _ => amount,
                }
            }
        },
        Metric::Visibility => match day_stats(f, date, Col::Visibility) {
            Some(s) => format!(
                "{day}, the visibility {} {}, at {} to {}.",
                verb_one(&t),
                visibility_word(s.min),
                r(units::distance(s.min)),
                units::distance_text(s.max)
            ),
            None => "No data.".into(),
        },
        Metric::Humidity => match (day_stats(f, date, Col::Humidity), day_stats(f, date, Col::DewPoint)) {
            (Some(h), Some(d)) => format!(
                "{day}, the average humidity {} {}%. The dew point {} {} to {}.",
                verb_one(&t),
                r(h.avg),
                verb_one(&t),
                deg(d.min),
                deg(d.max)
            ),
            (Some(h), None) => format!("{day}, the average humidity {} {}%.", verb_one(&t), r(h.avg)),
            _ => "No data.".into(),
        },
        Metric::Pressure => match day_stats(f, date, Col::Pressure) {
            None => "No data.".into(),
            Some(s) => {
                let day_part = format!(
                    "{day}, the average pressure {} {}, and the lowest {} {}.",
                    verb_one(&t),
                    units::pressure_text(s.avg),
                    verb_one(&t),
                    units::pressure_text(s.min)
                );
                match t {
                    Tense::Present => {
                        let trend = match pressure_trend(f, sky::hourly_start(f)) {
                            Trend::Rising => "rising",
                            Trend::Falling => "falling",
                            Trend::Steady => "steady",
                        };
                        format!("Pressure is currently {} and {trend}. {day_part}", units::pressure_text(c.pressure_msl))
                    }
                    _ => day_part,
                }
            }
        },
    }
}

fn compare(a: f64, b: f64, tolerance: f64) -> &'static str {
    if a > b + tolerance {
        "higher than"
    } else if a < b - tolerance {
        "lower than"
    } else {
        "similar to"
    }
}

/// The "Daily Comparison" line against the day before, when both days have data.
pub fn comparison(f: &Forecast, metric: Metric, date: &str) -> Option<String> {
    let prev = previous(f, date)?;
    let pair = |col: Col| Some((day_stats(f, date, col)?, day_stats(f, &prev, col)?));
    let (what, rel) = match metric {
        Metric::Conditions | Metric::Pressure | Metric::Sun | Metric::Moon | Metric::Averages => return None,
        Metric::Wind => pair(Col::Wind).map(|(a, b)| ("The peak wind speed", compare(a.max, b.max, 2.0)))?,
        Metric::Uv => pair(Col::Uv).map(|(a, b)| ("The peak UV index", compare(a.max, b.max, 0.5)))?,
        Metric::Precipitation => pair(Col::Precip).map(|(a, b)| ("Total precipitation", compare(a.sum, b.sum, 0.5)))?,
        Metric::Visibility => pair(Col::Visibility).map(|(a, b)| ("The average visibility", compare(a.avg, b.avg, 2.0)))?,
        Metric::Humidity => pair(Col::Humidity).map(|(a, b)| ("The average humidity", compare(a.avg, b.avg, 3.0)))?,
    };
    Some(format!("{what} is {rel} the day before."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Forecast {
        Forecast::from_json(include_str!("../tests/fixtures/forecast.json")).unwrap()
    }

    #[test]
    fn dates_start_with_yesterday() {
        let f = fixture();
        let d = dates(&f);
        assert_eq!(d.len(), 11);
        assert_eq!(d[1], today(&f));
        assert_eq!(day_word(&f, &d[0]), "Yesterday");
        assert_eq!(day_word(&f, &d[1]), "Today");
        assert_eq!(day_word(&f, &d[2]), "Tomorrow");
        assert!(day_word(&f, &d[3]).starts_with("On "));
        assert!(previous(&f, &d[0]).is_none());
        assert_eq!(previous(&f, &d[1]).as_deref(), Some(d[0].as_str()));
    }

    #[test]
    fn hourly_high_low_match_daily() {
        let f = fixture();
        let s = day_stats(&f, today(&f), Col::Temp).unwrap();
        assert!((s.max - f.daily.temperature_2m_max[0]).abs() < 0.6, "{} vs {}", s.max, f.daily.temperature_2m_max[0]);
        assert!((s.min - f.daily.temperature_2m_min[0]).abs() < 0.6, "{} vs {}", s.min, f.daily.temperature_2m_min[0]);
    }

    #[test]
    fn points_follow_the_clock() {
        let f = fixture();
        let p = day_points(&f, today(&f), Col::Humidity);
        assert_eq!(p.len(), 24);
        assert_eq!(p[0].0, 0.0);
        assert_eq!(p[23].0, 23.0);
    }

    #[test]
    fn empty_day_reads_no_data() {
        let mut f = fixture();
        f.hourly.relative_humidity_2m.iter_mut().for_each(|v| *v = None);
        let d = dates(&f)[3].clone();
        assert_eq!(summary(&f, Metric::Humidity, &d), "No data.");
        assert_eq!(headline(&f, Metric::Humidity, &d, false).1, "No data");
        assert!(comparison(&f, Metric::Humidity, &d).is_none());
    }

    #[test]
    fn summaries_and_comparisons_read_well() {
        let mut f = fixture();
        let d = dates(&f);
        for (i, w) in f.hourly.wind_speed_10m.iter_mut().enumerate() {
            *w = Some(if i < 24 { 5.0 } else { 20.0 });
        }
        assert_eq!(comparison(&f, Metric::Wind, &d[1]).unwrap(), "The peak wind speed is higher than the day before.");
        assert!(summary(&f, Metric::Wind, &d[0]).starts_with("Yesterday, wind speeds were 5 to 5 km/h"));
        assert!(summary(&f, Metric::Wind, &d[1]).starts_with("Wind is currently"));
        assert!(summary(&f, Metric::Wind, &d[2]).starts_with("Tomorrow, wind speeds will be 20 to 20 km/h"));
        assert!(comparison(&f, Metric::Pressure, &d[1]).is_none());
        for m in [Metric::Uv, Metric::Precipitation, Metric::Visibility, Metric::Humidity, Metric::Pressure] {
            let s = summary(&f, m, &d[1]);
            assert!(s.ends_with('.') && !s.contains("No data"), "{m:?}: {s}");
        }
    }

    #[test]
    fn weekdays() {
        assert_eq!(weekday("2026-12-11"), "Friday");
        assert_eq!(weekday("2026-12-14"), "Monday");
        assert_eq!(weekday("2024-02-29"), "Thursday");
    }
}
