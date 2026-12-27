use super::*;
use chrono::{Local, Timelike};
const INK: Color32 = Color32::from_rgb(21, 22, 29);

fn resize(ui: &mut Ui, r: Rect) {
    use ResizeDirection::*;
    let (x, y) = (r.center().x, r.center().y);
    for (dir, at, w, h, cursor) in [
        (
            North,
            pos2(x, r.top()),
            r.width(),
            8.,
            CursorIcon::ResizeVertical,
        ),
        (
            East,
            pos2(r.right(), y),
            8.,
            r.height(),
            CursorIcon::ResizeHorizontal,
        ),
        (
            South,
            pos2(x, r.bottom()),
            r.width(),
            8.,
            CursorIcon::ResizeVertical,
        ),
        (
            West,
            pos2(r.left(), y),
            8.,
            r.height(),
            CursorIcon::ResizeHorizontal,
        ),
        (NorthWest, r.left_top(), 16., 16., CursorIcon::ResizeNwSe),
        (NorthEast, r.right_top(), 16., 16., CursorIcon::ResizeNeSw),
        (SouthWest, r.left_bottom(), 16., 16., CursorIcon::ResizeNeSw),
        (
            SouthEast,
            r.right_bottom(),
            16.,
            16.,
            CursorIcon::ResizeNwSe,
        ),
    ] {
        let id = ui.auto_id_with("border");
        ui.skip_ahead_auto_ids(1);
        let hit = ui
            .interact(center(at, w, h), id, Sense::drag())
            .on_hover_cursor(cursor);
        if hit.drag_started() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(dir))
        }
    }
}
impl Browser {
    pub fn draw(&mut self, c: &Context) -> Rect {
        let t = self.theme();
        let mut v = if self.data.light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.panel_fill = t.bar;
        v.extreme_bg_color = t.field;
        v.override_text_color = Some(t.fg);
        v.weak_text_color = Some(t.dim);
        v.selection.bg_fill = rgb(0x4562a1);
        v.widgets.inactive.weak_bg_fill = t.hover;
        v.widgets.inactive.bg_fill = t.hover;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.hovered.weak_bg_fill = t.line;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, t.line);
        v.widgets.inactive.bg_stroke = Stroke::new(1_f32, t.line);
        v.widgets.active.bg_stroke = Stroke::new(1_f32, t.accent);
        c.set_visuals(v);
        c.style_mut(|s| {
            s.spacing.button_padding = vec2(12., 7.);
            s.spacing.item_spacing = vec2(7., 7.);
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(14.));
            s.text_styles.insert(TextStyle::Button, bold(13.));
        });
        self.keys(c);
        let mut page = Rect::NOTHING;
        CentralPanel::default()
            .frame(Frame::new().fill(t.top))
            .show(c, |ui| {
                let screen = ui.max_rect();
                let maximized = c.input(|i| i.viewport().maximized.unwrap_or(false));
                let border = cfg!(windows) && !self.fullscreen && !maximized;
                let mut r = if border { screen.shrink(4.) } else { screen };
                let tabbar = Rect::from_min_size(r.min, vec2(r.width(), 40.));
                self.strip(ui, tabbar, maximized);
                r.min.y += 40.;
                let tools = Rect::from_min_size(r.min, vec2(r.width(), 48.));
                self.tools(ui, tools);
                r.min.y += 48.;
                if self.data.bar {
                    let area = Rect::from_min_size(r.min, vec2(r.width(), 32.));
                    self.bookmark_bar(ui, area);
                    r.min.y += 32.;
                }
                if self.find.is_some() {
                    self.find_row(ui, r);
                    r.min.y += 42.;
                }
                if self
                    .toast
                    .as_ref()
                    .is_some_and(|(_, start)| start.elapsed() >= Duration::from_secs(3))
                {
                    self.toast = None
                }
                if self.toast.is_some() || !self.notice.is_empty() {
                    let row = Rect::from_min_size(r.min, vec2(r.width(), 32.));
                    ui.painter().rect_filled(row, 0., t.hover);
                    let message = if !self.notice.is_empty() {
                        &self.notice
                    } else {
                        &self.toast.as_ref().unwrap().0
                    };
                    left(
                        ui.painter(),
                        row.left_center() + vec2(16., 0.),
                        message,
                        bold(13.),
                        t.fg,
                        row.width() - 60.,
                    );
                    if self
                        .art
                        .button(
                            ui,
                            center(row.right_center() - vec2(18., 0.), 26., 26.),
                            "x",
                            "Dismiss",
                            16.,
                            t.dim,
                        )
                        .clicked()
                    {
                        self.toast = None;
                        self.notice.clear()
                    }
                    if let Some((_, started)) = &self.toast {
                        c.request_repaint_after(
                            Duration::from_secs(3).saturating_sub(started.elapsed()),
                        )
                    }
                    r.min.y += 32.;
                }
                if self.data.vertical && r.width() > 860. {
                    let rail = Rect::from_min_size(r.min, vec2(210., r.height()));
                    self.rail(ui, rail);
                    r.min.x += 210.;
                }
                let drawer = if self.panel != Panel::Web {
                    let w = if self.panel == Panel::Menu {
                        315.
                    } else {
                        362.
                    };
                    r.max.x -= w;
                    Some(Rect::from_min_size(r.right_top(), vec2(w, r.height())))
                } else {
                    None
                };
                let mut body = ui.new_child(UiBuilder::new().max_rect(r).id_salt("body"));
                body.set_clip_rect(r);
                let tab = &self.tabs[self.active];
                if tab.url.is_empty() {
                    self.home(&mut body, r)
                } else if tab.failed {
                    text(
                        body.painter(),
                        r.center(),
                        "This page could not be opened",
                        bold(18.),
                        t.fg,
                    );
                    if body
                        .place(
                            center(r.center() + vec2(0., 44.), 100., 32.),
                            Button::new("Try again"),
                        )
                        .clicked()
                    {
                        self.tabs[self.active].failed = false
                    }
                } else {
                    page = r;
                    if tab.busy {
                        ui.painter().rect_filled(
                            Rect::from_min_size(r.min - vec2(0., 2.), vec2(r.width() * 0.42, 2.)),
                            0.,
                            t.accent,
                        );
                    }
                }
                if let Some(d) = drawer {
                    self.drawer(ui, d)
                }
                if self.suggest {
                    self.show_suggestions(ui, tools, r)
                }
                if border {
                    resize(ui, screen)
                }
            });
        if page.is_negative() { Rect::ZERO } else { page }
    }
    fn strip(&mut self, ui: &mut Ui, r: Rect, maximized: bool) {
        let t = self.theme();
        let c = ui.ctx().clone();
        let y = r.center().y;
        let mut end = r.right();
        if cfg!(windows) && !self.fullscreen {
            for (glyph, tip, cmd) in [
                ("x", "Close window", ViewportCommand::Close),
                (
                    if maximized { "copy" } else { "square" },
                    "Maximize or restore",
                    ViewportCommand::Maximized(!maximized),
                ),
                ("minus", "Minimize", ViewportCommand::Minimized(true)),
            ] {
                let rect = center(pos2(end - 22., y), 44., 36.);
                if self.art.button(ui, rect, glyph, tip, 15., t.fg).clicked() {
                    c.send_viewport_cmd(cmd)
                }
                end -= 44.;
            }
            end -= 10.;
        }
        if self.fullscreen {
            if self
                .art
                .button(
                    ui,
                    center(pos2(end - 20., y), 32., 32.),
                    "minimize",
                    "Exit full screen",
                    17.,
                    t.fg,
                )
                .clicked()
            {
                self.command(&c, "F11", false)
            }
            end -= 40.;
        }
        if self
            .art
            .button(
                ui,
                center(pos2(r.left() + 20., y), 32., 30.),
                "chevron-down",
                "Search tabs  Ctrl+Shift+A",
                19.,
                t.dim,
            )
            .clicked()
        {
            self.panel(Panel::Tabs)
        }
        let start = r.left() + 42.;
        let mut next = start;
        if self.data.vertical && r.width() > 860. {
            ui.painter().image(
                self.logo.id(),
                center(pos2(start + 12., y), 24., 24.),
                UV,
                WHITE,
            );
            left(
                ui.painter(),
                pos2(start + 30., y),
                "Browserust",
                bold(15.),
                t.fg,
                125.,
            );
            next += 150.;
        } else {
            let n = self.tabs.len();
            let avail = (end - start - 95.).max(130.);
            let width = (avail / n as f32).clamp(115., 234.);
            let cap = (avail / width).floor().max(1.) as usize;
            let begin = (self.active + 1).saturating_sub(cap);
            let mut selection = None;
            let mut close = None;
            let mut drag = None;
            let mut options = None;
            for i in begin..(begin + cap).min(n) {
                let tab = &self.tabs[i];
                let active = i == self.active;
                let w = if tab.pinned { 50. } else { width };
                let rect = Rect::from_min_size(pos2(next, r.top() + 4.), vec2(w - 2., 36.));
                let hit = ui
                    .interact(rect, ui.id().with(("tab", tab.id)), Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if active || hit.hovered() {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius {
                            nw: 10,
                            ne: 10,
                            sw: 0,
                            se: 0,
                        },
                        if active { t.bar } else { t.hover },
                    );
                }
                if !active && !hit.hovered() {
                    ui.painter().line_segment(
                        [
                            rect.right_center() - vec2(0., 9.),
                            rect.right_center() + vec2(0., 9.),
                        ],
                        Stroke::new(1_f32, t.line),
                    );
                }
                let icon = if tab.pinned {
                    rect.center()
                } else {
                    rect.left_center() + vec2(20., 0.)
                };
                self.tab_icon(ui.painter(), tab, icon);
                if !tab.pinned {
                    left(
                        ui.painter(),
                        rect.left_center() + vec2(37., 0.),
                        &title(tab),
                        FontId::proportional(13.),
                        if active { t.fg } else { t.dim },
                        w - 72.,
                    );
                    if self
                        .art
                        .button(
                            ui,
                            center(rect.right_center() - vec2(17., 0.), 22., 22.),
                            "x",
                            &format!("Close tab {}", i + 1),
                            14.,
                            t.dim,
                        )
                        .clicked()
                    {
                        close = Some(i)
                    }
                }
                if hit.middle_clicked() {
                    close = Some(i)
                }
                if hit.secondary_clicked() {
                    options = Some(i)
                }
                if hit.clicked() {
                    selection = Some(i)
                }
                if hit.dragged() {
                    let delta = hit.drag_delta().x;
                    if delta.abs() > w * 0.55 {
                        let j = if delta > 0. {
                            i + 1
                        } else {
                            i.saturating_sub(1)
                        };
                        if self.tabs.get(j).is_some_and(|v| v.pinned == tab.pinned) {
                            drag = Some((i, j))
                        }
                    }
                }
                hit.on_hover_text(format!("{}\n{}", title(tab), tab.url));
                next += w;
            }
            if let Some(i) = close {
                self.close(i)
            } else if let Some(i) = selection {
                self.select(i)
            } else if let Some(i) = options {
                self.menu_tab = i;
                self.panel(Panel::TabTools)
            }
            if let Some((i, j)) = drag {
                self.move_tab(i, j)
            }
        }
        if self
            .art
            .button(
                ui,
                center(pos2(next + 18., y + 1.), 30., 30.),
                "plus",
                "New tab  Ctrl+T",
                19.,
                t.dim,
            )
            .clicked()
        {
            self.open(String::new(), self.tabs[self.active].private)
        }
        let blank = Rect::from_min_max(pos2(next + 36., r.top()), pos2(end, r.bottom()));
        let response = ui.interact(blank, ui.id().with("drag"), Sense::click_and_drag());
        if response.double_clicked() {
            c.send_viewport_cmd(ViewportCommand::Maximized(!maximized))
        }
        if response.drag_started() {
            c.send_viewport_cmd(ViewportCommand::StartDrag)
        }
    }
    pub fn tab_icon(&self, p: &Painter, tab: &Tab, pos: Pos2) {
        let t = self.theme();
        let icon = if tab.private {
            "hat-glasses"
        } else if tab.muted {
            "volume-x"
        } else if tab.busy {
            "refresh-cw"
        } else if tab.pinned {
            "pin"
        } else if tab.view.is_none() && !tab.url.is_empty() {
            "moon"
        } else {
            ""
        };
        if !icon.is_empty() {
            self.art.icon(
                p,
                icon,
                pos,
                17.,
                if tab.private { rgb(0xb997ff) } else { t.accent },
            )
        } else if tab.url.is_empty() {
            p.image(self.logo.id(), center(pos, 22., 22.), UV, WHITE);
        } else {
            self.art.mark(p, &tab.url, pos, 17., t.dim)
        }
    }
    fn tools(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme();
        let c = ui.ctx().clone();
        ui.painter().rect_filled(r, 0., t.bar);
        let mut x = r.left() + 7.;
        let y = r.center().y;
        let busy = self.tabs[self.active].busy;
        for (s, tip, cmd) in [
            ("arrow-left", "Back", "Back"),
            ("arrow-right", "Forward", "Forward"),
            if busy {
                ("x", "Stop", "Stop")
            } else {
                ("rotate-cw", "Reload", "R")
            },
            ("house", "Home", "Home"),
        ] {
            let view = &self.tabs[self.active].view;
            let available = match cmd {
                "Back" => {
                    self.panel != Panel::Web
                        || view
                            .as_ref()
                            .is_some_and(|v| v.can_go_back().unwrap_or(true))
                }
                "Forward" => view
                    .as_ref()
                    .is_some_and(|v| v.can_go_forward().unwrap_or(true)),
                "R" => !self.tabs[self.active].url.is_empty(),
                _ => true,
            };
            let hit = self.art.button(
                ui,
                center(pos2(x + 16., y), 32., 32.),
                s,
                tip,
                18.,
                if available {
                    t.fg
                } else {
                    t.dim.gamma_multiply(0.44)
                },
            );
            if hit.clicked() && available {
                if cmd == "Home" {
                    if self.data.home.is_empty() {
                        self.open(String::new(), self.tabs[self.active].private)
                    } else {
                        self.go(&self.data.home.clone())
                    }
                } else {
                    self.command(&c, cmd, false)
                }
            }
            x += 35.;
        }
        let mut end = r.right() - 6.;
        for (name, tip, panel) in [
            ("ellipsis", "Browser menu", Panel::Menu),
            ("panel-right", "Bookmarks", Panel::Bookmarks),
            ("download", "Downloads  Ctrl+J", Panel::Downloads),
            ("history", "History  Ctrl+H", Panel::History),
            ("book-open", "Reading list", Panel::Reading),
        ] {
            if self
                .art
                .button(
                    ui,
                    center(pos2(end - 17., y), 32., 32.),
                    name,
                    tip,
                    if name == "ellipsis" { 21. } else { 18. },
                    if self.panel == panel { t.accent } else { t.fg },
                )
                .clicked()
            {
                self.panel(panel)
            }
            end -= 36.;
        }
        let field = Rect::from_min_max(pos2(x + 4., y - 17.), pos2(end - 7., y + 17.));
        let p = ui.painter().clone();
        p.rect_filled(field, 18., t.field);
        if self.editing {
            p.rect_stroke(
                field,
                18.,
                Stroke::new(1.3_f32, t.accent),
                StrokeKind::Inside,
            );
        }
        let tab = &self.tabs[self.active];
        let icon = if tab.private {
            "hat-glasses"
        } else if tab.url.is_empty() || self.editing {
            "search"
        } else if tab.url.starts_with("https://") {
            "lock-keyhole"
        } else {
            "circle-alert"
        };
        let start_icon = self.art.button(
            ui,
            center(field.left_center() + vec2(19., 0.), 26., 26.),
            icon,
            "Page information",
            16.,
            if tab.private { rgb(0xab85fa) } else { t.dim },
        );
        let marked = self.data.bookmarks.contains(&tab.url);
        let star = self.art.button(
            ui,
            center(field.right_center() - vec2(19., 0.), 26., 26.),
            "star",
            "Bookmark  Ctrl+D",
            18.,
            if marked { t.accent } else { t.dim },
        );
        let copy = self.art.button(
            ui,
            center(field.right_center() - vec2(49., 0.), 26., 26.),
            "copy",
            "Copy address",
            15.,
            t.dim,
        );
        if copy.clicked() && !tab.url.is_empty() {
            c.copy_text(tab.url.clone());
            self.flash("Address copied")
        }
        if star.clicked() {
            self.bookmark()
        }
        if start_icon.clicked() {
            if self.tabs[self.active].url.is_empty() {
                self.focus = true
            } else {
                self.panel(Panel::Info)
            }
        }
        let mut edit = field.shrink2(vec2(34., 3.));
        edit.max.x -= 31.;
        let mut sub = ui.new_child(
            UiBuilder::new()
                .max_rect(edit)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let mut out = TextEdit::singleline(&mut self.address)
            .id_salt("address")
            .hint_text("Search or enter an address")
            .font(FontId::proportional(14.))
            .margin(Margin::ZERO)
            .frame(false)
            .desired_width(edit.width())
            .show(&mut sub);
        let response = out.response;
        if self.focus || response.gained_focus() {
            self.focus = false;
            response.request_focus();
            out.state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(self.address.chars().count()),
                )));
            out.state.store(&c, response.id);
        }
        self.editing = response.has_focus();
        if response.changed() {
            self.suggestion = None;
            self.suggest = !self.suggestions().is_empty();
        }
        if self.suggest {
            let n = self.suggestions().len();
            if n > 0 {
                if c.input(|i| i.key_pressed(Key::ArrowDown)) {
                    self.suggestion = Some(self.suggestion.map_or(0, |i| (i + 1) % n))
                }
                if c.input(|i| i.key_pressed(Key::ArrowUp)) {
                    self.suggestion = Some(self.suggestion.map_or(n - 1, |i| (i + n - 1) % n))
                }
            }
        }
        if response.lost_focus() && c.input(|i| i.key_pressed(Key::Enter)) {
            let url = self
                .suggestion
                .and_then(|i| self.suggestions().get(i).cloned())
                .unwrap_or_else(|| self.address.clone());
            self.go(&url)
        } else if !self.editing && !self.suggest {
            self.address.clone_from(&self.tabs[self.active].url)
        }
    }
    fn show_suggestions(&mut self, ui: &mut Ui, tools: Rect, body: Rect) {
        let t = self.theme();
        let items = self.suggestions();
        let box_rect = Rect::from_min_size(
            pos2(tools.left() + 150., tools.bottom()),
            vec2(tools.width() - 340., items.len() as f32 * 39. + 12.),
        );
        let p = ui.painter().clone();
        p.rect_filled(body, 0., Color32::from_black_alpha(85));
        p.rect_filled(box_rect, 12., t.bar);
        p.rect_stroke(
            box_rect,
            12.,
            Stroke::new(1_f32, t.line),
            StrokeKind::Inside,
        );
        for (i, u) in items.iter().enumerate() {
            let rect = Rect::from_min_size(
                box_rect.min + vec2(6., 6. + i as f32 * 39.),
                vec2(box_rect.width() - 12., 38.),
            );
            let hit = ui.interact(rect, ui.id().with(("suggest", i)), Sense::click());
            if hit.hovered() || self.suggestion == Some(i) {
                p.rect_filled(rect, 7., t.hover);
            }
            self.art
                .mark(&p, u, rect.left_center() + vec2(16., 0.), 17., t.dim);
            left(
                &p,
                rect.left_center() + vec2(34., 0.),
                u,
                FontId::proportional(14.),
                t.fg,
                rect.width() - 48.,
            );
            if hit.clicked() {
                self.go(u)
            }
        }
        if !self.editing
            && !ui.input(|i| {
                i.pointer
                    .interact_pos()
                    .is_some_and(|p| box_rect.contains(p))
                    && i.pointer.any_down()
            })
        {
            self.suggest = false
        }
    }
    fn bookmark_bar(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme();
        ui.painter().rect_filled(r, 0., t.bar);
        let mut x = r.left() + 12.;
        if self
            .art
            .button(
                ui,
                center(pos2(x + 12., r.center().y), 25., 25.),
                "folder",
                "All bookmarks",
                17.,
                t.dim,
            )
            .clicked()
        {
            self.panel(Panel::Bookmarks)
        }
        x += 36.;
        if self.data.bookmarks.is_empty() {
            left(
                ui.painter(),
                pos2(x, r.center().y),
                "Use the star to add a bookmark",
                FontId::proportional(13.),
                t.dim,
                r.width() - 60.,
            );
        }
        for (i, url) in self
            .data
            .bookmarks
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .enumerate()
        {
            if x + 137. > r.right() {
                break;
            }
            let a = center(pos2(x + 67., r.center().y), 134., 26.);
            let h = ui
                .interact(a, ui.id().with(("fav", i)), Sense::click())
                .on_hover_text(url);
            if h.hovered() {
                ui.painter().rect_filled(a, 5., t.hover);
            }
            self.art.mark(
                ui.painter(),
                url,
                a.left_center() + vec2(12., 0.),
                16.,
                t.dim,
            );
            left(
                ui.painter(),
                a.left_center() + vec2(25., 0.),
                self.data.names.get(url).unwrap_or(&host(url)),
                FontId::proportional(13.),
                t.fg,
                104.,
            );
            if h.clicked() {
                self.go(url)
            } else if h.middle_clicked() {
                self.open(url.clone(), self.tabs[self.active].private)
            }
            x += 138.;
        }
    }
    fn find_row(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme();
        let y = r.top() + 21.;
        let a = center(pos2(r.right() - 248., y), 265., 28.);
        ui.painter()
            .rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 42.)), 0., t.bar);
        let h = ui.place(
            a,
            TextEdit::singleline(self.find.as_mut().unwrap())
                .hint_text("Find on page")
                .desired_width(a.width()),
        );
        if self.focus_find {
            h.request_focus();
            self.focus_find = false
        }
        if h.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.find_text(ui.input(|i| i.modifiers.shift));
            h.request_focus()
        }
        for (i, (k, tip)) in [
            ("chevron-up", "Previous"),
            ("chevron-down", "Next"),
            ("x", "Close find"),
        ]
        .into_iter()
        .enumerate()
        {
            if self
                .art
                .button(
                    ui,
                    center(pos2(r.right() - 92. + i as f32 * 34., y), 28., 28.),
                    k,
                    tip,
                    17.,
                    t.fg,
                )
                .clicked()
            {
                if i == 2 {
                    self.find = None
                } else {
                    self.find_text(i == 0)
                }
            }
        }
    }
    fn home(&mut self, ui: &mut Ui, r: Rect) {
        let private = self.tabs[self.active].private;
        self.wallpaper(ui, r);
        let p = ui.painter().clone();
        if private {
            p.rect_filled(r, 0., Color32::from_rgba_unmultiplied(35, 12, 70, 153));
        }
        let fg = if self.data.plain {
            self.theme().fg
        } else {
            WHITE
        };
        let compact = r.height() < 490. || r.width() < 510.;
        let middle = r.center().x;
        let y = r.top() + r.height() * if self.data.hide_clock { 0.39 } else { 0.43 };
        let small = r.height() < 370.;
        if private {
            self.art
                .icon(&p, "hat-glasses", pos2(middle, y - 112.), 36., fg);
            text(&p, pos2(middle, y - 74.), "Private browsing", bold(26.), fg);
            text(
                &p,
                pos2(middle, y - 48.),
                "History and tabs stay out of your profile.",
                FontId::proportional(14.),
                fg,
            )
        } else if !self.data.hide_clock {
            let now = Local::now();
            let time = now
                .format(if self.data.twelve {
                    "%-I:%M %p"
                } else {
                    "%H:%M"
                })
                .to_string();
            let size = if small {
                48.
            } else if compact {
                64.
            } else if self.data.twelve {
                76.
            } else {
                94.
            };
            text(
                &p,
                pos2(
                    middle,
                    y - if small {
                        88.
                    } else if compact {
                        103.
                    } else {
                        136.
                    },
                ),
                &time,
                FontId::new(size, FontFamily::Name("clock".into())),
                fg,
            );
            text(
                &p,
                pos2(middle, y - if compact { 54. } else { 69. }),
                &now.format("%A, %B %-d").to_string(),
                FontId::proportional(if compact { 15. } else { 18. }),
                fg,
            );
            ui.ctx()
                .request_repaint_after(Duration::from_secs((60 - now.second()) as u64));
        }
        let width = (r.width() - 46.).min(646.);
        let field = center(pos2(middle, y), width, if compact { 48. } else { 56. });
        for i in (1..=5).rev() {
            p.rect_filled(
                field.translate(vec2(0., 4.)).expand(i as f32 * 2.),
                36.,
                Color32::from_black_alpha(6),
            );
        }
        p.rect_filled(field, 32., WHITE);
        let (engine, base) = SEARCH[self.data.search];
        let picker = ui
            .interact(
                center(field.left_center() + vec2(36., 0.), 60., 42.),
                ui.id().with("pick"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Change search engine");
        self.art
            .mark(&p, base, field.left_center() + vec2(29., 0.), 24., INK);
        self.art.icon(
            &p,
            "chevron-down",
            field.left_center() + vec2(51., 0.),
            13.,
            rgb(0x626470),
        );
        if picker.clicked() {
            self.panel(Panel::Engines)
        }
        p.line_segment(
            [
                field.left_center() + vec2(66., -10.),
                field.left_center() + vec2(66., 10.),
            ],
            Stroke::new(1_f32, rgb(0xdcdde1)),
        );
        let submit = self.art.button(
            ui,
            center(field.right_center() - vec2(29., 0.), 36., 36.),
            "search",
            "Search",
            20.,
            INK,
        );
        let mut edit = field.shrink2(vec2(82., 6.));
        edit.max.x += 30.;
        let mut sub = ui.new_child(
            UiBuilder::new()
                .max_rect(edit)
                .layout(Layout::left_to_right(Align::Center)),
        );
        sub.visuals_mut().text_cursor.stroke.color = INK;
        let input = TextEdit::singleline(&mut self.home_input)
            .id_salt("home-search")
            .hint_text(
                RichText::new(if r.width() > 520. {
                    format!("Search {engine} or enter address")
                } else {
                    "Search".into()
                })
                .color(rgb(0x646673)),
            )
            .font(FontId::proportional(16.))
            .text_color(INK)
            .frame(false)
            .margin(Margin::ZERO)
            .desired_width(edit.width())
            .show(&mut sub)
            .response;
        if (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) || submit.clicked() {
            if !self.home_input.is_empty() {
                self.go(&self.home_input.clone())
            } else {
                input.request_focus()
            }
        }
        if !self.data.hide_links && !private {
            let links = self.data.shortcuts.clone().unwrap_or_default();
            let n = (links.len() + 1).min(9);
            let step = (width / n as f32).min(94.);
            let radius = if compact { 20. } else { 25. };
            for i in 0..n {
                let pos = pos2(
                    middle + step * (i as f32 - (n - 1) as f32 / 2.),
                    y + if compact { 68. } else { 89. },
                );
                let a = center(
                    pos + vec2(0., 7.),
                    step - 3.,
                    if compact { 66. } else { 82. },
                );
                let add = i == n - 1;
                let h = ui
                    .interact(a, ui.id().with(("quick", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let color = if h.hovered() {
                    rgb(0x454764)
                } else {
                    Color32::from_rgba_unmultiplied(24, 24, 44, 219)
                };
                p.circle_filled(pos, radius, color);
                p.circle_stroke(
                    pos,
                    radius,
                    Stroke::new(1_f32, Color32::from_white_alpha(48)),
                );
                if add {
                    self.art.icon(&p, "plus", pos, 23., WHITE)
                } else {
                    self.art.mark(&p, &links[i].url, pos, radius * 1.04, WHITE)
                }
                if step >= 60. {
                    let name = if add { "Add shortcut" } else { &links[i].name };
                    let f = bold(if compact { 12. } else { 13. });
                    let mut job = egui::text::LayoutJob::simple_singleline(name.into(), f, fg);
                    job.wrap.max_width = step - 3.;
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    let g = p.layout_job(job);
                    let origin = pos + vec2(-g.size().x / 2., radius + 7.);
                    if !self.data.plain {
                        for offset in [vec2(0., 1.), vec2(0., -1.), vec2(1., 0.), vec2(-1., 0.)] {
                            p.galley_with_override_text_color(
                                origin + offset,
                                g.clone(),
                                Color32::from_black_alpha(105),
                            );
                        }
                    }
                    p.galley(origin, g, fg);
                }
                if h.clicked() {
                    if add {
                        self.edit_link(None)
                    } else {
                        self.go(&links[i].url)
                    }
                } else if !add && h.secondary_clicked() {
                    self.edit_link(Some(i))
                } else if !add && h.middle_clicked() {
                    self.open(links[i].url.clone(), false)
                }
                if !add {
                    h.on_hover_text(format!("{}\nRight-click to edit", links[i].url));
                }
            }
        }
        let pos = r.right_bottom() - vec2(84., 36.);
        let a = center(pos, 126., 36.);
        let h = ui
            .interact(a, ui.id().with("customize"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        p.rect_filled(
            a,
            20.,
            if h.hovered() {
                rgb(0x373947)
            } else {
                Color32::from_rgba_unmultiplied(18, 19, 32, 185)
            },
        );
        p.rect_stroke(
            a,
            20.,
            Stroke::new(1_f32, Color32::from_white_alpha(45)),
            StrokeKind::Inside,
        );
        self.art
            .icon(&p, "sliders-horizontal", pos - vec2(40., 0.), 16., WHITE);
        text(&p, pos + vec2(11., 0.), "Customize", bold(13.), WHITE);
        if h.clicked() {
            self.panel(Panel::Customize)
        }
        if r.width() > 465. && !self.data.plain {
            let at = r.left_bottom() + vec2(33., -36.);
            self.art.icon(&p, "mountain", at, 18., fg);
            left(
                &p,
                at + vec2(17., 0.),
                if self.data.custom_wall {
                    "My wallpaper"
                } else {
                    "Twilight Ridge"
                },
                FontId::proportional(13.),
                fg,
                170.,
            );
        }
    }
}
