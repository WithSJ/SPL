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
cargo build --release --offline --locked --target "$host"
spl="$root/target/$host/release/spl"
test -x "$spl"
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
    spl20|spl21|spl22) "$spl" --refine project "$operation" "$manifest" ;;
    spl[0-9]*) "$spl" project "$operation" "$manifest" ;;
    *) printf 'Unexpected manifest dialect: %s\n' "$dialect" >&2; return 1 ;;
  esac
}
for dir in "$root"/examples/projects/* "$root"/skills/spl-authoring/assets/*; do
  [[ -f "$dir/spl.project" ]] || continue
  (
    cd "$dir"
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
# The public project loop already ran JSON check/deps, its distinct 13-case
# tests/public.project and the original manifest build. Reuse that exact binary
# here: no duplicate compile or fixture execution. Validate exact file bytes too.
(
  cd "$root/examples/projects/json-tape"
  test "$(grep -c '^test ' tests/public.project)" = 13
  test -x build/json_tape.exe
  readelf -h build/json_tape.exe | grep ELF64
  expected=fixtures/nested_duplicate.expected.txt
  build/json_tape.exe --input fixtures/nested_duplicate.json > "$scratch/json.stdout" 2> "$scratch/json.stderr"
  test ! -s "$scratch/json.stderr"
  cmp "$expected" "$scratch/json.stdout"
  test ! -e ci-output.txt
  build/json_tape.exe --input fixtures/nested_duplicate.json --output ci-output.txt > "$scratch/json.file.stdout" 2> "$scratch/json.file.stderr"
  test ! -s "$scratch/json.file.stdout"
  test ! -s "$scratch/json.file.stderr"
  head -c -1 "$expected" > "$scratch/json.file.expected"
  cmp "$scratch/json.file.expected" ci-output.txt
  expect_status 3 'host: output already exists' build/json_tape.exe --input fixtures/scalar.json --output ci-output.txt
  cmp "$scratch/json.file.expected" ci-output.txt
  printf 'JSON tape: 13 public fixture cases and 3 native stdout/file/no-overwrite checks passed.\n'
)
printf 'Linux v0.2.4 preflight completed.\n'
