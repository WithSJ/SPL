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