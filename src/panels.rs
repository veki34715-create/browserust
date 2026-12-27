use super::*;
use actions::shortcut_url;
fn section(ui: &mut Ui, s: &str) {
    ui.add_space(7.);
    ui.label(RichText::new(s).font(bold(15.)));
}
fn field(ui: &mut Ui, s: &mut String, hint: &str) -> Response {
    ui.add(
        TextEdit::singleline(s)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(10, 8)),
    )
}
fn primary(ui: &mut Ui, s: &str, color: Color32) -> bool {
    ui.add(
        Button::new(RichText::new(s).font(bold(14.)).color(rgb(0x171820)))
            .fill(color)
            .corner_radius(8),
    )
    .clicked()
}
impl Browser {
    fn row(&self, ui: &mut Ui, icon: &str, name: &str, tail: &str) -> bool {
        let t = self.theme();
        let (r, h) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
        let h = h.on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        if h.hovered() {
            p.rect_filled(r, 8., t.hover);
        }
        self.art
            .icon(p, icon, r.left_center() + vec2(16., 0.), 18., t.dim);
        left(
            p,
            r.left_center() + vec2(36., 0.),
            name,
            FontId::proportional(14.),
            t.fg,
            r.width() - 48. - 6.5 * tail.len() as f32,
        );
        p.text(
            r.right_center() - vec2(7., 0.),
            Align2::RIGHT_CENTER,
            tail,
            FontId::proportional(12.),
            t.dim,
        );
        h.clicked()
    }
    pub fn rail(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 0., self.theme().top);
        let mut u = ui.new_child(UiBuilder::new().max_rect(r.shrink(8.)).id_salt("rail"));
        u.set_clip_rect(r);
        if self.row(&mut u, "plus", "New tab", "Ctrl+T") {
            self.open(String::new(), self.tabs[self.active].private)
        }
        if self.row(&mut u, "hat-glasses", "Private tab", "") {
            self.open(String::new(), true)
        }
        u.separator();
        ScrollArea::vertical().show(&mut u, |ui| self.tab_list(ui, true));
    }
    pub fn drawer(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme();
        let p = ui.painter();
        p.rect_filled(r, 0., t.bar);
        p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1_f32, t.line));
        let (glyph, title) = match self.panel {
            Panel::Menu => ("compass", "Browserust"),
            Panel::Bookmarks => ("star", "Bookmarks"),
            Panel::History => ("history", "History"),
            Panel::Reading => ("book-open", "Reading list"),
            Panel::Downloads => ("download", "Downloads"),
            Panel::Settings => ("settings", "Settings"),
            Panel::Privacy => ("shield-check", "Privacy"),
            Panel::Tabs => ("panels-top-left", "Search tabs"),
            Panel::TabTools => ("panels-top-left", "Tab options"),
            Panel::Info => ("sliders-horizontal", "Page information"),
            Panel::Customize => ("palette", "Customize"),
            Panel::Shortcut => ("link", "Shortcut"),
            Panel::Edit => ("pencil", "Edit bookmark"),
            Panel::Clear => ("trash-2", "Clear data"),
            Panel::Engines => ("search", "Search engine"),
            Panel::Web => return,
        };
        let pos = r.min + vec2(28., 28.);
        self.art.icon(
            p,
            glyph,
            pos,
            21.,
            if self.data.light { t.fg } else { t.accent },
        );
        left(
            p,
            pos + vec2(20., 0.),
            title,
            bold(19.),
            t.fg,
            r.width() - 92.,
        );
        if self
            .art
            .button(
                ui,
                center(r.right_top() + vec2(-27., 28.), 29., 29.),
                "x",
                "Close panel",
                18.,
                t.dim,
            )
            .clicked()
        {
            self.panel(Panel::Web);
            return;
        }
        let a = Rect::from_min_max(r.min + vec2(15., 56.), r.max - vec2(15., 12.));
        let mut u = ui.new_child(UiBuilder::new().max_rect(a).id_salt(("drawer", title)));
        u.set_clip_rect(a);
        u.spacing_mut().item_spacing.y = 5.;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut u, |ui| {
                ui.set_width(ui.available_width());
                match self.panel {
                    Panel::Menu => self.menu(ui),
                    Panel::Tabs => {
                        self.query_field(ui);
                        if !self.closed.is_empty()
                            && self.row(ui, "clock-arrow-up", "Reopen tab", "Ctrl+Shift+T")
                        {
                            self.reopen();
                            return;
                        }
                        if self.row(ui, "moon", "Unload background tabs", "") {
                            self.sleep_others();
                            self.flash("Background tabs unloaded")
                        }
                        ui.separator();
                        self.tab_list(ui, false)
                    }
                    Panel::TabTools => self.tab_tools(ui),
                    Panel::Settings => self.settings(ui),
                    Panel::Customize => self.custom(ui),
                    Panel::Privacy => self.privacy(ui),
                    Panel::Clear => self.clear(ui),
                    Panel::Shortcut | Panel::Edit => self.editor(ui),
                    Panel::Engines => {
                        for (i, (s, url)) in SEARCH.iter().enumerate() {
                            let (a, h) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 46.),
                                Sense::click(),
                            );
                            if h.hovered() || self.data.search == i {
                                ui.painter().rect_filled(a, 8., t.hover);
                            }
                            self.art.mark(
                                ui.painter(),
                                url,
                                a.left_center() + vec2(18., 0.),
                                22.,
                                t.fg,
                            );
                            left(
                                ui.painter(),
                                a.left_center() + vec2(40., 0.),
                                s,
                                bold(15.),
                                t.fg,
                                192.,
                            );
                            if self.data.search == i {
                                self.art.icon(
                                    ui.painter(),
                                    "check",
                                    a.right_center() - vec2(23., 0.),
                                    18.,
                                    t.fg,
                                )
                            }
                            if h.clicked() {
                                self.data.search = i;
                                self.dirty = true;
                                self.panel(Panel::Web)
                            }
                        }
                    }
                    Panel::Info => {
                        let tab = &self.tabs[self.active];
                        section(ui, &host(&tab.url));
                        ui.label(if tab.url.starts_with("https://") {
                            "HTTPS address"
                        } else {
                            "HTTP address • connection unencrypted"
                        });
                        ui.add(Label::new(&tab.url).wrap().selectable(true));
                        if self.row(ui, "copy", "Copy URL", "") {
                            ui.ctx().copy_text(tab.url.clone());
                            self.flash("Address copied")
                        }
                        if self.row(ui, "shield-check", "Privacy settings", "") {
                            self.panel(Panel::Privacy)
                        }
                    }
                    Panel::Web => {}
                    _ => self.library(ui),
                }
            });
    }
    fn menu(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        let private = self.tabs[self.active].private;
        if self.row(ui, "plus", "New tab", "Ctrl+T") {
            self.open(String::new(), private)
        }
        if self.row(ui, "hat-glasses", "New private tab", "Ctrl+Shift+N") {
            self.open(String::new(), true)
        }
        if self.row(ui, "panels-top-left", "Search tabs", "Ctrl+Shift+A") {
            self.panel(Panel::Tabs)
        }
        if !self.closed.is_empty()
            && self.row(ui, "clock-arrow-up", "Reopen closed tab", "Ctrl+Shift+T")
        {
            self.reopen()
        }
        ui.separator();
        for (glyph, name, key, p) in [
            ("star", "Bookmarks", "Ctrl+Shift+O", Panel::Bookmarks),
            ("history", "History", "Ctrl+H", Panel::History),
            ("download", "Downloads", "Ctrl+J", Panel::Downloads),
            ("book-open", "Reading list", "", Panel::Reading),
        ] {
            if self.row(ui, glyph, name, key) {
                self.panel(p)
            }
        }
        ui.separator();
        if !self.tabs[self.active].url.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(6.);
                ui.label("Zoom");
                ui.add_space(18.);
                if ui.button(" − ").clicked() {
                    self.zoom(-10)
                }
                if ui
                    .button(format!("{}%", self.tabs[self.active].zoom))
                    .on_hover_text("Reset zoom")
                    .clicked()
                {
                    self.zoom(0)
                }
                if ui.button(" + ").clicked() {
                    self.zoom(10)
                }
            });
            for (g, s, k, cmd) in [
                ("search", "Find on page", "Ctrl+F", "F"),
                ("printer", "Print", "Ctrl+P", "P"),
                ("code-xml", "Developer tools", "F12", "F12"),
            ] {
                if self.row(ui, g, s, k) {
                    self.panel(Panel::Web);
                    self.command(&c, cmd, false)
                }
            }
            if self.row(ui, "pin", "Tab options", "") {
                self.menu_tab = self.active;
                self.panel(Panel::TabTools)
            }
        }
        if self.row(
            ui,
            "maximize",
            if self.fullscreen {
                "Exit full screen"
            } else {
                "Full screen"
            },
            "F11",
        ) {
            self.command(&c, "F11", false);
            self.panel(Panel::Web)
        }
        ui.separator();
        for (g, s, p) in [
            ("palette", "Customize", Panel::Customize),
            ("shield-check", "Privacy", Panel::Privacy),
            ("settings", "Settings", Panel::Settings),
        ] {
            if self.row(ui, g, s, "") {
                self.panel(p)
            }
        }
        if self.row(ui, "zap", "Cloudflare speed test", "") {
            self.open("https://speed.cloudflare.com/".into(), private)
        }
    }
    fn tab_tools(&mut self, ui: &mut Ui) {
        let i = self.menu_tab;
        if i >= self.tabs.len() {
            self.panel(Panel::Web);
            return;
        }
        let t = &self.tabs[i];
        let url = t.url.clone();
        let private = t.private;
        let pinned = t.pinned;
        let muted = t.muted;
        ui.add(Label::new(RichText::new(title(t)).font(bold(15.))).truncate());
        ui.weak(host(&url));
        ui.separator();
        if self.row(ui, "copy", "Duplicate tab", "") {
            self.open(url.clone(), private);
            return;
        }
        if !url.is_empty() {
            if !private && self.row(ui, "pin", if pinned { "Unpin tab" } else { "Pin tab" }, "") {
                self.pin(i);
                self.panel(Panel::Web);
                return;
            }
            if !cfg!(target_os = "macos")
                && self.row(
                    ui,
                    "volume-2",
                    if muted { "Unmute tab" } else { "Mute tab" },
                    "",
                )
            {
                self.mute(i)
            }
            if self.row(ui, "link", "Copy address", "") {
                ui.ctx().copy_text(url);
                self.flash("Address copied")
            }
        }
        if i != self.active && self.row(ui, "moon", "Unload this tab", "") {
            self.tabs[i].sleep();
            self.panel(Panel::Web)
        }
        if self.row(ui, "moon", "Unload background tabs", "") {
            self.sleep_others();
            self.panel(Panel::Web)
        }
        ui.weak("Unloading discards playback and unsaved form entries.");
        ui.separator();
        if self.row(ui, "x", "Close tab", "Ctrl+W") {
            self.close(i);
            return;
        }
        for (s, only_right) in [
            ("Close tabs to the right", true),
            ("Close other tabs", false),
        ] {
            if self.row(ui, "rows-3", s, "") {
                self.select(i);
                for j in (0..self.tabs.len()).rev() {
                    if (j > i || (!only_right && j < i)) && !self.tabs[j].pinned {
                        self.close(j)
                    }
                }
                return;
            }
        }
    }
    fn tab_list(&mut self, ui: &mut Ui, rail: bool) {
        let q = if rail {
            String::new()
        } else {
            self.query.to_lowercase()
        };
        let t = self.theme();
        for (i, tab) in self.tabs.iter().enumerate() {
            let name = title(tab);
            if !q.is_empty()
                && !name.to_lowercase().contains(&q)
                && !tab.url.to_lowercase().contains(&q)
            {
                continue;
            }
            let (r, h) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
            if rail && self.scroll_to && i == self.active {
                h.scroll_to_me(None);
                self.scroll_to = false
            }
            if h.hovered() || i == self.active {
                ui.painter().rect_filled(r, 8., t.hover);
            }
            self.tab_icon(ui.painter(), tab, r.left_center() + vec2(16., 0.));
            left(
                ui.painter(),
                r.left_center() + vec2(34., 0.),
                &name,
                FontId::proportional(13.),
                t.fg,
                r.width() - 67.,
            );
            if self
                .art
                .button(
                    ui,
                    center(r.right_center() - vec2(15., 0.), 24., 24.),
                    "x",
                    "Close tab",
                    15.,
                    t.dim,
                )
                .clicked()
                || h.middle_clicked()
            {
                self.close(i);
                break;
            }
            if h.clicked() {
                self.select(i);
                break;
            }
            if h.secondary_clicked() {
                self.menu_tab = i;
                self.panel(Panel::TabTools);
                break;
            }
            h.on_hover_text(&tab.url);
        }
    }
    fn query_field(&mut self, ui: &mut Ui) {
        let h = field(ui, &mut self.query, "Search by title or address");
        if self.focus_query {
            h.request_focus();
            self.focus_query = false
        }
    }
    fn settings(&mut self, ui: &mut Ui) {
        if self.row(ui, "search", "Search engine", SEARCH[self.data.search].0) {
            self.panel(Panel::Engines)
        }
        if self.row(ui, "palette", "Appearance and shortcuts", "") {
            self.panel(Panel::Customize)
        }
        if self.row(ui, "shield-check", "Privacy and site data", "") {
            self.panel(Panel::Privacy)
        }
        ui.separator();
        section(ui, "Startup and home");
        self.dirty |= ui
            .checkbox(&mut self.data.restore, "Restore regular tabs at startup")
            .changed();
        ui.weak("Pinned pages always reopen.");
        field(
            ui,
            &mut self.scratch,
            "Home button URL or blank for new tab",
        );
        if ui.button("Save home page").clicked() {
            if self.scratch.trim().is_empty() {
                self.data.home.clear();
                self.dirty = true;
                self.flash("Home opens a new tab")
            } else if let Some(u) = shortcut_url(&self.scratch) {
                self.data.home = u;
                self.dirty = true;
                self.flash("Home page saved")
            } else {
                self.flash("Check the web address")
            }
        }
        section(ui, "Default page zoom");
        self.dirty |= ui
            .add(
                Slider::new(&mut self.data.zoom, 50..=200)
                    .step_by(10.)
                    .suffix("%"),
            )
            .changed();
        ui.separator();
        section(ui, "Memory saver");
        ui.weak(format!(
            "{} live pages across {} tabs",
            self.tabs.iter().filter(|t| t.view.is_some()).count(),
            self.tabs.len()
        ));
        if self.row(ui, "moon", "Unload background tabs", "") {
            self.sleep_others()
        }
        if ui
            .checkbox(&mut self.data.economy, "Unload immediately on tab switch")
            .changed()
        {
            self.dirty = true;
            if self.data.economy {
                self.sleep_others()
            }
        }
        if !self.data.economy {
            ui.label("Unload inactive, unpinned tabs after");
            ui.horizontal(|ui| {
                for (m, s) in [(0, "Never"), (5, "5 min"), (15, "15 min"), (60, "1 hr")] {
                    self.dirty |= ui
                        .selectable_value(&mut self.data.idle_minutes, m, s)
                        .changed()
                }
            });
        }
        ui.weak("Unloaded pages keep their address and lose unsaved work.");
        #[cfg(windows)]
        {
            ui.separator();
            section(ui, "Extensions • experimental");
            if ui
                .checkbox(
                    &mut self.data.extensions,
                    "Load unpacked WebView2 extensions",
                )
                .changed()
            {
                self.dirty = true;
                if self.data.extensions {
                    let _ = std::fs::create_dir_all(self.root.join("Extensions"));
                }
            }
            ui.weak("Restart to apply. Uses separate site storage. Extensions can read page data. Only place trusted extension folders here.");
            if self.row(ui, "copy", "Copy extension directory", "") {
                ui.ctx()
                    .copy_text(self.root.join("Extensions").display().to_string());
                self.flash("Path copied")
            }
        }
        ui.separator();
        ui.weak(format!(
            "Browserust {}   •   MIT",
            env!("CARGO_PKG_VERSION")
        ));
        if self.row(ui, "external-link", "View releases", "") {
            self.open(
                "https://github.com/veki34715-create/browserust/releases".into(),
                false,
            )
        }
    }
    fn privacy(&mut self, ui: &mut Ui) {
        section(ui, "Browsing data");
        self.dirty |= ui
            .checkbox(&mut self.data.forget, "Pause browsing history")
            .changed();
        self.dirty |= ui
            .checkbox(&mut self.data.no_suggestions, "Hide address suggestions")
            .changed();
        if self.row(ui, "trash-2", "Clear browsing data", "") {
            self.panel(Panel::Clear)
        }
        ui.separator();
        section(ui, "New pages");
        self.dirty |= ui
            .checkbox(
                &mut self.data.deny_permissions,
                "Deny new site permission requests",
            )
            .changed();
        self.dirty |= ui
            .checkbox(&mut self.data.disable_scripts, "Disable JavaScript")
            .changed();
        if cfg!(windows) {
            self.dirty |= ui
                .checkbox(
                    &mut self.data.autofill,
                    "Allow form autofill on regular pages",
                )
                .changed();
        }
        ui.weak("Applies to newly opened web views. Engine support varies. Previous permission grants may persist.");
        ui.separator();
        if self.row(ui, "hat-glasses", "Open private tab", "Ctrl+Shift+N") {
            self.open(String::new(), true)
        }
        ui.weak("Private tabs skip Browserust history, bookmarks, downloads list and session restore. Downloaded files remain on disk.");
    }
    fn clear(&mut self, ui: &mut Ui) {
        ui.label("History includes recent URLs and closed tabs. Bookmarks, the reading list and open tabs stay.");
        if ui.button("Clear history").clicked() {
            self.data.clear_history();
            self.closed.clear();
            self.dirty = true;
            self.flash("History cleared")
        }
        ui.separator();
        ui.label("Clearing the engine’s site data can sign you out and remove local website storage. Open a regular page first.");
        if ui.button("Clear cookies and site data").clicked() {
            let result = self
                .tabs
                .iter()
                .find(|t| !t.private && t.view.is_some())
                .and_then(|t| t.view.as_ref())
                .map(|v| v.clear_all_browsing_data());
            self.flash(match result {
                Some(Ok(())) => "Site data removal requested",
                Some(Err(_)) => "Could not clear site data",
                None => "Open a regular page first",
            })
        }
    }
    fn custom(&mut self, ui: &mut Ui) {
        section(ui, "Appearance");
        ui.horizontal(|ui| {
            for (light, s) in [(false, "Dark"), (true, "Light")] {
                self.dirty |= ui
                    .selectable_value(&mut self.data.light, light, s)
                    .changed()
            }
        });
        ui.horizontal(|ui| {
            for (i, col) in ACCENTS.iter().enumerate() {
                let (r, h) = ui.allocate_exact_size(vec2(32., 32.), Sense::click());
                ui.painter().circle_filled(r.center(), 13., rgb(*col));
                if self.data.accent == i {
                    self.art
                        .icon(ui.painter(), "check", r.center(), 18., rgb(0x171821))
                }
                if h.clicked() {
                    self.data.accent = i;
                    self.dirty = true;
                }
            }
        });
        self.dirty |= ui
            .checkbox(&mut self.data.vertical, "Vertical tabs in wide windows")
            .changed();
        self.dirty |= ui
            .checkbox(&mut self.data.bar, "Show bookmarks bar")
            .changed();
        ui.separator();
        section(ui, "New tab");
        ui.horizontal(|ui| {
            if ui.button("Twilight Ridge").clicked() {
                self.data.custom_wall = false;
                self.data.plain = false;
                self.art.wall = None;
                self.dirty = true
            }
            if ui.button("Plain").clicked() {
                self.data.plain = true;
                self.art.wall = None;
                self.dirty = true
            }
            if ui.button("Upload").clicked() {
                self.choose_wall(ui.ctx())
            }
        });
        self.dirty |= ui.checkbox(&mut self.data.twelve, "12-hour time").changed();
        self.dirty |= ui
            .checkbox(&mut self.data.hide_clock, "Hide clock and date")
            .changed();
        self.dirty |= ui
            .checkbox(&mut self.data.hide_links, "Hide shortcuts")
            .changed();
        if self.row(ui, "search", "Search engine", SEARCH[self.data.search].0) {
            self.panel(Panel::Engines)
        }
        ui.separator();
        section(ui, "Shortcuts");
        let links = self.data.shortcuts.clone().unwrap_or_default();
        for (i, l) in links.iter().enumerate() {
            if self.row(ui, "pencil", &l.name, "Edit") {
                self.edit_link(Some(i))
            }
        }
        if links.len() < 8 && self.row(ui, "plus", "Add shortcut", "") {
            self.edit_link(None)
        }
    }
    fn editor(&mut self, ui: &mut Ui) {
        let edit = self.panel == Panel::Edit;
        section(ui, "Name");
        field(ui, &mut self.name, "Page title");
        section(ui, "Address");
        field(ui, &mut self.scratch, "https://");
        if edit {
            section(ui, "Folder");
            field(ui, &mut self.folder, "Optional folder name");
        }
        ui.add_space(8.);
        ui.horizontal(|ui| {
            if primary(ui, "Save", self.theme().accent) {
                let Some(url) = shortcut_url(&self.scratch) else {
                    self.flash("Enter a valid website address");
                    return;
                };
                let name = if self.name.trim().is_empty() {
                    host(&url)
                } else {
                    self.name.trim().chars().take(100).collect()
                };
                if edit {
                    if let Some(i) = self.index.filter(|&i| i < self.data.bookmarks.len()) {
                        let old = self.data.bookmarks[i].clone();
                        if url != old && self.data.bookmarks.contains(&url) {
                            self.flash("Already bookmarked");
                            return;
                        }
                        self.data.folders.remove(&old);
                        self.data.bookmarks[i] = url.clone();
                        if !self.folder.trim().is_empty() {
                            self.data
                                .folders
                                .insert(url.clone(), self.folder.trim().to_owned());
                        }
                        self.data.names.insert(url, name);
                        self.panel(Panel::Bookmarks)
                    }
                } else {
                    let links = self.data.shortcuts.as_mut().unwrap();
                    let link = profile::Link { name, url };
                    if let Some(i) = self.index.filter(|&i| i < links.len()) {
                        links[i] = link
                    } else if links.len() < 8 {
                        links.push(link)
                    } else {
                        self.flash("Edit or remove an existing shortcut first");
                        return;
                    }
                    self.panel(Panel::Web)
                }
                self.dirty = true;
            }
            if !edit && self.index.is_some() && ui.button("Remove").clicked() {
                let links = self.data.shortcuts.as_mut().unwrap();
                if let Some(i) = self.index.filter(|&i| i < links.len()) {
                    links.remove(i);
                }
                self.dirty = true;
                self.panel(Panel::Web)
            }
        });
    }
    fn library(&mut self, ui: &mut Ui) {
        let t = self.theme();
        let p = self.panel;
        let bookmarks = p == Panel::Bookmarks;
        if bookmarks {
            ui.horizontal(|ui| {
                if ui.button("Import HTML").clicked() {
                    self.import_bookmarks()
                }
                if ui.button("Export HTML").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("Browserust-bookmarks.html")
                        .save_file()
                    {
                        if std::fs::write(path, self.data.export()).is_ok() {
                            self.flash("Bookmarks exported")
                        } else {
                            self.flash("Export failed")
                        }
                    }
                }
            });
            self.dirty |= ui
                .checkbox(&mut self.data.bar, "Show bookmarks bar")
                .changed();
            let folders = self
                .data
                .folders
                .values()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            if !folders.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.filter, String::new(), "All");
                    for folder in folders {
                        ui.selectable_value(&mut self.filter, folder.clone(), folder);
                    }
                });
            }
        } else if p == Panel::Reading {
            let saved = self.data.reading.contains(&self.tabs[self.active].url);
            if self.row(
                ui,
                "book-open",
                if saved {
                    "Remove current page"
                } else {
                    "Save current page"
                },
                "",
            ) {
                self.read_later()
            }
        } else if p == Panel::History {
            if self.row(ui, "trash-2", "Clear browsing data", "") {
                self.panel(Panel::Clear);
                return;
            }
        } else if p == Panel::Downloads {
            if self.row(ui, "folder-open", "Open Downloads folder", "") {
                if let Some(path) = directories::UserDirs::new()
                    .and_then(|d| d.download_dir().map(|p| p.to_owned()))
                {
                    open_folder(path);
                }
            }
            ui.weak("Completed transfers from this session. Removing a record keeps the file.");
        }
        self.query_field(ui);
        let q = self.query.to_lowercase();
        let list = match p {
            Panel::History => &self.data.history,
            Panel::Bookmarks => &self.data.bookmarks,
            Panel::Reading => &self.data.reading,
            _ => &self.downloads,
        };
        let indices = list
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                (self.filter.is_empty() || self.data.folders.get(*u) == Some(&self.filter))
                    && (q.is_empty()
                        || u.to_lowercase().contains(&q)
                        || self
                            .data
                            .names
                            .get(*u)
                            .is_some_and(|s| s.to_lowercase().contains(&q)))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if indices.is_empty() {
            ui.add_space(14.);
            ui.weak(if q.is_empty() {
                "Nothing saved here yet."
            } else {
                "No matches."
            });
        }
        let mut action = None;
        ScrollArea::vertical()
            .max_height(ui.available_height().max(120.))
            .show_rows(ui, 49., indices.len(), |ui, range| {
                for n in range {
                    let i = indices[n];
                    let u = &list[i];
                    let (r, h) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 49.), Sense::click());
                    let pt = r.left_center();
                    let end = r.right_center();
                    if h.hovered() {
                        ui.painter().rect_filled(r, 7., t.hover);
                    }
                    let w = r.width() - if bookmarks { 98. } else { 72. };
                    if p == Panel::Downloads {
                        self.art
                            .icon(ui.painter(), "download", pt + vec2(15., 0.), 18., t.dim)
                    } else {
                        self.art
                            .mark(ui.painter(), u, pt + vec2(15., 0.), 18., t.dim)
                    }
                    let title = self.data.names.get(u).cloned().unwrap_or_else(|| {
                        if p == Panel::Downloads {
                            std::path::Path::new(u)
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string()
                        } else {
                            host(u)
                        }
                    });
                    left(
                        ui.painter(),
                        pt + vec2(33., -9.),
                        &title,
                        bold(14.),
                        t.fg,
                        w,
                    );
                    left(
                        ui.painter(),
                        pt + vec2(33., 10.),
                        u,
                        FontId::proportional(12.),
                        t.dim,
                        w,
                    );
                    if bookmarks
                        && self
                            .art
                            .button(
                                ui,
                                center(end - vec2(42., 0.), 24., 24.),
                                "pencil",
                                "Edit bookmark",
                                15.,
                                t.dim,
                            )
                            .clicked()
                    {
                        action = Some((i, 1))
                    }
                    if self
                        .art
                        .button(
                            ui,
                            center(end - vec2(14., 0.), 24., 24.),
                            "x",
                            "Remove",
                            16.,
                            t.dim,
                        )
                        .clicked()
                    {
                        action = Some((i, 2))
                    }
                    if h.clicked() || h.middle_clicked() {
                        action = Some((i, if h.middle_clicked() { 3 } else { 0 }))
                    }
                    h.on_hover_text(u);
                }
            });
        if let Some((i, act)) = action {
            let u = list[i].clone();
            match act {
                1 => {
                    self.panel(Panel::Edit);
                    self.index = Some(i);
                    self.name = self.data.names.get(&u).cloned().unwrap_or_else(|| host(&u));
                    self.folder = self.data.folders.get(&u).cloned().unwrap_or_default();
                    self.scratch = u;
                }
                2 => {
                    self.dirty = true;
                    match p {
                        Panel::History => self.data.forget_url(&u),
                        Panel::Bookmarks => {
                            self.data.bookmarks.remove(i);
                            self.data.folders.remove(&u);
                        }
                        Panel::Reading => {
                            self.data.reading.remove(i);
                        }
                        _ => {
                            self.downloads.remove(i);
                        }
                    }
                }
                _ if p == Panel::Downloads => {
                    ui.ctx().copy_text(u);
                    self.flash("Download details copied")
                }
                3 => self.open(u, self.tabs[self.active].private),
                _ => self.go(&u),
            }
        }
    }
    fn import_bookmarks(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Bookmarks", &["html", "htm"])
            .pick_file()
        {
            if std::fs::metadata(&path).map_or(true, |m| m.len() > 16 * 1024 * 1024) {
                self.flash("Choose a bookmark file under 16 MB");
                return;
            }
            match std::fs::read_to_string(path) {
                Ok(raw) => {
                    let n = self.data.import(&raw);
                    self.dirty = true;
                    self.flash(&format!("Imported {n} bookmarks"))
                }
                Err(_) => self.flash("Could not read bookmarks"),
            }
        }
    }
}
fn open_folder(path: PathBuf) {
    #[cfg(windows)]
    let tool = "explorer.exe";
    #[cfg(target_os = "linux")]
    let tool = "xdg-open";
    #[cfg(target_os = "macos")]
    let tool = "open";
    if path.is_dir() {
        let _ = std::process::Command::new(tool).arg(path).spawn();
    }
}
