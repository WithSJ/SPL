# Ray tracer in SPL20

A complete small ray tracer written in SPL from scratch: four spheres on a
checkered floor, one point light, hard shadows, Lambert and Phong shading, a
half-mirror sphere, 2x2 supersampling and gamma correction. It prints a
plain-text PPM (P3) image.

![320x240 render](../../../benchmarks/raytracer/render-320x240.png)

- `src/rt.s20` (54 lines) is the whole renderer; `src/main.s20` reads the size.
- Maths and image output come from SPM packages `fixed`, `vec3` and `ppm`
  (installed under `pkg/`, pinned in `spl.lock`; see ../../../SPM.md).
- Numbers are checked fixed point (`i64` = value x 10000), so an overflow traps
  instead of producing a wrong picture.
- SPL has no recursion, so the mirror bounce is an explicit second trace, and
  the closest hit is a `fold` over the scene.

Arguments: `[WIDTH [HEIGHT]]`, default `160 120`, clamped to `1..320` and
`1..240` (the largest image that fits SPL's 1 MiB output limit).

## Run on Windows (PowerShell, from the repository root)

```powershell
cargo build --locked --release --offline --target x86_64-pc-windows-gnu
$spl = (Resolve-Path .\target\x86_64-pc-windows-gnu\release\spl.exe).Path
$spm = (Resolve-Path .\target\x86_64-pc-windows-gnu\release\spm.exe).Path
cd examples\projects\raytracer
& $spm verify
& $spl --refine project test
& $spl --refine project build
& .\build\raytracer.exe --output render.ppm -- 320 240
```

Windows has no built-in PPM viewer. This converts the image to PNG and opens it:

```powershell
Add-Type -AssemblyName System.Drawing
$t = (Get-Content render.ppm -Raw) -split '\s+' | Where-Object { $_ }
$w = [int]$t[1]; $h = [int]$t[2]; $b = New-Object System.Drawing.Bitmap $w, $h
for ($i = 0; $i -lt $w * $h; $i++) { $b.SetPixel($i % $w, [math]::Floor($i / $w), [System.Drawing.Color]::FromArgb([int]$t[4 + 3 * $i], [int]$t[5 + 3 * $i], [int]$t[6 + 3 * $i])) }
$b.Save("$PWD\render.png"); Start-Process "$PWD\render.png"
```

## Run on Linux

```sh
cargo build --locked --release --offline --target x86_64-unknown-linux-gnu
spl=$PWD/target/x86_64-unknown-linux-gnu/release/spl
spm=$PWD/target/x86_64-unknown-linux-gnu/release/spm
cd examples/projects/raytracer
"$spm" verify && "$spl" --refine project test && "$spl" --refine project build
./build/raytracer.exe --output render.ppm -- 320 240
```

`build` and `--output` refuse to overwrite existing files; delete old ones first.
A comparison with the same renderer in Python and Rust is in
../../../benchmarks/raytracer/README.md.
