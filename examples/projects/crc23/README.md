# crc23

CRC-32 (the checksum used by ZIP and PNG) of any file, with its size and the
number of distinct byte values. A small SPL23 program that shows binary input
(`main args bytes`), bit operations, `text.from_code` and an SPM package
(`sort`, written in SPL20) used from SPL23.

```text
spl --refine project test
spl --refine project build
./build/crc23.exe --input fixtures/png-head.bin
```

Expected: `crc32 01AF0EBD size 16 distinct 12` (checked against Python's `zlib.crc32`).
On Windows use `.\build\crc23.exe`.
