#!/usr/bin/env bash
# Windows x86-64 GNU check, the same target the repository builds by default
# (.cargo/config.toml). Runs in Git Bash on a GitHub Windows runner.
set -euo pipefail
root="$(pwd)"
target=x86_64-pc-windows-gnu
for dir in /c/mingw64/bin /c/msys64/mingw64/bin /c/msys64/ucrt64/bin; do
  if [[ -x "$dir/gcc.exe" ]]; then export PATH="$dir:$PATH"; break; fi
done
command -v rustc cargo gcc
rustup target add "$target"
rustc -vV
cargo --version
gcc --version | head -1
export CARGO_NET_OFFLINE=true
cargo metadata --offline --locked --no-deps --format-version 1 >/dev/null
# Plain cargo commands: the default target comes from .cargo/config.toml.
# The logs of failed runs need an account; annotations are readable by all.
if ! SPL_TEST_WINDOW=1 cargo test --offline --locked --no-fail-fast >test.log 2>&1; then
  cat test.log
  grep -A8 'panicked at' test.log | cut -c1-900 | head -60 | sed 's/^/::error title=Windows::/'
  exit 1
fi
cat test.log
cargo build --release --offline --locked
spl="$root/target/$target/release/spl.exe"
spm="$root/target/$target/release/spm.exe"
test -f "$spl"
test -f "$spm"
is_pe() { [[ "$(head -c 2 "$1")" == MZ ]]; }
is_pe "$spl"
is_pe "$spm"
"$spm" --version
"$spm" --registry "$root/packages" search
"$spl" --refine --dialect spl20 --version
"$spl" --refine --dialect spl23 --version
manifest_value() {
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
  printf '== %s\n' "${dir#"$root"/}"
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
    test -f "$output"
    is_pe "$output"
  )
done
cd "$root"
for manifest in stdlib*-selftest.project; do project_cmd "$manifest" test; done
scratch="$(mktemp -d)"
(
  cd "$scratch"
  printf 'module app\nmain args input = input\n' > main.s22
  printf 'safe\n' > input.txt
  "$spl" --refine --dialect spl22 compile main.s22
  is_pe build/app.exe
  build/app.exe --input input.txt --output copy.txt
  cmp input.txt copy.txt
  status=0
  build/app.exe --input input.txt --output copy.txt 2>/dev/null || status=$?
  test "$status" = 3
  cmp input.txt copy.txt
)
printf 'Windows preflight completed.\n'
