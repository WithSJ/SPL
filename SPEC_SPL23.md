# SPL23 (candidate): the details behind SPL.md

SPL23 is an explicitly selected dialect (`--dialect spl23`, manifest `dialect
spl23`, sources `.s23`). It is SPL22 plus `let`, floats, bits, binary files,
text codes, generic functions, function arguments, custom errors, nested lists,
list fields in records, project limits and recursion. SPL20, SPL21 and SPL22
are unchanged. For the whole language in one place read [SPL.md](SPL.md); this
file gives each SPL23 addition in more detail.

## Imports

An SPL23 project may import `.s20` and `.s22` modules as well as `.s23`, so SPM
packages (written in SPL20) work in SPL23 projects. The entry file stays `.s23`.
An imported older module is read with SPL23 rules; the only difference that can
matter is that `let` is a reserved word.

## let

```text
let NAME VALUE BODY
```

- `VALUE` is evaluated once, eagerly, before `BODY`, exactly like a function
  argument; its traps happen there even if `BODY` never uses `NAME`.
- `NAME` is visible only inside `BODY`. It follows parameter rules: a plain
  identifier that is not reserved (`it`, `acc`, `true`, `false`, operators,
  built-ins such as `len` or `get`, and `let`), always a bare value that takes
  no arguments, and it shadows functions, parameters and outer `let` names.
- `VALUE` cannot see `NAME` (no recursion). `let` nests: `let a 1 let b + a 1 b`.
- The result is `BODY`'s value; any type that a parameter may have is allowed.
- Branches stay lazy: a `let` inside an untaken `if` branch is not evaluated.
- `let` is reserved in SPL23 and cannot name a function, parameter or binding.

Example: a helper function whose only purpose was to name an intermediate
value disappears.

```text
# SPL22
hitb b q r = self.hitd b - f.mul b b - q f.mul r r
hitoc oc d r = self.hitb c.dot oc d c.dot oc oc r
# SPL23
hit oc d r = let b c.dot oc d let disc - f.mul b b - c.dot oc oc f.mul r r self.hitd b disc
```

Lowering: `{let v=VALUE;BODY}` in the generated Rust; owned text, records and
vectors are cloned on reuse exactly like parameters. All SPL22 limits apply;
`let` counts toward the expression depth limit.

## Floats

Every `f64` stays finite. The SPL19/SPL20 `float.*` operations that return
`res f64` are unchanged; SPL23 adds forms that trap instead, so float code reads
like integer code.

- **Literals:** `1.5`, `-0.25`, `2.0e3`, `1.0E-2`: digits, `.`, digits, optional
  exponent. A literal must be finite (`1.0e400` is rejected). `1.` and `.5` are
  not literals.
- **Operators** (two `f64` operands): `+.` `-.` `*.` `/.` return `f64`; a
  non-finite result traps `overflow`, division by zero traps `div-by-zero`.
  `==.` `!=.` `<.` `<=.` `>.` `>=.` return `bool`.
- **Functions:** `float.sqrt` (negative traps `domain`), `float.floor`,
  `float.ceil`, `float.round` (halves away from zero), `float.abs`,
  `float.min`, `float.max`, `float.pow` (non-finite traps `overflow`),
  `float.int` (truncates to `i64`; out of range traps `overflow`).
- **Fixed decimals:** `float.fixed x digits` returns text with exactly
  `digits` decimals, rounding the exact value half to even (Rust `{:.N}`): `float.fixed 2.5 0` is
  `2`, `float.fixed -0.125 1` is `-0.1`. Digits outside 0 to 17 trap `domain`.
- **Debug output:** `debug.trace MSG X` (text, any type) evaluates MSG then X,
  writes MSG and a newline to stderr, and returns X. Write errors are ignored.
  Removing a trace never changes stdout or the output file. Test fixtures can
  check stderr.
- **Records:** fields may be `f64`: `record V x f64 y f64 z f64`. Such records
  stay Copy.

Example (`examples/projects/raytracer23`, output byte-identical to Rust f64):

```text
record V x f64 y f64 z f64
dot a b = +. +. *. V.x a V.x b *. V.y a V.y b *. V.z a V.z b
unit a = let n float.sqrt dot a a if ==. n 0.0 a V.new /. V.x a n /. V.y a n /. V.z a n
```

## Bits

Bit operations on `i64`, for binary formats, hashes and checksums. All take and
return `i64`.

- `bit.and a b`, `bit.or a b`, `bit.xor a b`, `bit.not a` (two's complement).
- `bit.shl a n`, `bit.shr a n` (arithmetic, keeps the sign), `bit.ushr a n`
  (logical, fills with zeros). `n` must be 0 to 63, otherwise the program traps
  `domain`. Bits shifted out are dropped; shifts never trap `overflow`.

```text
byte w i = bit.and bit.ushr w * 8 i 255
pack bs = fold bs 0 bit.or bit.shl acc 8 it
```

## Bytes

Binary files in and out, without changing text programs.

- **Input:** name the root input parameter `bytes`: `main args bytes = ...`.
  The host then reads `--input PATH` raw, as `[i64]` with one element per byte
  (0 to 255), and skips the UTF-8 check. Any other name keeps text input.
- **Output:** a root `main` returning `[i64]` writes raw bytes with
  `--output PATH`, one byte per element. An element outside 0 to 255 is a host
  failure (exit 3) and creates nothing. Without `--output` the list prints as
  before (`[71, 73, 70]`), so tests can still check it on stdout.
- Limits stay 1 MiB in and out. Project test fixtures may be binary.

```text
main args bytes = map bytes bit.xor it 255
## Text

Code points, UTF-8 bytes and ordering. Code points and bytes are `i64`.

- `text.from_code n` and `text.from_codes [n ...]` build text from Unicode
  code points; a value that is not a Unicode scalar value traps `domain`.
- `text.codes t` gives the code points, `text.to_bytes t` the UTF-8 bytes.
- `text.from_bytes xs` returns `res text`: invalid UTF-8 or an element outside
  0 to 255 is `error.invalid_text` (code 4).
- `text.cmp a b` returns -1, 0 or 1, comparing by code point (byte) order.

```text
low a b = if < text.cmp a b 0 a b
main = text.from_codes [72 105 9731]
```

## Generic functions

A function can be used at more than one type. Write it once; each call that
needs another type gets its own checked copy (with copies of the functions it
calls). There is nothing to declare.

```text
first xs = at xs 0
main = text.concat text.from_i64 first [3 4] first ["a" "b"]
```

`check` lists each copy with its types
(`app.first: ([i64]) -> i64; app.first: ([text]) -> text; ...`). Exported
signatures stay exactly as declared. A project may make at most 64 copies. A
real type error is reported at the place it first appears, and traps in copies
show the original line and column.

## Errors

`error.custom N` makes an `error` with the program's own code N, for use with
`res.err`. N must be 100 or more (smaller values trap `domain`), so it never
clashes with the built-in codes 1 to 4. `error.code` returns N.

```text
age t = res.match text.parse_i64 t if < it 0 res.err error.custom 101 res.ok it res.err it
```

## Nested lists

Lists may hold lists, up to three levels: `[[i64]]`, `[[text]]`, `[[[f64]]]`.
Every list operation works on them (`at`, `put`, `len`, `map`, `keep`, `fold`,
`vec.*`), and they can be `opt`/`res` payloads and dictionary values. `it`
in `map` is the inner list. Equality (`==`) stays scalar only.

```text
grid w h = map vec.range 0 h map vec.range 0 w * it 10
cell g x y = at at g y x
```

Export signatures may name them too: `export total [[i64]] -> i64`,
`export index [text] -> dict [i64]`.

## Function arguments

A parameter written `NAME/N` takes a function of N arguments (N from 1 to 8),
passed by name: a function of the project, an imported `alias.name`, a built-in
such as `<` or `max`, or another function parameter passed on. Inside the body
`NAME` is called like any function. Each distinct set of functions passed makes
one checked copy, so no function values exist at run time. A function with
function parameters cannot be exported or be `main`.

```text
sortby lt/2 xs = fold xs [] insert lt acc it
desc a b = > a b
main = [sortby < [3 1 2] sortby desc [3 1 2]]
```

## List fields in records

A record field may be a flat list: `[i64]`, `[bool]`, `[text]` or `[f64]`.
`NAME.new`, `NAME.field` and `NAME.with_field` work as for other fields. A
record with a list or text field is copied when needed, never shared.

```text
record Img w i64 h i64 px [i64]
bright m = Img.with_px m map Img.px m min 255 + it 10
```

## Job programs

A root module without `main` that defines `init`, `ask` and `reply` works with files,
programs and HTTP through commands that the operator allows. See `docs/JOBS.md`.

## Limits

Defaults stay small. A project may raise four caps, never past the maxima (a lower value keeps the default):

| Name | Default | Maximum | Covers |
|---|---|---|---|
| `data` | 1,048,576 | 67,108,864 (64 MiB) | bytes of `--input` and of output |
| `list` | 1,048,576 | 16,777,216 | elements a list may grow to (`vec.range`, `vec.repeat`, `vec.push`, split, concat), and the largest `dict.empty` capacity |
| `loop` | 1,000,000 | 1,000,000,000 | `loop.while` fuel |
| `depth` | 10,000 | 100,000 | nested calls of recursive functions |

In `spl.project` (before the tests): `limit data 67108864`. On the command
line: `spl --dialect spl23 --limit data=67108864 compile app.s23`. Project tests
then also accept fixtures up to the data limit. List literals keep their cap of
4,096 elements.

## Recursion

Functions may call themselves, directly or through each other. Each nested
call of a recursive function counts against a depth budget of 10,000; going
past it traps `limit`. A project may raise it to 100,000 with `limit depth N`
(or `--limit depth=N`). Programs with recursion run on a thread with a large
stack, so the budget, not the machine stack, is the limit.

```text
fact n = if < n 2 1 * n fact - n 1
even n = if == n 0 true odd - n 1
odd n = if == n 0 false even - n 1
```

## Output text

`text.of x` gives the text of an `i64`, `bool`, `f64` or `text` value, as
`text.from_i64`, `text.from_bool` and `float.to_text` do. `text.fmt T xs`
fills the template T: each `{}` is replaced, in order, by the text of the next
item of `xs`, a list of `i64`, `bool`, `f64` or `text`. Other braces stay as
they are. When the number of `{}` and of items differ the program traps
`domain`. One call replaces a chain of `text.concat` and `text.from_i64`:

```text
main args input = text.fmt "lines {}\nvalid {}\ninvalid {}" [a b - a b]
```

Mixed values go through `text.of`: `text.fmt "{} {}" [name text.of total]`.

## Sorting

`vec.sort xs` returns `xs` in ascending order; `vec.sort_by xs KEY` orders
`xs` by KEY, an expression of the element `it`, computed once per element.
Both are stable (equal keys keep their order). Elements of `vec.sort` and keys
of `vec.sort_by` are `i64`, `bool` (false first), `text` (by Unicode code
points, like `text.cmp`) or `f64`; anything else is a check error ("sort key
must be i64, bool, text or f64"). For descending order negate a number key;
for a tie break sort by the second key first, then by the first:

```text
record P name text val i64
top ps = vec.slice vec.sort_by vec.sort_by ps P.name it - 0 P.val it 0 5
```
