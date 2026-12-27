---
name: spl-authoring
description: Write, check, port and test SPL programs/projects; use for SPL, not unrelated Rust/Python.
---
# SPL authoring

Read `SPL.md` at the repository root, whole, before writing code. It is the
complete SPL23 language in one page (about 2,000 tokens): syntax, types,
records, let, floats, lists, sort, dictionaries, text, output, files,
project manifest and limits. For a new program it is all you need.

Write SPL23 (`.s23`, `dialect spl23`). Call local functions by bare name; use
`self.f` only when a parameter has the same name. Names in SPL.md section 2
are reserved.

Open more only when the task needs it:
- a package: `spm index`, then `spm doc NAME` or `spm doc NAME.FN` (only the
  lines you need; see SPM.md);
- exact rules for one feature: the matching section of `SPEC_SPL23.md`;
- older dialects (spl0 to spl22, `.s20`, `.s21`, `.s22`): `references/`
  and `SPEC_SPL*.md`, only when you edit such a file.

Workflow: `spl --dialect spl23 check app.s23` (fast, no Rust), then
`spl run app.s23` (no Rust needed) or `spl --refine project test` with exact
fixtures for stdout, stderr and exit. Test empty, invalid and edge inputs.
Never overwrite existing build outputs. Do not invent syntax: if SPL.md does
not show it, check SPEC_SPL23.md before using it.
