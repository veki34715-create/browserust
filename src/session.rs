//! Normal exits ask before saving a group of addresses. Web content, forms
//! and private tabs never enter the recovery record.
use super::*;

#[derive(Default)]
pub struct Exit {
    pub asking: bool,
    pub done: bool,
    error: bool,
}

impl Browser {
    pub fn ask_exit(&mut self) {
        if self.exit.done || self.exit.asking {
            return;
        }
        self.panel(Panel::Web);
        self.vault = Default::default();
        self.second_view = None;
        self.find = None;
        self.exit.asking = true;
    }

    fn restorable(&self) -> impl Iterator<Item = &Tab> {
        self.tabs
            .iter()
            .filter(|t| !t.private && !t.pinned && !t.url.is_empty())
    }

    fn decide_exit(&mut self, keep: bool) -> bool {
        self.finish_write();
        self.snapshot_profile();
        if keep || self.restorable().next().is_some() {
            self.data.previous.clear();
        }
        self.data.session.clear();
        if keep {
            let urls: Vec<_> = self.restorable().map(|t| t.url.clone()).collect();
            if self.data.restore {
                self.data.session = urls;
            } else {
                let selected = self
                    .restorable()
                    .position(|t| t.id == self.tabs[self.active].id)
                    .unwrap_or(0);
                self.data.previous_index = selected;
                self.data.previous = urls;
            }
        }
        // Never report a successful save if the profile could not be written.
        if self
            .path
            .as_ref()
            .is_none_or(|p| self.data.save(p).is_err())
            && (keep || !self.exit.error)
        {
            self.exit.error = true;
            return false;
        }
        self.exit.done = true;
        self.dirty = false;
        true
    }

    pub fn exit_screen(&mut self, c: &Context) {
        let t = self.theme();
        let mut keep = false;
        let mut discard = false;
        let mut cancel = c.input(|i| i.key_pressed(Key::Escape));
        let n = self.restorable().count();
        CentralPanel::default()
            .frame(Frame::new().fill(t.top))
            .show(c, |ui| {
                let whole = ui.max_rect();
                self.wallpaper(ui, whole);
                ui.painter()
                    .rect_filled(whole, 0., Color32::from_black_alpha(144));
                let card = center(
                    whole.center(),
                    458.,
                    if self.exit.error { 318. } else { 288. },
                );
                ui.painter().rect_filled(card, 21., t.bar);
                ui.painter()
                    .rect_stroke(card, 21., Stroke::new(1_f32, t.line), StrokeKind::Inside);
                let mut u = ui.new_child(
                    UiBuilder::new()
                        .max_rect(card.shrink(24.))
                        .id_salt("quit-dialog"),
                );
                let ui = &mut u;
                ui.horizontal(|ui| {
                    ui.image((self.logo.id(), vec2(30., 30.)));
                    ui.label(RichText::new("Browserust").font(bold(15.)).color(t.fg));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(28., 28.), Sense::hover());
                        cancel |= self.art.button(ui, r, "x", "Cancel", 18., t.dim).clicked();
                    });
                });
                ui.add_space(13.);
                let heading = match n {
                    0 => "Close Browserust?".to_string(),
                    1 => "Keep this tab for next time?".to_string(),
                    _ => format!("Keep {n} tabs for next time?"),
                };
                ui.label(RichText::new(heading).font(bold(21.)).color(t.fg));
                ui.add_space(4.);
                let message = if n == 0 && !self.data.previous.is_empty() {
                    "Your previous session will still be available."
                } else if n == 0 {
                    "There are no regular pages to save."
                } else if self.data.restore {
                    "Saved tabs will reopen automatically on your next launch."
                } else {
                    "You can bring back these pages when you return."
                };
                panels::hint(ui, message);
                if n > 0 {
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
                    ui.painter().rect_filled(r, 10., t.field);
                    let mut x = r.left() + 20.;
                    for tab in self.restorable().take(6) {
                        self.art
                            .mark(ui.painter(), &tab.url, pos2(x, r.center().y), 17., t.fg);
                        x += 29.;
                    }
                    let lead = self
                        .restorable()
                        .find(|t| t.id == self.tabs[self.active].id)
                        .or_else(|| self.restorable().next())
                        .unwrap();
                    left(
                        ui.painter(),
                        pos2(x, r.center().y),
                        &host(&lead.url),
                        bold(12.),
                        t.dim,
                        r.right() - x - 8.,
                    );
                }
                panels::hint(
                    ui,
                    "Pinned pages stay pinned. Private tabs and form contents are never saved.",
                );
                if self.exit.error {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "Could not save. Check the profile folder before retrying.",
                    );
                }
                let buttons = Rect::from_min_size(
                    card.left_bottom() + vec2(24., -59.),
                    vec2(card.width() - 48., 38.),
                );
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(buttons)
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        if n > 0 {
                            keep = panels::primary(ui, "Save & quit", t.accent);
                        }
                        discard = ui
                            .button(if self.exit.error {
                                "Quit anyway"
                            } else if n == 0 {
                                "Quit"
                            } else {
                                "Close tabs & quit"
                            })
                            .clicked();
                        cancel |= ui.button("Cancel").clicked();
                    },
                );
            });
        if cancel {
            self.exit = Exit::default();
            self.focus_page = true;
            c.request_repaint();
        } else if (keep || discard) && self.decide_exit(keep) {
            c.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    pub fn restore_previous(&mut self) {
        if self.data.previous.is_empty() {
            return;
        }
        let replace = self.tabs[self.active].url.is_empty() && !self.tabs[self.active].private;
        let blank = self.active;
        let mut start = self.tabs.len();
        let pages = std::mem::take(&mut self.data.previous);
        let selected = self.data.previous_index.min(pages.len() - 1);
        for url in pages {
            self.open(url, false);
        }
        if replace {
            self.tabs.remove(blank);
            start -= 1;
            self.active -= 1;
        }
        self.select(start + selected);
    }

    pub fn resume_strip(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme();
        let n = self.data.previous.len();
        ui.painter().rect_filled(r, 0., t.bar);
        let at = r.left_center() + vec2(23., 0.);
        self.art
            .icon(ui.painter(), "clock-arrow-up", at, 18., t.accent);
        left(
            ui.painter(),
            at + vec2(20., 0.),
            &format!(
                "Continue where you left off   ·   {n} saved {}",
                if n == 1 { "tab" } else { "tabs" }
            ),
            bold(13.),
            t.fg,
            r.width() - 270.,
        );
        if ui
            .put(
                center(r.right_center() - vec2(144., 0.), 102., 29.),
                Button::new(
                    RichText::new("Restore")
                        .color(ink_on(t.accent))
                        .font(bold(13.)),
                )
                .fill(t.accent),
            )
            .clicked()
        {
            self.restore_previous();
        }
        if ui
            .put(
                center(r.right_center() - vec2(48., 0.), 76., 29.),
                Button::new("Dismiss"),
            )
            .on_hover_text("Forget this session")
            .clicked()
        {
            self.data.previous.clear();
            self.dirty = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_time_restore_keeps_order_and_focus_without_private_or_duplicate_pins() {
        let c = Context::default();
        let dir = tempfile::tempdir().unwrap();
        let launch = || Browser::new(&c, dir.path().to_owned(), false);
        let mut b = launch();
        b.go("pin.example");
        b.pin(0);
        b.open("https://a.example/".into(), false);
        b.open("https://secret.example/".into(), true);
        b.open("https://b.example/".into(), false);
        assert!(b.decide_exit(true));
        let mut b = launch();
        assert_eq!(b.data.previous.len(), 2);
        b.open("https://outside.example/".into(), false);
        b.restore_previous();
        assert_eq!(b.tabs.len(), 4);
        assert_eq!(b.tabs[b.active].url, "https://b.example/");
        assert!(
            b.tabs
                .iter()
                .all(|t| t.view.is_none() && !t.url.contains("secret"))
        );
        b.save_profile();
        assert!(launch().data.previous.is_empty());
    }
    #[test]
    fn discard_overrides_auto_restore_once() {
        let dir = tempfile::tempdir().unwrap();
        let c = Context::default();
        let launch = || Browser::new(&c, dir.path().to_owned(), false);
        let mut b = launch();
        b.data.restore = true;
        b.go("a.example");
        b.save_profile();
        assert!(b.decide_exit(false));
        let next = launch();
        assert!(next.data.restore && next.data.session.is_empty() && next.tabs[0].url.is_empty());
    }
}
