# SPL AI authoring skill v0.2.0 prerelease

This is a project-local text/reference skill, not model training, a plugin
hook, executable compiler installer, permission grant or guaranteed model
compatibility. Review contents. The skill folder is spl-authoring. Copy the
ENTIRE folder (including references/assets) into a target SPL project only
when authorized. SPL compiler is separate; use verified release compiler
and local Rust/GNU target for native compile/build/test.

## Codex
Copy to PROJECT/.agents/skills/spl-authoring/. Invoke explicitly as
`$spl-authoring`, or use /skills where available, then give the project task.
Official conventions:
https://developers.openai.com/blog/eval-skills
https://developers.openai.com/cookbook/examples/codex/iterating-development-workflows-with-codex

## Claude Code
Copy to PROJECT/.claude/skills/spl-authoring/. Invoke /spl-authoring with
the project task. Official conventions:
https://code.claude.com/docs/en/skills

For other agents that support Agent Skills, follow their own discovery
conventions; otherwise explicitly provide SKILL.md and relevant references
as context. Not every AI client supports this packaging or execution.

Example request: "Use the SPL authoring skill, create a multi-module bounded
SPL20 project, and verify it with the released compiler. Use optional profiles
only as required, preserve existing files, report actual tests and limitations."

The core is intentionally compact; load optional profiles as needed. Update and
validate the skill against each new verified compiler/dialect, preserve version
history, and test independent authoring reliability before claiming improvement.
Human overview: docs/SPL_HUMAN_GUIDE.md. Exact AI reference is inside spl-authoring/references/SPL_AI_REFERENCE.md (benchmark links refer to the separate v0.1.0 compiler release).

Validated the packaged starter from a separate scratch copy with exact final R4 compiler: direct check/deps/expand and all project check/deps/test/build, 1/1 test, actual executable prints 42. Structural skill validator passed. This verifies starter/tool integration, not independent model success rates.

Optional dictionary profile is loaded only for explicit SPL22 (.s22) with v0.2.0 prerelease compiler. The existing v0.1.0 skill remains available; older SPL20/SPL21 source remains compatible. New SPL22 starter is assets/dict-project.

Exact new compiler SHA-256 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50. Both V20 root starter and optional V22 dict starter independently tested on this compiler: direct check/deps/expand, project check/deps/test/build, 1/1 each, actual outputs 42 and [9, 2]. Structural validator passed. This verifies starter behavior, not general AI authoring reliability.
