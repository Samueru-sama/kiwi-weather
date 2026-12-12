//! Sun and moon figures for the Sunrise and Moon popovers, calculated locally.
//! Sun: NOAA's general solar position formulas. Moon distance: the largest terms of Meeus'
//! lunar series (Astronomical Algorithms, ch. 47). Dates are "YYYY-MM-DD" local to the place.

use std::f64::consts::PI;

/// Zenith angle at sunrise and sunset (refraction and the sun's radius included).
pub const SUNRISE: f64 = 90.833;
/// Zenith angle at first and last light (civil twilight).
pub const CIVIL: f64 = 96.0;
pub const SYNODIC: f64 = 29.530588;

pub fn ymd(date: &str) -> Option<(i64, i64, i64)> {
    Some((date.get(0..4)?.parse().ok()?, date.get(5..7)?.parse().ok()?, date.get(8..10)?.parse().ok()?))
}

/// Julian day number (integer, for noon) of a calendar date.
pub fn jdn(y: i64, m: i64, d: i64) -> i64 {
    let a = (14 - m) / 12;
    let (yy, mm) = (y + 4800 - a, m + 12 * a - 3);
    d + (153 * mm + 2) / 5 + 365 * yy + yy / 4 - yy / 100 + yy / 400 - 32045
}

pub fn from_jdn(j: i64) -> (i64, i64, i64) {
    let a = j + 32044;
    let b = (4 * a + 3) / 146097;
    let c = a - 146097 * b / 4;
    let d = (4 * c + 3) / 1461;
    let e = c - 1461 * d / 4;
    let m = (5 * e + 2) / 153;
    (100 * b + d - 4800 + m / 10, m + 3 - 12 * (m / 10), e - (153 * m + 2) / 5 + 1)
}

pub fn add_days(date: &str, n: i64) -> String {
    let (y, m, d) = ymd(date).unwrap_or((2000, 1, 1));
    let (y, m, d) = from_jdn(jdn(y, m, d) + n);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn days_between(from: &str, to: &str) -> i64 {
    match (ymd(from), ymd(to)) {
        (Some((y0, m0, d0)), Some((y1, m1, d1))) => jdn(y1, m1, d1) - jdn(y0, m0, d0),
        _ => 0,
    }
}

fn day_of_year(date: &str) -> (f64, f64) {
    let (y, m, d) = ymd(date).unwrap_or((2000, 1, 1));
    let doy = jdn(y, m, d) - jdn(y, 1, 1) + 1;
    let len = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 366.0 } else { 365.0 };
    (doy as f64, len)
}

/// Equation of time (minutes) and declination (radians) at `minutes` UTC on `date`.
fn sun_terms(date: &str, minutes_utc: f64) -> (f64, f64) {
    let (doy, len) = day_of_year(date);
    let g = 2.0 * PI / len * (doy - 1.0 + (minutes_utc / 60.0 - 12.0) / 24.0);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    (eqtime, decl)
}

/// Minutes after local midnight when the sun's centre reaches `zenith` degrees, rising or setting.
/// `None` when it never does that day. The result can fall outside 0..1440.
pub fn sun_event(lat: f64, lon: f64, date: &str, offset_min: f64, zenith: f64, rising: bool) -> Option<f64> {
    let mut utc = if rising { 360.0 } else { 1080.0 } - offset_min;
    for _ in 0..3 {
        let (eqtime, decl) = sun_terms(date, utc);
        let lat = lat.to_radians();
        let cos_ha = zenith.to_radians().cos() / (lat.cos() * decl.cos()) - lat.tan() * decl.tan();
        if !(-1.0..=1.0).contains(&cos_ha) {
            return None;
        }
        let ha = cos_ha.acos().to_degrees();
        utc = 720.0 - 4.0 * (lon + if rising { ha } else { -ha }) - eqtime;
    }
    Some(utc + offset_min)
}

/// The sun's elevation in degrees at `minutes` after local midnight.
pub fn sun_elevation(lat: f64, lon: f64, date: &str, offset_min: f64, minutes: f64) -> f64 {
    let (eqtime, decl) = sun_terms(date, minutes - offset_min);
    let true_solar = minutes - offset_min + eqtime + 4.0 * lon;
    let ha = (true_solar / 4.0 - 180.0).to_radians();
    let lat = lat.to_radians();
    let cos_zenith = lat.sin() * decl.sin() + lat.cos() * decl.cos() * ha.cos();
    90.0 - cos_zenith.clamp(-1.0, 1.0).acos().to_degrees()
}

/// Minutes of daylight on `date`: sunrise to sunset, or 0 / 1440 when the sun stays down / up.
pub fn daylight(lat: f64, lon: f64, date: &str, offset_min: f64) -> f64 {
    match (sun_event(lat, lon, date, offset_min, SUNRISE, true), sun_event(lat, lon, date, offset_min, SUNRISE, false)) {
        (Some(r), Some(s)) => (s - r).rem_euclid(1440.0),
        _ if sun_elevation(lat, lon, date, offset_min, 720.0 - 4.0 * lon + offset_min) > 0.0 => 1440.0,
        _ => 0.0,
    }
}

/// Longest and shortest days of `year`: (date, minutes of daylight).
pub fn extremes(lat: f64, lon: f64, year: i64, offset_min: f64) -> ((String, f64), (String, f64)) {
    let start = format!("{year:04}-01-01");
    let days = days_between(&start, &format!("{:04}-01-01", year + 1));
    let all: Vec<(String, f64)> = (0..days).map(|i| add_days(&start, i)).map(|d| {
        let v = daylight(lat, lon, &d, offset_min);
        (d, v)
    }).collect();
    let longest = all.iter().max_by(|a, b| a.1.total_cmp(&b.1)).cloned().unwrap();
    let shortest = all.iter().min_by(|a, b| a.1.total_cmp(&b.1)).cloned().unwrap();
    (longest, shortest)
}

/// Runs of days in `year` with exactly `minutes` of daylight (0 for polar night, 1440 for
/// midnight sun), as (first, last) dates. A run across New Year is joined into one.
pub fn runs(lat: f64, lon: f64, year: i64, offset_min: f64, minutes: f64) -> Vec<(String, String)> {
    let start = format!("{year:04}-01-01");
    let days = days_between(&start, &format!("{:04}-01-01", year + 1));
    let mut out: Vec<(String, String)> = vec![];
    let mut cur: Option<(String, String)> = None;
    for i in 0..days {
        let d = add_days(&start, i);
        if (daylight(lat, lon, &d, offset_min) - minutes).abs() < 0.5 {
            cur = Some(match cur {
                Some((a, _)) => (a, d),
                None => (d.clone(), d),
            });
        } else if let Some(run) = cur.take() {
            out.push(run);
        }
    }
    out.extend(cur);
    if out.len() >= 2 && out[0].0.ends_with("-01-01") && out.last().is_some_and(|r| r.1.ends_with("-12-31")) {
        let first = out.remove(0);
        let last = out.pop().unwrap();
        out.push((last.0, first.1));
    }
    out
}

/// Earth–Moon distance in km at a Julian date (TT ≈ UT here).
pub fn moon_distance(jd: f64) -> f64 {
    let t = (jd - 2451545.0) / 36525.0;
    let d = (297.8501921 + 445267.1114034 * t).to_radians();
    let m = (357.5291092 + 35999.0502909 * t).to_radians();
    let mp = (134.9633964 + 477198.8675055 * t).to_radians();
    let f = (93.2720950 + 483202.0175233 * t).to_radians();
    // (D, M, M', F, coefficient in metres)
    const TERMS: [(f64, f64, f64, f64, f64); 14] = [
        (0.0, 0.0, 1.0, 0.0, -20905355.0),
        (2.0, 0.0, -1.0, 0.0, -3699111.0),
        (2.0, 0.0, 0.0, 0.0, -2955968.0),
        (0.0, 0.0, 2.0, 0.0, -569925.0),
        (0.0, 1.0, 0.0, 0.0, 48888.0),
        (0.0, 0.0, 0.0, 2.0, -3149.0),
        (2.0, 0.0, -2.0, 0.0, 246158.0),
        (2.0, -1.0, -1.0, 0.0, -152138.0),
        (2.0, 0.0, 1.0, 0.0, -170733.0),
        (2.0, -1.0, 0.0, 0.0, -204586.0),
        (0.0, 1.0, -1.0, 0.0, -129620.0),
        (1.0, 0.0, 0.0, 0.0, 108743.0),
        (0.0, 1.0, 1.0, 0.0, 104755.0),
        (2.0, 0.0, 0.0, -2.0, 10321.0),
    ];
    385000.56 + TERMS.iter().map(|(a, b, c, e, k)| k * (a * d + b * m + c * mp + e * f).cos()).sum::<f64>() / 1000.0
}

/// Julian date for a local date and minutes after local midnight.
pub fn julian(date: &str, minutes: f64, offset_min: f64) -> f64 {
    let (y, m, d) = ymd(date).unwrap_or((2000, 1, 1));
    jdn(y, m, d) as f64 - 0.5 + (minutes - offset_min) / 1440.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Forecast;

    #[test]
    fn julian_and_dates() {
        assert_eq!(julian("2000-01-01", 720.0, 0.0), 2451545.0);
        assert_eq!(add_days("2026-12-30", 3), "2027-01-02");
        assert_eq!(add_days("2024-02-28", 1), "2024-02-29");
        assert_eq!(days_between("2026-12-11", "2026-12-24"), 13);
    }

    fn hm(min: f64) -> String {
        let m = min.round() as i64;
        format!("{:02}:{:02}", m.div_euclid(60), m.rem_euclid(60))
    }

    #[test]
    fn riga_matches_macos_reference() {
        // Riga, 2026-12-11, UTC+2. macOS: first light 08:01, sunrise 08:50, sunset 15:43, last light 16:31.
        let (lat, lon, off, day) = (56.946, 24.106, 120.0, "2026-12-11");
        let near = |got: f64, want: f64| (got - want).abs() <= 3.0;
        assert!(near(sun_event(lat, lon, day, off, CIVIL, true).unwrap(), 8.0 * 60.0 + 1.0), "{}", hm(sun_event(lat, lon, day, off, CIVIL, true).unwrap()));
        assert!(near(sun_event(lat, lon, day, off, SUNRISE, true).unwrap(), 8.0 * 60.0 + 50.0));
        assert!(near(sun_event(lat, lon, day, off, SUNRISE, false).unwrap(), 15.0 * 60.0 + 43.0));
        assert!(near(sun_event(lat, lon, day, off, CIVIL, false).unwrap(), 16.0 * 60.0 + 31.0));
        // Longest day 17 h 51 min on 21 June (macOS); allow a few minutes and a day either side.
        let ((date, len), (sdate, _)) = extremes(lat, lon, 2026, 180.0);
        assert!((len - (17.0 * 60.0 + 51.0)).abs() <= 6.0, "{}", hm(len));
        assert!(days_between("2026-06-21", &date).abs() <= 1, "{date}");
        assert!(days_between("2026-12-21", &sdate).abs() <= 2, "{sdate}");
    }

    #[test]
    fn sunrise_matches_api_for_every_city() {
        for name in ["riga", "tromso", "utqiagvik", "alice", "honolulu", "longyearbyen", "quito"] {
            let path = format!("{}/tests/fixtures/cities/{name}.json", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read_to_string(&path).unwrap();
            let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
            let f = Forecast::from_json(&text).unwrap();
            let (lat, lon, off) = (raw["latitude"].as_f64().unwrap(), raw["longitude"].as_f64().unwrap(), raw["utc_offset_seconds"].as_f64().unwrap() / 60.0);
            let (day, rise, set) = (&f.daily.time[0], &f.daily.sunrise[0], &f.daily.sunset[0]);
            let api = |t: &str| crate::details::hours(day, t).unwrap() * 60.0;
            if rise == set || api(set) - api(rise) >= 1439.0 {
                // Polar: the API says the sun stays down or up; so must we.
                assert!(sun_event(lat, lon, day, off, SUNRISE, true).is_none(), "{name} polar");
                continue;
            }
            let r = sun_event(lat, lon, day, off, SUNRISE, true).unwrap();
            let s = sun_event(lat, lon, day, off, SUNRISE, false).unwrap();
            assert!((r - api(rise)).abs() <= 4.0, "{name} sunrise {} vs {rise}", hm(r));
            assert!((s - api(set)).abs() <= 4.0, "{name} sunset {} vs {set}", hm(s));
        }
    }

    #[test]
    fn polar_runs() {
        let up = runs(69.65, 18.96, 2026, 60.0, 1440.0);
        let down = runs(69.65, 18.96, 2026, 60.0, 0.0);
        assert_eq!(up.len(), 1, "{up:?}");
        assert!(up[0].0.as_str() < "2026-06-21" && up[0].1.as_str() > "2026-06-21", "{up:?}");
        assert_eq!(down.len(), 1, "{down:?}");
        assert!(down[0].0.starts_with("2026-11") && down[0].1.starts_with("2026-01"), "{down:?}");
        assert!(runs(56.95, 24.11, 2026, 120.0, 0.0).is_empty());
    }

    #[test]
    fn southern_longest_day_is_in_december() {
        let ((date, _), _) = extremes(-33.87, 151.21, 2026, 660.0);
        assert!(date.starts_with("2026-12-2"), "{date}");
    }

    #[test]
    fn moon_distance_reference_and_range() {
        // macOS: 406,335 km at 2026-12-11 19:00, Riga (UTC+2).
        let d = moon_distance(julian("2026-12-11", 19.0 * 60.0, 120.0));
        assert!((d - 406_335.0).abs() < 1500.0, "{d}");
        for i in 0..60 {
            let d = moon_distance(julian(&add_days("2026-12-01", i), 720.0, 0.0));
            assert!((355_000.0..=408_000.0).contains(&d), "{d}");
        }
    }
}
