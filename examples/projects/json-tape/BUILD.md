# Build

SPL22 JSON raw token tape. Status: first draft, not yet checked, compiled or run.

Run everything from the project root (imports are root-relative). A native build
needs an SPL22-capable `spl`, a Rust edition 2024 compiler and the matching GNU
target/linker. The build refuses to overwrite an existing `build/json_tape.exe`.

```powershell
.\tools\spl.exe --refine project check
.\tools\spl.exe --refine project deps
.\tools\spl.exe --refine project build
.\build\json_tape.exe --input data.json
.\build\json_tape.exe --input data.json --output tape.txt
```

Output is one `tag:start:count` line per token, or a single negative record.
Any payload argument after `--` yields `ERROR:ARGS`. Tags, offsets and caps are
defined in `CONTRACT.md`.

## Library

```text
import jt src/json_tape.s22
```

Exports the opaque record `jt.Token`, `jt.parse text -> [Token]`, and the
accessors `jt.tag`, `jt.start`, `jt.count` (each `Token -> i64`).

## Design

1. The byte cap is checked, then the text is split once into scalar codepoints.
2. The lexer runs over the whole input, appending one record per token. Each
   record privately keeps the next nonwhite offset, so whitespace is not rescanned.
3. The structural pass visits the tape once, using a fixed-size state with two
   32-level bit stacks for the depth limit of 64.
