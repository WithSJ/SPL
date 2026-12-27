# Capacity Manifest Audit: Windows preview

Given a local synthetic deployment manifest, this tool reports how many pools are enabled, the active and inactive replica totals, and the largest enabled pool. It never deploys anything. The counts describe the input file, not a live system.

## Try the source
Run from this example directory or copy it to a fresh working directory. From its root with the SPL v0.2.4 Windows release compiler on PATH and the supported Rust GNU toolchain installed:

    spl --refine project check
    spl --refine project test
    spl --refine project build
    .\build\capacity_audit.exe --input fixtures/meta_tie.json

Actual output:

    OK pools=2 enabled=2 active=6 inactive=0 peak=a

Ties choose the earliest enabled pool. With no enabled pools the peak is '-'. ERROR:JSON means malformed data or the parser's resource cap; ERROR:SCHEMA means valid JSON that is not a capacity manifest. Both are application result strings with exit code zero; scripts must inspect the text. A file-level failure is a separate host error. Use only safe relative paths. Output files must not already exist. No external service is involved.

The freeze passed project check, dependency resolution, ten public cases, and a native Windows build. See the frozen CONTRACT.md for exact semantics. Independent Windows acceptance subsequently passed 236/236 exact checks (231 application/argument checks and five host checks), first attempt with no repairs. The capacity app has not been tested on Linux. This preview is not a compiler release, a production deployment tool, or a claim that SPL outperforms other languages.