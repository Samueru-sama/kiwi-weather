//! Ten-year figures from the historical archive for the Averages tile and popover. Pure.

use crate::api::ArchiveDaily;

/// What the last ten years looked like around one calendar date.
#[derive(Debug, Clone, PartialEq)]
pub struct Climate {
    /// Mean daily high within ±7 days of the date.
    pub avg_high: f64,
    /// 10th percentile of daily lows within ±7 days.
    pub range_low: f64,
    /// 90th percentile of daily highs within ±7 days.
    pub range_high: f64,
    /// Mean daily low and high over the date's month.
    pub month_low: f64,
    pub month_high: f64,
    /// Mean precipitation total per calendar month, January first.
    pub monthly_precip: [Option<f64>; 12],
    /// Mean number of days with at least 1 mm in the date's month.
    pub month_wet_days: f64,
    pub month: u32,
}

/// Day of year for a month and day, ignoring leap years (Feb 29 counts as Mar 1).
fn ordinal(month: u32, day: u32) -> i32 {
    const CUM: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    CUM[(month.clamp(1, 12) - 1) as usize] + day as i32
}

fn parts(date: &str) -> Option<(i32, u32, u32)> {
    Some((date.get(0..4)?.parse().ok()?, date.get(5..7)?.parse().ok()?, date.get(8..10)?.parse().ok()?))
}

/// Values from `col` dated within `window` days of month/day in any year.
fn around(a: &ArchiveDaily, col: &[Option<f64>], month: u32, day: u32, window: i32) -> Vec<f64> {
    let target = ordinal(month, day);
    a.time
        .iter()
        .zip(col)
        .filter_map(|(d, v)| {
            let (_, m, dd) = parts(d)?;
            let dist = (ordinal(m, dd) - target).abs();
            (dist.min(365 - dist) <= window).then_some((*v)?)
        })
        .collect()
}

/// Nearest-rank percentile, `p` from 0 to 100.
pub fn percentile(values: &[f64], p: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    let rank = ((p / 100.0) * v.len() as f64).ceil().max(1.0) as usize;
    Some(v[rank.min(v.len()) - 1])
}

fn mean(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

pub fn climate(a: &ArchiveDaily, month: u32, day: u32) -> Option<Climate> {
    let highs = around(a, &a.temperature_2m_max, month, day, 7);
    let lows = around(a, &a.temperature_2m_min, month, day, 7);
    let in_month = |col: &[Option<f64>]| -> Vec<f64> {
        a.time.iter().zip(col).filter_map(|(d, v)| (parts(d)?.1 == month).then_some((*v)?)).collect()
    };

    // Precipitation totals per (year, month), then the mean per month over years.
    let mut totals: std::collections::BTreeMap<(i32, u32), (f64, u32)> = Default::default();
    for (d, v) in a.time.iter().zip(&a.precipitation_sum) {
        if let (Some((y, m, _)), Some(v)) = (parts(d), v) {
            let e = totals.entry((y, m)).or_default();
            e.0 += v;
            e.1 += u32::from(*v >= 1.0);
        }
    }
    let mut monthly_precip = [None; 12];
    for (m, slot) in monthly_precip.iter_mut().enumerate() {
        let per_year: Vec<f64> = totals.iter().filter(|((_, mm), _)| *mm == m as u32 + 1).map(|(_, (t, _))| *t).collect();
        *slot = mean(&per_year);
    }
    let wet: Vec<f64> = totals.iter().filter(|((_, mm), _)| *mm == month).map(|(_, (_, n))| *n as f64).collect();

    Some(Climate {
        avg_high: mean(&highs)?,
        range_low: percentile(&lows, 10.0)?,
        range_high: percentile(&highs, 90.0)?,
        month_low: mean(&in_month(&a.temperature_2m_min))?,
        month_high: mean(&in_month(&a.temperature_2m_max))?,
        monthly_precip,
        month_wet_days: mean(&wet).unwrap_or(0.0),
        month,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(rows: &[(&str, f64, f64, f64)]) -> ArchiveDaily {
        ArchiveDaily {
            time: rows.iter().map(|r| r.0.to_string()).collect(),
            temperature_2m_max: rows.iter().map(|r| Some(r.1)).collect(),
            temperature_2m_min: rows.iter().map(|r| Some(r.2)).collect(),
            precipitation_sum: rows.iter().map(|r| Some(r.3)).collect(),
        }
    }

    #[test]
    fn percentiles() {
        let v: Vec<f64> = (1..=10).map(f64::from).collect();
        assert_eq!(percentile(&v, 10.0), Some(1.0));
        assert_eq!(percentile(&v, 90.0), Some(9.0));
        assert_eq!(percentile(&[], 50.0), None);
    }

    #[test]
    fn window_wraps_the_year_and_months_total() {
        let a = archive(&[
            ("2020-12-30", -2.0, -8.0, 2.0),
            ("2021-01-02", -4.0, -10.0, 1.0),
            ("2021-01-20", 10.0, 0.0, 0.5),
            ("2021-12-15", 0.0, -5.0, 3.0),
        ]);
        let c = climate(&a, 1, 1).unwrap();
        assert_eq!(c.avg_high, -3.0);
        assert_eq!(c.range_low, -10.0);
        assert_eq!(c.range_high, -2.0);
        // January: one year, 1.0 + 0.5 mm; December: two years, 2 and 3 mm.
        assert_eq!(c.monthly_precip[0], Some(1.5));
        assert_eq!(c.monthly_precip[11], Some(2.5));
        assert_eq!(c.monthly_precip[5], None);
        assert_eq!(c.month_wet_days, 1.0);
    }

    #[test]
    fn real_riga_history_is_plausible() {
        let path = format!("{}/tests/fixtures/archive-riga.json", env!("CARGO_MANIFEST_DIR"));
        let a: crate::api::Archive = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let c = climate(&a.daily, 12, 11).unwrap();
        assert!(c.range_low < c.avg_high && c.avg_high < c.range_high + 0.01);
        assert!((-5.0..=5.0).contains(&c.avg_high), "{}", c.avg_high);
        assert!(c.monthly_precip.iter().all(|m| m.is_some_and(|v| (5.0..200.0).contains(&v))));
    }
}
