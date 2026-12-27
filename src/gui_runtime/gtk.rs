// Linux: GTK 3, opened when the window is. The boxes of GTK place the widgets.
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

/// A widget or another GTK object.
type W = *mut c_void;
type S = *const c_char;
/// The start of a GdkEvent on 64-bit systems. Mouse events have `x` and `y`;
/// for keys the same place holds the state and the key itself.
#[repr(C)]
struct Signal { kind: i32, window: W, sent: i8, time: u32, x: f64, y: f64 }
/// GError
#[repr(C)]
struct Failed { domain: u32, code: i32, message: S }
/// Filled by GTK; larger than its GtkTextIter.
type Iter = [u64; 16];

library!(Gtk {
    fn gtk_init_check(*mut i32, *mut W) -> i32;
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration_do(i32) -> i32;
    fn gtk_window_new(i32) -> W;
    fn gtk_window_set_title(W, S);
    fn gtk_window_resize(W, i32, i32);
    fn gtk_window_get_focus(W) -> W;
    fn gtk_container_add(W, W);
    fn gtk_container_set_border_width(W, u32);
    fn gtk_widget_show_all(W);
    fn gtk_widget_destroy(W);
    fn gtk_widget_set_size_request(W, i32, i32);
    fn gtk_widget_set_sensitive(W, i32);
    fn gtk_widget_get_sensitive(W) -> i32;
    fn gtk_widget_set_halign(W, i32);
    fn gtk_widget_set_valign(W, i32);
    fn gtk_widget_set_hexpand(W, i32);
    fn gtk_widget_set_vexpand(W, i32);
    fn gtk_widget_grab_focus(W);
    fn gtk_box_new(i32, i32) -> W;
    fn gtk_box_pack_start(W, W, i32, i32, u32);
    fn gtk_grid_new() -> W;
    fn gtk_grid_attach(W, W, i32, i32, i32, i32);
    fn gtk_grid_set_row_homogeneous(W, i32);
    fn gtk_grid_set_column_homogeneous(W, i32);
    fn gtk_grid_set_row_spacing(W, u32);
    fn gtk_grid_set_column_spacing(W, u32);
    fn gtk_frame_new(S) -> W;
    fn gtk_frame_set_label(W, S);
    fn gtk_frame_get_label(W) -> S;
    fn gtk_label_new(S) -> W;
    fn gtk_label_set_text(W, S);
    fn gtk_label_get_text(W) -> S;
    fn gtk_label_set_line_wrap(W, i32);
    fn gtk_label_set_xalign(W, f32);
    fn gtk_button_new_with_label(S) -> W;
    fn gtk_check_button_new_with_label(S) -> W;
    fn gtk_radio_button_new_with_label_from_widget(W, S) -> W;
    fn gtk_button_set_label(W, S);
    fn gtk_button_get_label(W) -> S;
    fn gtk_button_clicked(W);
    fn gtk_toggle_button_set_active(W, i32);
    fn gtk_toggle_button_get_active(W) -> i32;
    fn gtk_entry_new() -> W;
    fn gtk_entry_set_text(W, S);
    fn gtk_entry_get_text(W) -> S;
    fn gtk_entry_set_visibility(W, i32);
    fn gtk_editable_get_position(W) -> i32;
    fn gtk_editable_set_position(W, i32);
    fn gtk_scrolled_window_new(W, W) -> W;
    fn gtk_scrolled_window_set_shadow_type(W, i32);
    fn gtk_viewport_new(W, W) -> W;
    fn gtk_viewport_set_shadow_type(W, i32);
    fn gtk_scrolled_window_set_policy(W, i32, i32);
    fn gtk_scrolled_window_set_propagate_natural_width(W, i32);
    fn gtk_scrolled_window_set_propagate_natural_height(W, i32);
    fn gtk_widget_get_preferred_size(W, *mut [i32; 2], *mut [i32; 2]);
    fn gtk_window_get_size(W, *mut i32, *mut i32);
    fn gdk_screen_width() -> i32;
    fn gdk_screen_height() -> i32;
    fn gtk_text_view_new() -> W;
    fn gtk_text_view_set_wrap_mode(W, i32);
    fn gtk_text_view_set_accepts_tab(W, i32);
    fn gtk_text_view_get_buffer(W) -> W;
    fn gtk_text_buffer_set_text(W, S, i32);
    fn gtk_text_buffer_get_start_iter(W, *mut Iter);
    fn gtk_text_buffer_get_insert(W) -> W;
    fn gtk_text_buffer_get_iter_at_mark(W, *mut Iter, W);
    fn gtk_text_buffer_get_iter_at_offset(W, *mut Iter, i32);
    fn gtk_text_iter_get_offset(*const Iter) -> i32;
    fn gtk_text_buffer_place_cursor(W, *const Iter);
    fn gtk_text_buffer_get_end_iter(W, *mut Iter);
    fn gtk_text_buffer_get_text(W, *const Iter, *const Iter, i32) -> *mut c_char;
    fn gtk_combo_box_text_new() -> W;
    fn gtk_combo_box_text_append_text(W, S);
    fn gtk_combo_box_text_remove_all(W);
    fn gtk_combo_box_set_active(W, i32);
    fn gtk_combo_box_get_active(W) -> i32;
    fn gtk_list_box_new() -> W;
    fn gtk_list_box_insert(W, W, i32);
    fn gtk_list_box_get_row_at_index(W, i32) -> W;
    fn gtk_list_box_get_selected_row(W) -> W;
    fn gtk_list_box_row_get_index(W) -> i32;
    fn gtk_list_box_select_row(W, W);
    fn gtk_scale_new_with_range(i32, f64, f64, f64) -> W;
    fn gtk_scale_set_draw_value(W, i32);
    fn gtk_range_set_range(W, f64, f64);
    fn gtk_range_set_value(W, f64);
    fn gtk_range_get_value(W) -> f64;
    fn gtk_progress_bar_new() -> W;
    fn gtk_progress_bar_set_fraction(W, f64);
    fn gtk_progress_bar_get_fraction(W) -> f64;
    fn gtk_separator_new(i32) -> W;
    fn gtk_gl_area_new() -> W;
    fn gtk_gl_area_set_required_version(W, i32, i32);
    fn gtk_gl_area_set_has_depth_buffer(W, i32);
    fn gtk_gl_area_make_current(W);
    fn gtk_gl_area_attach_buffers(W);
    fn gtk_gl_area_get_error(W) -> *const Failed;
    fn gtk_gl_area_queue_render(W);
    fn gtk_widget_set_can_focus(W, i32);
    fn gtk_widget_add_events(W, i32);
    fn gtk_widget_get_scale_factor(W) -> i32;
    fn gtk_widget_translate_coordinates(W, W, i32, i32, *mut i32, *mut i32) -> i32;
    fn gtk_widget_event(W, *mut Signal) -> i32;
    fn gdk_event_new(i32) -> *mut Signal;
    fn gdk_event_free(*mut Signal);
    fn g_object_ref(W) -> W;
    fn gtk_message_dialog_new(W, i32, i32, i32, S) -> W;
    fn gtk_message_dialog_set_markup(W, S);
    fn gtk_dialog_run(W) -> i32;
    fn gtk_widget_get_window(W) -> W;
    fn gtk_widget_get_allocated_width(W) -> i32;
    fn gtk_widget_get_allocated_height(W) -> i32;
    fn gdk_pixbuf_get_from_window(W, i32, i32, i32, i32) -> W;
    fn gdk_pixbuf_get_n_channels(W) -> i32;
    fn gdk_pixbuf_get_rowstride(W) -> i32;
    fn gdk_pixbuf_get_width(W) -> i32;
    fn gdk_pixbuf_get_height(W) -> i32;
    fn gdk_pixbuf_get_pixels(W) -> *const u8;
    fn g_object_unref(W);
    fn g_markup_escape_text(S, isize) -> *mut c_char;
    fn g_signal_connect_data(W, S, *const c_void, usize, *const c_void, i32) -> usize;
    fn g_signal_emit_by_name(W, S);
    fn g_idle_add(unsafe extern "C" fn(usize) -> i32, usize) -> u32;
    fn g_timeout_add(u32, unsafe extern "C" fn(usize) -> i32, usize) -> u32;
    fn g_source_remove(u32) -> i32;
    fn g_free(W);
});

static API: OnceLock<Gtk> = OnceLock::new();
fn gtk() -> &'static Gtk { API.get().expect("loaded before the window") }

thread_local! { static UI: RefCell<Option<Ui>> = const { RefCell::new(None) }; }

struct Ui {
    program: Box<dyn Program>,
    view: View,
    window: W,
    /// False in a replay, whose events all come from the file.
    live: bool,
    /// The part of the window that scrolls, what it shows, and everything in it.
    frame: W,
    port: W,
    content: W,
    /// One per node; null for a node that only places others.
    controls: Vec<W>,
    timers: Vec<u32>,
    events: VecDeque<(String, String)>,
    gl: Option<Gl>,
    /// By id. Every canvas widget has a context of its own, which holds these.
    canvases: std::collections::BTreeMap<String, Canvas>,
}

fn c(text: &str) -> CString { CString::new(text).expect("views hold no zero character") }

fn read(text: S) -> String {
    if text.is_null() { return String::new(); }
    // SAFETY: GTK returns zero-terminated UTF-8 that lives until the next change.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

/// What the control shows now, spelled like the value of its event.
fn value_of(n: &Node, control: W) -> String {
    let g = gtk();
    // SAFETY: `control` is a live widget of the kind of `n`.
    unsafe {
        match n.kind {
            Kind::Input | Kind::Secret => read((g.gtk_entry_get_text)(control)),
            Kind::Area => {
                let buffer = (g.gtk_text_view_get_buffer)(control);
                let (mut start, mut end) = ([0; 16], [0; 16]);
                (g.gtk_text_buffer_get_start_iter)(buffer, &mut start);
                (g.gtk_text_buffer_get_end_iter)(buffer, &mut end);
                let text = (g.gtk_text_buffer_get_text)(buffer, &start, &end, 1);
                let copy = read(text);
                (g.g_free)(text.cast());
                copy
            }
            Kind::Check | Kind::Radio => (g.gtk_toggle_button_get_active)(control).to_string(),
            Kind::Select => (g.gtk_combo_box_get_active)(control).to_string(),
            Kind::List => {
                let row = (g.gtk_list_box_get_selected_row)(control);
                if row.is_null() { "-1".into() } else { (g.gtk_list_box_row_get_index)(row).to_string() }
            }
            Kind::Slider => ((g.gtk_range_get_value)(control).round() as i64).to_string(),
            Kind::Progress => (((g.gtk_progress_bar_get_fraction)(control) * 100.0).round() as i64).to_string(),
            _ => String::new(),
        }
    }
}

/// Where the caret is, for the kinds that are typed in.
fn caret(kind: Kind, control: W) -> Option<i32> {
    let g = gtk();
    // SAFETY: `control` is a live widget of this kind; the iterator lives through the calls.
    unsafe {
        match kind {
            Kind::Input | Kind::Secret => Some((g.gtk_editable_get_position)(control)),
            Kind::Area => {
                let (buffer, mut at) = ((g.gtk_text_view_get_buffer)(control), [0; 16]);
                (g.gtk_text_buffer_get_iter_at_mark)(buffer, &mut at, (g.gtk_text_buffer_get_insert)(buffer));
                Some((g.gtk_text_iter_get_offset)(&at))
            }
            _ => None,
        }
    }
}

/// Puts the caret back; behind the end of the text means at its end.
fn set_caret(kind: Kind, control: W, to: i32) {
    let g = gtk();
    // SAFETY: as in `caret`.
    unsafe {
        match kind {
            Kind::Input | Kind::Secret => (g.gtk_editable_set_position)(control, to),
            Kind::Area => {
                let (buffer, mut at) = ((g.gtk_text_view_get_buffer)(control), [0; 16]);
                (g.gtk_text_buffer_get_iter_at_offset)(buffer, &mut at, to);
                (g.gtk_text_buffer_place_cursor)(buffer, &at);
            }
            _ => {}
        }
    }
}

fn connect(control: W, signal: &str, callback: *const c_void, at: usize) {
    // SAFETY: the callbacks below have the signature of their signal and live forever.
    unsafe { (gtk().g_signal_connect_data)(control, c(signal).as_ptr(), callback, at, null(), 0) };
}

impl Ui {
    /// Makes the widget of node `at` with everything inside it, and returns the
    /// widget to place, which for an area or list is the frame that scrolls it.
    fn create(&mut self, at: usize) -> W {
        let g = gtk();
        let n = self.view.nodes[at].clone();
        let text = c(&n.text);
        let changed = changed as *const c_void;
        // SAFETY: every widget goes to the functions of its own kind.
        unsafe {
            let mut outer = null_mut();
            let control = match n.kind {
                Kind::Col | Kind::Row => {
                    let down = n.kind == Kind::Col;
                    outer = (g.gtk_box_new)(i32::from(down), 8);
                    self.fill(at, outer, down);
                    null_mut()
                }
                Kind::Grid => {
                    outer = (g.gtk_grid_new)();
                    (g.gtk_grid_set_row_homogeneous)(outer, 1);
                    (g.gtk_grid_set_column_homogeneous)(outer, 1);
                    (g.gtk_grid_set_row_spacing)(outer, 8);
                    (g.gtk_grid_set_column_spacing)(outer, 8);
                    for (i, child) in self.view.inside(at).into_iter().enumerate() {
                        let widget = self.create(child);
                        (g.gtk_widget_set_hexpand)(widget, 1);
                        (g.gtk_widget_set_vexpand)(widget, 1);
                        (g.gtk_grid_attach)(outer, widget, i as i32 % n.n as i32, i as i32 / n.n as i32, 1, 1);
                    }
                    null_mut()
                }
                Kind::Gap => { outer = (g.gtk_box_new)(1, 0); null_mut() }
                Kind::Frame => {
                    let (frame, column) = ((g.gtk_frame_new)(text.as_ptr()), (g.gtk_box_new)(1, 8));
                    (g.gtk_container_set_border_width)(column, 12);
                    (g.gtk_container_add)(frame, column);
                    self.fill(at, column, true);
                    frame
                }
                Kind::Label => {
                    let label = (g.gtk_label_new)(text.as_ptr());
                    (g.gtk_label_set_line_wrap)(label, 1);
                    (g.gtk_label_set_xalign)(label, 0.0);
                    label
                }
                Kind::Button => {
                    let button = (g.gtk_button_new_with_label)(text.as_ptr());
                    connect(button, "clicked", changed, at);
                    button
                }
                Kind::Check => {
                    let check = (g.gtk_check_button_new_with_label)(text.as_ptr());
                    connect(check, "toggled", changed, at);
                    check
                }
                Kind::Radio => {
                    // The radios of one container share a group. GTK wants one of
                    // them on; an unseen first member stands for none.
                    let holder = (0..at).rev().find(|h| self.view.nodes[*h].end > at).unwrap_or(0);
                    let before = self.view.inside(holder).into_iter().take_while(|c| *c < at)
                        .find(|c| self.view.nodes[*c].kind == Kind::Radio).map(|c| self.controls[c]);
                    let group = before.unwrap_or_else(|| (g.gtk_radio_button_new_with_label_from_widget)(null_mut(), text.as_ptr()));
                    let radio = (g.gtk_radio_button_new_with_label_from_widget)(group, text.as_ptr());
                    // Unlike "toggled", also when the radio is on already, as on Windows.
                    connect(radio, "clicked", changed, at);
                    radio
                }
                Kind::Input | Kind::Secret => {
                    let entry = (g.gtk_entry_new)();
                    (g.gtk_entry_set_visibility)(entry, i32::from(n.kind == Kind::Input));
                    connect(entry, "changed", changed, at);
                    connect(entry, "activate", entered as *const c_void, at);
                    entry
                }
                Kind::Area | Kind::List => {
                    outer = (g.gtk_scrolled_window_new)(null_mut(), null_mut());
                    (g.gtk_scrolled_window_set_shadow_type)(outer, 1);
                    let inner = if n.kind == Kind::Area {
                        let area = (g.gtk_text_view_new)();
                        (g.gtk_text_view_set_wrap_mode)(area, 3);
                        (g.gtk_text_view_set_accepts_tab)(area, 0);
                        connect((g.gtk_text_view_get_buffer)(area), "changed", changed, at);
                        area
                    } else {
                        let list = (g.gtk_list_box_new)();
                        connect(list, "row-selected", selected as *const c_void, at);
                        list
                    };
                    (g.gtk_container_add)(outer, inner);
                    inner
                }
                Kind::Select => {
                    let select = (g.gtk_combo_box_text_new)();
                    connect(select, "changed", changed, at);
                    select
                }
                Kind::Slider => {
                    let slider = (g.gtk_scale_new_with_range)(0, n.low as f64, n.high as f64, 1.0);
                    (g.gtk_scale_set_draw_value)(slider, 0);
                    connect(slider, "value-changed", changed, at);
                    slider
                }
                Kind::Progress => (g.gtk_progress_bar_new)(),
                Kind::Line => (g.gtk_separator_new)(0),
                Kind::Canvas => {
                    let area = (g.gtk_gl_area_new)();
                    (g.gtk_gl_area_set_required_version)(area, 3, 3);
                    (g.gtk_gl_area_set_has_depth_buffer)(area, 1);
                    (g.gtk_widget_set_can_focus)(area, 1);
                    (g.gtk_widget_add_events)(area, 0xf04); // motion, buttons, keys
                    connect(area, "render", render as *const c_void, at);
                    for signal in ["button-press-event", "button-release-event", "motion-notify-event", "key-press-event", "key-release-event"] {
                        connect(area, signal, touched as *const c_void, at);
                    }
                    area
                }
            };
            if outer.is_null() { outer = control; }
            let natural = |asked: i32, kind: i32| if asked > 0 { asked } else if kind > 0 { kind } else { -1 };
            let (w, h) = match n.kind { Kind::Area => (240, 96), Kind::List => (160, 120), Kind::Slider => (160, 0), Kind::Canvas => (320, 240), _ => (0, 0) };
            (g.gtk_widget_set_size_request)(outer, natural(n.size.0, w), natural(n.size.1, h));
            self.controls[at] = control;
            outer
        }
    }

    fn fill(&mut self, at: usize, holder: W, down: bool) {
        let g = gtk();
        let growing = self.view.growing(at, down);
        for child in self.view.inside(at) {
            let n = self.view.nodes[child].clone();
            let widget = self.create(child);
            // SAFETY: both are live widgets; `holder` is a GtkBox.
            unsafe {
                if down && n.size.0 > 0 { (g.gtk_widget_set_halign)(widget, 1); }
                let fills = n.size.1 == 0 && (n.kind.holds() || matches!(n.kind, Kind::Area | Kind::List | Kind::Canvas));
                if !down && !fills { (g.gtk_widget_set_valign)(widget, 3); }
                (g.gtk_box_pack_start)(holder, widget, i32::from(growing.contains(&child)), 1, 0);
            }
        }
    }

    /// Brings one control to the state of its node; `old` is what it had.
    fn sync(&self, at: usize, old: Option<&Node>) {
        let (n, control, g) = (&self.view.nodes[at], self.controls[at], gtk());
        if control.is_null() { return; }
        // SAFETY: `control` is a live widget of the kind of `n`.
        unsafe {
            if old.is_some_and(|old| old.text != n.text) {
                let text = c(&n.text);
                match n.kind {
                    Kind::Label => (g.gtk_label_set_text)(control, text.as_ptr()),
                    Kind::Button | Kind::Check | Kind::Radio => (g.gtk_button_set_label)(control, text.as_ptr()),
                    Kind::Frame => (g.gtk_frame_set_label)(control, text.as_ptr()),
                    _ => {}
                }
            }
            if old.is_none_or(|old| old.items != n.items) {
                match n.kind {
                    Kind::Select => {
                        (g.gtk_combo_box_text_remove_all)(control);
                        for item in &n.items { (g.gtk_combo_box_text_append_text)(control, c(item).as_ptr()); }
                    }
                    Kind::List => {
                        loop {
                            let row = (g.gtk_list_box_get_row_at_index)(control, 0);
                            if row.is_null() { break; }
                            (g.gtk_widget_destroy)(row);
                        }
                        for item in &n.items {
                            let label = (g.gtk_label_new)(c(item).as_ptr());
                            (g.gtk_label_set_xalign)(label, 0.0);
                            (g.gtk_list_box_insert)(control, label, -1);
                        }
                        (g.gtk_widget_show_all)(control);
                    }
                    _ => {}
                }
            }
            if n.kind == Kind::Canvas && old.is_some_and(|old| old.drawing != n.drawing) { (g.gtk_gl_area_queue_render)(control); }
            if n.kind == Kind::Slider && old.is_some_and(|old| (old.low, old.high) != (n.low, n.high)) {
                (g.gtk_range_set_range)(control, n.low as f64, n.high as f64);
            }
            if value_of(n, control) != wanted(n) {
                match n.kind {
                    Kind::Input | Kind::Secret | Kind::Area => {
                        let (to, text) = (caret(n.kind, control), c(&n.text));
                        if n.kind == Kind::Area { (g.gtk_text_buffer_set_text)((g.gtk_text_view_get_buffer)(control), text.as_ptr(), -1); }
                        else { (g.gtk_entry_set_text)(control, text.as_ptr()); }
                        if let Some(to) = to { set_caret(n.kind, control, to); }
                    }
                    Kind::Check | Kind::Radio => (g.gtk_toggle_button_set_active)(control, n.n as i32),
                    Kind::Select => (g.gtk_combo_box_set_active)(control, n.n as i32),
                    Kind::List => {
                        let row = if n.n < 0 { null_mut() } else { (g.gtk_list_box_get_row_at_index)(control, n.n as i32) };
                        (g.gtk_list_box_select_row)(control, row);
                    }
                    Kind::Slider => (g.gtk_range_set_value)(control, n.n as f64),
                    Kind::Progress => (g.gtk_progress_bar_set_fraction)(control, n.n as f64 / 100.0),
                    _ => {}
                }
            }
            if ((g.gtk_widget_get_sensitive)(control) == 0) != n.off { (g.gtk_widget_set_sensitive)(control, i32::from(!n.off)); }
        }
    }

    /// Shows `view`: changes widgets in place, or makes new ones when the widgets
    /// themselves differ, and keeps the focus on the same id.
    fn show(&mut self, view: View, first: bool) {
        let g = gtk();
        let old = std::mem::replace(&mut self.view, view);
        // SAFETY: plain calls on live widgets of ours.
        unsafe {
            if first || old.title != self.view.title { (g.gtk_window_set_title)(self.window, c(&self.view.title).as_ptr()); }
            if !first && old.same_shape(&self.view) {
                for at in 0..self.controls.len() { self.sync(at, Some(&old.nodes[at])); }
            } else {
                let focus = (g.gtk_window_get_focus)(self.window);
                let focused = self.controls.iter().position(|c| !c.is_null() && *c == focus);
                let to = focused.and_then(|at| caret(old.nodes[at].kind, focus));
                if !self.content.is_null() { (g.gtk_widget_destroy)(self.content); }
                self.canvases.clear();
                self.controls = vec![null_mut(); self.view.nodes.len()];
                self.content = self.create(0);
                for at in 0..self.controls.len() { self.sync(at, None); }
                (g.gtk_container_add)(self.port, self.content);
                (g.gtk_widget_show_all)(self.frame);
                if let Some(at) = focused.and_then(|at| self.view.find(&old.nodes[at].id)) {
                    (g.gtk_widget_grab_focus)(self.controls[at]);
                    if let Some(to) = to { set_caret(self.view.nodes[at].kind, self.controls[at], to); }
                }
            }
            if self.live && (first || old.timers != self.view.timers) {
                for timer in std::mem::take(&mut self.timers) { (g.g_source_remove)(timer); }
                self.timers = self.view.timers.iter().enumerate().map(|(i, (_, ms))| (g.g_timeout_add)(*ms, ticked, i)).collect();
            }
            if first || old.size != self.view.size || old.nodes != self.view.nodes { self.fit(first || old.size != self.view.size); }
            if self.view.quit { (g.g_idle_add)(close, 0); }
        }
    }

    /// Gives the window the asked size. A size of 0 fits the content: the window
    /// grows with it, as far as the screen allows, and never shrinks by itself.
    fn fit(&self, new: bool) {
        let g = gtk();
        let (mut low, mut natural, mut width, mut height) = ([0; 2], [0; 2], 0, 0);
        // SAFETY: the results live through the calls.
        unsafe {
            (g.gtk_widget_get_preferred_size)(self.frame, &mut low, &mut natural);
            (g.gtk_window_get_size)(self.window, &mut width, &mut height);
            let side = |asked: i32, now: i32, content: i32, screen: i32| match asked {
                0 => (content + 24).min(screen).max(if new { 1 } else { now }),
                _ if new => asked,
                _ => now,
            };
            let size = (side(self.view.size.0, width, natural[0], (g.gdk_screen_width)() - 40), side(self.view.size.1, height, natural[1], (g.gdk_screen_height)() - 80));
            if new || size != (width, height) { (g.gtk_window_resize)(self.window, size.0, size.1); }
        }
    }

    /// Draws one canvas, and returns its pixels if they are asked for.
    fn paint(&mut self, at: usize, shoot: bool) -> Result<Option<Picture>, String> {
        let (n, control, g) = (&self.view.nodes[at], self.controls[at], gtk());
        // SAFETY: `control` is a realized GtkGLArea; all OpenGL calls follow a
        // successful make_current and draw into its buffers.
        unsafe {
            (g.gtk_gl_area_make_current)(control);
            let error = (g.gtk_gl_area_get_error)(control);
            if !error.is_null() { return Err(format!("a canvas needs a graphics driver with OpenGL 3.3: {}", read((*error).message))); }
            (g.gtk_gl_area_attach_buffers)(control);
            if self.gl.is_none() {
                self.gl = Some(Gl::load(&["libOpenGL.so.0", "libGL.so.1", "/System/Library/Frameworks/OpenGL.framework/OpenGL"])?);
            }
            let gl = self.gl.as_ref().expect("just loaded");
            let (width, height) = ((g.gtk_widget_get_allocated_width)(control), (g.gtk_widget_get_allocated_height)(control));
            let scale = (g.gtk_widget_get_scale_factor)(control);
            let pixels = (width * scale, height * scale);
            let canvas = self.canvases.entry(n.id.clone()).or_default();
            gl.draw(canvas, &n.drawing, pixels, (width as f32, height as f32)).map_err(|e| format!("canvas `{}`: {e}", n.id))?;
            Ok(shoot.then(|| gl.picture(pixels)))
        }
    }

    /// Hands all waiting events to the program, then shows its new view.
    fn deliver(&mut self) {
        if self.events.is_empty() { return; }
        while let Some((id, value)) = self.events.pop_front() { self.program.event(id, value); }
        let view = shown(&*self.program);
        self.show(view, false);
    }

    fn queue(&mut self, id: String, value: String) {
        self.events.push_back((id, value));
        // SAFETY: `waiting` has the asked signature.
        unsafe { (gtk().g_idle_add)(waiting, 0) };
    }
}

/// Runs `f` on the window, unless the program itself is changing it: then `UI`
/// is borrowed and the signals that this causes are left out.
fn quietly(f: impl FnOnce(&mut Ui)) {
    UI.with(|ui| if let Ok(mut ui) = ui.try_borrow_mut() && let Some(ui) = ui.as_mut() { f(ui) });
}

/// A widget reports a change: queue the event. All queued events run before
/// widgets are written, so that fast typing is never set back.
unsafe extern "C" fn changed(_: W, at: usize) {
    quietly(|ui| {
        let n = &ui.view.nodes[at];
        let value = value_of(n, ui.controls[at]);
        let value = match (n.kind, value.as_str()) {
            // A radio that turns off belongs to one that turns on.
            (Kind::Radio, "0") | (Kind::Select | Kind::List, "-1") => return,
            (Kind::Radio, _) => String::new(),
            _ => value,
        };
        ui.report(at, value);
    });
}
unsafe extern "C" fn selected(list: W, _: W, at: usize) {
    // SAFETY: only passes its arguments on.
    unsafe { changed(list, at) }
}
unsafe extern "C" fn render(_: W, _: W, at: usize) -> i32 {
    quietly(|ui| if let Err(message) = ui.paint(at, false) { fail(&message); });
    1
}
/// Mouse and keys of a canvas. The result says whether GTK is done with them.
unsafe extern "C" fn touched(area: W, signal: *const Signal, at: usize) -> i32 {
    // SAFETY: GTK passes an event of the kinds that were connected.
    let (kind, x, y) = unsafe { ((*signal).kind, (*signal).x, (*signal).y) };
    let word = match kind { 3 => "move", 4 => "down", 7 => "up", 8 => "key", 9 => "keyup", _ => return 1 };
    let value = if kind >= 8 {
        let code = (x.to_bits() >> 32) as u32;
        let name = match u8::try_from(code) {
            Ok(c) if c.is_ascii_alphanumeric() => (c.to_ascii_lowercase() as char).to_string(),
            _ => match KEYS.iter().find(|k| k.2 == code) { Some(k) => k.0.to_owned(), None => return 0 },
        };
        format!("{word} {name}")
    } else {
        // SAFETY: plain call on the canvas itself.
        if kind == 4 { unsafe { (gtk().gtk_widget_grab_focus)(area) }; }
        format!("{word} {} {}", x.floor() as i64, y.floor() as i64)
    };
    quietly(|ui| ui.report(at, value));
    1
}
unsafe extern "C" fn entered(_: W, at: usize) {
    quietly(|ui| {
        let n = &ui.view.nodes[at];
        ui.queue(format!("{}.enter", n.id), value_of(n, ui.controls[at]));
    });
}
unsafe extern "C" fn waiting(_: usize) -> i32 { quietly(Ui::deliver); 0 }
unsafe extern "C" fn ticked(timer: usize) -> i32 {
    quietly(|ui| {
        let id = ui.view.timers[timer].0.clone();
        ui.queue(id, String::new());
    });
    1
}
unsafe extern "C" fn close(_: usize) -> i32 {
    let window = UI.with(|ui| ui.borrow().as_ref().map(|ui| ui.window));
    // SAFETY: the window is alive until this runs, once per `quit`.
    if let Some(window) = window { unsafe { (gtk().gtk_widget_destroy)(window) }; }
    0
}
unsafe extern "C" fn closed(_: W, _: usize) {
    // SAFETY: plain call; a replay does not run the main loop.
    unsafe { if std::env::var_os("SPL_GUI").is_none() { (gtk().gtk_main_quit)() } };
}

pub fn attach_console() {}

pub fn alert(message: &str) {
    let Some(g) = API.get() else { return };
    if std::env::var_os("SPL_GUI").is_some() { return; }
    // SAFETY: the strings outlive the calls. No format, so no further arguments.
    unsafe {
        let dialog = (g.gtk_message_dialog_new)(null_mut(), 1, 3, 2, null());
        let text = (g.g_markup_escape_text)(c(&message.replace('\0', " ")).as_ptr(), -1);
        (g.gtk_message_dialog_set_markup)(dialog, text);
        (g.g_free)(text.cast());
        (g.gtk_dialog_run)(dialog);
    }
}

fn open_window(program: Box<dyn Program>, live: bool) -> Result<(), String> {
    let loaded = Gtk::load(&["libgtk-3.so.0", "libgtk-3.0.dylib", "/opt/homebrew/lib/libgtk-3.0.dylib"])
        .map_err(|message| format!("{message}: a window needs GTK 3"))?;
    let _ = API.set(loaded);
    let g = gtk();
    // SAFETY: GTK starts once, on this thread, before any other call.
    unsafe {
        if (g.gtk_init_check)(null_mut(), null_mut()) == 0 { return Err("no display to open a window on".into()); }
        let window = (g.gtk_window_new)(0);
        (g.gtk_container_set_border_width)(window, 12);
        connect(window, "destroy", closed as *const c_void, 0);
        let frame = (g.gtk_scrolled_window_new)(null_mut(), null_mut());
        (g.gtk_scrolled_window_set_policy)(frame, 1, 1); // bars only when needed
        (g.gtk_scrolled_window_set_propagate_natural_width)(frame, 1);
        (g.gtk_scrolled_window_set_propagate_natural_height)(frame, 1);
        let port = (g.gtk_viewport_new)(null_mut(), null_mut());
        (g.gtk_viewport_set_shadow_type)(port, 0);
        (g.gtk_container_add)(frame, port);
        (g.gtk_container_add)(window, frame);
        let view = shown(&*program);
        let mut ui = Ui { program, view: view.clone(), window, live, frame, port, content: null_mut(), controls: Vec::new(), timers: Vec::new(), events: VecDeque::new(), gl: None, canvases: Default::default() };
        ui.show(view, true);
        UI.with(|slot| *slot.borrow_mut() = Some(ui));
        (g.gtk_widget_show_all)(window);
    }
    Ok(())
}

fn pump() {
    // SAFETY: plain calls after `gtk_init_check`.
    unsafe { while (gtk().gtk_events_pending)() != 0 { (gtk().gtk_main_iteration_do)(0); } }
}

/// Does what the user would do to cause `e`, on the widget itself.
fn act(e: &Event) {
    let Some(at) = e.at else { return with(|ui| ui.queue(e.id.clone(), String::new())) };
    let (n, control, g) = with(|ui| (ui.view.nodes[at].clone(), ui.controls[at], gtk()));
    let index = e.value.parse::<i32>().unwrap_or(0);
    if !e.enter && !matches!(n.kind, Kind::Button | Kind::Radio) && e.value == value_of(&n, control) {
        return with(|ui| ui.queue(e.id.clone(), e.value.clone()));
    }
    let text = c(&e.value);
    // SAFETY: `control` is a live widget of the kind of `n`; `UI` is not borrowed.
    unsafe {
        match n.kind {
            _ if e.enter => (g.g_signal_emit_by_name)(control, c("activate").as_ptr()),
            Kind::Button | Kind::Check | Kind::Radio => (g.gtk_button_clicked)(control),
            Kind::Input | Kind::Secret => (g.gtk_entry_set_text)(control, text.as_ptr()),
            Kind::Area => (g.gtk_text_buffer_set_text)((g.gtk_text_view_get_buffer)(control), text.as_ptr(), -1),
            Kind::Select => (g.gtk_combo_box_set_active)(control, index),
            Kind::List => (g.gtk_list_box_select_row)(control, (g.gtk_list_box_get_row_at_index)(control, index)),
            Kind::Slider => (g.gtk_range_set_value)(control, f64::from(index)),
            Kind::Canvas => {
                let words = e.value.split(' ').collect::<Vec<_>>();
                let kind = match words[0] { "move" => 3, "down" => 4, "up" => 7, "key" => 8, _ => 9 };
                let signal = (g.gdk_event_new)(kind);
                (*signal).window = (g.g_object_ref)((g.gtk_widget_get_window)(control));
                if words.len() == 2 {
                    let code = KEYS.iter().find(|k| k.0 == words[1]).map_or_else(|| u32::from(words[1].as_bytes()[0]), |k| k.2);
                    (*signal).x = f64::from_bits(u64::from(code) << 32);
                } else {
                    let place = |word: &str| f64::from(word.parse::<i32>().unwrap_or(0));
                    ((*signal).x, (*signal).y) = (place(words[1]), place(words[2]));
                }
                (g.gtk_widget_event)(control, signal);
                (g.gdk_event_free)(signal);
            }
            _ => {}
        }
    }
}

fn picture(ui: &mut Ui) -> Result<Picture, String> {
    let g = gtk();
    // SAFETY: a pixbuf holds `height` rows, `stride` bytes apart, of `width` pixels.
    unsafe {
        let window = (g.gtk_widget_get_window)(ui.window);
        let (width, height) = ((g.gtk_widget_get_allocated_width)(ui.window), (g.gtk_widget_get_allocated_height)(ui.window));
        let image = (g.gdk_pixbuf_get_from_window)(window, 0, 0, width, height);
        if image.is_null() { return Err("GTK cannot picture the window".into()); }
        let (width, height) = ((g.gdk_pixbuf_get_width)(image) as usize, (g.gdk_pixbuf_get_height)(image) as usize);
        let (stride, bytes) = ((g.gdk_pixbuf_get_rowstride)(image) as usize, (g.gdk_pixbuf_get_n_channels)(image) as usize);
        let pixels = (g.gdk_pixbuf_get_pixels)(image);
        let rgb = (0..height).flat_map(|y| (0..width).flat_map(move |x| (0..3).map(move |i| *pixels.add(y * stride + x * bytes + i)))).collect();
        (g.g_object_unref)(image);
        let mut whole = (width, height, rgb);
        for at in (0..ui.controls.len()).filter(|at| ui.view.nodes[*at].kind == Kind::Canvas).collect::<Vec<_>>() {
            let (mut x, mut y, scale) = (0, 0, (g.gtk_widget_get_scale_factor)(ui.window));
            (g.gtk_widget_translate_coordinates)(ui.controls[at], ui.window, 0, 0, &mut x, &mut y);
            if let Some(part) = ui.paint(at, true)? { paste(&mut whole, &part, x * scale, y * scale); }
        }
        Ok(whole)
    }
}

/// Compares every control with the view it should show.
fn compare(ui: &mut Ui) -> Result<(), String> {
    for at in 0..ui.controls.len() {
        if ui.view.nodes[at].kind == Kind::Canvas { ui.paint(at, false)?; }
    }
    let g = gtk();
    for (n, control) in ui.view.nodes.iter().zip(&ui.controls).filter(|(_, c)| !c.is_null()) {
        // SAFETY: `control` is a live widget of the kind of `n`.
        let (found, off) = unsafe {
            (match n.kind {
                Kind::Label => read((g.gtk_label_get_text)(*control)),
                Kind::Button | Kind::Check | Kind::Radio => read((g.gtk_button_get_label)(*control)),
                Kind::Frame => read((g.gtk_frame_get_label)(*control)),
                _ => value_of(n, *control),
            }, (g.gtk_widget_get_sensitive)(*control) == 0)
        };
        let state = value_of(n, *control);
        let text = matches!(n.kind, Kind::Label | Kind::Button | Kind::Check | Kind::Radio | Kind::Frame);
        if found != (if text { n.text.clone() } else { wanted(n) }) || state != wanted(n) || off != n.off {
            return Err(format!("{:?} `{}` shows `{found}` `{state}`, not `{}` `{}`", n.kind, n.id, n.text, wanted(n)));
        }
    }
    Ok(())
}

pub fn run(program: Box<dyn Program>, script: Option<&str>) -> Result<String, String> {
    open_window(program, script.is_none())?;
    let Some(script) = script else {
        // SAFETY: plain call; returns once the window is closed.
        unsafe { (gtk().gtk_main)() };
        return Ok(String::new());
    };
    replay(script, pump, act, compare)
}
