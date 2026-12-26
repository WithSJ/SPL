# v0.2.1 offline dependency planner first-pass evaluation

Actual Claude Opus 5.6 high with project-local SPL skill, first draft frozen
before any test. Exactly unchanged v0.2.0 compiler
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50 and
v0.2.0 skill (SKILL.md 2D63612DB3DA3C80698667D06FFC7DF918EC6E74B5DD6B88E34C009F3EE25AE2).
Offline planner emits deterministic dependency plan only, no task execution.

7 meaningful modules, 39 functions, 4,786 source bytes. Independent 61
datasets; 122/122 raw functional stdout/file checks, 42/42 stress timed
exact outputs, zero source repairs. Native build 1129.968 ms; measured
run medians 9.314–17.056 ms, no matched baseline. Results limited to tested
workloads and actual input/output requirements.

| Component | o200k_base | cl100k_base |
| --- | ---: | ---: |
| Source | 1210 | 1202 |
| Manifest | 22 | 22 |
| Task | 1087 | 1086 |
| SKILL.md | 1340 | 1345 |
| Five selected profiles | 2396 | 2390 |

Local public token proxies, not provider billing/hidden reasoning or whole
session context. Original author manifest has no test cases; separate public
smoke manifest demonstrates a synthetic deterministic plan; hidden independent
datasets/oracles and raw agent records not published. Example source
examples/projects/dependency-planner; Windows projects/dependency-planner.

See separate historical [warm-session report](WARM_SESSION_REPORT.md),
[chart](SPL_WARM_SESSION_CHART.png), [aggregate CSV](WARM_TOKEN_ACCOUNTING.csv)
for actual retained sequential authoring study on earlier R4 compiler. It
does not measure this app or compiler v0.2.0 timing. Preserve raw diagnostic
differences and adjudicated common-spec correctness, separate source and
newly delivered context; no universal cold/warm or runtime claim.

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
