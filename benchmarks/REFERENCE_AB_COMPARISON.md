# SPL AI reference compacting: two fresh matched authoring pilots
These experiments evaluate the SPL22 **authoring reference**, not a new compiler or runtime. The first compact candidate (R1) preserved observed correctness but increased measured context cost after reference lookups. Revising the compact reference to restore small targeted examples (R2) eliminated fallback reads in a fresh pilot and reduced measured context. The revised reference is recommended for the tested v0.2.3 scope; the complete reference remains available for uncommon tasks.

## Method
For each pilot, two separate cold gpt-6.2-astra high author sessions each received the same public three-app task portfolio and one assigned reference package (current v0.2 vs compact candidate). Each used the same frozen SPL22 compiler. Neither author saw the other's source, hidden evaluator, previous solution or compiler internals. First drafts, authored build instructions and reference lookup ledgers were frozen without checking, building, running or receiving feedback. A separately frozen evaluator checked each draft on synthetic data, exact native stdout/file bytes, statuses and preservation/no-overwrite behavior. No source repairs or correctness adjudications were required. R1 and R2 used different fresh task portfolios, not repeat generations of identical tasks; compare arms within each pilot, do not treat the inter-pilot difference as a controlled causal effect. One author per arm; do not generalize to all models or workloads.

Token counts are local exact public tiktoken 0.14.0 encoding counts (o200k_base and cl100k_base), not private model-effective context, provider billing, hidden reasoning, cache hits or measured generation compute. We include full reference files actually read, task body, all authored source/configuration, and separate BUILD/README sensitivity. Shared authored source counted once. R1 candidate's heading-only lookup and selected 75-line excerpt are reconstructed from its logged displayed public text; presentation metadata such as tool path/line number wrappers is unavailable and excluded, so fallback cost may be underestimated. System/tool/coordination prompts and experiment-only lookup ledgers excluded from the primary totals; ledger-inclusive sensitivity shown below. The fixed role/file-labeled serialized figure is a reproducible visible-text subtotal, not an actual API transcript. One-time cold portfolio context, no claim about warm sessions or repeated API billing.

## Native correctness
| Pilot | Current reference | Compact candidate |
|---|---:|---:|
| R1 (ordered dictionary aggregate, finite weighted mean, Unicode page excerpt) | 114/114 functional + 27/27 host = 141/141 | 114/114 + 27/27 = 141/141 |
| R2 (reservation state simulation, finite change classification, literal replacement) | 112/112 functional + 27/27 host = 139/139 | 112/112 + 27/27 = 139/139 |
All 12 native builds across both pilots succeeded, and exact original author file hashes were verified before/after scoring. For R2 an inconsistent earlier coordinator receipt was not used; evaluator verified both actually present 14-file manifests before and after. Its origin could not be established, and no overwrite was observed during verification. Results describe these verified submissions only. No claim that all programs are bug-free or host constraints are a universal security proof.

R1 repeated valid performance cohort 24/24 exact outputs; one separate page stress input exceeded the documented cap and was correctly rejected in both arms all 12 repeats. Raw stress counter 24/36 reflects the auxiliary harness expecting success for that oversized input; this does not affect raw first-pass functional/host scores, and no page speed claim is made. R2 36/36 repeated exact outputs on prevalidated within-cap inputs/outputs. No runtime speed comparisons or improvement claims in this reference study.

## R1: smaller documents did not reduce actual cold context
Each cell is o200k_base / cl100k_base.

| Component | Current reference | Compact R1 |
|---|---:|---:|
| Task | 1311 / 1307 | 1311 / 1307 |
| SKILL | 1340 / 1345 | 832 / 828 |
| Full profiles read | 2746 / 2736 | 2089 / 2080 |
| Heading lookup | 0 / 0 | 251 / 247 |
| Selected fallback excerpt | 0 / 0 | 1219 / 1220 |
| **Actual reference subtotal** | **4086 / 4081** | **4391 / 4375** |
| Source | 1669 / 1670 | 1628 / 1630 |
| Config | 64 / 64 | 64 / 64 |
| Program + config | 1733 / 1734 | 1692 / 1694 |
| **Cold task + ref + program** | **7130 / 7122** | **7394 / 7376** |
| BUILD/README authored | 536 / 531 | 361 / 360 |
| Cold incl. BUILD/README | 7666 / 7653 | 7755 / 7736 |
| Lookup ledger output (excluded) | 523 / 522 | 401 / 399 |
| Cold incl. all listed docs/ledger | 8189 / 8175 | 8156 / 8135 |
| Fixed serialized visible subtotal | 7260 / 7252 | 7536 / 7518 |

Current read SKILL and six profiles once; compact R1 read SKILL and seven profiles once, plus heading search and selected excerpt. Before fallback, compact subtotal 2921 o200k vs 4086 current, but 1470 additional fallback tokens reversed reference savings. Actual cold context +3.70% o200k / +3.57% cl100k, and +1.16% / +1.08% with BUILD output. Administrative ledger inclusion is shown for transparency, but is not ordinary program-authoring work. Correctness passed; the net-token gate failed. R1 was not promoted.

The documented author lookup sought examples on typed exports/imports, project manifest layout and nested finite-result composition. The revised reference restored concise general examples and direct routing rather than broad fallback. No task-specific solution was added.

## R2: revised reference passed both gates
| Component | Current reference | Compact R2 |
|---|---:|---:|
| Task | 1325 / 1314 | 1325 / 1314 |
| SKILL | 1340 / 1345 | 1002 / 996 |
| Full profiles read | 2746 / 2736 | 2134 / 2121 |
| Heading/selected fallback/repeat | 0 / 0 | 0 / 0 |
| **Actual reference subtotal** | **4086 / 4081** | **3136 / 3117** |
| Source | 1666 / 1657 | 1480 / 1474 |
| Config | 65 / 65 | 65 / 65 |
| Program + config | 1731 / 1722 | 1545 / 1539 |
| **Cold task + ref + program** | **7142 / 7117** | **6006 / 5970** |
| BUILD authored | 464 / 460 | 328 / 329 |
| Cold incl. BUILD | 7606 / 7577 | 6334 / 6299 |
| Lookup ledger output (excluded) | 359 / 359 | 256 / 254 |
| Cold incl. all listed docs/ledger | 7965 / 7936 | 6590 / 6553 |
| Fixed serialized visible subtotal | 7242 / 7217 | 6109 / 6073 |

Both read SKILL and the same six profiles once, neither used fallback or repeated reads. Actual reference −23.25% o200k; program + config −10.75%; cold total −15.91% / −16.12%; with BUILD −16.72% / −16.87%. Different authors independently wrote different source, so do not assign the entire source reduction to the reference revision. Correctness was unchanged at 139/139. The revised compact reference meets the pilot's material reduction goal; the full reference remains available.

## Interpretation
The useful metric is **actual loaded reference + task + authored program**, not the size of a single SKILL file. R1's negative result and R2's positive result support targeted completeness, not extreme compression at any cost. Larger or unfamiliar programs may require fallback, and real provider token charges may depend on message history and caching. Repetition across models and portfolios is needed for stronger generalization. Public artifacts contain only aggregate observations; submitted program sources, hidden inputs, evaluator implementation and raw agent logs are not included.

