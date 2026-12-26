# Actual retained-session SPL authoring study
## Result
Across five independently useful native CLI tasks, the same retained gpt-6.2-astra high author produced SPL programs with 58.6% fewer source+configuration tokens than Rust and 41.7% fewer than Python, measured with the public o200k_base tokenizer. SPL learned the skill and initial profiles once, added only the finite-float profile at task4, and did not reload earlier references. By task5 the measured newly delivered task/reference+authored program total was 2.76% lower than Rust, but 27.0% higher than Python. This is evidence that initial reference overhead can amortize over a sequence, not evidence of provider billing/cache savings or universal performance. 
 
## Design and correctness
One independent retained gpt-6.2-astra high session per language; identical task files delivered sequentially in fixed order, no future task exposure, no test feedback and no compiler use before all first drafts frozen. Each task independent, no reuse of source/code across turns; skill knowledge retained. Public task requirements and an independently prepared 63-dataset evaluator were frozen before launch. The five projects cover interval analytics, Unicode duplicate audit, bounded compression loop, finite gain calibration, and versioned record register. SPL frozen compiler R4 SHA7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D, skill SHA FD47CC2ABF669D24E047F7ED27418ECEE7F838096EFF1945CC74F276A269A0A6. Rust GNU native with overflow checks; Python standard library interpreted. All manifests checked before/after evaluation; all ten native programs built. File mode/stdout bytes, exact status, row limit, input preservation, malformed UTF8 and selected arithmetic/Unicode cases.
 
| Task | SPL raw | Rust raw | Python raw |
|---|---:|---:|---:|
| 1 |22/22|20/22|20/22|
| 2 |24/24|22/24|22/24|
| 3 |26/26|24/26|24/26|
| 4 |30/30|28/30|28/30|
| 5 |24/24|22/24|22/24|
| Total raw |126/126|116/126|116/126|
All 20 raw baseline discrepancies were row-limit cases: both returned expected exit101, no stdout, no output file, and blank stderr. The raw scorer required diagnostic substring "limit"; the public common specification required limit trap101 but did not explicitly state stderr wording. Adjudication against public observable behavior: 126/126 each. Preserve raw counts and diagnostic difference, no repairs. Do not treat adjudication as proof that all outputs including unspecified diagnostic bytes matched.
 
## Actual per-turn count (o200k_base public proxy)
| Turn | SPL program/config | Rust program | Python program | SPL new reference | SPL new context+program | Rust new context+program | Python new context+program |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 |542|1102|829|3047|4283|1796|1523|
| 2 |363|1166|737|0|528|1331|902|
| 3 |542|1226|958|0|730|1414|1146|
| 4 |524|1375|937|350|1087|1588|1150|
| 5 |578|1287|913|0|760|1469|1095|
| total |2549|6156|4374|3397|7388|7598|5816|
Later turns2–5 newly added task+reference+program: SPL3105 vs Rust5802 (46.5% lower) vs Python4293 (27.7% lower). Initial reference overhead keeps SPL above Python overall. By turn5 SPL cumulatively crosses Rust, not Python. This is measured newly delivered document text + program source/config, not API token trace. Exact byte dedup (not applied in primary because tasks independent): SPL2465, Rust6156, Python4374; repeated config templates count each task.
 
## Both tokenizers and sensitivity
| Metric | SPL o200k/cl100k | Rust | Python |
|---|---:|---:|---:|
| Source |2444/2441|6156/6148|4374/4334|
| Config |105/105|0/0|0/0|
| common+tasks |1442/1435|1442/1435|1442/1435|
| new ref |3397/3394|0/0|0/0|
| total newly delivered docs+program |7388/7375|7598/7583|5816/5769|
| final reconstructed serialized visible context |7605/7586|7712/7692|5940/5889|
| Build/readme author output excluded |731/729|515/505|440/435|
Including author-created build instructions changes total o200k to SPL8119, Rust8113, Python6256, i.e. essentially tied vs Rust (SPL six more tokens) and still above Python. No actual API request logs or private reasoning/billing/token cache telemetry. Common and task document bodies, actual read references, full source/config measured; author coordination prompts, tool calls/results, hidden/system prompts and administrative SHA manifests not measured. Reconstructed serialized context uses deterministic role+file header labels and earlier task/ref/source, not actual provider context. Re-sent historical context, platform compaction or caching can change real costs. No cold same-task independent author control, one retained author per language, fixed sequence. This pilot cannot isolate causal learning improvement vs language prior knowledge, different code style or host support. No warm runtime improvement claim; native builds and exact functional checks verified, not matched repeated performance benchmark. 
 
Evidence: immutable first-pass outputs, rule-specific adjudication records and input checksums were retained by the evaluator. This public aggregate package contains only the methodology, summary chart and per-turn aggregate token measurements, not source programs, hidden data or evaluator artifacts. Public proxy tiktoken 0.14.0, no inference of model-specific private tokenizer. 

