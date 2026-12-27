# Trap cards: does an AI fix SPL bugs better with them? (Dec 27, 2026)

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

All 48 fixes passed every hidden check. Most tokens went to reading the
language docs, so the differences between agents are noise. In round 2 the
plain agents opened the input file in 2 of 4 runs, the card agents in 1 of 4;
too few runs to mean anything.

## What this says

- On small programs whose comments state the intent, a strong model finds the
  bug from the source and the trap position alone. The card did not change the
  fix rate, and it did not save measurable tokens.
- The card adds about 150 characters (about 40 tokens) per trap here.
- The card shows the calls active at the trap, not the call that made the bad
  value. In program 12 the bad index came from `index`, which had already
  returned; `spl mem ask --fn app.index` shows that call and its result
  (`-> -1`) directly. That is the more useful tool for data-driven bugs.
- Not tested yet, and where the card should matter more: large programs, vague
  intent, big inputs the AI cannot read whole, weaker or smaller models, and
  repair loops that allow running the program (where the card replaces extra
  runs). These need a bigger benchmark before any claim is made.
