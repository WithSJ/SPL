# SPL3 nominal record milestone (experimental)

SPL3 adds nominal immutable flat records to the existing module/pure-kernel model. The frozen SPL0, SPL1D-r2 and SPL2 module dialects remain distinct; opt in with `--dialect spl3` and `.s3` project files. Module/import/export syntax and path confinement retain SPL2 rules, except the imported file extension is `.s3`.

## Syntax and nominal identity

```text
module app
record Point x i64 y i64
main = Point.with_x Point.new 3 4 8
```

- `record NAME FIELD i64|bool ...` declares a nominal type scoped to its module, 1–8 distinct flat scalar fields. Field ordering is constructor ordering. Record and field names use ASCII identifiers, not reserved words/scalar type names; field names `new` and prefixes `with_` are rejected to keep operation names unambiguous. Each generated qualified operation must fit the 64-character token limit. Record name cannot collide with an import alias. A project permits at most 128 records.
- `NAME.new e1 ... eN` creates a value; arguments evaluate once left-to-right, all fields match declared scalar types. No arbitrary constructor body.
- `NAME.FIELD value` retrieves one scalar. `NAME.with_FIELD value replacement` returns a new same-nominal-type value with that field changed, without modifying the input. The record operand and replacement evaluate once, in that order. The receiver must have exactly the declared nominal type, not merely the same field shape.
- Function parameters/return values infer nominal types across calls, including local record values. Branches must unify to the same type. Flat sequences and tuples still contain only scalars; nested records/record collections are not supported in this first stage.

## Encapsulated explicit module interfaces

```text
module library
record Point x i64 y i64
export record Point
export make i64 i64 -> Point
export x Point -> i64
make a b = Point.new a b
x p = Point.x p
```

A public record type must be explicitly declared `export record NAME` in its defining module before use in a public interface. A caller imports the library as alias `lib` and may use `lib.Point` as an explicit exported signature type, passed/returned by typed exported functions. Record values are opaque across module boundary: external callers use the library's exported constructor/accessor/update functions, not direct generated field ops. The defining module retains local record operations. Different modules' same-name or same-shape records are distinct nominal types. Public record exports without a declaration are rejected. Non-exported records cannot appear in public function signatures.

## Native and diagnostics

Records lower to safe Rust by-value structs with typed scalar fields (no unsafe), preserving nominal identity in the checker before emission. Native main can return a record; display is a stable qualified name and ordered fields, e.g. `app.Point { x: 8, y: 4 }`, then newline. Runtime arithmetic/index trap handling retains project file:line:column mapping and exit101. `check` displays qualified nominal types in signatures. Successful native outputs, negative typing/visibility and legacy regression are the acceptance gate.

SPL3 does not yet introduce Option/Result, pattern matching, nested record/array structures, recursion, general mutable state, general IO/networking, concurrency or FFI. These need future separately versioned verification. No performance or token savings claim is derived from merely adding capability.
