
// Shared by both systems; `Ui` and its `queue` are theirs.
impl Ui {
    /// Queues the event of a control. While one text or slider keeps changing,
    /// only its last value counts.
    fn report(&mut self, at: usize, value: String) {
        let n = &self.view.nodes[at];
        if matches!(n.kind, Kind::Input | Kind::Secret | Kind::Area | Kind::Slider)
            && let Some(last) = self.events.back_mut() && last.0 == n.id
        {
            last.1 = value;
            return;
        }
        if value.starts_with("move ") && let Some(last) = self.events.back_mut() && last.0 == n.id && last.1.starts_with("move ")
        {
            last.1 = value;
            return;
        }
        self.queue(n.id.clone(), value);
    }
}

fn with<T>(f: impl FnOnce(&mut Ui) -> T) -> T {
    UI.with(|ui| f(ui.borrow_mut().as_mut().expect("window is open")))
}

/// Replays an event file on a real window: every event is done to the control,
/// which has to report it, and every control has to show what the view asks for.
fn replay(script: &str, pump: impl Fn(), act: impl Fn(&Event), compare: impl Fn(&mut Ui) -> Result<(), String>) -> Result<String, String> {
    pump();
    with(|ui| compare(ui))?;
    for (line, text) in events(script) {
        let failed = |message| format!("event line {line}: {message}");
        let e = with(|ui| if ui.view.quit { Err("the window is closed".into()) } else { event(&ui.view, text) }).map_err(failed)?;
        act(&e);
        let queued = with(|ui| ui.events.iter().cloned().collect::<Vec<_>>());
        if queued != [(e.id.clone(), e.value.clone())] { return Err(failed(format!("the control sent {queued:?}"))); }
        with(Ui::deliver);
        if with(|ui| ui.view.quit) { continue; }
        pump();
        with(|ui| compare(ui)).map_err(failed)?;
    }
    if let Some(name) = std::env::var_os("SPL_GUI_SHOT") {
        // Controls of today fade and slide to their new state.
        for _ in 0..60 {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let name = name.into_string().map_err(|_| "the picture needs a plain name")?;
        save_picture(&name, &with(|ui| picture(ui))?)?;
    }
    Ok(with(|ui| ui.program.view()))
}
