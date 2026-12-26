# SPL v0.1.0 - first experimental release

- Recommended explicit SPL20 refinement mode, optional backward-compatible
  compact SPL21 (not a new default); historical bare spl0 retained.
- Implementation-only optimizations: immutable record borrowing, vec.push
  and len/keep. No new source semantics from these changes.
- Inline static diagnostic origin-column correction; Windows serialized
  command-line preflight (32767 UTF-16 code units including NUL).
- Import paths are always root-relative. The Human and AI guides include
  complete examples and explicit root/dialect selection.
- Exact release compiler SHA-256:
  7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.
  Clean release-source rebuild SHA-256:
  6CE16D8944D28BADF774EE68237CAEC7CA929D1AFC3254C7B9F60CE38C24A59F.
  Rebuild passed; not bit-identical.
- Full clean native suite: 395 passed, one inherited ignored, no failures.
  Portable: 12 projects,22/22 tests,12 builds,8 stdlib selftest manifests.
  Independent origin 8/8 + prior7/7; Windows transport 99/99.
- R4 actual complex checks 170/170; 360/360 timed CLI outputs; R3/R4 expanded
  Rust 16/16 identical app/kernel source. R3 historical kernel measurement
  remains labeled as such, not R4 timing. Chart and methods: benchmarks/README.md.
- MIT Copyright 2026 Sandeep Jadam, separate third-party runtime notices.
- Experimental bounded language, no universal optimization or production claim.