# SPL17 allocation-free checked split count (experimental)

SPL17 introduces no new source operation. Opt in with --dialect spl17, .s17 source and manifest dialect spl17. All SPL16 checked semantics, types, host rules and module interfaces apply. The preceding dialects remain frozen.

When the checked AST is exactly len text.split TEXT DELIMITER, the V17 emitter counts fields directly without materializing a vector or allocating per-field strings. It evaluates both text operands once, left-to-right; for empty delimiter counts Unicode scalars (empty text gives 0); for nonempty delimiter uses exact nonoverlapping Rust str.split including leading/trailing/adjacent empties (empty text gives 1). Counts through at most 65537 elements then traps limit if >65536, at the original split source span, same exit101. Operand traps still precede split/limit errors. No change to eager vector-valued text.split, other expressions or ordinary vector operations. Computed input text can allocate; this is not a general no-allocation or resource guarantee.

This optimization is gated by dialect. Check/expand remain available without rustc, native compile requires local Rust GNU target and linker. See projects/delimiter-count for a synthetic native example. Independent property tests and measured performance are required; results apply only to comparable workloads.
