# SPM docs for AI: plan and measurements

Goal: an AI writing SPL keeps only the small core language in context and pulls
library knowledge from SPM on demand, one level at a time, paying tokens only
for what the task uses.

## What others do (Dec 2026)

- **llms.txt** ([llmstxt.org](https://llmstxt.org/)): one markdown index per
  site: H1 name, a one-paragraph summary, then link lists with one-line notes;
  the model reads the index and fetches only the linked pages it needs.
- **Agent Skills progressive disclosure** ([agentskills.io](https://agentskills.io/home)):
  three stages. Only `name` + `description` of every skill is loaded at start;
  the full `SKILL.md` loads when a task matches; bundled references load only
  when the instructions point to them.
- **Repository maps** ([aider repo map](https://aider.chat/docs/repomap.html)):
  instead of whole files, show only symbols with their signatures, ranked by
  importance and cut to a token budget (default 1k tokens).
- **Function/tool schemas**: a name, a one-line description and typed
  parameters are enough for a model to call a function correctly.

Common idea: a tiny always-loaded index, signatures plus one line of meaning at
the next level, full detail only on request.

## Design

Index > library > module > function, each one command, plain text, no markup to parse:

| Level | Command | Shows |
| --- | --- | --- |
| 0 | `spm guide` | the protocol itself (6 lines) |
| 1 | `spm index` | one line per package: `name: description` |
| 2 | `spm doc NAME` | version, import path, dependencies, then `fn params -> result: description` per export |
| 2b | `spm doc NAME/MODULE` | for a library with several modules, level 2 lists the modules in one line each and this shows one module's functions |
| 3 | `spm doc NAME.FN`, `spm doc NAME/MODULE.FN` | that function's signature, description and its one-line source |

Sources carry the docs, so they cannot drift from the code:

```text
module csv
#: CSV/TSV, RFC 4180: quotes ... d is the delimiter.     <- first #: line = package line
#: fields of one record                                   <- #: lines before an export describe it
export fields text text -> [text]
```

Rules for package authors: one `#:` package line; one short `#:` line per
export that says what it returns and any limit or trap; descriptions use the
parameter order of the signature. `packages/llms.txt` is the generated
`spm guide` + `spm index` for tools that read files instead of running `spm`;
a test keeps it in sync.

## Measurements

Lexemes = words, numbers and single punctuation marks, a tokenizer-free proxy
that tracks BPE token counts closely for code-like text.

| Context | bytes | lexemes |
| --- | --- | --- |
| Full AI reference (docs/SPL_AI_REFERENCE.md) | 45788 | 10210 |
| Core skill (skills/spl-authoring/SKILL.md) | 3872 | 1001 |
| spm guide | 322 | 75 |
| spm index (12 packages) | 1009 | 269 |
| spm doc csv | 549 | 150 |
| spm doc vec3 (largest API, 17 exports) | 572 | 204 |
| spm doc csv.fields | 130 | 41 |
| All 12 package sources | 15279 | 5263 |

A CSV task needs core skill + guide + index + `spm doc csv` = about 1,500
lexemes, instead of about 15,500 for the full reference plus the library
sources: roughly 90% less context, and the index grows by only one line
(about 20 lexemes) per new package.

## Next

- `spm doc` for installed packages without a registry (read `pkg/`).
- Keep shrinking the core: one current spec (SPL23) instead of 20 dialects.
