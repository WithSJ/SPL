# SPL4 structured-error milestone (experimental)

SPL4 adds typed, explicit optional values and recoverable results with a closed Error type to the previous pure-kernel/module/nominal-record model. Opt in with `--dialect spl4` and `.s4` project files. No change to earlier dialect source semantics. Module, nominal records, import/export and path policies remain as in SPL2/SPL3.

## Types and public interfaces

- `opt T`: either Some(T) or None. `res T`: either Ok(T) or Err(Error). `T` is initially `i64`, `bool`, or an explicitly visible nominal record type. No nested optional/results, arrays/tuples of ADTs, or ADT payloads of sequences, tuples or Error in this stage.
- `error`: a closed, non-forgeable set of `Zero`, `Overflow`, `Index`. `error.zero`, `error.overflow`, `error.index` create these explicit values; `error.code e` returns stable i64 1, 2, 3 respectively. There is no conversion from arbitrary integers to Error.
- Public signatures use `opt i64`, `res Point`, `res alias.Point`, `error`, as applicable; public nominal record visibility follows SPL3. Type inference must resolve payload type; a lone `opt.none` or `res.err` needs context or explicit public signature. No silent default type.

## Tags and exhaustive matching

Prefix forms:

- `opt.some VALUE` creates Some; `opt.none` creates None.
- `res.ok VALUE` creates Ok; `res.err ERROR` creates Err.
- `opt.match VALUE SOME_EXPR NONE_EXPR` is exhaustive. Evaluate VALUE once, then only the selected branch. In SOME_EXPR, lexical `it` refers to the Some payload; NONE_EXPR keeps the enclosing scope (no new payload binding).
- `res.match VALUE OK_EXPR ERR_EXPR` is exhaustive. Evaluate VALUE once, then only the selected branch. In OK_EXPR lexical `it` refers to successful payload; in ERR_EXPR it refers to the closed Error. The result types of both branches must unify, even when one branch never runs.
- The `opt`, `res`, `error`, `try` namespaces are reserved only in SPL4; previous dialects do not gain these operations.

## Recoverable operations (no exceptions)

`try.add`, `try.sub`, `try.mul`, `try.div`, `try.rem` take two i64 operands and return `res i64`. `try.at SEQUENCE INDEX` returns `res` of the sequence's scalar type. Arithmetic overflow returns Err(Overflow), zero divisor Err(Zero), invalid index Err(Index). Operands evaluate once, left-to-right, before performing the operation. Recoverability covers only that explicitly named operation; a trap while evaluating an operand remains a real trap. Existing `+ - * / % at` continue to trap on failed checks; no automatic exception-catching, thrown errors or global recovery.

```text
module app
main = res.match try.div 42 0 it error.code it
```

Native output `1`, exit0. Another example: `main = opt.match opt.some 41 + it 1 0` prints 42. Main returns a value using the same printing rule as SPL3; optional and result tags are represented by stable Debug `Some(...)`, `None`, `Ok(...)`, `Err(Zero|Overflow|Index)`.

## Build

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl4 check examples/spl4/main.s4
& $compiler --dialect spl4 compile examples/spl4/main.s4 -o build/recoverable.exe
& .\build\recoverable.exe
```

The compiler lowers typed Option/Result to safe standard Rust values and checked operations. This is not a general effect system, generic user-defined Result error type, full exception runtime, arbitrary I/O/networking, concurrency, FFI, recursive general-purpose language, or resource sandbox. Checked native outputs, branch laziness, rejection of unresolved/incompatible payloads, unchanged old dialect regression, and independent benchmarks are required before any expansion. No efficiency claim solely from new features.
