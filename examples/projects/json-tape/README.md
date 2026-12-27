# JSON raw token tape example (SPL22)

This is the original independently accepted pure JSON token tape implementation, not a decoded DOM or JSON serializer. The original first draft source, CONTRACT.md, BUILD.md, spl.project and SHA256SUMS.txt remain byte-identical. BUILD.md records original first-draft status historically; the subsequent independent gate passed 534/534 checks without repairs. Public sample fixtures are separate from that evaluation.

Run from this directory with the verified release compiler on PATH or use its absolute path. No global install needed.

    spl --refine project check
    spl --refine project deps
    spl --refine project test tests/public.project
    spl --refine project build

Windows:
    .\build\json_tape.exe --input fixtures/nested_duplicate.json
    .\build\json_tape.exe --input fixtures/nested_duplicate.json --output tape.txt

The output is one tag:start:count line per lexical token, in original order; positions count Unicode scalars and raw spans include escapes. One negative-tag row on invalid input, count zero, ordinary exit 0; malformed host files/paths retain separate host errors. No trailing LF in an output file; stdout adds one LF. Existing output files are refused. No payload arguments. See CONTRACT.md for complete tag meanings, precedence and limits (32,768 UTF-8 bytes, 8,192 tokens, depth64, raw string/number4,096 scalars). Duplicate object keys and raw decimal lexemes preserved; no implicit decoding, conversion, or map overwrite.

Reuse src/json_tape.s22 with explicit root-relative import and public parse/tag/start/count. The Token type is opaque. Include the module in a trusted local SPL22 project. Windows native app verified, Linux compiler unchanged from v0.2.2; app-specific Linux execution not newly tested in this release. No arbitrary network, filesystem or native side effects.
