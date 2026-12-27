# AI views: does an AI fix SPL bugs better with them? (Dec 27, 2026)

Short answer: not yet measurably. 56 of 56 fixes were correct with and without
the tools, on programs up to about 230 lines.

## Setup

- 12 SPL23 programs with one seeded bug each (`NN_name/bug.s23`), the fix
  (`fixed.s23`) and hidden checks (`cases.txt`: arguments, tab, expected output;
  or `args.txt`, `input.txt`, `expected.txt`). Programs 01 to 10 take
  arguments; 11 and 12 read a 300-line input file.
- Each bug traps on the shown run. The second case in `cases.txt` was hidden
  from the fixers, to catch fixes that only silence the trap (for example
  guarding a division that should never be zero).
- Fixers: fresh Claude agents with no context, the SPL reference and SPEC_SPL23,
  each program's source and the failing command's stderr. They could
  type-check but not compile or run. One attempt per program.
- Two conditions, two agents each: **plain** stderr (`trap[kind] at FILE:L:C`)
  and **card** stderr (the same line plus the trap card from `--ai-view`).

## Results

| Round | Programs | Plain fixed | Card fixed | Tokens per agent, plain | Tokens per agent, card |
|---|---|---|---|---|---|
| 1 (arguments) | 10 | 20/20 | 20/20 | 129.5k, 130.5k | 130.5k, 130.9k |
| 2 (300-line input) | 2 | 4/4 | 4/4 | 132.5k, 125.7k | 125.3k, 124.4k |
| 3 (real projects, could build and run) | 4 | 4/4 | 4/4 | see round 3 | see round 3 |

In rounds 1 and 2, all 48 fixes passed every hidden check. Most tokens went to reading the
language docs, so the differences between agents are noise. In round 2 the
plain agents opened the input file in 2 of 4 runs, the card agents in 1 of 4;
too few runs to mean anything.

## Round 3: real projects, with a repair loop

Four bugs planted in real example projects (big/SEEDS.md): two traps whose cause
is in another function (one two calls up, one in a different module), one wrong
output from a tie rule, one wrong image in the ray tracer. Each fixer could
build, run and run the project's tests. The **tools** group also had
`--ai-view`, `spl map`, `spl mem ask` and docs/AI_VIEW.md, and was told to use
them if they helped. One fresh agent per case and group.

| Case | Plain: commands, time, tokens | Tools: commands, time, tokens | Tools used |
|---|---|---|---|
| A_empty_id (trap) | 2, 21 s, 132.1k | 4, 29 s, 128.2k | `--ai-view` |
| B_peak_tie (wrong output) | 2, 23 s, 131.0k | 2, 24 s, 131.4k | none |
| C_tape_end (trap) | 3, 27 s, 133.3k | 4, 31 s, 133.9k | `--ai-view` |
| D_ray_near (wrong image) | 1, 19 s, 125.1k | 1, 21 s, 125.5k | none |

All 8 fixes were correct (every project test passes, fixtures unchanged).
The tools group used the trap card for both traps and said it pointed straight
at the cause, but it cost one extra build and run each, and the plain group
found the same causes from the trap line and the source. Nobody used `spl map`
or `spl mem ask`.

Not tested: smaller models. The agent runner here offers only large models, so
the question "do smaller models gain more?" is still open.

## What this says

- On small programs whose comments state the intent, a strong model finds the
  bug from the source and the trap position alone. The card did not change the
  fix rate, and it did not save measurable tokens.
- The card adds about 150 characters (about 40 tokens) per trap here.
- The card shows the calls active at the trap, not the call that made the bad
  value. In program 12 the bad index came from `index`, which had already
  returned; `spl mem ask --fn app.index` shows that call and its result
  (`-> -1`) directly. That is the more useful tool for data-driven bugs.
- Round 3 tested real projects of up to about 230 lines and a repair loop that
  allows running: 8 of 8 fixed either way, and the tools group used about one
  more command on traps. For a strong model at this size, the source plus the
  trap line is enough.
- Still open: programs of thousands of lines, bugs without a failing test,
  inputs too big to read, and smaller models. Until one of these shows a gain,
  the tools stay opt-in and cheap, and new work should go elsewhere.
