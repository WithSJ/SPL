# SPL15 recoverable flat-vector payloads (experimental)

Opt-in --dialect spl15, .s15 source and manifest dialect spl15. SPL14 native text and SPL11 explicit host behavior inherited. Old dialects remain frozen. All imports use the chosen dialect's file extension.

SPL15 extends Option and Result payloads to one flat vector of existing element types: opt [i64], res [bool], opt [text], res [VisibleNominalRecord], with typed public interfaces. Existing nominal visibility rules apply across imports. Option/Result is still a single closed tagged value, not nested sums. No [[T]], [opt T], [res T], [error], res opt T, arbitrary nested aggregates or recursive types. Values immutable; owned payloads cloned when reuse requires it, ordinary sequence ABI continues to pass borrowed slices. Empty vector or empty/error tag needs type context.

New prefix operation:
- vec.slice SEQUENCE START COUNT -> res [T] for permitted flat T. Evaluate sequence, start and count exactly once left to right. Start/count must be i64 and nonnegative; range must fit existing length, checked arithmetic/conversion; invalid -> Err(Index). Zero count at len is Ok([]). Result preserves order and nominal identity; no modification of input. Operand traps propagate rather than becoming recoverable errors. Returns owned copied subvector (no growth beyond input's 65536 element cap). No arbitrary I/O or total memory quota.

Result/Option matching is exhaustive and lazy; selected it refers to the vector payload. Existing fold/control may hold a well-typed ADT vector state. Public export signatures opt [T]/res [T] accept matching visible element types only. Previous dialects reject these payloads/operation.

Example compiled application projects/safe-page reads a synthetic LF-delimited file, uses explicit typed recoverable vector slice for page selection, prints selected rows or invalid page. See project test. Experimental, no claim full Rust/Python parity.
