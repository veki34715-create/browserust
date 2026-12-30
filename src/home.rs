use super::*;
use chrono::{Local, Timelike};
use scenes::SCENES;

fn glass(p: &Painter, r: Rect, radius: u8, hover: bool, base: Color32) {
    let ink = ink_on(base);
    p.add(
        Shadow {
            offset: [0, 5],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(35),
        }
        .as_shape(r, radius),
    );
    p.rect_filled(
        r,
        radius,
        if hover {
            base.lerp_to_gamma(ink, 0.16).gamma_multiply_u8(230)
        } else {
            base.gamma_multiply_u8(if ink == WHITE { 173 } else { 214 })
        },
    );
    p.rect_stroke(
        r,
        radius,
        Stroke::new(1_f32, ink.gamma_multiply_u8(if hover { 99 } else { 45 })),
        StrokeKind::Inside,
    );
}

fn lit_text(p: &Painter, at: Pos2, s: &str, f: FontId, fg: Color32) {
    let g = p.layout_no_wrap(s.to_owned(), f, fg);
    let pos = at - g.size() * 0.5;
    if fg.intensity() > 0.6 {
        p.galley_with_override_text_color(
            pos + vec2(0., 1.5),
            g.clone(),
            Color32::from_black_alpha(76),
        );
    }
    p.galley(pos, g, fg);
}

#[derive(Clone, Copy)]
struct LayoutMetrics {
    field: Rect,
    small: bool,
    clock: f32,
    space: f32,
    tile: f32,
}
impl LayoutMetrics {
    fn new(r: Rect, clock: bool, links: bool) -> Self {
        let small = r.height() < 530. || r.width() < 570.;
        let space = (r.height() / 720.).clamp(0.65, 1.18);
        let y = if clock && links {
            0.47
        } else if clock {
            0.54
        } else if links {
            0.40
        } else {
            0.465
        };
        let field = center(
            pos2(r.center().x, r.top() + y * r.height()),
            (r.width() - 46.).clamp(180., 658.),
            if small { 48. } else { 58. },
        );
        Self {
            field,
            small,
            clock: (r.width() * 0.2).min(100. * space).clamp(40., 115.),
            space,
            tile: if small { 44. } else { 54. },
        }
    }
}
impl Browser {
    pub fn home(&mut self, ui: &mut Ui, r: Rect) {
        self.wallpaper(ui, r);
        let p = ui.painter().clone();
        let private = self.tabs[self.active].private;
        let theme = self.theme();
        let fg = if private {
            WHITE
        } else if self.data.plain {
            legible(theme.clock, theme.field)
        } else {
            theme.clock
        };
        if !self.data.plain && !private && fg.intensity() < 0.45 {
            // Lighten the photo behind dark clock and shortcut text.
            p.rect_filled(r, 0., Color32::from_white_alpha(120));
        }

        if private {
            p.rect_filled(r, 0., Color32::from_rgba_unmultiplied(28, 16, 58, 189));
        }
        let clock = private || (!self.data.hide_clock && !self.data.clean_home);
        let links = !private && !self.data.hide_links && !self.data.clean_home;
        let mut m = LayoutMetrics::new(r, clock, links);
        let layout = &self.data.layout;
        if !private {
            let width = (658. + layout.field_width.clamp(-200, 180) as f32)
                .min((r.width() - 46.).max(180.));
            m.field = center(m.field.center(), width, m.field.height());
            let vertical =
                (r.height() - 565.).max(0.) * 0.36 * layout.offset.clamp(-100, 100) as f32 / 100.;
            m.field = m.field.translate(vec2(0., vertical));
            let travel = ((r.width() - m.field.width()) * 0.5 - 40.).max(0.);
            m.field = m
                .field
                .translate(vec2(travel * layout.alignment.clamp(-1, 1) as f32, 0.));
            m.clock *= 1. + layout.scale.clamp(-42, 10) as f32 / 100.;
            m.tile += layout.size.clamp(-12, 14) as f32;
        }
        let at = m.field.center();
        if private {
            let tall = r.height() > 415.;
            if tall {
                self.art.icon(
                    &p,
                    "hat-glasses",
                    at - vec2(0., 145. * m.space.max(0.8)),
                    40.,
                    rgb(0xdac6ff),
                );
            }
            lit_text(
                &p,
                at - vec2(0., if tall { 82. } else { 77. }),
                "Private browsing",
                bold(if m.small { 22. } else { 30. }),
                fg,
            );
            lit_text(
                &p,
                at - vec2(0., 51.),
                "This tab stays out of your history.",
                FontId::proportional(14.),
                fg,
            )
        } else if clock {
            let now = Local::now();
            let date = if layout.hide_date {
                String::new()
            } else if layout.caption.trim().is_empty() {
                now.format("%A, %B %-d").to_string()
            } else {
                layout
                    .caption
                    .trim()
                    .chars()
                    .take((m.field.width() / 14.) as usize)
                    .collect()
            };
            let hour = if self.data.twelve { "%-I:%M" } else { "%H:%M" };
            let digits = now.format(hour).to_string();
            let date_y = at.y - 28. - m.space * 39.;
            let time_y = date_y - m.clock * 0.68;
            let time_font = if layout.bold {
                bold(m.clock)
            } else {
                FontId::new(m.clock, FontFamily::Name("clock".into()))
            };
            let label = self.data.twelve.then(|| now.format("%p").to_string());
            let shift = if label.is_some() { m.clock * 0.23 } else { 0. };
            let tpos = pos2(at.x - shift, time_y);
            let mut s = egui::text::LayoutJob::simple_singleline(digits, time_font, fg);
            s.sections[0].format.extra_letter_spacing = -m.clock * 0.033;
            let g = p.layout_job(s);
            let origin = tpos - g.size() * 0.5;
            if let Some(label) = label {
                lit_text(
                    &p,
                    pos2(origin.x + g.size().x + shift, time_y + m.clock * 0.22),
                    &label,
                    bold((m.clock * 0.19).max(12.)),
                    fg,
                )
            }
            if fg.intensity() > 0.6 {
                p.galley_with_override_text_color(
                    origin + vec2(0., 2.),
                    g.clone(),
                    Color32::from_black_alpha(36),
                );
            }
            p.galley(origin, g, fg);
            lit_text(
                &p,
                pos2(at.x, date_y),
                &date,
                FontId::proportional(if m.small { 14. } else { 17. }),
                fg,
            );
            let clock_hit = ui
                .interact(
                    center(
                        pos2(at.x, time_y),
                        (r.width() - 20.).min(m.clock * 3.35),
                        m.clock,
                    ),
                    ui.id().with("clock"),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Switch 12 / 24 hour time");
            if clock_hit.clicked() {
                self.data.twelve = !self.data.twelve;
                self.dirty = true
            }
            ui.ctx()
                .request_repaint_after(Duration::from_secs((60 - now.second()) as u64));
        }
        let show_results = self.home_search(ui, m.field);
        if links && !show_results && !self.engine_picker {
            self.speed_dial(ui, m, fg);
        }
        self.home_footer(ui, r, fg, private);
        if self.fresh && !private {
            lit_text(
                &p,
                pos2(r.center().x, r.top() + 28.),
                "Temporary profile  ·  Changes clear on exit",
                bold(13.),
                fg,
            );
        }
        if self.engine_picker {
            self.home_engines(ui, m.field, r)
        } else if show_results {
            let items = self.suggestions(true);
            let rect = Rect::from_min_max(
                m.field.left_bottom() + vec2(0., 9.),
                pos2(m.field.right(), r.bottom() - 10.),
            );
            if let Some(item) = self.result_list(ui, rect, &items, self.home_highlight, true) {
                self.launch(ui.ctx(), item);
            }
        }
    }

    fn home_search(&mut self, ui: &mut Ui, area: Rect) -> bool {
        let p = ui.painter().clone();
        let surface = self.theme().search;
        let ink = ink_on(surface);
        let id = ui.id().with(("home-input", self.tabs[self.active].id));
        let focus = ui.memory(|m| m.has_focus(id));
        let engaged = !self.home_input.trim().is_empty();
        let hover = ui.rect_contains_pointer(area);
        let radius = self.data.layout.search_radius();
        let alpha = (222 + 2 * self.data.layout.field_opacity.clamp(-58, 14) as i16) as u8;
        p.add(
            Shadow {
                offset: [0, 10],
                blur: 34,
                spread: 1,
                color: Color32::from_black_alpha(49),
            }
            .as_shape(area, radius),
        );
        if engaged {
            p.rect_stroke(
                area.expand(3.),
                radius + 3,
                Stroke::new(1.5_f32, self.theme().accent),
                StrokeKind::Inside,
            );
        }
        p.rect_filled(
            area,
            radius,
            surface.gamma_multiply_u8(if focus || hover { 255 } else { alpha }),
        );
        p.rect_stroke(
            area,
            radius,
            Stroke::new(1_f32, ink.gamma_multiply_u8(40)),
            StrokeKind::Inside,
        );
        let start = area.left_center();
        let icon = if self.tabs[self.active].private {
            "hat-glasses"
        } else {
            "search"
        };
        self.art.icon(&p, icon, start + vec2(29., 0.), 21., ink);
        let end = area.right_center();
        let wide = area.width() > 470.;
        let picker_width = if wide { 155. } else { 70. };
        let mut edit = area.shrink2(vec2(51., 7.));
        edit.max.x = area.right() - if engaged { 62. } else { picker_width + 9. };
        let mut sub = ui.new_child(
            UiBuilder::new()
                .max_rect(edit)
                .layout(Layout::left_to_right(Align::Center)),
        );
        sub.visuals_mut().text_cursor.stroke.color = ink;
        sub.visuals_mut().selection.bg_fill = surface.lerp_to_gamma(ink, 0.21);
        let editor = TextEdit::singleline(&mut self.home_input)
            .id(id)
            .hint_text(
                RichText::new(if wide {
                    "Search the web or enter a URL"
                } else {
                    "Search the web"
                })
                .color(ink.lerp_to_gamma(surface, 0.3)),
            )
            .font(FontId::proportional(if wide { 16. } else { 14. }))
            .frame(false)
            .text_color(ink)
            .margin(Margin::ZERO)
            .desired_width(edit.width())
            .show(&mut sub)
            .response;
        if self.home_focus {
            self.home_focus = false;
            editor.request_focus();
        }
        if editor.changed() {
            self.home_highlight = None;
            self.engine_picker = false;
        }
        if editor.has_focus() {
            self.engine_picker = false
        }
        let mut submit = false;
        if engaged {
            let at = end - vec2(area.height() * 0.5, 0.);
            let hit = ui
                .interact(center(at, 42., 42.), ui.id().with("submit"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            p.circle_filled(
                at,
                area.height() * 0.355,
                if hit.hovered() {
                    ink.lerp_to_gamma(surface, 0.20)
                } else {
                    ink
                },
            );
            self.art.icon(&p, "arrow-right", at, 21., surface);
            submit = hit.clicked()
        } else {
            let rect = Rect::from_min_max(
                pos2(end.x - picker_width, area.top() + 6.),
                area.right_bottom() - vec2(6., 6.),
            );
            let hit = ui
                .interact(rect, ui.id().with("engine"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Switch search engine");
            if hit.hovered() || self.engine_picker {
                p.rect_filled(rect, 24., surface.lerp_to_gamma(ink, 0.1));
            }
            let x = rect.left_center();
            let (name, url) = SEARCH[self.data.search];
            p.line_segment(
                [x - vec2(0., 11.), x + vec2(0., 11.)],
                Stroke::new(1_f32, surface.lerp_to_gamma(ink, 0.18)),
            );
            self.art.mark(&p, url, x + vec2(21., 0.), 21., ink);
            if wide {
                left(&p, x + vec2(37., 0.), name, bold(13.), ink, 91.);
            }
            self.art.icon(
                &p,
                if self.engine_picker {
                    "chevron-up"
                } else {
                    "chevron-down"
                },
                rect.right_center() - vec2(17., 0.),
                15.,
                ink.lerp_to_gamma(surface, 0.3),
            );
            if hit.clicked() {
                self.engine_picker = !self.engine_picker;
                self.home_highlight = None
            }
        }
        if ui.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| area.contains(p) && p.x < edit.left())
        }) {
            editor.request_focus()
        }
        if submit {
            self.submit_home(ui.ctx(), false);
            return false;
        }
        let show = !self.home_input.trim().is_empty()
            && (editor.has_focus() || editor.lost_focus() || self.home_highlight.is_some())
            && !self.engine_picker;
        if show {
            let choices = self.suggestions(true);
            let visible = choices.len().min(super::search::rows_available(
                ui.max_rect().bottom() - area.bottom() - 19.,
            ));
            if editor.has_focus() {
                search::navigate(ui.ctx(), visible, &mut self.home_highlight);
            }
            if editor.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.submit_home(ui.ctx(), true);
                return false;
            }
            if editor.lost_focus() && !ui.input(|i| i.pointer.any_down()) {
                self.home_highlight = None;
            }
            if !editor.has_focus() && !ui.input(|i| i.pointer.any_down() || i.pointer.any_click()) {
                self.home_highlight = None;
                return false;
            }
            // Keep results alive during mouse-down so the release reaches the same row.
            if !editor.has_focus() && ui.input(|i| i.pointer.any_down()) {
                self.home_highlight.get_or_insert(0);
            }
            return visible > 0;
        }
        false
    }
    fn submit_home(&mut self, c: &Context, use_highlight: bool) {
        let commands = self.home_input.trim_start().starts_with('>');
        let idx = if use_highlight {
            self.home_highlight
        } else {
            None
        };
        let item = idx
            .or_else(|| commands.then_some(0))
            .and_then(|i| self.suggestions(true).get(i).cloned());
        if let Some(item) = item {
            self.launch(c, item)
        } else if commands {
            self.flash("No matching command");
            self.home_focus = true;
        } else {
            self.go(&self.home_input.clone())
        }
    }
    fn home_engines(&mut self, ui: &mut Ui, field: Rect, r: Rect) {
        let max_h = (r.bottom() - field.bottom() - 14.).max(95.);
        let height = (max_h.min(210.) - 10.) / SEARCH.len() as f32;
        let a = Rect::from_min_size(
            field.right_bottom() + vec2(-213., 7.),
            vec2(213., height * SEARCH.len() as f32 + 10.),
        );
        let p = ui.painter().clone();
        let surface = self.theme().search;
        let ink = ink_on(surface);
        p.add(
            Shadow {
                offset: [0, 7],
                blur: 22,
                spread: 1,
                color: Color32::from_black_alpha(65),
            }
            .as_shape(a, 16),
        );
        p.rect_filled(a, 16., surface);
        for (i, (s, url)) in SEARCH.iter().enumerate() {
            let row = Rect::from_min_size(
                a.min + vec2(5., 5. + height * i as f32),
                vec2(a.width() - 10., height),
            );
            let hit = ui
                .interact(row, ui.id().with(("engine", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if hit.hovered() || self.data.search == i {
                p.rect_filled(row, 10., surface.lerp_to_gamma(ink, 0.08));
            }
            self.art
                .mark(&p, url, row.left_center() + vec2(20., 0.), 18., ink);
            left(
                &p,
                row.left_center() + vec2(37., 0.),
                s,
                bold(13.),
                ink,
                128.,
            );
            if self.data.search == i {
                self.art
                    .icon(&p, "check", row.right_center() - vec2(18., 0.), 17., ink)
            }
            if hit.clicked() {
                self.data.search = i;
                self.dirty = true;
                self.engine_picker = false;
                self.home_focus = true
            }
        }
        if ui.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !field.contains(p) && !a.contains(p))
        }) {
            self.engine_picker = false
        }
    }
    fn speed_dial(&mut self, ui: &mut Ui, m: LayoutMetrics, fg: Color32) {
        let p = ui.painter().clone();
        let tile_color = self.theme().tile;
        let ink = ink_on(tile_color);
        let links = self.data.shortcuts.as_deref().unwrap_or_default();
        let count = (links.len() + 1).min(8);
        let step = ((m.field.width() - 4.) / count as f32).min(94.);
        let side = m.tile.min(step - 7.);
        let y = m.field.bottom() + m.space * 36. + side * 0.5;
        let point = |i: usize| {
            pos2(
                m.field.center().x + step * (i as f32 - (count - 1) as f32 / 2.),
                y,
            )
        };
        let mut drag = None;
        for i in 0..count {
            let at = point(i);
            let label = !self.data.hide_labels && step > 56.;
            let hit = ui
                .interact(
                    center(
                        at + vec2(0., if label { 11. } else { 0. }),
                        step - 2.,
                        side + if label { 28. } else { 8. },
                    ),
                    ui.id().with(("quick", i)),
                    Sense::click_and_drag(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let level = if self.data.disable_motion {
                if hit.hovered() { 1. } else { 0. }
            } else {
                ui.ctx()
                    .animate_bool_with_time(hit.id.with("rise"), hit.hovered(), 0.13)
            };
            let tile = center(at - vec2(0., level * 3.), side, side);
            let add = i >= links.len();
            let hovered = hit.hovered() || hit.dragged();
            let radius =
                (side * (0.32 + self.data.layout.radius.clamp(-32, 18) as f32 / 100.)) as u8;
            if !self.data.layout.plain_tiles || hovered || add {
                glass(&p, tile, radius, hovered, tile_color);
            }
            if add {
                self.art.icon(&p, "plus", tile.center(), side * 0.46, ink)
            } else if !self.photos.paint(
                ui,
                i,
                &links[i].photo,
                tile.shrink(2.),
                radius.saturating_sub(2),
            ) {
                self.art
                    .mark(&p, &links[i].url, tile.center(), side * 0.52, ink)
            }
            if label {
                let name = if add { "Add" } else { &links[i].name };
                let mut job = egui::text::LayoutJob::simple_singleline(name.into(), bold(12.5), fg);
                job.wrap.max_width = step - 6.;
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
                let g = p.layout_job(job);
                let top = at + vec2(-g.size().x / 2., side * 0.5 + 8.);
                if fg.intensity() > 0.6 {
                    p.galley_with_override_text_color(
                        top + vec2(0., 1.),
                        g.clone(),
                        Color32::from_black_alpha(145),
                    );
                }
                p.galley(top, g, fg);
            }
            if hit.clicked() {
                if add {
                    self.edit_link(None)
                } else {
                    self.go(&links[i].url.clone())
                }
                return;
            } else if !add && hit.secondary_clicked() {
                self.edit_link(Some(i));
                return;
            } else if !add && hit.middle_clicked() {
                self.background(links[i].url.clone());
                return;
            }
            if !add
                && (hit.dragged() || hit.drag_stopped())
                && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
            {
                let j = (((pos.x - point(0).x) / step).round() as usize).min(links.len() - 1);
                p.circle_filled(point(j) + vec2(0., -side * 0.5 - 9.), 3., fg);
                if hit.drag_stopped() && (pos.y - y).abs() < side * 1.5 {
                    drag = Some((i, j))
                }
            }
            if !add {
                hit.on_hover_text(format!(
                    "{}\nDrag to move · Right-click to edit",
                    links[i].url
                ));
            } else {
                hit.on_hover_text("Add shortcut");
            }
        }
        if let Some((from, to)) = drag {
            let items = self.data.shortcuts.as_mut().unwrap();
            let moved = items.remove(from);
            items.insert(to, moved);
            self.photos.cache.clear();
            self.dirty = true;
        }
    }
    fn home_footer(&mut self, ui: &mut Ui, r: Rect, fg: Color32, private: bool) {
        let p = ui.painter().clone();
        let tile_color = self.theme().tile;
        let ink = ink_on(tile_color);
        let y = r.bottom() - if r.height() < 420. { 26. } else { 36. };
        let wide = r.width() > 565.;
        if !self.data.plain && !self.data.layout.hide_scene && wide {
            let scene = &SCENES[self.scene_index()];
            let name = if self.data.custom_wall {
                "My wallpaper"
            } else {
                scene.name
            };
            let at = pos2(r.left() + 34., y);
            let w = p.layout_no_wrap(name.into(), bold(13.), fg).size().x;
            let a = center(at + vec2(w * 0.5 + 5., 0.), w + 54., 34.);
            let hit = ui
                .interact(a, ui.id().with("scene"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Choose wallpaper");
            self.art.icon(
                &p,
                if self.data.custom_wall {
                    "image"
                } else {
                    scene.glyph
                },
                at,
                19.,
                fg,
            );
            left(&p, at + vec2(17., 0.), name, bold(13.), fg, w + 4.);
            if hit.clicked() {
                self.panel(Panel::Customize)
            }
            for (i, icon) in ["chevron-left", "chevron-right"].iter().enumerate() {
                if self
                    .art
                    .button(
                        ui,
                        center(at + vec2(w + 41. + 27. * i as f32, 0.), 25., 26.),
                        icon,
                        if i == 0 {
                            "Previous scene"
                        } else {
                            "Next scene"
                        },
                        16.,
                        fg,
                    )
                    .clicked()
                {
                    self.pick_scene(self.scene_index() + if i == 0 { SCENES.len() - 1 } else { 1 })
                }
            }
        }
        let w = if wide { 119. } else { 36. };
        let a = center(pos2(r.right() - w / 2. - 21., y), w, 36.);
        let hit = ui
            .interact(a, ui.id().with("customize"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        glass(
            &p,
            a,
            18,
            hit.hovered() || matches!(self.panel, Panel::Customize | Panel::Themes),
            tile_color,
        );
        self.art.icon(
            &p,
            "sliders-horizontal",
            a.left_center() + vec2(if wide { 21. } else { 18. }, 0.),
            16.,
            ink,
        );
        if wide {
            text(&p, a.center() + vec2(12., 0.), "Customize", bold(13.), ink);
        }
        if hit.clicked() {
            self.panel(Panel::Customize)
        }
        if !wide {
            hit.on_hover_text("Customize");
        }
        if !private {
            let b = center(a.left_center() - vec2(28., 0.), 36., 36.);
            let focus = ui
                .interact(b, ui.id().with("clean"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            glass(&p, b, 18, focus.hovered(), tile_color);
            self.art.icon(
                &p,
                if self.data.clean_home {
                    "eye"
                } else {
                    "eye-off"
                },
                b.center(),
                17.,
                ink,
            );
            if !self.data.groups.is_empty() && !self.data.clean_home && r.width() > 350. {
                let d = b.translate(vec2(-46., 0.));
                let groups = ui
                    .interact(d, ui.id().with("groups"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Open tab groups");
                glass(&p, d, 18, groups.hovered(), tile_color);
                self.art.icon(&p, "layers", d.center(), 17., ink);
                if groups.clicked() {
                    self.panel(Panel::Groups)
                }
            }
            if focus.clicked() {
                self.data.clean_home = !self.data.clean_home;
                self.dirty = true;
            }
            focus.on_hover_text(if self.data.clean_home {
                "Show clock and shortcuts"
            } else {
                "Hide clock and shortcuts"
            });
        }
    }
}
