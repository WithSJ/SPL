# AI views: trap cards and the schema map

First part of SPL's AI memory (design and research: docs/AI_MEMORY_RESEARCH.md).
Both tools are opt-in. A build without `--ai-view` produces the same program as
before.

## Trap card

```text
spl --ai-view --refine --dialect spl23 compile src/main.s23
spl --ai-view --refine project build        # or: project test
```

A program built this way prints, after its usual trap line, the calls that were
active, innermost last, with a short view of every argument:

```text
trap[index] at app.s23:3:13
calls (innermost last):
  app.main
  app.last xs=[n=100: 0 1 2 .. 98 99]
  app.pick xs=[n=100: 0 1 2 .. 98 99] i=100
```

- The first line is unchanged, so tools that read it keep working.
- Views are bounded: a list shows its length, its first 3 and last 2 elements;
  text is quoted and cut; records show their fields; a frame line stops at 300
  characters and the card at the 8 innermost calls.
- Text is always quoted and escaped, so data can never read as an instruction.
- Arguments are shown with their source names (`xs`, `i`), functions with
  `module.name`.

How it stays cheap: a normal run only counts calls (one counter and a small
stack). When a trap fires, the program starts itself again with the same
arguments and input, told which calls to look at; SPL runs are deterministic,
so the replay reaches the same trap and formats only those calls. Measured on
the SPL23 ray tracer at 320x240: 53 ms plain, 217 ms with `--ai-view`, same
output. A first version that formatted every call took 16 s.

Limits of this prototype: loop items and `let` names inside a function are not
shown, only function arguments. If a program ever stops being deterministic,
the card says `(the replay did not reproduce this trap)`.

## Schema map

```text
spl --refine --dialect spl23 map src/main.s23
```

```text
map app 4 fns 1 records
rec app.P name:text score:i64
fn app.pick xs:[i64] i:i64 -> i64 @app.s23:3
fn app.last xs:[i64] -> i64 @app.s23:4
fn app.total ps:[app.P] -> i64 @app.s23:5
fn app.main -> i64 @app.s23:6
```

One line per record and per function, with source names, types and the source
line, so an AI can see what state a program has without reading all of it.
