# SPL - The Spell Language for AI

SPL (Short Programming Language, pronounced "Spell") is an experimental static
language for AI-assisted development. An AI casts a spell; the compiler checks
it; the machine executes it. The real goals are concise, expressive, correct
programs and measurable token efficiency, without equating fewer characters
with lower costs or compromising checks.

**Release v0.3.0 prerelease** | Windows x86-64 GNU; Linux x86-64 GNU (Ubuntu 24.04 tested) | MIT for SPL-owned material.
Prefer canonical SPL20; optional SPL23 (let bindings, f64 floats), bounded SPL22 and
backward-compatible compact SPL21 remain experimental. Select the dialect explicitly;
the bare CLI identifies historic spl0. v0.3.0 changes the compiler, so the v0.2.5
Windows compiler hash no longer applies; see Releases for the current checksums.

**The language in one file: [SPL.md](SPL.md)** describes SPL23, which includes
SPL20 and SPL22. Read it first; the per-dialect `SPEC_SPL*.md` files are reference.

## A stable language

SPL23 is SPL 1: a program that builds today keeps building and keeps its
results; new things come as new names and packages. See
[docs/COMPATIBILITY.md](docs/COMPATIBILITY.md). CI runs the tests of every
SPL23 project in the repository to hold this.

## Known limitation: AI models do not know SPL yet

Python and Rust are in every model's training data; SPL is new, so today an AI
must read the spec before it writes SPL. In benchmark round 2
([docs/BENCHMARK_V2.md](docs/BENCHMARK_V2.md)) a fresh AI read 2,784 tokens of
docs (SKILL.md and SPL.md) first. Its program itself was the smallest of the
three (1,004 tokens, against 1,101 for Python and 1,428 for Rust), but with the
docs a single program cost 3.4x the tokens of the Python one.

The docs are a one-time cost per session: at 97 tokens saved per program, they
pay for themselves after about 29 programs, and sooner with prompt caching, so
for a large project the cost is small. It goes away as more people use SPL and
public SPL code grows, because future models will learn SPL from their training
data and need little or no documentation. Until then, keep SPL.md short and
complete, so an AI needs only that one page.

## What is new in v0.3.0

- SPL23 dialect (`--dialect spl23`, `.s23`): `let NAME VALUE BODY` and plain f64
  floats (`1.5`, `+.`, `*.`, `float.sqrt`, `float.floor`, `float.pow`, f64 record fields), bit operations on
  i64, and raw byte input and output. See SPEC_SPL23.md.
- Clearer diagnostics for reserved names and infix-style trailing tokens.
- SPM, an offline package manager built for AI: `spm search|info|add|install|verify|list`
  plus token-cheap docs `spm guide`, `spm index`, `spm doc NAME[.FN]`. See SPM.md,
  packages/llms.txt and docs/SPM_AI_DOCS.md.
- Window programs with the native widgets of Windows and Linux (SPL23, package gui):
  see docs/GUI.md and examples/projects/gui-todo.
- Packages (0.1.0, SPL20): fixed, vec3, ppm, sort, rand, strx, json, stats, kv, csv, ascii, ini.
- Ray tracer examples: examples/projects/raytracer (SPL20) and raytracer23 (SPL23),
  with a benchmark against Python and Rust in benchmarks/raytracer.
- Linux and Windows CI on pull requests and pushes to main (ci/*-preflight.sh), and cargo aliases
  `build-linux`, `test-linux`, `run-linux`. The default Windows build is unchanged.

The v0.2.5 notes below describe the previous release.

## Quick start (Windows)

Download SPL-Windows-v0.3.0.zip from Releases (Linux: SPL-Linux-x86_64-v0.3.0.tar.gz) and check it against SHA256SUMS.txt there. Each package has spl, spm, the packages/ registry, docs and examples/projects; start with its README_FIRST.md. SPL-Source-v0.3.0.zip is the full source. Extract to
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

### Formatting

Run `spl fmt src/main.s23 src/helper.s23` to format named files in place
(`.s2` through `.s23`, including compact SPL21). Run `spl fmt` from the project
root to format the `spl.project` entry and its imports, skipping installed
packages under `pkg/`. Imports must resolve from the current directory.
`spl fmt --check [FILE...]` writes nothing and prints `would change PATH` for
each file that needs formatting. It exits 1 for changes or syntax errors and
0 when clean.

### Running without Rust

`spl run src/main.s23 [--input FILE] [--output FILE] [-- ARG...]` runs an SPL20 to
SPL23 program at once, with no Rust toolchain and no files written; without an
entry it runs the one in `spl.project`. Output, traps and exit codes are those of
the compiled program, and window programs open their window. `spl project test
--interpret` runs a project's cases the same way. Compile what has to be fast: the
ray tracer example takes 1.5 s interpreted and 0.1 s compiled.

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
Historical v0.1.0 clean offline sanitized source suite: 395 passed, one inherited ignored,
zero failures. Portable examples: 12 projects, 22 tests, 12 builds, 8 stdlib
selftest manifests. Clean rebuild is behaviorally verified, not bitwise
reproducible; historical R4 binary hash is documented in the prior release.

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
[JSON tape evaluation](benchmarks/JSON_TAPE.md).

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

Fresh v0.2.4 Windows gate: clean locked 436 passed, zero failed, one inherited
ignored (36 groups); rebuild SHA-256
D71083B7871B6D15E3E0A96DF12EF15539D0999869C43362D8AB64EFCD00C3D2
differs from unchanged shipped 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Build provenance differs; no causal or bit-identical claim. Entire Windows
package 16 project builds, 102 native manifest cases (including13 JSON),
8 stdlib, 2 skill starters passed. JSON extra native3/3: exact stdout,
output bytes without LF, repeat existing-output refused exit3 and unchanged
file. No app-specific Linux tests; verified earlier Linux compiler/tar reused.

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
[Compact skill A/B aggregate report](benchmarks/REFERENCE_AB_COMPARISON.md) | [chart](benchmarks/REFERENCE_AB_COMPARISON.png) | [CSV](benchmarks/REFERENCE_AB_AGGREGATE.csv).

Fresh v0.2.3 Windows gate: clean locked 436 passed, zero failed, one inherited
ignored (36 result groups); clean rebuild SHA-256
6A512161C7AA34388EA2753FDAE9116C11CA6DE5FE6450AF15A7587372B45343 differs
from unchanged shipped 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Build provenance differs; no causal or bit-identical claim. Packaged 15
projects built, 89 manifest cases, eight stdlib tests and both exact
promoted skill starters check/deps/test/build/native stdout passed. Linux
minimal tar unchanged, prior Linux CI verification retained.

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
both include them. Historical skill v0.2.0 is superseded by the optional compact skill v0.3.0; exact prior skill remains available.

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
For source builds use the matching target (`.cargo/config.toml` defaults to
Windows GNU, so a plain `cargo build` fails on Linux):
```sh
cargo build --locked --release --offline --target x86_64-unknown-linux-gnu
cargo test --locked --offline --target x86_64-unknown-linux-gnu
```
The same commands are available as `cargo build-linux --release` and
`cargo test-linux`.

Actual candidate CI: 435 passed + one inherited ignored on Linux (Windows
436 passed + one ignored), 100 fixture cases, 19 actual ELF checks and 7
exact symlink/hardlink/no-overwrite checks. This is targeted verification,
not a hardened system sandbox. Public CI run
https://github.com/WithSJ/SPL/actions/runs/52025622675
(source commit fb620a179aff133220341baedb015e6f2bb57d5e, CI commit d8ff7f1).
Compiler language/skill unchanged; no cross-platform bit-identical binary,
new semantics, runtime speedup or universal performance claim. Prior
Windows compiler SHA remains 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.

Fresh Windows v0.2.2 gate: clean locked regression 436 passed, zero failed,
one inherited ignored. Clean rebuild SHA-256
5A0A0EE63F4B62663E797CB00AEFDCC0FC93CE6F472E5E3CB687A4C633F74FD7
has a different hash; build provenance differs. Exact shipped Windows compiler unchanged
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50,
not claimed bit-identical with rebuild. Separate staged Windows package:
15 projects checked/dependencies/built, 89 public native cases, 8 stdlib
selftest manifests and both skill starters passed. Linux package evidence
remains separate. v0.2.1 verification is historical.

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
actual bounds and outputs. [Application evidence](benchmarks/DEPENDENCY_PLANNER.md).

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
[Warm-session aggregate report](benchmarks/WARM_SESSION_REPORT.md) | [Chart](benchmarks/SPL_WARM_SESSION_CHART.png) | [Token CSV](benchmarks/WARM_TOKEN_ACCOUNTING.csv).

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
v0.1.2 source and evidence retained. See benchmarks/DICT22.md.

Portable package verification: 14 projects, 80 native manifest tests, 8
standard-library selftest manifests; both skill starters 1/1. Public synthetic
29-case app fixtures included; independent hidden datasets/oracles withheld.

Clean locked source rebuild SHA-256
FEE7832C7C52B0C362F75B9A7EBAAE48092C4BA10A1142B4E49D2BEB48FB7E0D
differs from exact shipped candidate 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50
because build provenance/path varies; no bit-identical reproducibility claim.
Actual 16k summary peak working set: dictionary 12.15 MiB, optimized vector
11.68 MiB, minimal Python 18.58 MiB. Process peak, not allocator quota; modest
extra memory versus vector, lower than Python on this case only. Source proxy
o200k -5.85%, code-only -5.15%; not cold-context or provider cost savings.

Updated reusable optional dictionary skill: SPL-AI-Skill-v0.2.0.zip
SHA-256 73ADEF38F9B6A5687215A6BCABAD993F96AA56A0EA4C89F7C30F2488E2E3E6EA;
SKILL.md SHA-256 2D63612DB3DA3C80698667D06FFC7DF918EC6E74B5DD6B88E34C009F3EE25AE2.
Skill source at skills/spl-authoring, structural validation passed and 22
archive payloads verified. SKILL.md local token proxies o200k/cl100k
1340/1345; optional dict22 profile 597/595. Do not load dictionary profile
for V20/V21 tasks; no general model-success or cold-context guarantee.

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