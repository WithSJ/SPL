# SPL11 bounded explicit CLI transform (experimental)

SPL11 adds a narrow host-owned command-line data-transform capability to the pure checked language. Opt in with `--dialect spl11` and `.s11` files. All existing SPL10 syntax, modules, records, errors, text, bounded vectors/control, lexical scopes and optimizations are retained. Earlier dialects remain separate and have no generated file-capability wrapper. There is still **no arbitrary language filesystem/runtime process/network API**.

## Main entry points

- `main = EXPR`: existing zero-parameter pure result. Runtime takes no payload/input.
- `main args = EXPR`: compiler seeds args type `[text]` before inference. It receives explicit payload after `--` (possibly empty). No input-file flag allowed.
- `main args input = EXPR`: compiler seeds args `[text]`, input `text`; requires explicit runtime `--input PATH` even if input is unused. Parameters may have any legal names. Only these 0/1/2 root main arities are supported. Library modules without main can check/expand, but compile requires root main. Return type is inferred and checked as before.

Generated native executable flags:

```
app.exe [--input PATH] [--output PATH] [-- PAYLOAD...]
```

Only declared flags recognized before `--`; unknown/unlabelled or duplicate flags, absent flag argument, wrong arity/flag combination and non-UTF8 command-line argument cause usage error (exit2). Payload is literal after `--`, including flag-shaped text. Maximum 64 payload arguments, 4096 UTF-8 bytes each, 65,536 total. No implicit process execution or environment variable read by SPL code. Input/output flags are runtime options of the native executable, not compiler source operands.

## Explicit file capability and limits

- `--input PATH` only arity2: strict UTF-8 regular-file read of at most 1,048,576 bytes, no truncation; BOM and NUL remain data. Missing file, unreadable, invalid UTF-8 or oversized input => exit3; invalid path policy => exit2.
- `--output PATH` only if main returns `text`: native host writes exact rendered text bytes to a **new** file, no stdout, no automatic newline. Without output flag, every valid result uses existing text/Debug/display representation then trailing LF on stdout. Result content is bounded at 1,048,576 UTF-8 bytes; stdout newline is additional. Invalid flag combination => exit2; IO/output size/existing output => exit3. Ordinary language traps still exit101, source-mapped.
- Input/output paths are explicit invocation-directory-relative, ≤512 UTF-8 bytes, ASCII plain components `[A-Za-z0-9_.-]`; no empty component, leading/trailing dot, spaces, parent traversal, absolute/drive/UNC/colon/alternate stream/device names. Slash and backslash delimit relative components. Parent directories must already exist, canonical paths must stay under canonical run directory, existing components cannot be symlinks or Windows reparse points (incl junctions), final input must be regular file. Output rechecked after evaluation and opened with atomic `create_new` (no overwrite or append, including existing output hardlinks). No output created before pure transform finishes and rendered bytes pass limit.
- This is **ordinary trusted-operator directory confinement**, not a hostile concurrent-filesystem sandbox. It does not harden every path operation with OS directory handles or defend against concurrent parent replacement; trusted input directories may contain hardlink aliases. A failed write can leave partial newly created output; existing files are never intentionally replaced. Text size caps and argv caps are not general memory/time quotas. No access to files unless explicitly supplied at runtime.

## Synthetic runnable application

`examples/spl11/filter.s11` is a pure line-filter transform. Compile in project directory, then run with an explicit synthetic source file and optional destination:

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl11 check examples/spl11/filter.s11
& $compiler --dialect spl11 compile examples/spl11/filter.s11 -o build/filter.exe
& .\build\filter.exe --input examples/spl11/input.log -- ERROR
& .\build\filter.exe --input examples/spl11/input.log --output build/filtered.txt -- ERROR
```

The filter matches lines containing the first explicit payload string and joins with LF. First command prints matched lines; second only creates a new output file. To rerun file mode, select a fresh destination; existing output is refused. Source is still pure; no input path string is passed to SPL code. Actual native validation and independent safety tests are required; do not infer broad capabilities from this narrow boundary.
