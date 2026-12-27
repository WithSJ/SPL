#!/usr/bin/env bash
# Builds and tests everything on Linux or macOS, x86-64 or ARM.
set -euo pipefail
root="$(pwd)"
command -v rustc cargo cc
rustc -vV
cargo --version
cc --version
uname -srm
host="$(rustc -vV | sed -n 's/^host: //p')"
case "$host" in
  x86_64-unknown-linux-gnu|aarch64-unknown-linux-gnu)
    getconf GNU_LIBC_VERSION
    is_native() { readelf -h "$1" | grep 'ELF64'; } ;;
  aarch64-apple-darwin|x86_64-apple-darwin)
    is_native() { file "$1" | grep 'Mach-O 64-bit executable'; } ;;
  *) printf 'Untested host: %s\n' "$host" >&2; exit 1 ;;
esac
export CARGO_NET_OFFLINE=true
cargo metadata --offline --locked --no-deps --format-version 1 >/dev/null
# The logs of failed runs need an account; annotations are readable by all.
if ! cargo test --offline --locked --no-fail-fast --target "$host" >test.log 2>&1; then
  cat test.log
  grep -A8 'panicked at' test.log | cut -c1-900 | head -60 | sed "s/^/::error title=$host::/"
  exit 1
fi
cat test.log
# Window programs once more on real GTK widgets. A failure becomes an annotation,
# which is readable without the log.
if command -v xvfb-run && command -v ldconfig && ldconfig -p | grep -q 'libgtk-3\.so\.0'; then
  if ! SPL_TEST_WINDOW=1 xvfb-run -a cargo test --offline --locked --target "$host" --test gui_cli >gui.log 2>&1; then
    cat gui.log
    grep -A6 'panicked at' gui.log | cut -c1-900 | head -20 | sed 's/^/::error title=GTK::/'
    exit 1
  fi
  cat gui.log
else
  echo '::warning title=GTK::no xvfb-run or GTK 3 here: windows were not tested'
fi
cargo build --release --offline --locked --target "$host"
spl="$root/target/$host/release/spl"
spm="$root/target/$host/release/spm"
test -x "$spl"
test -x "$spm"
"$spm" --version
"$spm" --registry "$root/packages" search
is_native "$spl"
"$spl" --refine --dialect spl20 --version
"$spl" --refine --dialect spl22 --version
manifest_value() {
  # Normalize CR only in metadata read for this script; never modify fixtures.
  sed -n -e 's/\r$//' -e "s/^$1 //p" "$2"
}
project_cmd() {
  local manifest="$1" operation="$2" dialect
  dialect="$(manifest_value dialect "$manifest")"
  case "$dialect" in
    spl20|spl21|spl22|spl23) "$spl" --refine project "$operation" "$manifest" ;;
    spl[0-9]*) "$spl" project "$operation" "$manifest" ;;
    *) printf 'Unexpected manifest dialect: %s\n' "$dialect" >&2; return 1 ;;
  esac
}
for dir in "$root"/examples/projects/* "$root"/skills/spl-authoring/assets/*; do
  [[ -f "$dir/spl.project" ]] || continue
  (
    cd "$dir"
    if [[ -f spl.deps ]]; then "$spm" verify; fi
    project_cmd spl.project check
    project_cmd spl.project deps
    if grep -q '^test ' spl.project; then project_cmd spl.project test; fi
    for manifest in tests/*.project; do
      [[ -f "$manifest" ]] || continue
      project_cmd "$manifest" test
    done
    project_cmd spl.project build
    output="$(manifest_value output spl.project)"
    test -x "$output"
    is_native "$output"
  )
done
cd "$root"
for manifest in stdlib*-selftest.project; do project_cmd "$manifest" test; done
scratch="$(mktemp -d)"
# Whether this machine computes with OpenGL 4.3 or has to say no (error code 5).
printf 'module gl\nmain = gl.map "float f(int i) { return float(i) + x[0]; }" 3 [0.5]\n' >"$scratch/gl.s23"
gl="$(cd "$scratch" && SPL_TRUSTED_GPU=1 "$spl" run gl.s23)"
[[ "$gl" == 'Ok([0.5, 1.5, 2.5])' || "$gl" == 'Err(Custom(5))' ]]
echo "::notice title=gl.map on $host::$gl"
expect_status() {
  local expected="$1" diagnostic="$2"; shift 2
  local actual=0
  "$@" >"$scratch/probe.stdout" 2>"$scratch/probe.stderr" || actual=$?
  if [[ "$actual" != "$expected" ]] || [[ -s "$scratch/probe.stdout" ]] || ! printf '%s\n' "$diagnostic" | cmp -s - "$scratch/probe.stderr"; then
    printf 'Expected status %s, got %s; expected diagnostic: %s\n' "$expected" "$actual" "$diagnostic" >&2
    cat "$scratch/probe.stderr" >&2
    return 1
  fi
  printf 'PASS status %s: %s\n' "$actual" "$diagnostic"
}
mkdir -p "$scratch/root" "$scratch/outside"
printf 'outside\n' > "$scratch/outside/data.txt"
(
  cd "$scratch/root"
  printf 'module app\nmain args input = input\n' > main.s22
  printf 'safe\n' > input.txt
  ln -s ../outside external
  ln -s main.s22 source-link.s22
  expect_status 1 'spl22: source-link.s22:1:1: `source-link.s22` leads through a link' "$spl" --refine --dialect spl22 check source-link.s22
  ln -s ../outside build
  expect_status 2 'spl: `build/app.exe` leads through a link' "$spl" --refine --dialect spl22 compile main.s22
  test ! -e ../outside/app.exe
  unlink build
  "$spl" --refine --dialect spl22 compile main.s22
  test -x build/app.exe
  is_native build/app.exe
  expect_status 2 'host: path contains a link or reparse point' build/app.exe --input external/data.txt
  expect_status 2 'host: path contains a link or reparse point' build/app.exe --input input.txt --output external/new.txt
  test ! -e ../outside/new.txt
  ln -s input.txt input-link.txt
  expect_status 2 'host: input is a link or reparse point' build/app.exe --input input-link.txt
  build/app.exe --input input.txt --output copy.txt
  cmp input.txt copy.txt
  expect_status 3 'host: output already exists' build/app.exe --input input.txt --output copy.txt
  cmp input.txt copy.txt
  ln input.txt hardlink.txt
  expect_status 3 'host: output already exists' build/app.exe --input input.txt --output hardlink.txt
  cmp input.txt hardlink.txt
)
printf 'Preflight completed on %s.\n' "$host"
