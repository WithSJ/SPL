# SPL - The Spell Language for AI

SPL (Short Programming Language, pronounced "Spell") is an experimental static
language for AI-assisted development. An AI casts a spell; the compiler checks
it; the machine executes it. The real goals are concise, expressive, correct
programs and measurable token efficiency, without equating fewer characters
with lower costs or compromising checks.

**Release v0.1.0** | Windows x86-64 GNU | MIT for SPL-owned material.
Prefer canonical SPL20; optional backward-compatible compact SPL21 remains
experimental. Select the dialect explicitly; the bare CLI identifies historic
spl0. The release's exact compiler SHA-256 is
7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.

## Quick start

Download SPL-Windows-v0.1.0.zip from Releases and verify the external SHA256SUMS/checksum manifest. Source archive SPL-Source-v0.1.0.zip is separate. The source tree contains examples/projects; extracted Windows package contains projects/. Extract to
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