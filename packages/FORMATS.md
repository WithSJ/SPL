# File formats in the SPL registry

Target: libraries for the 50 most used file formats. Support levels:
**full** = read and write the whole format; **write** / **read** = one
direction; **subset** = the commonly used part, stated in the package;
**header** = metadata only (size, type), no full decode.

Binary formats need byte input/output and bitwise operations, which SPL20
does not have (input and output are UTF-8 text). They are planned for the next
language version and marked "needs bytes" until then.

| # | Format | Package | Level | Status |
| --- | --- | --- | --- | --- |
| 1 | CSV | csv | full (RFC 4180 quoting, quoted newlines) | done |
| 2 | TSV | csv | full (delimiter `"\t"`) | done |
| 3 | INI | ini | full (sections, `=`/`:`, `;`/`#` comments) | done |
| 4 | Key/value lists | kv | full | done |
| 5 | JSON | json | write | done; read planned |
| 6 | PPM (P3) | ppm | write | done |
| 7 | Plain text lines/words | strx | full | done |
| 8 | JSON Lines | | full | planned |
| 9 | XML | | write, simple read | planned |
| 10 | HTML | | write, escape | planned |
| 11 | YAML | | subset | planned |
| 12 | TOML | | subset | planned |
| 13 | .env | | full | planned |
| 14 | Java properties | | full | planned |
| 15 | Markdown | | subset to HTML | planned |
| 16 | logfmt | | full | planned |
| 17 | URL query / percent encoding | | full (ASCII) | planned |
| 18 | Base64 | | full | planned |
| 19 | Hex dump | | full | planned |
| 20 | SVG | | write | planned |
| 21 | PGM (P2) | | write | planned |
| 22 | PBM (P1) | | write | planned |
| 23 | iCalendar (ICS) | | subset | planned |
| 24 | vCard (VCF) | | subset | planned |
| 25 | SRT subtitles | | full | planned |
| 26 | WebVTT | | subset | planned |
| 27 | M3U playlist | | full | planned |
| 28 | Graphviz DOT | | write | planned |
| 29 | GeoJSON | | write | planned |
| 30 | RSS / Atom | | write | planned |
| 31 | Sitemap XML | | write | planned |
| 32 | SQL inserts | | write (escaped) | planned |
| 33 | LaTeX tables | | write | planned |
| 34 | Wavefront OBJ | | subset | planned |
| 35 | STL (ASCII) | | write | planned |
| 36 | Email headers (RFC 5322) | | read | planned |
| 37 | HTTP headers | | read, write | planned |
| 38 | BMP | | full | needs bytes |
| 39 | PNG | | write (stored), header read | needs bytes |
| 40 | GIF | | header read | needs bytes |
| 41 | JPEG | | header read | needs bytes |
| 42 | TGA | | full | needs bytes |
| 43 | ICO | | header read | needs bytes |
| 44 | WAV | | full (PCM) | needs bytes |
| 45 | MIDI | | write | needs bytes |
| 46 | ZIP | | write (stored), list | needs bytes |
| 47 | GZIP | | write (stored), header read | needs bytes |
| 48 | TAR | | full | needs bytes |
| 49 | PDF | | write (simple text pages) | needs bytes |
| 50 | SQLite | | header read | needs bytes |
