//! Duration distributions for simulation, and the small text form used in the UI (`10 min`, `tri(4, 8, 15) min`, ...).
//!
//! Times are in minutes. Units are optional and apply to every value in the text: `s` (seconds), `min` (minutes, the default) and `h` (hours).
//! Supported forms: a plain number (`10 min`), `constant(x)`, `uniform(min, max)`, `normal(mean, std_dev)` (clamped at zero),
//! `tri(min, mode, max)` (or `triangular`) and `exp(mean)` (or `exponential`).
use std::fmt;

use crate::rng::Rng;

/// A duration distribution in minutes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Distribution {
    /// Always the same duration.
    Constant(f64),
    /// Uniform between `min` and `max`, both included in the range.
    Uniform { min: f64, max: f64 },
    /// Normal with `mean` and `std_dev`; samples below zero are drawn as zero.
    Normal { mean: f64, std_dev: f64 },
    /// Triangular with `min`, `mode` and `max`.
    Triangular { min: f64, mode: f64, max: f64 },
    /// Exponential with the given mean.
    Exponential { mean: f64 },
}

/// Why a distribution text or value is not valid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistributionError(String);

impl fmt::Display for DistributionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DistributionError {}

fn err(message: impl Into<String>) -> DistributionError {
    DistributionError(message.into())
}

fn unit_factor(token: &str) -> Option<f64> {
    match token {
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1.0 / 60.0),
        "min" | "mins" | "minute" | "minutes" => Some(1.0),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(60.0),
        _ => None,
    }
}

impl Distribution {
    /// Reads the text form, with values in minutes unless a unit is given.
    pub fn parse(text: &str) -> Result<Self, DistributionError> {
        let lower = text.trim().to_lowercase();
        if lower.is_empty() {
            return Err(err("A duration is empty."));
        }
        let (body, factor) = match lower.rsplit_once(char::is_whitespace) {
            Some((head, last)) => match unit_factor(last) {
                Some(factor) => (head.trim(), factor),
                None => (lower.as_str(), 1.0),
            },
            None => (lower.as_str(), 1.0),
        };
        if body.is_empty() {
            return Err(err("A duration has no number before its unit."));
        }
        let distribution = if let Some(open) = body.find('(') {
            if !body.ends_with(')') {
                return Err(err(format!("The duration \"{}\" has an opening bracket but no closing bracket.", text.trim())));
            }
            let name = body[..open].trim();
            let inside = &body[open + 1..body.len() - 1];
            let args: Vec<&str> = inside.split(',').map(str::trim).collect();
            let values = |expected: usize| -> Result<Vec<f64>, DistributionError> {
                if args.len() != expected {
                    return Err(err(format!("{} takes {expected} number(s), not {}.", name, args.len())));
                }
                args.iter()
                    .map(|arg| {
                        arg.parse::<f64>()
                            .map(|value| value * factor)
                            .map_err(|_| err(format!("\"{arg}\" in the duration \"{}\" is not a number.", text.trim())))
                    })
                    .collect()
            };
            match name {
                "constant" | "const" => Self::Constant(values(1)?[0]),
                "uniform" | "uni" => {
                    let v = values(2)?;
                    Self::Uniform { min: v[0], max: v[1] }
                }
                "normal" | "norm" => {
                    let v = values(2)?;
                    Self::Normal { mean: v[0], std_dev: v[1] }
                }
                "tri" | "triangular" => {
                    let v = values(3)?;
                    Self::Triangular { min: v[0], mode: v[1], max: v[2] }
                }
                "exp" | "exponential" => Self::Exponential { mean: values(1)?[0] },
                _ => return Err(err(format!("The duration \"{}\" uses an unknown form \"{name}\".", text.trim()))),
            }
        } else {
            let value = body.parse::<f64>().map_err(|_| err(format!("The duration \"{}\" is not a number or a known form.", text.trim())))?;
            Self::Constant(value * factor)
        };
        distribution.validate()?;
        Ok(distribution)
    }

    /// Checks the values: durations are finite and not negative, ranges are ordered and an exponential mean is positive.
    pub fn validate(&self) -> Result<(), DistributionError> {
        let ok_number = |value: f64| value.is_finite();
        match *self {
            Distribution::Constant(value) => {
                if !ok_number(value) || value < 0.0 {
                    return Err(err("A constant duration must be a finite number of minutes, 0 or more."));
                }
            }
            Distribution::Uniform { min, max } => {
                if !ok_number(min) || !ok_number(max) || min < 0.0 || max < min {
                    return Err(err("A uniform duration needs two finite values, 0 or more, with the minimum not above the maximum."));
                }
            }
            Distribution::Normal { mean, std_dev } => {
                if !ok_number(mean) || !ok_number(std_dev) || mean < 0.0 || std_dev < 0.0 {
                    return Err(err("A normal duration needs a finite mean and a non-negative, finite standard deviation."));
                }
            }
            Distribution::Triangular { min, mode, max } => {
                if !ok_number(min) || !ok_number(mode) || !ok_number(max) || min < 0.0 || mode < min || mode > max {
                    return Err(err("A triangular duration needs three finite values with 0 <= minimum <= mode <= maximum."));
                }
            }
            Distribution::Exponential { mean } => {
                if !ok_number(mean) || mean <= 0.0 {
                    return Err(err("An exponential duration needs a finite mean greater than 0."));
                }
            }
        }
        Ok(())
    }

    /// Draws one duration in minutes. The distribution must be valid (parse and construction validate it; call `validate` after building one by hand).
    pub fn sample(&self, rng: &mut Rng) -> f64 {
        match *self {
            Distribution::Constant(value) => value.max(0.0),
            Distribution::Uniform { min, max } => min + (max - min) * rng.next_f64(),
            Distribution::Normal { mean, std_dev } => {
                if std_dev <= 0.0 {
                    return mean.max(0.0);
                }
                let mut u1 = rng.next_f64();
                while u1 <= 0.0 {
                    u1 = rng.next_f64();
                }
                let u2 = rng.next_f64();
                let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
                (mean + std_dev * z).max(0.0)
            }
            Distribution::Triangular { min, mode, max } => {
                if max <= min {
                    return min.max(0.0);
                }
                let u = rng.next_f64();
                let split = (mode - min) / (max - min);
                if u < split {
                    min + (u * (max - min) * (mode - min)).sqrt()
                } else {
                    max - ((1.0 - u) * (max - min) * (max - mode)).sqrt()
                }
            }
            Distribution::Exponential { mean } => {
                let u = rng.next_f64();
                (mean * -(1.0 - u).ln()).max(0.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Distribution;
    use crate::rng::Rng;

    fn sample_many(distribution: Distribution, count: usize, seed: u64) -> Vec<f64> {
        let mut rng = Rng::seeded(seed);
        (0..count).map(|_| distribution.sample(&mut rng)).collect()
    }

    #[test]
    fn parse_reads_plain_numbers_and_units() {
        assert_eq!(Distribution::parse("10 min"), Ok(Distribution::Constant(10.0)));
        assert_eq!(Distribution::parse("10"), Ok(Distribution::Constant(10.0)));
        assert_eq!(Distribution::parse("90 s"), Ok(Distribution::Constant(1.5)));
        assert_eq!(Distribution::parse("2 h"), Ok(Distribution::Constant(120.0)));
        assert_eq!(Distribution::parse("2.5 hours"), Ok(Distribution::Constant(150.0)));
    }

    #[test]
    fn parse_reads_the_function_forms() {
        assert_eq!(Distribution::parse("constant(3) min"), Ok(Distribution::Constant(3.0)));
        assert_eq!(Distribution::parse("uniform(5, 15) min"), Ok(Distribution::Uniform { min: 5.0, max: 15.0 }));
        assert_eq!(Distribution::parse("normal(10, 2) min"), Ok(Distribution::Normal { mean: 10.0, std_dev: 2.0 }));
        assert_eq!(Distribution::parse("tri(4, 8, 15) min"), Ok(Distribution::Triangular { min: 4.0, mode: 8.0, max: 15.0 }));
        assert_eq!(Distribution::parse("triangular(4, 8, 15)"), Ok(Distribution::Triangular { min: 4.0, mode: 8.0, max: 15.0 }));
        assert_eq!(Distribution::parse("exp(6) min"), Ok(Distribution::Exponential { mean: 6.0 }));
        assert_eq!(Distribution::parse("EXP(60) s"), Ok(Distribution::Exponential { mean: 1.0 }));
    }

    #[test]
    fn parse_refuses_bad_text_and_bad_values() {
        for bad in [
            "",
            "   ",
            "fast",
            "10 min extra",
            "10 lightyears",
            "min",
            "tri(4, 8) min",
            "tri(15, 8, 4) min",
            "tri(4, 20, 15) min",
            "uniform(15, 5) min",
            "normal(10, -1) min",
            "exp(0) min",
            "uniform(-1, 5) min",
            "unknown(1) min",
            "tri(1, 2, 3",
            "10; drop table",
        ] {
            assert!(Distribution::parse(bad).is_err(), "\"{bad}\" should be refused");
        }
    }

    #[test]
    fn uniform_samples_stay_inside_the_range_and_cover_it() {
        let samples = sample_many(Distribution::Uniform { min: 5.0, max: 15.0 }, 2_000, 11);
        assert!(samples.iter().all(|&v| (5.0..=15.0).contains(&v)));
        let low = samples.iter().filter(|&&v| v < 8.0).count();
        let high = samples.iter().filter(|&&v| v > 12.0).count();
        assert!(low > 100 && high > 100, "both ends of the range should be sampled: {low}, {high}");
    }

    #[test]
    fn normal_samples_are_clamped_at_zero_and_centred_on_the_mean() {
        let samples = sample_many(Distribution::Normal { mean: 10.0, std_dev: 2.0 }, 5_000, 12);
        assert!(samples.iter().all(|&v| v >= 0.0));
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((mean - 10.0).abs() < 0.25, "mean {mean} should be near 10");
        let negative_tail = sample_many(Distribution::Normal { mean: 0.0, std_dev: 5.0 }, 2_000, 13);
        assert!(negative_tail.iter().all(|&v| v >= 0.0));
        assert!(negative_tail.contains(&0.0), "samples below zero are drawn as zero");
    }

    #[test]
    fn triangular_samples_stay_between_the_ends_and_follow_the_mode() {
        let samples = sample_many(Distribution::Triangular { min: 4.0, mode: 8.0, max: 15.0 }, 4_000, 14);
        assert!(samples.iter().all(|&v| (4.0..=15.0).contains(&v)));
        let left = samples.iter().filter(|&&v| v < 8.0).count();
        let share = left as f64 / samples.len() as f64;
        // For a triangular distribution the probability of falling below the mode is (mode - min) / (max - min) = 4 / 11.
        let expected = (8.0 - 4.0) / (15.0 - 4.0);
        assert!((share - expected).abs() < 0.04, "share below the mode {share} should be near {expected}");
    }

    #[test]
    fn exponential_samples_are_non_negative_with_the_given_mean() {
        let samples = sample_many(Distribution::Exponential { mean: 6.0 }, 10_000, 15);
        assert!(samples.iter().all(|&v| v >= 0.0));
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        assert!((mean - 6.0).abs() < 0.3, "mean {mean} should be near 6");
    }

    #[test]
    fn the_same_seed_draws_the_same_samples() {
        let a = sample_many(Distribution::Uniform { min: 0.0, max: 10.0 }, 10, 99);
        let b = sample_many(Distribution::Uniform { min: 0.0, max: 10.0 }, 10, 99);
        let c = sample_many(Distribution::Uniform { min: 0.0, max: 10.0 }, 10, 100);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
