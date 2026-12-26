# SPL ("Spell") roadmap
SPL is an experimental statically checked language for AI-assisted native software development. The aim is to make useful programs concise in actual language-model tokens while preserving correctness and predictable native behavior. No universal speed, cost, or memory claim.

- **Verified v0.1.0 baseline:** canonical SPL20 with explicit refinement selection; optional SPL21 compact forms. Retain compatibility and prior release artifacts.
- **AI authoring toolkit:** reusable project-local skill, always-load core plus selective profiles; exact version, toolchain and scope. Maintain a human guide and AI reference with every verified release.
- **Practical larger applications:** complete real bounded programs with typed modules, documented input, failure handling, native integration and independent fixture oracles. The next example is an offline service-log analyzer (summary/filter/validate). Keep architecture practical rather than maximizing module or line counts.
- **Evidence-led refinement:** measure first-pass model correctness, source and context tokens, repeated/warm tasks, native runtime and peak memory against equivalent checked baselines. Fix reproducible parser/checker/codegen/ownership/usability defects using narrowly scoped, regression-tested changes.
- **General capabilities:** evaluate actual user/application requirements before introducing richer data types, storage, external integration or toolchain changes. Keep explicit semantics, safe limits and version gates; don't imply full Rust/Python feature parity.
- **Release gate:** preserve old modes, run full regression and native example tests, independent benchmark/verification, clean offline build, source/package SHA-256, MIT and necessary third-party notices, two synchronized docs, changelog and reproducible examples. Publish only after these gates pass.

Implementation guidance: state assumptions, choose the simplest adequate design, make small verifiable changes, test actual entrypoints, avoid unrelated cleanup and never silently claim untested behavior. Report remaining limitations honestly.
