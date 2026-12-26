# SPL5 immutable UTF-8 text milestone (experimental)

SPL5 adds a typed immutable text value to the existing pure-kernel, modules, records and explicit structured errors. Opt in with `--dialect spl5` and `.s5` project files. Earlier dialects remain separate and retain their grammar/semantics. Modules/imports/exports, nominal records, path limits and source maps follow SPL2–SPL4 with `.s5` imports.

## Text values

`"..."` literals are UTF-8 text, including empty strings and direct non-control Unicode. Valid escapes: `\\`, `\"`, `\n`, `\t`, `\r`. Spaces and `#` inside quotes are data; comments begin `#` outside a string. No unescaped controls, newlines, multiline literals or unknown escapes. Decoded text literal limit: 4096 UTF-8 bytes. Identifier length, source/depth/graph limits stay unchanged.

Public type `text`, `opt text` and `res text` supports typed function arguments/returns across module interfaces. Internally native Rust `String` stores owned text; values are immutable and reused without moving away the caller's value. Text can be fold state, with normal copy/value semantics. Text is not a scalar-array element or tuple/record field in this first stage (no sequences of strings, nested ADT, general data structures).

## Qualified operators (prefix)

- `text.concat a b`: concatenates two text values. `text.len s`: Unicode scalar count, not grapheme clusters. `text.bytes s`: UTF-8 byte length.
- `text.eq a b`, `text.contains haystack needle`, `text.starts haystack prefix`: exact UTF-8/Unicode scalar value comparison; no normalization, locale or case folding.
- `text.from_i64 n`, `text.from_bool b`: canonical decimal or lowercase bool text.
- `text.at s index`: recoverable `res i64` containing Unicode scalar code point at zero-based scalar index; negative/out-of-range returns Err(Index).
- `text.slice s start count`: recoverable `res text` of `count` Unicode scalars from `start`. Negative or out-of-range start/count returns Err(Index); zero count at end is valid. It never slices in the middle of UTF-8 encoding or silently clamps.
- `text.parse_i64 s`: recoverable `res i64`; strict ASCII `-?[0-9]+`, no trim, plus sign, Unicode digits, or whitespace. Malformed text returns Err(InvalidText), syntactically valid but out-of-range returns Err(Overflow). Leading zeros are allowed. `error.invalid_text` is new V5-only closed error, code4. Earlier Zero/Overflow/Index codes remain 1/2/3; old SPL4 error enum and behavior unchanged.

Ordinary checked trap behavior and explicit Option/Result exhaustive lazy match remain SPL4 semantics. Text operations do not perform filesystem/network IO. Evaluation is once left-to-right. String literals are data escaped into generated safe Rust, never executable source. `main` returning text prints the exact text plus one newline; nested Option/Result text prints Debug strings with escaped content and tags.

## Example and build

```text
module app
main = text.concat "SPL " text.from_i64 5
```

```powershell
cargo build --release --offline
$compiler = '.\target\x86_64-pc-windows-gnu\release\spl.exe'
& $compiler --dialect spl5 check examples/spl5/main.s5
& $compiler --dialect spl5 compile examples/spl5/main.s5 -o build/text.exe
& .\build\text.exe
```

Native output `SPL 5` then newline. UTF-8 text is a scoped capability, not a full text-processing runtime or resource sandbox. No regex, locale, mutable buffers, string collections, arbitrary effects/networking, general recursion, concurrency or FFI yet. Runtime strings can grow and resource exhaustion remains possible; literal bounds are not a heap quota. Further collection or effect features and token/performance claims require separate verification.
