# SPL, the language (SPL23)

Read this page whole; it is all you need to write SPL. SPL compiles checked
prefix code to safe Rust and a native program. Values are immutable,
arithmetic is checked, and files stay inside the project folder. Older
dialects (spl0 to spl22) still compile; `SPEC_SPL*.md` describe them.

SPL23 is SPL 1: a program that builds today keeps building and keeps its
results (docs/COMPATIBILITY.md).

## 1. Running

```text
spl --dialect spl23 check app.s23          types only, no Rust needed
spl --dialect spl23 compile app.s23        writes build/app.exe
spl --dialect spl23 compile app.s23 -o build/x.exe
spl --refine project check|deps|test|build [spl.project]
spl project test --backends              tests on the Rust and native backends and on SIR
spl run app.s23 [--input F] [--output F] [-- ARGS]   runs at once, no Rust needed, slower
spl fmt app.s23                            one layout for every program; --check only reports
spl --json ...                             each problem as one JSON line with a fix
spl ask count words in text               one tested example for a task, in two lines
```

A project file (`end` closes a test; with no tests there is no `end`):

```text
spl-project 1
dialect spl23
entry src/main.s23
output build/app.exe
limit data 67108864        # optional, see Limits
backend rust               # optional: rust (default) or native (no Rust needed; i64, bool and lists so far)
test basic
arg 8                      # one literal argument per line
input fixtures/in.txt      # optional
stdout fixtures/out.txt
exit 0                     # optional
end
```

## 2. Modules and definitions

```text
module geo                               first line
import v pkg/vec3/vec3.s20               paths from the project root
record P x f64 y f64                     before definitions
export record P
export size P -> f64                     typed public function
size q = float.sqrt +. *. P.x q P.x q *. P.y q P.y q
```

- `name params = EXPR`, one definition per line; an indented line continues
  the definition above. `#` starts a comment.
- Prefix calls with fixed arity: `+ * 2 3 4` is `(2*3)+4`. No infix, no
  parentheses, no commas.
- Call this module's functions by bare name (`size q`); `alias.f` calls an
  import. `self.f` only when a parameter or `let` has the same name.
- Imports may be `.s20`, `.s22` or `.s23`, so SPM packages work.
- Reserved, never names: `not len sum and or min max at get map keep any all
  if fold put let it acc true false module import export record`. These
  prefixes are not aliases: `opt res error try text vec loop self float bit
  dict debug`.

## 3. Types

`i64` (overflow and division by zero trap), `bool`, `f64` (finite only),
`text` (UTF-8), `[T]` (list, nests to `[[[T]]]`; also `[{i64 i64}]`),
`{i64 bool ...}` (tuple of 2 to 8 i64 or bool), records `P` (1 to 16 fields of
i64, bool, text, f64, a flat list or `dict T`, as in `record W n i64 seen dict
i64`), `opt T`, `res T`, `dict T` (text keys, insertion order). Types are
inferred; one function can serve several types.

## 4. Expressions

- `+ - * / % min max`, `< <= > >= == !=` (scalars), `and or not`; `and`/`or`
  skip the right side when the left decides, so `and < i len xs > at xs i 0`
  is safe. `if COND YES NO` runs only the taken branch.
- `let NAME VALUE BODY` names a value inside BODY.
- `enum Tok num name sym` (before the functions) makes `Tok.num` 0, `Tok.name`
  1 and `Tok.sym` 2; a definition with no parameters is a constant: `max_len = 80`.
- `'a'` is the code point 97 as i64 (escapes `'\n' '\t' '\r' '\\' '\''`).
- Numbers: `-1` is a literal; `- 0 x` negates. `[]` is an empty list when its
  use fixes the type (`vec.push [] "a"`, a fold seed), else `vec.repeat 0 0`.
- Lists: `[1 2 3]`, `len xs`, `sum xs`, `at xs i` (traps out of range),
  `put xs i v`, `map xs EXPR`, `keep xs PRED`, `all`, `any`, `fold xs SEED EXPR`
  (`it` is the element, `acc` the state), `vec.push`, `vec.concat`,
  `vec.repeat x n`, `vec.range a b` (half open), `vec.slice xs start count`
  (res), `vec.find xs PRED` (opt), `vec.find_index`, `vec.fold_until xs SEED
  STOP BODY`, `vec.sort xs`, `vec.sort_by xs KEY` (stable, ascending; KEY of
  `it` is i64, bool, text or f64; negate for descending; for a tie break sort
  by the second key, then the first).
- `it` and `acc` belong to the innermost loop or match. To use an outer `it`
  inside, name it first: `map rows let r it map r + it len r`.
- Tuples `{1 true}`, `get t 0` (literal index). Records `P.new 1.0 2.0`,
  `P.x p`, `P.with_x p 5.0`.
- `loop.while FUEL SEED COND BODY` with `acc` as state; fuel caps the steps.
- Speed: `put`, `vec.push`, `dict.set`, `P.with_x` and `text.concat` change
  a value in place when nothing reads the old value later (a loop's new
  `acc`, an inner loop's seed, a helper's argument, the last read of a `let`).
  Otherwise they copy it whole; `spl check` warns at each loop step that does.
- `map` and `keep` may run suitable work in parallel, with the same results and traps.

## 5. Options, results and errors

`opt.some x`, `opt.none`, `opt.match o SOME NONE` (`it` is the value).
`res.ok x`, `res.err e`, `res.match r OK ERR` (`it` is the value or error).
Errors: `error.zero` (code 1), `error.overflow` (2), `error.index` (3),
`error.invalid_text` (4), your own `error.custom N` (N >= 100);
`error.code e` gives the number. `try.add/sub/mul/div/rem a b`, `try.at xs i`
return `res` instead of trapping.

## 6. Text

`text.concat a b`, `text.len t` (code points), `text.bytes t`, `text.eq`,
`text.contains`, `text.starts`, `text.ends`, `text.cmp a b` (-1, 0, 1),
`text.at t i` (res code point), `text.slice t start count` (res),
`text.split t sep`, `text.join xs sep`, `text.trim_ascii`,
`text.is_blank_ascii`, `text.from_i64`, `text.from_bool`, `text.from_code n`,
`text.from_codes xs`, `text.codes t`, `text.to_bytes t`, `text.from_bytes xs`
(res). `text.parse_i64 t` (res) is strict: only `-?[0-9]+`, so `+5`, ` 5` and
`1_0` give `error.invalid_text`, and too big gives `error.overflow`.
Fast scanning by byte offset: `text.byte t i` (i64 byte, traps index),
`text.cut t start count` (bytes; traps index outside or inside a character),
`text.is_digit c`, `text.is_alpha c`, `text.is_space c` (ASCII, on a code).
Output: `text.of x` (i64, bool, f64 or text) and `text.fmt T xs`, where each
`{}` in T takes the next item of xs (counts must match, else trap domain):
`text.fmt "lines {} valid {}" [n v]`. Literals `"a\n"`, escapes `\\ \" \n \r \t`.

## 7. Floats

Literals `1.5 -0.25 2.0e3`. `+. -. *. /.` (non-finite traps overflow, `/.` by
zero traps div-by-zero), `==. !=. <. <=. >. >=.`, `float.sqrt floor ceil round
abs min max pow int` (int truncates to i64), `float.from_i64`,
`float.to_text`, `float.fixed x digits` (0 to 17 decimals), `float.parse`
(res), `float.sum xs` (res).

Debugging: `debug.trace MSG X` writes the text MSG to stderr and returns X.

## 8. Bits and bytes

`bit.and bit.or bit.xor a b`, `bit.not a`, `bit.shl bit.shr bit.ushr a n` (n 0
to 63). Name the input parameter `bytes` (`main args bytes = ...`) to read a
file as `[i64]` bytes; a `main` returning `[i64]` writes bytes with `--output`.

## 9. Graphics card

`gl.map CODE n xs` is `res [f64]`: the numbers `f(0)` to `f(n-1)`, computed at the
same time. CODE is GLSL that defines `float f(int i)`, or `vec2`, `vec3`, `vec4` for 2
to 4 numbers each; `x[]` holds `xs`, `n` the count. Numbers are 32-bit there, so last
digits differ between cards. `error.code` 5: GPU disabled or no robust OpenGL 4.3 context; use `map`. Enable only for trusted programs with `SPL_TRUSTED_GPU=1`.
Errors in CODE trap `gl`. See docs/GPU.md.

## 10. Dictionaries

`dict.empty CAP` (CAP is the most keys it may hold), `dict.set d k v` (a new
key into a full dictionary traps limit), `dict.set_if_room` (then returns d
unchanged), `dict.get d k` (opt), `dict.has`, `dict.len`, `dict.keys`,
`dict.values`. Keys are text.

## 11. Functions

- Generic: `first xs = at xs 0` serves `[i64]` and `[text]` (checked copies).
- Function arguments: a parameter `f/N` takes a function of N arguments by
  name (project function, `alias.f`, built-in like `<`, or another such
  parameter): `twice f/1 x = f f x`, `twice inc 5`. Not on exports or `main`.
- Recursion: allowed, with a depth budget (10,000) that traps `limit`.

## 12. Programs and files

`main = EXPR`, `main args = EXPR` (`[text]` arguments) or
`main args input = EXPR` (`--input` file as text). Run as
`app.exe [--input PATH] [--output PATH] [-- ARGS...]`. A text result is
printed with one newline added, or written to `--output` exactly, with no
newline added; other values print in debug form. Paths stay inside the
folder; outputs are never overwritten. Exit codes: 0 done, 2 usage or path,
3 I/O or size, 101 trap (`trap[kind] at FILE:LINE:COL`).

A root module with `init`, `view state` and `update state id value` instead of
`main` is a program with a native window: see package `gui` and docs/GUI.md.

## 13. Limits

| Limit | Default | Up to | Set with |
|---|---|---|---|
| input and output bytes | 1 MiB | 64 MiB | `limit data N` |
| list length, dictionary size | 1,048,576 | 16,777,216 | `limit list N` |
| `loop.while` fuel | 1,000,000 | 1,000,000,000 | `limit loop N` |
| recursion depth | 10,000 | 100,000 | `limit depth N` |

A 1 MiB input needs no `limit` line. Command line: `--limit data=N` before the command. Fixed: list literals 4,096
items, 16 parameters, 128 functions per module, 32 modules.

## 14. Packages

`spm index`, then `spm doc NAME` or `spm doc NAME.FN` for only what you need;
`spm add NAME`, `spm install`, `import n pkg/NAME/NAME.s20`. See SPM.md.

Not in SPL: infix, mutation, run-time function values, records in records,
lists in tuples, network, processes, files outside the folder.
