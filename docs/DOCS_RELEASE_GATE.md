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
