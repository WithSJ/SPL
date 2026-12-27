# SPL v0.2.5 - Capacity Manifest Audit sample

## Unreleased

- Job programs: an SPL23 root module with `init`, `ask` and `reply` can read and write
  files, run programs and send HTTP requests, each only where `--allow` on the command
  line permits it. The functions stay pure, and `--input replies.txt` tests a program
  without side effects. See docs/JOBS.md.
- Export signatures accept dictionaries of lists, such as `dict [i64]`, which already
  worked inside a module.
- Package archive 0.3.0 reads ZIP entries with a password (`zipkey.read`): WinZip AES
  and ZipCrypto. New package crypt 0.1.0 below it: SHA-1, HMAC, PBKDF2, AES.
- Packages deflate, archive, markup and office 0.3.0: ZIP entries and XLSX sheets
  over 64 KiB with `inflate_max`, `zip.read_max`, `zip.add_max`, `xlsx.cells_max` and
  `xlsx.rows_max`, which take the largest size as an argument (at most 16 million
  bytes, with project limits to match), and `xlsx.build` writes a one-sheet workbook.
  `xlsx.rows` and `cells` now return `error.overflow` when the shared strings are over
  the size; 0.2.0 returned empty cells instead.
- Window programs: an SPL23 root module with `init`, `view` and `update` instead of
  `main` opens a native window (Windows controls, GTK 3 on Linux). Package gui 0.1.0
  builds the view, `--input events.txt` replays events without a window for project
  tests, and `SPL_GUI_SHOT=shot.png` saves a picture. See docs/GUI.md.
- Windows of package gui on Windows: a window keeps its focus when another one was
  active, Tab leaves an `area`, Esc in one no longer closes the window, a radio is
  not chosen by getting the focus, an emoji is one event, and minimizing a window
  whose `row` holds only a `gap` or `line` no longer stops the program. On Linux Tab
  leaves an `area` too, and the caret in one stays when the program changes the text.
- `spl run` counts the first call of a recursive `main`, `init`, `view` or `update`
  towards the depth limit, like the compiled program.
- ARM Linux and macOS (Apple silicon and Intel) are tested on every change and get
  release archives. Windows of package gui open on Windows and Linux only.
- `map` and `keep` use all processors when their body has a loop, or calls a
  function with one, and the list takes over a millisecond. Results and traps are
  those of one thread. The environment variable SPL_THREADS sets a lower number.
- `gl.map CODE n xs` computes a list on the graphics card with OpenGL 4.3, in any
  SPL23 program on Windows and Linux. Only programs that use it contain its fixed
  runtime. Opt in only for trusted code with `SPL_TRUSTED_GPU=1`. See docs/GPU.md.
- Package gpu: canvases for window programs, drawn by the graphics card with
  OpenGL 3.3 on Windows and Linux: 2D shapes without a shader, GLSL shaders for
  every pixel, 3D meshes, mouse and key events. See docs/GPU.md.
- `spl run` interprets SPL20 to SPL23 programs, window programs included, without a
  Rust toolchain, and `spl project test --interpret` runs project cases that way.
  Output, traps and exit codes are those of the compiled program; compute-heavy
  programs are many times slower.
- `spl fmt` formats named sources or a project's reachable modules in place.
  Project formatting skips `pkg/`. Use `spl fmt --check` to check without writing.
- AI memory, first part (docs/AI_VIEW.md): `spl --ai-view ...` builds programs whose
  traps also print the active calls with short views of their arguments, found by
  replaying the run; `spl --refine --dialect spl23 map FILE` prints a compact map of
  records and functions. Builds without `--ai-view` are unchanged. tests/ai_view_cli.rs.
- `spl mem ask PROGRAM --fn NAME` shows the first calls of a function with their
  arguments and results, in a program built with `--ai-view`. Trap card benchmark:
  benchmarks/ai_view/RESULTS.md (no gain on 12 small seeded bugs).
- `spl-mcp`: an MCP server with spl_check, spl_map, spl_build, spl_run and spl_ask, so
  AI agents can use these tools directly (docs/AI_VIEW.md; tests/spl_mcp_cli.rs).
- `--refine` (SPL20, SPL21) and SPL22 onwards build a loop's next state by
  consuming the old one, through `if`, `let`, matches and helper calls, instead of
  copying it. Read-only matches and element reads borrow, and `text.at`,
  `text.slice` and `text.len` in a loop remember the last position. Results and
  traps are unchanged; tests/refine_d_cli.rs compares them with the plain compiler.
- Packages sort 0.2.0 (merge sort instead of insertion sort) and stats 0.2.0 (uses it).
- `spm install` can be repeated after it stopped half-way, replaces each file in one
  step, says when it takes over files that were already there, and refuses package
  directories that are links or Windows junctions. `spm verify` notices a cut
  `spl.lock`. spm no longer writes files larger than it reads.
- Imports, manifest entries and fixtures need the exact file name, and imports need
  `/`, on Windows too: a project that builds there now also builds on Linux.
- `spl project test` runs up to four cases at a time; the report keeps its order.

## v0.3.0 experimental prerelease: SPL23, SPM and AI docs

Compiler and tools change in this release.

- New SPL23 dialect: `let` bindings and f64 floats with checked traps (overflow,
  division by zero, domain). SPEC_SPL23.md; tests in tests/spl23_cli.rs and
  tests/spl23_float_cli.rs.
- SPL23 bit operations on i64: and, or, xor, not, shl, shr, ushr (tests/spl23_bit_cli.rs).
- SPL23 raw byte input (`main args bytes`) and byte output (tests/spl23_bytes_cli.rs), text from code points
  and UTF-8 bytes, and text.cmp.
- Diagnostics: reserved declaration and export names, and trailing tokens after a
  complete prefix expression, now explain the fix.
- New `spm` binary: offline local registry in packages/, installs to pkg/, spl.lock
  with SHA-256 per file, spl.deps. AI docs: `#:` lines in package sources,
  `spm guide`, `spm index`, `spm doc NAME[.FN]`, generated packages/llms.txt.
- Twelve SPL20 packages at 0.1.0: fixed, vec3, ppm, sort, rand, strx, json, stats,
  kv, csv, ascii, ini; selftest projects pkg-selftest and formats-selftest.
- Ray tracer examples (SPL20 and SPL23) and benchmarks/raytracer.
- Linux CI workflow; .cargo/config.toml keeps the Windows GNU default and adds
  Linux aliases.
- Windows CI workflow (ci/windows-preflight.sh). ci/package.py builds and checks the
  release archives; the Linux one is built by the Linux package workflow.
- Linux gate: 460 locked offline Rust tests and ci/linux-preflight.sh passed.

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

From examples/projects/capacity-audit (Windows package: projects/capacity-audit),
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


---

# SPL v0.2.4 - JSON raw tape library/sample update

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

Source example examples/projects/json-tape; Windows projects/json-tape.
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

---

# SPL v0.2.3 - compact AI skill distribution update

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

Fresh v0.2.3 Windows gate: clean locked 436 passed, zero failed, one inherited
ignored (36 result groups); clean rebuild SHA-256
6A512161C7AA34388EA2753FDAE9116C11CA6DE5FE6450AF15A7587372B45343 differs
from unchanged shipped 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Build provenance differs; no causal or bit-identical claim. Packaged 15
projects built, 89 manifest cases, eight stdlib tests and both exact
promoted skill starters check/deps/test/build/native stdout passed. Linux
minimal tar unchanged, prior Linux CI verification retained.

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
[Compact skill A/B aggregate benchmark](benchmarks/REFERENCE_AB_COMPARISON.md).

---

# SPL v0.2.2 - Linux distribution-only prerelease update

New separately built Linux minimal compiler package:
SPL-Linux-x86_64-v0.2.2.tar.gz (672,297 bytes), SHA-256
7cf4736ca349eec866fdeaf33a39518c5fc063612bd1160bf88adfe9595b4ff7.
Contained bin/spl SHA-256
1889e02da4864fffb5579f5c3eb0daf5e72e96fc57abe54d9eb236d0c610635e.
Archive verification: 11 safe members, 7 internal checksums. This is a
minimal binary distribution, not the source/example/stdlib/skill package.
Use matching SPL-Source-v0.2.2.zip for examples/project manifests, stdlib,
specifications and skill source. The Windows package SPL-Windows-v0.2.2.zip
and separate skill SPL-AI-Skill-v0.2.0.zip retain their previous compiler/skill.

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

Fresh Windows v0.2.2 gate: clean locked regression 436 passed, zero failed,
one inherited ignored. Clean rebuild SHA-256
5A0A0EE63F4B62663E797CB00AEFDCC0FC93CE6F472E5E3CB687A4C633F74FD7
has a different hash; build provenance differs. Exact shipped Windows compiler unchanged
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50,
not claimed bit-identical with rebuild. Separate staged Windows package:
15 projects checked/dependencies/built, 89 public native cases, 8 stdlib
selftest manifests and both skill starters passed. Linux package evidence
remains separate. v0.2.1 verification is historical.

---

# SPL v0.2.1 - example-only prerelease update

Compiler and language semantics unchanged from v0.2.0: exact SPL22 compiler
SHA-256 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
The optional SPL22 dialect and v0.2.0 skill remain unchanged; prefer explicitly
selected V20 unless the project needs dictionaries or requests V21/V22.
Internal CLI remains 0.1.0, distribution tag v0.2.1.

A new offline dependency planner example (source examples/projects/dependency-planner,
Windows package projects/dependency-planner) demonstrates a larger application
authored with the real project-local SPL skill by Claude Opus 5.6 high.
Original first draft frozen before any test: 7 meaningful modules, 39 functions,
4,786 source bytes. Independent 61 datasets: 122/122 raw functional stdout/file
checks, 42/42 stress timed exact outputs, zero source repairs. Native build
1129.968 ms, measured run medians 9.314â€“17.056 ms; no matched baseline for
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
[Warm-session aggregate report](benchmarks/WARM_SESSION_REPORT.md).

Final package verification: clean locked source suite 436 passed + one
inherited ignored, exact v0.2.1 clean rebuild SHA-256
9EDD3EAF88DE1D63777D896ECF860E98520AF3C0E5865F7F1C7E56BE9A6B0619
differs from unchanged shipped 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50
due to build provenance/path; no bit-identical claim. Packaged 15 project
builds, 89 public native cases, eight stdlib and both skill starters pass.
Planner separate tests/public.project 9/9: forward, empty, Unicode/repeated
deps, invalid priority, duplicate, missing, cycle, capacity, args. Native
forward stdout OK|4 build,test,deploy,docs. Output file exact bytes without
trailing LF; repeat returns exit3 with existing file unchanged. Original
author manifest/source preserved, public fixtures separate.

---

# SPL v0.2.0 - experimental prerelease

## v0.2.0 experimental prerelease: optional SPL22 dictionaries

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
examples/projects/log-quality-dict22; Windows projects/log-quality-dict22)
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

Supplemental stress (separate from 436 canonical and 400 randomized native
cases): three direct old-dict key-expression native cases passed; 611 bounded
malformed/mutation cases, 599 deterministic rejects, 12 accepted with exact
ordinary/refine expansion bytes, 9 actual mains compiled; no crash/timeout/
unexpected outcome, maximum check 19.5 ms. Not a proof of universal safety.

Context accounting: new whole SKILL.md 1340/1345 and optional dict22 profile
597/595 (o200k_base/cl100k_base proxy), historical v0.1.1 skill 1248/1253.
Dictionary source saves 128 raw o200k tokens in this app; just reading the
optional profile costs 597 context tokens. No net cold-context savings claim.

---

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
summary median 4096 rows initial26.97 â†’ r1 21.59 â†’ r2 13.57 ms (minimal
Python 31.65); 16000 rows 82.94 â†’63.74 â†’32.03 ms (minimal Python 46.96).
Validate/filter effectively unchanged. Peak process WS optimized SPL
5.86â€“11.68 MiB vs Python 13.27â€“19.06 MiB. Python does not implement full
host path policy; no universal speed, resource, safety or server claim.

Tradeoff: source 9,023 â†’ 9,665 bytes; 58 â†’ 61 functions; source tokenizer
proxies o200k 2,045 â†’2,189 and cl100k 2,040 â†’2,184 (~7% more tokens).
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

Matched toolkit timing: SPL faster than the minimal standalone Python reference in five of six tested valid-input cases, but 16,000-row summary 1.77x slower; seven interleaved runs, startup/input IO included. Peak working set SPL 5.87â€“11.74 MiB, Python 13.21â€“19.09 MiB; Python lacks full host path policy. See benchmarks/SKILL_TOOLKIT.md for method and caveats.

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