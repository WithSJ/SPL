# SPL7 bounded structured control milestone (experimental)

SPL7 adds explicit bounded loops, early-break generic folds and integer ranges to prior checked pure-kernel modules, nominal records, structured errors, UTF-8 text, flat vectors and short-circuit search. Opt in using `--dialect spl7` and `.s7` files. Prior dialects retain their behavior and separate frozen binaries. No external effects, unbounded recursion, exception or mutable global state.

## Exact prefix operations

### `vec.range START END`
Both operands must be i64, evaluated once left-to-right. Returns an ascending flat i64 vector containing START through END-1, or empty when END <= START. The length is computed without signed overflow (wide arithmetic), then checked against the existing 65,536-element limit. An excessive range traps `limit` with source location, not wraparound or allocation of a larger vector. The maximum valid end is signed i64 max; last included value remains below end.

### `vec.fold_until SEQ SEED BREAK_PRED BODY`
Evaluate the complete SEQ expression, then SEED once, left-to-right. Each iteration binds lexical `it` to current element and `acc` to current accumulator (shadowing outer bindings). Evaluate BREAK_PRED, a bool. If true, return the current accumulator immediately **before** BODY and never evaluate later predicates or bodies. If false, evaluate BODY once, which must have the same resolved type as seed, and continue. Empty sequence returns seed. This supports all currently valid state types and permitted flat sequence elements. The eager sequence producer evaluates completely before the fold; this is not a lazy producer and does not suppress traps from sequence construction. No new error catching.

### `loop.while FUEL SEED PRED BODY`
FUEL is i64, then SEED is evaluated once, left-to-right. Only after both expressions succeed, reject fuel outside 0..=1,000,000 with mapped `limit` trap. New lexical `acc` shadows outer accumulator; this loop does not create `it`, so an enclosing `it` remains available. Evaluate PRED with current state; if false return state (even if fuel is zero). If true and fuel is already zero, trap `limit` **before** BODY. Otherwise evaluate BODY once, requiring same resolved type as seed, decrement fuel after successful body, then re-evaluate predicate. A loop can succeed if its predicate becomes false at exactly the fuel limit. No body evaluation on false predicate or exhausted true predicate. State can be scalar, text, nominal record, valid tuple/vector, Option/Result/Error as supported by previous types; value semantics remain immutable. There is no unbounded loop syntax.

## Native compilation and diagnostics

The native Rust backend emits actual safe bounded loops with the checked state, not simulated recursion or dynamic source execution. Lexical scopes and traps from evaluated expressions are unchanged; fuel/range limits use `trap[limit] at FILE:LINE:COL` and exit101. Project module/public interfaces and host path confinement unchanged. `loop` is a reserved qualified namespace in SPL7; previous dialects do not gain these operations. Ordinary fold/find behavior remains unchanged.

## Example

```text
module app
main = loop.while 5 0 < acc 5 + acc 1
```

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl7 check examples/spl7/main.s7
& $compiler --dialect spl7 compile examples/spl7/main.s7 -o build/control.exe
& .\build\control.exe
```

Prints `5` and exits 0; exactly five body iterations, then a final false predicate succeeds. The language remains an experimental pure-kernel compiler: bounded structured control does not imply general memory/time resource sandboxing, arbitrary effects, mutation aliases, recursive functions, nested generic collections, concurrency or FFI. Benchmark equivalent algorithms and source/prompt tokens separately before making broader efficiency claims.
