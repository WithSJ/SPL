# SPL — Human Guide
**Short Programming Language | V20 canonical + verified refinement | v0.2.5 examples / v0.2.0 language | documentation revision 11 | 27 December 2026**

> **SPL is pronounced “Spell.”** Think of an AI program as a spell: the AI casts it, the compiler checks it, and the machine executes it. “The Spell Language for AI” describes the vision. The formal language name remains SPL.

## What SPL is

SPL is a compiled language designed for AI-assisted software development. The goal is to express useful programs with fewer model tokens without deliberately sacrificing functionality, correctness or safety. A person can write or read SPL as well. Its compact prefix notation avoids many punctuation and precedence rules of conventional code: + 2 3 means add 2 and 3. The order is operator then operands.

This is an engineering project, not a claim that AI programming is magic or shorter source always wins. Measure actual tokenizer output, source and reference/prompt costs, retries, correctness, native execution speed and resource use. Character savings are not automatically token savings. The target is meaningful, measured efficiency compared with equivalent safe Rust, C and Python.

## How the system works

| Stage | Purpose |
|---|---|
| Write | A person or AI writes a versioned plain-text SPL file. |
| Check | The compiler parses expressions, validates the module graph and statically checks types. |
| Expand | The compiler lowers checked source to safe Rust. |
| Compile | A compatible local Rust toolchain and GNU target/linker produce a native platform executable (Windows or verified Linux x86-64 GNU). |
| Run | The native executable evaluates the program with explicit bounded arguments/input where declared. |
| Test | The local project runner compares native stdout, stderr and exit status with fixtures. |

## Getting started on Windows

**Version selection:** V20 is the recommended canonical dialect, not the implicit
CLI default. Bare `spl --version` identifies the historical spl0 front end.
For this compiler use explicit refinement commands (optional SPL22 discussed below):
```powershell
& $spl --refine --dialect spl20 --version
& $spl --refine --dialect spl21 --version
& $spl --refine project --version
```
The exact release compiler reports respectively:
- spl 0.1.0 (spl20 finite f64 vectors; refinement A+C+B)
- spl 0.1.0 (spl21 compact structural prototype; refinement A+C+B)
- SPL project tool 1 (spl11/spl14/spl15/spl16/spl17/spl18/spl19/spl20/spl21/spl22)

Bare `--refine --version` is rejected; specify dialect or project. Canonical
V20 is always selected explicitly; project commands use the manifest dialect.

Use the release package (with explicit V20 dialect):

Release package: SPL-Windows-v0.3.0.zip. Verify its checksum with SHA256SUMS.txt on the release page. The compiler hash is in the SHA256SUMS.txt inside the package.

Extract to a normal local folder you control. Open PowerShell in the extracted package root. The native SPL compiler does not need Python; check, deps and expand do not invoke rustc. Native compile/build/test require a Rust compiler supporting edition 2024, the x86_64-pc-windows-gnu target and a working linker. The verified PC used rustc 1.100.1 with this target and linker. The archive does not install dependencies or download anything. Set up the needed toolchain separately if absent; rustup is optional if the toolchain is otherwise ready.

~~~powershell
rustc --version
rustup target list --installed
.\spl.exe --refine project --version
$spl = (Resolve-Path .\spl.exe).Path
~~~

### A first program

In an empty, trusted project root, create main.s20:

~~~text
module app
main = + 20 22
~~~

From that project root, with $spl set as above:

~~~powershell
& $spl --refine --dialect spl20 check main.s20
& $spl --refine --dialect spl20 expand main.s20
& $spl --refine --dialect spl20 compile main.s20
& .\build\app.exe
~~~

Expected result: 42. Use a fresh output destination for repeated builds rather than overwriting an existing artifact.

### A real application: finite mean

The package already contains examples/projects/finite-mean, a tested two-module SPL20 example. From the extracted package root:

~~~powershell
Set-Location examples\projects\finite-mean
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project test
& $spl --refine project build
& .\build\app.exe --input fixtures/values.txt
~~~

The sample reads 1.25, 2.75 and 4.5 on separate lines and produces 2.8333333333333335. A second fixture demonstrates recoverable overflow. Malformed data are explicitly mapped to 0 by this application: that is a sample policy, not automatic parser behavior.

To write returned text to a new file instead:

~~~powershell
& .\build\app.exe --input fixtures/values.txt --output result.txt
~~~

If result.txt exists, select another new name. The program does not replace an existing output. Project test builds and cleans its own temporary executable; project build refuses an existing declared output.

### Modules

main.s20:
~~~text
module app
import m lib/math.s20
main = m.double 21
~~~

lib/math.s20:
~~~text
module arithmetic
export double i64 -> i64
double x = * x 2
~~~

Import paths are relative to the project root. Public exports have explicit types; unexported functions stay private.

### Important: the current working directory is the import root

**Never assume that an import is relative to the source file that contains it.** Start the compiler in the intended project root. Every entry path, import path and manifest fixture path is relative to that current working directory, not the importing file or the folder containing a manifest.

For example, suppose your project looks like this:

~~~text
my-project/
  spl.project
  src/
    main.s20
    helper.s20
  fixtures/
    stdout.txt
~~~

src/main.s20:
~~~text
module app
import h src/helper.s20
main = h.double 21
~~~

src/helper.s20:
~~~text
module helper
export double i64 -> i64
double n = * n 2
~~~

spl.project:
~~~text
spl-project 1
dialect spl20
entry src/main.s20
output build/app.exe
test rooted
stdout fixtures/stdout.txt
end
~~~

fixtures/stdout.txt contains 42 followed by LF. From my-project, run:

~~~powershell
& $spl --refine --dialect spl20 check src/main.s20
& $spl --refine --dialect spl20 deps src/main.s20
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project test
~~~

These commands were verified with an isolated synthetic V20 project: direct check/deps succeeded, the manifest test passed 1/1, and the dependency listing was src/main.s20 then src/helper.s20. If the manifest itself is stored as manifests/nested.project, run from my-project with project test manifests/nested.project; all entry/import/fixture paths remain relative to my-project. That nested-manifest test also passed 1/1.

**Common mistake:** using import h helper.s20 in src/main.s20 while launching the compiler from my-project. This incorrectly asks the compiler for my-project/helper.s20. Our negative synthetic case reproduced the missing-file error. If instead you intentionally change directory to src and run a standalone check or compile there, src becomes the new invocation root; in that different context, import h helper.s20 is correct. We tested that standalone example too: native compile succeeded and the executable printed 42. Do not alternate invocation roots while keeping the same imports or manifest.

Keep inherited restrictions: root-relative plain files with matching dialect extension, no parent traversal, links or reparse points. These are independently tested synthetic documentation fixtures.

## What V20 supports

- Checked signed 64-bit integers, booleans, UTF-8 text and explicit finite binary64 floats.
- Flat immutable homogeneous vectors (including float vectors), scalar tuples, nominal records with scalar or text fields, checked access and updates.
- Typed optional values and recoverable results. Use the named recovery operation when failure is expected; arithmetic or bounds failures in ordinary expressions trap.
- Modules, typed public exports, private functions, and bounded structured control; no unbounded recursion.
- Optional reusable math, sequence and text modules in stdlib20. Copy only the matching .s20 modules required and import them. See STDLIB.md and the packaged stdlib20-selftest.project.
- A local manifest workflow: check, deps, build, test. The manifest defines entry, output and native test fixtures.

V20 uses exact ordered binary64 additions in float.sum, with checked errors. Floating-point rounding is inherent. Do not use binary64 as exact decimal money arithmetic.

## Safety, limits and responsibility

SPL's type, arithmetic and bounds checks aim to prevent accidental misuse. An ordinary language trap reports a source location and exits 101. Recoverable errors are typed values and are not the same as process failure.

Generated programs have a narrow explicit command-line data-transform interface: bounded UTF-8 arguments, an input file only when declared, and a new output file only for a text result. File/output limit: 1 MiB. Paths are plain, relative, confined to the trusted invocation directory, with links and reparse points rejected. Output creation refuses existing files. No shell execution occurs in project tests.

This is NOT a hardened sandbox. It assumes trusted operator, directories and local compiler/toolchain/PATH. Hostile concurrent directory changes and malicious tools are outside its guarantees; input hardlink aliases are not universally prevented. A failed write can leave partial newly created output. Vector, source, file and loop limits are not a global CPU/memory quota.

Arbitrary filesystem/network/process APIs, concurrency, FFI, recursive/general nested data, general mutable shared state, a global package registry and broad resource isolation are not available. The project is experimental, not a production-ready or universal Rust/Python replacement. Performance and efficiency vary by workload.

## Current release and development vision

Dialect spl20 is the recommended verified development release in this guide. Older dialects remain explicitly selectable. A separate V21 structural compact syntax is being evaluated; it is not adopted syntax for V20. Canonical V20 remains recommended: the experimental authoring comparison scored 65/105 on both variants, uncovered a shared project-path misunderstanding, and measured cold total token savings just 0.14% despite 9.5% source reduction. Do not switch based on shorter keywords alone. V21 allows a compact inline public declaration and optional extensionless imports, but the import root is still the invocation directory. Our separate synthetic V21 check/deps/native test passed 1/1 using import h src/helper from a root with src/helper.s21; the mistaken sibling-only path failed as expected. Do not mix V20 and V21 syntax; see the optional AI reference profile only if deliberately testing the prototype.

Longer-term goals include expressive general-purpose facilities, a larger tested library, portability, and practical AI-friendly toolchain workflows, with no reduction of safety requirements. The Spell identity is branding, not a syntax change.

## Documentation

- This human guide: concept, architecture, installation, hands-on use, examples and limitations.
- SPL_AI_REFERENCE.md: layered, exact V20 authoring grammar, operation semantics, limits and compiler/test workflow. Give an AI only the relevant reference sections when possible.
- Frozen distribution: PRIMER_SPL20.txt, README_FIRST.md, STDLIB.md and SPEC_SPL*.md describe full detailed version-specific semantics.

Both human and AI reference documents are versioned release artifacts. Update both when a verified version changes; preserve older documents and don't promote proposed syntax to stable documentation before validation.

## Historical v0.1.0 R4 version and verified refinement

**v0.1.0 compiler**, used unchanged through v0.1.2 distribution, is experimental; SPL20 and SPL21 identify
language dialects, not software versions. Compiler SHA-256:
7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.
V20 is recommended: explicitly use spl --refine --dialect spl20, or
spl --refine project with a spl20 manifest. Bare spl --version reports the
historical spl0 front end; bare --refine --version is rejected.
Optional V21 compact forms (including original canonical forms) are selected
with --refine --dialect spl21 and .s21 files, or a spl21 project manifest.
No semantic migration or new syntax is required for V20.

The release's implementation-only refinements cover immutable record borrowing,
vector push and len/keep optimization. They preserve language behavior, not
unconditional performance improvement. Inline static diagnostic source-column
mapping is corrected. On Windows, the project test runner preflights the actual
serialized command line against 32767 UTF-16 code units including terminating
NUL (executable, spaces, quotes/backslash escaping and supplementary characters
included). This is separate from logical argument byte limits; it is not a
general system sandbox.

Final native suite: 395 passed, one inherited ignored, no failures. Portable
samples: 12 projects, 22/22 tests, 12 builds; 8 standard-library selftest
manifests. Independently verified origin groups 8/8 plus prior 7/7, Windows
transport 99/99, and matching generated-code/behavior checks. The exact final
compiler also passed separate documentation V20 and V21 root-relative
synthetic check/deps/project check/deps/test/build with 1/1 native test per
dialect, both yielding 42. Clean offline source rebuild passed, not bitwise
identical due to build provenance; do not infer binary identity.

Measured comparison: [benchmark report](../benchmarks/README.md). R4 complex
170/170 functional+host checks, 360/360 exact timed CLI outputs; 16/16
expanded Rust parity R3/R4 for apps+kernels. Historical R3 kernel timings
are clearly identified, not new R4 timing. Local o200k_base source+config
SPL1545/Rust2761/Python2278/C4291; cold context4904/4361/3878/5891. R4 near-cap
CLI medians slower than Rust/C and faster than Python on these measured cases.
No universal token or timing claim.

## Historical v0.1.1 distribution update: AI skill and application example

This is a distribution-only release. The compiler is unchanged: v0.1.0 R4,
SHA-256 7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.
Version output remains spl 0.1.0 with explicit --refine --dialect spl20 or
spl21. No grammar, semantics, compiler-performance or binary-change claim.

The reusable [SPL authoring skill](../skills/spl-authoring/SKILL.md) teaches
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
Windows packages up to v0.2.5: projects/log-quality. Seven modules, 58 functions,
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
[Skill-guided toolkit evaluation](../benchmarks/SKILL_TOOLKIT.md).

## Historical v0.1.2 distribution update: log-quality summary optimization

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
[toolkit benchmark](../benchmarks/SKILL_TOOLKIT.md) for both versions.

## Historical v0.2.0 experimental prerelease: optional SPL22 dictionaries

SPL20 remains the recommended canonical dialect; SPL21 remains optional
compact experimental syntax. SPL22 is a new explicitly selected canonical
dialect (.s22), not a replacement for either. Both --dialect spl22 and
--refine --dialect spl22 select dictionary lowering; project manifest dialect
spl22. SPL21 compact declarations/aliases are not SPL22 syntax. Do not migrate
existing projects automatically.

Compiler SHA-256:
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Package tag v0.2.0 prerelease; internal CLI version still 0.1.0. Explicit
spl --refine --dialect spl22 --version reports "spl 0.1.0 (spl22 bounded
ordered dictionaries; refinement A+C+B)"; bare --version selects historical
spl0. Native Rust/GNU toolchain requirements unchanged.

A dictionary stores bounded insertion-ordered text keys and typed values.
Use dict.empty CAP and dict.set/dict.set_if_room for immutable updates;
dict.has/get/len/keys/values for inspection. Capacity 0..65536 entries,
exact UTF-8 key equality, first insertion order, replacing at cap allowed.
An absent strict insertion at full cap traps; set_if_room returns unchanged
dictionary after evaluating its operands. No recursive/nested containers,
removal, arbitrary I/O or global resource quota. Small dictionaries can be
slower than simple vectors; measure the workload.

Example src/main.s22 in a new trusted root (or use the skill starter):
```text
module app
main = dict.values dict.set_if_room dict.set dict.set dict.set dict.empty 2 "a" 1 "b" 2 "a" 9 "c" 3
```
```powershell
& $spl --refine --dialect spl22 check src/main.s22
& $spl --refine --dialect spl22 compile src/main.s22
& .\build\app.exe
```
Expected [9, 2] LF: replacement keeps position, absent c ignored at full cap.
Our separate synthetic starter tests ran check/deps/expand and all manifest
check/deps/test/build steps, native 1/1 both V20 and V22, actual outputs 42 and
[9, 2]. New SPL22 optional reference is part of updated reusable skill; load
only when explicit dialect requires it.

Canonical full compiler suite 436 passed + one inherited ignored. Independent
dictionary gates: 400 randomized cases, 6 Debug, 9 module/owned/NUL, 1 ABI,
7 cap, 17 trap, 34 malformed, 21 previous bytes, 3 namespace, 8 new parity,
35 actual native executables; lead checked 43 prior emitted-byte fixtures.
These are finite tests, not general correctness/security guarantees.
Application validation: new log-quality-dict22 project (source
examples/projects/log-quality-dict22; Windows packages up to v0.2.5: projects/log-quality-dict22)
preserves the prior log-quality example. Actual Claude first pass 29/29
native manifest tests. Independent 395/395 +21 selector checks, exact
physical row and field caps; no defects or repairs. Source proxy totals
o200k/cl100k 2189/2184 fixed-table to 2061/2056 dictionary; code-only
1843/1837 to1748/1742. Eight interleaved fresh process medians, exact outputs:
4096 summary initial25.57 / optimized-vector12.92 / dict22 12.34 /
minimal Python29.43 ms; 16000 79.71 /30.66 /28.55 /45.97 ms. Modest
1.07x gain vs optimized vector at 16k, 1.61x vs Python in this valid-input
cohort. Validate/filter within noise compared to vector. Main benefit
source simplification, not universal runtime or token savings. Prior
v0.1.2 source and evidence retained. See ../benchmarks/DICT22.md.

## Historical v0.2.1 example-only prerelease update

Compiler and language semantics unchanged from v0.2.0: exact SPL22 compiler
SHA-256 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
The optional SPL22 dialect and v0.2.0 skill remain unchanged; prefer explicitly
selected V20 unless the project needs dictionaries or requests V21/V22.
Internal CLI remains 0.1.0, distribution tag v0.2.1.

A new offline dependency planner example (source examples/projects/dependency-planner,
Windows packages up to v0.2.5: projects/dependency-planner) demonstrates a larger application
authored with the real project-local SPL skill by Claude Opus 5.6 high.
Original first draft frozen before any test: 7 meaningful modules, 39 functions,
4,786 source bytes. Independent 61 datasets: 122/122 raw functional stdout/file
checks, 42/42 stress timed exact outputs, zero source repairs. Native build
1129.968 ms, measured run medians 9.314–17.056 ms; no matched baseline for
this example or universal performance claim.

This offline planner emits a deterministic dependency plan only. It does not
execute tasks or commands. From its project root, with $spl set to the absolute
release compiler path:
```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project build
& $spl --refine project test tests/public.project
.\build\planner.exe --input fixtures/forward.txt --
```
The original author spl.project has no test cases; the separate public smoke
manifest adds a synthetic deterministic plan fixture without altering original
source. Build in fresh output location. Read application spec/manifest for
actual bounds and outputs. [Application evidence](../benchmarks/DEPENDENCY_PLANNER.md).

Token proxies o200k_base/cl100k_base: source 1210/1202, manifest22/22,
task1087/1086, whole skill1340/1345 plus five profiles2396/2390. Source
compactness is distinct from loaded references and actual provider costs.

New public aggregate retained-session study (historical v0.1.0 R4 compiler):
five sequential independent tasks, one retained GPT-6.2-Astra high author per
language, no future tasks/feedback or compiler before drafts frozen. Source
+config o200k SPL2549 vs Rust6156/Python4374 (-58.6%/-41.7%). Newly delivered
docs+program totals SPL7388/Rust7598/Python5816 (-2.76% vs Rust, +27.0% vs
Python). Including author build/readme output SPL8119 vs Rust8113/Python6256,
essentially tied with Rust, higher than Python. Raw correctness SPL126/126,
Rust/Python116/126 each; after public-spec diagnostic adjudication
126/126 each (raw row-limit diagnostic-text discrepancy retained, no repairs).
One author per arm/fixed sequence; no API billing/cache telemetry, matched
runtime comparison or universal causal learning claim.
[Warm-session aggregate report](../benchmarks/WARM_SESSION_REPORT.md).

## Historical v0.2.2 distribution update: Linux x86-64 GNU

New separately built Linux minimal compiler package:
SPL-Linux-x86_64-v0.2.2.tar.gz (672,297 bytes), SHA-256
7cf4736ca349eec866fdeaf33a39518c5fc063612bd1160bf88adfe9595b4ff7.
Contained bin/spl SHA-256
1889e02da4864fffb5579f5c3eb0daf5e72e96fc57abe54d9eb236d0c610635e.
Archive verification: 11 safe members, 7 internal checksums. This is a
minimal binary distribution, not the source/example/stdlib/skill package.
That archive needs the matching source zip for examples, stdlib,
specifications and skill source. From v0.3.0 on, the Linux and Windows packages
both include them. Historical skill v0.2.0 remains in prior releases; current compact skill v0.3.0 described below.

Verified Ubuntu 24.04 x86-64, glibc 2.39, Rust 1.100.1, GNU target/linker.
No universal Linux distro, musl, ARM, macOS or platform compatibility
claim. Internal CLI version remains 0.1.0, same explicit dialect and
manifest semantics; recommended canonical SPL20, optional V21/V22.

On the tested Linux platform, working in an empty trusted local directory:
```sh
sha256sum SPL-Linux-x86_64-v0.2.2.tar.gz
tar -xzf SPL-Linux-x86_64-v0.2.2.tar.gz
cd SPL-Linux-x86_64-v0.2.2
sha256sum -c SHA256SUMS.txt
spl="$(realpath bin/spl)"
"$spl" --refine --dialect spl20 --version
"$spl" --refine project --version
```
Compare the printed outer hash with the official asset checksum before extraction; verify the internal manifest after entering the extracted folder.
No global installation or sudo required. Create main.s20 in a trusted new
project root:
```text
module app
main = + 20 22
```
From that root, using the compiler's absolute path set above:
```sh
"$spl" --refine --dialect spl20 check main.s20
"$spl" --refine --dialect spl20 expand main.s20
"$spl" --refine --dialect spl20 compile main.s20
./build/app.exe
```
Expected 42. On Linux the generated file retains .exe naming for unchanged
project contracts but is a native ELF executable, not a Windows executable.
Check/deps/expand need no Rust invocation. Native compile/build/test need
a compatible edition-2024 Rust compiler and GNU linker for
x86_64-unknown-linux-gnu. Use a fresh output destination, never overwrite an
existing executable. Imports remain relative to invocation project root.
For source builds use the matching target:
```sh
cargo build --locked --release --offline --target x86_64-unknown-linux-gnu
cargo test --locked --offline --target x86_64-unknown-linux-gnu
```

Actual candidate CI: 435 passed + one inherited ignored on Linux (Windows
436 passed + one ignored), 100 fixture cases, 19 actual ELF checks and 7
exact symlink/hardlink/no-overwrite checks. This is targeted verification,
not a hardened system sandbox. Public CI run
https://github.com/WithSJ/SPL/actions/runs/52025622675
(source commit fb620a179aff133220341baedb015e6f2bb57d5e, CI commit d8ff7f1).
Compiler language/skill unchanged; no cross-platform bit-identical binary,
new semantics, runtime speedup or universal performance claim. Prior
Windows compiler SHA remains 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.

## Historical v0.2.3 distribution update: compact AI authoring skill v0.3.0

No compiler, grammar, language semantics or runtime change. Exact Windows
compiler unchanged:
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Linux compiler tarball remains exact previous
SPL-Linux-x86_64-v0.2.2.tar.gz, contained bin/spl SHA
1889e02da4864fffb5579f5c3eb0daf5e72e96fc57abe54d9eb236d0c610635e.
Windows/source ZIP names v0.2.3; Linux minimal tar and native binary unchanged.
Recommended canonical SPL20, optional explicit SPL21/SPL22. Prior skill
v0.2.0 remains available in prior releases; promoted skill v0.3.0 is compact R2.

**New skill asset:** SPL-AI-Skill-v0.3.0.zip (31,194 bytes), SHA-256
9EDFBBA818ADBEB3D46A173F79608E3DCB4532F272FFAD92A2435770099593EB.
SKILL.md SHA
0ED3F3D35B30E2C0CE408B3D25322A275E7DE208DFD91FD180A2428D764FDCAC.
All semantic files in spl-authoring are byte-identical to independently
tested R2, including its historical candidate heading; wrapper identifies
promoted v0.3.0. Archive 23 verified payloads. Compact always-load core
1002/996 local o200k/cl100k tokens, optional task profiles, actual full
v0.2.2 fallback for exact constraints, two copyable examples and direct
section anchors. Skill can be copied project-locally to
.agents/skills/spl-authoring (Codex) or .claude/skills/spl-authoring
(Claude Code); no auto-install or global settings change. Skill is reference
guidance, not model training or tool installation.

Independent matched R2 A/B (one GPT-6.2-Astra high author per arm, exact same
compiler/task conditions) current and compact each 139/139 raw functional
and host checks (112+27), 36/36 stress combined (18/18 each), no repairs and no fallback.
Actual local proxy counts:
| Metric | Current skill | Compact R2 |
| --- | ---: | ---: |
| o200k reference | 4086 | 3136 |
| o200k source+config | 1731 | 1545 |
| o200k task+ref+program | 7142 | 6006 |
| o200k including BUILD | 7606 | 6334 |
| cl100k reference | 4081 | 3117 |
| cl100k source+config | 1722 | 1539 |
| cl100k task+ref+program | 7117 | 5970 |
| cl100k including BUILD | 7577 | 6299 |

References -23.25%; actual measured task+ref+program -15.91% o200k /
-16.12% cl100k; including BUILD -16.72%/-16.87%. Earlier R1 lost overall
despite both 141/141 because 1470 fallback erased compact savings (actual
refs4391 vs4086, total7394 vs7130, +3.7%; BUILD +1.16%). R1 was not promoted.
Preserve that caution: smaller packet alone is not a guarantee of lower
total context. R2 exact tested bytes and full reference access retained.

Independent finite study, local public token proxies, not provider billing,
hidden reasoning, actual cache/server-load or universal AI model
correctness/performance. Do not infer language speedup, model training,
universal cold/context saving or new grammar from skill-only change.
Native verification after archive extraction: two packaged starters V20
and V22 plus both public copyable module/manifest and finite mean examples;
each direct check/deps/expand + project check/deps/test/build, 1/1 each,
actual outputs 42/[9,2]/42/3. Skill Creator structural validator pass.
[Compact skill A/B aggregate benchmark](../benchmarks/REFERENCE_AB_COMPARISON.md).

## v0.2.5 sample-only update: Capacity Manifest Audit

Compiler, language, grammar, standard library and compact authoring skill remain unchanged.
This example uses the public raw JSON tape library and five new pure SPL22
application modules to validate a bounded deployment manifest and report replica
totals. It is an offline diagnostic: no deployment, process launch or network.
Raw key spellings are intentional, not a general JSON object-key equality rule.
Read the example's CONTRACT.md and AI-REFERENCE.md for precise semantics.

Windows: native check, deps, 10/10 public tests and build passed. Independent
acceptance on the untouched first draft passed 236/236 exact checks (231
application/argument, five host protocol/safety), no repairs. The five application
modules total 6814 source bytes; no comparative provider token, speed or memory
claim. The unchanged parser is 7101 bytes.

From examples/projects/capacity-audit (Windows packages up to v0.2.5: projects/capacity-audit),
with the compiler on PATH and native GNU/Rust prerequisites installed:
```
spl --refine project check
spl --refine project test
spl --refine project build
.\build\capacity_audit.exe --input fixtures/meta_tie.json
```
Expected: `OK pools=2 enabled=2 active=6 inactive=0 peak=a`.
Applications return text errors with ordinary exit 0; host errors remain separate.
Fresh output filenames only, never overwrite. Windows capacity audit only;
no Linux capacity-app test claim. Existing Linux minimal v0.2.2 archive and AI
skill v0.3.0 remain byte-identical. Subsequent independent public [v0.2.4 Linux CI](https://github.com/WithSJ/SPL/actions/runs/52040431072)
verified 435 passing Rust tests (one ignored), 113 fixture checks, 13 JSON
sample cases and three extra native checks. Historical v0.2.4 docs describe
the earlier Windows-only release gate, before this follow-up.

Fresh v0.2.5 Windows package gate: 436 locked offline Rust tests passed,
zero failed, one inherited ignored (36 groups), and clean locked offline
release build succeeded. Rebuild SHA-256
770371CBE5CEBB0F5B6F13C555D9C9CD13CB2324548B6378B102CFAEFA84D824;
the distributed compiler remains byte-identical to v0.2.4. Different build
provenance, no bit-identical reproduction claim. All 17 packaged project
checks/dependencies/builds, 112 native manifest cases, eight stdlib
selftest manifests, two skill starters, and six extra native checks
(three each for JSON tape and capacity audit, including existing-output
refusal) passed. No app-specific Linux capacity-audit verification.


## Historical v0.2.4 library/sample-only update: JSON raw tape

Compiler, grammar and skill unchanged. Exact Windows compiler SHA-256
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Existing Linux minimal SPL-Linux-x86_64-v0.2.2.tar.gz and compiler remain
byte-identical; no new JSON application Linux-test claim. SPL AI skill
v0.3.0 ZIP unchanged SHA
9EDFBBA818ADBEB3D46A173F79608E3DCB4532F272FFAD92A2435770099593EB.
Recommended SPL20, optional V21/V22; explicit dialect/manifest as before.

A pure SPL library/example parses strict JSON into an ordered raw tape of
Unicode-scalar spans. Duplicate object keys and number lexemes stay in
source order and form; no decoded DOM or arbitrary new language/container
feature. Errors are negative error rows. Explicit parser limits: input
32768 bytes, 8192 tape tokens, depth64, 4096 raw string/number cap. This is a sample
library, not a compiler-native JSON feature, arbitrary document engine or
production/security guarantee. Original public contract and author
manifest preserved, public synthetic fixture manifest separate.

Actual untouched Claude first draft: two modules, 7367 source bytes;
reported local proxy source2589 + manifest23 tokens (not provider billing).
Independent 267 datasets tested in stdout and file modes, 534/534 raw exact
checks, 24/24 stress outputs, separate 9/9 host-safety cases (separate roots);
zero repairs. Median 16.775ms on 31.5KiB input, no matched comparator;
no universal speed/memory/security or token-savings claim. Separate
[JSON tape evaluation](../benchmarks/JSON_TAPE.md).

Source example examples/projects/json-tape; Windows packages up to v0.2.5: projects/json-tape.
Original src/json_tape.s22, src/main.s22, CONTRACT.md, BUILD.md, spl.project
and SHA256SUMS.txt preserved exactly. Separate tests/public.project contains
13 public synthetic cases (nested duplicates, Unicode raw, scalar, malformed
number/trailing comma/extra root/empty/high surrogate, depth/input/raw token/
token cap and argv). All 13 native cases passed. From the example root:
```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project test tests/public.project
& $spl --refine project build
.\build\json_tape.exe --input fixtures/nested_duplicate.json
.\build\json_tape.exe --input fixtures/nested_duplicate.json --output tape.txt
```
Output lines tag:start:count (Unicode-scalar offsets), stdout adds final LF;
file exact bytes without trailing LF. No payload args (ERROR:ARGS).
Negative tags -1 malformed, -2 byte cap, -3 token cap, -4 depth cap,
-5 raw string/number cap; count0 and ordinary exit0 for parser error row.
Existing output refused exit3. See example CONTRACT.md for exact tags,
parser behavior/limits and README for root-relative library reuse;
historical BUILD.md preserved. New example 34 files.
