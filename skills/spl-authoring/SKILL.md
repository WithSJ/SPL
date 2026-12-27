---
name: spl-authoring
description: Write, check, port and test SPL programs/projects; use for SPL, not unrelated Rust/Python.
---
# SPL authoring

Read `SPL.md` (repository root) whole before writing code; for a new SPL23
program it is all you need. Then `spl --dialect spl23 check app.s23` and
`spl run app.s23` (no Rust needed), or `spl --refine project test`.

For one task, `spl ask WORDS` prints a tested example in two lines. Open more
only when needed: a package via `spm doc NAME`; one feature's exact
rules in the matching section of `SPEC_SPL23.md`; older dialects (`.s20` to
`.s22`) in `references/` and `SPEC_SPL*.md`. Do not invent syntax.
