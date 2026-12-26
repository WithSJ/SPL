# SPL6 flat bounded vector and short-circuit search milestone (experimental)

SPL6 adds owned immutable text/nominal-record vectors, bounded growth operations and generic short-circuit searches to prior checked modules, nominal records, structured errors and UTF-8 text. Opt in with `--dialect spl6` and `.s6` files; previous dialects remain independently frozen.

## Flat collection types and semantics

`[T]` is a homogeneous flat vector whose T may be i64, bool, text or a visible nominal record type. Source literals `[e1 e2 ...]` evaluate elements once, in order. Empty literals require type context. Public signatures `[text]`, `[Point]`, `[alias.Point]` are allowed with the existing explicit nominal type visibility rules. Old `[i64]` and `[bool]` remain compatible. Nested vector, tuple, Result/Option or Error elements are not supported; vectors cannot be record/tuple fields or Option/Result payloads in this revision.

Sequence parameters are typed borrowed slices in generated Rust; returned values are owned vectors. Value semantics and immutable update preserve caller values. Text/record element types retain their identity: different nominal record types do not unify. Existing `len`, `at`, `put`, `map`, `keep`, `all`, `any`, `fold`, `try.at` extend to all permitted flat element types. `sum` still requires i64; equality retains its old scalar-only behavior, and text comparisons use text.eq/etc. Predicates and fold body bind lexical `it`; fold `acc` retains same resolved state type. `map` can return any permitted flat element type, not another vector/tuple/ADT. `try.at` returns `res T` or Err(Index) and does not catch operand traps.

## Bounded operations (prefix)

- `vec.push SEQ VALUE`: immutable same-element-type vector with one appended element.
- `vec.concat LEFT RIGHT`: same-element-type concatenation preserving order.
- `vec.repeat VALUE COUNT`: same value repeated COUNT times, owned value clones as needed; count must be nonnegative i64 and within the element cap.
- `text.split TEXT DELIMITER`: `[text]`, exact delimiter, preserve empty fields for nonempty delimiter. When delimiter is empty, split into Unicode scalar text elements (empty input gives empty vector), not bytes or grapheme clusters.
- `text.join TEXT_VECTOR DELIMITER`: concatenate strings in order with delimiter between values; empty vector yields empty text. This does not impose a text-byte or aggregate heap quota.
- `vec.find SEQ PREDICATE`: returns `opt T` containing first matching value, or None. `vec.find_index` similarly returns `opt i64` with zero-based index. Both evaluate a sequence value once, bind `it` to each examined element, and stop immediately at the first true predicate; subsequent predicates are not evaluated (including traps they would have raised). No match over empty returns None. The predicate must be bool. This is a general operation, not a hidden special case; it differs intentionally from fold that always visits every item.

Vector length cap = **65,536 elements** for vector growth/repeat/split; source literal limit remains 4096 elements. If cap exceeded or repeat count negative, trap[limit] with mapped source file:line:column, exit101, rather than allocate a larger vector. Operand expressions are evaluated once left-to-right; operand traps still propagate. Map/keep/put preserve or reduce length, so they do not extend beyond bounded sequence input. This is an element-count bound, not a total heap quota: individual text values can grow. Earlier dialects do not gain these operations or changed bounds.

## Example

```text
module app
main = vec.find [1 0 5] or == it 1 == / 1 it 1
```

Native output `Some(1)` and exit0. The second item's predicate would divide by zero; it is never evaluated because the first item matches. Build/run:

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl6 check examples/spl6/main.s6
& $compiler --dialect spl6 compile examples/spl6/main.s6 -o build/search.exe
& .\build\search.exe
```

SPL6 remains experimental: flat homogeneous vectors only, no general generic types, nested aggregates, maps/dictionaries, arbitrary IO/networking, concurrency or resource sandbox. Native results and previous-version compatibility must pass independently; token and runtime efficiency must compare equivalent algorithms (including short-circuit behavior), not extrapolate from features alone.
