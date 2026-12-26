# SPL19 finite checked f64 scalar (experimental)

Opt in with --dialect spl19 and .s19 files, manifest dialect spl19. SPL18 pure typed semantics and host behavior inherited. All earlier dialects remain isolated. Source imports must use matching extension.

## Type and finite invariant
f64 is IEEE 754 binary64, finite only in checked SPL source. It is distinct from i64 and bool. Public parameters/returns and opt f64/res f64 are supported, including same-type fold/loop state and selected lazy matches. No implicit conversions or operator overloading: existing + - * / % and comparisons remain as previously typed. No float literal syntax, float vectors/tuples/record fields, nested tags or arbitrary recursive types in this milestone. Qualified float namespace and f64 record type name are reserved only in SPL19. All newly produced floating values from checked source are finite; raw generated Rust ABI callers must respect this finite-input precondition. There is no general FFI capability in SPL.

## Prefix operations (eager operands once left-to-right)
- float.parse TEXT -> res f64: strict ASCII grammar optional +/-, then digits with optional dot (trailing digits optional) OR dot plus digits, optional e/E and signed exponent digits. At least one mantissa digit, exponent digits mandatory if exponent present. No whitespace, separators, Unicode digits, NaN/Inf spellings; malformed -> InvalidText. Syntactically valid decimal parsed by Rust standard binary64 parser, nonfinite/range failure -> Overflow. Underflow to signed zero/subnormal is accepted, not an error. Examples .5, -1., +3e-2, -0 valid.
- float.from_i64 I64 -> f64: standard IEEE rounding to nearest representable value (large integers may lose precision).
- float.to_i64 F64 -> res i64: truncates toward zero; permitted numeric range -2^63 inclusive, +2^63 exclusive, else Overflow. This avoids the fact i64::MAX as f64 rounds to +2^63.
- float.to_text F64 -> text: Rust finite decimal Display, round-trips through float.parse including signed -0. Not a fixed format or exact decimal monetary representation.
- float.add/sub/mul/div LEFT RIGHT -> res f64: IEEE rounded arithmetic, result finite -> Ok; nonfinite result -> Err(Overflow); divide by +/-0 -> Err(Zero). Underflow and signed zero are allowed.
- float.eq/lt/le/gt/ge LEFT RIGHT -> bool: ordinary finite IEEE comparisons (positive and negative zero equal).
- float.neg F64 -> f64: negation, preserves finite invariant, flips signed zero.

Operand traps still trap; recovery is only for the named arithmetic/parse/conversion. Error codes remain Zero=1, Overflow=2, Index=3, InvalidText=4. Floating rounding/underflow/precision are inherent; do not use binary64 for exact currency arithmetic. No promise of identical cross-architecture low bits beyond tested platform and compiler semantics.

Example projects/finite-convert reads a synthetic temperature text input, explicitly parses, checks arithmetic and returns converted value or error code. All actual native tests, fresh numerical oracle, previous byte parity and manifest compatibility must pass before release.
