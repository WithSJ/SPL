# SPL vs Rust, round 3: four bigger programs written by AI

**Round 3, 2026-12-27.** SPL at commit `660ddce` (main; the compiler is the
same as round 2, `2a3813e`), rustc 1.100.1, Linux x86-64, Intel Xeon 2.1 GHz,
4 cores. Raw data, scripts and charts:
[`bench/results/round3/`](../bench/results/round3/) and [`bench/v3/`](../bench/v3/).

Round 2 showed SPL ahead of Python, so from this round SPL is compared with
Rust only, on four different programs instead of one, and every program is
written by a fresh AI from the task text alone. The question is no longer only
"how fast does it run" but also "does an AI get to a working program faster
and cheaper in SPL than in Rust?".

## Summary

| Question | Result |
| --- | --- |
| Program size (tokens an AI writes) | **SPL 12% smaller** than Rust overall (4,891 vs 5,581 o200k tokens); smaller in 3 of 4 tasks, 16% larger in graph |
| Lines of code | SPL 94 vs Rust 627 (6.7x fewer lines, but lines up to 1,276 characters) |
| Docs an AI read before writing SPL | 4,043 to 5,907 tokens per task (Rust: none) |
| Whole AI session | SPL used **24% more tokens** (632,776 vs 510,003) |
| AI time to a passing program | SPL **6.1x slower** (1,210 s vs 198 s in total) |
| Attempts / failed attempts | SPL 56 / 13, Rust 13 / 0 |
| Correct on the hidden full-size inputs | all 8 programs |
| Run time, one core | SPL 1.2x to 6.4x Rust (median 1.5x) |
| Run time, all cores | SPL 0.6x to 3.7x Rust; faster than Rust in graph |
| Peak memory | SPL 2.5x to 14x Rust |
| Build time | SPL 0.85-1.34 s, Rust 0.24-0.34 s (about 4x) |

In one line: an AI now writes **shorter** programs in SPL than in Rust, and
they run within 1.2-2.7x of Rust on one core (6.4x for the text-heavy
calculator), but the AI still reaches a correct SPL program **much more
slowly** than a Rust one. Almost all of that extra time comes from a few
fixable things: hidden copy costs, one undocumented output rule, small default
limits and gaps in SPL.md (ranked in section 5).

## 1. The programs

Each task has a complete task text, a small sample with edge cases, a
fixed-seed generator for the hidden full-size input and a Python oracle that
checks every output (`bench/v3/TASK/`).

| Task | What it needs | Hidden input |
| --- | --- | --- |
| **ledger** ([TASK](../bench/ledger/TASK.md)) | parsing, validation, dictionaries, sorting, float stats, grid DP, hashing | 24,000 lines, N=250 and N=2000 |
| **calc** ([TASK](../bench/v3/calc/TASK.md)) | a tokenizer, a recursive-descent parser with precedence, checked i64 evaluation, variables, four error kinds | 20,000 statements, 680 KiB |
| **graph** ([TASK](../bench/v3/graph/TASK.md)) | union-find, Dijkstra with a heap per query, Kruskal spanning forest, degrees | 40,000 nodes, 50,000 edges, 60 queries |
| **life** ([TASK](../bench/v3/life/TASK.md)) | Game of Life on a torus, bounding box, grid hash | 512 x 512 cells, 200 generations |

For each task one fresh Claude session wrote SPL23 (with the SPL docs it chose
to open: SKILL.md, SPL.md, SPEC_SPL23.md, SPM.md) and another wrote Rust (std
only), with identical rules: log every attempt, stop when the sample matches
and the program follows every rule, and expect a larger hidden input. Their
programs, attempt logs and doc logs are in `bench/v3/TASK/ai/`, unchanged
(a test block was added to each SPL manifest).

## 2. Speed

`bench/run_bench_v3.py`: fresh temporary build, one warm-up, median of 7 runs,
outputs checked against the oracle; SPL once on all cores and once with
`SPL_THREADS=1`. All 24 measured configurations were correct.

![Run time](../bench/results/round3/speed.svg)

| Workload | SPL (all cores) | SPL (1 core) | Rust | SPL/Rust, 1 core |
| --- | --- | --- | --- | --- |
| ledger N=250 | 15.1 ms | 19.9 ms | 7.5 ms | 2.7x |
| ledger N=2000 | 37.7 ms | 41.0 ms | 26.9 ms | 1.5x |
| calc | 74.0 ms | 126 ms | 19.8 ms | 6.4x |
| graph | 101 ms | 222 ms | 169 ms | 1.3x |
| life 512x512x200 | 335 ms | 341 ms | 287 ms | 1.2x |

- **graph:** SPL beats Rust on all cores, partly because SPL spread the 60
  queries over cores and partly because the SPL author skipped Dijkstra when S
  and T are in different components and the Rust author did not. This is an
  algorithm difference between two AI programs, not a language difference.
- **calc** is SPL's weak spot: the tokenizer walks characters one at a time
  through `text.codes`/`text.from_code`/`text.concat` and rebuilds records,
  where Rust indexes bytes.
- **life** gains nothing from more cores: each generation is a `map` over all
  262,144 cells, but SPL only spreads a `map` over cores when its body contains
  a loop (`fold`, `loop.while`), and this body is plain arithmetic.

![Peak memory](../bench/results/round3/memory.svg)

Memory: ledger 10.1 vs 2.9 MiB, calc 41.8 vs 2.9, graph 24.2 vs 9.5, life 22.7
vs 3.1. SPL keeps whole lists of tokens, records and grids as separate
immutable copies; Rust reuses buffers.

Build: `spl project check` 3-6 ms (very fast feedback); `spl project build`
0.85-1.34 s against 0.24-0.34 s for `rustc -O`, because 1.9-5.0 KB of SPL
become 41-61 KB of generated Rust.

## 3. Tokens

![Tokens](../bench/results/round3/tokens.svg)

| Task | SPL program | Rust program | SPL docs read | SPL lines | Rust lines |
| --- | --- | --- | --- | --- | --- |
| ledger | 997 | 1,442 | 5,907 | 22 | 134 |
| calc | 2,017 | 2,169 | 5,907 | 47 | 293 |
| graph | 1,187 | 1,019 | 4,644 | 9 | 115 |
| life | 690 | 951 | 4,043 | 16 | 85 |
| **total** | **4,891** | **5,581** | | 94 | 627 |

Where SPL's program tokens go (`spl_token_breakdown.csv`, all four programs):

| Kind | Share |
| --- | --- |
| user names (functions, parameters, lets) | 31% |
| **numbers** | **24%** |
| operators | 8% |
| record access (`R.f`) | 4% |
| `it`/`acc` | 4% |
| `text.*` built-ins | 3.5% |
| `let` | 3% |

Numbers are the surprise: 16-25% of every SPL program. They are character
codes (`48 57 97 122` because there are no character literals), token-kind
codes in calc (1 = int, 2 = name ... because there are no enums), and slot
offsets in graph (`at acc + n 3`, because a loop state that holds a list and
scalars must be one list with reserved slots). Rust spends those tokens on
names (`b'0'`, `Tok::Int`, `state.pos`).

The docs: SKILL.md says SPL.md (2,428 tokens) is enough, but all four authors
also opened SPEC_SPL23.md, two of them whole, because SPL.md does not answer
some questions (section 5.5). That is 1,600-3,500 extra tokens per task.

## 4. AI development speed

![AI authoring](../bench/results/round3/authoring.svg)

| Task | SPL time | Rust time | SPL tries / failed | Rust tries / failed | SPL session | Rust session |
| --- | --- | --- | --- | --- | --- | --- |
| ledger | 135 s | 44 s | 7 / 1 | 2 / 0 | 145,381 | 128,132 |
| calc | 537 s | 74 s | 23 / 6 | 5 / 0 | 177,037 | 132,032 |
| graph | 354 s | 35 s | 15 / 4 | 2 / 0 | 166,150 | 124,735 |
| life | 184 s | 45 s | 11 / 2 | 4 / 0 | 144,208 | 125,104 |

Session sizes include the same fixed system prompt for every author, so the
difference (17,000-45,000 tokens per task) is what SPL cost extra.

Every Rust program compiled and passed first time. The 13 SPL failures:

| Cause | Failures | Authors hit |
| --- | --- | --- |
| Host adds a newline after a text result (not in SPL.md) | 4 | 4 of 4 |
| Hidden copies made a correct program too slow (rewrite needed) | 3 | calc (2), life (1) |
| Type rules: untyped `[]`, list of tuples not allowed | 3 | calc |
| `fold` written without its seed; the message said only "missing expression" | 2 | graph |
| `spl expand -o ../x.rs` refused (path rule) | 1 | graph |

And the time sinks that were not failures: two authors read the generated Rust
(`spl expand`) to find out which operations copy a list, and the graph author
rewrote Dijkstra as one 1,276-character state-machine line, generated by a
script, so that every heap update would be in place.

So, is AI development faster in SPL today? **No.** The program is shorter, the
type checker is fast and nothing crashed, but the AI spent 6x the time and 24%
more tokens getting there, mostly fighting copy costs it could not see.

## 5. Problems ranked by impact, with fixes

Ranked by how much AI time and tokens each one cost in this round.

1. **Copy costs are invisible (biggest cost).** `put`, `vec.push`, record-field
   updates and `dict.set` work in place only when they are written directly as
   the body of a `fold`/`loop.while` on its own accumulator. Passed to a helper
   function, or used as the seed of a nested loop, the whole list or
   dictionary is copied on every step. This turned correct programs quadratic
   (calc: 15 s and a timeout), forced the graph author into a single-line state
   machine with magic slots, and sent two authors into the generated Rust.
   **Fix (compiler):** move a value into a call when the caller does not use it
   again (last-use analysis), so helpers and nested loops update in place; and
   until then, `spl check` should warn "copies a list of N items on every step"
   at the exact place. **Fix (docs):** one short SPL.md section that says what
   copies.
2. **The host's final newline is undocumented.** 4 of 4 authors (and the round
   2 author) printed one blank line too many. **Fix:** one sentence in SPL.md
   section 11, or do not add a newline when the text already ends with one.
3. **Missing small data features cost tokens and code.** No list of tuples, no
   dictionary or list inside a tuple, no dictionary inside a record, no enums,
   no character literals. This is why 24% of SPL tokens are numbers and why
   loop states become lists with reserved slots. **Fix:** allow `[{i64 i64}]`,
   lists and dictionaries in tuples and records, character literals (`'a'`
   as i64), and named constants or a simple enum (`enum Tok int name sym`).
4. **Default limits are too small for 1 MiB inputs.** Every SPL author had to
   raise `limit list` (and some `data`, `loop`, `depth`) to be safe; a default
   build traps on a large input. **Fix:** default `limit list` to at least the
   number of lines a 1 MiB input can have (1,048,576), or derive it from
   `limit data`, and say in SPL.md which limits a 1 MiB input needs.
5. **SPL.md gaps send the AI to the full spec.** Not answered by SPL.md:
   that `text.parse_i64` is strict (the ledger author wrote its own digit check
   again), whether `and`/`or` short-circuit, how to write an empty typed list
   (`[]` failed; the author used `vec.repeat "" 0`), that negative literals
   like `-1` work, and the fold argument order in the error message. **Fix:**
   five lines in SPL.md and a diagnostic that names the missing `fold` seed.
   That alone saves 1,600-3,500 doc tokens per task.
6. **Text scanning is slow and wordy.** calc is 6.4x Rust on one core.
   **Fix:** byte-level text built-ins (`text.byte t i`, `text.span t start
   pred`), a whitespace splitter, and character classes (`text.is_digit`).
7. **Memory is 2.5-14x Rust.** **Fix:** let `map`/`keep` consume a list that is
   not used again (same analysis as 1), and avoid owned copies of token text.
8. **One-line definitions.** The longest line of each program is 254 to 1,276
   characters, which is hard for an AI to edit and check. **Fix:** a line continuation or an indented `where` block.
9. **Build time and size.** About 4x `rustc` and 41-61 KB of Rust per program.
   **Fix:** emit only the runtime parts a program uses.
10. **`life` did not use the cores.** A big `map` whose body has no loop is
    never parallel, however many items it has. **Fix:** decide by the list's
    size and measured time as well, not only by the shape of the body.

### Where tokens can still be cut

- Fixing 1 and 2 removes most of the 17,000-45,000 extra session tokens per
  task, because those are the extra attempts and the reading of generated Rust.
- Fixing 5 lets SPL.md alone be enough: 1,600-3,500 doc tokens per task.
- Fixing 3 attacks the 24% of program tokens that are numbers.
- The same small hash function appears in all four programs; common helpers
  like it belong in a standard package that an AI finds with `spm doc`.

## 6. Threats to validity

One author per language per task (n = 1 each, 8 sessions), one machine, OpenAI
BPEs as a proxy for Claude's tokenizer, and the same model family for every
author. The SPL authors tested more on their own (random inputs against a
Python reference they wrote) than the Rust authors; part of that extra time
was caution caused by unclear performance, which is itself a finding, but it
inflates the time gap. Algorithm choices differ between AI programs (graph).

## 7. Reproducing

```sh
cargo build-linux --release
python3 bench/run_bench_v3.py --round round3 --runs 7
TOKENIZER_DIR=/tmp/tok node bench/tokens_v3.mjs bench/results/round3
python3 bench/charts_v3.py round3
```

`authoring.csv` comes from the authors' logs and session totals. See
[`bench/README.md`](../bench/README.md).
