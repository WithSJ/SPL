# Documentation release gate

For every verified language/compiler version, update the Human Guide and AI
Reference together. Preserve previous editions and hashes. Record release
identity, dialect selection, exact compiler SHA, verified toolchain, actual
native example commands/output, changed semantics/grammar, migration and
limitations; distinguish stable recommendation from experimental syntax.
Human: accessible concept/workflow/examples. AI: concise always-load core,
select optional relevant profiles, full spec for boundaries, test commands.
Measure actual tokenizer context/source costs and use comparable independent
correctness/runtime tests; do not equate characters with tokens or claim
universal reductions.

Required checks: canonical V20 and optional V21 original/compact forms,
root-relative paths including nested manifest, wrong sibling import, standalone
cwd; explicit version/check/deps/expand/compile and manifest check/deps/build/test.
Test inline diagnostic origin columns and Windows serialized UTF-16 transport
boundary including NUL, escaping and supplementary characters. Verify optimizer
same-source equivalence and native regression; implementation-only changes do
not become grammar. Revalidate public docs examples and link/hash integrity,
license attribution, actual linked-runtime notices and release package content.

v0.1.0 final exact compiler passed 395 native tests + one inherited ignored,
12 portable projects/22 tests/12 builds/8 stdlib selftest manifests; separate
documentation fixtures passed both V20/V21. See release notes and benchmark
provenance for independent gates. Never rewrite heldout discarded drafts to
improve a published score.
v0.1.1 distribution update: confirm unchanged compiler SHA and version display,
update both guides even when grammar unchanged, and verify skill source/ZIP
hashes and project-local discovery instructions. Keep skill core concise,
select profiles and verify real agent-authored examples independently. Report
first-draft results, test denominators and repair counts without publishing
private evaluation material. Record source/config/reference tokens separately
as tokenizer proxies, not actual billing. New skill-guided sample tested on
exact unchanged compiler; no new language features or compiler speed claims.
v0.1.2 distribution update: distinguish application source optimization from
compiler or language semantics; verify unchanged exact compiler and skill
hashes, preserve v0.1.1 first draft and its provenance, report source-token
tradeoff, app test denominators/cap checks, matched timing protocol and
Python host-policy limitations. Do not extrapolate one workload to universal
performance or claim reduced model tokens when source proxy increased.
v0.2.0 experimental prerelease: exact new compiler SHA and explicit dialect
version, bounded dictionary type visibility/inference, order, alias
immutability, eager no-op operands, cap/trap behavior, opaque hash ordering,
owned escapes/borrowed params, finite float precondition, backward compiler
emission parity, native module and manifest tests. Keep V20 recommended,
V21/V22 explicitly optional. Update both guides and optional dict skill profile;
verify examples and preserve prior docs/skill editions. Distinguish synthetic
indexed map benchmark and app workload from prototype memory experiments;
entry cap is not global quota. Never infer universal token or timing wins.
v0.2.1 example-only release: reverify unchanged compiler and skill hashes,
include original dependency planner author manifest unchanged and separate
synthetic public smoke manifest. Preserve first-pass no-test/freeze, raw
functional/stress outputs and exact scope of no repairs. Report loaded task,
skill and profile proxy counts separately; don't infer billing/speed.
Warm-session aggregate reports must distinguish raw vs public-spec
adjudicated correctness, source vs newly delivered context, and inclusion
sensitivity to build instructions; retain historical compiler provenance and
study limitations. Publish approved aggregate artifacts only, no private logs.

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

v0.2.2 distribution-only Linux gate: verify exact CI source commit/run and
Linux binary/tar hashes, safe archive member/checksum counts, native ELF
executables despite retained .exe project filenames, actual Ubuntu/glibc/Rust
target, Linux fixture and path/no-overwrite checks. Keep Windows and Linux
compiler artifacts distinct, preserve unchanged Windows binary and skill;
minimal Linux tar is not source/example/stdlib/skill distribution. Record
435+1 Linux vs 436+1 Windows test counts without conflating platforms.
Do not imply universal distro support, bit-identical cross-platform builds
or new language semantics/benchmark claims.

Fresh Windows v0.2.2 gate: clean locked regression 436 passed, zero failed,
one inherited ignored. Clean rebuild SHA-256
5A0A0EE63F4B62663E797CB00AEFDCC0FC93CE6F472E5E3CB687A4C633F74FD7
has a different hash; build provenance differs. Exact shipped Windows compiler unchanged
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50,
not claimed bit-identical with rebuild. Separate staged Windows package:
15 projects checked/dependencies/built, 89 public native cases, 8 stdlib
selftest manifests and both skill starters passed. Linux package evidence
remains separate. v0.2.1 verification is historical.

v0.2.3 skill-only distribution gate: keep tested semantic R2 skill files
byte-identical, wrapper identifies promoted version; exact skill ZIP/payload
checksums, full exact fallback, task-selective profiles and public native
examples pass after extraction. Record actual independent raw correctness,
host/stress, profile loading, no repairs/fallback and matched author model
conditions, source/config/task/reference and BUILD-inclusive counts.
Preserve failed R1 fallback result, distinguish measured A/B from projected
context savings; no provider billing/cache/server or universal claim.
Compiler and language unchanged, exact existing Linux tar and Windows
binary preserved. Update both guides on distribution; older skill remains
available in prior releases. Aggregate approved evidence only.

Fresh v0.2.3 Windows gate: clean locked 436 passed, zero failed, one inherited
ignored (36 result groups); clean rebuild SHA-256
6A512161C7AA34388EA2753FDAE9116C11CA6DE5FE6450AF15A7587372B45343 differs
from unchanged shipped 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Build provenance differs; no causal or bit-identical claim. Packaged 15
projects built, 89 manifest cases, eight stdlib tests and both exact
promoted skill starters check/deps/test/build/native stdout passed. Linux
minimal tar unchanged, prior Linux CI verification retained.
R2 stress36/36 combined (18/18 each), 139/139 raw each; aggregate report/chart/CSV exact approved bytes; only wrapper stress wording clarified, tested skill payloads byte-identical. Final ZIP SHA9EDFBBA818ADBEB3D46A173F79608E3DCB4532F272FFAD92A2435770099593EB.

v0.2.4 library/sample-only update: preserve untouched original JSON tape
author source/manifest and exact public contract; independent oracle and
synthetic public fixture manifest separate. Record 267 datasets, raw exact
stdout/file checks, stress and host-root/no-overwrite safety gates, precise
Unicode scalar/lexeme/order/cap semantics, no decoded DOM claim. Distinguish
library example from compiler/runtime feature, disclose finite test scope
and no matched timing baseline. Revalidate unchanged compiler/skill hashes,
existing Linux tar provenance; do not claim new JSON sample Linux tests.
Update both guides and package docs; aggregate-only evidence, no hidden
datasets/oracle/agent logs.

Fresh v0.2.4 Windows gate: clean locked 436 passed, zero failed, one inherited
ignored (36 groups); rebuild SHA-256
D71083B7871B6D15E3E0A96DF12EF15539D0999869C43362D8AB64EFCD00C3D2
differs from unchanged shipped 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Build provenance differs; no causal or bit-identical claim. Entire Windows
package 16 project builds, 102 native manifest cases (including13 JSON),
8 stdlib, 2 skill starters passed. JSON extra native3/3: exact stdout,
output bytes without LF, repeat existing-output refused exit3 and unchanged
file. No app-specific Linux tests; verified earlier Linux compiler/tar reused.

## v0.2.5 sample release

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
