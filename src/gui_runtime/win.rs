// Windows: the system's own controls (user32, comctl32), laid out here.
use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};
use std::collections::VecDeque;
use std::ptr::null;
use std::sync::OnceLock;

/// Window, font, brush and other handles.
type H = isize;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)]
#[derive(Default)]
struct Msg { window: H, message: u32, w: usize, l: isize, time: u32, point: [i32; 2], private: u32 }
#[repr(C)]
struct Class {
    size: u32, style: u32, proc: unsafe extern "system" fn(H, u32, usize, isize) -> isize,
    class_extra: i32, window_extra: i32, instance: H, icon: H, cursor: H, brush: H,
    menu: *const u16, name: *const u16, small_icon: H,
}
#[repr(C)]
struct Context {
    size: u32, flags: u32, source: *const u16, arch: u16, lang: u16,
    directory: *const u16, resource: usize, application: *const u16, module: H,
}

library!(User {
    fn RegisterClassExW(*const Class) -> u16;
    fn CreateWindowExW(u32, *const u16, *const u16, u32, i32, i32, i32, i32, H, H, H, *const c_void) -> H;
    fn DefWindowProcW(H, u32, usize, isize) -> isize;
    fn DestroyWindow(H) -> i32;
    fn PostQuitMessage(i32);
    fn GetMessageW(*mut Msg, H, u32, u32) -> i32;
    fn PeekMessageW(*mut Msg, H, u32, u32, u32) -> i32;
    fn TranslateMessage(*const Msg) -> i32;
    fn DispatchMessageW(*const Msg) -> isize;
    fn IsDialogMessageW(H, *const Msg) -> i32;
    fn SendMessageW(H, u32, usize, isize) -> isize;
    fn PostMessageW(H, u32, usize, isize) -> i32;
    fn SetWindowPos(H, H, i32, i32, i32, i32, u32) -> i32;
    fn ShowWindow(H, i32) -> i32;
    fn EnableWindow(H, i32) -> i32;
    fn IsWindowEnabled(H) -> i32;
    fn GetFocus() -> H;
    fn SetFocus(H) -> H;
    fn GetNextDlgTabItem(H, H, i32) -> H;
    fn GetClientRect(H, *mut Rect) -> i32;
    fn GetWindowRect(H, *mut Rect) -> i32;
    fn ClientToScreen(H, *mut [i32; 2]) -> i32;
    fn AdjustWindowRectEx(*mut Rect, u32, i32, u32) -> i32;
    fn InvalidateRect(H, *const Rect, i32) -> i32;
    fn ValidateRect(H, *const Rect) -> i32;
    fn SetCapture(H) -> H;
    fn ReleaseCapture() -> i32;
    fn RedrawWindow(H, *const Rect, H, u32) -> i32;
    fn SetScrollInfo(H, i32, *const [u32; 7], i32) -> i32;
    fn GetScrollInfo(H, i32, *mut [u32; 7]) -> i32;
    fn SetTimer(H, usize, u32, usize) -> usize;
    fn KillTimer(H, usize) -> i32;
    fn LoadCursorW(H, usize) -> H;
    fn GetDC(H) -> H;
    fn ReleaseDC(H, H) -> i32;
    fn DrawTextW(H, *const u16, i32, *mut Rect, u32) -> i32;
    fn SystemParametersInfoW(u32, u32, *mut c_void, u32) -> i32;
    fn PrintWindow(H, H, u32) -> i32;
    fn MessageBoxW(H, *const u16, *const u16, u32) -> i32;
});
library!(Gdi {
    fn CreateCompatibleDC(H) -> H;
    fn CreateCompatibleBitmap(H, i32, i32) -> H;
    fn DeleteDC(H) -> i32;
    fn GetDIBits(H, H, u32, u32, *mut c_void, *mut c_void, u32) -> i32;
    fn CreateFontIndirectW(*const c_void) -> H;
    fn SelectObject(H, H) -> H;
    fn DeleteObject(H) -> i32;
    fn GetDeviceCaps(H, i32) -> i32;
    fn ChoosePixelFormat(H, *const [u32; 10]) -> i32;
    fn GetPixelFormat(H) -> i32;
    fn SetPixelFormat(H, i32, *const [u32; 10]) -> i32;
    fn SwapBuffers(H) -> i32;
});
library!(Kernel {
    fn GetModuleHandleW(*const u16) -> H;
    fn GetSystemDirectoryW(*mut u16, u32) -> u32;
    fn CreateActCtxW(*const Context) -> H;
    fn ActivateActCtx(H, *mut usize) -> i32;
    fn AttachConsole(u32) -> i32;
});
library!(Controls { fn InitCommonControlsEx(*const [u32; 2]) -> i32; });
library!(PerMonitor { fn SetProcessDpiAwarenessContext(isize) -> i32; });
library!(MonitorDpi { fn GetDpiForWindow(H) -> u32; });
library!(Wgl {
    fn wglCreateContext(H) -> H;
    fn wglMakeCurrent(H, H) -> i32;
    fn wglGetProcAddress(*const c_char) -> *mut c_void;
});
/// One OpenGL context draws all canvases.
struct Graphics { wgl: Wgl, context: H, gl: Gl }

struct Api { user: User, gdi: Gdi, kernel: Kernel, window_dpi: Option<MonitorDpi> }
static API: OnceLock<Api> = OnceLock::new();
fn user() -> &'static User { &API.get().expect("loaded before the window").user }

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    /// While the Tab key moves the focus.
    static TAB: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct Ui {
    program: Box<dyn Program>,
    view: View,
    window: H,
    /// False in a replay, whose events all come from the file.
    live: bool,
    /// One per node; 0 for a node that only places others.
    controls: Vec<H>,
    font: H,
    dpi: i32,
    /// How far the content is scrolled up, in device pixels.
    scroll: i32,
    events: VecDeque<(String, String)>,
    /// The control that had the focus, while another window is active.
    away: Option<H>,
    graphics: Option<Graphics>,
    /// By id, since they outlive their windows.
    canvases: std::collections::BTreeMap<String, Canvas>,
}

const FIRST_ID: usize = 100;
const WM_DESTROY: u32 = 0x2;
const WM_PAINT: u32 = 0xf;
const WM_ERASEBKGND: u32 = 0x14;
const WM_GETDLGCODE: u32 = 0x87;
const WM_KEYDOWN: u32 = 0x100;
const WM_KEYUP: u32 = 0x101;
const WM_MOUSEMOVE: u32 = 0x200;
const WM_LBUTTONDOWN: u32 = 0x201;
const WM_LBUTTONUP: u32 = 0x202;
const WM_SIZE: u32 = 0x5;
const WM_ACTIVATE: u32 = 0x6;
const WM_NEXTDLGCTL: u32 = 0x28;
const WM_SETREDRAW: u32 = 0xb;
const WM_SETTEXT: u32 = 0xc;
const WM_GETTEXT: u32 = 0xd;
const WM_GETTEXTLENGTH: u32 = 0xe;
const WM_CLOSE: u32 = 0x10;
const WM_SETFONT: u32 = 0x30;
const WM_COMMAND: u32 = 0x111;
const WM_TIMER: u32 = 0x113;
const WM_HSCROLL: u32 = 0x114;
const WM_VSCROLL: u32 = 0x115;
const WM_MOUSEWHEEL: u32 = 0x20a;
const WM_DPICHANGED: u32 = 0x2e0;
/// Our own: events wait in `Ui::events`.
const WM_EVENTS: u32 = 0x8001;
const EM_GETSEL: u32 = 0xb0;
const EM_SETSEL: u32 = 0xb1;
const EM_LIMITTEXT: u32 = 0xc5;
const BM_GETCHECK: u32 = 0xf0;
const BM_SETCHECK: u32 = 0xf1;
const BM_CLICK: u32 = 0xf5;
const TBM_GETPOS: u32 = 0x400;
const TBM_SETPOS: u32 = 0x405;
const TBM_SETRANGEMIN: u32 = 0x407;
const TBM_SETRANGEMAX: u32 = 0x408;
const TBM_SETPAGESIZE: u32 = 0x415;
const PBM_SETPOS: u32 = 0x402;
const PBM_GETPOS: u32 = 0x408;
const STYLE: u32 = 0x00cf_0000; // WS_OVERLAPPEDWINDOW

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }

/// How a control spells text: buttons and frames read `&` as a shortcut mark.
fn spelled(kind: Kind, text: &str) -> String {
    match kind {
        Kind::Button | Kind::Check | Kind::Radio | Kind::Frame => text.replace('&', "&&"),
        Kind::Area => text.replace('\n', "\r\n"),
        _ => text.to_owned(),
    }
}

fn send(control: H, message: u32, w: usize, l: isize) -> isize {
    // SAFETY: a message with plain numbers; Windows checks the handle.
    unsafe { (user().SendMessageW)(control, message, w, l) }
}

fn set_text(control: H, text: &str) {
    send(control, WM_SETTEXT, 0, wide(text).as_ptr() as isize);
}

fn text_of(control: H) -> String {
    let mut buffer = vec![0u16; send(control, WM_GETTEXTLENGTH, 0, 0).max(0) as usize + 1];
    let count = send(control, WM_GETTEXT, buffer.len(), buffer.as_mut_ptr() as isize);
    String::from_utf16_lossy(&buffer[..count.clamp(0, buffer.len() as isize) as usize])
}

/// Start and end of the selection, in UTF-16 units.
fn selection(control: H) -> (u32, u32) {
    let (mut start, mut end) = (0u32, 0u32);
    send(control, EM_GETSEL, &raw mut start as usize, &raw mut end as isize);
    (start, end)
}

/// Whether the caret stands after the first half of a character such as an
/// emoji, which Windows types in two steps.
fn half_typed(control: H) -> bool {
    let mut buffer = vec![0u16; send(control, WM_GETTEXTLENGTH, 0, 0).max(0) as usize + 1];
    send(control, WM_GETTEXT, buffer.len(), buffer.as_mut_ptr() as isize);
    let caret = selection(control).0 as usize;
    caret > 0 && buffer.get(caret - 1).is_some_and(|c| (0xd800..0xdc00).contains(c))
        && !buffer.get(caret).is_some_and(|c| (0xdc00..0xe000).contains(c))
}

/// What the control shows now, spelled like the value of its event.
fn value_of(n: &Node, control: H) -> String {
    match n.kind {
        Kind::Input | Kind::Secret => text_of(control),
        Kind::Area => text_of(control).replace("\r\n", "\n"),
        Kind::Check | Kind::Radio => send(control, BM_GETCHECK, 0, 0).to_string(),
        Kind::Select => (send(control, 0x147, 0, 0) as i32).to_string(), // CB_GETCURSEL
        Kind::List => (send(control, 0x188, 0, 0) as i32).to_string(),   // LB_GETCURSEL
        Kind::Slider => (send(control, TBM_GETPOS, 0, 0) as i32).to_string(),
        Kind::Progress => send(control, PBM_GETPOS, 0, 0).to_string(),
        _ => String::new(),
    }
}

impl Ui {
    fn px(&self, at96: i32) -> i32 { at96 * self.dpi / 96 }

    fn is_area(&self, control: H) -> bool {
        self.controls.iter().zip(&self.view.nodes).any(|(c, n)| *c != 0 && *c == control && n.kind == Kind::Area)
    }

    fn create(&self, at: usize) -> H {
        let n = &self.view.nodes[at];
        // Style bits, after WS_CHILD | WS_VISIBLE; 0x1_0000 is WS_TABSTOP.
        let (class, style, edge) = match n.kind {
            Kind::Col | Kind::Row | Kind::Grid | Kind::Gap => return 0,
            Kind::Frame => ("BUTTON", 0x7, 0),
            Kind::Label => ("STATIC", 0x80, 0),
            Kind::Line => ("STATIC", 0x10, 0),
            Kind::Button => ("BUTTON", 0x1_0000, 0),
            Kind::Check => ("BUTTON", 0x1_0003, 0),
            Kind::Radio => ("BUTTON", 0x1_0004, 0),
            Kind::Input => ("EDIT", 0x1_0080, 0x200),
            Kind::Secret => ("EDIT", 0x1_00a0, 0x200),
            Kind::Area => ("EDIT", 0x21_1044, 0x200),
            Kind::Select => ("COMBOBOX", 0x21_0003, 0),
            Kind::List => ("LISTBOX", 0x21_0101, 0x200),
            Kind::Slider => ("msctls_trackbar32", 0x1_0000, 0),
            Kind::Progress => ("msctls_progress32", 0, 0),
            Kind::Canvas => ("SplCanvas", 0x1_0000, 0),
        };
        // Arrow keys move inside a WS_GROUP: radios that follow each other are one.
        let after_radio = n.kind == Kind::Radio && at > 0 && self.view.nodes[at - 1].kind == Kind::Radio;
        let style = if after_radio { style } else { style | 0x2_0000 };
        let text = spelled(n.kind, &n.text);
        // SAFETY: the strings outlive the call; the parent is our window.
        let control = unsafe {
            (user().CreateWindowExW)(edge, wide(class).as_ptr(), wide(&text).as_ptr(), 0x5000_0000 | style,
                0, 0, 0, 0, self.window, (FIRST_ID + at) as H, 0, null())
        };
        if control == 0 { fail("Windows cannot create another control"); }
        send(control, WM_SETFONT, self.font as usize, 0);
        if matches!(n.kind, Kind::Input | Kind::Secret | Kind::Area) { send(control, EM_LIMITTEXT, 1 << 20, 0); }
        control
    }

    /// Brings one control to the state of its node; `old` is what it had.
    fn sync(&self, at: usize, old: Option<&Node>) {
        let (n, control) = (&self.view.nodes[at], self.controls[at]);
        if control == 0 { return; }
        match n.kind {
            Kind::Label | Kind::Button | Kind::Check | Kind::Radio | Kind::Frame => {
                if old.is_some_and(|old| old.text != n.text) { set_text(control, &spelled(n.kind, &n.text)); }
            }
            Kind::Select | Kind::List if old.is_none_or(|old| old.items != n.items) => {
                // Reset and add: CB_RESETCONTENT, CB_ADDSTRING or LB_...
                let (reset, add) = if n.kind == Kind::Select { (0x14b, 0x143) } else { (0x184, 0x180) };
                send(control, WM_SETREDRAW, 0, 0);
                send(control, reset, 0, 0);
                for item in &n.items { send(control, add, 0, wide(item).as_ptr() as isize); }
                send(control, WM_SETREDRAW, 1, 0);
                // SAFETY: repaints the whole control.
                unsafe { (user().InvalidateRect)(control, null(), 1) };
            }
            // SAFETY: asks for a WM_PAINT message.
            Kind::Canvas if old.is_some_and(|old| old.drawing != n.drawing) => unsafe {
                (user().InvalidateRect)(control, null(), 0);
            },
            Kind::Slider if old.is_none_or(|old| (old.low, old.high) != (n.low, n.high)) => {
                send(control, TBM_SETRANGEMIN, 0, n.low as isize);
                send(control, TBM_SETRANGEMAX, 0, n.high as isize);
                send(control, TBM_SETPAGESIZE, 0, ((n.high - n.low) / 10).max(1) as isize);
            }
            _ => {}
        }
        let wanted = wanted(n);
        if value_of(n, control) != wanted {
            match n.kind {
                Kind::Input | Kind::Secret | Kind::Area => {
                    let caret = selection(control).1;
                    set_text(control, &spelled(n.kind, &n.text));
                    send(control, EM_SETSEL, caret as usize, caret as isize);
                }
                Kind::Check | Kind::Radio => { send(control, BM_SETCHECK, n.n as usize, 0); }
                Kind::Select => { send(control, 0x14e, n.n as usize, 0); } // CB_SETCURSEL
                Kind::List => { send(control, 0x186, n.n as usize, 0); }   // LB_SETCURSEL
                Kind::Slider => { send(control, TBM_SETPOS, 1, n.n as isize); }
                Kind::Progress => { send(control, PBM_SETPOS, n.n as usize, 0); }
                _ => {}
            }
        }
        // SAFETY: plain calls on a control of ours.
        unsafe {
            if ((user().IsWindowEnabled)(control) == 0) != n.off { (user().EnableWindow)(control, i32::from(!n.off)); }
        }
    }

    /// Shows `view`: changes controls in place, or makes new ones when the
    /// widgets themselves differ, and keeps the focus on the same id.
    fn show(&mut self, view: View, first: bool) {
        let old = std::mem::replace(&mut self.view, view);
        // SAFETY: plain calls on windows of ours.
        unsafe {
            if first || old.title != self.view.title { set_text(self.window, &self.view.title); }
            if !first && old.same_shape(&self.view) {
                for at in 0..self.controls.len() { self.sync(at, Some(&old.nodes[at])); }
            } else {
                let focus = self.away.unwrap_or_else(|| (user().GetFocus)());
                let focused = self.controls.iter().position(|c| *c != 0 && *c == focus);
                let types = |n: &Node| matches!(n.kind, Kind::Input | Kind::Secret | Kind::Area);
                let caret = focused.filter(|at| types(&old.nodes[*at])).map(|_| selection(focus));
                send(self.window, WM_SETREDRAW, 0, 0);
                for control in std::mem::take(&mut self.controls) {
                    if control != 0 { (user().DestroyWindow)(control); }
                }
                self.controls = (0..self.view.nodes.len()).map(|at| self.create(at)).collect();
                for at in 0..self.controls.len() { self.sync(at, None); }
                send(self.window, WM_SETREDRAW, 1, 0);
                let again = focused.and_then(|at| self.view.find(&old.nodes[at].id));
                if focused.is_some() {
                    let to = again.map_or(self.window, |at| self.controls[at]);
                    if self.away.is_some() { self.away = Some(to); } else { (user().SetFocus)(to); }
                }
                if let (Some(at), Some((start, end))) = (again.filter(|at| types(&self.view.nodes[*at])), caret) {
                    send(self.controls[at], EM_SETSEL, start as usize, end as isize);
                }
            }
            if self.live && (first || old.timers != self.view.timers) {
                for i in 0..old.timers.len() { (user().KillTimer)(self.window, i + 1); }
                for (i, (_, ms)) in self.view.timers.iter().enumerate() { (user().SetTimer)(self.window, i + 1, *ms, 0); }
            }
            if first || old.size != self.view.size || old.nodes != self.view.nodes {
                self.fit(first || old.size != self.view.size);
                self.layout();
            }
            if first || !old.same_shape(&self.view) {
                // RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN
                (user().RedrawWindow)(self.window, null(), 0, 0x85);
            }
            if self.view.quit { (user().PostMessageW)(self.window, WM_CLOSE, 0, 0); }
        }
    }

    fn client(&self) -> (i32, i32) {
        let mut r = Rect::default();
        // SAFETY: `r` lives through the call.
        unsafe { (user().GetClientRect)(self.window, &mut r) };
        (r.right, r.bottom)
    }

    /// Gives the window the asked size. A size of 0 fits the content: the window
    /// grows with it, as far as the screen allows, and never shrinks by itself.
    fn fit(&self, new: bool) {
        let ((wide, high), edges, mut screen) = (self.client(), self.px(24), Rect::default());
        // SAFETY: SPI_GETWORKAREA fills the rectangle.
        unsafe { (user().SystemParametersInfoW)(0x30, 0, (&raw mut screen).cast(), 0) };
        let side = |asked: i32, now: i32, content: &dyn Fn() -> i32, room: i32| match asked {
            0 => (content() + edges).min(room).max(if new { 0 } else { now }),
            _ if new => self.px(asked),
            _ => now,
        };
        let width = side(self.view.size.0, wide, &|| self.width(0), screen.right - screen.left - self.px(40));
        let height = side(self.view.size.1, high, &|| self.height(0, width - edges), screen.bottom - screen.top - self.px(80));
        if (width, height) == (wide, high) { return; }
        let mut r = Rect { right: width, bottom: height, ..Rect::default() };
        // SAFETY: `r` lives through the calls.
        unsafe {
            (user().AdjustWindowRectEx)(&mut r, STYLE, 0, 0);
            // SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            (user().SetWindowPos)(self.window, 0, 0, 0, r.right - r.left, r.bottom - r.top, 0x16);
        }
    }

    /// Size of `text`, with lines broken at `width` when it is above 0.
    fn measure(&self, text: &str, width: i32) -> (i32, i32) {
        let mut r = Rect { right: width, ..Rect::default() };
        let text = wide(if text.is_empty() { " " } else { text });
        // DT_CALCRECT | DT_NOPREFIX | DT_EXPANDTABS, and DT_WORDBREAK
        let flags = 0xc40 | if width > 0 { 0x10 } else { 0 };
        // SAFETY: the text is zero-terminated; the device context is released.
        unsafe {
            let dc = (user().GetDC)(self.window);
            let old = (API.get().expect("loaded").gdi.SelectObject)(dc, self.font);
            (user().DrawTextW)(dc, text.as_ptr(), -1, &mut r, flags);
            (API.get().expect("loaded").gdi.SelectObject)(dc, old);
            (user().ReleaseDC)(self.window, dc);
        }
        (r.right, r.bottom)
    }

    /// Natural width in device pixels.
    fn width(&self, at: usize) -> i32 {
        let n = &self.view.nodes[at];
        if n.size.0 > 0 { return self.px(n.size.0); }
        let inside = || self.view.inside(at).into_iter().map(|c| self.width(c));
        let gap = self.px(8);
        match n.kind {
            Kind::Col => inside().max().unwrap_or(0),
            Kind::Frame => (inside().max().unwrap_or(0)).max(self.measure(&n.text, 0).0) + self.px(24),
            Kind::Row => inside().map(|w| w + gap).sum::<i32>() - gap,
            Kind::Grid => (inside().max().unwrap_or(0) + gap) * n.n as i32 - gap,
            Kind::Label => self.measure(&n.text, 0).0 + 1,
            Kind::Button => (self.measure(&n.text, 0).0 + self.px(24)).max(self.px(75)),
            Kind::Check | Kind::Radio => self.measure(&n.text, 0).0 + self.px(24),
            Kind::Select => n.items.iter().map(|i| self.measure(i, 0).0).max().unwrap_or(0).max(self.px(60)) + self.px(36),
            Kind::Input | Kind::Secret | Kind::Slider | Kind::Progress | Kind::List => self.px(160),
            Kind::Area => self.px(240),
            Kind::Canvas => self.px(320),
            Kind::Line | Kind::Gap => 0,
        }
    }

    /// Natural height at a given width.
    fn height(&self, at: usize, width: i32) -> i32 {
        let n = &self.view.nodes[at];
        if n.size.1 > 0 { return self.px(n.size.1); }
        let gap = self.px(8);
        let line = || self.measure("X", 0).1;
        match n.kind {
            Kind::Col => self.view.inside(at).into_iter().map(|c| self.height(c, width) + gap).sum::<i32>() - gap,
            Kind::Frame => self.view.inside(at).into_iter().map(|c| self.height(c, width - self.px(24)) + gap).sum::<i32>() - gap + line() + self.px(18),
            Kind::Row => self.columns(at, width).into_iter().map(|(c, w)| self.height(c, w)).max().unwrap_or(0),
            Kind::Grid => {
                let (cells, cols) = (self.view.inside(at), n.n as i32);
                let cell = (width - gap * (cols - 1)) / cols;
                let rows = (cells.len() as i32 + cols - 1) / cols;
                (cells.into_iter().map(|c| self.height(c, cell)).max().unwrap_or(0) + gap) * rows - gap
            }
            Kind::Label => self.measure(&n.text, width.max(1)).1,
            Kind::Button => line() + self.px(12),
            Kind::Input | Kind::Secret | Kind::Select => line() + self.px(9),
            Kind::Check | Kind::Radio => line() + self.px(4),
            Kind::Area => line() * 5 + self.px(8),
            Kind::List => line() * 6 + self.px(6),
            Kind::Canvas => self.px(240),
            Kind::Slider => self.px(30),
            Kind::Progress => self.px(18),
            Kind::Line => 2,
            Kind::Gap => 0,
        }
    }

    /// The nodes of a row with their widths; too wide rows shrink evenly.
    fn columns(&self, at: usize, width: i32) -> Vec<(usize, i32)> {
        let inside = self.view.inside(at);
        let widths = inside.iter().map(|c| self.width(*c)).collect::<Vec<_>>();
        let (total, free) = (widths.iter().sum::<i32>(), (width - self.px(8) * (inside.len() as i32 - 1)).max(0));
        let growing = self.view.growing(at, false);
        inside.iter().zip(widths).map(|(c, w)| {
            let w = if total > free { (i64::from(w) * i64::from(free) / i64::from(total)) as i32 }
                else if growing.contains(c) { w + (free - total) / growing.len() as i32 } else { w };
            (*c, w)
        }).collect()
    }

    /// Places everything. Content that is higher than the window can be scrolled.
    fn layout(&mut self) {
        let edge = self.px(12);
        let content = |width: i32| self.height(0, width - 2 * edge) + 2 * edge;
        let need = content(self.client().0);
        // SCROLLINFO: size, SIF_RANGE | SIF_PAGE | SIF_POS, low, high, page, position.
        // The bar appears when the range is longer than the page.
        let info = |need: i32, page: i32, at: i32| [28, 7, 0, (need - 1).max(0) as u32, page as u32, at as u32, 0];
        // SAFETY: SB_VERT with a structure that lives through the call.
        let show = |info: [u32; 7]| unsafe { (user().SetScrollInfo)(self.window, 1, &info, 1) };
        show(info(need, self.client().1, self.scroll));
        // The bar itself takes width, so measure again.
        let (width, height) = self.client();
        let need = content(width);
        self.scroll = self.scroll.clamp(0, (need - height).max(0));
        show(info(need, height, self.scroll));
        self.place(0, edge, edge - self.scroll, width - 2 * edge, height.max(need) - 2 * edge);
    }

    fn scroll_to(&mut self, at: i32) {
        let before = self.scroll;
        self.scroll = at;
        self.layout();
        // SAFETY: repaints the window and its controls.
        if self.scroll != before { unsafe { (user().RedrawWindow)(self.window, null(), 0, 0x85) }; }
    }

    fn place(&self, at: usize, x: i32, y: i32, width: i32, height: i32) {
        let (n, gap) = (&self.view.nodes[at], self.px(8));
        let control = self.controls[at];
        if control != 0 {
            // The height of a combo box includes its open list.
            let high = if n.kind == Kind::Select { height + self.px(240) } else { height };
            // SAFETY: plain call; SWP_NOZORDER | SWP_NOACTIVATE.
            unsafe { (user().SetWindowPos)(control, 0, x, y, width.max(0), high.max(0), 0x14) };
        }
        let down = |x: i32, mut y: i32, width: i32, height: i32| {
            let inside = self.view.inside(at);
            let heights = inside.iter().map(|c| self.height(*c, width)).collect::<Vec<_>>();
            let free = (height - heights.iter().sum::<i32>() - gap * (inside.len() as i32 - 1)).max(0);
            let growing = self.view.growing(at, true);
            for (c, h) in inside.into_iter().zip(heights) {
                let h = if growing.contains(&c) { h + free / growing.len() as i32 } else { h };
                let asked = self.view.nodes[c].size.0;
                self.place(c, x, y, if asked > 0 { self.px(asked).min(width) } else { width }, h);
                y += h + gap;
            }
        };
        match n.kind {
            Kind::Col => down(x, y, width, height),
            Kind::Frame => {
                let top = self.measure("X", 0).1 + self.px(6);
                down(x + self.px(12), y + top, width - self.px(24), height - top - self.px(12));
            }
            Kind::Row => {
                let mut x = x;
                for (c, w) in self.columns(at, width) {
                    let child = &self.view.nodes[c];
                    let fill = child.size.1 == 0 && (child.kind.holds() || matches!(child.kind, Kind::Area | Kind::List | Kind::Canvas));
                    let h = if fill { height } else { self.height(c, w).min(height) };
                    self.place(c, x, y + (height - h) / 2, w, h);
                    x += w + gap;
                }
            }
            Kind::Grid => {
                let (cells, cols) = (self.view.inside(at), n.n as i32);
                let rows = ((cells.len() as i32 + cols - 1) / cols).max(1);
                let (w, h) = ((width - gap * (cols - 1)) / cols, (height - gap * (rows - 1)) / rows);
                for (i, c) in cells.into_iter().enumerate() {
                    let (col, row) = (i as i32 % cols, i as i32 / cols);
                    self.place(c, x + col * (w + gap), y + row * (h + gap), w, h);
                }
            }
            _ => {}
        }
    }

    /// Draws one canvas, and returns its pixels if they are asked for.
    fn paint(&mut self, at: usize, shoot: bool) -> Result<Option<Picture>, String> {
        let (n, control, gdi) = (&self.view.nodes[at], self.controls[at], &API.get().expect("loaded").gdi);
        let without = |why: &str| format!("a canvas needs a graphics driver with OpenGL 3.3: {why}");
        let mut r = Rect::default();
        // SAFETY: the canvas class keeps one device context per window; all
        // OpenGL calls follow a successful wglMakeCurrent.
        unsafe {
            (user().GetClientRect)(control, &mut r);
            if r.right <= 0 || r.bottom <= 0 { return Ok(None); }
            let dc = (user().GetDC)(control);
            if (gdi.GetPixelFormat)(dc) == 0 {
                // PIXELFORMATDESCRIPTOR: window, OpenGL, double buffer; 24 bits of color and depth
                let wish = [1 << 16 | 40, 0x25, 24 << 8, 0, 0, 24 << 24, 0, 0, 0, 0];
                if (gdi.SetPixelFormat)(dc, (gdi.ChoosePixelFormat)(dc, &wish), &wish) == 0 { return Err(without("no pixel format")); }
            }
            if self.graphics.is_none() {
                let wgl = Wgl::load(&["opengl32.dll"])?;
                let context = (wgl.wglCreateContext)(dc);
                if context == 0 || (wgl.wglMakeCurrent)(dc, context) == 0 { return Err(without("Windows cannot start OpenGL")); }
                let old = open(&["opengl32.dll"])?;
                let gl = Gl::find(&|name| {
                    let found = (wgl.wglGetProcAddress)(CString::new(name).expect("plain name").as_ptr());
                    // Drivers also say 1, 2, 3 or -1 for no.
                    if matches!(found as isize, -1..=3) { symbol(old, name) } else { Ok(found) }
                }).map_err(|e| without(&e))?;
                self.graphics = Some(Graphics { wgl, context, gl });
            }
            let Graphics { wgl, context, gl } = self.graphics.as_ref().expect("just made");
            if (wgl.wglMakeCurrent)(dc, *context) == 0 { return Err("Windows cannot use OpenGL".into()); }
            self.canvases.retain(|id, canvas| {
                let stays = self.view.find(id).is_some_and(|at| self.view.nodes[at].kind == Kind::Canvas);
                if !stays { gl.free(canvas); }
                stays
            });
            let (pixels, scale) = ((r.right, r.bottom), 96.0 / self.dpi as f32);
            let canvas = self.canvases.entry(n.id.clone()).or_default();
            gl.draw(canvas, &n.drawing, pixels, (r.right as f32 * scale, r.bottom as f32 * scale)).map_err(|e| format!("canvas `{}`: {e}", n.id))?;
            let picture = shoot.then(|| gl.picture(pixels));
            (gdi.SwapBuffers)(dc);
            Ok(picture)
        }
    }

    /// Mouse and keys of a canvas.
    fn touched(&mut self, control: H, message: u32, w: usize, l: isize) {
        let Some(at) = self.controls.iter().position(|c| *c == control) else { return };
        let word = match message { WM_KEYDOWN => "key", WM_KEYUP => "keyup", WM_LBUTTONDOWN => "down", WM_LBUTTONUP => "up", _ => "move" };
        let value = if matches!(message, WM_KEYDOWN | WM_KEYUP) {
            let name = match w as u8 {
                c @ (b'0'..=b'9' | b'A'..=b'Z') => (c.to_ascii_lowercase() as char).to_string(),
                c => match KEYS.iter().find(|k| k.1 == u32::from(c)) { Some(k) => k.0.to_owned(), None => return },
            };
            format!("{word} {name}")
        } else {
            let place = |at: isize| (i32::from(at as u16 as i16) * 96).div_euclid(self.dpi);
            format!("{word} {} {}", place(l), place(l >> 16))
        };
        self.report(at, value);
    }

    /// The message font of the system at the dpi of the window.
    fn make_font(&mut self) {
        let mut metrics = [0u32; 126]; // NONCLIENTMETRICSW, 504 bytes; lfMessageFont is its last LOGFONTW
        metrics[0] = 504;
        let api = API.get().expect("loaded");
        // SAFETY: SPI_GETNONCLIENTMETRICS fills the buffer of the given size.
        unsafe {
            let filled = (user().SystemParametersInfoW)(0x29, 504, metrics.as_mut_ptr().cast(), 0) != 0;
            let dc = (user().GetDC)(0);
            let system = (api.gdi.GetDeviceCaps)(dc, 88).max(1); // LOGPIXELSX
            (user().ReleaseDC)(0, dc);
            const FONT: usize = 102; // word 102 = byte 408
            if filled {
                metrics[FONT] = (metrics[FONT] as i32 * self.dpi / system) as u32;
                if self.font != 0 { (api.gdi.DeleteObject)(self.font); }
                self.font = (api.gdi.CreateFontIndirectW)(metrics[FONT..].as_ptr().cast());
            }
        }
    }

    /// Hands all waiting events to the program, then shows its new view.
    fn deliver(&mut self) {
        if self.events.is_empty() { return; }
        while let Some((id, value)) = self.events.pop_front() { self.program.event(id, value); }
        let view = shown(&*self.program);
        self.show(view, false);
    }

    /// A control reports a change: queue the event. All queued events run before
    /// controls are written, so that fast typing is never set back.
    fn notice(&mut self, control: H, code: usize) {
        let Some(at) = self.controls.iter().position(|c| *c == control && control != 0) else { return };
        let n = &self.view.nodes[at];
        let value = match (n.kind, code) {
            (Kind::Button | Kind::Radio, 0) => String::new(),
            (Kind::Input | Kind::Secret | Kind::Area, 0x300) | (Kind::Check, 0) | (Kind::Select | Kind::List, 1) | (Kind::Slider, _) => value_of(n, control),
            _ => return,
        };
        // The end of a drag changes nothing; a list without a choice says nothing.
        if n.kind == Kind::Slider && self.events.is_empty() && value == wanted(n) { return; }
        if matches!(n.kind, Kind::Select | Kind::List) && value == "-1" { return; }
        // A radio also reports a click when it gets the focus: Tab chooses
        // nothing, and an arrow key chooses once.
        if n.kind == Kind::Radio && (TAB.get() || self.events.back().is_some_and(|last| last.0 == n.id)) { return; }
        if matches!(n.kind, Kind::Input | Kind::Secret | Kind::Area) && half_typed(control) { return; }
        self.report(at, value);
    }

    fn queue(&mut self, id: String, value: String) {
        self.events.push_back((id, value));
        // SAFETY: a message of our own to our window.
        unsafe { (user().PostMessageW)(self.window, WM_EVENTS, 0, 0) };
    }

    /// Enter in the window: an input reports its text, a button is pressed.
    fn enter(&mut self) {
        // SAFETY: plain call.
        let focus = unsafe { (user().GetFocus)() };
        let Some(at) = self.controls.iter().position(|c| *c == focus && focus != 0) else { return };
        let n = &self.view.nodes[at];
        match n.kind {
            Kind::Input | Kind::Secret => self.queue(format!("{}.enter", n.id), value_of(n, focus)),
            Kind::Button => self.queue(n.id.clone(), String::new()),
            _ => {}
        }
    }
}

unsafe extern "system" fn on_message(window: H, message: u32, w: usize, l: isize) -> isize {
    // While the program itself changes controls, `UI` is borrowed and the
    // notifications that this causes are left out.
    let handled = UI.with(|ui| {
        let Ok(mut ui) = ui.try_borrow_mut() else { return false };
        let Some(ui) = ui.as_mut() else { return false };
        match message {
            WM_SIZE if w != 1 => ui.layout(), // 1: minimized
            // Windows gives the focus to the window itself; it belongs to the
            // control that had it.
            // SAFETY: plain calls on windows of ours.
            WM_ACTIVATE => unsafe {
                if w & 0xffff == 0 {
                    let focus = (user().GetFocus)();
                    if focus != 0 || ui.away.is_none() { ui.away = Some(focus); }
                    return true;
                }
                let Some(control) = ui.away.take().filter(|c| ui.controls.contains(c) && (user().IsWindowEnabled)(*c) != 0) else { return false };
                (user().SetFocus)(control);
            },
            // Tab in an area, which only dialogs answer.
            // SAFETY: as above.
            WM_NEXTDLGCTL if l == 0 => unsafe {
                let next = (user().GetNextDlgTabItem)(window, (user().GetFocus)(), i32::from(w != 0));
                if next != 0 { (user().SetFocus)(next); }
            },
            WM_EVENTS => ui.deliver(),
            WM_COMMAND if w & 0xffff == 1 => ui.enter(),
            WM_COMMAND if l == 0 => {}
            WM_COMMAND => ui.notice(l, w >> 16 & 0xffff),
            WM_HSCROLL => ui.notice(l, 0),
            WM_MOUSEWHEEL => ui.scroll_to(ui.scroll - i32::from((w >> 16) as u16 as i16) * ui.px(60) / 120),
            WM_VSCROLL => {
                let mut info = [28, 0x17, 0, 0, 0, 0, 0];
                // SAFETY: SB_VERT, SIF_ALL; the structure lives through the call.
                unsafe { (user().GetScrollInfo)(window, 1, &mut info) };
                let page = info[4] as i32;
                ui.scroll_to(match w & 0xffff {
                    0 => ui.scroll - ui.px(24), 1 => ui.scroll + ui.px(24),
                    2 => ui.scroll - page, 3 => ui.scroll + page,
                    4 | 5 => info[6] as i32, // the thumb
                    6 => 0, 7 => info[3] as i32,
                    _ => return true,
                });
            }
            WM_TIMER => {
                let timer = ui.view.timers.get(w.wrapping_sub(1)).map(|(id, _)| id.clone());
                if let Some(id) = timer { ui.queue(id, String::new()); }
            }
            WM_DPICHANGED => {
                ui.dpi = (w & 0xffff) as i32;
                ui.make_font();
                for control in &ui.controls { if *control != 0 { send(*control, WM_SETFONT, ui.font as usize, 0); } }
                // SAFETY: `l` points to the rectangle that Windows suggests.
                unsafe {
                    let r = *(l as *const Rect);
                    (user().SetWindowPos)(window, 0, r.left, r.top, r.right - r.left, r.bottom - r.top, 0x14);
                }
                ui.layout();
            }
            _ => return false,
        }
        true
    });
    if handled { return 0; }
    // SAFETY: passes on what Windows gave us.
    unsafe {
        if message == WM_DESTROY { (user().PostQuitMessage)(0); return 0; }
        (user().DefWindowProcW)(window, message, w, l)
    }
}

unsafe extern "system" fn on_canvas(window: H, message: u32, w: usize, l: isize) -> isize {
    // SAFETY: plain calls on the canvas itself; `l` of WM_GETDLGCODE is null or a message.
    unsafe {
        match message {
            WM_PAINT => {
                UI.with(|ui| {
                    let Ok(mut ui) = ui.try_borrow_mut() else { return };
                    let Some(ui) = ui.as_mut() else { return };
                    let Some(at) = ui.controls.iter().position(|c| *c == window) else { return };
                    if let Err(message) = ui.paint(at, false) { fail(&message); }
                });
                (user().ValidateRect)(window, null());
                return 0;
            }
            WM_ERASEBKGND => return 1,
            // Every key but Tab: DLGC_WANTMESSAGE.
            WM_GETDLGCODE => return if l != 0 && (*(l as *const Msg)).w == 9 { 0 } else { 4 },
            WM_LBUTTONDOWN => { (user().SetFocus)(window); (user().SetCapture)(window); }
            WM_LBUTTONUP => { (user().ReleaseCapture)(); }
            WM_MOUSEMOVE | WM_KEYDOWN | WM_KEYUP => {}
            _ => return (user().DefWindowProcW)(window, message, w, l),
        }
    }
    UI.with(|ui| if let Ok(mut ui) = ui.try_borrow_mut() && let Some(ui) = ui.as_mut() { ui.touched(window, message, w, l); });
    0
}

/// Selects version 6 of the common controls, the current look, without a
/// manifest file: the system's own shell32.dll carries one as resource 124.
fn use_current_look(kernel: &Kernel) {
    let mut directory = [0u16; 512];
    // SAFETY: the buffers outlive the calls; a failure keeps the old look.
    unsafe {
        let length = (kernel.GetSystemDirectoryW)(directory.as_mut_ptr(), 500) as usize;
        if length == 0 || length >= 500 { return; }
        let mut file = directory[..length].to_vec();
        file.extend(wide("\\shell32.dll"));
        let context = Context {
            // ASSEMBLY_DIRECTORY_VALID | RESOURCE_NAME_VALID
            size: std::mem::size_of::<Context>() as u32, flags: 0xc, source: file.as_ptr(), arch: 0, lang: 0,
            directory: directory.as_ptr(), resource: 124, application: null(), module: 0,
        };
        let handle = (kernel.CreateActCtxW)(&context);
        let mut cookie = 0;
        if handle != -1 && handle != 0 { (kernel.ActivateActCtx)(handle, &mut cookie); }
    }
}

/// Lets a program started from a console write to it: GUI programs have none.
pub fn attach_console() {
    if let Ok(kernel) = Kernel::load(&["kernel32.dll"]) {
        // SAFETY: plain call, ATTACH_PARENT_PROCESS.
        unsafe { (kernel.AttachConsole)(u32::MAX) };
    }
}

pub fn alert(message: &str) {
    if let Some(api) = API.get() {
        if std::env::var_os("SPL_GUI").is_some() { return; }
        // SAFETY: both strings outlive the call; MB_ICONERROR.
        unsafe { (api.user.MessageBoxW)(0, wide(message).as_ptr(), wide("SPL").as_ptr(), 0x10) };
    }
}

fn open_window(program: Box<dyn Program>, active: bool) -> Result<H, String> {
    let kernel = Kernel::load(&["kernel32.dll"])?;
    use_current_look(&kernel);
    let aware = PerMonitor::load(&["user32.dll"]);
    let _ = API.set(Api {
        user: User::load(&["user32.dll"])?, gdi: Gdi::load(&["gdi32.dll"])?, kernel,
        window_dpi: MonitorDpi::load(&["user32.dll"]).ok(),
    });
    let api = API.get().expect("just set");
    // SAFETY: the class name and structures outlive the calls that read them.
    unsafe {
        if let Ok(aware) = aware { (aware.SetProcessDpiAwarenessContext)(-4); }
        (Controls::load(&["comctl32.dll"])?.InitCommonControlsEx)(&[8, 0x24]);
        let instance = (api.kernel.GetModuleHandleW)(null());
        let name = wide("SplWindow");
        let class = Class {
            size: std::mem::size_of::<Class>() as u32, style: 3, proc: on_message, class_extra: 0, window_extra: 0,
            instance, icon: 0, cursor: (user().LoadCursorW)(0, 32512), brush: 16, // COLOR_BTNFACE + 1
            menu: null(), name: name.as_ptr(), small_icon: 0,
        };
        let canvas = wide("SplCanvas");
        // CS_OWNDC with the redraw styles, and an arrow without a background
        let drawn = Class { style: 0x23, proc: on_canvas, brush: 0, name: canvas.as_ptr(), ..class };
        if (user().RegisterClassExW)(&class) == 0 || (user().RegisterClassExW)(&drawn) == 0 { return Err("Windows cannot register the window".into()); }
        // CW_USEDEFAULT; a replay stays out of sight.
        let place = if active { i32::MIN } else { -30_000 };
        let window = (user().CreateWindowExW)(0, name.as_ptr(), name.as_ptr(), STYLE, place, place, 100, 100, 0, 0, instance, null());
        if window == 0 { return Err("Windows cannot open a window".into()); }
        let dpi = api.window_dpi.as_ref().map_or(96, |d| (d.GetDpiForWindow)(window)) as i32;
        let view = shown(&*program);
        let mut ui = Ui { program, view: view.clone(), window, live: active, controls: Vec::new(), font: 0, dpi, scroll: 0, events: VecDeque::new(), away: None, graphics: None, canvases: Default::default() };
        ui.make_font();
        ui.show(view, true);
        let first = ui.controls.iter().zip(&ui.view.nodes).find(|(c, n)| **c != 0 && !n.id.is_empty() && !n.off).map(|(c, _)| *c);
        UI.with(|slot| *slot.borrow_mut() = Some(ui));
        (user().ShowWindow)(window, if active { 5 } else { 4 }); // SW_SHOW, SW_SHOWNOACTIVATE
        // `UI` is borrowed, so that a radio which gets the focus is not chosen.
        if let Some(control) = first.filter(|_| active) { with(|_| (user().SetFocus)(control)); }
        Ok(window)
    }
}

/// Runs messages: all that are waiting, or until the window closes.
fn pump(window: H, wait: bool) {
    let mut m = Msg::default();
    // SAFETY: `m` outlives the calls.
    unsafe {
        while if wait { (user().GetMessageW)(&mut m, 0, 0, 0) > 0 } else { (user().PeekMessageW)(&mut m, 0, 0, 0, 1) != 0 } {
            if m.message == 0x12 { return; } // WM_QUIT
            // Esc in an area would close the window.
            if m.message == WM_KEYDOWN && m.w == 0x1b && with(|ui| ui.is_area(m.window)) { continue; }
            TAB.set(m.message == WM_KEYDOWN && m.w == 9);
            if (user().IsDialogMessageW)(window, &m) == 0 {
                (user().TranslateMessage)(&m);
                (user().DispatchMessageW)(&m);
            }
            TAB.set(false);
        }
    }
}

/// Does what the user would do to cause `e`, on the control itself.
fn act(e: &Event) {
    let Some(at) = e.at else { return with(|ui| ui.queue(e.id.clone(), String::new())) };
    let (n, control, window) = with(|ui| (ui.view.nodes[at].clone(), ui.controls[at], ui.window));
    let index = e.value.parse::<isize>().unwrap_or(0);
    let id = FIRST_ID + at;
    if e.enter {
        // SAFETY: plain call.
        unsafe { (user().SetFocus)(control) };
        send(window, WM_COMMAND, 1, 0);
        return;
    }
    if !matches!(n.kind, Kind::Button | Kind::Radio) && e.value == value_of(&n, control) {
        return with(|ui| ui.queue(e.id.clone(), e.value.clone()));
    }
    match n.kind {
        Kind::Button | Kind::Check | Kind::Radio => {
            let before = send(control, BM_GETCHECK, 0, 0);
            send(control, BM_CLICK, 0, 0);
            // BM_CLICK can be lost while the window is not the active one, as
            // on a busy test machine. Then the click is done as the button
            // itself does it: the check changes, the window is told.
            if with(|ui| ui.events.is_empty()) {
                if n.kind != Kind::Button && send(control, BM_GETCHECK, 0, 0) == before {
                    send(control, BM_SETCHECK, if n.kind == Kind::Radio { 1 } else { usize::from(before == 0) }, 0);
                }
                send(window, WM_COMMAND, id, control);
            }
        }
        Kind::Input | Kind::Secret => set_text(control, &e.value),
        Kind::Area => {
            send(control, EM_SETSEL, 0, -1);
            send(control, 0xc2, 1, wide(&spelled(n.kind, &e.value)).as_ptr() as isize); // EM_REPLACESEL
        }
        Kind::Select | Kind::List => {
            send(control, if n.kind == Kind::Select { 0x14e } else { 0x186 }, index as usize, 0);
            send(window, WM_COMMAND, 1 << 16 | id, control);
        }
        Kind::Canvas => {
            let words = e.value.split(' ').collect::<Vec<_>>();
            let message = match words[0] { "key" => WM_KEYDOWN, "keyup" => WM_KEYUP, "down" => WM_LBUTTONDOWN, "up" => WM_LBUTTONUP, _ => WM_MOUSEMOVE };
            if words.len() == 2 {
                let code = KEYS.iter().find(|k| k.0 == words[1]).map_or_else(|| u32::from(words[1].as_bytes()[0].to_ascii_uppercase()), |k| k.1);
                send(control, message, code as usize, 0);
            } else {
                // Rounded up, so that `touched` finds the same place again.
                let dpi = with(|ui| ui.dpi);
                let place = |word: &str| -(-word.parse::<i32>().unwrap_or(0) * dpi).div_euclid(96) as u16 as isize;
                send(control, message, 1, place(words[2]) << 16 | place(words[1]));
            }
        }
        Kind::Slider => {
            send(control, TBM_SETPOS, 1, index);
            send(window, WM_HSCROLL, 0, control);
        }
        _ => {}
    }
}

fn picture(ui: &mut Ui) -> Result<Picture, String> {
    let gdi = &API.get().expect("loaded").gdi;
    let mut r = Rect::default();
    // SAFETY: `pixels` holds the asked rows of 32-bit pixels; all handles are freed.
    unsafe {
        (user().GetClientRect)(ui.window, &mut r);
        let (width, height) = (r.right.max(1), r.bottom.max(1));
        let screen = (user().GetDC)(ui.window);
        let (dc, bitmap) = ((gdi.CreateCompatibleDC)(screen), (gdi.CreateCompatibleBitmap)(screen, width, height));
        let old = (gdi.SelectObject)(dc, bitmap);
        let drawn = (user().PrintWindow)(ui.window, dc, 3); // PW_CLIENTONLY | PW_RENDERFULLCONTENT
        (gdi.SelectObject)(dc, old);
        // BITMAPINFOHEADER with rows from the top
        let mut header = [40, width as u32, -height as u32, 32 << 16 | 1, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut pixels = vec![0u32; (width * height) as usize];
        let rows = (gdi.GetDIBits)(dc, bitmap, 0, height as u32, pixels.as_mut_ptr().cast(), header.as_mut_ptr().cast(), 0);
        (gdi.DeleteObject)(bitmap);
        (gdi.DeleteDC)(dc);
        (user().ReleaseDC)(ui.window, screen);
        if drawn == 0 || rows != height { return Err("Windows cannot picture the window".into()); }
        let rgb = pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        let mut whole = (width as usize, height as usize, rgb);
        // PrintWindow leaves out what the graphics card draws.
        let mut corner = [0, 0];
        (user().ClientToScreen)(ui.window, &mut corner);
        for at in (0..ui.controls.len()).filter(|at| ui.view.nodes[*at].kind == Kind::Canvas).collect::<Vec<_>>() {
            (user().GetWindowRect)(ui.controls[at], &mut r);
            if let Some(part) = ui.paint(at, true)? { paste(&mut whole, &part, r.left - corner[0], r.top - corner[1]); }
        }
        Ok(whole)
    }
}

/// Compares every control with the view it should show.
fn compare(ui: &mut Ui) -> Result<(), String> {
    for at in 0..ui.controls.len() {
        if ui.view.nodes[at].kind == Kind::Canvas { ui.paint(at, false)?; }
    }
    for (n, control) in ui.view.nodes.iter().zip(&ui.controls).filter(|(_, c)| **c != 0) {
        let text = matches!(n.kind, Kind::Label | Kind::Button | Kind::Check | Kind::Radio | Kind::Frame);
        let (found, wanted) = if text { (text_of(*control), spelled(n.kind, &n.text)) } else { (value_of(n, *control), wanted(n)) };
        // SAFETY: plain call.
        let off = unsafe { (user().IsWindowEnabled)(*control) } == 0;
        if found != wanted || off != n.off {
            return Err(format!("{:?} `{}` shows `{found}`, not `{wanted}`", n.kind, n.id));
        }
    }
    Ok(())
}

pub fn run(program: Box<dyn Program>, script: Option<&str>) -> Result<String, String> {
    let window = open_window(program, script.is_none())?;
    let Some(script) = script else {
        pump(window, true);
        return Ok(String::new());
    };
    replay(script, || pump(window, false), act, compare)
}
