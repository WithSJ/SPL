# SPL1D-r2 language revision

Experimental, standalone pure-kernel front end. The root SPL0 project, frozen SPL1D-r1 compiler, and their contracts are untouched. r2 adds flat aggregate accumulators, fixed product (tuple) types, projection, and immutable sequence updates. No held-out benchmark input, expected result, implementation, or source task was inspected for this revision.

## Syntax and inference

    module := definition (newline definition)*
    definition := NAME NAME* '=' expr
    expr := signed-decimal-i64 | 'true' | 'false' | variable
          | '[' expr* ']'
          | '{' expr expr expr{0..6} '}'
          | unary expr | binary expr expr | ternary expr expr expr
          | known-function expr{declared-arity}
    unary := not | len | sum
    binary := + | - | * | / | % | min | max | < | <= | > | >= | == | !=
            | and | or | at | get | map | keep | any | all
    ternary := if | fold | put

Each nonempty logical line declares a function; # begins a comment to end of line. Bare calls consume fixed arity registered in the first parse pass. Each module is monomorphic; unification resolves types across declaration order and call sites. Every expression, parameter, and return type must be resolved. There are no implicit coercions, default unresolved types, recursive types, recursive functions, nested aggregates, mutable variables, arbitrary effects, or host source escapes.

* Scalar: signed i64 or bool.
* Sequence: immutable flat homogeneous array of scalar values of variable length. Empty literal [] only when element type can be inferred. Input uses borrowed Rust slice; output uses owned Vec. Sequences are eager and value-semantic.
* Product: immutable fixed-size tuple of **2..8 scalar fields**, potentially mixed. Tuple shape and field types follow literal/seed and whole-value constraints; field types may infer from projections/call sites. Rust lowers to a by-value Copy tuple.
* `get VALUE INDEX`: VALUE must resolve to a tuple, INDEX must be a literal integer constant 0..7; actual index < tuple arity is statically required. Dynamic projection is a syntax/type error, not a runtime trap. An otherwise unconstrained parameter's tuple length is not guessed from the maximum projected index; anchor its shape with a literal/call or seed.
* `at SEQ INDEX`: dynamic i64 index; invalid bounds trap.
* `put SEQ INDEX VALUE`: same-length sequence value with selected element replaced. Element scalar type must match. Evaluate sequence expression, then index, then replacement value, then bounds check. Negative/out-of-range traps. The input's value is unchanged.
* `fold SEQ SEED BODY`: SEQ is a flat scalar array; SEED may now be scalar, flat sequence or flat product. BODY must unify with the same type for every iteration. It is a new immutable state; lexical `it`/ `acc` refer to item/prior state. Empty sequence returns seed. Tuple arity cannot change; sequence element type cannot change, though BODY can return differently sized bounded literals or sequence values. The language has no concatenation, append, recursion, range generation or other unbounded growth primitive.

Arithmetic is checked signed i64; no silent wrap. Equality is scalar-only. `and`, `or`, `if`, `all`, `any` short-circuit. Normal expression operands and eager tuple fields evaluate once, left-to-right. Product field projection first evaluates the entire product expression (including traps in fields not selected). Lexical scopes for map/keep/all/any bind `it`; fold also binds `acc`; nested folds shadow both, while inner maps may read an outer acc.

## Safe native code generation

Emitted Rust uses std only, `#![forbid(unsafe_code)]`. Function f_NAME exports Rust i64/bool, borrowed &[T] array inputs, owned Vec<T> array outputs, by-value scalar tuples. Calls respect this ABI; functions cannot take nested aggregate fields.

Fixed tuple fold state uses Copy values without per-step heap allocation. Direct array identity BODY acc moves its owned state. Direct state update BODY `put acc INDEX VALUE` moves the existing Vec allocation after computing INDEX and VALUE (which may read the old acc), checks bounds, and updates one owned element, rather than cloning each iteration. General value-semantic array updates allocate/copy, and a body returning a literal sequence can allocate each iteration. Map/keep producers materialize except the r1 safe sum fusion, preserving eager trap order. No broad memory or speed guarantee for arbitrary nested traversals or massive host-provided slices.

The parser limits source to 128 KiB, 128 definitions, 16 function parameters, nesting descent 48 beyond root, token length 64, literal sequence length 4096, and tuple arity 2..8. Occurs checks walk type graphs iteratively. The native CLI has a bounded compiler/run timeout; it is not an adversarial execution sandbox, and resource exhaustion can abort. r2 does not implement SPL0 process-return semantics, restricted path policy, or general I/O.

## CLI and ABI

    python -B spl1d.py check FILE.s1
    python -B spl1d.py expand FILE.s1
    python -B spl1d.py run FILE.s1

check prints inferred function signatures (array type [T], product type {T T ...}) and rejects ambiguous or mismatching definitions exit 1. expand emits deterministic safe Rust to stdout. run expects a zero-argument main expression and builds native optimized Rust in a temporary directory (Windows GNU toolchain, Edition 2021). Prints scalar decimal or lowercase bool, array Rust debug list syntax, or tuple Rust debug product syntax, plus newline, exit 0. Arithmetic/bounds traps exit 101; stderr trap[KIND] at LINE:COL. Compiler/static errors exit 1 with diagnostic. Exact CLI version/dialect is identified by frozen folder and SHA256SUMS.txt, not a source version header.

## Promotion policy

Independent blind gate still required. The new language is not yet an alternative production compiler. Keep the r1 and SPL0 frozen. If supported workloads and source/actual amortized token budgets independently pass, integrate via a versioned, pure typed-IR module boundary, not through syntax substitutions or hidden task-specific opcodes. Preserve and separately test SPL0 semantics and runtime tooling. Treat Python brevity as a separate serious competitor; no general all-language superiority is inferred.
