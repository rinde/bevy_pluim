# `step_range.rs`

Crate-private bounds and step that `Slider` and a float `Value` snap and step within.

Read this before changing `src/step_range.rs`. When the module's behavior changes, update this file in the same PR.

## Behavior

- `StepRange::new(min, max)` takes finite bounds with `min <= max`; `with_step` a finite step above zero. `RangeError` says which was broken; `Slider` and `FloatValue` turn it into their own errors and keep their own fields.
- Grid points count from `min`, computed in `f64` and rounded to the decimals of step and minimum (when both take six or fewer), so a step of 0.1 gives round tenths and reaches a bound exactly. A number's decimals are the fewest that read back as the same `f32` (so `-200000.2` has one), or one more if that writes the value exactly (`2097152.25`, not `2097152.3`); a number that none reads back, such as `0.3 - 0.2`, may miss its decimal by the `f32` error.
- `snap` (slider and float stepper scrub) clamps to the nearest grid point; non-finite gives `min`.
- `step_up` / `step_down` (float stepper buttons and arrows) move a grid value to its neighbor.

## Edge cases

- Snapping a snapped value returns it: a value that a neighboring grid point already rounds to stays, as does the minimum.
- Where the step is no larger than the `f32` spacing at the value (plus the `f64` error of a far larger `min`), every value counts as on the grid and `snap` only clamps it.
- "On the grid" is judged by the value's own precision (a few `f32` units, floor `step` / 100000 near 0), not the range width, so a typed off-grid value keeps its offset in a wide range too.
- Where `min` is so much larger than the value that `f64` cannot resolve the grid (`f32::MIN..f32::MAX`), the value moves by the step.
- A result within rounding error of a bound is that bound, so a step of 100 / 6 reaches 100. A bound farther off the grid is not clamped to: the step returns `None` when it would pass a bound or not move the value.

## Tests

- Unit tests in the module, extreme ranges included; the four step sizes that reach both bounds are in `numeric_stepper/value.rs`.
