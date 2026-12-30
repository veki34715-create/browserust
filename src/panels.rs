use super::*;
use actions::shortcut_url;
pub(super) fn section(ui: &mut Ui, s: &str) {
    ui.add_space(7.);
    ui.label(RichText::new(s).font(bold(15.)));
}
pub(super) fn hint(ui: &mut Ui, message: &str) {
    ui.label(RichText::new(message).size(12.5).weak());
}
pub(super) fn field(ui: &mut Ui, s: &mut String, hint: &str) -> Response {
    ui.add(
        TextEdit::singleline(s)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(10, 8)),
    )
}
pub(super) fn primary(ui: &mut Ui, s: &str, color: Color32) -> bool {
    ui.add(
        Button::new(RichText::new(s).font(bold(14.)).color(ink_on(color)))
            .fill(color)
            .corner_radius(8),
    )
    .clicked()
}
impl Browser {
    pub(super) fn row(&self, ui: &mut Ui, icon: &str, name: &str, tail: &str) -> bool {
        let t = self.theme();
        let label = key_labels(tail);
        let tail = label.as_ref();
        let (r, h) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
        let h = h.on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        h.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
        if h.hovered() || h.has_focus() {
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
        let t = self.theme();
        let private = self.tabs[self.active].private;
        let compact = r.width() < 100.;
        for (glyph, name, key, mode) in [
            (
                "plus",
                if private {
                    "New regular tab"
                } else {
                    "New tab"
                },
                if private { "Ctrl+N" } else { "Ctrl+T" },
                false,
            ),
            ("hat-glasses", "Private tab", "", true),
        ] {
            let clicked = if compact {
                let (a, _) = u.allocate_exact_size(vec2(38., 32.), Sense::hover());
                self.art.button(&mut u, a, glyph, name, 18., t.fg).clicked()
            } else {
                self.row(&mut u, glyph, name, key)
            };
            if clicked {
                self.open(String::new(), mode);
            }
        }
        u.separator();
        let groups_first = !compact && !self.data.groups.is_empty();
        let available = u.available_height();
        if groups_first {
            ScrollArea::vertical()
                .id_salt("saved-groups")
                .max_height(available * 0.45)
                .auto_shrink([false, true])
                .show(&mut u, |ui| self.rail_groups(ui));
            u.separator();
            hint(&mut u, "Open tabs");
        }
        let max_height = (u.available_height() - if groups_first { 0. } else { 51. }).max(32.);
        ScrollArea::vertical()
            .id_salt("open-tabs")
            .max_height(max_height)
            .auto_shrink([false, false])
            .show(&mut u, |ui| self.tab_list(ui, true));
        if !groups_first {
            u.separator();
            if compact {
                let (area, _) = u.allocate_exact_size(vec2(38., 32.), Sense::hover());
                if self
                    .art
                    .button(&mut u, area, "layers", "Tab groups", 18., t.fg)
                    .clicked()
                {
                    self.panel(Panel::Groups);
                }
            } else {
                self.rail_groups(&mut u);
            }
        }
        if !compact {
            let grip = Rect::from_min_size(r.right_top() - vec2(6., 0.), vec2(6., r.height()));
            let h = ui
                .interact(grip, ui.id().with("rail-resize"), Sense::click_and_drag())
                .on_hover_cursor(CursorIcon::ResizeHorizontal)
                .on_hover_text("Resize sidebar • Double-click to reset");
            if h.hovered() || h.dragged() {
                ui.painter()
                    .rect_filled(center(grip.center(), 2., r.height()), 1., t.accent);
            }
            if h.double_clicked() {
                self.data.rail_width = 210;
                self.dirty = true
            } else if h.dragged()
                && let Some(p) = h.interact_pointer_pos()
            {
                self.data.rail_width = (p.x - r.left() + 3.).round().clamp(172., 350.) as u16;
                self.dirty = true;
            }
        }
    }
    pub fn drawer(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme();
        let p = ui.painter();
        p.rect_filled(r, 0., t.bar);
        p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1_f32, t.line));
        #[cfg(windows)]
        if self.panel == Panel::Extensions && self.extension_header(ui, r) {
            return;
        }
        let (glyph, title) = match self.panel {
            Panel::Menu => ("compass", "Browserust"),
            Panel::Themes => ("palette", "Theme designer"),
            Panel::Extensions => ("puzzle", "Extensions"),
            Panel::Protection => ("shield-check", "Ad blocker"),
            Panel::Vault => ("lock-keyhole", "Password vault"),
            Panel::Bookmarks => ("star", "Bookmarks"),
            Panel::Groups => ("layers", "Tab groups"),
            Panel::History => ("history", "History"),
            Panel::Reading => ("book-open", "Reading list"),
            Panel::Downloads => ("download", "Downloads"),
            Panel::Settings => ("settings", "Settings"),
            Panel::Privacy => ("shield-check", "Privacy"),
            Panel::Tabs => ("panels-top-left", "Search tabs"),
            Panel::TabTools => ("panels-top-left", "Tab options"),
            Panel::Info => ("sliders-horizontal", "Page information"),
            Panel::Personal => ("sliders-horizontal", "Layout and toolbar"),
            Panel::Customize => ("palette", "Customize"),
            Panel::Shortcut => ("link", "Shortcut"),
            Panel::Edit => ("pencil", "Edit bookmark"),
            Panel::Clear => ("trash-2", "Clear data"),
            Panel::Engines => ("search", "Search engine"),
            Panel::Web => return,
        };
        let stacked = !self.panel_stack.is_empty();
        if stacked
            && self
                .art
                .button(
                    ui,
                    center(r.min + vec2(23., 28.), 28., 28.),
                    "chevron-left",
                    "Go back",
                    18.,
                    t.dim,
                )
                .clicked()
        {
            self.back_panel();
            return;
        }
        let p = ui.painter();
        let pos = r.min + vec2(if stacked { 53. } else { 28. }, 28.);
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
            r.width() - 120.,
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
        ui.painter().line_segment(
            [r.min + vec2(16., 54.), r.right_top() + vec2(-16., 54.)],
            Stroke::new(1_f32, t.line),
        );
        let a = Rect::from_min_max(r.min + vec2(17., 65.), r.max - vec2(17., 12.));
        let mut u = ui.new_child(UiBuilder::new().max_rect(a).id_salt(("drawer", title)));
        u.set_clip_rect(a);
        u.spacing_mut().item_spacing.y = 5.;
        let extensions = self.panel == Panel::Extensions;
        if extensions {
            self.extension_tabs(&mut u);
        }
        ScrollArea::vertical()
            .id_salt(("panel-scroll", extensions && self.addons.manage))
            .auto_shrink([false, false])
            .show(&mut u, |ui| {
                ui.set_width(ui.available_width());
                match self.panel {
                    Panel::Menu => self.menu(ui),
                    Panel::Themes => self.theme_designer(ui),
                    Panel::Extensions => self.extensions_panel(ui),
                    Panel::Protection => self.protection_panel(ui),
                    Panel::Vault => self.vault_panel(ui),
                    Panel::Groups => self.group_list(ui),
                    Panel::Tabs => {
                        if self.query_field(ui) {
                            let q = self.query.to_lowercase();
                            if let Some(i) = self.tabs.iter().position(|tab| {
                                art::title(tab).to_lowercase().contains(&q)
                                    || tab.url.to_lowercase().contains(&q)
                            }) {
                                self.select(i);
                                return;
                            }
                        }
                        if self.row(
                            ui,
                            "layers",
                            "Tab groups",
                            &self.data.groups.len().to_string(),
                        ) {
                            self.panel(Panel::Groups);
                            return;
                        }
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
                        if self.row(
                            ui,
                            if self.data.vertical {
                                "panel-top"
                            } else {
                                "panel-left"
                            },
                            if self.data.vertical {
                                "Use horizontal tabs"
                            } else {
                                "Use vertical tabs"
                            },
                            "",
                        ) {
                            self.data.vertical = !self.data.vertical;
                            self.dirty = true;
                            self.scroll_to = true;
                            self.panel(Panel::Web);
                            return;
                        }
                        self.tab_list(ui, false)
                    }
                    Panel::TabTools => self.tab_tools(ui),
                    Panel::Settings => self.settings(ui),
                    Panel::Personal => self.personal(ui),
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
        if private && self.row(ui, "plus", "New regular tab", "Ctrl+N") {
            self.open(String::new(), false)
        }
        if !private && self.row(ui, "plus", "New tab", "Ctrl+T") {
            self.open(String::new(), private)
        }
        if self.row(
            ui,
            "hat-glasses",
            "New private tab",
            if private { "Ctrl+T" } else { "Ctrl+Shift+N" },
        ) {
            self.open(String::new(), true)
        }
        if self.row(ui, "command", "Quick switch", "Ctrl+K") {
            self.panel(Panel::Web);
            self.command(&c, "K", false)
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
            ("layers", "Tab groups", "", Panel::Groups),
            ("puzzle", "Extensions", "", Panel::Extensions),
            ("lock-keyhole", "Password vault", "", Panel::Vault),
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
            if (self.pair.is_some() || self.split_candidate(self.active).is_some())
                && self.row(
                    ui,
                    "columns-2",
                    if self.pair.is_some() {
                        "Exit split view"
                    } else {
                        "Split view"
                    },
                    "Ctrl+Shift+E",
                )
            {
                self.toggle_split(self.active);
                return;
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
        if self.row(ui, "x", "Quit Browserust", "") {
            self.ask_exit();
            ui.ctx().request_repaint();
        }
    }
    fn tab_tools(&mut self, ui: &mut Ui) {
        let i = self.menu_tab;
        if i >= self.tabs.len() {
            self.panel(Panel::Web);
            return;
        }
        if let Some((n, right)) = self.pending_close {
            section(
                ui,
                &format!("Close {n} {}?", if n == 1 { "tab" } else { "tabs" }),
            );
            ui.label("Unsaved work will be lost. Pinned tabs stay open.");
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    self.pending_close = None;
                }
                if primary(ui, "Close tabs", self.theme().accent) {
                    self.select(i);
                    for j in (0..self.tabs.len()).rev() {
                        if (j > i || (!right && j < i)) && !self.tabs[j].pinned {
                            self.close(j)
                        }
                    }
                }
            });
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
            if (self.pair.is_some() || self.split_candidate(i).is_some())
                && self.row(
                    ui,
                    "columns-2",
                    if self.pair.is_some() {
                        "Exit split view"
                    } else if i != self.active {
                        "Split with current tab"
                    } else {
                        "Split with adjacent tab"
                    },
                    "",
                )
            {
                self.toggle_split(i);
                return;
            }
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
        if i != self.active
            && Some(i) != self.partner()
            && self.tabs[i].transfers == 0
            && self.row(ui, "moon", "Unload this tab", "")
        {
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
            let n = self
                .tabs
                .iter()
                .enumerate()
                .filter(|(j, t)| (*j > i || (!only_right && *j < i)) && !t.pinned)
                .count();
            if n > 0 && self.row(ui, "rows-3", s, &n.to_string()) {
                self.pending_close = Some((n, only_right));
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
        let compact = rail && ui.available_width() < 100.;
        let mut positions = vec![];
        let mut dragging = None;
        let partner = self.partner();
        for (i, tab) in self.tabs.iter().enumerate() {
            let name = title(tab);
            if !q.is_empty()
                && !name.to_lowercase().contains(&q)
                && !tab.url.to_lowercase().contains(&q)
            {
                continue;
            }
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            positions.push((i, r));
            let h = ui
                .interact(
                    r,
                    ui.id().with(("rail-tab", tab.id)),
                    if rail {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    },
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            if rail && self.scroll_to && i == self.active {
                h.scroll_to_me(None);
                self.scroll_to = false
            }
            if h.hovered() || h.has_focus() || i == self.active || Some(i) == partner {
                ui.painter().rect_filled(r, 9., t.hover);
            }
            if i == self.active {
                ui.painter().rect_filled(
                    center(r.left_center() + vec2(1.5, 0.), 3., 18.),
                    2.,
                    t.accent,
                );
            }
            if tab.pinned {
                self.art.icon(
                    ui.painter(),
                    "pin",
                    if compact {
                        r.right_top() + vec2(-7., 6.)
                    } else {
                        r.right_center() - vec2(43., 0.)
                    },
                    if compact { 10. } else { 14. },
                    t.dim,
                );
            }
            self.tab_icon(
                ui.painter(),
                tab,
                if compact {
                    r.center()
                } else {
                    r.left_center() + vec2(18., 0.)
                },
            );
            if !compact {
                left(
                    ui.painter(),
                    r.left_center() + vec2(35., 0.),
                    &name,
                    FontId::proportional(13.),
                    t.fg,
                    r.width() - if tab.pinned { 92. } else { 67. },
                );
            }
            if h.middle_clicked()
                || (!compact
                    && self
                        .art
                        .button(
                            ui,
                            center(r.right_center() - vec2(15., 0.), 24., 24.),
                            "x",
                            "Close tab",
                            15.,
                            t.dim,
                        )
                        .clicked())
            {
                self.close(i);
                return;
            }
            if h.clicked() {
                self.select(i);
                return;
            }
            if h.secondary_clicked() {
                self.menu_tab = i;
                self.panel(Panel::TabTools);
                return;
            }
            if rail && (h.dragged() || h.drag_stopped()) {
                dragging = Some((i, h.drag_stopped()));
            }
            h.on_hover_text(if tab.url.is_empty() {
                name
            } else {
                format!("{name}\n{}", tab.url)
            });
        }
        if positions.is_empty() {
            hint(ui, "No open tabs match this search.");
        }
        if let Some((from, stop)) = dragging
            && let Some(pt) = ui.input(|i| i.pointer.interact_pos())
            && let Some((to, rect)) = positions.into_iter().find(|(i, r)| {
                r.expand(3.5).contains(pt) && self.tabs[*i].pinned == self.tabs[from].pinned
            })
            && from != to
        {
            let at = if to < from {
                rect.center_top() - vec2(0., 3.)
            } else {
                rect.center_bottom() + vec2(0., 3.)
            };
            ui.painter()
                .rect_filled(center(at, rect.width(), 2.), 2., t.accent);
            if stop {
                self.move_tab(from, to)
            }
        }
    }
    fn query_field(&mut self, ui: &mut Ui) -> bool {
        let prompt = if self.panel == Panel::Downloads {
            "Search downloads"
        } else {
            "Search by title or address"
        };
        let h = field(ui, &mut self.query, prompt);
        if self.focus_query {
            h.request_focus();
            self.focus_query = false
        }
        h.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
    }
    fn settings(&mut self, ui: &mut Ui) {
        let t = self.theme();
        for (glyph, label, tail, p) in [
            (
                "search",
                "Search engine",
                SEARCH[self.data.search].0,
                Panel::Engines,
            ),
            ("palette", "Appearance and shortcuts", "", Panel::Customize),
            ("puzzle", "Extensions", "", Panel::Extensions),
            ("shield-check", "Privacy and site data", "", Panel::Privacy),
            ("lock-keyhole", "Password vault", "", Panel::Vault),
        ] {
            if self.row(ui, glyph, label, tail) {
                self.panel(p);
                return;
            }
        }
        ui.separator();
        if self.row(ui, "circle-alert", "Report a problem", "GitHub") {
            self.panel(Panel::Web);
            self.open(
                "https://github.com/veki34715-create/browserust/issues/new".into(),
                false,
            );
            return;
        }
        self.default_browser(ui);
        ui.separator();
        self.sign_in_settings(ui);
        ui.separator();
        section(ui, "Startup and home");
        hint(
            ui,
            "Regular tabs are saved on exit. Choose whether to restore them next time. Pins reopen automatically.",
        );
        ui.add_space(3.);
        let save = ui
            .horizontal(|ui| {
                let mut input = ui.new_child(
                    UiBuilder::new()
                        .max_rect(Rect::from_min_size(
                            ui.cursor().min,
                            vec2(ui.available_width() - 69., 36.),
                        ))
                        .layout(Layout::top_down(Align::Min)),
                );
                let h = field(
                    &mut input,
                    &mut self.scratch,
                    "Home URL or blank for new tab",
                );
                ui.advance_cursor_after_rect(h.rect);
                primary(ui, "Save", t.accent)
                    || (h.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            })
            .inner;
        if save {
            if self.scratch.trim().is_empty() {
                self.data.home.clear();
                self.dirty = true;
                self.flash("Home opens a new tab")
            } else if let Some(u) = shortcut_url(&self.scratch) {
                self.data.home = u;
                self.scratch.clone_from(&self.data.home);
                self.dirty = true;
                self.flash("Home page saved")
            } else {
                self.flash("Check the web address")
            }
        }
        ui.add_space(3.);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
        left(
            ui.painter(),
            r.left_center() + vec2(4., 0.),
            "Default page zoom",
            FontId::proportional(13.5),
            t.fg,
            r.width() - 158.,
        );
        let at = r.right_center() - vec2(68., 0.);
        ui.painter().rect_filled(center(at, 132., 32.), 9., t.field);
        for (delta, icon, tip) in [(-10, "minus", "Zoom out"), (10, "plus", "Zoom in")] {
            if self
                .art
                .button(
                    ui,
                    center(at + vec2(delta as f32 * 4.9, 0.), 29., 28.),
                    icon,
                    tip,
                    16.,
                    t.fg,
                )
                .clicked()
            {
                self.data.zoom = (self.data.zoom + delta).clamp(50, 250);
                self.dirty = true;
            }
        }
        text(
            ui.painter(),
            at,
            &format!("{}%", self.data.zoom),
            bold(13.),
            t.fg,
        );
        if ui
            .interact(
                center(at, 62., 28.),
                ui.id().with("reset-default"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Reset to 100%")
            .clicked()
        {
            self.data.zoom = 100;
            self.dirty = true;
        }
        ui.separator();
        section(ui, "Memory saver");
        #[cfg(windows)]
        {
            let mut reduce = !self.data.standard_page_memory;
            if toggle(ui, t, "Reduce memory on active pages", &mut reduce) {
                self.data.standard_page_memory = !reduce;
                self.dirty = true;
            }
            hint(
                ui,
                "Ask WebView2 to release unused memory after loading. Turn this off if pages feel slower.",
            );
        }
        let live = self.tabs.iter().filter(|tab| tab.view.is_some()).count();
        let other = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, tab)| {
                *i != self.active && Some(*i) != self.partner() && tab.view.is_some()
            })
            .count();
        hint(
            ui,
            &format!("Loaded pages   {live}      •      In background   {other}"),
        );
        if other > 0 && self.row(ui, "moon", "Unload background tabs", &other.to_string()) {
            self.sleep_others();
            self.flash("Background tabs unloaded")
        }
        if !self.data.economy {
            let mut automatic = self.data.sleep_on_switch();
            if toggle(ui, t, "Sleep on tab switch", &mut automatic) {
                self.data.retain_background = !automatic;
                if automatic {
                    self.data.keep_running = false;
                    self.data.limit_background = false;
                    self.data.idle_minutes = 0;
                }
                self.dirty = true;
            }
            hint(
                ui,
                "Release inactive pages and reload on return. Pin important tabs to keep their state. Unsaved work and page history may be lost.",
            );
        }
        if !self.data.economy && !self.data.sleep_on_switch() {
            #[cfg(any(windows, target_os = "macos"))]
            {
                let mut saver = !self.data.keep_running;
                if toggle(ui, t, "Pause idle pages", &mut saver) {
                    self.data.keep_running = !saver;
                    self.dirty = true;
                }
                #[cfg(windows)]
                hint(
                    ui,
                    "Immediately pause unpinned silent pages in place. Select one to resume.",
                );
                #[cfg(target_os = "macos")]
                hint(
                    ui,
                    "WebKit schedules inactive pages on supported systems. Applies to new tabs.",
                );
            }
            if toggle(
                ui,
                t,
                "Keep 3 recent tabs ready",
                &mut self.data.limit_background,
            ) {
                self.dirty = true;
            }
            hint(
                ui,
                "Unload older background pages after 30 seconds. Pinned tabs and split views stay open.",
            );
        }
        if toggle(
            ui,
            t,
            "Force unload on every switch",
            &mut self.data.economy,
        ) {
            self.dirty = true;
            if self.data.economy {
                self.sleep_others()
            }
        }
        if !self.data.economy && !self.data.sleep_on_switch() {
            hint(ui, "Unload inactive, unpinned tabs after");
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            ui.painter().rect_filled(r, 9., t.field);
            for (i, (m, s)) in [(0, "Never"), (5, "5 min"), (15, "15 min"), (60, "1 hour")]
                .into_iter()
                .enumerate()
            {
                let w = r.width() / 4.;
                let a = Rect::from_min_size(r.min + vec2(w * i as f32, 0.), vec2(w, r.height()))
                    .shrink(3.);
                let h = ui
                    .interact(a, ui.id().with(("idle", m)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let on = self.data.idle_minutes == m;
                if on || h.hovered() || h.has_focus() {
                    ui.painter()
                        .rect_filled(a, 7., if on { t.accent } else { t.hover });
                }
                text(
                    ui.painter(),
                    a.center(),
                    s,
                    bold(13.),
                    if on { ink_on(t.accent) } else { t.fg },
                );
                if h.clicked() {
                    self.data.idle_minutes = m;
                    self.dirty = true;
                }
            }
        }
        hint(
            ui,
            "Unloading keeps the address but stops playback and discards unsaved work.",
        );
        ui.separator();
        if self.row(
            ui,
            "external-link",
            "Browserust releases",
            env!("CARGO_PKG_VERSION"),
        ) {
            self.open(
                "https://github.com/veki34715-create/browserust/releases".into(),
                self.tabs[self.active].private,
            )
        }
    }
    #[cfg(windows)]
    pub fn unpacked_extensions(&mut self, ui: &mut Ui) {
        let t = self.theme();
        ui.separator();
        section(ui, "Developer folders");
        let mut enabled = !self.data.disable_chrome;
        if toggle(ui, t, "Run Chrome extensions", &mut enabled) {
            self.data.disable_chrome = !enabled;
            self.dirty = true;
            self.flash("Restart to change the extension runtime");
        }
        let mut folders = self.data.developer_folders.unwrap_or(self.data.extensions);
        if enabled && toggle(ui, t, "Load developer folders", &mut folders) {
            if folders && std::fs::create_dir_all(self.root.join("Extensions")).is_err() {
                self.flash("Could not create extension folder");
            } else {
                self.data.developer_folders = Some(folders);
                self.dirty = true;
            }
        }
        hint(
            ui,
            "Developer folders load trusted, unpacked extensions at startup. Restart after changing these settings.",
        );
        if enabled && folders && self.row(ui, "copy", "Copy extension directory", "") {
            ui.ctx()
                .copy_text(self.root.join("Extensions").display().to_string());
            self.flash("Path copied")
        }
    }
    fn privacy(&mut self, ui: &mut Ui) {
        let t = self.theme();
        hint(
            ui,
            "No Browserust account, telemetry or cloud sync. Sites and your OS web engine have their own network settings.",
        );
        if self.row(
            ui,
            "shield-ban",
            "Ad blocker",
            if self.data.protection.disabled {
                "Off"
            } else {
                "On"
            },
        ) {
            self.panel(Panel::Protection)
        }
        if self.row(ui, "lock-keyhole", "Password vault", "Local") {
            self.panel(Panel::Vault)
        }
        ui.separator();
        self.sign_in_settings(ui);
        ui.separator();
        section(ui, "Browsing data");
        self.dirty |= toggle(ui, t, "Pause browsing history", &mut self.data.forget);
        self.dirty |= toggle(
            ui,
            t,
            "Hide search suggestions",
            &mut self.data.no_suggestions,
        );
        hint(
            ui,
            "Suggestions come from your tabs and library. Quick switch stays available.",
        );
        if self.row(ui, "trash-2", "Clear browsing data", "") {
            self.panel(Panel::Clear)
        }
        ui.separator();
        section(ui, "New pages");
        self.dirty |= toggle(
            ui,
            t,
            "Deny new permission requests",
            &mut self.data.deny_permissions,
        );
        self.dirty |= toggle(ui, t, "Disable JavaScript", &mut self.data.disable_scripts);
        if cfg!(windows) {
            self.dirty |= toggle(
                ui,
                t,
                "Allow form autofill in regular tabs",
                &mut self.data.autofill,
            );
        }
        hint(
            ui,
            "Changes apply to new web views. Engine support varies. Previous permission grants may persist.",
        );
        ui.separator();
        if self.row(ui, "hat-glasses", "Open private tab", "Ctrl+Shift+N") {
            self.open(String::new(), true)
        }
        hint(
            ui,
            "Private tabs skip Browserust history, bookmarks, downloads list and session restore. Downloaded files remain on disk.",
        );
    }
    fn clear(&mut self, ui: &mut Ui) {
        let t = self.theme();
        for (target, name, description) in [
            (
                ClearTarget::History,
                "Browsing history",
                "Remove recent URLs and closed tabs. Open tabs, bookmarks and the reading list stay.",
            ),
            (
                ClearTarget::Sites,
                "Cookies and site data",
                "Clearing website storage may sign you out of sites. Open a regular page first.",
            ),
        ] {
            section(ui, name);
            hint(ui, description);
            ui.add_space(4.);
            if self.confirm_clear == Some(target) {
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm_clear = None;
                    }
                    if primary(ui, "Confirm removal", t.accent) {
                        self.confirm_clear = None;
                        match target {
                            ClearTarget::History => {
                                self.data.clear_history();
                                self.closed.clear();
                                self.dirty = true;
                                self.flash("History cleared");
                            }
                            ClearTarget::Sites => {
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
                    }
                });
            } else if ui
                .button(if target == ClearTarget::History {
                    "Clear history"
                } else {
                    "Clear site data"
                })
                .clicked()
            {
                self.confirm_clear = Some(target);
            }
            ui.add_space(7.);
            ui.separator();
        }
    }
    fn custom(&mut self, ui: &mut Ui) {
        let t = self.theme();
        if self.row(ui, "palette", "Theme designer", "") {
            self.panel(Panel::Themes);
        }
        if self.row(ui, "sliders-horizontal", "Layout and toolbar", "") {
            self.panel(Panel::Personal);
        }
        section(ui, "Wallpaper");
        self.gallery(ui);
        ui.separator();
        section(ui, "Appearance");
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
        ui.painter().rect_filled(r, 10., t.field);
        for (i, (light, name, glyph)) in [(false, "Dark", "moon"), (true, "Light", "sun")]
            .into_iter()
            .enumerate()
        {
            let w = r.width() * 0.5;
            let a =
                Rect::from_min_size(r.min + vec2(w * i as f32, 0.), vec2(w, r.height())).shrink(3.);
            let h = ui
                .interact(a, ui.id().with(("theme", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if (self.data.themes.active.is_none() && light == self.data.light) || h.hovered() {
                ui.painter().rect_filled(a, 8., t.hover);
            }
            self.art
                .icon(ui.painter(), glyph, a.center() - vec2(23., 0.), 16., t.fg);
            text(
                ui.painter(),
                a.center() + vec2(11., 0.),
                name,
                bold(13.),
                t.fg,
            );
            if h.clicked() {
                self.data.themes.active = None;
                self.designer = Default::default();
                self.data.light = light;
                self.dirty = true;
            }
        }
        ui.horizontal(|ui| {
            ui.label("Accent");
            ui.add_space(8.);
            for (i, col) in ACCENTS.iter().enumerate() {
                let (r, h) = ui.allocate_exact_size(vec2(32., 34.), Sense::click());
                ui.painter().circle_filled(r.center(), 12., rgb(*col));
                if t.accent == rgb(*col) {
                    self.art
                        .icon(ui.painter(), "check", r.center(), 18., rgb(0x171821))
                }
                if h.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.pick_accent(i);
                    self.dirty = true;
                }
            }
        });
        if toggle(ui, t, "Vertical tabs", &mut self.data.vertical) {
            self.dirty = true;
            self.scroll_to = true;
        }
        self.dirty |= toggle(ui, t, "Bookmarks bar", &mut self.data.bar);
        self.dirty |= toggle(
            ui,
            t,
            "Extra toolbar buttons",
            &mut self.data.show_more_tools,
        );
        self.dirty |= toggle(ui, t, "Reduce motion", &mut self.data.disable_motion);
        ui.separator();
        section(ui, "Start page");
        self.dirty |= toggle(ui, t, "Search only", &mut self.data.clean_home);
        if !self.data.clean_home {
            self.dirty |= toggle(ui, t, "Hide clock and date", &mut self.data.hide_clock);
            if !self.data.hide_clock {
                self.dirty |= toggle(ui, t, "12-hour time", &mut self.data.twelve);
            }
            self.dirty |= toggle(ui, t, "Hide shortcuts", &mut self.data.hide_links);
            if !self.data.hide_links {
                self.dirty |= toggle(ui, t, "Hide shortcut names", &mut self.data.hide_labels);
            }
        }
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
        let start = field(ui, &mut self.name, "Page title");
        if self.focus_query {
            start.request_focus();
            self.focus_query = false
        }
        section(ui, "Address");
        let addr = field(ui, &mut self.scratch, "https://");
        if edit {
            section(ui, "Folder");
            field(ui, &mut self.folder, "Optional folder name");
        } else {
            self.photo_editor(ui);
        }
        ui.add_space(8.);
        ui.horizontal(|ui| {
            if primary(ui, "Save", self.theme().accent)
                || (addr.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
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
                        self.data.aliases.remove(&old);
                        self.data.forget_unused_title(&old);
                        self.data.aliases.insert(url, name);
                        self.panel(Panel::Bookmarks)
                    }
                } else {
                    let links = self.data.shortcuts.as_mut().unwrap();
                    if self.photos.loading() {
                        self.flash("Please wait for the picture to load");
                        return;
                    }
                    self.photos.cache.clear();
                    let link = profile::Link {
                        name,
                        url,
                        photo: std::mem::take(&mut self.photos.draft),
                    };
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
                    self.photos.cache.clear();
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
                if ui.button("Export HTML").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .set_file_name("Browserust-bookmarks.html")
                        .save_file()
                {
                    if std::fs::write(path, self.data.export()).is_ok() {
                        self.flash("Bookmarks exported")
                    } else {
                        self.flash("Export failed")
                    }
                }
            });
            self.dirty |= toggle(ui, t, "Show bookmarks bar", &mut self.data.bar);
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
            if !self.tabs[self.active].url.is_empty()
                && !self.tabs[self.active].private
                && self.row(
                    ui,
                    "book-open",
                    if saved {
                        "Remove current page"
                    } else {
                        "Save current page"
                    },
                    "",
                )
            {
                self.read_later()
            }
        } else if p == Panel::History {
            if self.row(ui, "trash-2", "Clear browsing data", "") {
                self.panel(Panel::Clear);
                return;
            }
        } else if p == Panel::Downloads {
            if self.row(ui, "folder-open", "Open Downloads folder", "")
                && let Some(path) = self.download_folder.clone()
            {
                let _ = std::fs::create_dir_all(&path);
                open_folder(path);
            }
            let private = self.tabs[self.active].private;
            if self.active_downloads.iter().any(|d| d.private == private) {
                section(ui, "Downloading");
                ScrollArea::vertical()
                    .id_salt("live")
                    .max_height(207.)
                    .show(ui, |ui| {
                        for item in self
                            .active_downloads
                            .iter()
                            .filter(|d| d.private == private)
                        {
                            let name = item.path.file_name().unwrap_or_default().to_string_lossy();
                            ui.add(
                                Label::new(RichText::new(name.as_ref()).font(bold(14.))).truncate(),
                            )
                            .on_hover_text(item.path.display().to_string());
                            ui.horizontal(|ui| {
                                if item.total.is_none() {
                                    ui.spinner();
                                }
                                ui.label(RichText::new(item.label()).size(12.5).color(t.dim));
                            });
                            if let Some(total) = item.total {
                                ui.add(
                                    ProgressBar::new(
                                        (item.received as f64 / total as f64).min(0.999) as f32,
                                    )
                                    .desired_height(5.)
                                    .fill(t.accent),
                                );
                            }
                            #[cfg(target_os="linux")]
                            if ui.button("Cancel").clicked() && let Some(dl)=item.handle.as_ref().and_then(|h|h.upgrade()){
                                use webkit2gtk::DownloadExt;
                                dl.cancel();
                            }
                            #[cfg(windows)]
                            if let Some(watch) = self.watchers.iter_mut().find(|w| w.id == item.id)
                            {
                                let done=item.total.is_some_and(|total|item.received>=total);
                                if done {hint(ui,"Check the browser’s security prompt before closing the tab.");}
                                ui.horizontal(|ui| {
                                    let toggle = !done
                                        && ui
                                            .button(if item.paused { "Resume" } else { "Pause" })
                                            .clicked();
                                    if ui
                                        .button("Review")
                                        .on_hover_text("Open WebView2 downloads to check warnings")
                                        .clicked()
                                        && !watch.review()
                                    {
                                        self.notice =
                                            "Open the original tab to review this download.".into();
                                    }
                                    let stop = ui.button("Cancel").clicked();
                                    if toggle || stop {
                                        if !watch.control(stop) {
                                            self.notice = "Download command unavailable".into();
                                        }
                                        ui.ctx().request_repaint();
                                    }
                                });
                            }
                            ui.add_space(6.);
                        }
                    });
            }
            if !self.downloads.is_empty() {
                hint(
                    ui,
                    "Click a CRX to review it. Use the puzzle icon for ZIP or XPI extensions. Click other files to copy their path.",
                )
            }
        }
        let enter = self.query_field(ui);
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
                            .page_name(u)
                            .is_some_and(|s| s.to_lowercase().contains(&q)))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if indices.is_empty()
            && p == Panel::Downloads
            && q.is_empty()
            && self
                .active_downloads
                .iter()
                .any(|d| d.private == self.tabs[self.active].private)
        {
            return;
        }
        if indices.is_empty() {
            ui.add_space(26.);
            let (glyph, title, note) = if !q.is_empty() {
                ("search", "No matches", "Try another title or address.")
            } else {
                match p {
                    Panel::History if self.data.forget => (
                        "pause",
                        "History is paused",
                        "Turn history back on in Privacy.",
                    ),
                    Panel::History => (
                        "history",
                        "No recent pages",
                        "Sites you visit in regular tabs will appear here.",
                    ),
                    Panel::Reading => (
                        "book-open",
                        "Your reading list is empty",
                        "Open a page and choose Save current page to keep it here.",
                    ),
                    Panel::Bookmarks => (
                        "star",
                        "Keep your favorite pages here",
                        "Click the star in the address bar or import a bookmarks file.",
                    ),
                    _ => (
                        "download",
                        "No downloads yet",
                        "Completed downloads will appear here during this session.",
                    ),
                }
            };
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(52., 52.), Sense::hover());
                ui.painter().circle_filled(r.center(), 26., t.field);
                self.art.icon(
                    ui.painter(),
                    glyph,
                    r.center(),
                    23.,
                    if self.data.light { t.fg } else { t.accent },
                );
                ui.add_space(6.);
                ui.label(RichText::new(title).font(bold(15.)));
                hint(ui, note);
            });
            return;
        }
        let mut action = enter.then_some((indices[0], 0));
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
                    let extension = p == Panel::Downloads && addons::archive(u);
                    let w = r.width()
                        - if p == Panel::Downloads {
                            if extension { 163. } else { 133. }
                        } else if bookmarks || extension {
                            103.
                        } else {
                            72.
                        };
                    if p == Panel::Downloads {
                        self.art
                            .icon(ui.painter(), "download", pt + vec2(15., 0.), 18., t.dim)
                    } else {
                        self.art
                            .mark(ui.painter(), u, pt + vec2(15., 0.), 18., t.dim)
                    }
                    let title = self.data.page_name(u).cloned().unwrap_or_else(|| {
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
                    let detail = self
                        .download_sizes
                        .get(u)
                        .filter(|_| p == Panel::Downloads)
                        .map(|n| format!("{}  ·  {}", downloads::size(n.size), u));
                    if p == Panel::Downloads
                        && self
                            .art
                            .button(
                                ui,
                                center(
                                    end - vec2(if extension { 103. } else { 74. }, 0.),
                                    24.,
                                    24.,
                                ),
                                "trash-2",
                                "Delete file from disk",
                                16.,
                                t.dim,
                            )
                            .clicked()
                    {
                        action = Some((i, 6));
                    }
                    if p == Panel::Downloads
                        && self
                            .art
                            .button(
                                ui,
                                center(end - vec2(if extension { 73. } else { 44. }, 0.), 24., 24.),
                                "folder-open",
                                "Show in folder",
                                17.,
                                t.dim,
                            )
                            .clicked()
                    {
                        action = Some((i, 5))
                    }
                    left(
                        ui.painter(),
                        pt + vec2(33., 10.),
                        detail.as_deref().unwrap_or(u),
                        FontId::proportional(12.),
                        t.dim,
                        w,
                    );
                    if extension
                        && self
                            .art
                            .button(
                                ui,
                                center(end - vec2(44., 0.), 24., 24.),
                                "puzzle",
                                "Review extension",
                                17.,
                                t.accent,
                            )
                            .clicked()
                    {
                        action = Some((i, 4))
                    }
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
                            if p == Panel::Downloads {
                                "Remove from list"
                            } else {
                                "Remove"
                            },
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
                    self.name = self.data.page_name(&u).cloned().unwrap_or_else(|| host(&u));
                    self.folder = self.data.folders.get(&u).cloned().unwrap_or_default();
                    self.scratch = u;
                }
                2 => {
                    self.dirty = true;
                    match p {
                        Panel::History => self.data.forget_url(&u),
                        Panel::Bookmarks => {
                            self.data.remove_bookmark(&u);
                        }
                        Panel::Reading => {
                            self.data.remove_reading(&u);
                        }
                        _ => {
                            self.download_sizes.remove(&u);
                            self.downloads.remove(i);
                        }
                    }
                }
                #[cfg(windows)]
                0 if p == Panel::Downloads
                    && std::path::Path::new(&u)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("crx")) =>
                {
                    self.review_file(ui.ctx(), std::path::Path::new(&u));
                }
                6 if p == Panel::Downloads => {
                    let path = std::path::Path::new(&u);
                    if rfd::MessageDialog::new()
                        .set_title("Delete downloaded file?")
                        .set_description(format!("Permanently delete this file from disk?\n\n{u}"))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .set_level(rfd::MessageLevel::Warning)
                        .show()
                        == rfd::MessageDialogResult::Yes
                    {
                        if self
                            .download_sizes
                            .get(&u)
                            .is_some_and(|stamp| stamp.delete(path))
                        {
                            self.downloads.remove(i);
                            self.download_sizes.remove(&u);
                            self.flash("File deleted");
                        } else {
                            self.notice="Could not delete the file. Check whether it changed, moved or is in use.".into();
                        }
                    }
                }
                5 if p == Panel::Downloads => {
                    if let Some(dir) = std::path::Path::new(&u).parent() {
                        open_folder(dir.to_owned());
                    }
                }
                4 if p == Panel::Downloads => self.review_file(ui.ctx(), std::path::Path::new(&u)),
                _ if p == Panel::Downloads => {
                    ui.ctx().copy_text(u);
                    self.flash("Download details copied")
                }
                3 => self.background(u),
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
