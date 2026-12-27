// SPL GUI runtime: a fixed, trusted template, added only to programs that have
// `init`, `view` and `update` instead of `main`. The program stays pure: `view`
// returns the window as text, `update` gets one event and returns the new state.
// This part is safe code: it reads and checks views and replays event files.
//
// A view has one widget per line; docs/GUI.md lists them. Text after the fields
// of a widget is taken as it is, with \n for a line break and \\ for a backslash.

pub trait Program {
    fn view(&self) -> String;
    fn event(&mut self, id: String, value: String);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Col, Row, Grid, Frame,
    Label, Button, Input, Secret, Area, Check, Radio, Select, List, Slider, Progress, Line, Gap, Canvas,
}

impl Kind {
    pub fn holds(self) -> bool {
        matches!(self, Kind::Col | Kind::Row | Kind::Grid | Kind::Frame)
    }
}

/// What a canvas shows, drawn by the graphics card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// GLSL after the lines that gl.rs puts before it; without `vertex` the
    /// fragment shader covers the whole canvas.
    pub vertex: String,
    pub fragment: String,
    /// The array `u` of both shaders.
    pub numbers: Vec<f32>,
    /// Numbers in each attribute of a vertex, and the vertices of the triangles.
    pub parts: Vec<i32>,
    pub mesh: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: Kind,
    pub id: String,
    pub text: String,
    pub items: Vec<String>,
    pub drawing: Drawing,
    /// Checked 0 or 1, selected index or -1, progress, columns, or slider value.
    pub n: i64,
    pub low: i64,
    pub high: i64,
    /// Asked size in pixels at 96 dpi; 0 is the natural size.
    pub size: (i32, i32),
    pub grow: bool,
    pub off: bool,
    /// Index after the last node inside this one.
    pub end: usize,
}

/// `nodes` is in reading order; node 0 is the column that holds everything.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub title: String,
    pub size: (i32, i32),
    pub nodes: Vec<Node>,
    pub timers: Vec<(String, u32)>,
    pub quit: bool,
}

const MAX_NODES: usize = 2000;
const MAX_DEPTH: usize = 32;
const MAX_PIXELS: i64 = 10_000;
/// Native sliders hold 32-bit positions.
const MAX_SLIDER: i64 = 1_000_000_000;
/// Every graphics card takes this many in one shader.
const MAX_NUMBERS: usize = 1000;

impl View {
    /// The nodes directly inside node `at`.
    pub fn inside(&self, at: usize) -> Vec<usize> {
        let (mut next, end) = (at + 1, self.nodes[at].end);
        let mut found = Vec::new();
        while next < end {
            found.push(next);
            next = self.nodes[next].end;
        }
        found
    }

    /// Whether the same widgets can show `other`.
    pub fn same_shape(&self, other: &View) -> bool {
        self.nodes.len() == other.nodes.len()
            && self.nodes.iter().zip(&other.nodes).all(|(a, b)| {
                (a.kind, &a.id, a.end) == (b.kind, &b.id, b.end) && (a.kind != Kind::Grid || a.n == b.n)
            })
    }

    /// The nodes in `at` that share its free space: those with `grow`, else the
    /// kinds that can use it.
    pub fn growing(&self, at: usize, down: bool) -> Vec<usize> {
        let inside = self.inside(at);
        let of = |test: &dyn Fn(&Node) -> bool| inside.iter().copied().filter(|c| test(&self.nodes[*c])).collect::<Vec<_>>();
        let asked = of(&|n| n.grow || n.kind == Kind::Gap);
        if !asked.is_empty() { return asked; }
        of(&|n| if down {
            n.size.1 == 0 && matches!(n.kind, Kind::Area | Kind::List | Kind::Grid | Kind::Canvas)
        } else {
            n.size.0 == 0 && !matches!(n.kind, Kind::Label | Kind::Button | Kind::Check | Kind::Radio | Kind::Line)
        })
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| !n.id.is_empty() && n.id == id)
    }
}

/// The value that a view asks for, spelled like the value of its event.
pub fn wanted(n: &Node) -> String {
    match n.kind {
        Kind::Input | Kind::Secret | Kind::Area => n.text.clone(),
        Kind::Check | Kind::Radio | Kind::Select | Kind::List | Kind::Slider | Kind::Progress => n.n.to_string(),
        _ => String::new(),
    }
}

pub fn unescape(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('\\') => '\\',
                _ => return Err("`\\` must be followed by `n` or `\\`".into()),
            },
            '\0' => return Err("text contains a zero character".into()),
            c => c,
        });
    }
    Ok(out)
}

/// Takes the fields of one line from the left; the rest is its text.
struct Fields<'a>(&'a str);

impl<'a> Fields<'a> {
    fn word(&mut self) -> &'a str {
        let (word, rest) = self.0.split_once(' ').unwrap_or((self.0, ""));
        self.0 = rest;
        word
    }

    fn id(&mut self) -> Result<String, String> {
        let id = self.word();
        if id.is_empty() || id.contains('.') {
            return Err("expected an id without spaces and dots".into());
        }
        unescape(id)
    }

    fn number(&mut self, low: i64, high: i64) -> Result<i64, String> {
        let word = self.word();
        match word.parse::<i64>() {
            Ok(n) if (low..=high).contains(&n) => Ok(n),
            _ => Err(format!("expected a number from {low} to {high}, got `{word}`")),
        }
    }

    fn pixels(&mut self) -> Result<(i32, i32), String> {
        Ok((self.number(0, MAX_PIXELS)? as i32, self.number(0, MAX_PIXELS)? as i32))
    }

    fn text(&mut self) -> Result<String, String> {
        unescape(std::mem::take(&mut self.0))
    }

    /// All that is left, as numbers for the graphics card.
    fn floats(&mut self) -> Result<Vec<f32>, String> {
        std::mem::take(&mut self.0).split_whitespace().map(|word| {
            word.parse::<f32>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("expected a number, got `{word}`"))
        }).collect()
    }
}

/// Names of the keys that a canvas reports besides letters and digits, with
/// their codes on Windows and in GTK.
pub const KEYS: [(&str, u32, u32); 13] = [
    ("backspace", 0x08, 0xff08), ("enter", 0x0d, 0xff0d), ("shift", 0x10, 0xffe1), ("ctrl", 0x11, 0xffe3),
    ("esc", 0x1b, 0xff1b), ("space", 0x20, 0x20), ("left", 0x25, 0xff51), ("up", 0x26, 0xff52),
    ("right", 0x27, 0xff53), ("down", 0x28, 0xff54), ("delete", 0x2e, 0xffff), ("plus", 0xbb, 0x2b), ("minus", 0xbd, 0x2d),
];

/// Values of a canvas: `down X Y`, `move X Y`, `up X Y`, `key NAME`, `keyup NAME`.
fn canvas_value(value: &str) -> bool {
    let words = value.split(' ').collect::<Vec<_>>();
    let place = |s: &str| s.parse::<i64>().is_ok_and(|n| (-MAX_PIXELS..=MAX_PIXELS).contains(&n) && n.to_string() == s);
    let key = |s: &str| KEYS.iter().any(|k| k.0 == s) || matches!(s.as_bytes(), [b'a'..=b'z' | b'0'..=b'9']);
    match words[..] {
        ["down" | "move" | "up", x, y] => place(x) && place(y),
        ["key" | "keyup", name] => key(name),
        _ => false,
    }
}

pub fn parse(source: &str) -> Result<View, String> {
    let mut lines = 0;
    parse_lines(source, &mut lines).map_err(|message| format!("view line {lines}: {message}"))
}

fn parse_lines(source: &str, line_number: &mut usize) -> Result<View, String> {
    let blank = Node {
        kind: Kind::Col, id: String::new(), text: String::new(), items: Vec::new(), drawing: Drawing::default(),
        n: 0, low: 0, high: 0, size: (0, 0), grow: false, off: false, end: 0,
    };
    let mut view = View {
        title: "SPL".into(), size: (0, 0), nodes: vec![blank.clone()], timers: Vec::new(), quit: false,
    };
    let mut ids = std::collections::BTreeSet::new();
    let mut open = vec![0];
    // `size`, `grow` and `off` lines wait here for the widget they belong to.
    let mut next = blank.clone();
    for line in source.lines() {
        *line_number += 1;
        let mut f = Fields(line);
        let word = f.word();
        let mut node = Node { size: next.size, grow: next.grow, off: next.off, ..blank.clone() };
        node.kind = match word {
            "" if line.is_empty() => continue,
            "size" => { next.size = f.pixels()?; Kind::Gap }
            "grow" => { next.grow = true; Kind::Gap }
            "off" => { next.off = true; Kind::Gap }
            "win" => { view.size = f.pixels()?; view.title = f.text()?; Kind::Gap }
            "quit" => { view.quit = true; Kind::Gap }
            "timer" => {
                let id = f.id()?;
                if !ids.insert(id.clone()) { return Err(format!("id `{id}` is used twice")); }
                view.timers.push((id, f.number(10, 86_400_000)? as u32));
                Kind::Gap
            }
            "item" => {
                let list = view.nodes.last_mut().filter(|n| matches!(n.kind, Kind::Select | Kind::List));
                list.ok_or("`item` must follow a `select` or `list`")?.items.push(f.text()?);
                Kind::Gap
            }
            "frag" | "vert" | "nums" | "mesh" => {
                let canvas = view.nodes.last_mut().filter(|n| n.kind == Kind::Canvas);
                let d = &mut canvas.ok_or_else(|| format!("`{word}` must follow a `canvas`"))?.drawing;
                match word {
                    "frag" => d.fragment = f.text()?,
                    "vert" => d.vertex = f.text()?,
                    "nums" => d.numbers = f.floats()?,
                    _ => {
                        let parts = f.word().split(',').map(|n| n.parse::<i32>().ok().filter(|n| (1..=4).contains(n)));
                        d.parts = parts.collect::<Option<_>>().filter(|p: &Vec<_>| p.len() <= 8)
                            .ok_or("a `mesh` starts with 1 to 8 part sizes from 1 to 4, such as `3,2`")?;
                        d.mesh = f.floats()?;
                        let vertex = d.parts.iter().sum::<i32>() as usize;
                        if !d.mesh.len().is_multiple_of(vertex * 3) { return Err(format!("a `mesh` needs {} numbers for every triangle", vertex * 3)); }
                    }
                }
                if d.numbers.len() > MAX_NUMBERS { return Err(format!("more than {MAX_NUMBERS} `nums`")); }
                Kind::Gap
            }
            "end" => {
                let at = open.pop().filter(|at| *at != 0).ok_or("`end` without an open `row`, `col`, `grid` or `box`")?;
                view.nodes[at].end = view.nodes.len();
                Kind::Gap
            }
            "col" => Kind::Col,
            "row" => Kind::Row,
            "grid" => { node.n = f.number(1, 100)?; Kind::Grid }
            "box" => { node.text = f.text()?; Kind::Frame }
            "label" => { node.text = f.text()?; Kind::Label }
            "button" => { node.id = f.id()?; node.text = f.text()?; Kind::Button }
            "input" => { node.id = f.id()?; node.text = f.text()?; Kind::Input }
            "secret" => { node.id = f.id()?; node.text = f.text()?; Kind::Secret }
            "area" => { node.id = f.id()?; node.text = f.text()?; Kind::Area }
            "check" | "radio" => {
                (node.id, node.n, node.text) = (f.id()?, f.number(0, 1)?, f.text()?);
                if word == "check" { Kind::Check } else { Kind::Radio }
            }
            "select" | "list" => {
                (node.id, node.n) = (f.id()?, f.number(-1, 65_535)?);
                if word == "select" { Kind::Select } else { Kind::List }
            }
            "slider" => {
                (node.id, node.low) = (f.id()?, f.number(-MAX_SLIDER, MAX_SLIDER - 1)?);
                node.high = f.number(node.low + 1, MAX_SLIDER)?;
                node.n = f.number(node.low, node.high)?;
                Kind::Slider
            }
            "canvas" => { node.id = f.id()?; Kind::Canvas }
            "progress" => { node.n = f.number(0, 100)?; Kind::Progress }
            "line" => Kind::Line,
            "gap" => Kind::Gap,
            _ => return Err(format!("unknown widget `{word}`")),
        };
        if !f.0.is_empty() { return Err(format!("`{word}` has more fields than it takes")); }
        if matches!(word, "size" | "grow" | "off") { continue; }
        if matches!(word, "win" | "quit" | "timer" | "item" | "end" | "frag" | "vert" | "nums" | "mesh") {
            if (next.size, next.grow, next.off) != ((0, 0), false, false) {
                return Err(format!("`size`, `grow` and `off` need a widget, not `{word}`"));
            }
            continue;
        }
        if matches!(node.kind, Kind::Input | Kind::Secret) && node.text.contains('\n') {
            return Err(format!("`{word}` holds one line; use `area`"));
        }
        if !node.id.is_empty() && !ids.insert(node.id.clone()) {
            return Err(format!("id `{}` is used twice", node.id));
        }
        next = blank.clone();
        if view.nodes.len() > MAX_NODES { return Err(format!("more than {MAX_NODES} widgets")); }
        let at = view.nodes.len();
        node.end = at + 1;
        if node.kind.holds() {
            if open.len() == MAX_DEPTH { return Err(format!("more than {MAX_DEPTH} levels")); }
            open.push(at);
        }
        view.nodes.push(node);
    }
    if (next.size, next.grow, next.off) != ((0, 0), false, false) {
        return Err("`size`, `grow` and `off` need a widget after them".into());
    }
    if open.len() > 1 { return Err("a `row`, `col`, `grid` or `box` has no `end`".into()); }
    view.nodes[0].end = view.nodes.len();
    for n in view.nodes.iter().filter(|n| n.kind == Kind::Canvas) {
        if n.drawing.fragment.is_empty() { return Err(format!("canvas `{}` has no `frag`", n.id)); }
        if n.drawing.vertex.is_empty() != n.drawing.parts.is_empty() { return Err(format!("canvas `{}` needs `vert` and `mesh` together", n.id)); }
    }
    for n in view.nodes.iter().filter(|n| matches!(n.kind, Kind::Select | Kind::List)) {
        if n.n >= n.items.len() as i64 {
            return Err(format!("`{}` selects item {} of {}", n.id, n.n, n.items.len()));
        }
    }
    // The radios of one container are one choice.
    for at in (0..view.nodes.len()).filter(|at| view.nodes[*at].kind.holds()) {
        let on = |c: &usize| view.nodes[*c].kind == Kind::Radio && view.nodes[*c].n == 1;
        if view.inside(at).iter().filter(|c| on(c)).count() > 1 { return Err("two radios of one group are on".into()); }
    }
    // A disabled container disables what is inside it.
    for at in 0..view.nodes.len() {
        if view.nodes[at].off {
            let end = view.nodes[at].end;
            view.nodes[at..end].iter_mut().for_each(|n| n.off = true);
        }
    }
    Ok(view)
}

/// One line of an event file. `at` is the widget, or none for a timer.
pub struct Event {
    pub at: Option<usize>,
    pub enter: bool,
    pub id: String,
    pub value: String,
}

/// Reads one event line and checks that the window shown now can send it.
pub fn event(view: &View, line: &str) -> Result<Event, String> {
    let mut f = Fields(line);
    let id = unescape(f.word())?;
    let mut value = f.text()?;
    if view.timers.iter().any(|(timer, _)| *timer == id) {
        if !value.is_empty() { return Err(format!("timer `{id}` has no value")); }
        return Ok(Event { at: None, enter: false, id, value });
    }
    let (name, enter) = match id.strip_suffix(".enter") {
        Some(name) => (name, true),
        None => (id.as_str(), false),
    };
    let at = view.find(name).ok_or_else(|| format!("the window has no `{name}`"))?;
    let n = &view.nodes[at];
    if n.off { return Err(format!("`{name}` is off")); }
    // Enter always sends the whole text, so a file may leave it out.
    if enter && value.is_empty() { value = n.text.clone(); }
    let number = |low: i64, high: i64| {
        value.parse::<i64>().is_ok_and(|v| (low..=high).contains(&v) && v.to_string() == value)
    };
    let fits = match n.kind {
        Kind::Input | Kind::Secret if enter => value == n.text,
        _ if enter => return Err(format!("`{name}` has no enter event")),
        Kind::Button | Kind::Radio => value.is_empty(),
        Kind::Input | Kind::Secret => !value.contains('\n'),
        Kind::Area => true,
        Kind::Check => matches!(value.as_str(), "0" | "1"),
        Kind::Select | Kind::List => number(0, n.items.len() as i64 - 1),
        Kind::Slider => number(n.low, n.high),
        Kind::Canvas => canvas_value(&value),
        _ => false,
    };
    if !fits { return Err(format!("`{name}` cannot send `{value}`")); }
    Ok(Event { at: Some(at), enter, id, value })
}

/// The events of a file: blank lines and `#` lines are left out.
pub fn events(script: &str) -> impl Iterator<Item = (usize, &str)> {
    script.lines().enumerate().map(|(i, line)| (i + 1, line)).filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
}

pub fn fail(message: &str) -> ! {
    let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("gui: {message}\n"));
    native::alert(message);
    std::process::exit(3)
}

/// Lets output reach the console that started the program, if there is one.
pub fn attach_console() { native::attach_console(); }

pub fn alert(message: &str) { native::alert(message); }

/// A picture of the window: width, height and RGB bytes.
pub type Picture = (usize, usize, Vec<u8>);

/// PNG without compression, which every viewer reads.
fn png((width, height, rgb): &Picture) -> Vec<u8> {
    let crc = |bytes: &[u8]| !bytes.iter().fold(!0u32, |crc, b| {
        (0..8).fold(crc ^ u32::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 })
    });
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], data: &[u8]| {
        let body = [name, data].concat();
        file.extend((data.len() as u32).to_be_bytes());
        file.extend(&body);
        file.extend(crc(&body).to_be_bytes());
    };
    let size = [(*width as u32).to_be_bytes(), (*height as u32).to_be_bytes()].concat();
    chunk(b"IHDR", &[&size[..], &[8, 2, 0, 0, 0]].concat());
    let rows = rgb.chunks(width * 3).flat_map(|row| [&[0], row].concat()).collect::<Vec<u8>>();
    let (a, b) = rows.iter().fold((1u32, 0u32), |(a, b), x| { let a = (a + u32::from(*x)) % 65521; (a, (a + b) % 65521) });
    let mut data = vec![0x78, 1];
    let blocks = rows.chunks(65535).count();
    for (i, block) in rows.chunks(65535).enumerate() {
        data.push(u8::from(i + 1 == blocks));
        data.extend((block.len() as u16).to_le_bytes());
        data.extend((!(block.len() as u16)).to_le_bytes());
        data.extend(block);
    }
    data.extend((b << 16 | a).to_be_bytes());
    chunk(b"IDAT", &data);
    chunk(b"IEND", &[]);
    file
}

/// Writes the picture that SPL_GUI_SHOT asks for, by the path rules of --output.
pub fn save_picture(name: &str, picture: &Picture) -> Result<(), String> {
    let path = super::spl_host_path_parts(name).and_then(|parts| super::spl_host_output_target(&parts)).map_err(|e| e.message)?;
    let file = std::fs::OpenOptions::new().write(true).create_new(true).open(path);
    file.and_then(|mut file| std::io::Write::write_all(&mut file, &png(picture))).map_err(|e| format!("cannot write the picture: {}", e.kind()))
}

pub fn shown(program: &dyn Program) -> View {
    parse(&program.view()).unwrap_or_else(|message| fail(&message))
}

/// Opens the window, or replays `script` and returns the last view. With
/// SPL_GUI=window the replay drives a real window and compares its widgets.
pub fn run(mut program: Box<dyn Program>, script: Option<String>) -> Option<String> {
    let Some(script) = script else {
        native::run(program, None).unwrap_or_else(|message| fail(&message));
        return None;
    };
    if std::env::var_os("SPL_GUI").is_some_and(|mode| mode == "window") {
        return Some(native::run(program, Some(&script)).unwrap_or_else(|message| fail(&message)));
    }
    let mut view = shown(&*program);
    for (line, text) in events(&script) {
        if view.quit { fail(&format!("event line {line}: the window is closed")); }
        let e = event(&view, text).unwrap_or_else(|message| fail(&format!("event line {line}: {message}")));
        program.event(e.id, e.value);
        view = shown(&*program);
    }
    Some(program.view())
}
