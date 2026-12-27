# v0.2.4 JSON raw tape library/sample evaluation

Pure strict Unicode-scalar JSON raw tape in SPL; exact unchanged compiler
90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50,
existing skill v0.3.0 unchanged. JSON tape retains ordered duplicate keys
and original number lexemes, raw tokens not decoded DOM; bounded input
32768 bytes / 8192 tape tokens / depth64 / 4096 raw string/number cap, negative error
rows. Library/sample only, not a new compiler built-in.

Untouched Claude first draft 2 modules,7367 source bytes; local reported
source2589 + manifest23 proxy tokens, not actual provider billing, hidden
reasoning or cold context. Independent 267 datasets in both raw stdout and
file modes = 534/534 exact raw checks; 24/24 stress, separate 9/9 host safety
checks (separate roots); no repairs. Windows app only verified here. Original public
contract/source/manifest preserved; separate public synthetic fixture
manifest, hidden datasets and oracle not published.

Median 16.775ms on 31.5KiB input (no matched comparator), limited to
measured workload; no universal speed, memory, resource or security claim.
No new Linux application timing or verification claim. Existing Linux
compiler release remains unchanged and previously verified.

Source example examples/projects/json-tape; Windows projects/json-tape.
Original src/json_tape.s22, src/main.s22, CONTRACT.md, BUILD.md, spl.project
and SHA256SUMS.txt preserved exactly. Separate tests/public.project contains
13 public synthetic cases (nested duplicates, Unicode raw, scalar, malformed
number/trailing comma/extra root/empty/high surrogate, depth/input/raw token/
token cap and argv). All 13 native cases passed. From the example root:
```powershell
& $spl --refine project check
& $spl --refine project deps
& $spl --refine project test tests/public.project
& $spl --refine project build
.\build\json_tape.exe --input fixtures/nested_duplicate.json
.\build\json_tape.exe --input fixtures/nested_duplicate.json --output tape.txt
```
Output lines tag:start:count (Unicode-scalar offsets), stdout adds final LF;
file exact bytes without trailing LF. No payload args (ERROR:ARGS).
Negative tags -1 malformed, -2 byte cap, -3 token cap, -4 depth cap,
-5 raw string/number cap; count0 and ordinary exit0 for parser error row.
Existing output refused exit3. See example CONTRACT.md for exact tags,
parser behavior/limits and README for root-relative library reuse;
historical BUILD.md preserved. New example 34 files.

Fresh v0.2.4 Windows gate: clean locked 436 passed, zero failed, one inherited
ignored (36 groups); rebuild SHA-256
D71083B7871B6D15E3E0A96DF12EF15539D0999869C43362D8AB64EFCD00C3D2
differs from unchanged shipped 90528A00B30277B6AF4E6E7EAA6E79866EE47AC33F741E05074C9A4030FFEB50.
Build provenance differs; no causal or bit-identical claim. Entire Windows
package 16 project builds, 102 native manifest cases (including13 JSON),
8 stdlib, 2 skill starters passed. JSON extra native3/3: exact stdout,
output bytes without LF, repeat existing-output refused exit3 and unchanged
file. No app-specific Linux tests; verified earlier Linux compiler/tar reused.
