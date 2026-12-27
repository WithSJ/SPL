# bench: SPL vs Python vs Rust (repeatable rounds)

The paper for round 1 is [docs/BENCHMARK_V1.md](../docs/BENCHMARK_V1.md).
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
| `ledger/ai_authored/{spl,python,rust}/` | Programs written by fresh AI authors from TASK.md alone, with their attempt logs. Sources are unchanged; only a test block was added to the SPL manifest. |
| `run_bench.py` | Builds everything in a temporary directory, runs every workload, checks identical output, writes `results/ROUND/`. |
| `memrun.rs` | Tiny launcher that reports a child's peak memory and CPU time. |
| `tokens.mjs` | Token counts (o200k_base and cl100k_base) of sources and docs. |
| `charts.py` | Draws `speed.svg`, `memory.svg`, `tokens.svg` for a round. |
| `results/round1/` | Round 1 raw data, summary, environment and charts. |

## Running a round (Linux x86-64)

```sh
cargo build-linux --release                      # the compiler being measured
python3 bench/run_bench.py --round round2 --runs 7
npm install --prefix /tmp/tok gpt-tokenizer@3    # once, for token counts
TOKENIZER_DIR=/tmp/tok node bench/tokens.mjs > bench/results/round2/tokens.csv
cp bench/results/round1/authoring.csv bench/results/round2/   # or redo the AI authoring step below
python3 bench/charts.py round2
```

`env.json` records the git commit, compiler versions, CPU and the input hash.
Run on an otherwise idle machine; the harness takes one warm-up run and then
the median of `--runs` runs.

## Redoing the AI authoring step

Give a fresh AI session only `ledger/TASK.md`, `ledger/sample.txt`,
`ledger/sample.expected` and, for SPL, the docs it chooses to open from
`skills/spl-authoring/` and `SPEC_SPL23.md`. Ask it to log every
check/build/run in `attempts.md` and every doc it opens in `context.md`, and to
stop when the sample matches. Then check its program on the full generated
input (`python3 bench/ledger/gen_input.py 24000 42`) for N = 250 and 2000, and
fill a row of `authoring.csv`.
