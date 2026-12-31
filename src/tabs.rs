use super::*;

/// Each tab keeps a stable width while scrolling. Pinned pages take one icon slot.
/// Selection can reveal a hidden tab without moving its neighbors on every click.
#[derive(Debug)]
struct Strip {
    start: usize,
    end: usize,
    width: f32,
    overflow: bool,
}
impl Strip {
    fn new(
        total: usize,
        pins: usize,
        active: usize,
        offset: usize,
        reveal: bool,
        room: f32,
    ) -> Self {
        const MIN: f32 = 117.;
        let pins = pins.min(total);
        let width = ((room - 43. * pins as f32) / (total - pins).max(1) as f32).clamp(MIN, 230.);
        let w = |i: usize| if i < pins { 43. } else { width };
        let overflow = (total - pins) as f32 * width + pins as f32 * 43. > room + 0.1;
        let space = if overflow { room - 56. } else { room };
        let mut start = if overflow {
            offset.min(total.saturating_sub(1))
        } else {
            0
        };
        if reveal && overflow {
            if active < start {
                start = active
            }
            let mut used = (start..=active).map(w).sum::<f32>();
            while used > space + 0.1 && start < active {
                used -= w(start);
                start += 1;
            }
        }
        let mut end = start;
        let mut size = 0.;
        while end < total && (end == start || size + w(end) <= space + 0.1) {
            size += w(end);
            end += 1;
        }
        if end == total {
            while start > 0 && size + w(start - 1) <= space + 0.1 {
                size += w(start - 1);
                start -= 1
            }
        }
        Self {
            start,
            end,
            width,
            overflow,
        }
    }
}
impl Browser {
    pub fn background(&mut self, url: String) {
        if !allowed(&url) {
            return;
        }
        self.next += 1;
        self.tabs.push(Tab {
            id: self.next,
            url,
            private: self.tabs[self.active].private,
            zoom: self.data.zoom,
            inactive: Some(Instant::now()),
            ..Default::default()
        });
        self.dirty = true;
        self.flash("Opened in a background tab");
    }
    pub fn strip(&mut self, ui: &mut Ui, r: Rect, maximized: bool) {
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
                let a = center(pos2(end - 21., y), 42., 34.);
                let hit = ui
                    .interact(a, ui.id().with(("window", glyph)), Sense::click())
                    .on_hover_text(tip);
                if hit.hovered() {
                    ui.painter().rect_filled(
                        a,
                        6.,
                        if glyph == "x" { rgb(0xd23844) } else { t.hover },
                    );
                }
                self.art.icon(
                    ui.painter(),
                    glyph,
                    a.center(),
                    match glyph {
                        "square" => 13.,
                        "x" => 17.,
                        _ => 15.,
                    },
                    if hit.hovered() && glyph == "x" {
                        WHITE
                    } else {
                        t.dim
                    },
                );
                if hit.clicked() {
                    if glyph == "x" {
                        self.ask_exit();
                        c.request_repaint();
                    } else {
                        c.send_viewport_cmd(cmd)
                    }
                }
                end -= 42.;
            }
            end -= 11.;
        } else if self.fullscreen {
            if self
                .art
                .button(
                    ui,
                    center(pos2(end - 19., y), 30., 30.),
                    "minimize",
                    "Exit full screen  F11",
                    17.,
                    t.fg,
                )
                .clicked()
            {
                self.command(&c, "F11", false)
            }
            end -= 39.;
        }
        let selector = center(pos2(r.left() + 19., y), 29., 29.);
        let panel = self.panel == Panel::Tabs;
        ui.painter()
            .rect_filled(selector, 9., if panel { t.hover } else { t.bar });
        if self
            .art
            .button(
                ui,
                selector,
                "chevron-down",
                "Search tabs  Ctrl+Shift+A",
                17.,
                if panel { t.accent } else { t.fg },
            )
            .clicked()
        {
            self.panel(Panel::Tabs)
        }
        let start = r.left() + 40.;
        let mut next = start;
        if self.data.vertical {
            ui.painter().image(
                self.logo.id(),
                center(pos2(start + 12., y), 25., 25.),
                UV,
                WHITE,
            );
            left(
                ui.painter(),
                pos2(start + 29., y),
                "Browserust",
                bold(15.),
                t.fg,
                125.,
            );
            let compact = self.data.rail_collapsed;
            if self
                .art
                .button(
                    ui,
                    center(pos2(start + 146., y), 29., 29.),
                    if compact {
                        "panel-left-open"
                    } else {
                        "panel-left-close"
                    },
                    if compact {
                        "Expand sidebar"
                    } else {
                        "Collapse sidebar"
                    },
                    17.,
                    t.fg,
                )
                .clicked()
            {
                self.data.rail_collapsed = !compact;
                self.dirty = true;
                self.scroll_to = true;
            }
            next += 162.;
        } else {
            let n = self.tabs.len();
            if self.strip_width != r.width() as i32 {
                self.strip_width = r.width() as i32;
                self.scroll_to = true;
            }
            let pins = self.tabs.iter().take_while(|t| t.pinned).count();
            let room = (end - start - 89.).max(200.);
            let mut layout = Strip::new(
                n,
                pins,
                self.active,
                self.strip_offset,
                self.scroll_to,
                room,
            );
            self.scroll_to = false;
            if layout.overflow {
                let slot = Rect::from_min_size(pos2(start, r.top()), vec2(room, r.height()));
                let scroll = if ui.rect_contains_pointer(slot) {
                    c.input(|i| i.raw_scroll_delta.y + i.raw_scroll_delta.x)
                } else {
                    0.
                };
                let mut want = layout.start;
                for (earlier, x, g, name, enabled) in [
                    (
                        true,
                        start + 12.,
                        "chevron-left",
                        "Earlier tabs",
                        layout.start > 0,
                    ),
                    (
                        false,
                        start + room - 14.,
                        "chevron-right",
                        "Later tabs",
                        layout.end < n,
                    ),
                ] {
                    let hit = self.art.button(
                        ui,
                        center(pos2(x, y), 25., 27.),
                        g,
                        name,
                        16.,
                        if enabled {
                            t.fg
                        } else {
                            t.dim.gamma_multiply(0.35)
                        },
                    );
                    if enabled && (hit.clicked() || if earlier { scroll > 0. } else { scroll < 0. })
                    {
                        want = if earlier {
                            want.saturating_sub(1)
                        } else {
                            want + 1
                        }
                    }
                }
                next += 28.;
                if want != layout.start {
                    layout = Strip::new(n, pins, self.active, want, false, room);
                }
            }
            self.strip_offset = layout.start;
            let mut select = None;
            let mut close = None;
            let mut opts = None;
            let mut drop = None;
            let mut positions = vec![];
            let mut drag = None;
            for i in layout.start..layout.end {
                let tab = &self.tabs[i];
                let active = i == self.active;
                let w = if tab.pinned { 43. } else { layout.width };
                let a =
                    Rect::from_min_size(pos2(next, r.top() + 3.), vec2(w - 2., r.height() - 3.));
                positions.push((i, a));
                let hit = ui
                    .interact(a, ui.id().with(("tab", tab.id)), Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let hovered = ui.rect_contains_pointer(a);
                if active || hovered {
                    ui.painter().rect_filled(
                        a,
                        CornerRadius {
                            nw: 10,
                            ne: 10,
                            sw: 0,
                            se: 0,
                        },
                        if active { t.bar } else { t.hover },
                    );
                } else if i + 1 < layout.end && self.active != i + 1 {
                    ui.painter().line_segment(
                        [
                            a.right_center() - vec2(0., 8.),
                            a.right_center() + vec2(0., 8.),
                        ],
                        Stroke::new(1_f32, t.line),
                    );
                }
                let icon = if tab.pinned {
                    a.center()
                } else {
                    a.left_center() + vec2(19., 0.)
                };
                self.tab_icon(ui.painter(), tab, icon);
                if tab.pinned && active {
                    ui.painter().rect_filled(
                        center(a.center_bottom() - vec2(0., 1.), 15., 2.),
                        1.,
                        t.accent,
                    );
                }
                if !tab.pinned {
                    let show_close = active || hovered || w > 173.;
                    left(
                        ui.painter(),
                        a.left_center() + vec2(35., 0.),
                        &title(tab),
                        FontId::proportional(12.5),
                        if active { t.fg } else { t.dim },
                        w - if show_close { 68. } else { 45. },
                    );
                    if show_close
                        && self
                            .art
                            .button(
                                ui,
                                center(a.right_center() - vec2(17., 0.), 21., 21.),
                                "x",
                                &format!("Close tab {}", i + 1),
                                15.,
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
                    opts = Some(i)
                }
                if hit.clicked() {
                    select = Some(i)
                }
                if hit.dragged() || hit.drag_stopped() {
                    drag = Some((i, hit.drag_stopped()));
                }
                hit.on_hover_text(format!("{}\n{}", title(tab), tab.url));
                next += w;
            }
            if let Some((i, stopped)) = drag
                && let Some(pt) = c.input(|i| i.pointer.interact_pos())
                && let Some(&(j, a)) = positions.iter().find(|(j, a)| {
                    a.expand(1.).contains(pt) && self.tabs[*j].pinned == self.tabs[i].pinned
                })
                && j != i
            {
                let x = if i < j { a.right() } else { a.left() };
                ui.painter()
                    .rect_filled(center(pos2(x, y), 2.5, 26.), 2., t.accent);
                if stopped {
                    drop = Some((i, j))
                }
            }
            if let Some(i) = close {
                self.close(i)
            } else if let Some(i) = select {
                self.select(i)
            } else if let Some(i) = opts {
                self.menu_tab = i;
                self.panel(Panel::TabTools)
            } else if let Some((i, j)) = drop {
                self.move_tab(i, j)
            }
            if layout.overflow {
                next = start + room;
            }
        }
        let plus = self.art.button(
            ui,
            center(pos2(next + 17., y + 1.), 29., 29.),
            "plus",
            "New tab  Ctrl+T",
            18.,
            t.dim,
        );
        if plus.clicked() {
            self.open(String::new(), self.tabs[self.active].private)
        } else if plus.secondary_clicked() {
            self.open(String::new(), true)
        }
        let blank = Rect::from_min_max(pos2(next + 35., r.top()), pos2(end, r.bottom()));
        let response = ui.interact(blank, ui.id().with("drag"), Sense::click_and_drag());
        if response.double_clicked() {
            c.send_viewport_cmd(ViewportCommand::Maximized(!maximized))
        }
        if response.drag_started() {
            c.send_viewport_cmd(ViewportCommand::StartDrag)
        }
        if response.middle_clicked() {
            self.open(String::new(), self.tabs[self.active].private)
        }
    }
    pub fn tab_icon(&self, p: &Painter, tab: &Tab, pos: Pos2) {
        let t = self.theme();
        if tab.settings {
            self.art.icon(p, "settings", pos, 18., t.accent)
        } else if tab.private {
            self.art.icon(
                p,
                "hat-glasses",
                pos,
                18.,
                rgb(if self.data.light { 0x6834da } else { 0xcbafff }),
            );
        } else if tab.muted {
            self.art.icon(p, "volume-x", pos, 17., t.dim)
        } else if tab.busy {
            self.art.icon(p, "refresh-cw", pos, 16., t.accent)
        } else if tab.url.is_empty() {
            p.image(self.logo.id(), center(pos, 22., 22.), UV, WHITE);
        } else {
            self.art.mark(p, &tab.url, pos, 16., t.fg);
            if tab.view.is_none() || tab.pause.paused() {
                p.circle_filled(pos + vec2(6., 6.), 5., t.bar);
                self.art.icon(p, "moon", pos + vec2(6., 6.), 9., t.dim);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reveal_active_tab() {
        for n in [1, 4, 9, 23, 100] {
            for pins in [0, n / 2, n] {
                for i in 0..n {
                    let l = Strip::new(n, pins, i, 8, true, 670.);
                    assert!((l.start..l.end).contains(&i));
                    assert!(l.end <= n);
                }
            }
        }
    }
    #[test]
    fn preserve_scroll_when_possible() {
        let a = Strip::new(20, 0, 9, 6, true, 670.);
        let b = Strip::new(20, 0, 7, a.start, true, 670.);
        assert_eq!((a.start, a.end), (b.start, b.end));
    }
}
