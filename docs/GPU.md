# Graphics card

## Computing

`gl.map CODE n xs` (or `calc` of package `gpu`, the same) gives `f(0)` to `f(n-1)`
as `res [f64]`. CODE is GLSL 4.30 with a function `f`; write `f` as an independent per-index function. GPU dispatch is disabled by default: set
`SPL_TRUSTED_GPU=1` only for the process running a reviewed SPL program and shader. It works in every SPL23 program, with or without a
window, compiled or with `spl run`. 4.4 billion Mandelbrot steps took 0.4 seconds on an RTX
4060 Ti, 2.6 on 12 processor threads (`map`) and 13.9 on one.

```
module blur
code = "float f(int i) { return (x[max(i-1, 0)] + x[i] + x[min(i+1, n-1)]) / 3.0; }"
slow xs = map vec.range 0 len xs /. +. +. at xs max - it 1 0 at xs it at xs min + it 1 - len xs 1 3.0
main = let xs [0.0 0.0 9.0 0.0 0.0] res.match gl.map code len xs xs it slow xs
```

- `f` returns `float`, `vec2`, `vec3` or `vec4`; the list then has 1 to 4 numbers per
  index. Put sizes and settings first in `xs` and read them as `x[0]`, `x[1]`.
- The first call starts OpenGL, about 0.2 seconds; later calls take well under a
  millisecond plus the work. It pays when each index does thousands of steps.
- Results are 32-bit numbers, so last digits can differ between graphics cards. Do not
  compare them exactly. A result that is not finite gives `error.overflow`.
- Error code 5 means dispatch was not opted in, or a verified robust OpenGL 4.3 core context with reset notification is unavailable. Fall back to `map`, including on macOS.
- A mistake in CODE prints the driver's message, with line numbers of CODE, and traps
  `gl`. Shader source is limited to 65,536 UTF-8 bytes. Negative `n` traps `domain`; more numbers than the list limit trap `limit`.
- Use only trusted shader source. This runs code on the graphics driver; it is not a sandbox. Bound loops, stay within input/output buffers, and never interpolate untrusted input into CODE. SPL cannot guarantee GPU timeouts, reset recovery, or defined values for out-of-range reads.

On Windows and Linux; Linux also without a desktop, through `libEGL.so.1`.

## Canvases

Package `gpu` puts canvases that the graphics card draws into window programs
(`docs/GUI.md`). `spm doc gpu` is all an AI needs; this page has the background.
`examples/projects/gpu-cube` is a complete program, and `gpu-mandelbrot` one that computes.

| Function | Use |
| --- | --- |
| `draw ID SHAPES` | 2D from ready shapes, no shader: `rect disc seg tri` with colors like `"ff8800"` |
| `paint ID FRAGMENT U` | a GLSL fragment shader for every pixel |
| `mesh ID VERTEX FRAGMENT U PARTS VERTICES` | 3D or any other triangles with your own shaders |

```
module dot
import g pkg/gui/gui.s20
import c pkg/gpu/gpu.s23
record S x i64 y i64
init = S.new 80 60
view s = g.window 0 0 "Dot" [c.draw "area" [c.rect 0 0 320 240 "203040" c.disc S.x s S.y s 12 "ffcc33"]]
update s id v = if text.eq c.what v "move" S.new c.x v c.y v s
```

- A canvas is 320 x 240 unless `g.size` or `g.grow` says otherwise. It is black
  where nothing is drawn. Positions, `size` in shaders and mouse events count in
  the same pixels from the top left, on every screen scale.
- It is drawn again only when its text changes. Move things by changing the
  numbers `u` and leave the vertices as they are: they are then sent only once.
  `g.timer "tick" 16 ""` gives about 60 events a second.
- Click a canvas to give it the keyboard. A key that is held repeats `key`.
- Shaders are GLSL 3.30. These lines are put before them, and error messages
  count from your own first line: `uniform vec2 size; uniform float u[];`,
  `out vec4 color;` in the fragment shader, and one input `a0`, `a1`, ... per
  entry of PARTS in the vertex shader. Limits: 1000 numbers in `u`, 8 parts of 1
  to 4 numbers.
- Replays without a window do not compile shaders. `SPL_GUI=window` does, and
  `SPL_GUI_SHOT=shot.png` includes the canvases, so an AI can see what it drew.

A canvas needs a driver with OpenGL 3.3, which every graphics card since 2010
has. On Linux it is a GtkGLArea and uses `libOpenGL.so.0` or `libGL.so.1`.
