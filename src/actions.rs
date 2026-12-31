use super::*;
pub fn is_command(key: &str, shift: bool) -> bool {
    matches!(
        key,
        "T" | "N"
            | "W"
            | "R"
            | "L"
            | "D"
            | "F"
            | "J"
            | "H"
            | "K"
            | "P"
            | "Tab"
            | "Settings"
            | "Plus"
            | "Minus"
            | "F11"
            | "F12"
            | "Back"
            | "Forward"
            | "0"
            | "1"
            | "2"
            | "3"
            | "4"
            | "5"
            | "6"
            | "7"
            | "8"
            | "9"
    ) || (shift && matches!(key, "B" | "A" | "O" | "I" | "E"))
}
pub fn shortcut_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.contains(char::is_whitespace) {
        return None;
    }
    let u = if s.contains("://") {
        s.to_owned()
    } else {
        format!("https://{s}")
    };
    allowed(&u).then(|| url::Url::parse(&u).unwrap().to_string())
}
impl Browser {
    pub fn flash(&mut self, s: &str) {
        self.toast = Some((s.to_string(), Instant::now()));
    }
    pub fn panel(&mut self, p: Panel) {
        if p == Panel::Settings {
            if !self.tabs[self.active].settings {
                let from = self.tabs[self.active].id;
                let origin = self.panel;
                if let Some(i) = self.tabs.iter().position(|t| t.settings) {
                    self.select(i)
                } else {
                    self.open(String::new(), false);
                    let tab = &mut self.tabs[self.active];
                    tab.settings = true;
                    tab.title = "Settings".into();
                }
                self.settings.from = Some(from);
                if origin == Panel::Menu {
                    self.panel_stack.push(Panel::Menu)
                }
            }
            self.show_panel(Panel::Settings);
            return;
        }
        let next =
            if p == self.panel && !matches!(p, Panel::Shortcut | Panel::Edit | Panel::TabTools) {
                Panel::Web
            } else {
                p
            };
        if next == Panel::Web
            || matches!(
                self.panel,
                Panel::Web | Panel::TabTools | Panel::Edit | Panel::Shortcut
            )
        {
            self.panel_stack.clear();
        } else if matches!(
            self.panel,
            Panel::Menu | Panel::Settings | Panel::Privacy | Panel::Customize
        ) || matches!(
            next,
            Panel::Edit | Panel::TabTools | Panel::Clear | Panel::Groups
        ) {
            if self.panel_stack.last().copied() != Some(self.panel) {
                self.panel_stack.push(self.panel)
            }
            if self.panel_stack.len() > 6 {
                self.panel_stack.remove(0);
            }
        } else {
            self.panel_stack.clear()
        }
        self.show_panel(next)
    }
    pub fn back_panel(&mut self) {
        let p = self.panel_stack.pop().unwrap_or(Panel::Web);
        if self.panel == Panel::Settings && self.tabs[self.active].settings {
            let from = self.settings.from.take();
            self.close(self.active);
            if let Some(i) = self.tabs.iter().position(|t| Some(t.id) == from) {
                self.select(i)
            }
        }
        self.show_panel(p)
    }
    fn show_panel(&mut self, p: Panel) {
        self.dismiss_search();
        self.home_highlight = None;
        self.engine_picker = false;
        #[cfg(windows)]
        self.chrome.close_surface();
        self.panel = p;
        if p == Panel::Extensions {
            self.addons.manage = false;
            #[cfg(windows)]
            if self.ext && !self.data.disable_chrome && !self.tabs[self.active].private {
                self.chrome.refresh_list();
            }
        }
        if p == Panel::Vault {
            self.find = None;
            self.focus_find = false;
        }
        if p != Panel::Protection {
            self.rules_input.clear();
        }
        self.focus_page = p == Panel::Web && !self.tabs[self.active].url.is_empty();
        self.groups = Default::default();
        self.home_focus = false;
        self.focus = false;
        self.pending_close = None;
        self.confirm_clear = None;
        self.filter.clear();
        self.query.clear();
        self.folder.clear();
        self.focus_query = matches!(
            p,
            Panel::Tabs
                | Panel::Downloads
                | Panel::History
                | Panel::Bookmarks
                | Panel::Reading
                | Panel::Edit
                | Panel::Shortcut
        );
        if p == Panel::Settings {
            self.scratch = self.data.home.clone()
        }
        if p == Panel::Downloads {
            self.unread_download = false
        }
        if let Some(v) = &self.tabs[self.active].view {
            let _ = v.focus_parent();
        }
    }
    pub fn command(&mut self, c: &Context, key: &str, shift: bool) {
        let i = self.active;
        match key {
            "Quit" => self.ask_exit(),
            "T" if shift => self.reopen(),
            "N" if shift => self.open(String::new(), true),
            "T" => self.open(String::new(), self.tabs[i].private),
            "N" => self.open(String::new(), false),
            "W" => self.close(i),
            "L" | "K" => {
                if self.panel != Panel::Web && self.panel != Panel::Settings {
                    self.panel(Panel::Web);
                }
                self.focus = true;
                self.focus_page = false;
                self.home_focus = false;
                self.engine_picker = false;
                self.quick_search = key == "K";
                self.home_highlight = None;
                self.focus_query = false;
                self.focus_find = false;
                self.suggest = self.quick_search;
                self.suggestion = None;
                if self.quick_search {
                    self.address.clear()
                } else {
                    self.address.clone_from(&self.tabs[self.active].url)
                }
                if let Some(v) = &self.tabs[i].view {
                    let _ = v.focus_parent();
                }
            }
            "Settings" => self.panel(Panel::Settings),
            "E" if shift => self.toggle_split(i),
            "D" => self.bookmark(),
            "O" if shift => self.panel(Panel::Bookmarks),
            "B" if shift => {
                self.data.bar = !self.data.bar;
                self.dirty = true
            }
            "A" if shift => self.panel(Panel::Tabs),
            "H" => self.panel(Panel::History),
            "J" => self.panel(Panel::Downloads),
            "F" => {
                if let Some(v) = &self.tabs[i].view {
                    let _ = v.focus_parent();
                    self.find = Some(String::new());
                    self.focus_find = true;
                    self.panel = Panel::Web;
                }
            }
            "Tab" => {
                self.select((i + if shift { self.tabs.len() - 1 } else { 1 }) % self.tabs.len())
            }
            "F11" => {
                self.fullscreen = !self.fullscreen;
                c.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
            }
            "Minus" => self.zoom(-10),
            "Plus" => self.zoom(10),
            "0" => self.zoom(0),
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                let n = if key == "9" {
                    self.tabs.len() - 1
                } else {
                    key.parse::<usize>().unwrap() - 1
                };
                if n < self.tabs.len() {
                    self.select(n)
                }
            }
            "Back" if self.panel != Panel::Web => self.back_panel(),
            "R" if self.tabs[i].view.is_none() => self.tabs[i].failed = false,
            _ => {
                if let Some(v) = &self.tabs[i].view {
                    let result = match key {
                        "P" => v.print(),
                        "R" => v.reload(),
                        "Back" => v.go_back(),
                        "Forward" => v.go_forward(),
                        "Stop" => v.evaluate_script("window.stop()"),
                        "F12" | "I" => {
                            v.open_devtools();
                            Ok(())
                        }
                        _ => Ok(()),
                    };
                    if let Err(e) = result {
                        self.flash(&e.to_string())
                    }
                }
            }
        }
        if self.fullscreen && key != "F11" {
            self.reveal_until = Some(Instant::now() + Duration::from_secs(2))
        }
        c.request_repaint()
    }
    pub fn keys(&mut self, c: &Context) {
        let keys = c.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let egui::Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        ..
                    } = e
                    {
                        let k = match key {
                            Key::Escape => Some("Escape"),
                            Key::Comma if modifiers.command => Some("Settings"),
                            Key::F5 => Some("R"),
                            Key::F11 => Some("F11"),
                            Key::F12 => Some("F12"),
                            Key::ArrowLeft if modifiers.alt => Some("Back"),
                            Key::ArrowRight if modifiers.alt => Some("Forward"),
                            Key::Equals | Key::Plus if modifiers.command => Some("Plus"),
                            Key::Minus if modifiers.command => Some("Minus"),
                            _ if modifiers.command && is_command(key.name(), modifiers.shift) => {
                                Some(key.name())
                            }
                            _ => None,
                        };
                        k.map(|s| (s.to_string(), modifiers.shift))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        });
        for (key, shift) in keys {
            if key == "Escape" {
                if self.panel == Panel::Groups && self.groups.cancel_edit() {
                    c.request_repaint();
                } else if self.engine_picker {
                    self.engine_picker = false
                } else if self.editing || self.suggest {
                    self.dismiss_search();
                    c.memory_mut(|m| m.surrender_focus(Id::new("address")));
                    self.home_focus = self.tabs[self.active].url.is_empty();
                } else if self.home_highlight.is_some()
                    || (!self.home_input.is_empty() && self.panel == Panel::Web)
                {
                    self.home_input.clear();
                    self.home_highlight = None
                } else if self.find.is_some() {
                    self.find = None
                } else if self.panel != Panel::Web {
                    self.back_panel()
                } else if self.fullscreen {
                    self.command(c, "F11", false)
                } else {
                    self.command(c, "Stop", false)
                }
            } else {
                self.command(c, &key, shift)
            }
        }
    }
    pub fn find_text(&mut self, back: bool) {
        if let (Some(q), Some(v)) = (&self.find, &self.tabs[self.active].view) {
            if q.is_empty() {
                return;
            }
            let expr = format!(
                "window.find({},false,{},true,false,true,false)",
                serde_json::to_string(q).unwrap(),
                back
            );
            let id = self.tabs[self.active].generation;
            let tx = self.tx.clone();
            let _ = v.evaluate_script_with_callback(&expr, move |s| {
                let _ = tx.send((id, Event::Found(s != "false")));
            });
        }
    }
    pub fn zoom(&mut self, d: i32) {
        let t = &mut self.tabs[self.active];
        let target = if d == 0 {
            100
        } else {
            (t.zoom + d).clamp(50, 300)
        };
        if let Some(v) = &t.view
            && v.zoom(target as f64 / 100.).is_err()
        {
            self.flash("Zoom unavailable");
            return;
        }
        t.zoom = target;
        self.flash(&format!("Zoom {target}%"))
    }
    pub fn reopen(&mut self) {
        if let Some(url) = self.closed.pop() {
            self.open(url, false)
        } else {
            self.flash("No recently closed tabs")
        }
    }
    pub fn bookmark(&mut self) {
        let t = &self.tabs[self.active];
        if t.private || t.url.is_empty() {
            self.flash("Open a regular page to bookmark it");
            return;
        }
        let url = t.url.clone();
        if self.data.bookmarks.contains(&url) {
            self.data.remove_bookmark(&url);
            self.flash("Bookmark removed")
        } else {
            self.data.names.insert(url.clone(), title(t));
            self.data.bookmarks.insert(0, url);
            self.flash("Bookmark added")
        }
        self.dirty = true;
    }
    pub fn read_later(&mut self) {
        let t = &self.tabs[self.active];
        if t.private || t.url.is_empty() {
            self.flash("Open a regular page to save it");
            return;
        }
        let u = t.url.clone();
        self.dirty = true;
        if self.data.reading.contains(&u) {
            self.data.remove_reading(&u);
            self.flash("Removed from reading list")
        } else {
            self.data.names.insert(u.clone(), title(t));
            self.data.reading.insert(0, u);
            self.flash("Saved to reading list")
        }
    }
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from == to || to >= self.tabs.len() || from >= self.tabs.len() {
            return;
        }
        let id = self.tabs[self.active].id;
        let t = self.tabs.remove(from);
        self.tabs.insert(to, t);
        self.active = self.tabs.iter().position(|t| t.id == id).unwrap();
        self.dirty = true;
        self.scroll_to = true;
    }
    pub fn pin(&mut self, i: usize) {
        if self.tabs[i].private || self.tabs[i].url.is_empty() {
            self.flash("Open a regular page to pin it");
            return;
        }
        let n = self.tabs.iter().filter(|t| t.pinned).count();
        let dest = if self.tabs[i].pinned {
            n.saturating_sub(1)
        } else {
            n
        };
        self.tabs[i].pinned = !self.tabs[i].pinned;
        self.move_tab(i, dest);
        self.dirty = true;
    }
    pub fn mute(&mut self, i: usize) {
        let t = &mut self.tabs[i];
        if let Some(v) = &t.view
            && !platform::mute(v, !t.muted)
        {
            self.flash("Audio controls unavailable");
            return;
        }
        t.muted = !t.muted;
    }
    pub fn edit_link(&mut self, i: Option<usize>) {
        self.panel(Panel::Shortcut);
        self.index = i;
        let link = i.and_then(|n| self.data.shortcuts.as_ref()?.get(n));
        self.photos.edit(link);
        self.name = link.map(|l| l.name.clone()).unwrap_or_default();
        self.scratch = link.map(|l| l.url.clone()).unwrap_or_default();
    }
}
