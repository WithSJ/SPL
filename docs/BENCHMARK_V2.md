# SPL vs Python vs Rust, round 2: after the round 1 fixes

**Round 2, 2026-12-27.** SPL at commit `2a3813e` (main after PRs 45, 47, 49,
50, 51, 52), rustc 1.100.1, Python 3.13.18, same Linux x86-64 machine (Intel
Xeon 2.1 GHz, 4 cores). Same task, same generated input (SHA-256 checked),
same harness and scripts as [round 1](BENCHMARK_V1.md); the three AI authors
were new sessions that started from scratch. Raw data and charts:
[`bench/results/round2/`](../bench/results/round2/).

## Summary

![Round 1 vs round 2](../bench/results/round2/compare.svg)

| Measure | Round 1 | Round 2 | Change |
| --- | --- | --- | --- |
| SPL, ledger N=2000 (reference code, unchanged) | 3,379 ms | 43.0 ms | **79x faster**; now 23x faster than Python (1,007 ms) and 1.5x Rust (29.4 ms) |
| SPL, ledger N=2000 (AI-written code) | 1,328 ms | 44.6 ms | 30x faster |
| SPL, ledger N=250 | 36.8 ms | 20.2 ms | 45% less; 2.1x Rust, 4.4x faster than Python |
| SPL, ray tracer (wall time) | 72.7 ms | 22.8 ms | 3.2x faster, now faster than single-threaded Rust (30.5 ms), because SPL spreads `map` over 4 cores |
| SPL, ray tracer on 1 core | 72.7 ms | 69.0 ms | within noise; still 2.2x Rust |
| SPL peak memory (ledger) | 9.4 MiB | 9.3 MiB | unchanged; Rust 3.0, Python 14.2 |
| Program tokens, fresh AI author | 1,121 | 1,004 | 10% fewer; now **9% fewer than Python** (1,101) and 30% fewer than Rust (1,428) |
| SPL docs the AI read first | 6,381 | 2,784 | 56% fewer (2 files instead of 10) |
| Extra AI session tokens vs Python | +21,005 | +12,348 | 41% less |
| AI failed attempts | 1 (manifest) | 1 (extra final newline) | same count, different cause |
| Correct on the hidden full input | all | all | - |

In one line: the round 1 performance cliff is gone, SPL never loses to Python
any more, and an AI now writes the program in fewer tokens than in Python. The
remaining costs are the docs an AI must read once, memory use, and single-core
speed (about 1.5-2.2x Rust).

## 1. What changed in SPL

Each fix answers a problem in round 1, section 4:

| Round 1 problem | Fix on main | Effect measured here |
| --- | --- | --- |
| 4.1 record with a list field copied every step | lists in records grow in place, list fields are borrowed when only read (#47) | ledger N=2000: 3,379 to 43 ms |
| 4.2 copies in `text.split` and `keep` | faster split, keep and input (#50) | ledger N=250: 36.8 to 20.2 ms |
| 4.3 hard caps | `limit data`, `limit list`, `limit loop`, `limit depth` in the manifest (up to 64 MiB, 16.7 M items) (#50) | not needed by this input; the AI author used `limit list` anyway |
| 4.4 no sort | `vec.sort`, `vec.sort_by` (#49) | the AI used `vec.sort_by` twice for the two-key ranking instead of 5 selection passes |
| 4.5 output text is token-expensive | `text.fmt "a {} b {}" [x y]`, `text.of` (#51) | the AI used `text.fmt` for 8 of 10 output lines |
| 4.6 heavy docs, `self.` everywhere | one-page `SPL.md` (2,428 tokens), skill says bare names (#52) | docs read 6,381 to 2,784 tokens; zero `self.` in the AI's program (35 in round 1) |
| 4.7 manifest `end`, reserved words | `end` allowed without tests; reserved words listed (#52) | the manifest error did not recur |

Also new since round 1: `map` and `keep` run on all processors when the work
is big enough (results and traps are those of a single thread), and bounded
recursion. Neither was asked for by round 1, but the parallel `map` changes the
ray tracer result, so this round also measures SPL on one core
(`SPL_THREADS=1`).

## 2. Speed

Method as in round 1: fresh temporary build, one warm-up, median of 7 runs,
peak memory and CPU time from `memrun`. All languages printed byte-identical
output on every workload. The round 1 SPL sources were run unchanged, so the
SPL differences below come from the compiler alone.

![Run time](../bench/results/round2/speed.svg)

| Workload | SPL | SPL tuned | SPL (AI) | Rust | Python |
| --- | --- | --- | --- | --- | --- |
| startup (sample, N=1) | 3.1 ms | 3.0 ms | 3.0 ms | 2.7 ms | 23.2 ms |
| ledger N=250 | 20.2 ms | 21.0 ms | 21.4 ms | 9.4 ms | 89.2 ms |
| ledger N=2000 | 43.0 ms | 62.0 ms | 44.6 ms | 29.4 ms | 1,007 ms |
| ray tracer 320x240 | 22.8 ms (CPU 69.8 ms) | - | - | 30.5 ms | 2,134 ms |
| ray tracer, SPL on 1 core | 69.0 ms | - | - | 31.9 ms | 2,239 ms |

Notes:

- The ray tracer is faster than Rust in wall time only because SPL used 4
  cores and the Rust program uses one; its CPU time (69.8 ms) is still 2.3x
  Rust's. Automatic, safe parallelism is a real SPL advantage (it follows from
  immutable values), but on a one-core machine there is no gain.
- The round 1 workaround ("SPL tuned") is now slower than the natural code (62
  against 43 ms): once the compiler handles the natural pattern, the workaround's
  extra list of PRNG states is pure overhead. Natural code is now the fast code.
- Build: `spl project check` 3-4 ms; `spl project build` 1.16 s (round 1:
  1.0 s), against 0.40 s for `rustc -O` on the hand-written Rust. The generated
  Rust for the 3.3 KB reference program grew from 44 KB to 51 KB.

![Peak memory](../bench/results/round2/memory.svg)

## 3. Tokens

Counts use the o200k_base BPE (cl100k_base within 1%), as in round 1.

![Tokens](../bench/results/round2/tokens.svg)

| | SPL | Python | Rust |
| --- | --- | --- | --- |
| Program written by a fresh AI (o200k) | 1,004 | 1,101 | 1,428 |
| Lines | 23 | 118 | 137 |
| Docs loaded first | 2,784 (SKILL.md + SPL.md) | 0 | 0 |
| Program + docs | 3,788 | 1,101 | 1,428 |
| Check/build/run attempts | 5 | 1 | 2 |
| Failed attempts | 1 (wrong output: extra final newline) | 0 | 0 |
| Session size at the end | 137,729 | 125,381 | 127,729 |
| Wall time | 122 s | 31 s | 42 s |

What the numbers mean:

- **Program size: SPL now wins.** With `text.fmt` and `vec.sort_by`, and no
  `self.` prefixes, the AI's SPL program is 9% smaller than its Python and 30%
  smaller than its Rust. It would be about 7% smaller still: the AI wrote its own
  57-token strict-integer check (`dig`, `is_int`) because SPL.md does not say
  that `text.parse_i64` is already strict.
- **Docs: still the main cost for one program.** 2,784 tokens of docs make a
  single SPL program 3.4x the tokens of the Python one (round 1: 7.0x). Saving
  97 tokens per program against Python, the docs pay for themselves after about
  29 programs in one session, or sooner with prompt caching.
- **Session:** SPL cost 12,348 tokens more than Python (+9.8%; round 1 +16.7%),
  mostly the docs and the extra build and run.
- **Correctness:** the AI's first SPL program type checked and built at once,
  and every number in its output was right; its one failure was an extra final
  newline (section 4.1).

## 4. Remaining SPL problems, with fixes

### 4.1 Docs gaps that cost the AI tokens or an attempt

- The host adds a newline after a text result; SPL.md section 11 does not say
  so, which caused the AI's only wrong output. **Fix:** say it in section 11.
- `text.parse_i64` is strict (`-?[0-9]+`), but SPL.md does not say so, so the AI
  wrote its own check (about 70 tokens). **Fix:** one clause in section 6.
- SPL.md does not say whether `and`/`or` short-circuit (they do), so the AI
  guarded `at` with `if`; nor what `dict.empty CAP` means and what happens at
  the cap. **Fix:** one clause each in sections 4 and 9.

### 4.2 Memory is 3x Rust

9.3 MiB against 3.0 MiB, unchanged from round 1: the parsed records and the
filtered list are full copies of the input. **Fix:** let `map`/`keep` consume
a list that is not used again, and let a fold over `text.split` lines stream
without building the whole list.

### 4.3 Single-core speed is 1.5-2.2x Rust

Every operation is checked and text fields are owned. This is the price of
SPL's safety and is reasonable, but it is the next speed limit after the fixes.
**Fix ideas:** skip checks the type checker can prove (index from `vec.range`
over the same list's length, sums of small constants), and borrow text fields
of records that are only read.

### 4.4 Build time and generated size grow

1.16 s to build (2.9x `rustc` on hand-written Rust) and 51 KB of Rust from 3.3
KB of SPL. Each new runtime feature (parallel map, cursors) is emitted into
every program. **Fix:** emit only the runtime parts a program uses.

### 4.5 Long one-line definitions

The AI's `main` is one 870-character line of `let` chains, because every
definition is one line. It worked, but it is hard to read and to fix. **Fix:** a
line continuation, or a `where` block of named values.

### 4.6 Small limits that still shape code

- Tuples hold only scalars, so "PRNG state + row" still needs a record.
- `it` and `acc` of an outer `fold` are hidden in a nested `opt.match`, so the
  AI moved that code into a helper function.
- `text.fmt` takes one list of one type, so lines that mix text and numbers
  need `text.of` or separate joins.

### 4.7 Where SPL is now better

- Fewest tokens and lines of the three for the program itself.
- Never slower than Python on these workloads (4.4x to 93x faster).
- Automatic, safe use of all cores for `map`.
- Startup as fast as Rust; strict parsing built in; checked arithmetic; the
  AI's code built first time with every value right.

## 5. Are we on the right path?

Yes. Every round 1 problem that was fixed shows up in the numbers: the
performance cliff is gone (79x), the AI's program shrank by 10% and now beats
Python, and the docs an AI needs fell by 56%. The next round should target, in
order: the three small docs gaps (4.1, the cheapest win), memory (4.2), and
single-core speed and build size (4.3, 4.4).

## 6. Threats to validity

As in round 1: one task, one machine, one AI author per language (n = 1), the
same model family for all authors, an OpenAI BPE as a proxy for Claude's
tokenizer, and a task that fits SPL's default limits. The machine and the
measured programs were the same in both rounds; Python and Rust times moved by
up to about 20% between rounds with no change to them, so differences under
about 20% are noise.

## 7. Reproducing

```sh
cargo build-linux --release
python3 bench/run_bench.py --round round2 --runs 7 --ai-dir bench/ledger/round2/ai_authored
TOKENIZER_DIR=/tmp/tok node bench/tokens.mjs round2 > bench/results/round2/tokens.csv
python3 bench/charts.py round2
```

The round 2 AI programs and their attempt logs are in
`bench/ledger/round2/ai_authored/`; only a test block was added to the SPL
manifest. See [`bench/README.md`](../bench/README.md).
