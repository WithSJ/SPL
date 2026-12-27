# SPL analysis and improvement plan (Dec 27, 2026)

State of `main` after SPL23 (let, floats, bits, binary files, text codes,
SPM package imports, generic functions, custom errors, nested lists) and Linux
plus Windows CI on every change. Numbers below were measured on Linux x86-64
with the current compiler unless a source is named.

Three workers share the plan. To avoid duplicate work:

- **Compiler worker (Duet thread):** language and checker items below.
- **PC session with Codex:** loop and copy speed (merged: consumed loop state, text
  cursor for `text.at`, borrowed rows), GUI (done: docs/GUI.md) and graphics
  libraries, release packaging, and items 10, 11, 13 and 14 below (marked **PC**).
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
| `text.at` walks from the start | 60,000 characters scanned with `text.at` took 0.31 s (quadratic) | Fixed in loops: a cursor remembers the last position |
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
  compile). `spl run` starts at once without Rust; native builds stay for speed.
- No language server or REPL.
- CI covers Linux and Windows x86-64 only; macOS and ARM are untested.
- SPM is offline with exact versions; the packages that
  handle bytes are SPL23, the rest are still SPL20.

## 5. Prioritized plan

**P0: unblock real files and data (next)**

1. Project-level limits: let `spl.project` raise caps within fixed maxima
   (input and output up to 64 MiB, lists up to 16M elements, loop fuel up to
   1,000,000,000), so defaults stay small and safe.
2. Compact bytes: store `main args bytes` and `text.to_bytes` results as bytes
   internally while the language still shows `[i64]`, or add a `bytes` type.
3. Bigger literals for tables (raise 4,096 for SPL23).
4. Error messages that name the function and argument.

**P1: expressiveness for libraries**

5. Function arguments (`sort.by cmp xs`) compiled by copies, like generics.
6. Records with list and record fields.
7. Bounded recursion with a depth budget.
8. `trace`, `float.fixed`, `u8`-style byte helpers.

**P2: one language and tooling**

9. One spec: `SPEC.md` for SPL23 as "the language", older specs moved to
   `reference/`. The AI skill stays one short file plus references.
10. **Formatter done** (`spl fmt`, `spl fmt --check`). A small language server is next.
11. **Interpreter done** (`spl run`, `spl project test --interpret`; no Rust needed).
12. Move SPM packages to SPL23 and merge type-specific copies into generic ones.
    Taken by the formats session. Done: SPM accepts SPL23 packages, the 13 packages
    that handle bytes or Unicode are SPL23, and binary files need no hex text.
    Next: large real files once item 1 lands, then the remaining packages.

**P3: reach and speed**

13. **PC:** macOS and ARM support and CI.
14. **PC:** parallel `map` (safe, since values are immutable).
15. Remote SPM index with hash-locked downloads.

## 6. What not to change

Keep: checked arithmetic, no unsafe code (window programs carry one small fixed
runtime that calls the system's widget library), immutable values, confined file
access, exact-output project tests, and the prefix syntax that keeps programs
short for AI.
