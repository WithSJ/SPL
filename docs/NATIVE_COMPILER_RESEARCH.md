# A native SPL compiler, and how SPL could beat Rust: research and plan

Written on 2026-12-27. Research only: no compiler code changed. Measurements
in section 2 were taken on Linux x86-64 (Intel Xeon 2.6 GHz, 4 cores),
rustc 1.100.1, with the round 3 programs from [BENCHMARK_V3.md](BENCHMARK_V3.md).

## The result in short

1. **A new backend alone will not make SPL faster than Rust.** Today SPL is
   turned into Rust and built by rustc, which uses LLVM. Any backend that
   replaces it (our own, Cranelift, QBE) produces code that is at best as fast
   as LLVM's, and usually slower. Removing Rust from the path mainly buys
   faster builds (today about 1.2 s, mostly rustc) and independence, not speed.
2. **The measured gap to Rust is not in the backend.** Section 2: on the calc
   program (6.4x Rust on one core) raising rustc to `-O3` with `-Ctarget-cpu=native`
   changed nothing, and removing almost all overflow and index checks changed
   nothing either. On life (1.2x) the flags gave about 10% and the checks about
   2%. The cost is in how SPL represents data: every number is an `i64`, text
   is walked one character at a time through new lists, and values are copied
   where Rust would reuse a buffer.
3. **SPL can beat typical Rust where its rules give the compiler freedom Rust
   does not have:** values that cannot alias or change, whole-program
   compilation, automatic in-place reuse, loop fusion, automatic choice of
   narrow types and layouts, automatic multi-core and SIMD loops, and
   compile-time evaluation. Each is backed by an existing language or paper
   (section 5). SPL already beats Rust on one program (graph, on all cores).
4. **Beating expert, hand-tuned Rust in general is unlikely.** On a tight
   scalar loop both end up as the same machine code from LLVM at best. The
   honest target is: faster than the Rust an AI writes in one pass, on
   list-heavy and data-parallel work, with fewer tokens.
5. **"Kernel level" in practice means user space calling the kernel
   directly.** On Linux, raw system calls are a stable, documented interface,
   so a no-libc SPL runtime is possible. On Windows the system call numbers
   change between builds, so the stable layer is kernel32/ntdll, as Go does.
   Kernel modules and drivers are a different world (C or Rust only on Linux,
   Microsoft signing on Windows) and give no speed for ordinary programs. A
   direct syscall saves nanoseconds per call; it does not make computation
   faster.
6. **Recommended path:** first an SPL intermediate language (SIR) with
   SPL-specific optimisations (this is where the speed is), then a Cranelift
   backend for fast builds without rustc, then a small runtime of our own with
   direct system calls on Linux and kernel32 on Windows, and an LLVM backend
   for release speed. Keep the Rust backend as the reference that every other
   backend is tested against. About 100 to 150 work units in all (section 7),
   the first measurable speed win after about 25.

## 1. How SPL builds and runs today

The pipeline for SPL23 (`src/cli.rs`, `src/spl1d_*.rs`, `src/rustc.rs`):

1. **Parse and check** (`spl1d_parse.rs`, `spl1d_check.rs`, about 3,600
   lines): a typed, checked module. The checker is fast (`spl project check`
   3 to 6 ms in round 3).
2. **SPL-level rewrites** (`spl8_opt.rs`): inline field lets, hoist lengths,
   last-use moves (`spl1d_emit/consume.rs`).
3. **Emit Rust** (`spl1d_emit.rs` and `spl1d_emit/`, about 2,000 lines plus
   modules): one `std`-only Rust file with `#![forbid(unsafe_code)]`, the
   runtime pasted in (`spl11_host_runtime.rs`, dictionary and float runtimes),
   and the limits from the manifest substituted as constants
   (`spl23_limits.rs`). 1.9 to 5 KB of SPL become 41 to 61 KB of Rust.
4. **rustc** (`rustc.rs`): started directly with `-Copt-level=2 -Cpanic=abort
   -Cstrip=symbols`, source on stdin; builds are cached in `build/.spl-cache`.
   rustc uses LLVM to make machine code and links with the system linker
   (GNU `cc` on Linux, MinGW on Windows).
5. **`spl run`** uses a tree-walking interpreter (`src/interp*`) instead, with
   no rustc.

What the generated code looks like (the life program, `hsum`):

```rust
pub fn f_m0_hsum(v_0:&[i64],v_1:&[i64],v_2:&[i64],v_3:&[i64])->Vec<i64>{
  (&v_1[..]).iter().copied().map(|v_4|{ ...
    *usize::try_from(ix).ok().and_then(|i|xs.get(i))
       .unwrap_or_else(||trap("index",0,6,35)) ...
    l.checked_add(r).unwrap_or_else(||trap("overflow",0,6,28)) ...
  }).collect::<Vec<i64>>()}
```

So every cell of the life grid is an 8-byte `i64` (the Rust author used one
byte), every `map` builds a new `Vec`, every add is checked and every index is
checked. Rust is used in three roles: as the **implementation language** of
the compiler and tools, as the **target language** of code generation (so
rustc's type and borrow checker double-checks generated code), and as the
**backend** (LLVM, through rustc). The user's goal of "bypassing Rust" is about
the second and third roles; the compiler itself can stay in Rust.

Native features that need the operating system today come from Rust's `std`
and from small `unsafe` modules: GUI (`src/gui_runtime/`: GTK on Linux, Win32
on Windows), OpenGL (`src/gl_runtime/`), threads for parallel `map`, jobs and
HTTP (through curl). Any new backend has to give these a stable way to call
the system (section 4).

## 2. Measured: where the gap to Rust comes from

The generated Rust of two round 3 programs (`spl --dialect spl23 expand`,
manifest limits applied) was rebuilt three ways. Median of 7 runs, output
checked identical to Rust's and the oracle's.

| Program | Build | 1 core | All cores | Rust (`rustc -O`) |
| --- | --- | --- | --- | --- |
| life 512x512x200 | today (`-O2`) | 371 ms | 363 ms | 304 ms |
| | `-O3 -Ctarget-cpu=native -Ccodegen-units=1` | 334 ms | 326 ms | |
| | same, overflow and SPL index checks removed | 328 ms | 323 ms | |
| calc (680 KiB) | today (`-O2`) | 119 ms | 71 ms | 19 ms |
| | `-O3 -Ctarget-cpu=native -Ccodegen-units=1` | 119 ms | 71 ms | |
| | same, overflow and SPL index checks removed | 119 ms | 72 ms | |

"Checks removed" replaced `checked_add/sub/mul` with wrapping operations and
SPL's index lookups with plain Rust indexing (6 of 7 and 7 of 8 sites in life;
10 of 11 in calc). It is an upper bound on what check elimination could give
these programs, not a proposal.

What this shows:

- **Compiler flags:** about 10% on life, nothing on calc. Worth taking
  (stage 0), not a strategy.
- **Safety checks:** about 2% on life, nothing on calc. This matches the
  literature for loops that LLVM can already reason about; elsewhere checks
  cost more (section 5.3).
- **calc stays 6x slower than Rust** with every check and flag change. The
  cost is the program representation: characters through `text.codes`,
  `text.from_code` and `text.concat`, records rebuilt, lists copied
  (BENCHMARK_V3.md section 5, problems 1, 6 and 7). No backend fixes that; an
  SPL-level optimiser and better text built-ins do.
- **Build time:** rustc took 1,170 ms at `-O2` and 408 ms at `-O0` for the
  58 KB calc file. Cranelift-class backends compile roughly 10x faster than
  LLVM (section 3), so a native backend could bring builds well under 0.3 s.

## 3. Native backend options

| Option | Speed of code | Build speed | Effort for SPL | Linux + Windows x86-64 | ARM64 | Ships as |
| --- | --- | --- | --- | --- | --- | --- |
| **Rust source (today)** | LLVM -O2/-O3 | slow (about 1.2 s) | done | yes | yes | needs a Rust toolchain on the user's machine |
| **Lower-level Rust** (SIR to plain loops) | LLVM | slow | small | yes | yes | same |
| **C source** (to gcc/clang) | GCC/LLVM -O2 | medium | medium | Linux yes; Windows needs MinGW or clang | yes | needs a C compiler; C's undefined behaviour must be avoided in every line |
| **Cranelift** | about 1.2-2x slower than LLVM on compute | about 10x faster than LLVM | medium | yes (Windows x86-64 tested by rustc's own Cranelift backend) | Linux and macOS yes; Windows ARM64 no | a Rust crate inside `spl`; needs a linker |
| **LLVM directly** (textual IR or C API) | best | slow | medium-large | yes | yes | LLVM libraries (large) or bundled `clang`/`llc` |
| **QBE** | about 70% of LLVM (its own claim) | fast | medium | Linux yes; no Windows target | yes | small C program |
| **MLIR** | best for loop nests and tensors | slow | large | yes | yes | LLVM + MLIR libraries; heavy C++ dependency |
| **TPDE / copy-and-patch** | like LLVM -O0 or a bit better | 8-100x faster than LLVM -O0 | medium | x86-64 and ARM64 on Linux | yes | research-grade |
| **Own code generator** | years to approach LLVM | fastest possible | very large | we write both object formats (ELF, PE/COFF) and calling conventions | separate work | nothing external |

Evidence:

- Cranelift: a 2020 study found it about an order of magnitude faster to
  compile than LLVM, with code about twice as slow on some benchmarks; a
  Cranelift build of Cranelift itself took 40% less CPU time than with LLVM
  ([LWN, 2024](https://lwn.net/Articles/964735)). Its platform matrix lists
  Windows x86-64 as supported and tested, Windows ARM64 as not supported
  ([rustc_codegen_cranelift README](https://rust.googlesource.com/rust/+show/HEAD/compiler/rustc_codegen_cranelift/Readme.md)).
  The Rust project has a 2026 goal to improve it
  ([project goal](https://rust-lang.github.io/rust-project-goals/2026/improve-cg_clif-performance.html)).
- QBE "aims to provide 70% of the performance of industrial optimizing
  compilers in 10% of the code"; its targets are amd64 (Linux, macOS), arm64
  and riscv64, with no Windows target ([QBE](https://c9x.me/compile)).
- TPDE compiles LLVM IR 8 to 24 times faster than LLVM -O0 with run-time
  performance on par with -O0 on SPECint 2017
  ([Schwarz et al., 2025](https://arxiv.org/abs/2505.22610)).
- Copy-and-patch compiles about 100x faster than LLVM -O0 with code 14%
  faster than -O0 ([Xu and Kjolstad, OOPSLA 2021](https://arxiv.org/abs/2011.13127)).

What follows for SPL:

- **For build speed and freedom from rustc: Cranelift.** It is a Rust crate,
  so `spl` stays one binary; it covers both required systems on x86-64; code
  is slower than LLVM, so it suits `spl check`-speed feedback, `spl run`
  (replacing the interpreter) and tests.
- **For release speed: LLVM.** Nothing else on the list reliably matches it.
  Until an LLVM backend exists, the existing Rust backend *is* the LLVM
  backend, so keep it.
- **Not recommended now:** C (adds a second toolchain and C's undefined
  behaviour), QBE (no Windows), MLIR (very heavy for what SPL needs now),
  a fully own code generator (the largest effort, and slower code than LLVM
  for a long time). An own generator becomes reasonable later only for a
  simple, very fast debug tier, like the copy-and-patch idea.
- **The trusted base changes.** Today rustc's checker double-checks the
  generated code, which is why SPL can promise memory safety with
  `unsafe_code = "deny"`. A native backend makes the SPL compiler itself
  responsible: one codegen bug can corrupt memory. Mitigation: differential
  testing of every program on the interpreter, the Rust backend and the new
  backend, plus a random SPL program generator (fuzzer), on Linux and Windows
  CI.
- **Linking:** Cranelift and LLVM emit object files; something must link
  them. On Linux the system `cc`/`ld` (already required). On Windows, the
  MinGW linker used today, or `lld`; writing our own ELF and PE linker is
  possible later (stage 7) but not needed.

## 4. Going direct to the operating system

### Linux: raw system calls are stable

The kernel documents that "most interfaces (like syscalls) are expected to
never change and always be available"
([kernel ABI stable](https://docs.kernel.org/7.1/_sources/admin-guide/abi-stable.rst.txt)).
So an SPL runtime can call `read`, `write`, `mmap`, `openat`, `clone3`,
`futex`, `exit_group` with the `syscall` instruction and need no libc: a
static, freestanding ELF of a few kilobytes. Go has done this on Linux for
years. Cost: we must write our own memory allocator (on `mmap`), threads
(`clone3` and `futex`), and startup code, and give up what libc provides
(DNS resolution, locale, `dlopen` of GTK for the GUI). Window programs would
still have to load libc and GTK dynamically.

### Windows: system call numbers are not stable

Windows system call numbers change between Windows builds; the stable,
supported layer is the exported functions of `kernel32.dll`, `ntdll.dll` and
friends. Wine developers hit exactly this when numbers did not match a newer
Windows ([wine-devel](https://list.winehq.org/archives/list/wine-devel@list.winehq.org/thread/RNDWRYDMZ6GVVOFXL4PZVIYLE25DEUOC)).
Go's Windows port therefore never issues raw system calls; it loads DLLs with
`LoadLibraryExW`/`GetProcAddress` and calls their functions
([Go syscall/dll_windows.go](https://go.dev/src/syscall/dll_windows.go?m=text)).
SPL on Windows can still drop the C runtime (no `msvcrt`/`ucrt`), import only
`kernel32.dll` (`ReadFile`, `WriteFile`, `VirtualAlloc`, `CreateThread`,
`WaitOnAddress`) and stay small. Raw `syscall` instructions on Windows would
break on a Windows update and look like malware to security tools.

### macOS and OpenBSD for later

Both require system calls through libc: Go stopped making direct system calls
on OpenBSD, as it had already done for macOS and Solaris
([Go issue 36435](https://github.com/golang/go/issues/36435)), and OpenBSD's
`pinsyscalls` now enforces that system calls come from libc's stubs
([LWN](https://lwn.net/Articles/959883/)). So "no libc" is a Linux-only
option; the runtime needs one small OS layer per system anyway.

### What "kernel level" can realistically mean

| Level | What it is | Speed gain for ordinary SPL programs | Risk |
| --- | --- | --- | --- |
| Direct system calls (Linux) / kernel32 only (Windows) | user space, no libc | small: smaller binaries, faster start; each call saves nanoseconds against a kernel entry that costs far more | low |
| Fewer, bigger system calls (`mmap` a file, large buffered reads and writes, `io_uring` on Linux) | user space | real for I/O-heavy programs | low |
| Huge pages, `madvise`, pinning threads to cores | user space | some for big data | low |
| Kernel-bypass I/O (AF_XDP, DPDK-style user-space drivers) | user space owns a network card | large for packet processing only | medium; a driver in a high-level language is possible ([Emmerich et al.](https://arxiv.org/pdf/1909.06344)) |
| eBPF programs | small verified programs inside the Linux kernel | for tracing and packet filters, not for general code | medium |
| Kernel modules / drivers | code running in the kernel | none for computation | high: on Linux only C or Rust, unstable internal APIs; on Windows a driver must be signed through Microsoft's Partner Center ([Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings)); a bug crashes the whole machine |

Recommendation: SPL stays in user space. Give the runtime a small, typed `sys`
layer (written in SPL or a tiny Rust/assembly core, as the user's rule allows)
with direct Linux system calls and kernel32 on Windows, and expose to AI only
a few high-level SPL calls (`file.read`, `net.tcp`, `job.spawn`). Kernel
modules and drivers are out of scope: they would not make SPL faster, and
AI-written kernel code is a safety risk for the whole machine.

## 5. Where SPL could genuinely beat Rust

SPL's restrictions (values never change after creation, no pointers, no
shadowing, bounded loops, whole programs compiled at once) are exactly what an
optimiser wants. Each item says what it is, the evidence, and how much it is
likely to matter.

### 5.1 No aliasing, by design

Fortran beats C on array code largely because arrays cannot alias. Rust's
`&mut` also promises no aliasing, but rustc had to switch LLVM's `noalias`
off for years because of LLVM bugs
([rust-lang/rust#54878](https://www.github.com/rust-lang/rust/issues/54878)),
and shared references to data with interior mutability get no such promise.
SPL values never alias in a way that matters, so every loop can be reordered,
vectorised or split across cores without proof work. **Likely gain:** modest
alone; it is what makes 5.4 to 5.6 safe and automatic.

### 5.2 Whole-program compilation and specialisation

SPL already compiles a whole project into one unit. A compiler that sees
everything can inline across modules, specialise every function for the
constants and types it is called with, and delete everything unused; MLton
shows the approach for Standard ML
([MLton whole-program optimization](https://sources.debian.org/src/mlton/20130715-3/doc/guide/localhost/WholeProgramOptimization)).
Rust gets most of this from generics and LTO, so **likely gain:** small in
speed, large in binary size and build time (FUTURE_PLAN.md 1.5: emit only the
runtime parts a program uses).

### 5.3 Proving checks away

Zhang et al. measured Rust against C on algorithm benchmarks: 1.96x overhead
with all checks, 1.77x without overflow checks, 1.27x also without bounds
checks; bounds checks were about 53% of the overhead
([ASE 2022](https://par.nsf.gov/servlets/purl/10429295)). SPL's loops are
mostly `map`/`fold` over ranges and lists of known length, so a range
analysis on SIR can prove most indexes and many adds safe, and emit the
unchecked form only where proven (traps stay exactly where they could
happen). Section 2 shows this alone is about 2% on life; it matters more for
index-heavy code like graph. **Likely gain:** 0-30% depending on the program.

### 5.4 In-place reuse instead of copies (the biggest one for SPL today)

Koka's Perceus reference counting reuses a value's memory when it is the last
reference, so functional code runs in place ("functional but in-place"), and
its authors report performance "competitive with other state-of-the-art
memory collectors" ([Reinking et al., PLDI 2021](https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse/)).
Lobster's compile-time ownership analysis removes about 95% of runtime
reference count operations
([Lobster](https://aardappel.github.io/lobster/memory_management.html)).
For SPL this means: a list that is not used again is updated in place by
`map`, `keep`, `put`, `vec.push` and record updates, inside helpers and nested
loops too. That is BENCHMARK_V3 problems 1 and 7 (hidden copies, memory 2.5x
to 14x Rust). **Likely gain:** large on calc, ledger and life memory; this is
the main step to reach Rust speed at all.

### 5.5 Fusion: no intermediate lists

`map` into `keep` into `fold` can become one loop with no lists in between.
Futhark does this for whole programs and is "competitive with hand-written GPU
code", from 0.6x to 16x on 16 benchmarks
([Henriksen et al., PLDI 2017](https://www.futhark-lang.org/publications/pldi17.pdf)).
Rust iterators fuse too, but only when the programmer writes one iterator
chain; SPL can fuse across `let`, helpers and the life program's
`hsum`/`vsum` pair. **Likely gain:** 1.5-3x on list pipelines, less memory.

### 5.6 Choosing data layout for the programmer

The life grid is `i64` in SPL and one byte in Rust: 8 times the memory
traffic. SPL knows every value's range from the program (cells are 0 or 1,
bytes are 0 to 255, character codes fit in 32 bits), so the compiler can pick
`u8`/`i32` storage, bit sets and struct-of-arrays layouts on its own, which a
Rust programmer must choose by hand. Halide shows the power of separating
"what to compute" from "how to lay it out and schedule it": its versions were
up to about 2x faster than hand-optimised code with much less code
([Ragan-Kelley et al., SIGGRAPH 2012](https://people.csail.mit.edu/jrk/halide12/halide12.pdf)).
**Likely gain:** 1.2-4x on grid, image and byte work. This is where SPL can
beat *typical* Rust, since a typical Rust program uses `Vec<i64>` or
`Vec<String>` too.

### 5.7 Automatic multi-core and SIMD

SPL already spreads some `map`/`fold` bodies over cores, and that is why graph
beats Rust on all cores. Extending it by list size (FUTURE_PLAN.md 1.2) and
adding SIMD for maps over narrow arrays gives speedups that idiomatic
single-threaded Rust does not get. ISPC showed large speedups from compiling
plain per-element code to SIMD lanes
([Pharr and Mark, InPar 2012](https://www.pharr.org/matt/assets/ispc.pdf)).
**Likely gain:** up to the core count times the SIMD width on data-parallel
work; none on sequential code like the calc parser.

### 5.8 Compile-time evaluation and arenas

Zig evaluates ordinary code at compile time (`comptime`) to specialise and
precompute ([Zig comptime](https://kristoff.it/blog/what-is-zig-comptime/));
SPL's pure functions with constant arguments can be folded the same way
without new syntax. Memory for one job or one request can come from an arena
freed at once, which is cheaper than many small frees. **Likely gain:** small
to medium, program-dependent.

### 5.9 Claims to treat with care

Mojo's own comparison credits borrowing by default, eager destruction and
SIMD-first types for beating Rust, but on one recursive benchmark run on
different machines ([Modular](https://www.modular.com/blog/mojo-vs-rust-is-mojo-faster-than-rust)).
The ideas are sound (5.4, 5.7); the numbers are not evidence.

### Where beating Rust is unlikely

- Tight scalar code that a Rust expert wrote with the right types, iterators
  and maybe `unsafe`/SIMD: both reach the same LLVM output at best.
- Sequential, branchy code (the calc parser): no parallelism or SIMD to find;
  the goal there is to reach Rust, not beat it.
- Anything measured with an own or Cranelift backend: expect 1.2-2x slower
  than LLVM until the LLVM backend exists.
- Direct system calls or "kernel level" access: they shave call overhead, not
  computation.

## 6. Design: an SPL intermediate language (SIR)

All of section 5 needs one thing that SPL does not have today: a typed,
low-level representation between the checker and the backends. Today the
emitter goes straight from the checked tree to Rust text, so each optimisation
is a special case in the emitter (`emit_project_moves`,
`emit_project_borrowed_calls`, `fused_count` and others in `cli.rs`).

SIR, in short:

- functions of basic blocks in SSA form; types `i8..i64`, `u8`, `f64`, `bool`,
  pointers to SPL-owned buffers, and SPL's own list, text, record and
  dictionary layouts made explicit;
- every trap (`overflow`, `index`, `limit`, `div-by-zero`) is an explicit
  instruction with its source position, so an optimisation can only remove
  one by proving it cannot fire, and the trap messages stay exactly as today;
- uniqueness (last use) and ranges known per value;
- passes: last-use moves and in-place reuse, fusion, range analysis and check
  removal, narrow types and layout, parallel and SIMD loops, constant folding,
  dead code removal;
- backends from SIR: Rust (kept as reference), Cranelift, later LLVM; and an
  SIR interpreter for `spl run`.

The user's rule holds: the AI sees only the small SPL API; libraries are
written in SPL and compiled through SIR like user code; the runtime core
(allocator, threads, system calls) is a small trusted layer underneath.

## 7. Staged roadmap

A work unit (WU) is one focused piece of work that ends in a reviewed,
tested PR with green Linux and Windows CI. Estimates are rough and include
tests.

At every stage, measure with the round 3 harness (`bench/run_bench_v3.py`)
plus the ray tracer (`benchmarks/raytracer`): run time on 1 core and all
cores, peak memory, build time, binary size, and outputs against the oracles.
A stage may not slow down any workload by more than 3% or change any output
or trap.

| Stage | What | WU | Target to measure |
| --- | --- | --- | --- |
| 0 | Cheap wins on today's path: `-O3 -Ccodegen-units=1` for release builds, `-Ctarget-cpu` only as an opt-in (a portable binary must run on any x86-64) | 1-2 | life about 10% faster (section 2); calc unchanged |
| 1 | SIR: lower checked SPL23 to SIR; Rust backend from SIR producing the same results; SIR interpreter for `spl run` | 10-15 | all tests and benchmarks identical; no speed change |
| 2 | SIR passes for speed: in-place reuse and last-use moves everywhere, fusion, byte-level text views (FUTURE_PLAN.md 1.1, 1.3, 1.6), range-based check removal, narrow types | 15-25 | calc from 6.4x to under 2x Rust on 1 core; memory under 2x Rust; life on 1 core at or below Rust |
| 3 | Parallel and SIMD: size-aware parallel `map` (FUTURE_PLAN.md 1.2), SIMD loops over narrow arrays | 8-12 | life and graph on all cores faster than Rust; no 1-core regression |
| 4 | Cranelift backend from SIR: object files, linked with the system linker; Linux and Windows x86-64 | 15-20 | build under 0.3 s; run time within 1.5x of the Rust backend; differential tests on every program |
| 5 | Own runtime layer: Linux raw system calls and no libc for programs without GUI; Windows kernel32 only, no C runtime | 8-12 | binary size and start-up time; no run-time loss |
| 6 | LLVM backend from SIR (textual IR to a bundled LLVM, or the LLVM C API) for release builds; the Rust backend remains as reference | 15-25 | run time equal to or better than the Rust backend; no rustc needed at all |
| 7 | Hardening: random SPL program generator (fuzzer), three-way differential testing, ARM64 Linux | 10-15 | zero mismatches over a large generated corpus |
| 8 (optional) | Own simple code generator for a very fast debug tier (copy-and-patch style) or own linker | 20-40 | build under 50 ms |

Total for stages 0 to 7: about 80 to 125 WU; with stage 8 about 100 to 165.
The first real speed win comes at the end of stage 2 (about 25 to 40 WU).
Rust leaves the build path completely only at stage 6; with stage 4 alone,
everyday builds no longer need rustc but release builds still use it.

## 8. Risks

- **Memory safety:** the biggest. Today rustc checks generated code; with a
  native backend the SPL compiler is the only guard. Stage 7 and the kept Rust
  backend are the answer; no native backend becomes the default before it has
  passed differential testing on all tests, benchmarks and a fuzzed corpus.
- **Windows parity:** every stage must pass Windows CI; Cranelift has no
  Windows ARM64; raw system calls are Linux-only by design.
- **Dependencies:** Cranelift is a pure Rust crate (fine for the locked,
  offline build if vendored); LLVM is large to ship.
- **Effort spent where it does not show:** a backend changes build time, not
  run time. The plan puts SIR passes (stage 2) before backends for that
  reason.
- **Benchmark honesty:** the round 3 graph win came partly from a better
  algorithm in the SPL program. Future rounds should give both languages the
  same algorithm before claiming a language win.

## Sources

- Benchmarks and plans in this repository: [BENCHMARK_V3.md](BENCHMARK_V3.md), [FUTURE_PLAN.md](FUTURE_PLAN.md).
- Cranelift: [LWN 2024](https://lwn.net/Articles/964735), [rustc_codegen_cranelift README](https://rust.googlesource.com/rust/+show/HEAD/compiler/rustc_codegen_cranelift/Readme.md), [Rust 2026 project goal](https://rust-lang.github.io/rust-project-goals/2026/improve-cg_clif-performance.html).
- QBE: [c9x.me/compile](https://c9x.me/compile).
- TPDE: [arXiv 2505.22610](https://arxiv.org/abs/2505.22610). Copy-and-patch: [arXiv 2011.13127](https://arxiv.org/abs/2011.13127).
- Linux syscall stability: [kernel.org ABI stable](https://docs.kernel.org/7.1/_sources/admin-guide/abi-stable.rst.txt).
- Windows syscalls: [wine-devel thread](https://list.winehq.org/archives/list/wine-devel@list.winehq.org/thread/RNDWRYDMZ6GVVOFXL4PZVIYLE25DEUOC), [Go syscall/dll_windows.go](https://go.dev/src/syscall/dll_windows.go?m=text).
- libc-only systems: [Go issue 36435](https://github.com/golang/go/issues/36435), [LWN on OpenBSD pinsyscalls](https://lwn.net/Articles/959883/).
- Windows driver signing: [Microsoft driver signing offerings](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings).
- User-space drivers: [Emmerich et al., The Case for Writing Network Drivers in High-Level Programming Languages](https://arxiv.org/pdf/1909.06344).
- Rust check costs: [Zhang et al., Towards Understanding the Runtime Performance of Rust, ASE 2022](https://par.nsf.gov/servlets/purl/10429295).
- Rust noalias history: [rust-lang/rust#54878](https://www.github.com/rust-lang/rust/issues/54878).
- Perceus: [Reinking et al., Microsoft Research](https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse/). Lobster: [memory management](https://aardappel.github.io/lobster/memory_management.html).
- Futhark: [PLDI 2017 paper](https://www.futhark-lang.org/publications/pldi17.pdf). Halide: [SIGGRAPH 2012 paper](https://people.csail.mit.edu/jrk/halide12/halide12.pdf).
- ISPC: [Pharr and Mark, 2012](https://www.pharr.org/matt/assets/ispc.pdf). MLton: [whole-program optimization](https://sources.debian.org/src/mlton/20130715-3/doc/guide/localhost/WholeProgramOptimization). Zig comptime: [kristoff.it](https://kristoff.it/blog/what-is-zig-comptime/).
- Mojo claims: [Modular blog](https://www.modular.com/blog/mojo-vs-rust-is-mojo-faster-than-rust).
