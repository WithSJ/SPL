# SPL AI authoring skill v0.3.0

Promoted compact R2 tested skill for SPL v0.2.3 distribution; same compiler
and grammar as v0.2.2. All files inside spl-authoring/, including the
historical internal R2 candidate heading, are byte-identical to independently
tested R2. This wrapper identifies the promoted version. Exact tested SKILL.md
SHA-256 0ED3F3D35B30E2C0CE408B3D25322A275E7DE208DFD91FD180A2428D764FDCAC.
Prior skill v0.2.0 remains in earlier releases. No global installation,
automatic hooks or dependency download.

Copy the entire spl-authoring folder into an authorized project:
- Codex: PROJECT/.agents/skills/spl-authoring, invoke $spl-authoring or /skills.
- Claude Code: PROJECT/.claude/skills/spl-authoring, invoke /spl-authoring.
- Other Agent Skills clients: follow their own discovery conventions or
  provide SKILL.md and relevant reference files explicitly.
Official documentation: https://developers.openai.com/blog/eval-skills
and https://code.claude.com/docs/en/skills.

Choose the released compiler separately and verify SHA. Use recommended
canonical spl20, optional explicit spl21/spl22. Load only needed profiles;
full exact reference retained for targeted fallback. Native compile/build/test
require Rust edition2024 / matching GNU toolchain. Starter assets operate in
a new scratch copy, never overwrite files. Verify actual outputs.

Independent R2 matched A/B: both current and compact 139/139 raw checks
(112 functional+27 host), 36/36 stress combined (18/18 each), no repairs and no fallback. One
GPT-6.2-Astra high author per arm. Actual o200k reference4086→3136
(-23.25%), source+config1731→1545, task+reference+program7142→6006
(-15.91%), including BUILD7606→6334 (-16.72%); cl100k total7117→5970
(-16.12%), BUILD7577→6299 (-16.87%). Previous R1 failed overall because
fallback erased savings despite correctness, so preserve exact R2 content.
Finite study, local tokenizer proxies, not actual provider billing/cache
or universal savings. No training or new language features.