//! The bounds and step that `Slider` and a float `Value` snap and step within.

#![expect(clippy::redundant_pub_crate, reason = "pub would trip unreachable_pub")]

/// Why a [`StepRange`] could not be built.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum RangeError {
    NonFiniteBound,
    ReversedBounds,
    InvalidStep,
}

/// Finite bounds with `min <= max`, and an optional positive step that counts from `min`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct StepRange {
    min: f32,
    max: f32,
    step: Option<f32>,
}

impl StepRange {
    /// A range without a step.
    pub(crate) fn new(min: f32, max: f32) -> Result<Self, RangeError> {
        if !min.is_finite() || !max.is_finite() {
            return Err(RangeError::NonFiniteBound);
        }
        if min > max {
            return Err(RangeError::ReversedBounds);
        }
        Ok(Self {
            min,
            max,
            step: None,
        })
    }

    pub(crate) fn with_step(mut self, step: f32) -> Result<Self, RangeError> {
        if !(step.is_finite() && step > 0.0) {
            return Err(RangeError::InvalidStep);
        }
        self.step = Some(step);
        Ok(self)
    }

    /// `value` within the range, on a step when there is one; the minimum for a NaN or
    /// infinite `value`.
    pub(crate) fn snap(self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.min;
        }
        // f64 so that a tiny step cannot overflow the step count.
        let (min, max) = (f64::from(self.min), f64::from(self.max));
        let clamped = f64::from(value).clamp(min, max);
        let Some(step) = self.step.map(f64::from) else {
            return clamped as f32;
        };
        let index = ((clamped - min) / step).round();
        self.point(index, step).clamp(min, max) as f32
    }

    /// One step above `value`; `None` if that passes the maximum or does not raise it.
    pub(crate) fn step_up(self, value: f32) -> Option<f32> {
        self.stepped(value, 1.0).filter(|next| *next > value)
    }

    /// One step below `value`; `None` if that passes the minimum or does not lower it.
    pub(crate) fn step_down(self, value: f32) -> Option<f32> {
        self.stepped(value, -1.0).filter(|next| *next < value)
    }

    fn stepped(self, value: f32, direction: f64) -> Option<f32> {
        let step = f64::from(self.step?);
        let (min, max) = (f64::from(self.min), f64::from(self.max));
        let at = f64::from(value);
        // A few `f32` units of rounding error, never enough to reach a neighboring step.
        let magnitude = at.abs().max(min.abs()).max(max.abs());
        let tolerance = (4.0 * f64::from(f32::EPSILON) * magnitude).min(step / 4.0);
        let index = ((at - min) / step).round();
        // A value off the grid, as a typed one can be, keeps its offset.
        let target = if (at - self.point(index, step)).abs() <= tolerance {
            self.point(index + direction, step)
        } else {
            rounded(direction.mul_add(step, at), step, at)
        };
        let next = target as f32;
        let bounded = next.clamp(self.min, self.max);
        ((f64::from(next) - f64::from(bounded)).abs() <= tolerance).then_some(bounded)
    }

    /// The `index`th step from the minimum, without the error of the `f32` step.
    fn point(self, index: f64, step: f64) -> f64 {
        let min = f64::from(self.min);
        rounded(step.mul_add(index, min), step, min)
    }
}

/// `result` without the error of adding `f32` steps to `base`, if both are short decimals.
fn rounded(result: f64, step: f64, base: f64) -> f64 {
    match (decimals_of(step), decimals_of(base)) {
        (Some(of_step), Some(of_base)) => round_to_decimals(result, of_step.max(of_base)),
        _ => result,
    }
}

/// The decimals that write `number`, an `f32` value, if six or fewer do.
fn decimals_of(number: f64) -> Option<i32> {
    (0..=6).find(|decimals| {
        let scaled = number.abs() * 10f64.powi(*decimals);
        (scaled - scaled.round()).abs() <= scaled * f64::from(f32::EPSILON)
    })
}

fn round_to_decimals(value: f64, decimals: i32) -> f64 {
    let factor = 10f64.powi(decimals);
    (value * factor).round() / factor
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests may abort loudly")]
mod tests {
    use super::*;

    fn range(min: f32, max: f32, step: f32) -> StepRange {
        StepRange::new(min, max).unwrap().with_step(step).unwrap()
    }

    #[test]
    fn decimals_are_those_of_the_f32_as_written() {
        for (number, decimals) in [(0.1_f32, 1), (0.25, 2), (5.0, 0), (0.0, 0), (-0.05, 2)] {
            assert_eq!(decimals_of(f64::from(number)), Some(decimals), "{number}");
        }
        assert_eq!(decimals_of(f64::from(1.0005_f32)), Some(4));
        assert_eq!(decimals_of(1e-9), None);
    }

    #[test]
    fn a_minimum_with_more_decimals_than_the_step_stays_on_the_grid() {
        let range = range(0.25, 2.25, 0.5);
        assert_eq!(range.snap(0.8), 0.75);
        assert_eq!(range.step_up(0.25), Some(0.75));
        assert_eq!(range.step_down(0.75), Some(0.25));
    }

    #[test]
    fn a_value_off_the_grid_keeps_its_offset() {
        let range = range(0.0, 1.0, 0.1);
        assert_eq!(range.step_up(0.55), Some(0.65));
        assert_eq!(range.step_down(0.55), Some(0.45));
        assert_eq!(range.step_up(0.95), None);
        assert_eq!(range.step_down(0.05), None);
    }

    #[test]
    fn a_bound_off_the_grid_is_not_passed() {
        let range = range(0.0, 1.0, 0.3);
        assert_eq!(range.step_up(0.9), None);
        assert_eq!(range.step_down(1.0), Some(0.7));
        assert_eq!(range.step_up(0.7), Some(1.0));
    }

    #[test]
    fn accumulated_error_is_rounded_back_onto_the_grid() {
        let range = range(0.0, 1.0, 0.1);
        assert_eq!(range.step_up(0.900_000_1), Some(1.0));
        assert_eq!(range.step_down(0.100_000_01), Some(0.0));
    }

    #[test]
    fn a_range_without_a_step_cannot_step() {
        let range = StepRange::new(0.0, 1.0).unwrap();
        assert_eq!(range.step_up(0.5), None);
        assert_eq!(range.step_down(0.5), None);
    }
}
