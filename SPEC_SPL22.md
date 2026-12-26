# SPL22 bounded insertion-ordered dictionaries (candidate specification)
SPL22 is a new explicitly selected canonical dialect (.s22). SPL20 and optional compact SPL21 remain unchanged; SPL22 inherits safe checked prefix syntax, typed module/project boundaries, finite float vectors, explicit host transform and R4 A+C+B refinements. Native Windows GNU build uses local rustc. Both `spl --dialect spl22` and `spl --refine --dialect spl22` select the same dictionary lowering; manifest dialect spl22, matching .s22. Compact V21 declaration/type aliases are not part of SPL22.

## Types and operations
A dictionary type is `dict T`, where T is i64, bool, finite f64, text or visible nominal record. Dictionaries can be function parameters/returns, local values, if branch values and loop/fold state. They are never nested in another dictionary, vector, tuple, record, Option or Result, and dictionary values cannot be these aggregate types except the previously supported nominal record itself. An inferred dictionary element type must resolve uniquely; unsupported/ambiguous forms rejected. Public nominal types require correct module visibility/export. The dict namespace/type word is reserved in new mode; older namespace usage remains valid.

| Expression | Result |
|---|---|
| dict.empty CAP | dict T; CAP signed i64 0..65536 runtime checked |
| dict.get D KEY | opt T; missing None |
| dict.has D KEY | bool; membership without an owned payload |
| dict.len D | i64 current number of entries |
| dict.keys D | [text] ordered owned keys |
| dict.values D | [T] ordered owned values |
| dict.set D KEY VALUE | dict T; replaces existing, adds new if capacity permits |
| dict.set_if_room D KEY VALUE | same but absent key at full capacity returns unchanged D |

All operands are eager and evaluated exactly once left-to-right as existing expressions, including ignored no-op value. Key is text, exact UTF-8 equality, empty keys allowed; no normalization/case coercion. First insertion determines order; replacing does not move entry. Strict set of new key at full cap and empty capacity outside range trap limit at original source span. Replace existing at cap succeeds. No-op absent full has no additional trap of its own; operand traps still propagate. No removal, implicit dict iteration or arbitrary nesting. Entry cap is not a global memory/time quota.

Source immutable: updates return dictionary values, old aliases/locals unaffected. Native ordered vector shares immutable Arc key allocation with internal HashMap lookup; random internal hash order never exposed. Generated map params borrowed as &SplDict<T>, owned returns/escapes clone when required; no external stable binary ABI or FFI. External native Rust callers passing f64 (including dict values) must supply finite values, as previous dialect. Native main dictionary prints ordered Debug list [(key, value), ...] and host LF; map is not Text output. Direct checked same-local owned accumulator dict.set or dict.set_if_room in fold/fold_until/while may consume state only after key/value evaluation, with exact original cap/trap semantics, no broad source mutation.
 
Limits and safety: all previous module/source/host/vector/fuel caps apply. No arbitrary fs/network/process/FFI operations, no process-wide allocator quota. Trusted local toolchain and invocation-root path policy as previous versions. Dictionary hash/index has storage overhead, very small keysets may favor linear vectors; measured performance depends on workload.

Candidate verification is tracked separately from this specification; do not infer production readiness or universal token/speed improvement. Update separate Human Guide and AI Reference after full native gates.

