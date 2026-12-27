# SPM: the SPL package manager (preview 0.1.0)

SPM copies reusable SPL libraries into a project so they can be imported with
ordinary root-relative paths. It is offline and local: a registry is a plain
directory, nothing is downloaded, built or run, and every copied file is pinned
by SHA-256 in `spl.lock`. The compiler is unchanged; `spm` is a second binary
built from the same crate (`target/<host>/release/spm`, `spm.exe` on Windows).

## Quick start

From a project root (the directory that holds `spl.project`):

```text
spm --registry ../../../packages add vec3   # writes spl.deps
spm install                                 # copies pkg/fixed, pkg/vec3; writes spl.lock
spm verify                                  # exit 1 if any pkg/ file changed
```

Then import as usual: `import v pkg/vec3/vec3.s20`.

## Commands

| Command | Effect |
| --- | --- |
| `spm guide` | How an AI should use SPM, in six lines. |
| `spm index` | One line per package (`name: description`): the entry point for an AI. |
| `spm doc NAME` | Import path, dependencies and every export as `fn params -> result: description`. |
| `spm doc NAME/MODULE` | The same for one module of a library with several modules; `spm doc NAME` then lists the modules, one line each. `spm doc MODULE` also finds it. |
| `spm doc NAME.FN` | One function: signature, description and its source line. |
| `spm search [WORD]` | Newest version of every registry package, filtered by name or summary. |
| `spm info NAME [VERSION]` | Manifest, requirements, the import path and every `import`/`export` line: the whole API in a few tokens. |
| `spm add NAME [VERSION]` | Appends `require NAME VERSION` to `spl.deps` (newest version if omitted). |
| `spm install` | Resolves exact versions, copies files into `pkg/NAME/`, removes packages no longer required, writes `spl.lock`. |
| `spm update NAME...` | Like install, but accepts new registry contents for a version already in `spl.lock`. Plain `install` refuses them, since a published version should never change. |
| `spm verify` | Checks that `spl.lock` covers `spl.deps`, lists every file and requirement of its packages, and that every locked file is present and unchanged. |
| `spm list` | Installed packages from `spl.lock`. |

`--registry DIR` (first argument) overrides `registry DIR` in `spl.deps`, which
overrides the `SPM_REGISTRY` environment variable. Exit status: 0 success,
1 rejected input or failed verification, 2 usage, 3 I/O.

## Files

`spl.deps` (written by you or `spm add`):

```text
spm-deps 1
registry ../../../packages
require ppm 0.1.0
```

`REGISTRY/NAME/VERSION/spl.package` (one per published version):

```text
spl-package 1
name vec3
version 0.1.0
dialect spl20
summary 3D vectors of fixed-point numbers
file vec3.s20
require fixed 0.1.0
```

`spl run` and `spl project check|build|test` stop when a file in `pkg/` no longer matches `spl.lock`, and `spm add` notes a name one letter away from another package.

`spl.lock` (written by `spm install`, commit it): one `package NAME VERSION`
line per package followed by `file pkg/NAME/FILE SHA256` lines.

## Rules

- Names: lower-case letter, then lower-case letters, digits or `_`, at most 32.
  Files: `NAME.sNN` matching the package dialect (spl20 to spl23). Versions: `MAJOR.MINOR.PATCH`.
- Requirements are exact versions. Two different versions of one package in a
  project are an error, so builds are predictable and reviewable.
- A package imports its own dependencies as `pkg/DEP/DEP.sNN`, because SPL
  import paths are relative to the project root.
- `install` never overwrites a file it did not write: a hand-edited or unmanaged
  file under `pkg/` stops the install with a message. Links are refused.
- `add`, `doc`, `index`, `search` and `info` without a version use the newest version
  the project can import: an SPL20 project gets the newest SPL20 one, an SPL23
  project the newest of SPL20, SPL22 or SPL23, and outside a project the newest of all.
- Limits: 64 packages per project, 32 files per package, 256 KiB per text file.
  The compiler links at most 32 modules and 4096 functions (128 per module) into
  one program, so import only the modules you use.

## Docs for AI

Package sources carry their docs: the first `#:` line is the package line and
`#:` lines just before an `export` describe it. A library with several modules
(`file` lines) is described in the index by its manifest `summary`. `spm index`, `spm doc NAME`
and `spm doc NAME.FN` print them level by level, so an AI loads only what a
task needs. Design and measurements: `docs/SPM_AI_DOCS.md`. `packages/llms.txt`
is the generated index for tools that read files.

## Repository registry

`packages/` in this repository is a registry; see `packages/README.md`.
`examples/projects/pkg-selftest` checks every exported function of the
published packages and `examples/projects/raytracer` uses them. CI runs
`spm verify` in every example that has an `spl.deps`.
