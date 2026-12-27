# Ray tracer: SPL vs Python vs Rust

The same renderer written three ways, same scene and features (spheres,
checkered floor, point light, hard shadows, Lambert + Phong, one mirror bounce,
2x2 supersampling, gamma, PPM P3 output):

- SPL20: `examples/projects/raytracer` plus SPM packages `fixed`, `vec3`, `ppm`
  (checked `i64` fixed point, value x 10000).
- Python: `rt.py`, idiomatic floats, no libraries.
- Rust: `rt.rs`, idiomatic `f64`, no crates.

Python and Rust produce byte-identical images. SPL's fixed-point image differs
from them by 0.33/255 per channel on average (1.5% of channels differ by more
than 2, all on edges), which is not visible.

## Source size

From `python benchmarks/raytracer/measure.py` (comments and blank lines removed;
lexemes = words, numbers and single punctuation marks, a tokenizer-free proxy).
The script also prints o200k_base and cl100k_base counts when `tiktoken` and its
encodings are installed; they were not available in the environment used here.

| Source | lines | bytes | lexemes |
| --- | --- | --- | --- |
| SPL app (main + rt) | 56 | 3231 | 1215 |
| SPL app + packages | 132 | 6031 | 2284 |
| Python | 72 | 2749 | 1360 |
| Rust | 94 | 3987 | 1898 |

The fair whole-program comparison is "SPL app + packages", because Python and
Rust define their vector helpers inline. The packages also carry export
signatures and functions this program does not use (cross, floor, text...).
Once the packages exist, an AI writes and reads only the app column, and
`spm info vec3` gives the whole vector API in about 100 tokens.

## Speed (Linux x86-64, Xeon 2.1 GHz, best of 5)

| Size | SPL native | Rust -O | Python 3.13 |
| --- | --- | --- | --- |
| 160x120 | 21.7 ms | 7.6 ms | 420 ms |
| 320x240 | 78.9 ms | 25.9 ms | 1802 ms |

SPL is about 3x slower than unchecked-by-default Rust floats here and about 23x
faster than Python. Two of SPL's costs are visible in this program: integer
square root in software, and checked arithmetic on every operation.

## What writing it showed

Good:
- The whole renderer type-checked after one syntax fix and drew a correct
  picture on the first native run. Checked arithmetic and bounds mean a wrong
  scene value traps with a file:line:column instead of drawing garbage.
- Prefix calls without parentheses are short: the app needs fewer lexemes than
  Python.
- Native, deterministic, no runtime dependencies; project tests compare exact
  output.

Hard (each is a concrete improvement proposal):
1. Floats are not usable for geometry. `f64` has no literals, cannot be a
   record field, has no `sqrt`, and every operation returns `res f64`, so a
   3-component vector of floats cannot be written. Fixed point was the only
   practical choice. Proposal: float literals, `f64` record fields, trapping
   float operators like the `i64` ones, and `float.sqrt`/`float.floor`.
2. No local names. Seven functions (`hitb`, `hitoc`, `litn`, `litu`, `lits`,
   `bounceq`, `bounceqn`) exist only to give an intermediate value a name, which
   costs tokens and makes the code harder to follow. Proposal: a single-binding
   `let NAME EXPR BODY` form.
3. Zero-parameter functions are recomputed on every use, so `scene` rebuilds a
   vector each time it is read. The program works around it by folding over the
   scene once per ray.
4. No recursion and no generics: the bounce is a hand-written second trace, and
   every package is tied to one element type.
5. Text-only output capped at 1 MiB limits images to about 320x240 as PPM text;
   there is no binary output for PNG/BMP.
6. Small traps for authors: an exported function named `len` fails with
   "invalid exported function name" (it is reserved), and a manifest line
   `arg 8 6` passes one argument "8 6", not two.

## Is SPL useful?

For small, checked, AI-written command-line tools it already works well: the
code is short, the compiler catches mistakes early, and native binaries are
fast. To be the general-purpose AI language it aims to be, it most needs usable
floats (1), local bindings (2) and some form of generic or binary data. The
ray tracer is a good regression program for all three.
