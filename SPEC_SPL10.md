# SPL10 read-only borrowed iteration (experimental optimization)

SPL10 is an opt-in backend optimization over the V9 source grammar, lexical semantics, checked types and V8 direct-state ownership move. Use `--dialect spl10` with `.s10` files. Earlier dialects and their native emitted bytes remain unchanged. No new user-facing language syntax, alias or unchecked operation is introduced.

## Borrowing proof and semantics

When iterating an owned flat vector of Text or nominal-record values, the checked iterator item has a unique lexical LocalId. SPL10's emitter tracks these borrowed IDs in the child expression context and uses a safe Rust borrowed iterator rather than cloning every input item by default. Read-only uses (text length/byte count/compare/prefix/index/slice, record field projection, direct V8 text accumulator suffix, checked predicates) read the borrowed item. If a value is needed by an owned-value operation or escapes as an output, emit an explicit clone of Text or Copy of the nominal record. For keep/find, only selected output values are materialized as owned; find_index/any/all can stay entirely read-only. Nested iterator contexts preserve distinct checked IDs; outer sequence/seed evaluation is unchanged. No borrow can escape a generated Rust scope; public parameter and result types retain the existing owned-value interface.

The rule covers map/keep/all/any/fold/find/find_index/fold_until, and sum-map producer fusion where the element is an owned Text/record vector. Eager producer trap precedence and short-circuit behavior remain unchanged: no subsequent predicate after early match/break; if a previously eager producer would trap, it must still trap. Numeric/boolean scalar iteration remains unchanged. No arbitrary dataflow rewriting or value reassociation, no raw unsafe code, no borrow/lifetime source language introduced. Runtime allocation failures remain outside the deterministic trap contract. V8 direct state optimization remains separately guarded.

## Example

```text
module app
main = fold ["S" "P" "L"] "" text.concat acc it
```

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl10 expand examples/spl10/main.s10 -o build/borrow.rs
& $compiler --dialect spl10 compile examples/spl10/main.s10 -o build/borrow.exe
& .\build\borrow.exe
```

Prints `SPL` and exits 0. Verify native outputs and exact mapped trap behavior against already frozen V9 before comparing performance. Borrowing is an implementation detail; the user language retains immutable value semantics. Performance varies with ownership escapes, input and workload. The complete authoring surface remains PRIMER_SPL9.txt plus this version flag/extension; no extra grammar instruction is required. Future general-purpose effects, bounded host IO and library tooling need separately verified releases.
