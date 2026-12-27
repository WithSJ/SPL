# SPL vs Python vs Rust: speed and AI token cost (benchmark round 1)

**Round 1, 2026-12-27.** SPL at commit `231f1e9` (main, v0.3.0 pre-release,
dialect SPL23), rustc 1.100.1, Python 3.13.18, Linux x86-64, Intel Xeon
2.1 GHz, 4 cores. Raw data, scripts and charts: [`bench/`](../bench/README.md).
This round is the baseline; round 2 will rerun the same scripts after the AI
memory work and the remaining compiler work land.

## Summary

| Question | Winner | By how much |
| --- | --- | --- |
| Run time, mixed program (ledger, N=250) | Rust 9.6 ms | SPL 26.6-36.8 ms (2.8-3.8x Rust), 2.5-3.5x faster than Python (93.7 ms) |
| Run time, heavy loop (ledger, N=2000) | Rust 35 ms | SPL tuned 73 ms (2.1x Rust, 15x faster than Python); SPL written naturally 3,379 ms (3.2x **slower** than Python) |
| Run time, float math (ray tracer 320x240) | Rust 33.6 ms | SPL 72.7 ms (2.2x Rust), 32x faster than Python (2,304 ms) |
| Startup | SPL and Rust tie (about 3 ms) | Python 27 ms |
| Peak memory (ledger) | Rust 3.0 MiB | SPL 9.4 MiB, Python 14.1 MiB |
| Program tokens written by a fresh AI | Python 1,066 | SPL 1,121 (+5%), Rust 1,429 (+34%) |
| Tokens including docs the AI must load | Python 1,066 | SPL 7,502 (7.0x), because the AI read 6,381 tokens of SPL docs first |
| Fix attempts by a fresh AI | Python and Rust, 0 errors | SPL 1 error (a manifest line), no source errors |
| Correct on the hidden full input | all three | - |

In one line: SPL is already a fast native language (2-4x Rust, 2.5-32x faster
than Python) and an AI writes correct SPL almost first time, but it does not yet
save tokens over Python, and one ordinary coding pattern falls off a
performance cliff.

## 1. The program

The existing ray tracer (`benchmarks/raytracer`) tests only float math, so this
round adds a program that mixes the things real programs do. SPLBench-1
([`bench/ledger/TASK.md`](../bench/ledger/TASK.md)) reads a 609 KiB sales
ledger (24,000 lines, about 2% malformed, generated with a fixed seed) and:

1. parses and validates every line (exactly 5 fields, strict integers, ranges);
2. aggregates revenue per user and quantity per item in hash maps (429 users, 71 items);
3. ranks the top 5 users and items with a two-key tie break;
4. builds a per-day series and finds the best day and the longest rising streak;
5. computes mean and standard deviation in `f64`;
6. generates an N x N cost grid with a 31-bit PRNG and finds the cheapest
   right/down path by dynamic programming (N = 250, and N = 2000 as the heavy case);
7. hashes its own output with 32-bit FNV-1a (bit operations).

So it covers text parsing, records, dictionaries, sorting, integer and float
arithmetic, nested loops over large lists, and bit operations. All
implementations print byte-identical output (checked by the harness on every
workload). The ray tracer is measured again as a second, float-heavy workload.

Implementations:

- **Reference** programs written for this paper: `ledger.py` (70 lines),
  `ledger.rs` (96 lines), `spl/src/main.s23` (33 lines).
- **SPL tuned**: the reference SPL with only the grid loop rewritten to avoid
  the problem in section 4.1.
- **AI-authored**: three fresh Claude sessions got only `TASK.md`, a 129-line
  sample with edge cases and its expected output. The SPL author could also
  open the SPL skill docs (`skills/spl-authoring`, `SPEC_SPL23.md`). Each logged
  every attempt and every doc it opened. Their programs are in
  `bench/ledger/ai_authored/` unchanged.

## 2. Speed

Method: `bench/run_bench.py` builds everything in a fresh temporary directory,
runs each program once to warm up and then 7 times, and reports the median
wall time; peak memory and CPU time come from a tiny launcher (`memrun.rs`).
Run-to-run spread was under 5% except for occasional single outliers.

![Run time](../bench/results/round1/speed.svg)

| Workload | SPL | SPL tuned | Rust | Python |
| --- | --- | --- | --- | --- |
| startup (sample, N=1) | 2.9 ms | 3.1 ms | 3.4 ms | 27.4 ms |
| ledger N=250 | 36.8 ms | 26.6 ms | 9.6 ms | 93.7 ms |
| ledger N=2000 | 3,379 ms | 72.7 ms | 35.0 ms | 1,062 ms |
| raytracer 320x240 | 72.7 ms | - | 33.6 ms | 2,304 ms |

The AI-authored programs: SPL 37.4 ms / 1,328 ms (N=250 / 2000), Rust 11.4 /
32.3 ms, Python 85.5 / 1,108 ms. The AI's SPL hit the same cliff as the
reference SPL: at N=2000 it is slower than Python.

![Peak memory](../bench/results/round1/memory.svg)

Build time (`builds.csv`): `spl project check` takes 3.4 ms (the front end is
very fast); `spl project build` takes 1.0 s, against 0.4 s for `rustc -O` on the
hand-written Rust, because the 3.3 KB SPL source becomes 44 KB of generated
Rust with a check on every operation. Python has no build step (0.04 s to byte-compile).

Where SPL's time goes, read from the generated Rust (`spl expand`):

- checked arithmetic and bounds on every operation (the price of safety; the
  ray tracer gap to Rust is mostly this);
- `text.split` allocates an owned `String` for every field, and `keep` copies
  every kept record (`.cloned()`), so the 24,000 parsed records exist twice;
  this is also why SPL uses 3x Rust's memory;
- the record-with-list cliff below.

## 3. Tokens

Token counts use the o200k_base BPE (cl100k_base gives the same picture within
2%); Claude's own tokenizer is not public. Script: `bench/tokens.mjs`, data:
`bench/results/round1/tokens.csv`.

![Tokens](../bench/results/round1/tokens.svg)

| Source (o200k tokens) | SPL | Python | Rust |
| --- | --- | --- | --- |
| Written by a fresh AI | 1,121 | 1,066 | 1,429 |
| Reference | 1,092 | 898 | 1,288 |
| Docs the AI loaded before writing | 6,381 | 0 | 0 |
| Smallest useful SPL doc set (SKILL.md, spl23, dict22, host-project) | 2,989 | 0 | 0 |

Authoring effort (`authoring.csv`):

| | SPL | Python | Rust |
| --- | --- | --- | --- |
| Check/build/run attempts | 4 | 1 | 2 |
| Failed attempts | 1 (manifest `end` line) | 0 | 0 |
| Tool calls | 10 | 4 | 4 |
| Session size at the end (tokens) | 146,477 | 125,472 | 125,348 |
| Wall time | 130 s | 32 s | 38 s |
| Correct on hidden full input | yes | yes | yes |

The session size includes the same fixed system prompt in all three, so the
difference is what matters: SPL cost about 21,000 more tokens (+17%) than
Python or Rust, mostly the docs it read and the extra round trips.

Reading the numbers honestly:

- **Program size.** SPL's prefix syntax removes parentheses, commas and braces,
  and SPL ties Python and beats Rust by about 22%. It does not beat Python,
  because the savings are spent on long built-in names: the AI's program has 14
  `text.from_i64` (5 tokens each), 8 `text.join`, and 35 unnecessary `self.`
  prefixes (70 tokens, 6% of the program). Python's f-strings are cheaper for
  building output.
- **Docs.** An AI knows Python and Rust from training; for SPL it read 23 KB of
  docs (10 files, all whole). For a one-off program that dominates: 7,502
  tokens against 1,066. With the docs cached across many programs the per-program
  cost is about Python's.
- **Correctness.** This is where SPL is strong: the AI's first SPL source type
  checked, built and gave exactly the right output; its only error was in the
  project manifest. Strict integer parsing (`text.parse_i64`) matched the
  task's rule with no extra code, while the Python and Rust authors had to write
  their own checks because `int()` and `str::parse` accept `+5`, ` 5` and `1_0`.

## 4. SPL problems found, with fixes

Ordered by impact. Each was hit while building or measuring this benchmark.

### 4.1 A record with a list field is copied on every step (performance cliff)

The natural way to carry "PRNG state + current row" through a fold is a record
`record G s i64 row [i64]`. The generated Rust clones the list on every read of
`G.row g`, even when the value is only borrowed
(`&((v_2).f1.clone())[..]`), and rebuilds it on every `vec.push`. A loop that
should be O(N^2) becomes O(N^3): 3,379 ms instead of 72.7 ms at N=2000 (46x).
A plain `[i64]` fold accumulator is already updated in place
(`let mut out=acc; out[i]=x`), which is why the tuned version is fast. The AI
author wrote the same pattern without being told, so this will be common.
**Fix (compiler):** borrow list and text fields when the use is a read
(`&r.f1[..]`), and apply the existing in-place accumulator optimisation to
records whose list field is updated (`R.with_f acc (vec.push (R.f acc) x)`
should move, not clone). Add the N=2000 ledger as a regression test.

### 4.2 Copies in `text.split` and `keep`

Every split field is an owned `String`, and `keep` clones each kept element, so
SPL holds the parsed ledger twice: 2.8x Rust's time and 3x its memory on the
N=250 run. **Fix:** let `keep`/`map` move elements when the input list is not
used again, and split into borrowed slices when the parts do not escape.

### 4.3 Hard caps make real inputs impossible

Input and output are capped at 1 MiB, and `text.split`, ranges and
dictionaries at 65,536 elements. A 1 MiB log with short lines already exceeds
65,536 lines, so this benchmark had to stay at 609 KiB. Python and Rust have no
such limit. **Fix:** streaming line input (`main args lines` with a fold over
lines), or limits raised by an explicit manifest setting.

### 4.4 No sort

There is no sort built-in, so both the reference and the AI wrote "pick the
maximum 5 times" with hand-written tie breaks (the AI used index lists). This is
more code and O(k*n). **Fix:** `vec.sort_by key/1` or `vec.sort cmp/2` and
`vec.top k cmp/2`, now possible with SPL23 function arguments.

### 4.5 Building output text is token-expensive

Output lines are `text.concat` / `text.join` chains with `text.from_i64` on every
number. **Fix:** a formatting built-in such as `text.fmt "lines {} valid {}" [a b]`
(one call instead of 3-6), or let `text.join` accept `i64` items.

### 4.6 Docs push the AI toward extra tokens

The AI prefixed every local call with `self.` because the docs present
`self.f` prominently; it is only needed for forward references to shadowed
names. It also read 10 doc files whole (6,381 tokens) because the skill does
not say which are enough. **Fix (docs):** say "call local functions by bare name;
`self.` only when a parameter shadows the name", list all reserved words in
SKILL.md, and add a one-page SPL23 card (target under 1,500 tokens) that covers
records, let, floats, dictionaries, folds and the manifest.

### 4.7 Small traps

- `all` is reserved (it is a built-in) and cannot name a `let`; the reference
  author hit this. The error message was clear.
- The manifest `end` line closes a test block only; the AI put it at the end of
  a manifest without tests and got a check error. **Fix:** accept a trailing
  `end`, or say it in host-project.md.
- Tuples hold only scalars, so any state with a list must be a record, which
  leads straight into 4.1.
- `it` and `acc` cannot reach an outer loop's element, so nested checks need a
  helper function (`notin chosen p`), and `and and and and` chains are hard to read.

### 4.8 Where SPL was better

- Correct first time: zero type errors and zero wrong outputs from the AI's SPL
  source; checked arithmetic and bounds would have trapped with a file:line:col
  instead of printing wrong numbers.
- Strict parsing built in (see section 3).
- Native startup equal to Rust (about 3 ms) and 9-10x faster than Python.
- Shortest programs in lines (29-33 against 70-137) and 22% fewer tokens than Rust.
- Deterministic, byte-identical `f64` output with Rust and Python.
- `spl check` in 3.4 ms gives an AI a very fast feedback loop.

## 5. Are we on the right path?

Yes for speed and correctness: when the code avoids 4.1, SPL sits between
Rust and Python, much closer to Rust, and an AI writes it correctly with almost
no retries. Not yet for tokens: on program size SPL only ties Python, and the
docs an AI must load make SPL far more expensive for a single program. The
largest wins for round 2, in order: fix 4.1 (removes the only result where SPL
loses to Python), add sort and text formatting (4.4, 4.5), and shrink the docs
an AI needs (4.6), which is what the AI memory work targets.

## 6. Threats to validity

- One task, one machine, and one AI author per language (n = 1); the authoring
  numbers show direction, not a precise effect size.
- The AI authors are the same model family that wrote the reference programs,
  and Python and Rust are in its training data while SPL is not; that is the
  real situation for SPL today, but it favours Python and Rust.
- Token counts use OpenAI BPEs as a proxy for Claude's tokenizer.
- The task was designed for this paper and fits SPL's limits (input under
  1 MiB, fewer than 65,536 lines), which flatters SPL slightly.

## 7. Reproducing

See [`bench/README.md`](../bench/README.md). In short, on Linux x86-64:
`cargo build-linux --release`, then
`python3 bench/run_bench.py --round round2`, the token script and
`python3 bench/charts.py round2`. The input is regenerated from a fixed seed
and checked against `bench/ledger/ledger.sha256`; `env.json` records the commit
and tool versions, so round 2 can be compared with these tables directly.
