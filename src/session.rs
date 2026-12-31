//! Regular exits save tab addresses for the startup prompt. Web content, forms
//! and private tabs never enter the recovery record.
use super::*;

const FRESH: &str = "start-fresh";

pub fn fresh_on_launch(root: &std::path::Path) -> std::io::Result<bool> {
    root.join(FRESH).try_exists()
}

fn set_fresh(root: &std::path::Path, value: bool) -> std::io::Result<()> {
    let path = root.join(FRESH);
    if value {
        std::fs::File::create_new(path).map(|_| ())
    } else {
        std::fs::remove_file(path)
    }
}

impl Browser {
    pub fn sign_in_settings(&mut self, ui: &mut Ui) {
        panels::section(ui, "When Browserust opens");
        let mut next = self.next_fresh;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut next, false, "Keep sign-ins");
            ui.selectable_value(&mut next, true, "Start fresh");
        });
        if next != self.next_fresh {
            if set_fresh(&self.session_root, next).is_ok() {
                self.next_fresh = next;
                self.flash("Startup preference saved");
            } else {
                self.flash("Could not save startup preference");
            }
        }
        panels::hint(
            ui,
            if self.next_fresh {
                "Each launch uses a blank temporary profile. Logins, tabs, extensions, bookmarks and changes in it are discarded on exit. Downloads stay on disk. Your regular profile stays untouched."
            } else {
                "Reuse your regular profile and site cookies. Websites can still expire your login. This takes effect on the next launch."
            },
        );
        if self.fresh {
            ui.label(RichText::new("This window uses a temporary profile.").strong());
        }
    }
}

#[test]
fn fresh_windows_leave_the_previous_profile_alone() {
    let saved = tempfile::tempdir().unwrap();
    let root = saved.path();
    std::fs::write(root.join("profile.json"), b"original").unwrap();
    assert!(!fresh_on_launch(root).unwrap());
    set_fresh(root, true).unwrap();
    assert!(fresh_on_launch(root).unwrap());
    set_fresh(root, false).unwrap();
    assert!(!fresh_on_launch(root).unwrap());
    assert_eq!(
        std::fs::read(root.join("profile.json")).unwrap(),
        b"original"
    );
}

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
        self.data.session.clear();
        if self.data.prefs.clear_exit {
            self.data.clear_history();
        }
        if keep {
            let urls: Vec<_> = self.restorable().map(|t| t.url.clone()).collect();
            if !urls.is_empty() {
                let index = self
                    .restorable()
                    .position(|t| t.id == self.tabs[self.active].id)
                    .unwrap_or(0);
                self.data.previous_index = index;
                self.data.previous = urls;
            }
        } else {
            self.data.previous.clear();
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
        if !self.exit.error && self.decide_exit(true) {
            c.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let mut retry = false;
        let mut cancel = c.input(|i| i.key_pressed(Key::Escape));
        let mut quit = false;
        Modal::new(Id::new("save-failed")).show(c, |ui| {
            ui.heading("Could not save your tabs");
            ui.label("Check the profile folder before retrying.");
            ui.horizontal(|ui| {
                cancel |= ui.button("Cancel").clicked();
                quit = ui.button("Quit without saving").clicked();
                retry = panels::primary(ui, "Retry", self.theme().accent);
            });
        });
        if cancel {
            self.exit = Exit::default();
            self.focus_page = true;
            c.request_repaint();
        } else if quit || (retry && self.decide_exit(true)) {
            self.exit.done = true;
            c.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    pub fn restore_previous(&mut self) {
        if self.data.previous.is_empty() {
            return;
        }
        let replace = self
            .tabs
            .get(self.active)
            .is_some_and(|t| t.url.is_empty() && !t.settings && !t.private);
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

    pub fn resume_popup(&mut self, c: &Context) {
        let n = self.data.previous.len();
        let mut restore = false;
        let mut forget = false;
        let t = self.theme();
        Modal::new(Id::new("resume-session"))
            .frame(
                Frame::new()
                    .fill(t.bar)
                    .stroke(Stroke::new(1_f32, t.line))
                    .corner_radius(18.)
                    .inner_margin(22.),
            )
            .show(c, |ui| {
                ui.set_width(334.);
                ui.horizontal(|ui| {
                    ui.image((self.logo.id(), vec2(30., 30.)));
                    ui.label(
                        RichText::new("Restore your tabs?")
                            .font(bold(20.))
                            .color(t.fg),
                    );
                });
                ui.add_space(8.);
                ui.label(format!(
                    "Reopen {n} {} from your last session?",
                    if n == 1 { "tab" } else { "tabs" }
                ));
                ui.add_space(15.);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    restore = panels::primary(ui, "Restore", t.accent);
                    forget = ui.button("Start new session").clicked();
                });
            });
        if restore || c.input(|i| i.key_pressed(Key::Enter)) {
            self.restore_previous();
        } else if forget || c.input(|i| i.key_pressed(Key::Escape)) {
            self.data.previous.clear();
            self.dirty = true;
        }
        if self.data.previous.is_empty() {
            c.request_repaint();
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
