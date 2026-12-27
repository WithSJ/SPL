# Window programs

An SPL23 root module that has `init`, `view` and `update` instead of `main` is a
window program. It uses the widgets of the system: the common controls on
Windows, GTK 3 on Linux. The program itself stays pure.

| Function | Type | Meaning |
| --- | --- | --- |
| `init` or `init args` | `STATE` | first state; `args` is `[text]` |
| `view state` | `text` | the window for this state |
| `update state id value` | `STATE` | called for each event; both are `text` |

`STATE` is any SPL type. After every event the runtime compares the new view with
the window and changes only what differs. Focus and caret stay where they are.

```
module counter
import g pkg/gui/gui.s20
init = 0
view n = g.window 240 0 "Counter" [g.label text.from_i64 n g.row [g.button "dec" "-1" g.button "inc" "+1"]]
update n id v = if text.eq id "inc" + n 1 - n 1
```

Build it with `spl --refine --dialect spl23 compile app.s23 -o app.exe` or a
project. Get the package with `spm add gui`; `spm doc gui` lists the functions
and the event of each widget. `examples/projects/gui-todo` is a complete program
with a list of any length (`g.key`, `g.nth`). Package `gpu` adds canvases drawn by
the graphics card (`docs/GPU.md`).

## Test without a window

`app.exe --input events.txt [--output view.txt] [-- ARG...]` replays events and
prints the last view, so a normal project test covers a window program. An event
file has one event per line: id, space, value.

```
# lines like this one are comments
name Asha
name.enter
dark 1
kind 2
size 40
save
```

An event that the window shown at that moment cannot send (an unknown id, a
disabled button, item 5 of 3) stops the replay with exit status 3 and its line.

Two environment variables make a replay use a real window, for tests and for an
AI that wants to look at its work:

- `SPL_GUI=window` does every event to the real control and checks that the
  control reports it and that every control shows what the view asks for.
- `SPL_GUI_SHOT=shot.png` also saves a picture of the last window.

## View format

The package writes this text, but any program can. One widget per line; empty
lines are ignored. TEXT is the rest of the line, with `\n` for a line break and
`\\` for a backslash. An id has no space and no dot and is used once.

| Line | Widget | Event value |
| --- | --- | --- |
| `win W H TITLE` | size of the content (0 fits it) and title | |
| `label TEXT` | text | |
| `button ID TEXT` | button | empty |
| `input ID TEXT`, `secret ID TEXT` | one line of text | text; Enter sends `ID.enter` |
| `area ID TEXT` | many lines; Tab leaves it | text |
| `check ID 0/1 TEXT` | check box | `0` or `1` |
| `radio ID 0/1 TEXT` | one choice of its container | empty |
| `select ID INDEX`, `list ID INDEX`, then `item TEXT` lines | drop-down, open list; -1 is none | index |
| `slider ID LOW HIGH VALUE` | slider | number |
| `progress 0..100`, `line`, `gap` | bar, rule, free space | |
| `canvas ID`, then `frag GLSL`, `nums N ...`, and for triangles `vert GLSL`, `mesh PARTS N ...` | drawn by the graphics card, see `docs/GPU.md` | `down X Y`, `move X Y`, `up X Y`, `key NAME`, `keyup NAME` |
| `row`, `col`, `grid COLUMNS`, `box TITLE` ... `end` | layout | |
| `size W H`, `grow`, `off` | about the next widget: pixels (0 natural), takes free space, disabled | |
| `timer ID MILLISECONDS` | not seen; repeats | empty |
| `quit` | closes the window | |

Pixels are counted at 96 dpi and scale with the screen. A window with a size of 0
grows with its content; content that does not fit can be scrolled. Limits: 2000
widgets, 32 levels.

## Safety

Code from SPL source stays safe Rust. Calling the system's widget library needs
`unsafe` Rust, which is confined to two fixed runtime modules (`dl` and `native`
in `src/gui_runtime`) that only window programs contain, and one more for
`gl.map` (`src/gl_runtime`); every other program keeps `#![forbid(unsafe_code)]`. The libraries are opened when the window is, so
building and replaying need no GTK. On Linux a window needs `libgtk-3.so.0`
(package `libgtk-3-0` or `gtk3`) and a display. On macOS programs build and
replay, but no window opens yet.
