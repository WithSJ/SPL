# Capacity Manifest Audit v1: public implementation contract

A diagnostic CLI for synthetic local deployment manifests: before starting a batch, tell an operator how many worker replicas are enabled and which enabled pool is largest. No deployment, process launch, arbitrary filesystem reads or network. This is an application on stock SPL22 v0.2.4, not a compiler feature, a JSON Schema engine or a decoded DOM.

## Execution
Author a standalone multi-module SPL22 project with native host-transform entry main(args,input)->Text and executable build/capacity_audit.exe (platform extension as appropriate). Use an unchanged local copy of public examples/projects/json-tape/src/json_tape.s22 from SPL v0.2.4 (SHA-256 c0e35367ce97c028cc4a604107733f1bca94c2c21bafa1fe493561d41d5a1135). Application code should have at least two SPL modules beyond that library (e.g. CLI and schema). Call public parse/tag/start/count; do not parse JSON independently or wrap a host-language implementation. Never execute metadata. No mutable/global config.

Order:
1. Native host validates arguments and files as usual. --input REL sets UTF-8 text. No payload is permitted: a nonempty payload after -- yields ERROR:ARGS (even for syntactically invalid input if host accepted it).
2. Any failed tape, including a lexical, structural, Unicode or resource error, yields ERROR:JSON. Thus invalid JSON anywhere, including inside ignored metadata, wins over schema problems. The published tape's bounds/strict Unicode profile apply verbatim: 32768 UTF-8 bytes, 8192 tokens, depth 64, raw string/number token length 4096 Unicode scalars including quotes, inclusive; plus strict paired surrogate escapes.
3. Any well-formed, in-tape-budget document outside the schema below yields ERROR:SCHEMA. Errors are all-or-nothing; do not output partial statistics.
4. Exact single-line ASCII result, exit 0 for all application results. Output file exact bytes/no trailing newline; stdout when used alone adds the host newline. Host failures (bad UTF-8 or >1 MiB input file, missing input, existing output) exit 3, no application output; existing output bytes unchanged. Use normal stock host diagnostics on stderr, no OS-specific error-text requirement.

## Schema: keys are RAW, not decoded
Exactly one root object, only required fields "version", "pools" and optional "meta". Each occurs at most once; no other key. Root version is the JSON number with exact raw spelling 1. Pools is a JSON array containing 0..64 pool objects inclusive. Each pool has exactly one "id", one "enabled", one "replicas" and optionally one "meta"; no other keys. Order of members is irrelevant at both levels. Use original quoted token spelling to recognize member names. Escaped aliases are unknown even when they decode to an expected word. Both types of meta accept any one valid JSON value; ignore the entire subtree including unknown/escaped/duplicate nested keys. The grammar has no additional bound on metadata beyond the tape limits.

Pool ID is a JSON string whose raw interior matches ASCII [a-z][a-z0-9-]{0,23}; no escapes, normalization or folding. All IDs are unique across all pools, even disabled ones. Enabled must be a JSON true/false literal. Replicas is a JSON number whose raw spelling is a canonical unsigned ASCII decimal in 0..4096 inclusive (0 or [1-9][0-9]* and in range). No signs, exponent, fraction, coercions or quoted numbers. Numeric magnitude outside the bound is a schema error, not a native integer overflow.

## Result
OK pools=N enabled=E active=A inactive=I peak=P
N number of pools; E number enabled; A sum of replicas for enabled pools; I sum for disabled pools. P is the ID of the enabled pool with greatest replicas; ties use earliest array position. If none enabled, use "-" (impossible ID). Enabled zero-replica pool is eligible for peak. Decimal output, no padding. Do not sort or deduplicate silently.

## Public examples: input => result
{} => ERROR:SCHEMA
{"version":1,"pools":[]} => OK pools=0 enabled=0 active=0 inactive=0 peak=-
{"pools":[{"id":"red","replicas":6,"enabled":false},{"enabled":true,"id":"blue","replicas":0}],"version":1} => OK pools=2 enabled=1 active=0 inactive=6 peak=blue
{"version":1,"meta":{"k":1,"k":2},"pools":[{"id":"a","enabled":true,"replicas":3},{"id":"b","enabled":true,"replicas":3}]} => OK pools=2 enabled=2 active=6 inactive=0 peak=a
{"version":1,"pools":[{"id":"a","enabled":false,"replicas":1e0}]} => ERROR:SCHEMA
{"version":1,"pools":[],"pools":[]} => ERROR:SCHEMA
{"version":1,"pools":[],} => ERROR:JSON

## Acceptance
Independent frozen synthetic cases include permutations, skipped subtrees, cross-pool uniqueness, boundaries, bad host input, long UTF-8 text, metadata with many tokens, near-limit and over-limit documents. No performance score or general production-readiness claim from passing. No need to contact any online service to run this project.