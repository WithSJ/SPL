# The SPL 1 promise

SPL23 is SPL 1. A program that `spl` accepts today keeps building and keeps
its results in every later `spl`.

- **Kept:** the syntax, every built-in and what it does, the traps and where
  they happen, the limits' defaults or higher, and the output format.
- **May change:** speed, memory, messages (wording, not meaning), and the
  generated Rust.
- **Added only as new names:** new built-ins, new record or list forms that
  were errors before, new packages in SPM.
- **Never removed:** a built-in that should not be used any more gets a
  `spl check` warning that names its replacement, and keeps working.
- **A new edition** only for a real need, collected in `docs/EDITION_NEXT.md`,
  with a tool that rewrites old programs, and the old edition still building.

How it is held: `tests/compat_cli.rs` runs the tests of every SPL23 project in
`bench/` and `examples/`, and `tests/ask_cli.rs` runs every `spl ask` recipe.
A change that breaks one of them fails CI.
