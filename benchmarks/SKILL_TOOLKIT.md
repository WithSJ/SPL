# v0.1.1 skill-guided log-quality toolkit evaluation

This example demonstrates actual project-local AI skill use on the unchanged
v0.1.0 R4 compiler (distribution v0.1.1). Compiler SHA-256:
7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.
No grammar/compiler performance change. [Existing compiler comparison](README.md)
remains R4 CLI plus explicitly historical R3 kernel timings.

## Authoring and independent checks

Claude Opus 5.6 high used the actual SPL authoring skill, not a hand-written
replacement prompt or a hidden oracle. First draft: 7 modules, 58 functions,
9,023 source bytes; all 29 native manifest tests passed (28 default + 1 CRLF manifest). Independent Astra
verified 385/385 checks plus 10 host gates across 52 datasets, approximately
16,000 rows /743 KB, zero source repairs. Exact task/source version and
compiler preserved. These finite tests are not proof of general model or
program correctness, production readiness, universal speed or token savings.

## Token proxy accounting

| Component | o200k_base | cl100k_base |
| --- | ---: | ---: |
| SPL application source | 2045 | 2040 |
| Manifest | 855 | 850 |
| SKILL.md | 1248 | 1253 |
| Four selected skill profiles | 1799 | 1795 |

Measured local tokenizer proxies, not provider billing, hidden reasoning,
whole session overhead or server compute. Do not infer a cross-language
saving from these counts. The core and optional profiles are reusable context,
not the whole model session. No new compiler timing claim; toolkit timings below measure the unchanged compiler in a separate workload. Legacy R4
benchmark comparison remains applicable to unchanged compiler and tested
legacy workloads, not a measurement of this toolkit.

Public source and manifest fixtures: examples/projects/log-quality (source),
projects/log-quality (Windows package). Skill: skills/spl-authoring. Private
heldout evaluation data, oracles, raw transcripts and agent records omitted.
## Matched toolkit process timing (unchanged R4)

Independent Astra verification compared the native SPL toolkit against a
minimal standalone equivalent Python reference, with 368 expected-output
cross-checks for the measured valid-input workload. Seven interleaved fresh
processes per case; median process-wall milliseconds include startup and
input I/O. The Python reference does not implement the full SPL host path
policy, so this is not a complete host-security equivalence comparison.

| Rows | Operation | SPL (ms) | Python (ms) |
| ---: | --- | ---: | ---: |
| 4096 | summary | 29.29 | 34.33 |
| 4096 | validate | 12.60 | 34.84 |
| 4096 | filter | 11.34 | 34.53 |
| 16000 | summary | 97.89 | 55.37 |
| 16000 | validate | 24.41 | 49.91 |
| 16000 | filter | 23.74 | 45.25 |

SPL was faster in five measured cases, but the 16,000-row summary was 1.77x
slower. Peak process working set ranged SPL 5.87–11.74 MiB vs Python
13.21–19.09 MiB; neither is heap-only. No general speed, resource, security,
or language-wide claim follows. Private reference test data and oracle are
not included in the public package.
# v0.1.2 scoped application summary optimization (same R4 compiler)

The preceding v0.1.1 first-pass app and timings are original measurements,
retained unchanged. Claude Opus high made scoped application-source changes
to summary only: key-hoisting/sum reuse (r1), then a fixed 65-slot sentinel
using existing direct put (r2). No compiler, grammar or skill changes.

Final independent app verification: 395/395 checks + 21 selector checks,
exact caps tested; all 29/29 native manifest tests pass. Separate unchanged
compiler regression suite remains 395 passed and one inherited ignored.

| Valid-input rows | Initial SPL (ms) | r1 (ms) | Final r2 (ms) | Minimal Python (ms) |
| ---: | ---: | ---: | ---: | ---: |
| 4096 summary | 26.97 | 21.59 | 13.57 | 31.65 |
| 16000 summary | 82.94 | 63.74 | 32.03 | 46.96 |

Eight interleaved fresh processes per case, exact output checked; median wall
time includes process startup and input I/O. This is a fresh matched cohort;
compare within it, not across historical seven-run timing jitter. Validate
and filter essentially unchanged. Peak working set optimized SPL 5.86–11.68
MiB vs Python 13.27–19.06 MiB, process measure not heap. Minimal equivalent
Python does not implement full host path policy. Valid inputs only for timing;
no universal speed, memory, security or server-resource claim.

Application source 9,023→9,665 bytes, functions 58→61; local source token
proxies o200k_base 2,045→2,189, cl100k_base 2,040→2,184 (about +7%). This is
a measured performance tradeoff, not token improvement. No hidden evaluation
inputs or private author/oracle materials are published.
