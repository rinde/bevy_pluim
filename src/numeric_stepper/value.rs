//! The stepper's value types: bounded, stepped numbers and the event of a user's step.

use bevy::prelude::*;

use crate::step_range::{RangeError, StepRange};

/// The steps Page Up and Page Down move by.
const PAGE_STEPS: u8 = 10;

/// Why a [`Value`], [`UIntValue`] or [`FloatValue`] could not be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueError {
    /// The minimum is above the maximum.
    MinAboveMax,
    /// An integer step is zero.
    ZeroStep,
    /// A float step is not finite or not greater than zero.
    InvalidStep,
    /// A float initial value, minimum or maximum is NaN or infinite.
    NotFinite,
}

impl std::fmt::Display for ValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::MinAboveMax => "the minimum is above the maximum",
            Self::ZeroStep => "the step is zero",
            Self::InvalidStep => "the step is not a finite number above zero",
            Self::NotFinite => "the value or a bound is not finite",
        })
    }
}

impl std::error::Error for ValueError {}

impl From<RangeError> for ValueError {
    fn from(error: RangeError) -> Self {
        match error {
            RangeError::NonFiniteBound => Self::NotFinite,
            RangeError::ReversedBounds => Self::MinAboveMax,
            RangeError::InvalidStep => Self::InvalidStep,
        }
    }
}

/// A number with bounds and a step size.
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
#[type_path = "bevy_pluim::numeric_stepper"]
pub enum Value {
    /// A floating point value.
    F32(FloatValue),
    /// An unsigned 8-bit value.
    U8(UIntValue<u8>),
    /// An unsigned 16-bit value.
    U16(UIntValue<u16>),
    /// An unsigned 32-bit value.
    U32(UIntValue<u32>),
}

impl Value {
    /// A `u8` value starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::ZeroStep`] if `step` is zero.
    pub fn new_u8(initial_value: u8, min: u8, max: u8, step: u8) -> Result<Self, ValueError> {
        UIntValue::new(initial_value, min, max, step).map(Self::U8)
    }

    /// A `u16` value starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::ZeroStep`] if `step` is zero.
    pub fn new_u16(initial_value: u16, min: u16, max: u16, step: u16) -> Result<Self, ValueError> {
        UIntValue::new(initial_value, min, max, step).map(Self::U16)
    }

    /// A `u32` value starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::ZeroStep`] if `step` is zero.
    pub fn new_u32(initial_value: u32, min: u32, max: u32, step: u32) -> Result<Self, ValueError> {
        UIntValue::new(initial_value, min, max, step).map(Self::U32)
    }

    /// An `f32` value starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::NotFinite`] if the value or a bound is NaN or infinite,
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::InvalidStep`] if `step` is not
    /// finite and above zero.
    pub fn new_f32(initial_value: f32, min: f32, max: f32, step: f32) -> Result<Self, ValueError> {
        FloatValue::new(initial_value, min, max, step).map(Self::F32)
    }

    /// Adds one step. Returns `false`, leaving the value as it is, if that would pass the
    /// maximum, overflow, or (for a float) not change the value. A float on a step from the
    /// minimum moves to the next one, free of accumulated rounding error.
    pub fn increment(&mut self) -> bool {
        match self {
            Self::F32(float_value) => float_value.increment(),
            Self::U8(uint_value) => uint_value.increment(),
            Self::U16(uint_value) => uint_value.increment(),
            Self::U32(uint_value) => uint_value.increment(),
        }
    }

    /// Subtracts one step. Returns `false`, leaving the value as it is, if that would pass the
    /// minimum, overflow, or (for a float) not change the value.
    pub fn decrement(&mut self) -> bool {
        match self {
            Self::F32(float_value) => float_value.decrement(),
            Self::U8(uint_value) => uint_value.decrement(),
            Self::U16(uint_value) => uint_value.decrement(),
            Self::U32(uint_value) => uint_value.decrement(),
        }
    }

    /// Moves ten steps up or down, stopping at the bound. Returns whether the value changed.
    pub(super) fn page(&mut self, up: bool) -> bool {
        match self {
            Self::F32(float_value) => float_value.page(up),
            Self::U8(uint_value) => uint_value.page(up),
            Self::U16(uint_value) => uint_value.page(up),
            Self::U32(uint_value) => uint_value.page(up),
        }
    }

    /// Moves to the maximum or the minimum. Returns whether the value changed.
    pub(super) fn jump(&mut self, to_max: bool) -> bool {
        let (_, min, max, _) = self.numbers();
        self.set_number(if to_max { max } else { min }, false)
    }

    /// Whether [`Self::increment`] would change the value.
    #[must_use]
    pub fn can_increment(&self) -> bool {
        let mut stepped = *self;
        stepped.increment()
    }

    /// Whether [`Self::decrement`] would change the value.
    #[must_use]
    pub fn can_decrement(&self) -> bool {
        let mut stepped = *self;
        stepped.decrement()
    }

    /// How far the value is between its bounds: 0 at the minimum, 1 at the maximum (0 when the
    /// bounds are equal).
    #[must_use]
    pub fn fraction(&self) -> f64 {
        let (now, min, max, _) = self.numbers();
        if max > min {
            ((now - min) / (max - min)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Moves the value to `fraction` of the way between its bounds, snapped to the step from the
    /// minimum. Returns whether the value changed.
    pub(super) fn set_fraction(&mut self, fraction: f64) -> bool {
        let (_, min, max, _) = self.numbers();
        self.set_number(fraction.clamp(0.0, 1.0).mul_add(max - min, min), true)
    }

    /// Sets the value to `number`, clamped to the bounds, rounded for an integer and, with
    /// `snap`, moved to the nearest step from the minimum. Returns whether the value changed.
    #[expect(
        clippy::cast_sign_loss,
        reason = "the number is clamped to the bounds, which an unsigned integer keeps at or above 0"
    )]
    pub(super) fn set_number(&mut self, number: f64, snap: bool) -> bool {
        let (_, min, max, step) = self.numbers();
        if !number.is_finite() {
            return false;
        }
        let mut number = number.clamp(min, max);
        // A float snaps through its `StepRange`.
        if snap && !matches!(self, Self::F32(_)) {
            number = ((number - min) / step)
                .round()
                .mul_add(step, min)
                .clamp(min, max);
        }
        macro_rules! set_uint {
            ($v:expr, $ty:ty) => {{
                let new = (number.round() as $ty).clamp($v.min, $v.max);
                let changed = new != $v.value;
                $v.value = new;
                changed
            }};
        }
        match self {
            Self::F32(v) => {
                let new = if snap {
                    v.range().map_or(v.value, |range| range.snap(number as f32))
                } else {
                    (number as f32).clamp(v.min, v.max)
                };
                let changed = new.total_cmp(&v.value).is_ne();
                v.value = new;
                changed
            }
            Self::U8(v) => set_uint!(v, u8),
            Self::U16(v) => set_uint!(v, u16),
            Self::U32(v) => set_uint!(v, u32),
        }
    }

    /// The value as the number typed into the editor shows it: every digit, no unit.
    pub(super) fn edit_text(&self) -> String {
        match self {
            Self::F32(v) => v.value.to_string(),
            Self::U8(v) => v.value.to_string(),
            Self::U16(v) => v.value.to_string(),
            Self::U32(v) => v.value.to_string(),
        }
    }

    /// The value, minimum, maximum and step as `f64`s.
    pub(super) fn numbers(&self) -> (f64, f64, f64, f64) {
        match self {
            Self::F32(v) => (
                f64::from(v.value),
                f64::from(v.min),
                f64::from(v.max),
                f64::from(v.step),
            ),
            Self::U8(v) => (
                f64::from(v.value),
                f64::from(v.min),
                f64::from(v.max),
                f64::from(v.step),
            ),
            Self::U16(v) => (
                f64::from(v.value),
                f64::from(v.min),
                f64::from(v.max),
                f64::from(v.step),
            ),
            Self::U32(v) => (
                f64::from(v.value),
                f64::from(v.min),
                f64::from(v.max),
                f64::from(v.step),
            ),
        }
    }

    /// The value as an `f32`, if it is one.
    #[must_use]
    pub const fn as_f32(&self) -> Option<f32> {
        match self {
            Self::F32(float_value) => Some(float_value.value),
            _ => None,
        }
    }

    /// The value as an `u8`, if it is one.
    #[must_use]
    pub const fn as_u8(&self) -> Option<u8> {
        match self {
            Self::U8(uint_value) => Some(uint_value.value),
            _ => None,
        }
    }

    /// The value as an `u16`, if it is one.
    #[must_use]
    pub const fn as_u16(&self) -> Option<u16> {
        match self {
            Self::U16(uint_value) => Some(uint_value.value),
            _ => None,
        }
    }

    /// The value as an `u32`, if it is one.
    #[must_use]
    pub const fn as_u32(&self) -> Option<u32> {
        match self {
            Self::U32(uint_value) => Some(uint_value.value),
            _ => None,
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::F32(float_value) => write!(f, "{:.1}", float_value.value),
            Self::U8(uint_value) => write!(f, "{}", uint_value.value),
            Self::U16(uint_value) => write!(f, "{}", uint_value.value),
            Self::U32(uint_value) => write!(f, "{}", uint_value.value),
        }
    }
}

/// Triggered on the entity holding a [`Value`] after the user moved it with a stepper button or
/// a key. Not triggered when the stepper spawns or the app sets the value.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct ValueChange {
    /// The entity holding the [`Value`].
    pub entity: Entity,
    /// The new value.
    pub value: Value,
}

/// A float with bounds and a step size, built only by [`Self::new`].
#[derive(Debug, Clone, Copy, Reflect)]
#[type_path = "bevy_pluim::numeric_stepper"]
pub struct FloatValue {
    value: f32,
    min: f32,
    max: f32,
    step: f32,
}

impl FloatValue {
    /// A float starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::NotFinite`] if the value or a bound is NaN or infinite,
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::InvalidStep`] if `step` is not
    /// finite and above zero.
    pub fn new(initial_value: f32, min: f32, max: f32, step: f32) -> Result<Self, ValueError> {
        if !initial_value.is_finite() {
            return Err(ValueError::NotFinite);
        }
        StepRange::new(min, max)?.with_step(step)?;
        Ok(Self {
            value: initial_value.clamp(min, max),
            min,
            max,
            step,
        })
    }

    /// The current value.
    #[must_use]
    pub const fn value(&self) -> f32 {
        self.value
    }

    /// The lowest value.
    #[must_use]
    pub const fn min(&self) -> f32 {
        self.min
    }

    /// The highest value.
    #[must_use]
    pub const fn max(&self) -> f32 {
        self.max
    }

    /// The amount one press adds or subtracts.
    #[must_use]
    pub const fn step(&self) -> f32 {
        self.step
    }

    fn range(&self) -> Result<StepRange, RangeError> {
        StepRange::new(self.min, self.max)?.with_step(self.step)
    }

    fn increment(&mut self) -> bool {
        self.move_to(
            self.range()
                .ok()
                .and_then(|range| range.step_up(self.value)),
        )
    }

    fn decrement(&mut self) -> bool {
        self.move_to(
            self.range()
                .ok()
                .and_then(|range| range.step_down(self.value)),
        )
    }

    fn page(&mut self, up: bool) -> bool {
        let steps = f32::from(PAGE_STEPS);
        let steps = if up { steps } else { -steps };
        self.move_to(
            self.range()
                .ok()
                .and_then(|range| range.step_by(self.value, steps)),
        )
    }

    const fn move_to(&mut self, value: Option<f32>) -> bool {
        let Some(value) = value else {
            return false;
        };
        self.value = value;
        true
    }
}

/// An unsigned integer with bounds and a step size, built only by [`Self::new`].
#[derive(Debug, Clone, Copy, Reflect)]
#[type_path = "bevy_pluim::numeric_stepper"]
pub struct UIntValue<T> {
    value: T,
    min: T,
    max: T,
    step: T,
}

impl<T: UInt> UIntValue<T> {
    /// An integer starting at `initial_value` (clamped to the range), between `min` and `max`,
    /// moving by `step`.
    ///
    /// # Errors
    /// [`ValueError::MinAboveMax`] if `min > max`, [`ValueError::ZeroStep`] if `step` is zero.
    pub fn new(initial_value: T, min: T, max: T, step: T) -> Result<Self, ValueError> {
        if min > max {
            return Err(ValueError::MinAboveMax);
        }
        if step.is_zero() {
            return Err(ValueError::ZeroStep);
        }
        Ok(Self {
            value: initial_value.clamp(min, max),
            min,
            max,
            step,
        })
    }

    /// The current value.
    #[must_use]
    pub const fn value(&self) -> T {
        self.value
    }

    /// The lowest value.
    #[must_use]
    pub const fn min(&self) -> T {
        self.min
    }

    /// The highest value.
    #[must_use]
    pub const fn max(&self) -> T {
        self.max
    }

    /// The amount one press adds or subtracts.
    #[must_use]
    pub const fn step(&self) -> T {
        self.step
    }

    fn increment(&mut self) -> bool {
        let new_value = self.value.checked_add(self.step);
        if let Some(new_value) = new_value
            && new_value <= self.max
        {
            self.value = new_value;
            return true;
        }
        false
    }

    fn decrement(&mut self) -> bool {
        let new_value = self.value.checked_sub(self.step);
        if let Some(new_value) = new_value
            && new_value >= self.min
        {
            self.value = new_value;
            return true;
        }
        false
    }

    fn page(&mut self, up: bool) -> bool {
        let before = self.value;
        for _ in 0..PAGE_STEPS {
            let stepped = if up {
                self.increment()
            } else {
                self.decrement()
            };
            if !stepped {
                self.value = if up { self.max } else { self.min };
                break;
            }
        }
        self.value != before
    }
}

/// An unsigned integer type usable in a [`UIntValue`].
pub trait UInt: Sized + Ord + Copy {
    /// Whether this is zero.
    fn is_zero(self) -> bool;
    /// Adds, or `None` on overflow.
    fn checked_add(self, rhs: Self) -> Option<Self>;
    /// Subtracts, or `None` on underflow.
    fn checked_sub(self, rhs: Self) -> Option<Self>;
}

macro_rules! impl_uint {
    ($($i:ty),+ $(,)?) => {
        $(
            impl UInt for $i {
                fn is_zero(self) -> bool {
                    self == 0
                }
                fn checked_add(self, rhs: Self) -> Option<Self> {
                    self.checked_add(rhs)
                }
                fn checked_sub(self, rhs: Self) -> Option<Self> {
                    self.checked_sub(rhs)
                }
            }

        )+
    };
}
impl_uint!(u8, u16, u32, u64);

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests may abort loudly")]
mod tests {
    use super::*;

    macro_rules! integer_tests {
        ($($name:ident: $ty:ty, $new:ident, $as:ident;)+) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(Value::$new(1, 5, 4, 1).unwrap_err(), ValueError::MinAboveMax);
                    assert_eq!(Value::$new(1, 0, 4, 0).unwrap_err(), ValueError::ZeroStep);
                    assert_eq!(Value::$new(1, 5, 4, 0).unwrap_err(), ValueError::MinAboveMax);
                    assert_eq!(Value::$new(0, 2, 4, 1).unwrap().$as(), Some(2));
                    assert_eq!(Value::$new(9, 2, 4, 1).unwrap().$as(), Some(4));
                    for value in [Value::$new(3, 3, 3, 1).unwrap(), Value::$new(1, 0, 2, 5).unwrap()] {
                        assert!(!value.can_increment() && !value.can_decrement());
                        let mut stepped = value;
                        assert!(!stepped.increment() && !stepped.decrement());
                        assert_eq!(stepped.$as(), value.$as());
                    }
                    let mut top = Value::$new(<$ty>::MAX, 0, <$ty>::MAX, 2).unwrap();
                    assert!(!top.increment() && top.$as() == Some(<$ty>::MAX));
                    assert!(top.decrement() && top.$as() == Some(<$ty>::MAX - 2));
                    let mut bottom = Value::$new(1, 0, <$ty>::MAX, 2).unwrap();
                    assert!(!bottom.decrement() && bottom.$as() == Some(1));
                }
            )+
        };
    }

    integer_tests! {
        a_u8_value_is_validated_clamped_and_steps_checked: u8, new_u8, as_u8;
        a_u16_value_is_validated_clamped_and_steps_checked: u16, new_u16, as_u16;
        a_u32_value_is_validated_clamped_and_steps_checked: u32, new_u32, as_u32;
    }

    #[test]
    fn a_float_value_rejects_non_finite_numbers_and_bad_steps() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                Value::new_f32(bad, 0.0, 1.0, 0.1).unwrap_err(),
                ValueError::NotFinite
            );
            assert_eq!(
                Value::new_f32(0.5, bad, 1.0, 0.1).unwrap_err(),
                ValueError::NotFinite
            );
            assert_eq!(
                Value::new_f32(0.5, 0.0, bad, 0.1).unwrap_err(),
                ValueError::NotFinite
            );
            assert_eq!(
                Value::new_f32(0.5, 0.0, 1.0, bad).unwrap_err(),
                ValueError::InvalidStep
            );
        }
        for step in [0.0, -0.0, -1.0] {
            assert_eq!(
                Value::new_f32(0.5, 0.0, 1.0, step).unwrap_err(),
                ValueError::InvalidStep
            );
        }
        assert_eq!(
            Value::new_f32(0.5, 2.0, 1.0, 0.1).unwrap_err(),
            ValueError::MinAboveMax
        );
        assert!(FloatValue::new(0.5, 0.0, 1.0, f32::MIN_POSITIVE).is_ok());
    }

    #[test]
    fn a_float_value_is_clamped_and_equal_or_oversized_ranges_cannot_step() {
        assert_eq!(
            Value::new_f32(-3.0, 0.0, 1.0, 0.5).unwrap().as_f32(),
            Some(0.0)
        );
        assert_eq!(
            Value::new_f32(3.0, 0.0, 1.0, 0.5).unwrap().as_f32(),
            Some(1.0)
        );
        for value in [
            Value::new_f32(2.0, 2.0, 2.0, 0.5).unwrap(),
            Value::new_f32(0.5, 0.0, 1.0, 4.0).unwrap(),
        ] {
            assert!(!value.can_increment() && !value.can_decrement());
        }
        let mut value = Value::new_f32(0.0, 0.0, 1.0, 0.5).unwrap();
        assert!(value.increment() && value.increment() && !value.increment());
        assert_eq!(value.as_f32(), Some(1.0));
        assert!(value.decrement());
        assert_eq!(value.as_f32(), Some(0.5));
    }

    #[test]
    fn a_float_step_that_rounds_to_the_same_value_is_not_a_step() {
        // 1e8 + 1 is 1e8 in f32, so the step changes nothing in either direction.
        let value = Value::new_f32(1.0e8, 0.0, 2.0e8, 1.0).unwrap();
        assert!(!value.can_increment() && !value.can_decrement());
        let mut stepped = value;
        assert!(!stepped.increment() && !stepped.decrement());
        assert_eq!(stepped.as_f32(), Some(1.0e8));
    }

    #[test]
    fn a_float_step_that_overflows_is_not_a_step() {
        let mut value = Value::new_f32(f32::MAX, -f32::MAX, f32::MAX, f32::MAX).unwrap();
        assert!(!value.increment());
        assert_eq!(value.as_f32(), Some(f32::MAX));
        assert!(value.decrement());
        assert_eq!(value.as_f32(), Some(0.0));
        let mut low = Value::new_f32(-f32::MAX, -f32::MAX, f32::MAX, f32::MAX).unwrap();
        assert!(!low.decrement());
    }

    #[test]
    fn a_value_shows_integers_whole_and_floats_with_one_decimal() {
        assert_eq!(Value::new_u8(7, 0, 9, 1).unwrap().to_string(), "7");
        assert_eq!(Value::new_u16(700, 0, 900, 1).unwrap().to_string(), "700");
        assert_eq!(
            Value::new_u32(70_000, 0, 90_000, 1).unwrap().to_string(),
            "70000"
        );
        assert_eq!(
            Value::new_f32(0.25, 0.0, 1.0, 0.25).unwrap().to_string(),
            "0.2"
        );
        assert_eq!(
            Value::new_f32(0.35, 0.0, 1.0, 0.25).unwrap().to_string(),
            "0.3"
        );
        assert_eq!(
            Value::new_f32(2.0, 0.0, 5.0, 1.0).unwrap().to_string(),
            "2.0"
        );
        assert_eq!(
            Value::new_f32(-1.46, -5.0, 5.0, 1.0).unwrap().to_string(),
            "-1.5"
        );
    }

    #[test]
    fn repeated_float_steps_reach_both_bounds_exactly() {
        for (max, step, steps) in [
            (1.0, 0.1, 10),
            (2.0, 0.1, 20),
            (10.0, 0.1, 100),
            (1.0, 0.05, 20),
        ] {
            let mut value = Value::new_f32(0.0, 0.0, max, step).unwrap();
            let grid: Vec<f32> = (0..=steps)
                .map(|i| (f64::from(i) * f64::from(max) / f64::from(steps)) as f32)
                .collect();
            let mut up = vec![0.0];
            while value.increment() {
                up.extend(value.as_f32());
            }
            assert_eq!(up, grid, "up to {max} by {step}");
            let mut down = vec![max];
            while value.decrement() {
                down.extend(value.as_f32());
            }
            down.reverse();
            assert_eq!(down, grid, "down from {max} by {step}");
        }
    }

    #[test]
    fn a_typed_float_off_the_step_is_kept_and_steps_from_there() {
        let mut value = Value::new_f32(0.0, 0.0, 1.0, 0.1).unwrap();
        assert!(value.set_number(0.55, false));
        assert_eq!(value.as_f32(), Some(0.55));
        assert!(value.increment());
        assert_eq!(value.as_f32(), Some(0.65));
    }

    #[test]
    fn stepping_up_and_down_a_float_stays_inside_the_range() {
        let mut value = Value::new_f32(0.0, 0.0, 1.0, 0.1).unwrap();
        for _ in 0..30 {
            value.increment();
            let now = value.as_f32().unwrap();
            assert!((0.0..=1.0).contains(&now), "{now}");
        }
        for _ in 0..30 {
            value.decrement();
            let now = value.as_f32().unwrap();
            assert!((0.0..=1.0).contains(&now), "{now}");
        }
    }

    #[test]
    fn a_step_larger_than_the_range_cannot_step_any_value_type() {
        for mut value in [
            Value::new_u8(2, 1, 3, 200).unwrap(),
            Value::new_u16(2, 1, 3, 60_000).unwrap(),
            Value::new_u32(2, 1, 3, 4_000_000_000).unwrap(),
            Value::new_f32(2.0, 1.0, 3.0, 10.0).unwrap(),
        ] {
            assert!(!value.can_increment() && !value.can_decrement());
            assert!(!value.increment() && !value.decrement());
        }
    }

    #[test]
    fn an_integer_value_steps_exactly_to_both_limits_and_back() {
        let mut value = Value::new_u8(8, 5, 11, 3).unwrap();
        assert!(value.increment() && value.as_u8() == Some(11));
        assert!(!value.can_increment() && value.can_decrement());
        assert!(value.decrement() && value.decrement() && value.as_u8() == Some(5));
        assert!(!value.can_decrement() && value.can_increment());
        let mut short = Value::new_u8(5, 5, 10, 3).unwrap();
        assert!(short.increment() && !short.increment() && short.as_u8() == Some(8));
    }

    #[test]
    fn a_wide_integer_step_that_overflows_or_underflows_changes_nothing() {
        let mut high = UIntValue::<u8>::new(250, 0, 255, 10).unwrap();
        assert!(!high.increment() && high.value() == 250);
        let mut low = UIntValue::<u8>::new(5, 0, 255, 10).unwrap();
        assert!(!low.decrement() && low.value() == 5);
        assert!(u8::MAX.checked_add(1).is_none() && 0_u32.checked_sub(1).is_none());
        assert!(UInt::checked_add(250_u8, 10).is_none() && UInt::checked_sub(5_u8, 10).is_none());
    }

    #[test]
    fn a_value_error_has_a_message() {
        assert_eq!(ValueError::ZeroStep.to_string(), "the step is zero");
        let error: &dyn std::error::Error = &ValueError::MinAboveMax;
        assert!(!error.to_string().is_empty());
    }

    #[test]
    fn a_value_knows_how_far_it_is_between_its_bounds() {
        assert!((Value::new_u8(5, 0, 10, 1).unwrap().fraction() - 0.5).abs() < 1e-9);
        assert!(Value::new_u8(0, 0, 10, 1).unwrap().fraction().abs() < 1e-9);
        assert!((Value::new_f32(15.0, 5.0, 15.0, 0.5).unwrap().fraction() - 1.0).abs() < 1e-9);
        assert!(Value::new_u8(3, 3, 3, 1).unwrap().fraction().abs() < 1e-9);
    }

    #[test]
    fn scrubbing_snaps_to_the_step_and_stays_inside_the_bounds() {
        let mut value = Value::new_u32(1, 0, 10, 2).unwrap();
        assert!(value.set_fraction(0.33));
        assert_eq!(value.to_string(), "4");
        assert!(!value.set_fraction(0.35), "the same step is no change");
        assert!(value.set_fraction(7.0));
        assert_eq!(value.to_string(), "10");
        assert!(value.set_fraction(-3.0));
        assert_eq!(value.to_string(), "0");
        let mut float = Value::new_f32(10.0, 5.0, 15.0, 0.5).unwrap();
        assert!(float.set_fraction(0.26));
        assert_eq!(float.to_string(), "7.5");
    }

    #[test]
    fn a_typed_number_is_clamped_and_a_non_number_changes_nothing() {
        let mut value = Value::new_u8(5, 2, 8, 2).unwrap();
        assert!(
            value.set_number(7.0, false),
            "typing is not snapped to the step"
        );
        assert_eq!(value.to_string(), "7");
        assert!(value.set_number(100.0, false));
        assert_eq!(value.to_string(), "8");
        assert!(value.set_number(-4.0, false));
        assert_eq!(value.to_string(), "2");
        assert!(!value.set_number(f64::NAN, false));
        assert!(!value.set_number(f64::INFINITY, false));
        assert_eq!(value.to_string(), "2");
    }
}
