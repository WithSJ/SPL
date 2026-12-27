//! SPL23 window programs: `init`, `view` and `update` instead of `main`.
//! Every replay runs without a window and, where there is a display, again on
//! real controls, which must report the same events and show the same values.
mod common;
use common::{Ran, fresh_dir};
use std::{fs, path::{Path, PathBuf}, process::Command};

fn spl(dir: &Path, args: &[&str]) -> Ran {
    common::run(Command::new(env!("CARGO_BIN_EXE_spl")).args(["--dialect", "spl23"]).args(args).current_dir(dir))
}

fn build(name: &str, source: &str) -> PathBuf {
    let dir = fresh_dir(name);
    fs::create_dir(dir.join("pkg")).unwrap();
    fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("packages/gui/0.1.0/gui.s20"), dir.join("pkg/gui.s20")).unwrap();
    fs::write(dir.join("app.s23"), source).unwrap();
    let ran = spl(&dir, &["compile", "app.s23", "-o", "app.exe"]);
    assert_eq!(ran.status, Some(0), "{ran:?}");
    dir
}

/// SPL_TEST_WINDOW=1 demands a window; without it Linux needs a display.
fn has_window() -> bool {
    std::env::var_os("SPL_TEST_WINDOW").is_some_and(|v| v == "1") || cfg!(windows)
}

fn program(dir: &Path) -> Command {
    let mut command = Command::new(dir.join("app.exe"));
    command.env("NO_AT_BRIDGE", "1");
    command
}

/// Runs with a real window. Where parts of a desktop are missing, such as icons
/// or the accessibility service, GTK warns on stderr; only our lines count.
fn in_window(command: &mut Command) -> Ran {
    let mut ran = common::run(command.env("SPL_GUI", "window"));
    if cfg!(unix) {
        let mut ours = false;
        ran.stderr = ran.stderr.lines().filter(|line| {
            // A message of ours may have more lines; a warning starts with a blank one.
            ours = ["gui: ", "trap[", "host: "].iter().any(|start| line.starts_with(start)) || ours && !line.is_empty();
            ours
        }).map(|line| format!("{line}\n")).collect();
    }
    ran
}

fn app(dir: &Path, window: bool, args: &[&str]) -> Ran {
    let mut command = program(dir);
    command.args(args).current_dir(dir);
    if window { in_window(&mut command) } else { common::run(command.env_remove("SPL_GUI")) }
}

fn replay(dir: &Path, events: &str, args: &[&str]) -> Ran {
    fs::write(dir.join("events.txt"), events).unwrap();
    let args = [&["--input", "events.txt"], args].concat();
    let ran = app(dir, false, &args);
    // `spl run` needs no compiler and must give the same.
    let mut run = Command::new(env!("CARGO_BIN_EXE_spl"));
    run.env_remove("SPL_GUI").env("PATH", "").current_dir(dir).args(["run", "app.s23"]).args(&args);
    assert_eq!(common::run(&mut run), ran, "interpreted replay of {events:?}");
    if has_window() { assert_eq!(app(dir, true, &args), ran, "window replay of {events:?}"); }
    ran
}

const ALL: &str = r##"module app
import g pkg/gui.s20
record S name text n i64 dark bool size i64 pick i64 note text word text
init args = S.new "" len args false 40 1 "one\ntwo" ""
pickers s = g.col [g.select "kind" S.pick s ["First" "Second & last"] g.size 200 80 g.list "all" S.pick s ["Apple" "Banana"]]
looks s = g.box "Looks & more" [g.row [g.radio "small" == S.pick s 0 "Small" g.radio "big" == S.pick s 1 "Big"] g.check "dark" S.dark s "Dark & quiet" g.slider "size" -50 100 S.size s g.progress if < S.size s 0 0 S.size s]
pad s = g.grid 3 map ["1" "2" "3" "4" "5"] g.button text.concat "k" it it
body s = [g.row [g.grow g.input "name" S.name s g.button "hello" "Say && hello"] g.label text.concat "Hello, " S.name s g.secret "word" S.word s g.row [g.button "dec" "-" g.label text.from_i64 S.n s g.button "inc" "+ & more" g.gap self.looks s] g.line self.pickers s self.pad s g.area "note" S.note s g.off == S.n s 0 g.button "zero" "Reset" if > S.n s 90 g.quit "" g.timer "tick" 60000]
view s = g.window 480 0 text.concat "Test " S.name s self.body s
number s id v = if text.eq id "inc" S.with_n s + S.n s 1 if text.eq id "dec" S.with_n s - S.n s 1 if text.eq id "zero" S.with_n s 0 if text.eq id "tick" S.with_n s + S.n s 5 if text.eq id "name.enter" S.with_n s + S.n s 10 if text.eq id "size" S.with_size s g.int v self.other s id v
other s id v = if text.eq id "name" S.with_name s v if text.eq id "note" S.with_note s v if text.eq id "word" S.with_word s v if text.eq id "dark" S.with_dark s g.on v if text.eq id "small" S.with_pick s 0 if text.eq id "big" S.with_pick s 1 if any ["kind" "all"] text.eq it id S.with_pick s g.int v if text.eq id "k5" S.with_n s / 100 S.n s s
update s id v = self.number s id v
"##;

const SHOWN: &str = "win 480 0 Test Ünï
row
grow
input name Ünï
button hello Say && hello
end
label Hello, Ünï
secret word s3
row
button dec -
label 26
button inc + & more
gap
box Looks & more
row
radio small 0 Small
radio big 1 Big
end
check dark 1 Dark & quiet
slider size -50 100 -7
progress 0
end
end
line
col
select kind 1
item First
item Second & last
size 200 80
list all 1
item Apple
item Banana
end
grid 3
button k1 1
button k2 2
button k3 3
button k4 4
button k5 5
end
area note a\\nb\\\\c\\n
button zero Reset

timer tick 60000
";

#[test]
fn every_widget_reports_and_shows() {
    let dir = build("gui-all", ALL);
    let events = "# comment\n\nname \nname A\nname Ünï\nname.enter\ninc\ninc\ndec\ndark 1\ndark 0\ndark 1\nsmall\nkind 1\nall 0\nbig\nbig\nsize 77\nsize -7\nword s3\nnote a\\nb\\\\c\\n\ntick\nname.enter Ünï\nhello\nk1\n";
    assert_eq!(replay(&dir, events, &[]), Ran::new(0, SHOWN, ""));
    // Arguments go to `init`, the last view can go to a file.
    let ran = app(&dir, false, &["--input", "events.txt", "--output", "view.txt", "--", "x", "y"]);
    assert_eq!(ran, Ran::new(0, "", ""));
    assert_eq!(fs::read_to_string(dir.join("view.txt")).unwrap() + "\n", SHOWN.replace("label 26", "label 28"));
    if has_window() {
        let mut command = program(&dir);
        let ran = in_window(command.args(["--input", "events.txt"]).env("SPL_GUI_SHOT", "shot.png").current_dir(&dir));
        assert_eq!(ran, Ran::new(0, SHOWN, ""));
        let shot = fs::read(dir.join("shot.png")).unwrap();
        assert!(shot.starts_with(b"\x89PNG\r\n\x1a\n") && shot.ends_with(b"IEND\xae\x42\x60\x82"));
        assert_eq!(shot[16..20], if cfg!(windows) { shot[16..20].to_vec() } else { 480u32.to_be_bytes().to_vec() });
    }
}

#[test]
fn wrong_events_and_traps_stop_the_replay() {
    let dir = build("gui-events", ALL);
    for (events, message) in [
        ("inc\nnone 1\n", "event line 2: the window has no `none`"),
        ("zero\n", "event line 1: `zero` is off"),
        ("inc 1\n", "event line 1: `inc` cannot send `1`"),
        ("dark 2\n", "event line 1: `dark` cannot send `2`"),
        ("kind 2\n", "event line 1: `kind` cannot send `2`"),
        ("size 101\n", "event line 1: `size` cannot send `101`"),
        ("size 07\n", "event line 1: `size` cannot send `07`"),
        ("name a\\nb\n", "event line 1: `name` cannot send `a\nb`"),
        ("name a\\tb\n", "event line 1: `\\` must be followed by `n` or `\\`"),
        ("inc.enter\n", "event line 1: `inc` has no enter event"),
        ("tick 1\n", "event line 1: timer `tick` has no value"),
    ] {
        assert_eq!(replay(&dir, events, &[]), Ran::new(3, "", &format!("gui: {message}\n")), "{events:?}");
    }
    assert_eq!(replay(&dir, "k5\n", &[]), Ran::new(101, "", "trap[div-by-zero] at app.s23:11:331\n"));
    let quit = "tick\n".repeat(19);
    assert_eq!(replay(&dir, &quit, &[]).status, Some(0));
    assert_eq!(replay(&dir, &(quit + "\ninc\n"), &[]), Ran::new(3, "", "gui: event line 21: the window is closed\n"));
    assert_eq!(app(&dir, false, &["--inptu", "x"]), Ran::new(2, "", "host: unknown option\n"));
}

#[test]
fn wrong_views_name_their_line() {
    let dir = build("gui-views", "module app\ninit args = text.join args \"\\n\"\nview s = s\nupdate s id v = v\n");
    for (view, message) in [
        ("label a\nlabels b", "view line 2: unknown widget `labels`"),
        ("button a x\ninput a y", "view line 2: id `a` is used twice"),
        ("button", "view line 1: expected an id without spaces and dots"),
        ("button a.b c", "view line 1: expected an id without spaces and dots"),
        ("row\nlabel a", "view line 2: a `row`, `col`, `grid` or `box` has no `end`"),
        ("end", "view line 1: `end` without an open `row`, `col`, `grid` or `box`"),
        ("select a 1\nitem x", "view line 2: `a` selects item 1 of 1"),
        ("item x", "view line 1: `item` must follow a `select` or `list`"),
        ("slider a 5 5 5", "view line 1: expected a number from 6 to 1000000000, got `5`"),
        ("progress 101", "view line 1: expected a number from 0 to 100, got `101`"),
        ("line 3", "view line 1: `line` has more fields than it takes"),
        ("grow", "view line 1: `size`, `grow` and `off` need a widget after them"),
        ("off\nend", "view line 2: `end` without an open `row`, `col`, `grid` or `box`"),
        ("col\noff\nend", "view line 3: `size`, `grow` and `off` need a widget, not `end`"),
        ("radio a 1 x\nradio b 1 y", "view line 2: two radios of one group are on"),
        ("input a x\\ny", "view line 1: `input` holds one line; use `area`"),
    ] {
        assert_eq!(replay(&dir, "", &["--", view]), Ran::new(3, "", &format!("gui: {message}\n")), "{view:?}");
    }
    // The state is the view here: every event replaces all widgets.
    assert_eq!(replay(&dir, "a input b\nb list c -1\n", &["--", "input a"]), Ran::new(0, "list c -1\n", ""));
}

#[test]
fn only_window_programs_get_the_runtime() {
    let dir = fresh_dir("gui-check");
    let check = |source: &str, command: &str| {
        fs::write(dir.join("app.s23"), source).unwrap();
        spl(&dir, &[command, "app.s23"])
    };
    let window = "module app\ninit = 0\nview s = text.from_i64 s\nupdate s id v = + s text.len text.concat id v\n";
    assert_eq!(check(window, "check"), Ran::new(0, "app.init: () -> i64; app.view: (i64) -> text; app.update: (i64, text, text) -> i64\n", ""));
    let rust = check(window, "expand").stdout;
    assert!(rust.starts_with("#![deny(unsafe_code)]\n") && rust.contains("mod spl_gui"));
    // With `main` the three names mean nothing special.
    let plain = check(&format!("{window}main = view init\n"), "expand");
    assert_eq!((plain.status, plain.stderr.as_str()), (Some(0), ""));
    let plain = plain.stdout;
    assert!(plain.starts_with("#![forbid(unsafe_code)]\n") && !plain.contains("spl_gui") && !plain.contains("unsafe extern"));
    for (source, message) in [
        ("module app\ninit = 0\nview s = text.from_i64 s\n", "app.s23:1:1: compile requires root main, or init, view and update"),
        ("module app\ninit = 0\nview s = text.from_i64 s\nupdate s id = s\n", "app.s23:4:1: window program: `update` takes the state, an id and a value"),
        ("module app\ninit a b = 0\nview s = text.from_i64 s\nupdate s id v = s\n", "app.s23:2:1: window program: `init` takes nothing or the arguments"),
        ("module app\ninit = 0\nview s = s\nupdate s id v = s\n", "app.s23:"),
        ("module app\ninit = 0\nview s = text.from_i64 s\nupdate s id v = v\n", "app.s23:"),
    ] {
        let ran = check(source, "compile");
        assert!(ran.status == Some(1) && ran.stderr.starts_with(&format!("spl23: {message}")), "{ran:?}");
    }
    fs::write(dir.join("app.s23"), window).unwrap();
    assert_eq!(spl(&dir, &["compile", "app.s23", "-o", "app.exe"]).status, Some(0));
    assert_eq!(app(&dir, false, &["--input", "app.s23", "--", "x"]), Ran::new(2, "", "host: this program takes no arguments\n"));
}
