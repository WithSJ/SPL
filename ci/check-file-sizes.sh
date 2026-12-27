#!/usr/bin/env bash
# Fails if any committed file is larger than the limit (default 5 MiB), so build
# output, binaries and release archives never end up in git. They belong on
# GitHub Releases.
set -euo pipefail
limit="${1:-5242880}"
status=0
while IFS= read -r -d '' file; do
  [[ -f "$file" ]] || continue
  size=$(wc -c < "$file")
  if (( size > limit )); then
    printf 'File too large for git (%d bytes, limit %d): %s\n' "$size" "$limit" "$file" >&2
    status=1
  fi
done < <(git ls-files -z)
total=$(git ls-files -z | xargs -0 cat 2>/dev/null | wc -c)
if (( status == 0 )); then printf "Committed files: %d bytes in total, none over %d bytes.\n" "$total" "$limit"; fi
exit "$status"
