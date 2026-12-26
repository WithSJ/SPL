# SPL22 optional bounded ordered dictionaries

Use only if project explicitly requests spl22/.s22 and has compatible compiler
v0.2.0 prerelease. Canonical SPL20 remains recommended; SPL21 optional compact
aliases/declarations are not SPL22 syntax. Both spl --dialect spl22 and
spl --refine --dialect spl22 use the dictionary lowering; manifest dialect spl22.
Project import paths remain invocation-root-relative.

TYPE: dict T, T=i64/bool/finite f64/text/visible nominal record, inferred
element type uniquely resolved. Parameters, returns, local values, if branches,
fold/loop state supported. No nested dict/vector/tuple/record/opt/res containing
dict, no aggregate dictionary payload except nominal record. Public record
visibility required. dict namespace/type word reserved only new dialect.
OPS: dict.empty CAP -> dict T (signed i64 runtime 0..65536); dict.get D KEY
-> opt T (missing None); dict.has D KEY -> bool; dict.len D -> i64;
dict.keys D -> [text]; dict.values D -> [T]; dict.set D KEY VALUE -> dict T;
dict.set_if_room D KEY VALUE -> dict T (new absent key at full cap returns D).
All key text exact UTF8 equality, empty allowed, no normalization/coercion.
First insertion order preserved; replace does not move. keys/values owned,
ordered vectors. Strict set of absent full key or invalid empty cap traps
limit at original source span; replace at cap succeeds. No-op set_if_room
still eagerly evaluates D, KEY, VALUE exactly once left-to-right; operand
traps propagate. No remove, implicit map iteration, arbitrary nesting.
Updates immutable; old aliases unaffected. Internal ordered vector plus
Arc key allocation with HashMap lookup; random hash order never exposed.
Generated params borrow &SplDict<T>, owned returns/escapes clone if needed;
no stable external ABI/FFI. External raw Rust f64 dict values finite.
Main dict prints ordered Debug [(key,value), ...]+LF, NOT text file output.
Direct same-local accumulator optimization in fold/fold_until/while only
consumes after key/value eval; source immutability unchanged.
Entry cap does not bound total memory/time, prior limits still apply.
Small keysets may prefer linear vectors; measure workload rather than assume.

Example from new project root, with src/main.s22:
module app
main = dict.values dict.set_if_room dict.set dict.set dict.set dict.empty 2 "a" 1 "b" 2 "a" 9 "c" 3

Expected output [9, 2] LF; full capacity leaves absent c out, replacement a
retains original position. Use starter assets/dict-project (copy, do not
overwrite) and check native behavior. See exact release SPEC_SPL22.md for
uncommon boundaries.