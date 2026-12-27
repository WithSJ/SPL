# SPL package registry

Published with SPM (see ../SPM.md). Inspect any package with
`spm --registry packages info NAME`.

| Package | Version | Summary |
| --- | --- | --- |
| fixed | 0.1.0 | Fixed-point decimals, raw `i64` = value x 10000: `mul div sqrt lerp floor clamp text`. `mul` traps (checked) when the exact product exceeds about 9.2e10, e.g. 300000 x 300000. |
| vec3 | 0.1.0 | Record `V` of three fixed-point numbers: `add sub mul scale neg dot cross norm unit lerp reflect text`. |
| ppm | 0.1.0 | Plain-text PPM (P3) images from fixed-point colours in 0..1: `header pixel byte gamma image`. |

Why fixed point: SPL20 `f64` has no literals, cannot be a record field and every
operation returns `res f64`, so a vector type over `f64` is not expressible and
float code is several times longer. Checked `i64` fixed point keeps the code
short and traps on overflow instead of silently losing precision.

To publish a version, add `NAME/VERSION/spl.package` plus its sources, add a
case to `examples/projects/pkg-selftest`, and never change a published version.
