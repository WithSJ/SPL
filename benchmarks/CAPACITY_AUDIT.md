# Capacity Manifest Audit v0.2.5 evaluation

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

