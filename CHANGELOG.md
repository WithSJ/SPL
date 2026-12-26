# SPL v0.1.2 - distribution-only application optimization

Compiler unchanged (v0.1.0 R4, SHA-256
7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D);
language grammar, semantics, CLI version and AI skill unchanged. The earlier
v0.1.1 original first-draft project and evidence remain preserved. This is an
application-source optimization, not a new compiler feature.

The scoped Claude Opus high optimization of the log-quality example hoists
keys and reuses sums, then uses a fixed 65-slot sentinel with existing
checked put. Final app passes 29/29 native manifest tests; independent
verification 395/395 checks plus 21 selector checks, including exact caps.
Do not confuse these app checks with the unchanged compiler's 395 passed
and one inherited ignored suite.

In eight interleaved fresh-process runs on valid inputs including startup/IO,
summary median 4096 rows initial26.97 → r1 21.59 → r2 13.57 ms (minimal
Python 31.65); 16000 rows 82.94 →63.74 →32.03 ms (minimal Python 46.96).
Validate/filter effectively unchanged. Peak process WS optimized SPL
5.86–11.68 MiB vs Python 13.27–19.06 MiB. Python does not implement full
host path policy; no universal speed, resource, safety or server claim.

Tradeoff: source 9,023 → 9,665 bytes; 58 → 61 functions; source tokenizer
proxies o200k 2,045 →2,189 and cl100k 2,040 →2,184 (~7% more tokens).
Deliberate performance tradeoff, not improved token compression. See
[toolkit benchmark](benchmarks/SKILL_TOOLKIT.md) for both versions.

---

# SPL v0.1.1 - distribution update

This is a distribution-only release. The compiler is unchanged: v0.1.0 R4,
SHA-256 7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.
Version output remains spl 0.1.0 with explicit --refine --dialect spl20 or
spl21. No grammar, semantics, compiler-performance or binary-change claim.

The reusable [SPL authoring skill](skills/spl-authoring/SKILL.md) teaches
project-local AI agents the exact core grammar, module/project-root rules,
native verification and selective feature profiles. Use canonical SPL20 with
--refine; optional SPL21 remains experimental. SKILL.md SHA-256:
FD47CC2ABF669D24E047F7ED27418ECEE7F838096EFF1945CC74F276A269A0A6.
Standalone skill ZIP SHA-256:
760690C180718408402CA5BFD3FF5B2F3D60881D7523F77402F691FC0F5154AD.

For Codex copy the entire skill into a project-level .agents/skills/spl-authoring
folder and invoke $spl-authoring; for Claude Code, .claude/skills/spl-authoring
and /spl-authoring. In other clients use their documented skill conventions or
explicitly provide SKILL.md and needed references. No automatic global install,
no hooks, no permission grant; a separate compiler/toolchain remains required.

New log-quality sample: source repository examples/projects/log-quality,
Windows distribution projects/log-quality. Seven modules, 58 functions,
9,023 source bytes. Claude Opus 5.6 high first draft, guided by the actual
project-local skill, passed 29/29 native manifest tests. Independent Astra
verification 385/385 checks plus 10 host gates, 52 datasets (~16k rows, 743KB),
zero source repairs. These are this project's test results, not a guarantee
of arbitrary model/program success. Public example and manifest fixtures are
included; private heldout oracle/dataset/agent records are not released.

Run from the log-quality project root, with $spl set to the release compiler's
absolute path:
```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project test
& $spl --refine project test tests/crlf.project
& $spl --refine project build
.\build\logquality.exe --input fixtures/input/mixed.tsv -- summary 500
.\build\logquality.exe --input fixtures/input/mixed.tsv -- filter ERROR "*" 1000
.\build\logquality.exe --input fixtures/input/mixed.tsv -- validate
```
The main manifest has 28 native cases; the CRLF manifest has one. Build writes
build/logquality.exe. See the application's README and APPLICATION_SPEC.md for
the exact flags and data contract. Build in a fresh checkout or copied example;
existing executable output is refused.

Local proxy token accounting: o200k_base/cl100k_base source 2045/2040,
manifest 855/850, SKILL.md 1248/1253, four selected profiles 1799/1795.
No actual provider billing, hidden reasoning or universal model-load claim.
[Skill-guided toolkit evaluation](benchmarks/SKILL_TOOLKIT.md).

Matched toolkit timing: SPL faster than the minimal standalone Python reference in five of six tested valid-input cases, but 16,000-row summary 1.77x slower; seven interleaved runs, startup/input IO included. Peak working set SPL 5.87–11.74 MiB, Python 13.21–19.09 MiB; Python lacks full host path policy. See benchmarks/SKILL_TOOLKIT.md for method and caveats.

---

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