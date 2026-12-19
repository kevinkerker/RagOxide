//! Rates, intervals and time statistics (F-N9, F-N11).

use serde::{Deserialize, Serialize};

/// z for a two-sided 95 % interval.
const Z_95: f64 = 1.959_964;

/// A proportion with numerator, denominator, percentage, Wilson interval and, where a
/// target applies, the threshold as a whole number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rate {
    /// Numerator.
    pub found: u64,
    /// Denominator.
    pub total: u64,
    /// `found / total` in percent; `None` for an empty denominator.
    pub percent: Option<f64>,
    /// 95 % Wilson interval in percent, low and high; `None` for an empty denominator.
    /// It assumes independent cases (see the README).
    pub wilson: Option<[f64; 2]>,
    /// The smallest numerator that reaches the target percentage, if a target applies.
    pub threshold: Option<u64>,
}

impl Rate {
    /// A rate without a target.
    pub fn new(found: u64, total: u64) -> Self {
        Self {
            found,
            total,
            percent: (total > 0).then(|| 100.0 * found as f64 / total as f64),
            wilson: wilson(found, total),
            threshold: None,
        }
    }

    /// A rate with the target `target_percent` (whole percent): the threshold is
    /// ⌈target · total / 100⌉, computed in whole numbers.
    pub fn with_target(found: u64, total: u64, target_percent: u64) -> Self {
        Self {
            threshold: Some(threshold(total, target_percent)),
            ..Self::new(found, total)
        }
    }

    /// "found / total (p %)" for the summary.
    pub fn describe(&self) -> String {
        let mut text = match self.percent {
            Some(p) => format!("{} / {} ({p:.1} %)", self.found, self.total),
            None => format!("{} / {}", self.found, self.total),
        };
        if let Some([low, high]) = self.wilson {
            text.push_str(&format!(", 95 % CI {low:.1} to {high:.1} %"));
        }
        if let Some(t) = self.threshold {
            text.push_str(&format!(", threshold {t}"));
        }
        text
    }
}

/// ⌈`percent` · `total` / 100⌉ in whole numbers.
pub fn threshold(total: u64, percent: u64) -> u64 {
    (percent * total).div_ceil(100)
}

/// The 95 % Wilson score interval of `found` out of `total`, in percent.
pub fn wilson(found: u64, total: u64) -> Option<[f64; 2]> {
    if total == 0 {
        return None;
    }
    let n = total as f64;
    let p = found as f64 / n;
    let z2 = Z_95 * Z_95;
    let denominator = 1.0 + z2 / n;
    let centre = (p + z2 / (2.0 * n)) / denominator;
    let half = Z_95 * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denominator;
    Some([
        100.0 * (centre - half).max(0.0),
        100.0 * (centre + half).min(1.0),
    ])
}

/// Median, 90th percentile (nearest rank) and maximum of a set of durations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    /// Number of values.
    pub count: usize,
    /// Median (mean of the two middle values for an even count).
    pub median: Option<f64>,
    /// 90th percentile, nearest rank: the ⌈0.9 · n⌉-th smallest value.
    pub p90: Option<f64>,
    /// Largest value.
    pub max: Option<f64>,
}

impl Stats {
    /// Statistics of `values`.
    pub fn of(values: &[f64]) -> Self {
        let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        if n == 0 {
            return Self {
                count: 0,
                median: None,
                p90: None,
                max: None,
            };
        }
        let median = if n % 2 == 1 {
            sorted[n / 2]
        } else {
            (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
        };
        let rank = (9 * n).div_ceil(10).max(1);
        Self {
            count: n,
            median: Some(median),
            p90: Some(sorted[rank - 1]),
            max: Some(sorted[n - 1]),
        }
    }
}

/// Times of one kind in milliseconds: the cold start apart, statistics over the rest
/// (F-N11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Times {
    /// The first value of the run (loading models), if it is in this set.
    pub cold_ms: Option<f64>,
    /// Statistics over the other values.
    pub rest_ms: Stats,
}

impl Times {
    /// `values` in order; the first is the cold start if `first_is_cold`.
    pub fn of(values: &[f64], first_is_cold: bool) -> Self {
        if first_is_cold && !values.is_empty() {
            Self {
                cold_ms: Some(values[0]),
                rest_ms: Stats::of(&values[1..]),
            }
        } else {
            Self {
                cold_ms: None,
                rest_ms: Stats::of(values),
            }
        }
    }
}

/// Mean, minimum and maximum of a value over repeats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spread {
    /// Mean.
    pub mean: f64,
    /// Smallest value.
    pub min: f64,
    /// Largest value.
    pub max: f64,
}

impl Spread {
    /// The spread of `values`; `None` if there is none.
    pub fn of(values: &[f64]) -> Option<Self> {
        if values.is_empty() {
            return None;
        }
        Some(Self {
            mean: values.iter().sum::<f64>() / values.len() as f64,
            min: values.iter().copied().fold(f64::INFINITY, f64::min),
            max: values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round1(v: f64) -> f64 {
        (v * 10.0).round() / 10.0
    }

    #[test]
    fn wilson_matches_the_fixed_numbers() {
        let [low, high] = wilson(40, 44).unwrap();
        assert_eq!((round1(low), round1(high)), (78.8, 96.4));
        let [low, high] = wilson(38, 44).unwrap();
        assert_eq!((round1(low), round1(high)), (73.3, 93.6));
        let [low, high] = wilson(95, 100).unwrap();
        assert_eq!((round1(low), round1(high)), (88.8, 97.8));
        assert_eq!(wilson(0, 0), None);
        let [low, high] = wilson(0, 10).unwrap();
        assert!(low.abs() < 1e-9 && high > 0.0);
    }

    #[test]
    fn thresholds_are_whole_numbers_rounded_up() {
        assert_eq!(threshold(44, 90), 40);
        assert_eq!(threshold(100, 95), 95);
        assert_eq!(threshold(101, 95), 96);
        assert_eq!(threshold(0, 95), 0);
        assert_eq!(threshold(20, 90), 18);
    }

    #[test]
    fn stats_use_nearest_rank() {
        let s = Stats::of(&[5.0, 1.0, 3.0, 2.0, 4.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
        assert_eq!(s.median, Some(5.5));
        assert_eq!(s.p90, Some(9.0));
        assert_eq!(s.max, Some(10.0));
        let one = Stats::of(&[4.0]);
        assert_eq!(
            (one.median, one.p90, one.max),
            (Some(4.0), Some(4.0), Some(4.0))
        );
        assert_eq!(Stats::of(&[]).count, 0);
    }

    #[test]
    fn cold_start_is_apart() {
        let t = Times::of(&[900.0, 10.0, 20.0, 30.0], true);
        assert_eq!(t.cold_ms, Some(900.0));
        assert_eq!(t.rest_ms.max, Some(30.0));
        assert_eq!(t.rest_ms.median, Some(20.0));
    }
}
