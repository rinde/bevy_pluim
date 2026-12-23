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
    /// infinite `value`. Snapping the result again returns it unchanged.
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
        let value = clamped as f32;
        // The minimum is a step, though rounding it to the step's decimals can move it.
        if value <= self.min {
            return self.min;
        }
        // Where the grid is finer than the precision, every value is on it.
        let spacing = f64::from(value.abs() - value.abs().next_down());
        if step <= 2.0f64.mul_add(f64::EPSILON * min.abs(), spacing) {
            return value;
        }
        let index = ((clamped - min) / step).round();
        // Keep a value that a step already rounds to, else snapping it again can walk it away.
        if [-1.0, 0.0, 1.0]
            .map(|offset| self.point(index + offset, step) as f32)
            .contains(&value)
        {
            return self.settle(value, step);
        }
        let point = self.point(index, step).clamp(min, max) as f32;
        self.settle(point, step)
    }

    /// One step above `value`; `None` if that passes the maximum or does not raise it.
    pub(crate) fn step_up(self, value: f32) -> Option<f32> {
        self.stepped(value, 1.0)
            .filter(|next| *next <= self.max && *next > value)
    }

    /// One step below `value`; `None` if that passes the minimum or does not lower it.
    pub(crate) fn step_down(self, value: f32) -> Option<f32> {
        self.stepped(value, -1.0)
            .filter(|next| *next >= self.min && *next < value)
    }

    /// `steps` above `value`, below it when negative, stopping at a bound; `None` if that does
    /// not move it that way.
    pub(crate) fn step_by(self, value: f32, steps: f32) -> Option<f32> {
        self.stepped(value, f64::from(steps))
            .map(|next| next.clamp(self.min, self.max))
            .filter(|next| {
                if steps > 0.0 {
                    *next > value
                } else {
                    *next < value
                }
            })
    }

    /// `steps` from `value`, not yet held to the bounds.
    fn stepped(self, value: f32, steps: f64) -> Option<f32> {
        let step = f64::from(self.step?);
        let (min, at) = (f64::from(self.min), f64::from(value));
        // Rounding error of the value itself, not of the range; the floor covers values near 0.
        let tolerance = (4.0 * f64::from(f32::EPSILON) * at.abs())
            .max(1e-5 * step)
            .min(step / 4.0);
        let index = ((at - min) / step).round();
        let point = self.point(index, step);
        // A minimum far larger than the value leaves `f64` no grid to resolve there.
        let on_grid = f64::EPSILON * min.abs() <= tolerance
            && (f64::from(point as f32) - at).abs() <= tolerance;
        // A value off the grid, as a typed one can be, keeps its offset.
        let target = if on_grid {
            self.point(index + steps, step)
        } else {
            rounded(steps.mul_add(step, at), step, at)
        };
        Some(self.settle(target as f32, step))
    }

    /// `value`, or the bound it is within rounding error of, on either side.
    fn settle(self, value: f32, step: f64) -> f32 {
        let magnitude = f64::from(self.min.abs().max(self.max.abs()));
        let tolerance = (2.0 * f64::from(f32::EPSILON) * magnitude).min(step / 4.0);
        let near = |bound: f32| (f64::from(value) - f64::from(bound)).abs() <= tolerance;
        if near(self.max) {
            self.max
        } else if near(self.min) {
            self.min
        } else {
            value
        }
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
    let written = (number as f32).to_bits();
    let Some(short) =
        (0..=6).find(|&decimals| (round_to_decimals(number, decimals) as f32).to_bits() == written)
    else {
        // A computed step, such as 0.3 - 0.2, can miss its decimal by one `f32` unit.
        return (0..=6).find(|&decimals| {
            let scaled = number.abs() * 10f64.powi(decimals);
            (scaled - scaled.round()).abs() <= scaled * f64::from(f32::EPSILON)
        });
    };
    // One more if exact: 2097152.3 reads back as 2097152.25 but moves its grid.
    let exact = (short..=(short + 1).min(6))
        .find(|&decimals| round_to_decimals(number, decimals).to_bits() == number.to_bits());
    Some(exact.unwrap_or(short))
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
    #[expect(clippy::excessive_precision, reason = "the exact `f32` values")]
    fn decimals_are_those_of_the_f32_as_written() {
        for (number, decimals) in [(0.1_f32, 1), (0.25, 2), (5.0, 0), (0.0, 0), (-0.05, 2)] {
            assert_eq!(decimals_of(f64::from(number)), Some(decimals), "{number}");
        }
        assert_eq!(decimals_of(f64::from(1.0005_f32)), Some(4));
        assert_eq!(decimals_of(1e-9), None);
        for (number, decimals) in [(4_194_304.5_f32, 1), (2_097_152.25, 2), (100_000.01, 2)] {
            assert_eq!(decimals_of(f64::from(number)), Some(decimals), "{number}");
        }
        for (number, decimals) in [(-200_000.2_f32, 1), (600_000.1, 1), (0.3 - 0.2, 1)] {
            assert_eq!(decimals_of(f64::from(number)), Some(decimals), "{number}");
        }
    }

    #[test]
    fn a_large_minimum_with_a_short_decimal_keeps_round_grid_points() {
        for min in [-200_000.2, -150_000.1] {
            let range = range(min, 10.0, 0.1);
            assert_eq!(range.snap(0.0), 0.0, "{min}");
            assert_eq!(range.snap(0.5), 0.5, "{min}");
        }
    }

    #[test]
    fn a_computed_step_counts_as_its_short_decimal() {
        assert_eq!(range(-1.0, 1.0, 0.3 - 0.2).snap(0.0), 0.0);
    }

    #[test]
    #[expect(clippy::excessive_precision, reason = "the exact `f32` values")]
    fn a_large_fractional_minimum_keeps_its_grid() {
        let upper = range(4_194_304.5, 4_194_310.5, 1.0);
        assert_eq!(upper.snap(4_194_306.5), 4_194_306.5);
        assert_eq!(upper.step_up(4_194_304.5), Some(4_194_305.5));
        assert_eq!(upper.step_down(4_194_306.5), Some(4_194_305.5));
        let across_zero = range(-2_097_152.25, 2.0, 1.0);
        assert_eq!(across_zero.snap(-0.3), -0.25);
        assert_eq!(across_zero.step_up(-1.25), Some(-0.25));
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
    fn a_very_wide_range_steps_from_zero() {
        for (bound, step) in [(f32::MAX, 1.0), (f32::MAX, 0.5), (1e18, 1.0), (1e16, 1.0)] {
            let range = range(-bound, bound, step);
            assert_eq!(range.step_up(0.0), Some(step), "{bound} by {step}");
            assert_eq!(range.step_down(0.0), Some(-step), "{bound} by {step}");
        }
    }

    #[test]
    fn a_value_off_the_grid_of_a_wide_range_keeps_its_offset() {
        for (min, max, step, value, up, down) in [
            (0.0, 1e6, 1.0, 5.2, 6.2, 4.2),
            (-1e6, 1e6, 0.1, 0.02, 0.12, -0.08),
            (0.0, 1000.0, 0.001, 5.0002, 5.0012, 4.9992),
        ] {
            let range = range(min, max, step);
            assert_eq!(range.step_up(value), Some(up), "{value} by {step}");
            assert_eq!(range.step_down(value), Some(down), "{value} by {step}");
        }
    }

    #[test]
    fn a_step_without_short_decimals_reaches_both_bounds() {
        for (min, max, parts) in [
            (0.0, 100.0, 6.0_f32),
            (0.0, 100.0, 12.0),
            (0.0, 100.0, 18.0),
            (-1.0, 1.0, 31.0),
        ] {
            let range = range(min, max, (max - min) / parts);
            let (mut value, mut steps) = (min, 0);
            while let Some(next) = range.step_up(value) {
                (value, steps) = (next, steps + 1);
            }
            assert_eq!((value, steps), (max, parts as i32), "up {parts}");
            while let Some(next) = range.step_down(value) {
                (value, steps) = (next, steps - 1);
            }
            assert_eq!((value, steps), (min, 0), "down {parts}");
            assert_eq!(range.snap(max), max, "snap {parts}");
        }
    }

    #[test]
    fn a_step_at_the_f32_spacing_leaves_a_value_where_it_is() {
        let range = range(-1_352_857.1, 4.2e10, 0.25);
        assert_eq!(range.snap(4_080_000.0), 4_080_000.0);
    }

    #[test]
    fn a_snapped_value_snaps_to_itself_where_the_step_nears_the_precision() {
        for (min, max, step, near) in [
            (-1_352_857.1, 4.2e10, 0.25, 4_080_000.0),
            (5_804_687.5, 5_804_696.5, 1.0, 5_804_686.0),
            (-1.241_514e9, 4_980_736.0, 2.980_232_2e-7, -2.156_250_2),
            (-7.041_746_7e12, 9.313_226e-10, 5.859_375e-4, -8_191.999),
            (-395_900.44, -395_900.3, 2.348_810_2e8, f32::NEG_INFINITY),
            (32.0, 32.000_008, 8.589_935e9, f32::NAN),
        ] {
            let range = range(min, max, step);
            let (mut below, mut above): (f32, f32) = (near, near);
            for _ in 0..64 {
                for value in [below, above] {
                    let once = range.snap(value);
                    assert_eq!(range.snap(once), once, "{value} in {range:?}");
                }
                (below, above) = (below.next_down(), above.next_up());
            }
        }
    }

    #[test]
    fn a_range_without_a_step_cannot_step() {
        let range = StepRange::new(0.0, 1.0).unwrap();
        assert_eq!(range.step_up(0.5), None);
        assert_eq!(range.step_down(0.5), None);
    }
}
