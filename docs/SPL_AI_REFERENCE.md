# SPL — AI Reference
**Target: canonical V20, .s20; v0.2.5 examples / v0.2.0 language; reference revision 11.**

SPL is pronounced “Spell”; branding only. Write valid checked source from this version, not speculative syntax. Optional V21 compact dialect is experimental; refinement is verified; select V20 unless the task explicitly requests V21 or V22. Optional dictionary profile only for V22. Do not invent imports, coercions, floating literals, effect APIs or operators. Resolve every type and arity. Use explicit recovery where needed. Prefer simple safe code, verify actual native behavior, preserve existing artifacts.

**Context selection:** always load CORE and relevant profiles below; include SEQ/CONTROL, ADT, TEXT, FLOAT, HOST/PROJECT and STDLIB (record rules are in CORE) only as required by the task. For uncommon boundary details consult matching frozen SPEC_SPL*.md rather than guessing. This is a sectional organization of the verified V20 primer (not a claim that reduced context preserves independent authoring reliability in every task).

## CORE (always load)
SPL20 (.s20), checked prefix expressions, one definition/line. Bare CLI is historical spl0; select explicit dialect. CLI: spl --refine --dialect spl20 check|deps|expand|compile ENTRY.s20 [-o OUT.rs|OUT.exe]. Compile requires root main, emits native Rust (local rustc+GNU target/linker); check/expand no rustc.
MODULE: first module NAME; metadata before defs: import a path.s20 (invocation-directory-relative plain file, no links; from project root, entry src/main.s20 importing src/helper.s20 uses import h src/helper.s20, NEVER import h helper.s20 unless the helper is in the invocation root), record P x i64 label text, export record P, export f T T -> T. Function f x y = EXPR. # comments outside strings. Arity-known prefix calls, no precedence/comma/parens. Bare parameter shadows local func; self.f calls current module even private/forward, a.f imported explicit export only. No recursion/cycles/duplicate module/function/alias/import/params. it/acc reserved; monomorphic inference, unresolved type error. Explicit export types seed constraints.
TYPES: i64 signed, bool true/false, immutable UTF8 text, finite binary64 f64; [T] flat homogeneous i64/bool/text/f64/nominal record; {i64 bool ...} tuple 2..8 scalar fields; nominal P/alias.P (export record P needed in public API); record 1..8 i64/bool/text fields only; P.new fieldvals, P.x p, P.with_x p val immutable. Imported records opaque; use public functions. opt T/res T payload i64/bool/text/f64/record or one flat [T], closed error. No nested vectors/tags, recursive types or vector/ADT/tuple/record as record fields. Text record owned when escaping, read-only borrowing.
EXPR: decimal signed i64, quoted Unicode text escapes \\,\",\n,\r,\t only; # allowed in strings; unescaped controls/newline invalid. [e ...] vector, [] inference; {e ...} tuple; get tuple literal_index. All operands eager once left-to-right except lazy cases below; no coercion.
NUM: binary + - * / % min max < <= > >= == != and or, unary not, if cond yes no lazy; and/or short-circuit. Arithmetic checked i64, traps overflow/div-by-zero, division truncates toward zero. Equality scalar i64/bool.
BOUNDS: per-module source128KiB/total1MiB, modules32/funcs128/records128, params16, expr depth48, token64 chars; decoded text literal max4096 bytes; vector literal max4096, growth/range/split cap65536. Reserved namespaces opt/res/error/try/text/vec/loop/self/float; explicit direct imports. No arbitrary IO/network/process/FFI/concurrency/unbounded recursion or process-wide sandbox/quota. Trusted toolchain/PATH.

## Optional REFINE profile (load for refinement internals)
Release version: explicit spl --refine --dialect spl20 --version or spl21; bare spl --version is spl0; bare --refine --version rejects. Release: spl --refine --dialect spl20|spl21 check|deps|expand|compile ENTRY; spl --refine project check|deps|build|test [MANIFEST.project]. Manifest selects dialect. V20 canonical syntax unchanged; V21 optional accepts original + compact forms, .s21; no new semantics. Roots: invoking CWD, never importing file/manifest parent. No optimizer syntax. Windows serialized command line limit 32767 UTF16 units incl NUL, actual executable + quoted/escaped args; distinct from byte/logical bounds. Check exact diagnostics/exit status on the released compiler. See release gate and optional V21 historical profile below.

## Optional SPL22 dictionary profile (load only for explicit .s22)
# SPL22 optional bounded ordered dictionaries

Use only if project explicitly requests spl22/.s22 and has compatible compiler
v0.2.0 prerelease. Canonical SPL20 remains recommended; SPL21 optional compact
aliases/declarations are not SPL22 syntax. Both spl --dialect spl22 and
spl --refine --dialect spl22 use the dictionary lowering; manifest dialect spl22.
Project import paths remain invocation-root-relative.

TYPE: dict T, T=i64/bool/finite f64/text/visible nominal record, inferred
element type uniquely resolved. Parameters, returns, local values, if branches,
fold/loop state supported. No nested dict/vector/tuple/record/opt/res containing
dict, no aggregate dictionary payload except nominal record. Public record
visibility required. dict namespace/type word reserved only new dialect.
OPS: dict.empty CAP -> dict T (signed i64 runtime 0..65536); dict.get D KEY
-> opt T (missing None); dict.has D KEY -> bool; dict.len D -> i64;
dict.keys D -> [text]; dict.values D -> [T]; dict.set D KEY VALUE -> dict T;
dict.set_if_room D KEY VALUE -> dict T (new absent key at full cap returns D).
All key text exact UTF8 equality, empty allowed, no normalization/coercion.
First insertion order preserved; replace does not move. keys/values owned,
ordered vectors. Strict set of absent full key or invalid empty cap traps
limit at original source span; replace at cap succeeds. No-op set_if_room
still eagerly evaluates D, KEY, VALUE exactly once left-to-right; operand
traps propagate. No remove, implicit map iteration, arbitrary nesting.
Updates immutable; old aliases unaffected. Internal ordered vector plus
Arc key allocation with HashMap lookup; random hash order never exposed.
Generated params borrow &SplDict<T>, owned returns/escapes clone if needed;
no stable external ABI/FFI. External raw Rust f64 dict values finite.
Main dict prints ordered Debug [(key,value), ...]+LF, NOT text file output.
Direct same-local accumulator optimization in fold/fold_until/while only
consumes after key/value eval; source immutability unchanged.
Entry cap does not bound total memory/time, prior limits still apply.
Small keysets may prefer linear vectors; measure workload rather than assume.

Example from new project root, with src/main.s22:
module app
main = dict.values dict.set_if_room dict.set dict.set dict.set dict.empty 2 "a" 1 "b" 2 "a" 9 "c" 3

Expected output [9, 2] LF; full capacity leaves absent c out, replacement a
retains original position. Use starter assets/dict-project (copy, do not
overwrite) and check native behavior. See exact release SPEC_SPL22.md for
uncommon boundaries.
## Feature profiles

### SEQ
SEQ: len s, sum i64seq; at s i, put s i x checked bounds immutable; map s expr, keep s pred, all s pred, any s pred bind it (element), all/any short-circuit; fold s seed body binds it+acc, visits all unless trap, same-type state; empty returns seed. vec.push s x, vec.concat a b, vec.repeat x n; vec.find s pred -> opt T, vec.find_index s pred -> opt i64 stop first true. vec.fold_until s seed break body evaluates seq then seed, tests break with it/acc before body; true returns current acc. vec.range start end half-open ascending i64, end<=start empty. vec.slice s start count -> res [T], nonnegative in bounds, checked addition, end-at-len empty valid, else Index; owned copy. Growth/range/split max65536 elements (negative repeat limit trap); vector literal max4096.

### CONTROL
CONTROL: loop.while fuel seed pred body eval fuel then seed, reject fuel outside 0..1000000; acc bound in predicate/body, outer it retained; false returns acc even at fuel0, true+fuel0 traps limit before body; otherwise update/decrement; nested scopes shadow corresponding binders.

### ADT
ADT: opt.some x, opt.none inferred, opt.match opt some none lazy it only present arm, none inherits outer it. res.ok x, res.err error inferred, res.match res ok err lazy it=T/Error. Both arm types equal. error.zero/overflow/index/invalid_text consts, error.code e=1/2/3/4. try.add/sub/mul/div/rem a b -> res i64, try.at s i -> res T; own op recoverable, operand traps propagate.

### TEXT
TEXT: text.concat a b; text.len s Unicode scalar length; text.bytes s; text.eq/contains/starts/ends a b exact, no normalization. text.from_i64 n, text.from_bool b. text.at s i -> res i64 codepoint; text.slice s start count -> res text scalar offsets (negative/OOB Index, zero at end valid); text.parse_i64 s strict -?[0-9]+ ASCII (InvalidText malformed, Overflow out-of-range); text.is_blank_ascii s, text.trim_ascii s only space/tab/LF/CR. text.split s delim -> [text], empty delimiter scalars (empty=>[]), nonempty preserve empties; text.join texts delim -> text. len text.split fused count same limit/traps. Literal max4096 decoded bytes.

### HOST
HOST: main = EXPR / main args = EXPR ([text]) / main args input = EXPR ([text],text). App flags [--input PATH] [--output PATH] [-- PAYLOAD...] input required only arity2, output only text return new file exact bytes; otherwise text raw/other Debug or display plus LF. Args64,4096 bytes each/65536 total, strict UTF8 input/rendered output1MiB; BOM/NUL data. Relative plain file paths within trusted root, no links/reparse/overwrite. Exit0, usage/path2, IO/size/existing output3, language trap[K] at FILE:LINE:COL exit101.

### PROJECT
PROJECT: spl --refine project check|deps|build|test [MANIFEST.project], default spl.project. Lines spl-project 1 / dialect spl20 / entry src/main.s20 / output build/app.exe / test NAME / input fixtures/data.txt (optional) / arg PAYLOAD (repeat literal remainder, arg alone empty) / stdout fixtures/expected.txt / stderr fixtures/err.txt (optional empty) / exit 0 (optional) / end. Repeat <=32 cases. Exact bytes+exit; no shell. Fixtures outside build, plain relative slash paths. Build refuses existing EXE; test builds own temporary EXE, runs and cleans it. Host and project bounds apply. Optional stdlib see STDLIB_QUICK.txt.

### SPL18 internal
SPL18 internal direct Text-parameter calls borrow immutable text; public ABI owned String wrapper, owned escapes materialize; no syntax/semantic change.

### FLOAT SPL19
FLOAT SPL19 finite binary64 f64 scalar, typed f64/opt f64/res f64, same-type fold/loop state; no literals/tuples/record fields or implicit operators. float.parse text -> res f64 strict signed ASCII decimal/exponent, malformed InvalidText, nonfinite Overflow; float.from_i64 i64 -> f64 rounded; float.to_i64 f64 -> res i64 trunc, -2^63<=x<2^63; float.to_text f64 -> text roundtrip incl -0; float.add/sub/mul/div a b -> res f64, nonfinite Overflow, div +/-0 Zero; float.eq/lt/le/gt/ge a b -> bool; float.neg f64 -> f64. IEEE rounding/subnormal/signed underflow accepted; not exact decimal currency. External raw Rust ABI finite f64 precondition; no FFI. float namespace/f64 record reserved.

### SPL20 flat
SPL20 flat finite [f64] and opt/res [f64] allowed. float.sum [f64] -> res f64, fully eager seq then left-to-right IEEE additions from +0; first nonfinite Overflow, operand traps propagate first; no implicit ordinary sum, nested data or float record fields. Same cap65536 and checked vector operations. Public raw Rust ABI finite all elements required.

## Precision and safety notes (load as appropriate)

- Library check/expand can work without main; deps resolves the module graph, not function-body types. Native compile requires root main, which cannot be exported. Metadata precedes definitions; use one definition per line and spaces between lexical tokens (including distinguishing subtraction from a negative literal).
- Plain ==/!= applies only to i64/bool, not whole text, record or f64 values. Use text.eq, float.eq or fieldwise record comparison. Exported nominal type visibility does not export its constructors/accessors; supply explicit public factory/accessor functions.
- float.parse uses strict ASCII grammar [+-]?(digits[.digits*]?|.digits)([eE][+-]?digits)? with exponent digits mandatory and at least one mantissa digit. No whitespace, separators, NaN/Inf. Syntactically valid nonfinite -> Overflow; malformed -> InvalidText. float.div by +0 or -0 -> Zero. float.sum empty -> Ok(+0), first nonfinite -> Overflow, fully eager operand traps precede sum.
- Runtime paths: ASCII [A-Za-z0-9_.-] plain component, total <=512 UTF-8 bytes; reject empty, leading/trailing dot, spaces, parent traversal, absolute/drive/UNC, colon/ADS/device names and reparse points/symlinks/junction. Existing parents required; input must be regular; output create_new refuses existing file, exact bytes without newline. Failed write can leave partial newly created output. Not hostile concurrent filesystem sandbox; input hardlinks not universally prevented. Trust local root/toolchain/PATH.
- Project manifest v1 <=64KiB UTF-8 (optional BOM); blank/full-line # comments. Resolve ALL paths from current working project root, not importing source file or manifest parent. Entry src/main.s20 and sibling src/helper.s20 require import h src/helper.s20 when invoking from project root. If standalone cwd is src, that is a different root and import h helper.s20 becomes correct. Plain relative slash components, fixtures outside build/, output build/NAME.exe. Compare exact stdout/stderr/status. stdout <=1MiB+LF, stderr <=1MiB, aggregate expected fixtures <=16MiB, timeout30s per own child. Test builds/runs/cleans only its temporary executable, no shell. Existing output refused. No registry/network/download.
- Check/deps/expand do not invoke rustc. Compile/build/test require edition-2024 Rust compiler + matching GNU target/linker (Windows x86_64-pc-windows-gnu or verified Linux x86_64-unknown-linux-gnu). Verified rustc 1.100.1. No Python dependency for native compiler. No arbitrary IO/network/process/FFI/concurrency, no global memory/time quota or broad sandbox.
- SPL18 borrowing is internal; ordinary values remain immutable and escaped text owned; public Rust ABI callers must supply finite f64 values/elements. Not general FFI.

## Minimal module example

~~~text
module app
main = + 20 22
~~~

Check, expand, compile then execute from the project root:
~~~powershell
spl --refine --dialect spl20 check main.s20
spl --refine --dialect spl20 expand main.s20
spl --refine --dialect spl20 compile main.s20
.\build\app.exe
~~~

## Root-relative path example (load for multi-module/project tasks)

Assume CWD=my-project, with src/main.s20, src/helper.s20, fixtures/stdout.txt and spl.project. In main:

~~~text
module app
import h src/helper.s20
main = h.double 21
~~~

src/helper.s20:
~~~text
module helper
export double i64 -> i64
double n = * n 2
~~~

spl.project:
~~~text
spl-project 1
dialect spl20
entry src/main.s20
output build/app.exe
test rooted
stdout fixtures/stdout.txt
end
~~~

Expected stdout fixture bytes are 42 LF. Always keep CWD=my-project for spl --refine --dialect spl20 check src/main.s20, deps and spl --refine project check/deps/test. Nested manifest manifests/nested.project does not change root; invoke spl --refine project test manifests/nested.project from my-project, with the same root-relative paths.

Wrong: import h helper.s20 in src/main.s20 from my-project, unless helper.s20 actually exists at root. Never infer sibling-relative imports. Standalone CWD=my-project/src may use entry local.s20 with import h helper.s20, but that is a DIFFERENT invocation root. Synthetic checks validated root check/deps/test, nested-manifest test, incorrect path rejection and standalone native output42. A/B author drafts are unchanged.

## Packaged V20 finite-mean example

src/stats.s20:
~~~text
module stats
export mean [f64] -> res f64
export value text -> f64
value s = res.match float.parse text.trim_ascii s it float.from_i64 0
mean xs = res.match float.sum xs float.div it float.from_i64 len xs res.err it
~~~

src/main.s20:
~~~text
module app
import m src/stats.s20
main args input = res.match m.mean map text.split input "\n" m.value it float.to_text it text.concat "error=" text.from_i64 error.code it
~~~

Actual fixture example output 2.8333333333333335. Malformed input fallback0 is application policy. Root module main is the native entry; other exported functions have explicit typed interfaces. See packaged examples/projects/finite-mean/spl.project for fixture manifest.

## STDLIB profile (optional)
Optional pure SPL20 matching modules: copy needed stdlib20/*.s20 under project root, import alias stdlib20/name.s20. No implicit imports; count library/ref bytes separately from app source.
math.s20: checked_abs i64 -> res i64 (MIN overflow); sign i64 -> i64; clamp value lo hi -> opt i64, reversed None; in_range value lo hi -> bool inclusive; checked_square i64 -> res i64; checked_pow base exp -> res i64, negative Index, 0^0=1, checked overflow; safe_div_default a b fallback -> i64.
seq.s20: checked_sum/product [i64] -> res i64 first overflow L->R, empty identity0/1; min_value/max_value -> opt i64; find_index_i64/text seq target -> opt i64 first exact; count_i64/text seq target -> i64.
strings.s20: is_blank/trim_ascii text (space/tab/LF/CR only, no scalar-split cap), nonempty_lines text -> [text] LF/drop only empty (vector cap); parse_or text fallback -> i64 strict decimal; ends_with text suffix -> bool exact.
See STDLIB.md for detailed interfaces, limitations. No arbitrary file/network/process operations.

## V21 OPTIONAL EXPERIMENT profile (do not load for V20)

V20 is the recommended canonical dialect; explicitly select it. V21 structural prototype is opt-in and experimental, not recommended for general authoring; no new capability or semantic change. Only if specifically asked to evaluate V21, use --refine --dialect spl21, .s21 files, manifest dialect spl21. Consult frozen SPEC_SPL21_COMPACT.md and PRIMER_SPL21.txt. Do not automatically convert V20 sources.

- Same types/operations and checked semantics. Optional inline public function: pub f x int -> int = + x 1, equivalent to canonical export and definition. pub record R field TYPE combines record declaration/export; int/float aliases mean i64/f64 only in type context (not expression identifiers).
- Extensionless import is allowed only for basenames without extension; .s21 is appended at the project-root-relative path. Explicit .s21 accepted; other extensions rejected. **Still root-relative, NEVER relative to importing file.** All earlier path restrictions apply.
- Synthetic example tested: CWD project root, src/main.s21 contains module app, import h src/helper, main = h.double 21; src/helper.s21 contains module helper, pub double n int -> int = * n 2. project manifest dialect spl21, entry src/main.s21, same stdout fixture. Direct check/deps succeeded; native manifest test 1/1 PASS. Wrong import h helper rejected from root; from src as new standalone CWD it compiled and printed 42.
- Technical native validation is not independent authoring validation. Fresh A/B scored 65/105 each, both authors misunderstood root-relative imports; raw code tokens reduced 9.5% but cold total savings just 0.14% in that comparison. Historical first drafts remain unchanged; compact syntax remains experimental. Root-path examples here are separately tested synthetic docs. Retain explicit V20 selection.
- Historical standalone prototype compiler SHA256 6CC1AF3892D558E5791F1A8A0EF9762BAD2F9CBF5444D89034196606E547C04B.

## Authoring / verification protocol

- Choose exact released dialect; use matching core/reference, include only relevant profiles and optional stdlib. No untested syntax, implicit effects or speculative capabilities.
- Check all modules/interfaces; implement explicit error recovery; test normal, invalid, limit, overflow and empty cases. Verify actual native executables and exact stdout/stderr/status before claiming behavior. Keep original frozen inputs immutable, distinguish toolchain/environment errors from source errors, and document limitations.
- Count actual tokenizer source and task/reference overhead, not characters alone; compare equivalent semantics and independent native workloads. Do not claim universal token savings, speed, memory safety sandboxing or production readiness.

Source of truth: frozen V20 PRIMER_SPL20.txt (SHA256 F557968A99E9C7542713FC4A6FD51D97D86B685961EC072A603E5E1610AB118F), detailed versioned SPEC_SPL*.md, SPEC_SPL12_PROJECT.md, README_FIRST.md, STDLIB.md. Historical baseline compiler SHA256 7492BE2699763E7C42B565DB943A5CE2F3CFD4549A3D028DEB4A58D595AAF060. Historical R4 release compiler SHA256 7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.. This reference organizes the frozen grammar and clarifies boundaries without changing language. Do not adopt future syntax until verified.

## Historical v0.1.0 R4 version and verified refinement

**v0.1.0 compiler**, used unchanged through v0.1.2 distribution, is experimental; SPL20 and SPL21 identify
language dialects, not software versions. Compiler SHA-256:
7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.
V20 is recommended: explicitly use spl --refine --dialect spl20, or
spl --refine project with a spl20 manifest. Bare spl --version reports the
historical spl0 front end; bare --refine --version is rejected.
Optional V21 compact forms (including original canonical forms) are selected
with --refine --dialect spl21 and .s21 files, or a spl21 project manifest.
No semantic migration or new syntax is required for V20.

The release's implementation-only refinements cover immutable record borrowing,
vector push and len/keep optimization. They preserve language behavior, not
unconditional performance improvement. Inline static diagnostic source-column
mapping is corrected. On Windows, the project test runner preflights the actual
serialized command line against 32767 UTF-16 code units including terminating
NUL (executable, spaces, quotes/backslash escaping and supplementary characters
included). This is separate from logical argument byte limits; it is not a
general system sandbox.

Final native suite: 395 passed, one inherited ignored, no failures. Portable
samples: 12 projects, 22/22 tests, 12 builds; 8 standard-library selftest
manifests. Independently verified origin groups 8/8 plus prior 7/7, Windows
transport 99/99, and matching generated-code/behavior checks. The exact final
compiler also passed separate documentation V20 and V21 root-relative
synthetic check/deps/project check/deps/test/build with 1/1 native test per
dialect, both yielding 42. Clean offline source rebuild passed, not bitwise
identical due to build provenance; do not infer binary identity.

Measured comparison: [benchmark report](../benchmarks/README.md). R4 complex
170/170 functional+host checks, 360/360 exact timed CLI outputs; 16/16
expanded Rust parity R3/R4 for apps+kernels. Historical R3 kernel timings
are clearly identified, not new R4 timing. Local o200k_base source+config
SPL1545/Rust2761/Python2278/C4291; cold context4904/4361/3878/5891. R4 near-cap
CLI medians slower than Rust/C and faster than Python on these measured cases.
No universal token or timing claim.

## Historical v0.1.1 distribution update: AI skill and application example

This is a distribution-only release. The compiler is unchanged: v0.1.0 R4,
SHA-256 7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D.
Version output remains spl 0.1.0 with explicit --refine --dialect spl20 or
spl21. No grammar, semantics, compiler-performance or binary-change claim.

The reusable [SPL authoring skill](../skills/spl-authoring/SKILL.md) teaches
project-local AI agents the exact core grammar, module/project-root rules,
native verification and selective feature profiles. Use canonical SPL20 with
--refine; optional SPL21 remains experimental. SKILL.md SHA-256:
FD47CC2ABF669D24E047F7ED27418ECEE7F838096EFF1945CC74F276A269A0A6.
Standalone skill ZIP SHA-256:
760690C180718408402CA5BFD3FF5B2F3D60881D7523F77402F691FC0F5154AD.

For Codex copy the entire skill into a project-level .agents/skills/spl-authoring
folder and invoke $spl-authoring; for Claude Code, .claude/skills/spl-authoring
and /spl-authoring. In other clients use their documented skill conventions or
explicitly provide SKILL.md and needed references. No automatic global install,
no hooks, no permission grant; a separate compiler/toolchain remains required.

New log-quality sample: source repository examples/projects/log-quality,
Windows packages up to v0.2.5: projects/log-quality. Seven modules, 58 functions,
9,023 source bytes. Claude Opus 5.6 high first draft, guided by the actual
project-local skill, passed 29/29 native manifest tests. Independent Astra
verification 385/385 checks plus 10 host gates, 52 datasets (~16k rows, 743KB),
zero source repairs. These are this project's test results, not a guarantee
of arbitrary model/program success. Public example and manifest fixtures are
included; private heldout oracle/dataset/agent records are not released.

Run from the log-quality project root, with $spl set to the release compiler's
absolute path:
```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project test
& $spl --refine project test tests/crlf.project
& $spl --refine project build
.\build\logquality.exe --input fixtures/input/mixed.tsv -- summary 500
.\build\logquality.exe --input fixtures/input/mixed.tsv -- filter ERROR "*" 1000
.\build\logquality.exe --input fixtures/input/mixed.tsv -- validate
```
The main manifest has 28 native cases; the CRLF manifest has one. Build writes
build/logquality.exe. See the application's README and APPLICATION_SPEC.md for
the exact flags and data contract. Build in a fresh checkout or copied example;
existing executable output is refused.

Local proxy token accounting: o200k_base/cl100k_base source 2045/2040,
manifest 855/850, SKILL.md 1248/1253, four selected profiles 1799/1795.
No actual provider billing, hidden reasoning or universal model-load claim.
[Skill-guided toolkit evaluation](../benchmarks/SKILL_TOOLKIT.md).

## Historical v0.1.2 distribution update: log-quality summary optimization

Compiler unchanged (v0.1.0 R4, SHA-256
7B22738B7D7FEEE3621D3DFF88014AD374A2CB6134FD377A8A5E4EEE4CADE26D);
language grammar, semantics, CLI version and AI skill unchanged. The earlier
v0.1.1 original first-draft project and evidence remain preserved. This is an
application-source optimization, not a new compiler feature.

The scoped Claude Opus high optimization of the log-quality example hoists
keys and reuses sums, then uses a fixed 65-slot sentinel with existing
checked put. Final app passes 29/29 native manifest tests; independent
verification 395/395 checks plus 21 selector checks, including exact caps.
Do not confuse these app checks with the unchanged compiler's 395 passed
and one inherited ignored suite.

In eight interleaved fresh-process runs on valid inputs including startup/IO,
summary median 4096 rows initial26.97 → r1 21.59 → r2 13.57 ms (minimal
Python 31.65); 16000 rows 82.94 →63.74 →32.03 ms (minimal Python 46.96).
Validate/filter effectively unchanged. Peak process WS optimized SPL
5.86–11.68 MiB vs Python 13.27–19.06 MiB. Python does not implement full
host path policy; no universal speed, resource, safety or server claim.

Tradeoff: source 9,023 → 9,665 bytes; 58 → 61 functions; source tokenizer
proxies o200k 2,045 →2,189 and cl100k 2,040 →2,184 (~7% more tokens).
Deliberate performance tradeoff, not improved token compression. See
[toolkit benchmark](../benchmarks/SKILL_TOOLKIT.md) for both versions.

## Historical v0.2.0 experimental prerelease: optional SPL22 dictionaries

SPL20 remains the recommended canonical dialect; SPL21 remains optional
compact experimental syntax. SPL22 is a new explicitly selected canonical
dialect (.s22), not a replacement for either. Both --dialect spl22 and
--refine --dialect spl22 select dictionary lowering; project manifest dialect
spl22. SPL21 compact declarations/aliases are not SPL22 syntax. Do not migrate
existing projects automatically.

Compiler SHA-256:
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Package tag v0.2.0 prerelease; internal CLI version still 0.1.0. Explicit
spl --refine --dialect spl22 --version reports "spl 0.1.0 (spl22 bounded
ordered dictionaries; refinement A+C+B)"; bare --version selects historical
spl0. Native Rust/GNU toolchain requirements unchanged.

A dictionary stores bounded insertion-ordered text keys and typed values.
Use dict.empty CAP and dict.set/dict.set_if_room for immutable updates;
dict.has/get/len/keys/values for inspection. Capacity 0..65536 entries,
exact UTF-8 key equality, first insertion order, replacing at cap allowed.
An absent strict insertion at full cap traps; set_if_room returns unchanged
dictionary after evaluating its operands. No recursive/nested containers,
removal, arbitrary I/O or global resource quota. Small dictionaries can be
slower than simple vectors; measure the workload.

Example src/main.s22 in a new trusted root (or use the skill starter):
```text
module app
main = dict.values dict.set_if_room dict.set dict.set dict.set dict.empty 2 "a" 1 "b" 2 "a" 9 "c" 3
```
```powershell
& $spl --refine --dialect spl22 check src/main.s22
& $spl --refine --dialect spl22 compile src/main.s22
& .\build\app.exe
```
Expected [9, 2] LF: replacement keeps position, absent c ignored at full cap.
Our separate synthetic starter tests ran check/deps/expand and all manifest
check/deps/test/build steps, native 1/1 both V20 and V22, actual outputs 42 and
[9, 2]. New SPL22 optional reference is part of updated reusable skill; load
only when explicit dialect requires it.

Canonical full compiler suite 436 passed + one inherited ignored. Independent
dictionary gates: 400 randomized cases, 6 Debug, 9 module/owned/NUL, 1 ABI,
7 cap, 17 trap, 34 malformed, 21 previous bytes, 3 namespace, 8 new parity,
35 actual native executables; lead checked 43 prior emitted-byte fixtures.
These are finite tests, not general correctness/security guarantees.
Application validation: new log-quality-dict22 project (source
examples/projects/log-quality-dict22; Windows packages up to v0.2.5: projects/log-quality-dict22)
preserves the prior log-quality example. Actual Claude first pass 29/29
native manifest tests. Independent 395/395 +21 selector checks, exact
physical row and field caps; no defects or repairs. Source proxy totals
o200k/cl100k 2189/2184 fixed-table to 2061/2056 dictionary; code-only
1843/1837 to1748/1742. Eight interleaved fresh process medians, exact outputs:
4096 summary initial25.57 / optimized-vector12.92 / dict22 12.34 /
minimal Python29.43 ms; 16000 79.71 /30.66 /28.55 /45.97 ms. Modest
1.07x gain vs optimized vector at 16k, 1.61x vs Python in this valid-input
cohort. Validate/filter within noise compared to vector. Main benefit
source simplification, not universal runtime or token savings. Prior
v0.1.2 source and evidence retained. See ../benchmarks/DICT22.md.

## Historical v0.2.1 example-only prerelease update

Compiler and language semantics unchanged from v0.2.0: exact SPL22 compiler
SHA-256 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
The optional SPL22 dialect and v0.2.0 skill remain unchanged; prefer explicitly
selected V20 unless the project needs dictionaries or requests V21/V22.
Internal CLI remains 0.1.0, distribution tag v0.2.1.

A new offline dependency planner example (source examples/projects/dependency-planner,
Windows packages up to v0.2.5: projects/dependency-planner) demonstrates a larger application
authored with the real project-local SPL skill by Claude Opus 5.6 high.
Original first draft frozen before any test: 7 meaningful modules, 39 functions,
4,786 source bytes. Independent 61 datasets: 122/122 raw functional stdout/file
checks, 42/42 stress timed exact outputs, zero source repairs. Native build
1129.968 ms, measured run medians 9.314–17.056 ms; no matched baseline for
this example or universal performance claim.

This offline planner emits a deterministic dependency plan only. It does not
execute tasks or commands. From its project root, with $spl set to the absolute
release compiler path:
```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project build
& $spl --refine project test tests/public.project
.\build\planner.exe --input fixtures/forward.txt --
```
The original author spl.project has no test cases; the separate public smoke
manifest adds a synthetic deterministic plan fixture without altering original
source. Build in fresh output location. Read application spec/manifest for
actual bounds and outputs. [Application evidence](../benchmarks/DEPENDENCY_PLANNER.md).

Token proxies o200k_base/cl100k_base: source 1210/1202, manifest22/22,
task1087/1086, whole skill1340/1345 plus five profiles2396/2390. Source
compactness is distinct from loaded references and actual provider costs.

New public aggregate retained-session study (historical v0.1.0 R4 compiler):
five sequential independent tasks, one retained GPT-6.2-Astra high author per
language, no future tasks/feedback or compiler before drafts frozen. Source
+config o200k SPL2549 vs Rust6156/Python4374 (-58.6%/-41.7%). Newly delivered
docs+program totals SPL7388/Rust7598/Python5816 (-2.76% vs Rust, +27.0% vs
Python). Including author build/readme output SPL8119 vs Rust8113/Python6256,
essentially tied with Rust, higher than Python. Raw correctness SPL126/126,
Rust/Python116/126 each; after public-spec diagnostic adjudication
126/126 each (raw row-limit diagnostic-text discrepancy retained, no repairs).
One author per arm/fixed sequence; no API billing/cache telemetry, matched
runtime comparison or universal causal learning claim.
[Warm-session aggregate report](../benchmarks/WARM_SESSION_REPORT.md).

## Historical v0.2.2 distribution update: Linux x86-64 GNU

New separately built Linux minimal compiler package:
SPL-Linux-x86_64-v0.2.2.tar.gz (672,297 bytes), SHA-256
7cf4736ca349eec866fdeaf33a39518c5fc063612bd1160bf88adfe9595b4ff7.
Contained bin/spl SHA-256
1889e02da4864fffb5579f5c3eb0daf5e72e96fc57abe54d9eb236d0c610635e.
Archive verification: 11 safe members, 7 internal checksums. This is a
minimal binary distribution, not the source/example/stdlib/skill package.
That archive needs the matching source zip for examples, stdlib,
specifications and skill source. From v0.3.0 on, the Linux and Windows packages
both include them. Historical skill v0.2.0 remains in prior releases; current compact skill v0.3.0 described below.

Verified Ubuntu 24.04 x86-64, glibc 2.39, Rust 1.100.1, GNU target/linker.
No universal Linux distro, musl, ARM, macOS or platform compatibility
claim. Internal CLI version remains 0.1.0, same explicit dialect and
manifest semantics; recommended canonical SPL20, optional V21/V22.

On the tested Linux platform, working in an empty trusted local directory:
```sh
sha256sum SPL-Linux-x86_64-v0.2.2.tar.gz
tar -xzf SPL-Linux-x86_64-v0.2.2.tar.gz
cd SPL-Linux-x86_64-v0.2.2
sha256sum -c SHA256SUMS.txt
spl="$(realpath bin/spl)"
"$spl" --refine --dialect spl20 --version
"$spl" --refine project --version
```
Compare the printed outer hash with the official asset checksum before extraction; verify the internal manifest after entering the extracted folder.
No global installation or sudo required. Create main.s20 in a trusted new
project root:
```text
module app
main = + 20 22
```
From that root, using the compiler's absolute path set above:
```sh
"$spl" --refine --dialect spl20 check main.s20
"$spl" --refine --dialect spl20 expand main.s20
"$spl" --refine --dialect spl20 compile main.s20
./build/app.exe
```
Expected 42. On Linux the generated file retains .exe naming for unchanged
project contracts but is a native ELF executable, not a Windows executable.
Check/deps/expand need no Rust invocation. Native compile/build/test need
a compatible edition-2024 Rust compiler and GNU linker for
x86_64-unknown-linux-gnu. Use a fresh output destination, never overwrite an
existing executable. Imports remain relative to invocation project root.
For source builds use the matching target:
```sh
cargo build --locked --release --offline --target x86_64-unknown-linux-gnu
cargo test --locked --offline --target x86_64-unknown-linux-gnu
```

Actual candidate CI: 435 passed + one inherited ignored on Linux (Windows
436 passed + one ignored), 100 fixture cases, 19 actual ELF checks and 7
exact symlink/hardlink/no-overwrite checks. This is targeted verification,
not a hardened system sandbox. Public CI run
https://github.com/WithSJ/SPL/actions/runs/52025622675
(source commit fb620a179aff133220341baedb015e6f2bb57d5e, CI commit d8ff7f1).
Compiler language/skill unchanged; no cross-platform bit-identical binary,
new semantics, runtime speedup or universal performance claim. Prior
Windows compiler SHA remains 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.

## Historical v0.2.3 distribution update: compact AI authoring skill v0.3.0

No compiler, grammar, language semantics or runtime change. Exact Windows
compiler unchanged:
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Linux compiler tarball remains exact previous
SPL-Linux-x86_64-v0.2.2.tar.gz, contained bin/spl SHA
1889e02da4864fffb5579f5c3eb0daf5e72e96fc57abe54d9eb236d0c610635e.
Windows/source ZIP names v0.2.3; Linux minimal tar and native binary unchanged.
Recommended canonical SPL20, optional explicit SPL21/SPL22. Prior skill
v0.2.0 remains available in prior releases; promoted skill v0.3.0 is compact R2.

**New skill asset:** SPL-AI-Skill-v0.3.0.zip (31,194 bytes), SHA-256
9EDFBBA818ADBEB3D46A173F79608E3DCB4532F272FFAD92A2435770099593EB.
SKILL.md SHA
0ED3F3D35B30E2C0CE408B3D25322A275E7DE208DFD91FD180A2428D764FDCAC.
All semantic files in spl-authoring are byte-identical to independently
tested R2, including its historical candidate heading; wrapper identifies
promoted v0.3.0. Archive 23 verified payloads. Compact always-load core
1002/996 local o200k/cl100k tokens, optional task profiles, actual full
v0.2.2 fallback for exact constraints, two copyable examples and direct
section anchors. Skill can be copied project-locally to
.agents/skills/spl-authoring (Codex) or .claude/skills/spl-authoring
(Claude Code); no auto-install or global settings change. Skill is reference
guidance, not model training or tool installation.

Independent matched R2 A/B (one GPT-6.2-Astra high author per arm, exact same
compiler/task conditions) current and compact each 139/139 raw functional
and host checks (112+27), 36/36 stress combined (18/18 each), no repairs and no fallback.
Actual local proxy counts:
| Metric | Current skill | Compact R2 |
| --- | ---: | ---: |
| o200k reference | 4086 | 3136 |
| o200k source+config | 1731 | 1545 |
| o200k task+ref+program | 7142 | 6006 |
| o200k including BUILD | 7606 | 6334 |
| cl100k reference | 4081 | 3117 |
| cl100k source+config | 1722 | 1539 |
| cl100k task+ref+program | 7117 | 5970 |
| cl100k including BUILD | 7577 | 6299 |

References -23.25%; actual measured task+ref+program -15.91% o200k /
-16.12% cl100k; including BUILD -16.72%/-16.87%. Earlier R1 lost overall
despite both 141/141 because 1470 fallback erased compact savings (actual
refs4391 vs4086, total7394 vs7130, +3.7%; BUILD +1.16%). R1 was not promoted.
Preserve that caution: smaller packet alone is not a guarantee of lower
total context. R2 exact tested bytes and full reference access retained.

Independent finite study, local public token proxies, not provider billing,
hidden reasoning, actual cache/server-load or universal AI model
correctness/performance. Do not infer language speedup, model training,
universal cold/context saving or new grammar from skill-only change.
Native verification after archive extraction: two packaged starters V20
and V22 plus both public copyable module/manifest and finite mean examples;
each direct check/deps/expand + project check/deps/test/build, 1/1 each,
actual outputs 42/[9,2]/42/3. Skill Creator structural validator pass.
[Compact skill A/B aggregate benchmark](../benchmarks/REFERENCE_AB_COMPARISON.md).

## v0.2.5 sample-only update: Capacity Manifest Audit

Compiler, language, grammar, standard library and compact authoring skill remain unchanged.
This example uses the public raw JSON tape library and five new pure SPL22
application modules to validate a bounded deployment manifest and report replica
totals. It is an offline diagnostic: no deployment, process launch or network.
Raw key spellings are intentional, not a general JSON object-key equality rule.
Read the example's CONTRACT.md and AI-REFERENCE.md for precise semantics.

Windows: native check, deps, 10/10 public tests and build passed. Independent
acceptance on the untouched first draft passed 236/236 exact checks (231
application/argument, five host protocol/safety), no repairs. The five application
modules total 6814 source bytes; no comparative provider token, speed or memory
claim. The unchanged parser is 7101 bytes.

From examples/projects/capacity-audit (Windows packages up to v0.2.5: projects/capacity-audit),
with the compiler on PATH and native GNU/Rust prerequisites installed:
```
spl --refine project check
spl --refine project test
spl --refine project build
.\build\capacity_audit.exe --input fixtures/meta_tie.json
```
Expected: `OK pools=2 enabled=2 active=6 inactive=0 peak=a`.
Applications return text errors with ordinary exit 0; host errors remain separate.
Fresh output filenames only, never overwrite. Windows capacity audit only;
no Linux capacity-app test claim. Existing Linux minimal v0.2.2 archive and AI
skill v0.3.0 remain byte-identical. Subsequent independent public [v0.2.4 Linux CI](https://github.com/WithSJ/SPL/actions/runs/52040431072)
verified 435 passing Rust tests (one ignored), 113 fixture checks, 13 JSON
sample cases and three extra native checks. Historical v0.2.4 docs describe
the earlier Windows-only release gate, before this follow-up.

Fresh v0.2.5 Windows package gate: 436 locked offline Rust tests passed,
zero failed, one inherited ignored (36 groups), and clean locked offline
release build succeeded. Rebuild SHA-256
770371CBE5CEBB0F5B6F13C555D9C9CD13CB2324548B6378B102CFAEFA84D824;
the distributed compiler remains byte-identical to v0.2.4. Different build
provenance, no bit-identical reproduction claim. All 17 packaged project
checks/dependencies/builds, 112 native manifest cases, eight stdlib
selftest manifests, two skill starters, and six extra native checks
(three each for JSON tape and capacity audit, including existing-output
refusal) passed. No app-specific Linux capacity-audit verification.


## Historical v0.2.4 library/sample-only update: JSON raw tape

Compiler, grammar and skill unchanged. Exact Windows compiler SHA-256
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Existing Linux minimal SPL-Linux-x86_64-v0.2.2.tar.gz and compiler remain
byte-identical; no new JSON application Linux-test claim. SPL AI skill
v0.3.0 ZIP unchanged SHA
9EDFBBA818ADBEB3D46A173F79608E3DCB4532F272FFAD92A2435770099593EB.
Recommended SPL20, optional V21/V22; explicit dialect/manifest as before.

A pure SPL library/example parses strict JSON into an ordered raw tape of
Unicode-scalar spans. Duplicate object keys and number lexemes stay in
source order and form; no decoded DOM or arbitrary new language/container
feature. Errors are negative error rows. Explicit parser limits: input
32768 bytes, 8192 tape tokens, depth64, 4096 raw string/number cap. This is a sample
library, not a compiler-native JSON feature, arbitrary document engine or
production/security guarantee. Original public contract and author
manifest preserved, public synthetic fixture manifest separate.

Actual untouched Claude first draft: two modules, 7367 source bytes;
reported local proxy source2589 + manifest23 tokens (not provider billing).
Independent 267 datasets tested in stdout and file modes, 534/534 raw exact
checks, 24/24 stress outputs, separate 9/9 host-safety cases (separate roots);
zero repairs. Median 16.775ms on 31.5KiB input, no matched comparator;
no universal speed/memory/security or token-savings claim. Separate
[JSON tape evaluation](../benchmarks/JSON_TAPE.md).

Source example examples/projects/json-tape; Windows packages up to v0.2.5: projects/json-tape.
Original src/json_tape.s22, src/main.s22, CONTRACT.md, BUILD.md, spl.project
and SHA256SUMS.txt preserved exactly. Separate tests/public.project contains
13 public synthetic cases (nested duplicates, Unicode raw, scalar, malformed
number/trailing comma/extra root/empty/high surrogate, depth/input/raw token/
token cap and argv). All 13 native cases passed. From the example root:
```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project test tests/public.project
& $spl --refine project build
.\build\json_tape.exe --input fixtures/nested_duplicate.json
.\build\json_tape.exe --input fixtures/nested_duplicate.json --output tape.txt
```
Output lines tag:start:count (Unicode-scalar offsets), stdout adds final LF;
file exact bytes without trailing LF. No payload args (ERROR:ARGS).
Negative tags -1 malformed, -2 byte cap, -3 token cap, -4 depth cap,
-5 raw string/number cap; count0 and ordinary exit0 for parser error row.
Existing output refused exit3. See example CONTRACT.md for exact tags,
parser behavior/limits and README for root-relative library reuse;
historical BUILD.md preserved. New example 34 files.
