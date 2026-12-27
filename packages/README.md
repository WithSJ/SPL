# SPL package registry

Published with SPM (see ../SPM.md). Inspect any package with
`spm --registry packages info NAME`.

| Package | Version | Summary |
| --- | --- | --- |
| fixed | 0.1.0 | Fixed-point decimals, raw `i64` = value x 10000: `mul div sqrt lerp floor clamp text`. `mul` traps (checked) when the exact product exceeds about 9.2e10, e.g. 300000 x 300000. |
| vec3 | 0.1.0 | Record `V` of three fixed-point numbers: `add sub mul scale neg dot cross norm unit lerp reflect text`. |
| ppm | 0.1.0 | Plain-text PPM (P3) images from fixed-point colours in 0..1: `header pixel byte gamma image`. |
| sort | 0.2.0 | Sort and search `[i64]`: `asc desc uniq rev is_asc insert rank`. Stable merge sort for up to 65,536 items (0.1.0 used insertion). |
| rand | 0.1.0 | Deterministic random numbers (Park-Miller): `seed next int unit states ints`. The state is the number; not for secrets. |
| strx | 0.1.0 | Text helpers: `repeat pad_left pad_right replace find count upper lower reverse words lines capitalize` (case changes ASCII only). |
| json | 0.1.0 | Build JSON text: `str num bool null arr obj strs nums`; `obj` takes `[key value ...]` with plain keys and rendered values. |
| stats | 0.2.0 | Statistics of `[i64]` with fixed-point results: `total low high mean median variance stddev` (population variance; `opt` when empty). |
| gui | 0.1.0 | Native windows for SPL23 programs with `init`, `view` and `update`: labels, buttons, inputs, lists, sliders, rows, grids. See `docs/GUI.md`. |

Why fixed point: SPL20 `f64` has no literals, cannot be a record field and every
operation returns `res f64`, so a vector type over `f64` is not expressible and
float code is several times longer. Checked `i64` fixed point keeps the code
short and traps on overflow instead of silently losing precision.

To publish a version, add `NAME/VERSION/spl.package` plus its sources with a
`#:` package line and a `#:` line before every export, add a case to a selftest
project, regenerate `llms.txt` (`spm guide` then `spm --registry packages
index`), and never change a published version.
