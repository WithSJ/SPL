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