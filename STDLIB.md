# SPL standard library 0.1 (V13 distribution)

Optional pure .s11 modules; V12 compiler is byte-identical. Copy the modules you use into the project root's stdlib/ folder, then import them with a local alias before definitions. Example: import m stdlib/math.s11, call m.checked_abs -12. The package root contains a native self-test: spl.exe project test stdlib-selftest.project. Modules are source, not plugins, downloads or precompiled dependencies. No implicit imports. Import costs, library source and total prompt overhead matter in token comparisons.

## math.s11 (std_math)
- checked_abs i64 -> res i64: positive magnitude or Overflow for MIN.
- sign i64 -> i64: -1/0/1.
- clamp i64 i64 i64 -> opt i64: value, inclusive lo/hi; None if lo>hi.
- in_range i64 i64 i64 -> bool: inclusive, false for reversed bounds.
- checked_square i64 -> res i64: overflow recoverable.
- checked_pow i64 i64 -> res i64: base, exponent; 0^0=1, negative exponent Err(Index), overflow Err(Overflow), exponentiation by squaring; bounded loop fuel64.
- safe_div_default i64 i64 i64 -> i64: dividend/divisor/fallback; fallback for that division's zero or overflow; caller operand traps still propagate.

## seq.s11 (seq)
- checked_sum [i64] -> res i64; checked_product [i64] -> res i64: left-to-right first Overflow recoverable, stop after error, empty identity 0/1. Subsequent zero does not erase earlier overflow.
- min_value [i64] -> opt i64; max_value [i64] -> opt i64: None when empty.
- find_index_i64 [i64] i64 -> opt i64; find_index_text [text] text -> opt i64: first exact zero-based match, None when absent.
- count_i64 [i64] i64 -> i64; count_text [text] text -> i64: exact element count, empty zero.

## strings.s11 (std_strings)
- is_blank text -> bool: empty or all ASCII space/tab/LF/CR (not Unicode whitespace).
- trim_ascii text -> text: remove only those four characters from edges. Both is_blank/trim_ascii split scalar text and trap limit over 65536 Unicode scalars; they allocate an intermediate flat vector. Not optimized bulk-1MiB transforms.
- nonempty_lines text -> [text]: split LF, preserve order/CR/internal spaces; drop empty lines only. Max 65536 split fields.
- parse_or text i64 -> i64: strict ASCII signed decimal parser, fallback for malformed/out-of-range; no trimming unless explicitly called.
- ends_with text text -> bool: exact Unicode suffix comparison, empty suffix true. No normalization or locale/case folding.

All functions have explicit types and use existing checked core operations. No arbitrary IO, shell, network, FFI, external package manager or implicit effects. Pure library is not a universal Rust/Python standard library replacement; nested generics and arbitrary mutable/effectful data remain out of scope. Performance varies by workload. Preserve this release and measure improvements against equivalent semantics.

## V14 distribution

Copy matching .s14 modules from stdlib14 instead of .s11 for spl14 projects. APIs identical; is_blank, trim_ascii and ends_with now call native V14 intrinsics. The first two no longer impose a 65536-scalar split limit; nonempty_lines still does. See SPEC_SPL14.md. Old .s11 files retain previous behavior.

## V15 distribution

stdlib15/*.s15 are the same typed pure APIs adapted to the .s15 dialect; use matching files only. Native self-test stdlib15-selftest.project exercises the same 39 conditions.

## V16 distribution

stdlib16/*.s16 are matching copies of existing typed APIs; same pure semantics. Native self-test stdlib16-selftest.project. V16 record Text fields are orthogonal; no new library algorithm.

## V17 distribution

stdlib17/*.s17 are matching typed API copies, no new algorithm, native self-test stdlib17-selftest.project. Core reference and optional STDLIB_QUICK.txt are separate for compact authoring.

## V18 distribution

stdlib18/*.s18 matching typed APIs; native self-test stdlib18-selftest.project. Borrowed helper calls are implementation optimization, not new semantics.

## V19 distribution

stdlib19/*.s19 matching typed APIs; native self-test stdlib19-selftest.project. Additional finite f64 operations are core qualified operations, not yet a general float collection or scientific library.

## V20 distribution

stdlib20/*.s20 matching typed APIs; native self-test stdlib20-selftest.project. Finite float vector and float.sum are core qualified operations, not a general scientific library.
