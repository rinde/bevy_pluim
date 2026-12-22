# `step_range.rs`

Crate-private bounds and step that `Slider` and a float `Value` snap and step within.

Read this before changing `src/step_range.rs`. When the module's behavior changes, update this file in the same PR.

## Details

`StepRange::new(min, max)` takes finite bounds with `min <= max`, and `with_step` a finite step above zero; `RangeError` says which was broken, and `Slider` and `FloatValue` turn it into their own error. The public types keep their own fields and build a `StepRange` from them.

Grid points count from `min`, are computed in `f64` and rounded to the decimals of the step and the minimum (when both take six or fewer), so a step of 0.1 gives round tenths and reaches a bound on the grid exactly.

`snap` (the slider's `Slider::snap` and a float stepper's scrub) clamps and moves to the nearest grid point; a non-finite value gives `min`.

`step_up` and `step_down` (a float stepper's buttons and arrow keys) move a value on the grid, up to a few `f32` units of rounding error, to the neighboring point. A value off the grid, such as a typed one, moves by the step and keeps its offset. Both return `None` if the result would pass a bound or not move the value: a bound off the grid is not clamped to.

The unit tests are in the module; the four step sizes that reach both bounds are in `numeric_stepper.rs`.
