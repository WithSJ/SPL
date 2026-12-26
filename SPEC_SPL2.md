# SPL2 module milestone (versioned experimental dialect)

The legacy `spl0` and `spl1d-r2` dialects are unchanged. SPL2 is an opt-in module/project layer over the existing checked pure-kernel semantics. It uses `.s2` files and `--dialect spl2`.

## Syntax

```text
module app
import m lib/math.s2
main = m.double 21
```

`lib/math.s2`:

```text
module math
export double i64 -> i64
double x = * x 2
```

- Every nonempty source begins with exactly one `module NAME` declaration, before imports, exports or function bodies. Metadata declarations precede all function definitions; normal one-line prefix expressions remain as in SPL1D-r2. Comments start `#`. Source line endings LF or CRLF.
- `import ALIAS PATH.s2` imports a project-root-relative, unquoted path; alias is an ASCII identifier not reserved by the language. Only a module's explicitly exported functions can be called, using `ALIAS.NAME`; bare local calls remain private to their module. Qualified calls consume the declared export arity. Imports are direct: importing A does not expose A's own imports to caller B.
- `export NAME PARAMTYPE ... -> RETTYPE` declares a checked public interface, including zero-parameter functions. Existing types are `i64`, `bool`, `[i64]`, `[bool]` and `{i64 bool ...}` flat tuples of 2–8 scalar fields. The declared parameter count must match the actual function; type constraints seed monomorphic inference before body checking, even for otherwise uncalled exports. No recursive functions/types or nested aggregate fields in this stage.
- Exactly the entry/root module may declare `main`, which must take zero parameters for native compilation. Main prints its value (SPL1D semantics); library check/expand without main is permitted. Main cannot be exported. Functions in distinct modules may have identical names without collisions.

## Project and safety policy

`check ENTRY.s2` resolves the module graph and type checks the linked AST; signatures show `module.function`. `deps ENTRY.s2` resolves module metadata and prints deterministic depth-first module path order (does not type check function bodies). `expand ENTRY.s2` emits safe Rust and `compile ENTRY.s2` produces a Windows native EXE. `-o` follows existing confined output policy; default is `build/<root-module-name>.exe`.

Files must be inside the invocation directory, non-link `.s2` files, with plain relative path components. No absolute paths, parent traversal, symlink or junction imports. Cycles, duplicate module declarations, aliases, repeated imports of the same module, duplicate exported functions, exporting a nonexistent function, private cross-module references and mismatched exports are rejected. Module identities use canonical path and unique module names. This is path mistake protection, not a sandbox against hostile concurrent modification. Maximum 32 modules, 128 KiB per module, 1 MiB total unique source bytes, 128 functions across the linked project, existing token/depth/arity/aggregate limits; qualified tokens include the dot and both identifiers within 64 characters.

The loader registers graph interfaces, parses each module using local function arities and explicit exported qualified arities, then resolves names in the AST to collision-free internal symbols. It does not substitute untrusted source text into generated Rust. Source lines are mapped back to original project paths, including imported-file checked arithmetic/index traps. Native trap stderr is `trap[KIND] at FILE:LINE:COL`, exit101. Old dialect trap spelling is unchanged. Imported-path failures include the import chain. Multiple independent static errors may be reported in different order.

## Run

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl2 check examples/spl2/main.s2
& $compiler --dialect spl2 deps examples/spl2/main.s2
& $compiler --dialect spl2 compile examples/spl2/main.s2
& .\build\app.exe
```

SPL2 remains an experimental statically checked pure-kernel language. Nominal records, structured errors, general mutable state, general-purpose I/O/networking, concurrency, FFI and runtime resource quotas are not part of this module milestone. Future features must be versioned and tested without compromising previous dialects.
