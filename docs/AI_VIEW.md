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
the SPL23 ray tracer at 320x240: 52 ms plain, about 290 ms with `--ai-view`,
same output. A first version that formatted every call took 16 s.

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

## Asking about calls: `spl mem ask`

```text
spl mem ask build/app.exe --fn app.index [--limit 5] -- PROGRAM ARGUMENTS...
```

Runs a program built with `--ai-view` and shows the first calls (default 5,
at most 1000) of one function, each with its arguments and its result, then how
the run ended:

```text
call 1 app.index hs=[n=4: "id" " name " "  score  " "city"] name="score" -> -1
trap[index] at app.s23:10:30
app.index: 1 calls, 1 shown
calls (innermost last):
  app.main args=[n=1: "score"] input="id, Name ,  Score  ,city\n0,p0,52,c0.."
  app.column rows=[n=300: ..] i=-1
exit 101
```

This answers the question the trap card cannot: which earlier call made the bad
value. Here `index` had already returned `-1` because the header names keep
their spaces. The program is run again for each question; SPL runs are
deterministic, so the answer is the same every time. Program output is not
shown. Program arguments go after `--`, and the program's own `--` follows them.

## Measured effect

benchmarks/ai_view/RESULTS.md: fresh AI agents fixed 56 of 56 seeded bugs with
and without these tools, on small programs and on real projects of up to about
230 lines with a repair loop. With the tools they used the trap card on traps,
at about one extra build and run; nobody needed `map` or `mem ask`. Smaller
models and much larger programs are not tested yet.

## Not built: `mem` probes

The research proposed `mem NAME VALUE BODY` to name a value for the views.
`spl mem ask --fn` already gives named, typed values: any value can be watched by
passing it through a one-line helper function (`seen x = x`). A new keyword
would add grammar for little gain, so it is left out unless a real case needs it.

## For AI agents: the MCP server `spl-mcp`

`spl-mcp` (built next to `spl`) gives any MCP client, such as Claude Code, the
same tools: `spl_check`, `spl_map`, `spl_build` (with trap cards on by default),
`spl_run` and `spl_ask`. Start it in the project folder; it runs the `spl`
beside it, so all of `spl`'s path and size rules still apply, and it only runs
programs from `build/`. It uses no network.

Claude Code, in the project folder:

```text
claude mcp add spl -- /path/to/spl-mcp
```

or in `.mcp.json`:

```json
{"mcpServers":{"spl":{"command":"/path/to/spl-mcp"}}}
```

A typical loop: `spl_build` the entry file, `spl_run` it; on a trap read the
card; if the bad value came from an earlier call, `spl_ask` that function.
Program output is cut at 8 KiB per stream.
