# SPL - The Spell Language for AI

SPL (Short Programming Language, pronounced "Spell") is an experimental static
language for AI-assisted development. An AI casts a spell; the compiler checks
it; the machine executes it. The real goals are concise, expressive, correct
programs and measurable token efficiency, without equating fewer characters
with lower costs or compromising checks.

**Release v0.1.2 (distribution update)** | Windows x86-64 GNU | MIT for SPL-owned material.
Prefer canonical SPL20; optional backward-compatible compact SPL21 remains
experimental. Select the dialect explicitly; the bare CLI identifies historic
spl0. The release's exact compiler SHA-256 is
7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.

## Quick start

Download SPL-Windows-v0.1.2.zip from Releases and verify the external SHA256SUMS/checksum manifest. Source archive SPL-Source-v0.1.2.zip is separate. The source tree contains examples/projects; extracted Windows package contains projects/. Extract to
a normal local directory you control; run PowerShell there.
```powershell
$spl = (Resolve-Path .\spl.exe).Path
& $spl --refine --dialect spl20 --version
& $spl --refine project --version
```
Create main.s20 in a trusted new project root:
```text
module app
main = + 20 22
```
From that root, with $spl already set:
```powershell
& $spl --refine --dialect spl20 check main.s20
& $spl --refine --dialect spl20 expand main.s20
& $spl --refine --dialect spl20 compile main.s20
& .\build\app.exe
```
Expected: 42. No Python needed for the native compiler. Check/deps/expand need
no rustc invocation, but native compile/build/test require edition-2024 Rust,
Windows GNU target x86_64-pc-windows-gnu and working GNU linker. Tested rustc
1.100.1. The ZIP does not silently install tools. Use fresh output paths.

For a manifest project, run from its root:
```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project test
& $spl --refine project build
```
Import paths are invocation-root-relative, not source-file-relative. From the
root, src/main.s20 imports src/helper.s20 with import h src/helper.s20, never
import h helper.s20. Project operations read the manifest dialect. Both
V20 and optional V21 documentation fixture projects passed 1/1 native tests.

## Source build and verification

With required local Windows GNU toolchain installed:
```powershell
rustc --version
cargo --version
cargo build --locked --release --offline --target x86_64-pc-windows-gnu
cargo test --locked --offline --target x86_64-pc-windows-gnu
$compiler = (Resolve-Path .\target\x86_64-pc-windows-gnu\release\spl.exe).Path
& $compiler --refine --dialect spl20 --version
```
Clean offline sanitized source suite: 395 passed, one inherited ignored,
zero failures. Portable examples: 12 projects, 22 tests, 12 builds, 8 stdlib
selftest manifests. Clean rebuild is behaviorally verified, not bitwise
reproducible; exact shipped compiler hash above.

## v0.1.2 distribution update: log-quality summary optimization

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

## Historical v0.1.1 first-pass evidence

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

## Documentation

- [Human guide](docs/SPL_HUMAN_GUIDE.md): concept, architecture, getting started,
  examples, limits.
- [AI reference](docs/SPL_AI_REFERENCE.md): compact always-load core, optional
  semantic profiles, exact version/type rules and verification. Load only
  relevant sections; consult detailed SPEC/PRIMER files for uncommon cases.
- [Documentation release gate](docs/DOCS_RELEASE_GATE.md): both guides verified
  and updated with every release.
- [Release notes](CHANGELOG.md): version, refinement and verification.
- [Benchmark](benchmarks/README.md): chart, aggregate CSV and caveats.

## Measured results

![SPL comparison](benchmarks/SPL_COMPARISON.png)

Four independently authored first drafts (ordinary SPL, Rust, Python, C) passed
170/170 each (680/680). Exact R4 compiler refined same-source 170/170 functional
and host checks, 360/360 timed CLI outputs; R3/R4 expanded Rust matched 16/16.
Historical R3 kernel timings are separately labeled, not new R4 timings.

| Language | Source + config tokens | Cold task/reference/source/config |
| --- | ---: | ---: |
| SPL | 1545 | 4904 |
| Rust | 2761 | 4361 |
| Python | 2278 | 3878 |
| C | 4291 | 5891 |

Local o200k_base tokenizer proxy, not provider billing/reasoning. SPL source
was shorter, but cold totals higher than Rust/Python. Three near-cap R4 CLI
medians (telemetry/inventory/queue) 31.032 / 57.017 / 51.690 ms: slower than
Rust/C, faster than Python in this comparison. See benchmark methods and
historical kernel caveats; no universal source/cold/speed/server claim.

## Scope and limits

Checked scalar integers, booleans, text, finite binary64, flat immutable
vectors, scalar tuples, nominal records, typed optional/recoverable outcomes,
bounded iterations, module interfaces and project testing. Explicit bounded
local CLI data transforms only; trusted directories and toolchain. Not a
hardened sandbox. No arbitrary networking, filesystem/process APIs,
concurrency, FFI, recursive/general nested data or global resource quota.
Experimental language, not production-ready or a full Rust/Python replacement.

Specific reproducible feedback welcome: minimal source, expected/actual
output/status, explicit dialect, platform/toolchain. Do not share secrets.
MIT Copyright 2026 Sandeep Jadam for SPL-owned material; third-party linked
runtime notices and terms supplied separately, not relicensed under MIT.