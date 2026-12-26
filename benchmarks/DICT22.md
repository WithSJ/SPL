# v0.2.0 SPL22 bounded dictionary evaluation - experimental prerelease

Compiler SHA-256:
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Independent 500 randomized synthetic map cases and matched timing. n=16000:

| Cap | Fixed-table (ms) | Checked vector (ms) | Indexed Rust (ms) | SPL22 (ms) |
| ---: | ---: | ---: | ---: | ---: |
| 64 | 3.539 | 1.294 | 0.464 | 0.771 |
| 1024 | 35.601 | 17.162 | 0.630 | 0.944 |
| 4096 | 72.749 | 36.171 | 0.998 | 1.190 |

Small 8-entry sets favored linear representation. Across seven matched
indexed SPL/Rust workloads including materialized keys/values, SPL22
1.01–1.87x Rust time. No universal speedup; actual data shape, ordering,
materialization and key sizes matter. Separate prototype peak cap65536
key256: linear23.92 MiB, Arc27.56 MiB, duplicate45.6 MiB; not actual SPL
allocator memory or quota. Preserve scope and distinguish prototype.

Application first-pass: actual Claude 29 native tests pass. Fixed-table
v0.1.2 total source proxy 2189/2184 to dictionary 2061/2056
(o200k_base/cl100k_base); code-only 1843/1837 to1748/1742. These are source
counts, not provider billing/cold context, no universal claim. Independent final application gates and actual timing follow. Prior v0.1.2 app/evidence preserved separately.
## Practical log-quality-dict22 app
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
Fresh interleaved process wall includes startup and input IO; minimal Python lacks full SPL host-path policy. No general memory/speed/safety claim. Public synthetic manifest fixtures for all 29 application cases are packaged. Only independent hidden evaluation datasets/oracles and private records are withheld.

Clean locked source rebuild SHA-256
FEE7832C7C52B0C362F75B9A7EBAAE48092C4BA10A1142B4E49D2BEB48FB7E0D
differs from exact shipped candidate 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50
because build provenance/path varies; no bit-identical reproducibility claim.
Actual 16k summary peak working set: dictionary 12.15 MiB, optimized vector
11.68 MiB, minimal Python 18.58 MiB. Process peak, not allocator quota; modest
extra memory versus vector, lower than Python on this case only. Source proxy
o200k -5.85%, code-only -5.15%; not cold-context or provider cost savings.

Portable package verification: 14 projects, 80 native manifest tests, 8 standard-library selftest manifests, both skill starters 1/1. Application test and compiler suite counts are distinct.

Supplemental stress (separate from 436 canonical and 400 randomized native
cases): three direct old-dict key-expression native cases passed; 611 bounded
malformed/mutation cases, 599 deterministic rejects, 12 accepted with exact
ordinary/refine expansion bytes, 9 actual mains compiled; no crash/timeout/
unexpected outcome, maximum check 19.5 ms. Not a proof of universal safety.

Context accounting: new whole SKILL.md 1340/1345 and optional dict22 profile
597/595 (o200k_base/cl100k_base proxy), historical v0.1.1 skill 1248/1253.
Dictionary source saves 128 raw o200k tokens in this app; just reading the
optional profile costs 597 context tokens. No net cold-context savings claim.
