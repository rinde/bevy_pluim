# `step_range.rs`

Crate-private bounds and step that `Slider` and a float `Value` snap and step within.

Read this before changing `src/step_range.rs`. When the module's behavior changes, update this file in the same PR.

## Details

`StepRange::new(min, max)` takes finite bounds with `min <= max`, and `with_step` a finite step above zero; `RangeError` says which was broken, and `Slider` and `FloatValue` turn it into their own error. The public types keep their own fields and build a `StepRange` from them.

Grid points count from `min`, are computed in `f64` and rounded to the decimals of the step and the minimum (when both take six or fewer), so a step of 0.1 gives round tenths and reaches a bound on the grid exactly.

`snap` (the slider's `Slider::snap` and a float stepper's scrub) clamps and moves to the nearest grid point; a non-finite value gives `min`.

`step_up` and `step_down` (a float stepper's buttons and arrow keys) move a value on the grid to the neighboring point. "On the grid" is judged by the value's own precision (a few `f32` units of it, with a floor of `step` / 100000 near 0), not by the width of the range, so a typed value off the grid moves by the step and keeps its offset in a wide range too. Where the minimum is so much larger than the value that `f64` cannot resolve the grid there (an "unbounded" `f32::MIN..f32::MAX`), the value moves by the step.

A grid point or step result within rounding error of a bound, on either side, is that bound, so a step such as 100 / 6 still reaches 100. A bound farther off the grid is not clamped to: `step_up` and `step_down` return `None` if the result would pass it or not move the value.

The unit tests are in the module; the four step sizes that reach both bounds are in `numeric_stepper.rs`.
