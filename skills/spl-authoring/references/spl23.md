# SPL23: SPL22 plus let, floats, bits, bytes, text, generics, errors, nested lists

Use when the project says spl23/.s23 (`spl --dialect spl23`, manifest
`dialect spl23`). Everything in SPL20 and SPL22 (dict) still works. Choose
SPL23 when a task needs any feature below.

IMPORTS: entry and own modules .s23; may also import .s20/.s22 modules, so SPM
packages work: `import s pkg/sort/sort.s20`. `let` is reserved.
LET: `let NAME VALUE BODY` binds NAME in BODY only; shadows functions/outer.
`f x = let d * x x + d d`.
FLOAT: literals `1.5 -0.25 2.0e3` (finite, `1.` `.5` invalid). `+. -. *. /.`
f64 -> f64, non-finite traps overflow, /. by 0 traps div-by-zero;
`==. !=. <. <=. >. >=.` -> bool. float.sqrt (neg traps domain) floor ceil round
(half away from 0) abs min max pow int (trunc to i64, out of range traps).
Records may have f64 fields: `record V x f64 y f64`. SPL19/20 res ops remain.
float.fixed x d -> text with d decimals (0..17, else trap domain): `float.fixed
3.14159 2` is `3.14`. DEBUG: debug.trace MSG X prints text MSG on stderr, returns X.
BITS: bit.and bit.or bit.xor a b, bit.not a, bit.shl/shr(arith)/ushr(logical)
a n, n 0..63 else trap domain; all i64.
BYTES: `main args bytes = ...` reads --input raw as [i64] 0..255 (no UTF-8
check). main returning [i64] writes raw bytes with --output (element outside
0..255 = exit 3, no file); without --output prints the list. Test fixtures may
be binary.
TEXT: text.from_code n, text.from_codes [n] (invalid code point traps domain);
text.codes t -> [i64]; text.to_bytes t -> [i64] UTF-8; text.from_bytes [i64]
-> res text (invalid = error.invalid_text code 4); text.cmp a b -> -1/0/1.
GENERIC: one definition works at many types; each call needing another type
gets a checked copy. `first xs = at xs 0` then `first [3 4]` and
`first ["a" "b"]`. Exports keep declared types. Max 64 copies per project.
FNARG: param `f/N` takes a function by name (local, a.f, builtin like < max,
or passed on): `twice f/1 x = f f x`, `twice inc 5`, `sortby < xs`. Not on
exported functions or main.
ERROR: error.custom N (N >= 100, else trap domain) for res.err; error.code
returns N. `res.err error.custom 101`.
NESTED: lists of lists up to 3 levels ([[i64]], [[[f64]]]); all list ops,
opt/res/dict payloads; `cell g x y = at at g y x`; exports too: [[i64]] -> i64.
RECORD LISTS: fields may be [i64]/[bool]/[text]/[f64]: `record Img w i64 px
[i64]`, `Img.px m`, `Img.with_px m xs`.
OUTPUT: text.fmt "lines {} valid {}" [a b] (one {} per item, else trap domain);
text.of x for i64/bool/f64/text. Prefer these to text.concat + text.from_i64.
SORT: vec.sort xs, vec.sort_by xs KEY (key of `it`: i64 bool text f64), both
stable ascending. Descending: `- 0 key`. Tie break: sort by 2nd key, then 1st.
RECURSION: allowed (direct or mutual), depth budget 10000, `limit depth N` up to
100000: `fact n = if < n 2 1 * n fact - n 1`.
STILL NOT: records inside records, lists inside tuples.
LIMITS: spl.project `limit data 67108864` (max 64 MiB io), `limit list N`
(max 16777216), `limit loop N` (max 1e9), `limit depth N` (max 100000); CLI `--limit data=N` before command.
Example: examples/projects/crc23 (bytes, bits, package), raytracer23 (floats).
