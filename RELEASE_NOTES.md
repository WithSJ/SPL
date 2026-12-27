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
  `gl.map` computes lists using trusted GLSL on robust OpenGL contexts (opt in per process with `SPL_TRUSTED_GPU=1`) (docs/GPU.md).
- **No Rust needed to run**: `spl run app.s23` and `spl project test --interpret`.
- **Formatter**: `spl fmt`, and `spl fmt --check` for scripts.
- **All processors**: `map` and `keep` with slow bodies run in parallel, with the same
  results and traps.
- **ARM Linux and macOS**: tested on every change, with their own archives.
- **AI memory**: `spl mem ask`, trap cards and an `spl-mcp` server, so an AI loads only
  the SPL facts a task needs.
- **Benchmark rounds 1–3**: see docs/BENCHMARK_V1.md, docs/BENCHMARK_V2.md and docs/BENCHMARK_V3.md for the measured tasks and their limitations.
- **New operations and execution improvements** include stable list sorting, text formatting, streaming split input, parallel split parsing and cached builds of unchanged SPL23 programs.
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

The release workflow requires the native test suite and example checks on Windows x86-64,
Linux x86-64/ARM64 and macOS ARM64/x86-64. It verifies the archive contents and checksums
before making the prerelease visible. A GPU fallback result does not confirm hardware dispatch;
canvas windows are supported on Windows and Linux only.

## Limits

Not production-ready. By default a vector holds at most 65,536 items and programs
read and write at most 1 MiB; SPL23 projects can raise these to 16,777,216 items
and 64 MiB. Only SPL23 programs can read or write non-text files. MIT for SPL-owned material; third-party notices
are included.
