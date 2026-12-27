# SPL, the language (SPL23)

This is the one document to read to write SPL: read it whole and nothing
else unless a task needs a package (section 13). It describes SPL23, which
includes everything from SPL20 and SPL22. Older dialects (spl0 to spl22) still
compile unchanged; their specs (`SPEC_SPL*.md`) are kept for reference only.

SPL compiles checked prefix code to safe Rust and then to a native program.
Values are immutable, arithmetic is checked, and file access is confined to the
project folder.

## 1. Running

```text
spl --dialect spl23 check app.s23          types only, no Rust needed
spl --dialect spl23 compile app.s23        writes build/app.exe
spl --dialect spl23 compile app.s23 -o build/x.exe
spl --refine project check|deps|test|build [spl.project]
```

Native builds need Rust (edition 2024) and a GNU linker (MinGW gcc on Windows).
A project file:

```text
spl-project 1
dialect spl23
entry src/main.s23
output build/app.exe
limit data 67108864        # optional, see Limits
test basic
arg 8                      # one literal argument per line
input fixtures/in.txt      # optional
stdout fixtures/out.txt
exit 0                     # optional
end                        # closes this test; a project without tests needs none
```

## 2. Modules and definitions

```text
module geo                               first line
import v pkg/vec3/vec3.s20               paths are relative to the project root
record P x f64 y f64                     before definitions
export record P
export size P -> f64                     typed public function
size q = float.sqrt +. *. P.x q P.x q *. P.y q P.y q
```

- One definition per line: `name params = EXPR`. `#` starts a comment.
- Calls are prefix with fixed arity: `+ * 2 3 4` is `(2*3)+4`. No infix, no
  parentheses, no commas.
- Call a function of this module by its bare name (`size q`). `alias.f` calls
  an imported export. `self.f` is needed only when a parameter or `let` has
  the same name as the function.
- Imports may be `.s20`, `.s22` or `.s23` files, so SPM packages work.
- Reserved words, never names: `not len sum and or min max at get map keep
  any all if fold put let it acc true false module import export record`.
  Built-in prefixes cannot be aliases: `opt res error try text vec loop self
  float bit dict debug`.

## 3. Types

| Type | Notes |
|---|---|
| `i64` | checked: overflow and division by zero trap |
| `bool` | `true`, `false` |
| `f64` | finite only |
| `text` | immutable UTF-8 |
| `[T]` | list; may nest up to `[[[T]]]` |
| `{i64 bool ...}` | tuple of 2 to 8 scalars |
| `P` | record, 1 to 8 fields of i64, bool, text, f64 or a flat list |
| `opt T`, `res T` | optional value, result with an `error` |
| `dict T` | text keys, insertion ordered |

Types are inferred. A function can be used at several types (see Functions).

## 4. Expressions

- Numbers: `+ - * / % min max`, compare `< <= > >= == !=` (scalars only),
  `and or not`, `if COND YES NO` (only the taken branch runs).
- `let NAME VALUE BODY` names a value inside BODY.
- Lists: `[1 2 3]`, `len xs`, `sum xs`, `at xs i` (traps out of range),
  `put xs i v`, `map xs EXPR`, `keep xs PRED`, `all`, `any`, `fold xs SEED EXPR`
  (`it` is the element, `acc` the state), `vec.push`, `vec.concat`,
  `vec.repeat x n`, `vec.range a b` (half open), `vec.slice xs start count`
  (res), `vec.find xs PRED` (opt), `vec.find_index`, `vec.fold_until xs SEED
  STOP BODY`, `vec.sort xs` and `vec.sort_by xs KEY` (stable, ascending; KEY
  is i64, bool, text or f64 from `it`; negate for descending, sort twice for a
  tie break: `vec.sort_by vec.sort_by ps P.name it - 0 P.val it`).
- Tuples: `{1 true}`, `get t 0` (literal index).
- Records: `P.new 1.0 2.0`, `P.x p`, `P.with_x p 5.0`.
- Loops: `loop.while FUEL SEED COND BODY` with `acc` as state; fuel caps steps.

## 5. Options, results and errors

`opt.some x`, `opt.none`, `opt.match o SOME NONE` (`it` is the value).
`res.ok x`, `res.err e`, `res.match r OK ERR` (`it` is the value or error).
Errors: `error.zero` (code 1), `error.overflow` (2), `error.index` (3),
`error.invalid_text` (4), and the program's own `error.custom N` (N >= 100).
`error.code e` gives the number. `try.add/sub/mul/div/rem a b` and
`try.at xs i` return `res` instead of trapping.

## 6. Text

`text.concat a b`, `text.len t` (code points), `text.bytes t` (byte count),
`text.eq`, `text.contains`, `text.starts`, `text.ends`, `text.cmp a b`
(-1, 0, 1), `text.at t i` (res code point), `text.slice t start count` (res),
`text.split t sep`, `text.join xs sep`, `text.trim_ascii`, `text.is_blank_ascii`,
`text.from_i64`, `text.from_bool`, `text.parse_i64` (res), `text.from_code n`,
`text.from_codes xs`, `text.codes t`, `text.to_bytes t`, `text.from_bytes xs`
(res), `text.of x` (i64, bool, f64 or text as text), `text.fmt T xs` (each `{}`
in T takes the next item of xs; counts must match or it traps domain):
`text.fmt "lines {} valid {}" [n v]`. Literals: `"a\n"` with escapes `\\ \" \n \r \t`.

## 7. Floats

Literals `1.5 -0.25 2.0e3`. Operators `+. -. *. /.` (non-finite traps
overflow, `/.` by zero traps div-by-zero), `==. !=. <. <=. >. >=.`. Functions
`float.sqrt floor ceil round abs min max pow int` (int truncates to i64),
`float.from_i64`, `float.to_text`, `float.fixed x digits` (text with 0 to 17
decimals: `float.fixed 3.14159 2` is `3.14`), `float.parse` (res), `float.sum xs` (res).

**Debugging:** `debug.trace MSG X` evaluates both, writes the text MSG as
one line on stderr and returns X unchanged:
`step x = debug.trace text.concat "x=" text.from_i64 x * x 2`.

## 8. Bits and bytes

`bit.and bit.or bit.xor a b`, `bit.not a`, `bit.shl bit.shr bit.ushr a n`
(n from 0 to 63). Binary files: name the input parameter `bytes`
(`main args bytes = ...`) to get `[i64]` with one element per byte; a `main`
that returns `[i64]` writes raw bytes with `--output`.

## 9. Dictionaries

`dict.empty CAP`, `dict.set d k v`, `dict.set_if_room`, `dict.get d k` (opt),
`dict.has`, `dict.len`, `dict.keys`, `dict.values`. Keys are text.

## 10. Functions

- **Generic:** one definition works at many types; each new type gets a
  checked copy. `first xs = at xs 0` serves `[i64]` and `[text]`.
- **Function arguments:** a parameter `f/N` takes a function of N arguments
  by name (a project function, `alias.f`, a built-in like `<`, or another
  function parameter): `twice f/1 x = f f x` then `twice inc 5`. Not on
  exported functions or `main`.
- **Recursion:** allowed, direct or mutual, with a depth budget (10,000 by
  default) that traps `limit`.

## 11. Programs and files

`main = EXPR`, `main args = EXPR` (`[text]` arguments) or
`main args input = EXPR` (`--input` file as text; name it `bytes` for raw
bytes). Run as `app.exe [--input PATH] [--output PATH] [-- ARGS...]`. A text
result prints or goes to `--output`; other values print as their debug form.
Paths must stay inside the folder the program runs in; outputs are never
overwritten. Exit codes: 0 done, 2 usage or path, 3 I/O or size, 101 trap
(`trap[kind] at FILE:LINE:COL`).

## 12. Limits

| Limit | Default | Can raise to | Set with |
|---|---|---|---|
| data (input and output bytes) | 1 MiB | 64 MiB | `limit data N` |
| list growth and dictionary size | 65,536 | 16,777,216 | `limit list N` |
| loop.while fuel | 1,000,000 | 1,000,000,000 | `limit loop N` |
| recursion depth | 10,000 | 100,000 | `limit depth N` |

On the command line: `--limit data=N` before the command. Other caps: list
literals 4,096 elements, 16 parameters, 128
functions per module, 32 modules.

## 13. Packages

`spm guide`, `spm index`, `spm doc NAME`, `spm doc NAME.FN` show only what a
task needs. `spm add NAME` then `spm install`, then
`import n pkg/NAME/NAME.s20` (or `.s23`). See SPM.md.

## 14. Not in the language

No infix syntax, no mutation, no function values at run time, no records
inside records, no lists inside tuples, no network, processes or arbitrary
file access.
