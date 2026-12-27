# SPM package security: plan and design

Goal: when an AI adds and builds packages on its own, a changed, swapped or
fake package must never run unnoticed.

## Today

- Registries are local directories, `REGISTRY/NAME/VERSION/`.
- `spl.deps` names exact versions; `spm install` copies them into `pkg/` and
  writes `spl.lock` with a SHA-256 for every file; `spm verify` compares
  `pkg/` with `spl.lock`.
- Nothing is downloaded and nothing runs at install time.

## Threats

| Threat | Today | After |
| --- | --- | --- |
| A file in `pkg/` is edited | `spm verify` finds it, if someone runs it | every build checks it |
| The registry copy of a version changes | a new install takes the new files silently | install refuses: the lock pins a hash per package |
| A fake package with a known name | accepted | refused: no valid signature from a trusted key |
| A look-alike name (`json` vs `jsom`) | accepted | `spm add` warns and needs the exact name |
| An old version with a known hole | accepted | `spm audit` lists yanked versions |

## What is needed

1. **Package hash in the lock.** Each package in `spl.lock` gets one hash over
   its manifest and files, in a fixed order. `spm install` refuses a registry
   copy whose hash differs from the lock unless `spm update NAME` is run.
2. **Signatures.** Each `REGISTRY/NAME/VERSION/` holds `spl.sig`: an Ed25519
   signature of the package hash, with the signer's key id. Trusted keys live
   in `spl.keys` in the project (and may come from a user-level file). Install
   and build refuse an unsigned package or one signed by an untrusted key.
   `spm sign NAME VERSION --key FILE` signs a package for registry owners.
   The signing code uses a vetted Rust crate, not SPL code.
3. **Check on every build.** `spl project build`, `test` and `run` verify
   `pkg/` against `spl.lock` first, so a changed file stops the build with the
   file's name.
4. **Look-alike names.** `spm add` warns when a name is one edit away from a
   package already in the registry and asks for the exact name.
5. **Yanked versions.** A registry may list yanked versions in
   `REGISTRY/yanked`; `spm audit` prints any that a project uses.

## What is not needed

- No central server: registries stay directories, which may be a git
  repository; signatures make any copy trustworthy.
- No install scripts: packages stay plain SPL source, so there is nothing to
  sandbox at install time.
- No version ranges: exact versions stay the rule, as today.

## Order of work

1. Package hash in the lock and the check on every build (no new dependency).
2. Look-alike warning and yanked list.
3. Signatures with Ed25519 from a vetted crate, `spl.keys`, `spm sign`; the
   packages in this repository signed with a project key that the owner keeps.
