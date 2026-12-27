# File formats in the SPL registry

Support level of every format, one row each. `spm doc MODULE` shows the
functions, for example `spm doc yaml`.

- **full**: the whole format as normally used. **subset** / **basic**: the common
  part; the limits column says what is missing. **header**: metadata only, no
  pixel, sound or picture decoding. **-**: not supported.
- Unsupported or malformed input returns an error or `none`; it is not guessed.

| # | Format | Module | Read | Write | Limits | Status |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Plain text | strx | full | full | lines, words, replace, case (ASCII) | done |
| 2 | CSV | csv | full | full | RFC 4180 quoting, quoted newlines | done |
| 3 | TSV | csv | full | full | delimiter `"\t"` | done |
| 4 | INI | ini | full | full | sections, `=`/`:`, `;`/`#` comments | done |
| 5 | JSON | json/json | full | full | strict; scalars keep their exact text | done |
| 6 | JSON Lines | json/jsonl | full | full | find bad rows, read one column | done |
| 7 | GeoJSON | json/geojson | basic | full | read gives positions and geometry types | done |
| 8 | YAML | config/yaml | subset | full | no anchors, tags, multi-line quoted strings, multiple documents | done |
| 9 | TOML | config/toml | subset | full | dates become strings; no `\U` escapes | done |
| 10 | .env | config/env | full | full | one line per value | done |
| 11 | Java properties | config/properties | full | full | continuations, `\uXXXX` | done |
| 12 | logfmt | config/logfmt | full | full | one line at a time | done |
| 13 | URL, query string | enc/url | full | full | percent encoding is UTF-8 | done |
| 14 | Base64 | enc/base64 | full | full | standard and URL-safe; up to 49152 bytes | done |
| 15 | Hex dump | enc/hexdump | full | full | layout of `hexdump -C` | done |
| 16 | XML | markup/xml | basic | full | no DTD or namespace resolution | planned |
| 17 | HTML | markup/html | basic | full | read: text, links, attributes of tags | planned |
| 18 | Markdown | markup/md | subset | - | to HTML: headings, lists, code, quotes, links, emphasis | planned |
| 19 | SVG | markup/svg | - | basic | shapes, path, text, group | planned |
| 20 | RSS / Atom | markup/feed | basic | full | write RSS 2.0; read items of both | planned |
| 21 | Sitemap XML | markup/feed | basic | full | URLs | planned |
| 22 | Email (EML) | msg/eml | basic | basic | headers, encoded words, base64/quoted-printable, multipart | planned |
| 23 | HTTP/1.1 message | msg/http | full | full | start line, headers, chunked body | planned |
| 24 | iCalendar (ICS) | msg/ics | basic | basic | events; no recurrence expansion | planned |
| 25 | vCard (VCF) | msg/vcf | basic | basic | one value per line kept as text | planned |
| 26 | SRT subtitles | subs/srt | full | full | times in milliseconds | planned |
| 27 | WebVTT | subs/vtt | basic | full | cue text and times; settings dropped | planned |
| 28 | M3U playlist | subs/m3u | full | full | with EXTINF | planned |
| 29 | SQL dump | out/sql | - | basic | INSERT and CREATE TABLE with escaping | planned |
| 30 | Graphviz DOT | out/dot | - | full | nodes, edges, attributes | planned |
| 31 | LaTeX table | out/latex | - | full | escaping, tabular | planned |
| 32 | Wavefront OBJ | mesh/obj | basic | basic | vertices and faces | planned |
| 33 | STL (ASCII) | mesh/stl | basic | full | triangles; normals written as 0 0 0 | planned |
| 34 | PPM / PGM / PBM | image/pnm | full | full | plain-text P1 P2 P3 | planned |
| 35 | BMP | image/bmp | basic | full | 24/32-bit uncompressed | planned |
| 36 | PNG | image/png | full | full | all colour types and bit depths, no interlace; written uncompressed | planned |
| 37 | GIF | image/gif | header | - | size, frames, comments | planned |
| 38 | JPEG | image/jpeg | header | - | size, components, segments | planned |
| 39 | WebP | image/webp | header | - | size, kind | planned |
| 40 | TGA | image/tga | basic | full | uncompressed and RLE true-colour | planned |
| 41 | ICO | image/ico | basic | full | directory and embedded images | planned |
| 42 | WAV | audio/wav | full | full | PCM 8/16/24/32-bit | planned |
| 43 | MIDI | audio/midi | basic | basic | notes and tempo | planned |
| 44 | MP3 | audio/mp3 | header | - | ID3v1/v2 tags, frame header, duration estimate | planned |
| 45 | FLAC | audio/flac | header | - | stream info, tags | planned |
| 46 | OGG | audio/ogg | header | - | pages, codec, duration | planned |
| 47 | MP4 / MOV / M4A | video/mp4 | header | - | box tree, duration, tracks, codecs, size | planned |
| 48 | AVI | video/avi | header | - | size, frames, fps, codecs | planned |
| 49 | ZIP | archive/zip | full | full | stored and deflate read; written stored; no ZIP64 or encryption | planned |
| 50 | GZIP | archive/gzip | full | full | written uncompressed | planned |
| 51 | TAR | archive/tar | full | full | ustar; no long-name extensions | planned |
| 52 | DOCX | office/docx | basic | - | paragraph text, headings, tables as text | planned |
| 53 | XLSX | office/xlsx | basic | - | sheet names, cell values; no formulas or dates | planned |
| 54 | PPTX | office/pptx | basic | - | text per slide | planned |
| 55 | EPUB | office/epub | basic | - | title, author, chapter text | planned |
| 56 | PDF | office/pdf | basic | basic | read: pages, info, text of simple fonts; write: text pages | planned |
| 57 | SQLite | office/sqlite | basic | - | header, tables, rows of small databases | planned |

## Limits shared by all modules

- An SPL vector holds at most 65,536 items, so byte modules handle data up to
  64 KiB (after decompression too) and text parsers up to 65,536 characters.
- SPL programs read and write UTF-8 text only. Byte modules therefore work on
  `[i64]` byte vectors; `bytes.from_hex` and `bytes.to_hex` move them in and out
  as text (`xxd -p FILE` / `xxd -r -p`) until SPL has byte input and output.
- `uni.chr` has no CJK ideographs or Hangul. They pass through text formats
  unchanged, but become U+FFFD when decoded from bytes or `\u` escapes.
