# SPL18 internal borrowed Text calls (experimental)

Opt in with --dialect spl18 and .s18 files, manifest dialect spl18. No new source syntax: all SPL17 typed semantics and host rules inherited. Old dialects unchanged.

In SPL18, checked direct calls to a function with immutable Text parameters use a private generated Rust implementation accepting &str for those parameters. The original public generated f_ function ABI (String Text parameters, slice parameters and owned return values) remains a wrapper; main's host wrapper also uses the public entry. Other parameters/types unchanged. Borrowed Text values are materialized to owned String when returned, stored in a record/vector/ADT or otherwise used as a source-language owned value. Read-only use and forwarding can borrow, including nested lexical iteration and local Text record field projections. All arguments evaluated once left-to-right; computed Text temporaries remain alive through call. No borrowing of stored ADT or record parameter itself, no escaped Rust references, no recursion, no mutable aliasing, no unsafe.

This does not alter ordinary checked trap timing, lazy branches, input/output/resource limits, language typing or ABI return types. The benefit is specific to repeated checked helper calls involving potentially large Text values, not guaranteed all programs. Preserve comparable reference semantics in native tests/benchmarks.

Example projects/keyword-scan uses a separately imported typed read-only text helper across a synthetic line scan. The V17 exact split-count optimization remains on, previous dialects retain byte-identical generated source.
