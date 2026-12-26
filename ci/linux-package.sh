#!/usr/bin/env bash
set -euo pipefail
root="$(pwd)"
host="$(rustc -vV | sed -n 's/^host: //p')"
[[ "$host" == x86_64-unknown-linux-gnu ]]
[[ "$(rustc --version)" == 'rustc 1.100.1 '* ]]
[[ "$(getconf GNU_LIBC_VERSION)" == 'glibc 2.39' ]]
spl="$root/target/$host/release/spl"
test -x "$spl"
# Never include a checkout, credentials, build files or system libraries.
out="$root/linux-release-output"
mkdir "$out"
scratch="$(mktemp -d)"
name=SPL-Linux-x86_64-v0.2.2
stage="$scratch/$name"
mkdir -p "$stage/bin" "$stage/notices"
install -m 0755 "$spl" "$stage/bin/spl"
cp LICENSE "$stage/"
# These exact frozen notices accompany Rust stdlib and GCC runtime terms.
# No Windows/MinGW runtime or system library is bundled.
printf '%s  %s\n' 626556344c12679d7cab2c1aa2ce80de01937b62c2c88c62f0650a469be18799 notices/Rust-1.100.1-COPYRIGHT-library.html | sha256sum -c -
cp notices/Rust-1.100.1-COPYRIGHT-library.html "$stage/notices/"
cp notices/GCC-16.2.0-COPYING.RUNTIME.txt notices/GCC-16.2.0-COPYING3.txt "$stage/notices/"
cat >"$stage/README.txt" <<'EOF'
SPL v0.2.2 Linux x86-64 compiler distribution
Compiler source is unchanged from v0.2.1; internal compiler --version remains 0.1.0.
Tested on Ubuntu 24.04 x86-64 with glibc 2.39 and Rust 1.100.1.
Other distributions, libc versions and architectures have not been validated.
No Rust toolchain, linker, system library or Windows runtime is bundled.
GCC license and runtime exception texts are included conservatively; see BUILD.txt
for the actual host compiler and dynamic library dependency list.

Verify package after extraction:
  sha256sum -c SHA256SUMS.txt
  ./bin/spl --refine --dialect spl20 --version

Check, expand and deps do not require Rust. Native compile/build/test require
edition-2024-capable native rustc and a working GNU linker on PATH.
The generated output names retain the .exe suffix for project compatibility;
on Linux the actual files are executable ELF binaries.
Run SPL from the chosen project root, not from the compiler directory.
See the separate matching source archive for complete docs, examples, standard
library, project-local AI skill and tests.
EOF
{
  printf 'Validated CI commit: '; git rev-parse HEAD
  printf 'Compiler source release: '; git rev-parse 'FETCH_HEAD^{commit}'
  rustc -vV
  cargo --version
  cc --version
  uname -srm
  getconf GNU_LIBC_VERSION
  readelf -h "$stage/bin/spl"
  readelf -d "$stage/bin/spl" | grep NEEDED
} >"$stage/BUILD.txt"
(
  cd "$stage"
  find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum > "$scratch/manifest"
  mv "$scratch/manifest" SHA256SUMS.txt
  sha256sum -c SHA256SUMS.txt
)
tar --format=ustar -czf "$out/$name.tar.gz" -C "$scratch" "$name"
(
  cd "$out"
  sha256sum "$name.tar.gz" > SHA256SUMS.txt
  sha256sum -c SHA256SUMS.txt
)
mkdir "$scratch/unpacked"
tar -xzf "$out/$name.tar.gz" -C "$scratch/unpacked"
(
  cd "$scratch/unpacked/$name"
  sha256sum -c SHA256SUMS.txt
  test -x bin/spl
  readelf -h bin/spl | grep ELF64
  ./bin/spl --refine --dialect spl20 --version
  ./bin/spl --refine --dialect spl22 --version
)
mkdir "$scratch/smoke"
(
  cd "$scratch/smoke"
  printf 'module app\nmain = 42\n' > main.s20
  "$scratch/unpacked/$name/bin/spl" --refine --dialect spl20 check main.s20
  "$scratch/unpacked/$name/bin/spl" --refine --dialect spl20 compile main.s20
  test "$(build/app.exe)" = 42
)
cat "$out/SHA256SUMS.txt"
