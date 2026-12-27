# bench: SPL vs Python vs Rust (repeatable rounds)

Papers: round 1 [docs/BENCHMARK_V1.md](../docs/BENCHMARK_V1.md), round 2
(after the round 1 fixes) [docs/BENCHMARK_V2.md](../docs/BENCHMARK_V2.md),
round 3 (SPL vs Rust on four AI-written programs) [docs/BENCHMARK_V3.md](../docs/BENCHMARK_V3.md).
Each round runs the same programs, the same generated input and the same
scripts, so a later round can be compared with this one line by line.

## Layout

| Path | What it is |
| --- | --- |
| `ledger/TASK.md` | The task (SPLBench-1), the only text given to the AI authors. |
| `ledger/gen_input.py` | Deterministic input generator (`24000 42` gives the benchmark input; its SHA-256 is in `ledger/ledger.sha256`). |
| `ledger/sample.txt`, `ledger/sample.expected` | Small input with edge cases and its expected output (N = 5). |
| `ledger/ledger.py`, `ledger/ledger.rs` | Reference Python and Rust programs. |
| `ledger/spl/` | Reference SPL23 project, written the natural way. |
| `ledger/spl_tuned/` | The same program with the grid loop rewritten around a compiler performance problem (see the paper). |
| `ledger/ai_authored/{spl,python,rust}/` | Round 1 programs written by fresh AI authors from TASK.md alone, with their attempt logs. Sources are unchanged; only a test block was added to the SPL manifest. |
| `ledger/round2/ai_authored/` | The same for round 2 (new authors, SPL docs = SKILL.md + SPL.md). |
| `run_bench.py` | Builds everything in a temporary directory, runs every workload, checks identical output, writes `results/ROUND/`. |
| `memrun.rs` | Tiny launcher that reports a child's peak memory and CPU time. |
| `tokens.mjs` | Token counts (o200k_base and cl100k_base) of sources and docs. |
| `charts.py` | Draws `speed.svg`, `memory.svg`, `tokens.svg` for a round. |
| `results/round1/`, `results/round2/` | Raw data, summary, environment and charts of each round; round 2 adds `compare.svg`. |

## Running a round (Linux x86-64)

```sh
cargo build-linux --release                      # the compiler being measured
python3 bench/run_bench.py --round round3 --runs 7 --ai-dir bench/ledger/round3/ai_authored
npm install --prefix /tmp/tok gpt-tokenizer@3    # once, for token counts
TOKENIZER_DIR=/tmp/tok node bench/tokens.mjs round3 > bench/results/round3/tokens.csv
# write bench/results/round3/authoring.csv from the AI authoring step below
python3 bench/charts.py round3                   # also draws compare.svg against round 1
```

`env.json` records the git commit, compiler versions, CPU and the input hash.
Run on an otherwise idle machine; the harness takes one warm-up run and then
the median of `--runs` runs.

## Redoing the AI authoring step

Give a fresh AI session only `ledger/TASK.md`, `ledger/sample.txt`,
`ledger/sample.expected` and, for SPL, the docs it chooses to open from
`skills/spl-authoring/SKILL.md`, `SPL.md`, `SPEC_SPL23.md` and `SPM.md`. Ask it to log every
check/build/run in `attempts.md` and every doc it opens in `context.md`, and to
stop when the sample matches. Then check its program on the full generated
input (`python3 bench/ledger/gen_input.py 24000 42`) for N = 250 and 2000, and
fill a row of `authoring.csv`.

## Round 3 and later: SPL vs Rust on four tasks

`v3/{calc,graph,life}/` each hold `TASK.md`, `sample.txt`, `sample.expected`,
`gen.py` (fixed-seed hidden input), `input.sha256` and `oracle.py` (Python,
only to check answers); the ledger task reuses `ledger/`. The programs measured
are the AI-written ones in `v3/TASK/ai/{spl,rust}/`, with their attempt logs.

```sh
python3 bench/run_bench_v3.py --round round4 --runs 7      # after replacing v3/*/ai with the new authors' programs
TOKENIZER_DIR=/tmp/tok node bench/tokens_v3.mjs bench/results/round4
python3 bench/charts_v3.py round4                         # needs results/round4/authoring.csv
```

To redo the authoring, give each fresh session only one task folder (plus, for
SPL, `skills/spl-authoring/SKILL.md`, `SPL.md`, `SPEC_SPL23.md`, `SPM.md`), the
same rules as round 3 (`docs/BENCHMARK_V3.md` section 1), and record attempts,
failures, wall time and session size in `authoring.csv`. Keep each round's
programs in git history (or copy `v3/*/ai` to `v3/*/ai_roundN`) before replacing them.
