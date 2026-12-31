use super::*;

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
        let key = (t, self.data.light, self.data.disable_motion);
        if self.style_key != Some(key) {
            self.style_key = Some(key);
            let mut v = if self.data.light {
                Visuals::light()
            } else {
                Visuals::dark()
            };
            v.panel_fill = t.bar;
            v.extreme_bg_color = t.field;
            v.override_text_color = None;
            v.widgets.noninteractive.fg_stroke.color = t.fg;
            v.widgets.inactive.fg_stroke.color = t.fg;
            v.widgets.hovered.fg_stroke.color = t.fg;
            v.widgets.active.fg_stroke.color = t.fg;
            v.widgets.open.fg_stroke.color = t.fg;
            v.widgets.inactive.corner_radius = CornerRadius::same(8);
            v.widgets.hovered.corner_radius = CornerRadius::same(8);
            v.widgets.active.corner_radius = CornerRadius::same(8);
            v.window_corner_radius = CornerRadius::same(12);
            v.selection.stroke = Stroke::new(1.0_f32, WHITE);
            v.weak_text_color = Some(t.dim);
            v.selection.bg_fill = if self.data.light {
                rgb(0xbbd8ff)
            } else {
                rgb(0x415879)
            };
            v.widgets.inactive.weak_bg_fill = t.hover;
            v.widgets.inactive.bg_fill = t.hover;
            v.widgets.hovered.bg_stroke = Stroke::NONE;
            v.widgets.hovered.weak_bg_fill = t.line;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, t.line);
            v.widgets.inactive.bg_stroke = Stroke::new(1_f32, t.line);
            v.widgets.active.bg_stroke = Stroke::new(1_f32, t.accent);
            c.set_visuals(v);
            c.style_mut(|s| {
                s.animation_time = if self.data.disable_motion { 0. } else { 0.12 };
                s.spacing.button_padding = vec2(12., 7.);
                s.spacing.item_spacing = vec2(7., 7.);
                s.text_styles
                    .insert(TextStyle::Body, FontId::proportional(14.));
                s.text_styles.insert(TextStyle::Button, bold(13.));
            });
        }
        if !self.data.previous.is_empty()
            && self.panel == Panel::Web
            && !self.tabs[self.active].private
        {
            self.second_view = None;
            CentralPanel::default()
                .frame(Frame::new().fill(t.top))
                .show(c, |ui| self.wallpaper(ui, ui.max_rect()));
            self.resume_popup(c);
            return Rect::ZERO;
        }
        if self.update_dialog(c) {
            self.second_view = None;
            return Rect::ZERO;
        }
        self.keys(c);
        self.second_view = None;
        let mut page = Rect::NOTHING;
        if self.fullscreen && c.input(|i| i.pointer.hover_pos().is_some_and(|p| p.y < 4.)) {
            self.reveal_until = Some(Instant::now() + Duration::from_secs(2));
        }
        let visible = self.reveal_until.is_some_and(|t| t > Instant::now());
        if let Some(t) = self.reveal_until.take().filter(|_| visible) {
            self.reveal_until = Some(t);
            c.request_repaint_after(t.saturating_duration_since(Instant::now()));
        }
        let immersive = self.fullscreen
            && !self.tabs[self.active].url.is_empty()
            && !self.editing
            && !self.suggest
            && !self.focus
            && self.panel == Panel::Web
            && !visible
            && self.find.is_none();
        CentralPanel::default()
            .frame(Frame::new().fill(t.top))
            .show(c, |ui| {
                let screen = ui.max_rect();
                let maximized = c.input(|i| i.viewport().maximized.unwrap_or(false));
                let border = cfg!(windows) && !self.fullscreen && !maximized;
                let mut r = if border { screen.shrink(4.) } else { screen };
                if immersive {
                    // A small exposed edge lets the user reveal the controls with the pointer.
                    r.min.y += 3.;
                    page = r;
                    return;
                }
                let tabbar = Rect::from_min_size(r.min, vec2(r.width(), 36.));
                self.strip(ui, tabbar, maximized);
                r.min.y += 36.;
                let tools = Rect::from_min_size(r.min, vec2(r.width(), 44.));
                let field = self.tools(ui, tools);
                r.min.y += 44.;
                if self.suggest {
                    if self.tabs[self.active].url.is_empty() {
                        self.wallpaper(ui, r);
                        ui.painter()
                            .rect_filled(r, 0., Color32::from_black_alpha(65));
                        self.show_suggestions(ui, field, r);
                        if border {
                            resize(ui, screen)
                        }
                        return;
                    }
                    r.min.y += self.show_suggestions(ui, field, r);
                }
                if self.panel == Panel::Web
                    && !self.suggest
                    && let Some(item) = self
                        .active_downloads
                        .iter()
                        .find(|d| d.private == self.tabs[self.active].private)
                {
                    let row = Rect::from_min_size(r.min, vec2(r.width(), 35.));
                    let hit = ui
                        .interact(row, Id::new("download-progress"), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let p = ui.painter();
                    p.rect_filled(row, 0., if hit.hovered() { t.hover } else { t.bar });
                    self.art.icon(
                        p,
                        "download",
                        row.left_center() + vec2(23., 0.),
                        17.,
                        t.accent,
                    );
                    left(
                        p,
                        row.left_center() + vec2(43., 0.),
                        &item.path.file_name().unwrap_or_default().to_string_lossy(),
                        bold(13.),
                        t.fg,
                        row.width() - 344.,
                    );
                    p.text(
                        row.right_center() - vec2(20., 0.),
                        Align2::RIGHT_CENTER,
                        item.label(),
                        bold(13.),
                        t.fg,
                    );
                    if let Some(total) = item.total {
                        p.rect_filled(
                            Rect::from_min_size(
                                row.left_bottom() - vec2(0., 3.),
                                vec2(
                                    row.width() * (item.received as f32 / total as f32).min(1.),
                                    3.,
                                ),
                            ),
                            0.,
                            t.accent,
                        );
                    }
                    if hit.clicked() {
                        #[cfg(windows)]
                        let reviewed = item.total.is_some_and(|n| item.received >= n)
                            && self.watchers.iter().any(|w| w.id == item.id && w.review());
                        #[cfg(not(windows))]
                        let reviewed = false;
                        if !reviewed {
                            self.panel(Panel::Downloads);
                        }
                    }
                    r.min.y += 35.;
                }
                if self.data.bar {
                    let area = Rect::from_min_size(r.min, vec2(r.width(), 32.));
                    self.bookmark_bar(ui, area);
                    r.min.y += 32.;
                }
                if self.find.is_some() {
                    self.find_row(ui, r);
                    r.min.y += 42.;
                }
                if !self.notice.is_empty() {
                    let row = Rect::from_min_size(r.min, vec2(r.width(), 32.));
                    ui.painter().rect_filled(row, 0., t.hover);
                    self.art.icon(
                        ui.painter(),
                        "circle-alert",
                        row.left_center() + vec2(19., 0.),
                        17.,
                        t.accent,
                    );
                    left(
                        ui.painter(),
                        row.left_center() + vec2(36., 0.),
                        &self.notice,
                        bold(13.),
                        t.fg,
                        row.width() - 75.,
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
                        self.notice.clear()
                    }
                    r.min.y += 32.;
                }
                if self.data.vertical {
                    let room = r.width() - if self.panel != Panel::Web { 655. } else { 342. };
                    let width = if self.data.rail_collapsed || room < 172. {
                        56.
                    } else {
                        (self.data.rail_width as f32).min(room)
                    };
                    let rail = Rect::from_min_size(r.min, vec2(width, r.height()));
                    self.rail(ui, rail);
                    r.min.x += width;
                }
                if self.tabs[self.active].settings
                    && matches!(self.panel, Panel::Settings | Panel::Web)
                {
                    self.settings_page(ui, r);
                    if border {
                        resize(ui, screen)
                    }
                    return;
                }
                let drawer = if self.panel != Panel::Web {
                    let w = if self.panel == Panel::Menu {
                        315.
                    } else {
                        362.
                    };
                    #[cfg(windows)]
                    let w = if self.panel == Panel::Extensions {
                        self.chrome.panel_width(r.width())
                    } else {
                        w
                    };
                    r.max.x -= w;
                    Some(Rect::from_min_size(r.right_top(), vec2(w, r.height())))
                } else {
                    None
                };
                let mut body = ui.new_child(UiBuilder::new().max_rect(r).id_salt("body"));
                body.set_clip_rect(r);
                // While typing secrets, keep native pages and even the start-page
                // search field out of the focus chain. Never inject data into a site.
                if self.panel == Panel::Vault {
                    self.wallpaper(&body, r);
                    body.painter()
                        .rect_filled(r, 0., Color32::from_black_alpha(92));
                    let mid = r.center();
                    let p = body.painter();
                    p.circle_filled(mid - vec2(0., 38.), 31., Color32::from_black_alpha(105));
                    self.art
                        .icon(p, "lock-keyhole", mid - vec2(0., 38.), 28., WHITE);
                    text(p, mid + vec2(0., 19.), "On this device", bold(22.), WHITE);
                    text(
                        p,
                        mid + vec2(0., 52.),
                        "Close the vault to return to browsing.",
                        FontId::proportional(13.),
                        WHITE,
                    );
                    if let Some(d) = drawer {
                        self.drawer(ui, d);
                    }
                    if border {
                        resize(ui, screen)
                    }
                    return;
                }
                if let Some(selected) = self.split_layout(&mut body, r) {
                    r = selected
                }
                let tab = &self.tabs[self.active];
                if tab.settings {
                    body.painter().rect_filled(r, 0., t.top);
                    text(body.painter(), r.center(), "Settings", bold(24.), t.dim);
                } else if tab.url.is_empty() {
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
                        let elapsed = tab.loading_since.map_or(0.0, |t| t.elapsed().as_secs_f32());
                        let width = if self.data.disable_motion {
                            0.42
                        } else {
                            0.09 + 0.83 * (1. - (-1.25 * elapsed).exp())
                        };
                        ui.painter().rect_filled(
                            Rect::from_min_size(r.min - vec2(0., 2.), vec2(r.width() * width, 2.)),
                            0.,
                            t.accent,
                        );
                        if !self.data.disable_motion && elapsed < 4. {
                            c.request_repaint_after(Duration::from_millis(32));
                        }
                    }
                }
                if let Some(d) = drawer {
                    self.drawer(ui, d)
                }

                if border {
                    resize(ui, screen)
                }
            });
        if page.is_negative() { Rect::ZERO } else { page }
    }
    fn tools(&mut self, ui: &mut Ui, r: Rect) -> Rect {
        let t = self.theme();
        let c = ui.ctx().clone();
        let y = r.center().y;
        let p = ui.painter().clone();
        p.rect_filled(r, 0., t.bar);
        let mut x = r.left() + 4.;
        let busy = self.tabs[self.active].busy;
        for (glyph, name, key) in [
            ("arrow-left", "Back  Alt+Left", "Back"),
            ("arrow-right", "Forward  Alt+Right", "Forward"),
            if busy {
                ("x", "Stop", "Stop")
            } else {
                ("rotate-cw", "Reload  Ctrl+R", "R")
            },
            ("house", "Home", "Home"),
        ] {
            let tab = &self.tabs[self.active];
            if key == "Home" && self.data.layout.hide_home {
                continue;
            }
            let available = match key {
                "Back" => self.panel != Panel::Web || tab.can_back,
                "Forward" => tab.can_forward,
                "R" => !tab.url.is_empty(),
                _ => true,
            };
            let hit = self.art.button(
                ui,
                center(pos2(x + 16., y), 31., 31.),
                glyph,
                name,
                if key == "R" || key == "Home" {
                    17.
                } else {
                    19.
                },
                if available {
                    t.fg
                } else {
                    t.dim.gamma_multiply(0.39)
                },
            );
            if hit.clicked() && available {
                if key == "Home" {
                    if self.data.home.is_empty() {
                        if self.tabs[self.active].url.is_empty() && !self.tabs[self.active].settings
                        {
                            self.select(self.active)
                        } else {
                            self.open(String::new(), self.tabs[self.active].private)
                        }
                    } else {
                        self.go(&self.data.home.clone())
                    }
                } else {
                    self.command(&c, key, false)
                }
            }
            x += if self.data.layout.compact { 31. } else { 33. };
        }
        let mut end = r.right() - 5.;
        let protected = self.blocker.error().is_none()
            && self
                .data
                .protection
                .enabled_for(&self.tabs[self.active].url);
        let tools = [
            ("ellipsis", "Browser menu", Panel::Menu),
            ("library", "Bookmarks  Ctrl+Shift+O", Panel::Bookmarks),
            ("download", "Downloads  Ctrl+J", Panel::Downloads),
            (
                if protected {
                    "shield-check"
                } else {
                    "shield-off"
                },
                if protected {
                    "Ad blocker on"
                } else {
                    "Ad blocker inactive"
                },
                Panel::Protection,
            ),
            ("puzzle", "Extensions", Panel::Extensions),
            ("history", "History  Ctrl+H", Panel::History),
            ("book-open", "Reading list", Panel::Reading),
            ("settings", "Settings", Panel::Settings),
        ];
        for (name, tip, panel) in
            std::iter::once(tools[0]).chain(self.data.layout.order().map(|i| tools[i + 1]))
        {
            if matches!(panel, Panel::History | Panel::Reading | Panel::Settings)
                && !self.data.show_more_tools
            {
                continue;
            }
            if self.data.layout.hidden(panel) {
                continue;
            }
            let b = center(pos2(end - 16., y), 31., 31.);
            let active = self.panel == panel;
            if active {
                p.rect_filled(b, 8., t.hover);
            }
            let h = self.art.button(
                ui,
                b,
                name,
                tip,
                if name == "ellipsis" { 21. } else { 18. },
                if (active || (panel == Panel::Protection && protected)) && !self.data.light {
                    t.accent
                } else {
                    t.fg
                },
            );
            if h.clicked() {
                self.panel(panel)
            }
            if panel == Panel::Downloads && self.unread_download {
                p.circle_filled(b.center() + vec2(7., -6.), 4., t.bar);
                p.circle_filled(b.center() + vec2(7., -6.), 3., t.accent);
            }
            end -= if self.data.layout.compact { 31. } else { 35. };
        }
        let field = Rect::from_min_max(pos2(x + 6., y - 16.), pos2(end - 6., y + 16.));
        let tab = &self.tabs[self.active];
        let blank = tab.url.is_empty();
        let private = tab.private;
        let selected = self.editing || self.focus;
        let accent = if private { rgb(0xb598ff) } else { t.accent };
        p.rect_filled(
            field,
            self.data.layout.toolbar_radius(),
            if private && !self.data.light {
                rgb(0x221d32)
            } else {
                t.field
            },
        );
        p.rect_stroke(
            field,
            self.data.layout.toolbar_radius(),
            Stroke::new(
                if selected { 1.4_f32 } else { 1. },
                if selected {
                    accent
                } else if private {
                    rgb(0x695698)
                } else {
                    t.line
                },
            ),
            StrokeKind::Inside,
        );
        let icon = if self.quick_search {
            "command"
        } else if private {
            "hat-glasses"
        } else if blank || selected {
            "search"
        } else if tab.url.starts_with("https://") {
            "lock-keyhole"
        } else {
            "circle-alert"
        };
        let site = self.art.button(
            ui,
            center(field.left_center() + vec2(19., 0.), 24., 24.),
            icon,
            if blank {
                "Focus address bar  Ctrl+L"
            } else {
                "Page information"
            },
            16.,
            if private { accent } else { t.dim },
        );
        let mut right = field.right() - 8.;
        if !blank {
            let saved = self.data.bookmarks.contains(&tab.url);
            let star = self.art.button(
                ui,
                center(pos2(right - 11., y), 25., 25.),
                "star",
                "Bookmark  Ctrl+D",
                17.,
                if saved { accent } else { t.dim },
            );
            right -= 30.;
            let copy = self.art.button(
                ui,
                center(pos2(right - 11., y), 25., 25.),
                "copy",
                "Copy address",
                15.,
                t.dim,
            );
            right -= 26.;
            if copy.clicked() {
                c.copy_text(tab.url.clone());
                self.flash("Address copied")
            }
            if star.clicked() {
                self.bookmark()
            }
        } else if !selected && field.width() > 340. {
            let rect = center(pos2(right - 23., y), 48., 20.);
            let h = ui
                .interact(rect, ui.id().with("quick"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Find tabs and commands");
            p.rect_filled(rect, 6., if h.hovered() { t.hover } else { t.bar });
            text(
                &p,
                rect.center(),
                if cfg!(target_os = "macos") {
                    "Cmd K"
                } else {
                    "Ctrl K"
                },
                FontId::proportional(11.),
                t.dim,
            );
            right -= 54.;
            if h.clicked() {
                self.command(&c, "K", false)
            }
        }
        #[cfg(windows)]
        if !private
            && !selected
            && field.width() > 285.
            && chrome::store_id(&self.tabs[self.active].url).is_some()
        {
            let caption = if field.width() > 425. {
                "Add to Browserust"
            } else {
                "Add"
            };
            let w = if field.width() > 425. { 135. } else { 53. };
            let chip = center(pos2(right - w * 0.5 - 4., y), w, 25.);
            let hit = ui
                .interact(chip, ui.id().with("store-install"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Download from the Chrome Web Store and review permissions");
            p.rect_filled(chip, 7., t.accent);
            text(&p, chip.center(), caption, bold(12.), ink_on(t.accent));
            right -= w + 9.;
            if hit.clicked() {
                self.review_chrome(&c, self.tabs[self.active].url.clone(), None);
            }
        }
        if site.clicked() {
            if blank {
                self.command(&c, "L", false)
            } else {
                self.panel(Panel::Info)
            }
        }
        if let Some((msg, start)) = &self.toast {
            if start.elapsed() < Duration::from_secs(3) {
                c.request_repaint_after(Duration::from_secs(3).saturating_sub(start.elapsed()));
                if !selected && !self.suggest {
                    let width = (field.width() * 0.43).min(276.);
                    let label = p.layout_no_wrap(msg.clone(), bold(12.), t.fg);
                    let width = width.min(label.size().x + 31.);
                    let chip = center(pos2(right - width / 2. - 4., y), width, 24.);
                    p.rect_filled(chip, 9., t.hover);
                    self.art.icon(
                        &p,
                        "circle-check",
                        chip.left_center() + vec2(12., 0.),
                        14.,
                        if self.data.light { t.dim } else { accent },
                    );
                    left(
                        &p,
                        chip.left_center() + vec2(23., 0.),
                        msg,
                        bold(12.),
                        t.fg,
                        width - 28.,
                    );
                    right -= width + 10.;
                }
            } else {
                self.toast = None
            }
        }
        let edit = Rect::from_min_max(pos2(field.left() + 34., y - 14.), pos2(right, y + 14.));
        self.address_input(ui, edit);
        field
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
                self.data.page_name(url).unwrap_or(&host(url)),
                FontId::proportional(13.),
                t.fg,
                104.,
            );
            if h.clicked() {
                self.go(url)
            } else if h.middle_clicked() {
                self.background(url.clone())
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
}
