# SPL analysis and improvement plan (Dec 27, 2026)

State of `main` after SPL23 (let, floats, bits, binary files, text codes,
SPM package imports, generic functions, custom errors, nested lists) and Linux
plus Windows CI on every change. Numbers below were measured on Linux x86-64
with the current compiler unless a source is named.

Three workers share the plan. To avoid duplicate work:

- **Compiler worker (Duet thread):** language and checker items below.
- **PC session with Codex:** loop and copy speed (branch `perf/moves-and-borrows`:
  consume loop state, text cursor for `text.at`), GUI and graphics libraries,
  release packaging.
- **Formats session:** the 57 file format libraries in SPM.

## 1. How memory works today

SPL compiles to safe Rust, so memory is managed by Rust ownership: no garbage
collector, no manual frees, no leaks and no use-after-free in generated code
(no `unsafe`). SPL values are immutable. An update such as `put xs i v` makes a
new list; the compiler avoids the copy when the old list is not used again
(refinements A to C, and D on the PC branch for loop state). Measured: 20,000
`vec.push` in a `fold`, 20,000 `put` on a 20,000 list and 20,000 `text.concat`
each run in under 10 ms, so the common loop patterns are already linear.

What is weak:

| Problem | Evidence | Effect |
|---|---|---|
| Hidden copies | `put` on a list still used later copies all of it; nested `put` copies the inner list | Quadratic time if an AI writes that pattern; nothing warns |
| `text.at` walks from the start | 60,000 characters scanned with `text.at` take 0.31 s (quadratic) | Fix in progress on the PC branch (cursor) |
| Bytes stored as `i64` | `main args bytes` holds each byte in 8 bytes | A 1 MiB file uses 8 MiB; fine now, bad once limits rise |
| No memory budget | Only element caps, no total memory cap | A program can still allocate a lot through many lists |

## 2. Hard limits that block real programs

| Limit | Value | Blocks |
|---|---|---|
| Input and output size | 1 MiB | Most images, audio, logs, archives (the format libraries need this most) |
| List growth (`vec.range`, `vec.repeat`, split) | 65,536 elements | Scanning any text or file longer than 65,536 characters with `vec.range` (measured: `trap[limit]` on a 200 KB file) |
| `loop.while` fuel | 1,000,000 steps | Long simulations, big image loops (measured trap at 2,000,000) |
| List literal | 4,096 elements | Lookup tables (CRC tables, fonts) |
| Dictionary | 65,536 entries | Large indexes |
| Records | 8 fields, scalar, text or f64 only | Real data models (a record cannot hold a list) |
| Tuples | 2 to 8 scalar fields only | Returning a list plus a count |
| No recursion | by design | Trees: JSON, XML, ASTs, recursive descent parsers |

## 3. Language gaps (what an AI still has to work around)

1. **No function values.** `map`, `fold` and `keep` take an inline expression
   only. A library cannot offer `sort.by cmp`. With generic copies already in
   place, passing a function name as an argument can be compiled the same way
   (one copy per function passed), with no runtime closures.
2. **No recursion.** Bounded recursion (a depth budget that traps `limit`,
   like loop fuel) would keep the safety guarantee and unlock trees.
3. **Records cannot hold lists or other records.** Now that lists can nest,
   records should be able to hold `[T]` and records.
4. **Only `i64` integers.** No `u8` bytes type, no `u64`, no big integers;
   `float.to_text` has no fixed-decimals form (`float.fixed x 2`).
5. **One input file, one output file.** No stdin, several inputs or an output
   folder; the host stays confined to the project folder.
6. **No debug output.** A `trace x` that prints to stderr and returns `x` would
   make AI debugging much faster.
7. **Error messages.** "expected compatible types, got text and i64" does not
   say which function or argument; adding the call name and argument number
   would save AI retries.
8. **24 dialects.** spl0 to spl23 confuse readers and cost tokens. SPL23 should
   become the one documented language, with the older ones frozen.

## 4. Tooling and platform gaps

- Compiling needs a Rust toolchain on the user's machine (0.44 s and 145 MB per
  compile). An interpreter mode (`spl run`) would give instant results with no
  Rust, and native builds would stay for speed.
- No language server or REPL (a formatter exists: `spl fmt`).
- CI covers Linux (x86-64, ARM64), macOS (Apple silicon, Intel) and Windows x86-64;
  windows of package `gui` open on Linux and Windows only.
- SPM is offline with exact versions; the packages that
  handle bytes are SPL23, the rest are still SPL20.

## 5. Prioritized plan and owners

Owners: **C** = compiler worker (Duet thread), **P** = PC session with Codex,
**F** = formats session. Status is updated in each PR.

| # | Item | Owner | Status |
|---|---|---|---|
| 1 | Project-level limits (64 MiB data, 16M lists, 1e9 loop fuel) | C | done (this PR) |
| 2 | Compact bytes in memory | C | deferred (8 bytes per byte is fine up to 64 MiB) |
| 3 | Bigger list literals for tables | C | planned |
| 4 | Error messages that name the function and argument | C | planned |
| 5 | Function arguments (`sort.by cmp xs`) | C | done (#31) |
| 6 | Records with list fields; record fields later | C | list fields done (#34) |
| 7 | Bounded recursion with a depth budget | C | done (#35) |
| 8 | `trace`, `float.fixed`, byte helpers | C | done: `debug.trace`, `float.fixed`; byte helpers came with SPL23 bytes |
| 9 | One spec: SPL.md is the language; per-dialect specs kept as reference | C | done (#42) |
| 10 | Formatter `spl fmt`, then a language server | P | formatter done |
| 11 | `spl run` without Rust | P | done, also `spl project test --interpret` |
| 12 | Move SPM packages to SPL23, bigger files | F | in progress: SPM takes SPL23 packages, 13 byte/Unicode packages moved; big files after 1 |
| 13 | macOS and ARM CI | P | done (`platforms.yml`), release archives for each |
| 14 | Parallel `map` and `keep` | P | done |
| 15 | Remote SPM index with hash-locked downloads | open | later |
| - | Loop and copy speed (`perf/moves-and-borrows`) | P | done: loops hand over their state, matches and reads borrow |
| - | GUI and graphics libraries | P | done: packages `gui` and `gpu` (OpenGL canvases, `gl.map` for computing); Vulkan and CUDA not planned, OpenGL reaches the same cards |
| - | 57 file format libraries | F | in progress |

## 6. What not to change

Keep: checked arithmetic, no unsafe code, immutable values, confined file
access, exact-output project tests, and the prefix syntax that keeps programs
short for AI.
