# SPL14 exact native text (experimental)

Opt in with --dialect spl14 and .s14 project files. The SPL11 typed host and all prior pure operations/modules remain supported. Project manifest version1 chooses dialect spl11 or spl14; entry/import extension must match and no cross-version imports. Existing SPL11 sources, old standard-library wrappers and frozen releases are unchanged.

New strict pure prefix operations, all operands evaluated once left to right:
- text.is_blank_ascii VALUE -> bool: true for empty text or text containing only space, tab, LF, CR; no other Unicode whitespace.
- text.trim_ascii VALUE -> text: remove these four characters from edges only. Interior and all other Unicode text unchanged.
- text.ends VALUE SUFFIX -> bool: exact Unicode/UTF-8 suffix comparison, empty suffix true; longer or mismatching suffix false. No normalization or locale.

Native checked Rust uses borrowed UTF-8 text, byte scan for blank, char-boundary trim and owned result copy, exact borrowed ends_with. These three operations no longer allocate a scalar vector; unlike old SPL11 stdlib wrappers, they accept more than 65536 Unicode scalars, limited by actual text/resource availability. Host input and rendered output still capped at 1MiB; no total heap quota. Other vector growth/split limits unchanged. Operand traps propagate; no catch or implicit resource guarantee.

Separate stdlib14/*.s14 wrappers use these primitives. Both old and new self-tests included. The native-text example contains a synthetic >65536-scalar input, tests exact trim/suffix behavior through the native host.

The compiler remains experimental. Measured performance is task-specific; do not extrapolate to all programs.
