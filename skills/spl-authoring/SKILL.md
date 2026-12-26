---
name: spl-authoring
description: Author, review, build, and test SPL (Short Programming Language, Spell) programs or projects. Use when asked to write SPL language code, port an algorithm to SPL, or develop an existing SPL project; not general Rust, Python, or other unrelated languages.
---

# SPL authoring v0.2.0 prerelease

Use verified canonical spl20 with --refine unless the project explicitly selects optional experimental spl21 or spl22. Compiler prerelease v0.2.0 SHA-256 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50; internal CLI version 0.1.0. Optional canonical spl22 only by explicit selection; use its dictionary profile. Prior v0.1.0 R4 compiler compatible spl20/spl21. Bare --version reports historical spl0. Select explicitly.
## CORE (always load)
SPL20 (.s20), checked prefix expressions, one definition/line. Bare CLI is historical spl0; select explicit dialect. CLI: spl --refine --dialect spl20 check|deps|expand|compile ENTRY.s20 [-o OUT.rs|OUT.exe]. Compile requires root main, emits native Rust (local rustc+GNU target/linker); check/expand no rustc.
MODULE: first module NAME; metadata before defs: import a path.s20 (invocation-directory-relative plain file, no links; from project root, entry src/main.s20 importing src/helper.s20 uses import h src/helper.s20, NEVER import h helper.s20 unless the helper is in the invocation root), record P x i64 label text, export record P, export f T T -> T. Function f x y = EXPR. # comments outside strings. Arity-known prefix calls, no precedence/comma/parens. Bare parameter shadows local func; self.f calls current module even private/forward, a.f imported explicit export only. No recursion/cycles/duplicate module/function/alias/import/params. it/acc reserved; monomorphic inference, unresolved type error. Explicit export types seed constraints.
TYPES: i64 signed, bool true/false, immutable UTF8 text, finite binary64 f64; [T] flat homogeneous i64/bool/text/f64/nominal record; {i64 bool ...} tuple 2..8 scalar fields; nominal P/alias.P (export record P needed in public API); record 1..8 i64/bool/text fields only; P.new fieldvals, P.x p, P.with_x p val immutable. Imported records opaque; use public functions. opt T/res T payload i64/bool/text/f64/record or one flat [T], closed error. No nested vectors/tags, recursive types or vector/ADT/tuple/record as record fields. Text record owned when escaping, read-only borrowing.
EXPR: decimal signed i64, quoted Unicode text escapes \\,\",\n,\r,\t only; # allowed in strings; unescaped controls/newline invalid. [e ...] vector, [] inference; {e ...} tuple; get tuple literal_index. All operands eager once left-to-right except lazy cases below; no coercion.
NUM: binary + - * / % min max < <= > >= == != and or, unary not, if cond yes no lazy; and/or short-circuit. Arithmetic checked i64, traps overflow/div-by-zero, division truncates toward zero. Equality scalar i64/bool.
BOUNDS: per-module source128KiB/total1MiB, modules32/funcs128/records128, params16, expr depth48, token64 chars; decoded text literal max4096 bytes; vector literal max4096, growth/range/split cap65536. Reserved namespaces opt/res/error/try/text/vec/loop/self/float; explicit direct imports. No arbitrary IO/network/process/FFI/concurrency/unbounded recursion or process-wide sandbox/quota. Trusted toolchain/PATH.

## Workflow and selective references

1. Inspect existing project root, manifest, dialect and authorized compiler; keep current structure and don't invent APIs. For a new larger project partition pure modules into typed exports and a single native main; document data/effect boundaries. Unsupported networking, OS/UI/FFI or unrestricted IO needs a separately authorized host, not fabricated SPL builtins.
2. Read only relevant profiles before writing:
   - [Sequences and bounded control](references/sequence-control.md) for vectors, fold, search, loops.
   - [Recoverable errors](references/errors.md) for opt/res/try.
   - [Text](references/text.md) and [finite floats](references/float.md) when used.
   - [Host/project](references/host-project.md) for any CLI or multi-file application, fixture tests and Windows transport.
   - [Stdlib](references/stdlib.md) if reusing matching modules.
   - [Bounded dictionaries V22](references/dict22.md) ONLY for an existing/requested spl22 project. Not part of V20 or V21.
   - [Compact V21](references/spl21.md) ONLY for an existing/requested spl21 project.
   - [Full exact reference](references/SPL_AI_REFERENCE.md) for uncommon grammar/bounds; cross-check matching released SPEC_SPL*.md before guessing.
3. From project root run spl --refine --dialect spl20 check ENTRY.s20, deps, then spl --refine project check/deps/test/build for a manifest project. Test executes exact stdout/stderr/status fixtures, then confirm actual native run. Check normal/empty/invalid/overflow/limit branches and verify module dependencies; use fresh output destinations. If compiler/toolchain unavailable, state validation pending, don't fabricate passes.
4. Preserve source and test baselines; don't auto-migrate dialects. For larger projects finish small verified modules and integrations with tests before declaring whole project done. Report exact version, commands, results, limitations and any failed cases. Measure real token counts including reference/context, not characters or assumed cheaper cost.

Root invariant: from project root src/main.s20 imports src/helper.s20 using import h src/helper.s20. Never source-sibling-relative. Copy [root-project](assets/root-project) as a new scratch starter only; no existing project overwrite. It prints 42. Optional SPL22 starter assets/dict-project prints [9, 2].