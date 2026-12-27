#!/usr/bin/env bash
# Keeps regenerable output out of git. Fails if a build output, binary or
# release archive is committed (exe, dll, so, o, rlib, pdb, zip, tar.gz, 7z ...
# or anything under target/ or build/ other than .gitkeep, outside fixtures/);
# such files are made
# again by a build and belong on GitHub Releases. Other files over the size
# limit (default 5 MiB) only get a warning: source code is never blocked.
set -euo pipefail
limit="${1:-5242880}"
status=0
while IFS= read -r -d '' file; do
  [[ -f "$file" ]] || continue
  case "$file" in
    target/*|*/target/*|build/*|*/build/*) generated=1 ;;
    # Inputs of tests, such as archives and 3D meshes, are source.
    */fixtures/*) generated=0 ;;
    *.exe|*.dll|*.so|*.dylib|*.o|*.obj|*.a|*.lib|*.rlib|*.pdb|*.zip|*.tar.gz|*.tgz|*.7z|*.rar) generated=1 ;;
    *) generated=0 ;;
  esac
  if [[ "$file" == */build/.gitkeep || "$file" == build/.gitkeep ]]; then generated=0; fi
  # Test fixtures are hand-made inputs (a zip or .obj to read), not build output.
  if [[ "$file" == fixtures/* || "$file" == */fixtures/* ]]; then generated=0; fi
  if (( generated )); then
    printf 'Generated file committed (build it again or put it on GitHub Releases): %s\n' "$file" >&2
    status=1
    continue
  fi
  size=$(wc -c < "$file")
  if (( size > limit )); then
    printf '::warning file=%s::Large file (%d bytes, over %d). Allowed, but check it is source and not generated.\n' "$file" "$size" "$limit"
  fi
done < <(git ls-files -z)
if (( status == 0 )); then printf 'No generated files committed.\n'; fi
exit "$status"
