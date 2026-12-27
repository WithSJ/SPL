# Graphics card

Package `gpu` puts canvases that the graphics card draws into window programs
(`docs/GUI.md`). `spm doc gpu` is all an AI needs; this page has the background.
`examples/projects/gpu-cube` is a complete program.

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
