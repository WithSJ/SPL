# SPL package registry

Published with SPM (see ../SPM.md). Inspect any package with
`spm --registry packages info NAME`.

| Package | Version | Summary |
| --- | --- | --- |
| fixed | 0.1.0 | Fixed-point decimals, raw `i64` = value x 10000: `mul div sqrt lerp floor clamp text`. `mul` traps (checked) when the exact product exceeds about 9.2e10, e.g. 300000 x 300000. |
| vec3 | 0.1.0 | Record `V` of three fixed-point numbers: `add sub mul scale neg dot cross norm unit lerp reflect text`. |
| ppm | 0.1.0 | Plain-text PPM (P3) images from fixed-point colours in 0..1: `header pixel byte gamma image`. |
| sort | 0.2.0 | Sort and search `[i64]`: `asc desc uniq rev is_asc insert rank`. Stable merge sort for up to 65,536 items (0.1.0 used insertion). |
| rand | 0.1.0 | Deterministic random numbers (Park-Miller): `seed next int unit states ints`. The state is the number; not for secrets. |
| strx | 0.1.0 | Text helpers: `repeat pad_left pad_right replace find count upper lower reverse words lines capitalize` (case changes ASCII only). |
| json | 0.3.0 | `json` (strict read to nodes, build), `jsonl`, `geojson`. 0.1.0 only builds JSON. |
| stats | 0.2.0 | Statistics of `[i64]` with fixed-point results: `total low high mean median variance stddev` (population variance; `opt` when empty). |
| gui | 0.1.0 | Native windows for SPL23 programs with `init`, `view` and `update`: labels, buttons, inputs, lists, sliders, rows, grids. See `docs/GUI.md`. |
| gpu | 0.2.0 | Graphics card (OpenGL): lists computed by GLSL functions; canvases for `gui` windows with 2D shapes, shaders, 3D meshes, mouse and keys. See `docs/GPU.md`. |
| cut | 0.1.0 | Slice text without traps: `sub drop before after before_last after_last between strip unquote only`. |
| uni | 0.2.0 | Code points, UTF-8 bytes and text: `chr text codes enc dec`. |
| bytes | 0.2.0 | `bytes` (integers, search, hex on `[i64]` bytes), `bits` (bit fields, CRC-32, Adler-32). |
| config | 0.2.0 | `env properties logfmt toml yaml`. |
| enc | 0.2.0 | `base64 url hexdump`. |
| markup | 0.3.0 | `xml html md svg feed` (RSS, Atom, sitemap). |
| msg | 0.2.0 | `eml http ics vcf`, plus shared `head vobj`. |
| regex | 0.1.0 | Regular expressions written in SPL: `is_match full find find_all replace`. Classes, `\d \w \s`, `* + ?`, `^ $`; no groups or `\|` yet. |
| subs | 0.1.0 | `srt vtt m3u`. |
| out | 0.1.0 | Write only: `sql dot latex`. |
| mesh | 0.1.0 | `obj stl`. |
| deflate | 0.3.0 | `deflate zlib`: decompress, `inflate_max` past 64 KiB; compress by storing. |
| image | 0.2.0 | Pixels in and out: `png bmp tga pnm`; `ico`; headers of `gif jpeg webp`; colours in `pix`. |
| audio | 0.2.0 | `wav midi`; headers and tags of `mp3 flac ogg`. |
| video | 0.2.0 | Headers: `mp4` (MP4, MOV, M4A), `avi`. |
| crypt | 0.1.0 | `sha1` (hash, HMAC, PBKDF2) and `aes` (block, counter mode), for reading protected files. |
| archive | 0.3.0 | `zip gzip tar`: read, write uncompressed; `zipkey` reads ZIP entries with a password (AES, ZipCrypto); `zip.read_max` and `zip.add_max` past 64 KiB. |
| office | 0.3.0 | Read `docx xlsx pptx epub pdf sqlite`; write simple `pdf` and one-sheet `xlsx`; `xlsx.rows_max` for sheets past 64 KiB. |

The packages on SPL23 are `json 0.3.0` and the 12 at 0.2.0 from `uni` to `office`;
their earlier versions stay for SPL20 projects, and `spm add` picks the version
that fits the `dialect` line of `spl.project`.

Every package in one line each: `llms.txt`. Support level of every file format: `FORMATS.md`.

JSON, YAML and TOML share one shape, the node list `[path raw path raw ...]` in
document order. `path` is a JSON Pointer (`""` root, `/users/0/name`), `raw` is
`{`, `[` or the scalar as JSON text. `json.val nodes path` gives a decoded value,
and any reader combined with any builder converts between the three.

Why fixed point: SPL20 `f64` has no literals, cannot be a record field and every
operation returns `res f64`, so a vector type over `f64` is not expressible and
float code is several times longer. Checked `i64` fixed point keeps the code
short and traps on overflow instead of silently losing precision.

To publish a version, add `NAME/VERSION/spl.package` plus its sources with a
`#:` package line and a `#:` line before every export, add a case to a selftest
project, regenerate `llms.txt` (`spm guide` then `spm --registry packages
index`), and never change a published version.
