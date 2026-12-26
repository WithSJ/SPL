### HOST
HOST: main = EXPR / main args = EXPR ([text]) / main args input = EXPR ([text],text). App flags [--input PATH] [--output PATH] [-- PAYLOAD...] input required only arity2, output only text return new file exact bytes; otherwise text raw/other Debug or display plus LF. Args64,4096 bytes each/65536 total, strict UTF8 input/rendered output1MiB; BOM/NUL data. Relative plain file paths within trusted root, no links/reparse/overwrite. Exit0, usage/path2, IO/size/existing output3, language trap[K] at FILE:LINE:COL exit101.

### PROJECT
PROJECT: spl --refine project check|deps|build|test [MANIFEST.project], default spl.project. Lines spl-project 1 / dialect spl20 / entry src/main.s20 / output build/app.exe / test NAME / input fixtures/data.txt (optional) / arg PAYLOAD (repeat literal remainder, arg alone empty) / stdout fixtures/expected.txt / stderr fixtures/err.txt (optional empty) / exit 0 (optional) / end. Repeat <=32 cases. Exact bytes+exit; no shell. Fixtures outside build, plain relative slash paths. Build refuses existing EXE; test builds own temporary EXE, runs and cleans it. Host and project bounds apply. Optional stdlib see STDLIB_QUICK.txt.
## Precision and safety notes (load as appropriate)

- Library check/expand can work without main; deps resolves the module graph, not function-body types. Native compile requires root main, which cannot be exported. Metadata precedes definitions; use one definition per line and spaces between lexical tokens (including distinguishing subtraction from a negative literal).
- Plain ==/!= applies only to i64/bool, not whole text, record or f64 values. Use text.eq, float.eq or fieldwise record comparison. Exported nominal type visibility does not export its constructors/accessors; supply explicit public factory/accessor functions.
- float.parse uses strict ASCII grammar [+-]?(digits[.digits*]?|.digits)([eE][+-]?digits)? with exponent digits mandatory and at least one mantissa digit. No whitespace, separators, NaN/Inf. Syntactically valid nonfinite -> Overflow; malformed -> InvalidText. float.div by +0 or -0 -> Zero. float.sum empty -> Ok(+0), first nonfinite -> Overflow, fully eager operand traps precede sum.
- Runtime paths: ASCII [A-Za-z0-9_.-] plain component, total <=512 UTF-8 bytes; reject empty, leading/trailing dot, spaces, parent traversal, absolute/drive/UNC, colon/ADS/device names and reparse points/symlinks/junction. Existing parents required; input must be regular; output create_new refuses existing file, exact bytes without newline. Failed write can leave partial newly created output. Not hostile concurrent filesystem sandbox; input hardlinks not universally prevented. Trust local root/toolchain/PATH.
- Project manifest v1 <=64KiB UTF-8 (optional BOM); blank/full-line # comments. Resolve ALL paths from current working project root, not importing source file or manifest parent. Entry src/main.s20 and sibling src/helper.s20 require import h src/helper.s20 when invoking from project root. If standalone cwd is src, that is a different root and import h helper.s20 becomes correct. Plain relative slash components, fixtures outside build/, output build/NAME.exe. Compare exact stdout/stderr/status. stdout <=1MiB+LF, stderr <=1MiB, aggregate expected fixtures <=16MiB, timeout30s per own child. Test builds/runs/cleans only its temporary executable, no shell. Existing output refused. No registry/network/download.
- Check/deps/expand do not invoke rustc. Compile/build/test require edition-2024 Rust compiler + x86_64-pc-windows-gnu target + working linker. Verified rustc 1.100.1. No Python dependency for native compiler. No arbitrary IO/network/process/FFI/concurrency, no global memory/time quota or broad sandbox.
- SPL18 borrowing is internal; ordinary values remain immutable and escaped text owned; public Rust ABI callers must supply finite f64 values/elements. Not general FFI.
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
Windows runner preflight limit 32767 serialized UTF-16 code units including NUL, executable/quoted/escaped args counted; distinct logical bytes. Bare --refine --version rejects; specify --refine --dialect spl20 --version or --refine project --version.
