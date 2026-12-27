# SPL v0.3.0: SPL23, packages (SPM) and native Linux and Windows builds

Experimental prerelease. The compiler changes in this release, so the checksums of
earlier compilers no longer apply.

## New

- **SPL23 dialect** (`--dialect spl23`, `.s23` files): `let NAME VALUE BODY`; f64 floats
  (`1.5`, `+.`, `*.`, `float.sqrt`, `float.floor`, `float.pow`, f64 record fields) that trap on overflow,
  division by zero and domain errors; bit operations on i64 (and, or, xor, not, shifts);
  raw byte input and output as `[i64]`; text from code points and UTF-8 bytes, and
  text ordering.
  See SPEC_SPL23.md. SPL20 stays the recommended dialect.
- **SPM**, an offline package manager: `spm search`, `info`, `add`, `install`, `verify`,
  `list`. Versions are exact and every installed file is pinned by SHA-256 in `spl.lock`.
  See SPM.md.
- **Twelve packages**: fixed, vec3, ppm, sort, rand, strx, json, stats, kv, csv, ascii, ini.
- **Short docs for AI**: `spm guide`, `spm index`, `spm doc NAME` and `spm doc NAME.FN`
  load only what a task needs.
- **Clearer diagnostics** for reserved names and for infix-style code such as `a + b`.
- **Ray tracer examples** in SPL20 and SPL23 with a benchmark against Python and Rust.
- **Linux and Windows CI** on every pull request and every push to main.

## Downloads

| File | Contents |
| --- | --- |
| SPL-Windows-v0.3.0.zip | `spl.exe`, `spm.exe`, packages, docs, examples |
| SPL-Linux-x86_64-v0.3.0.tar.gz | `bin/spl`, `bin/spm`, packages, docs, examples |
| SPL-Source-v0.3.0.zip | full source |
| SHA256SUMS.txt | checksums of the three archives |

Start with README_FIRST.md in the package. `check`, `expand` and `spm` need nothing else;
compiling programs needs Rust (edition 2024) and a GNU linker (MinGW-w64 on Windows).

## Checked

The Rust test suite (one test is ignored), every example project and the standard library self-tests pass
on Windows x86-64 and on Ubuntu 24.04 x86-64 (glibc 2.39). Both binary packages
were unpacked again, hash-checked and used to compile and run a program. Other systems are untested.

## Limits

Not production-ready. A vector holds at most 65,536 items, and programs read and
write at most 1 MiB. Only SPL23 programs can read or write non-text files. MIT for SPL-owned material; third-party notices
are included.
