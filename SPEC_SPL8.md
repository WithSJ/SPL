# SPL8 safe owned Text accumulator optimization (experimental)

SPL8 is a versioned compiler optimization mode over SPL7 grammar/typing, not a new source feature. Opt in with `--dialect spl8` and `.s8` files. All SPL0/R2/SPL2–SPL7 modes keep their existing unoptimized emission, with separate frozen artifacts.

## Narrow optimization proof

Only a directly checked `text.concat acc RHS` state body inside `fold`, `vec.fold_until`, or `loop.while` is eligible. The checked result and both operands must be Text; the left node must be the exact lexical LocalId of this loop's owned accumulator. The checker's resolved identity prevents optimization of coincidental name matches, shadowed variables, different locals, reversed operands, nested left concat, conditional bodies, non-state concat or arbitrary code. No source syntax or type checking changes.

The accumulator is already an owned String and accessing the local is a trap-free value. Evaluate the suffix before moving the accumulator. For a checked literal or a different independent local binding, the suffix can be read-only borrowed; for self-reference (`text.concat acc acc`) or any complex suffix that can use the old state, compute an owned suffix first. Only then move the owned state into a mutable compiler-private buffer and append the suffix with safe String::push_str. The original source remains immutable and other values remain unchanged. No optimizer-created source-visible mutation, reassociation, reordering of effect/trap-producing operands or conversion to unsafe code. Existing control predicate/fuel/early-stop semantics remain identical. OOM behavior is not promised as a deterministic language trap.

Non-matching expressions use the original emitter. No general read-only iteration borrow optimization, vector accumulator growth optimization, generic standard library change or new source aliases are included in this stage.

## Example

```text
module app
main = fold [1 2 3] "" text.concat acc text.from_i64 it
```

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl8 expand examples/spl8/main.s8 -o build/ownership.rs
& $compiler --dialect spl8 compile examples/spl8/main.s8 -o build/ownership.exe
& .\build\ownership.exe
```

Native output `123`, exit0. This is an optimization evidence stage: evaluate exact semantic parity, source-mapped traps and independent matched workloads against old compiler and equivalent Rust, not universal speed or memory guarantees. Text iteration may still clone each element; this is separate from reusing a growing accumulator.
