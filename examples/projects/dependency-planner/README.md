# Offline dependency planner (SPL22)

Orders a synthetic task graph of at most 128 nodes and prints the plan as text.
It never executes tasks. First draft: not yet compiled, checked or tested.

## Build

Run from this project root, with `$spl` set to the v0.2.0 prerelease compiler's
absolute path. A Rust toolchain with the `x86_64-pc-windows-gnu` target and a
linker is required.

```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project build
```

This writes `build/planner.exe`. The build refuses to replace an existing EXE.
The manifest declares no test cases.

## Launch

Run from a separate working directory that contains the input file. Paths must
be plain relative paths, and the output file must not already exist.

```powershell
& C:\path\to\build\planner.exe --input data.txt --
& C:\path\to\build\planner.exe --input data.txt --output plan.txt --
```

Each input line is `ID|LABEL|DEPENDENCIES`, with dependencies separated by commas:

```text
deploy|Deploy, then announce|build,docs
build|Build|
docs|Write docs|build
```

Intended result (stdout adds one final LF; `--output` does not):

```text
OK|3
build|Build
docs|Write docs
deploy|Deploy, then announce
```

## Results

Checks apply in this order; all of these exit 0:

1. `ERROR:ARGS`: any payload argument after `--`
2. `ERROR:INVALID:LINE`: earliest malformed physical line, counted from 1
3. `ERROR:CAPACITY`: more than 128 nodes
4. `ERROR:DUPLICATE:ID`: first repeated ID
5. `ERROR:MISSING:NODE:DEP`: first unknown dependency
6. `ERROR:CYCLE`: no remaining task is ready
7. `OK|N` and the plan

Host usage or path errors exit 2; input, size or output collision errors exit 3.
More than 65536 physical lines causes a language limit trap, exit 101.

## Modules

| File | Role |
| --- | --- |
| `src/main.s22` | Native entry, payload check |
| `src/pipeline.s22` | Stage order |
| `src/domain.s22` | `Task` record and accessors |
| `src/parse.s22` | Line and field rules, task construction |
| `src/validation.s22` | Capacity, duplicate and missing checks using an ID dictionary |
| `src/planner.s22` | Earliest-ready ordering using a completed-task dictionary |
| `src/render.s22` | Plan and error text |

## Assumptions

- A leading BOM is data, so it becomes part of the first line's text.
- The 4096-byte row limit applies after trimming the whole line.
- An ID or label may contain interior CR, tab or NUL characters.
- Repeated dependencies count toward the limit of 16.

## Public examples
These public synthetic fixtures were added after the independently frozen first draft was accepted. From this project root, run spl --refine project test tests/public.project. Build with spl --refine project build; then build/planner.exe --input fixtures/forward.txt --. The result is a plan in text only. No tasks execute. The independent evaluator fixtures and logs are not included.
