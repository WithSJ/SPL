# SPL23 (candidate): SPL22 plus `let`

SPL23 is an explicitly selected dialect (`--dialect spl23`, manifest `dialect
spl23`, sources `.s23`). It is SPL22 plus one expression form. SPL20, SPL21 and
SPL22 are unchanged.

## let

```text
let NAME VALUE BODY
```

- `VALUE` is evaluated once, eagerly, before `BODY`, exactly like a function
  argument; its traps happen there even if `BODY` never uses `NAME`.
- `NAME` is visible only inside `BODY`. It follows parameter rules: a plain
  identifier that is not reserved (`it`, `acc`, `true`, `false`, operators,
  built-ins such as `len` or `get`, and `let`), always a bare value that takes
  no arguments, and it shadows functions, parameters and outer `let` names.
- `VALUE` cannot see `NAME` (no recursion). `let` nests: `let a 1 let b + a 1 b`.
- The result is `BODY`'s value; any type that a parameter may have is allowed.
- Branches stay lazy: a `let` inside an untaken `if` branch is not evaluated.
- `let` is reserved in SPL23 and cannot name a function, parameter or binding.

Example: a helper function whose only purpose was to name an intermediate
value disappears.

```text
# SPL22
hitb b q r = self.hitd b - f.mul b b - q f.mul r r
hitoc oc d r = self.hitb c.dot oc d c.dot oc oc r
# SPL23
hit oc d r = let b c.dot oc d let disc - f.mul b b - c.dot oc oc f.mul r r self.hitd b disc
```

Lowering: `{let v=VALUE;BODY}` in the generated Rust; owned text, records and
vectors are cloned on reuse exactly like parameters. All SPL22 limits apply;
`let` counts toward the expression depth limit.
