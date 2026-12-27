# Ray tracer in SPL23 (floats + let)

The same renderer as `../raytracer` (SPL20, fixed point, three packages),
rewritten in one SPL23 file with `f64` literals, trapping float operators,
`f64` record fields and `let`. Its output is byte-identical to the Python and
Rust versions in `benchmarks/raytracer`.

| Source | lines | lexemes | 320x240 |
| --- | --- | --- | --- |
| SPL23, one file | 35 | 1349 | 59 ms |
| SPL20 app + fixed/vec3/ppm | 132 | 2284 | 79 ms |
| Python | 72 | 1360 | 1802 ms |
| Rust | 94 | 1898 | 26 ms |

Run from this directory with a built compiler:

```sh
spl --refine project test
spl --refine project build
./build/raytracer23.exe --output render.ppm -- 320 240
```
