#!/usr/bin/env bash
set -euo pipefail
root="$(pwd)"
command -v rustc cargo cc readelf
rustc -vV
cargo --version
cc --version
uname -srm
getconf GNU_LIBC_VERSION
host="$(rustc -vV | sed -n 's/^host: //p')"
[[ "$host" == x86_64-unknown-linux-gnu ]]
export CARGO_NET_OFFLINE=true
cargo metadata --offline --locked --no-deps --format-version 1 >/dev/null
cargo test --offline --locked --target "$host"
# Window programs once more on real GTK widgets. A failure becomes an annotation,
# which is readable without the log.
if command -v xvfb-run && ldconfig -p | grep -q 'libgtk-3\.so\.0'; then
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
readelf -h "$spl"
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
    readelf -h "$output" | grep 'ELF64'
  )
done
cd "$root"
for manifest in stdlib*-selftest.project; do project_cmd "$manifest" test; done
scratch="$(mktemp -d)"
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
  readelf -h build/app.exe | grep 'ELF64'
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
printf 'Linux preflight completed.\n'
