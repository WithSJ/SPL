# Finite floats
f64 finite binary64, [f64], opt/res f64 or [f64], fold/loop same-type state; no literals/tuples/record fields/implicit arithmetic. float.parse text->res f64 strict ASCII [+-]?(digits[.digits*]?|.digits)([eE][+-]?digits)?; no whitespace/separators/NaN/Inf, malformed InvalidText, nonfinite Overflow. float.from_i64 i64->f64 rounded; float.to_i64 f64->res i64 trunc -2^63<=x<2^63; float.to_text f64->text roundtrip incl -0. float.add/sub/mul/div a b->res f64, nonfinite Overflow, div +/-0 Zero. float.eq/lt/le/gt/ge a b->bool; float.neg f64->f64. float.sum [f64]->res f64 eager seq then L->R IEEE additions from +0, empty Ok(+0), first nonfinite Overflow; operand traps first. No ordinary sum on f64. IEEE rounding/subnormal/signed underflow accepted; not exact decimal currency. External raw Rust ABI callers finite values/elements; not FFI.
Copyable public finite-mean example (fallback0 is chosen application policy,
not an implicit float conversion):
# src/stats.s20
module stats
export mean [f64] -> res f64
export value text -> f64
value s = res.match float.parse text.trim_ascii s it float.from_i64 0
mean xs = res.match float.sum xs float.div it float.from_i64 len xs res.err it

# src/main.s20
module app
import m src/stats.s20
main args input = res.match m.mean map text.split input "\n" m.value it float.to_text it text.concat "error=" text.from_i64 error.code it

Use host-project manifest pattern, add input fixtures/values.txt in test
(values exact "2\n4" without trailing LF), stdout fixture "3\n".
Each nested res.match binds it only in its branch; map binds element it.