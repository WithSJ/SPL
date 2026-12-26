# SPL9 conventional lexical scope (experimental)

SPL9 is a versioned authoring/scoping refinement of SPL8 with its safe ownership optimization. Opt in using `--dialect spl9` and `.s9` project files. Other grammar, checked types, bounded collection/control operations, effects restrictions and diagnostics remain as in prior specifications. No previous frozen dialect admits this new shadowing behavior.

- Same-module functions have unique names and declared arities. Parameters within a function must have distinct names, but may now share a name with any same-module function (including their own). Bare name resolves the current lexical parameter/iterator/state binding first. A variable consumes no arguments; trying to write a bare shadowed call with following arguments is rejected as trailing tokens, not dispatched ambiguously.
- `self.NAME` is the explicit qualified call to any function declared in the current module, including private, forward and zero-argument definitions. It uses that local function's declared arity independent of parameter names and cannot be supplied by an import. Unknown self names are rejected. A recursive call through self is still rejected by the checked call-DAG rule.
- `self` is a reserved import alias and local record namespace only in SPL9; a project cannot spoof the local qualifier with an external file or record. Other qualified calls still resolve direct declared imports/record or builtin operations according to their visibility. Dotted declaration/parameter names, duplicate declarations/parameters and reserved it/acc parameter names remain errors. Lexical iterator `it`/state `acc` behavior is unchanged.
- Loader resolves self qualifiers directly to collision-free checked local symbols; parameters are independently alpha-renamed. No textual source substitution or host code escape. Previous versioned parsers (SPL1D-r2 through SPL8) retain the original same-module function/parameter collision rejection, even in functions that did not call the colliding name. The original SPL0 language has its own specification.

Example:

```text
module app
add a b = + a b
f add = + add self.add 1 2
main = f 4
```

`main` prints 7, exit0. `f`'s bare `add` is its parameter; `self.add` always calls the declared two-argument function. No special-case name selection in the compiler.

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl9 check examples/spl9/main.s9
& $compiler --dialect spl9 compile examples/spl9/main.s9 -o build/scope.exe
& .\build\scope.exe
```

`PRIMER_SPL9.txt` is a compact standalone authoring reference for supported SPL9 surface. It must be validated by independent cold-context generation before claiming reduced total model usage, and does not extend the grammar.
