# SPL v0.4.0: one language (SPL23), functions as arguments, recursion and file formats

Experimental prerelease. The compiler changes in this release, so the checksums of
earlier compilers no longer apply.

## New

- **One spec**: SPL.md describes the whole SPL23 language in one file. SPL23 is now
  the documented dialect; SPEC_SPL23.md has the details.
- **Functions as arguments**: a parameter `f/N` takes a function by name
  (`twice f/1 x = f f x`), compiled to checked copies with no run-time closures.
- **Generic functions**: one definition works at many types.
- **Recursion** with a depth budget (10,000 by default) that traps `limit`.
- **Lists inside lists** (up to 3 levels, also in exports) and **lists inside records**.
- **Project limits**: `limit data|list|loop|depth N` in `spl.project` or `--limit`, so
  inputs up to 64 MiB and lists up to 16,777,216 elements work.
- **Custom error codes**: `error.custom N` (N from 100).
- **Imports** of `.s20` and `.s22` packages from SPL23 code.
- **Clearer type errors** at function calls: the message names the function, the
  argument number and both types.
- **File format packages** in SPM: data and config formats (JSON, YAML, TOML, INI,
  CSV), markup (XML, HTML, Markdown, SVG), images, audio, video, DEFLATE, archives,
  Office documents, PDF, SQLite and more. See packages/FORMATS.md.
- **Native windows**: package `gui` makes programs with the system's own buttons, inputs,
  lists and more, on Windows and on Linux (GTK 3), from one source (docs/GUI.md).
- **Graphics card**: package `gpu` draws 2D shapes, shaders and 3D meshes in windows, and
  `gl.map` computes lists, with OpenGL (docs/GPU.md).
- **No Rust needed to run**: `spl run app.s23` and `spl project test --interpret`.
- **Formatter**: `spl fmt`, and `spl fmt --check` for scripts.
- **All processors**: `map` and `keep` with slow bodies run in parallel, with the same
  results and traps.
- **ARM Linux and macOS**: tested on every change, with their own archives.
- **AI memory**: `spl mem ask`, trap cards and an `spl-mcp` server, so an AI loads only
  the SPL facts a task needs.
- **Benchmark round 1** against Python and Rust (docs/BENCHMARK_V1.md).
- **Release workflow**: releases are built and published by GitHub Actions.

## Downloads

| File | Contents |
| --- | --- |
| SPL-Windows-v0.4.0.zip | `spl.exe`, `spm.exe`, packages, docs, examples |
| SPL-Linux-x86_64-v0.4.0.tar.gz | `bin/spl`, `bin/spm`, packages, docs, examples |
| SPL-Linux-arm64-v0.4.0.tar.gz | the same for ARM64 |
| SPL-macOS-arm64-v0.4.0.tar.gz, SPL-macOS-x86_64-v0.4.0.tar.gz | the same for Apple silicon and Intel |
| SPL-Source-v0.4.0.zip | full source |
| SHA256SUMS.txt | checksums of the archives |

Start with README_FIRST.md in the package. `check`, `expand`, `spm` and `spl run` need nothing else;
compiling programs needs Rust (edition 2024) and a GNU linker (MinGW-w64 on Windows).

## Checked

The Rust test suite (one test is ignored), every example project and the standard library self-tests pass
on Windows x86-64, Ubuntu 24.04 x86-64 and ARM64 (glibc 2.39), and macOS 15 on Apple
silicon and Intel. Each binary package was unpacked again, hash-checked and used to
compile and run a program. Windows of package `gui` open on Windows and Linux only.

## Limits

Not production-ready. By default a vector holds at most 65,536 items and programs
read and write at most 1 MiB; SPL23 projects can raise these to 16,777,216 items
and 64 MiB. Only SPL23 programs can read or write non-text files. MIT for SPL-owned material; third-party notices
are included.
