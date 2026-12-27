# SPL future plan

Written on 2026-12-27, when new development stopped. Everything below is still
to do, ranked by how much it would help an AI write correct, fast SPL with few
tokens. The numbers in brackets are the problem numbers in
[BENCHMARK_V3.md](BENCHMARK_V3.md), section 5.

## Done before this plan

Round 3 fixes in main: hidden copies in helpers and nested loops, with a
`spl check` warning [1]; the output newline in SPL.md [2]; character literals,
lists of tuples and dictionaries in records [3]; a default list limit of
1,048,576, so a 1 MiB input needs no `limit` line [4]; clearer messages for a
missing `fold` seed and an untyped `[]` [5]; line continuation [8]; a build
cache for unchanged programs [9]; and `text.split` bodies on all cores [10,
part]. The next step for these is benchmark round 4, run from scratch.

## 1. Language and compiler (next)

1. **Faster text scanning [6].** `text.byte t i`, `text.cut t start count`
   (byte offsets), `text.is_digit`, `text.is_alpha` and `text.is_space` on a
   code. They work in the compiler and in `spl run` on branch `r3/text`, but
   still need tests, SPL.md lines, and a check that the calc program gets
   closer to Rust (6.4x on one core in round 3).
2. **Big `map` on all cores [10].** A `map` whose body has no loop is never
   spread over threads (life, 262,144 cells). Tried on 2026-12-27: letting
   such maps run in parallel made life about 10% slower and a 1,000,000-item
   `sum map` 12 ms to 15 ms on 4 cores, because each map takes under a few
   milliseconds and starting threads costs more. Not merged. A real gain needs
   threads that stay alive between maps (which needs code that the generated
   programs forbid) or several generations fused into one pass.
3. **Memory [7].** 2.5x to 14x Rust. Let `map` and `keep` consume a list that is
   not used again (the same last-use analysis as [1]), and keep token text as
   slices of the input instead of owned copies.
4. **Named constants or a small enum [3, rest].** For example
   `enum Tok int name sym`, so loop states stop using magic numbers.
   Tuples or dictionaries inside tuples are also still missing.
5. **Smaller generated code [9].** 1.9 to 5 KB of SPL become 41 to 61 KB of
   Rust; emit only the runtime parts a program uses. The first build is still
   about 1.2 s, mostly rustc.
6. **`text.split` parts bound by `let`.** Loops over a split read the parts in
   place, but parts bound by `let` and read with `at` are still owned copies.
7. **Outer `it` in an inner loop.** Today the way is to name it first
   (`map rows let r it map r + it len r`, in SPL.md). A direct spelling would
   save tokens.
8. **Records with more than 8 fields.** The 8-field limit forces programs to
   split one record into two.

## 2. Libraries in SPM (general, for any program)

Each library follows the SPM rule: built for AI, with short, layered docs.

1. **HTTPS without curl:** requests from SPL itself, so a program does not
   depend on a curl binary.
2. **SQLite writes:** inserts and updates, not only reads.
3. **Regular expressions:** a bounded, safe `regex` package.
4. **Live progress in the GUI:** a window that shows a running job's progress
   while it works.
5. **Browser control:** opening pages and filling forms from a program, with
   clear limits on what it may do.

## 3. Networking

An AI calls everything through a short SPL API, so a program takes few tokens
and runs fast. Underneath, the runtime uses vetted Rust code where that is
faster or safer (sockets, DNS, TLS); the protocol libraries above it are SPL
packages in SPM with short, layered docs.

1. **Low level:** TCP client and server, UDP, DNS lookup, timeouts and byte
   buffers, all bounded like the rest of SPL. Done for job programs: `tcp`,
   `udp` and `dns` commands to allowed addresses. A raw TCP server is next.
2. **Protocols, in this order:** HTTP/1.1 client and server, URL and query
   parsing, HTTPS (TLS from a vetted Rust crate), WebSocket, SMTP, DNS
   messages, MQTT, FTP, HTTP/2. Done: the HTTP/1.1 client (`http`), the server
   (`accept` and `respond`, with `allow listen`, about 9,000 requests a second
   on one core), and URL and query parsing (`enc/url`).

## 4. Cryptography

The same rule: a short SPL API, backed in the runtime by audited Rust crypto
crates, checked in SPL tests against the official test vectors (NIST, RFC).

1. **Hashes and MACs:** SHA-256, SHA-512, SHA-1 (legacy), SHA-3, BLAKE2,
   HMAC, HKDF, PBKDF2, Argon2.
2. **Ciphers:** AES-GCM, ChaCha20-Poly1305.
3. **Public key:** X25519, Ed25519, RSA, ECDSA P-256.
4. **Secure random** from the operating system.

Generated programs are built with `rustc` alone today, so using crates means
building them with their dependencies; the build cache keeps rebuilds fast.

## 5. Measuring AI use every week

The claim "SPL takes fewer tokens" needs a number that is measured again
after every change. Plan and design: [EVAL_PLAN.md](EVAL_PLAN.md).

1. About 100 tasks, small and large, each with a task text, a hidden input
   and a checker.
2. For each task an AI writes SPL and Python from the task text; the score is
   tokens used, attempts, and whether the first try passed.
3. A script runs it on demand and a weekly job runs it with a model API key.

## 6. Package security in SPM

`spl.lock` already records a SHA-256 for every installed file. Add a signature
for each package version, checked before install and before every build, so
that an AI cannot pick up a changed or fake package. Design: [SPM_SECURITY.md](SPM_SECURITY.md).

## 7. A frozen language

SPL23 becomes SPL 1: its syntax and built-ins keep their meaning, new things
come as new names or libraries, and a compatibility corpus in CI holds the
promise. Design: [STABILITY_AND_ASK.md](STABILITY_AND_ASK.md).

## 8. `spl ask`

`spl ask count words` prints one tested example in two or three lines, from a
table of recipes and the installed packages, offline. Design: the same file.

## 9. Permissions asked once

A program declares in `spl.project` which folders, sites and programs it
needs; the user is asked once and the answer is saved; everything else is
refused, libraries included. Design: [PERMISSIONS_AND_JSON_ERRORS.md](PERMISSIONS_AND_JSON_ERRORS.md).

## 10. JSON errors

`spl check --json` prints each problem as one short JSON line with the place,
the error and a fix. Design: the same file.

## 11. Housekeeping

1. **Benchmark round 4:** rerun round 3 from scratch on current main.
