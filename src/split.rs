//! Side-by-side browsing shares existing tabs. Web views have separate bounds,
//! navigation and focus. Leaving a pair never closes either page.
use super::*;

#[derive(Clone, Copy)]
pub struct Pair {
    ids: [u64; 2],
    ratio: f32,
}
impl Pair {
    pub fn contains(&self, id: u64) -> bool {
        self.ids.contains(&id)
    }
    fn areas(&self, area: Rect) -> ([Rect; 2], Rect) {
        let divider = area.left() + (self.ratio * area.width()).clamp(220., area.width() - 220.);
        let gutter = Rect::from_min_max(
            pos2(divider - 4., area.top()),
            pos2(divider + 4., area.bottom()),
        );
        (
            [
                Rect::from_min_max(area.min, gutter.left_bottom()),
                Rect::from_min_max(gutter.right_top(), area.max),
            ],
            gutter,
        )
    }
}
impl Browser {
    pub fn partner(&self) -> Option<usize> {
        let pair = self.pair?;
        if !pair.contains(self.tabs[self.active].id) {
            return None;
        }
        self.tabs
            .iter()
            .enumerate()
            .find_map(|(i, tab)| (i != self.active && pair.contains(tab.id)).then_some(i))
    }
    pub fn split_candidate(&self, preferred: usize) -> Option<usize> {
        let current = &self.tabs[self.active];
        if current.url.is_empty() || current.failed {
            return None;
        }
        let eligible = |i: usize| {
            let other = &self.tabs[i];
            i != self.active
                && !other.url.is_empty()
                && !other.failed
                && other.private == current.private
        };
        if preferred != self.active {
            return (preferred < self.tabs.len() && eligible(preferred)).then_some(preferred);
        }
        (0..self.tabs.len())
            .filter(|&i| eligible(i))
            .min_by_key(|i| i.abs_diff(self.active))
    }
    pub fn toggle_split(&mut self, preferred: usize) {
        if self.pair.is_some() {
            self.exit_split();
            return;
        }
        let Some(other) = self.split_candidate(preferred) else {
            self.flash("Open two pages in the same browsing mode");
            return;
        };
        self.panel(Panel::Web);
        self.pair = Some(Pair {
            ids: [self.tabs[self.active].id, self.tabs[other].id],
            ratio: 0.5,
        });
        self.tabs[other].inactive = None;
        self.focus_page = true;
    }
    pub fn exit_split(&mut self) {
        if let Some(other) = self.partner() {
            self.tabs[other].inactive = Some(Instant::now());
        }
        self.pair = None;
        self.second_view = None;
        self.panel(Panel::Web);
        if self.data.economy {
            self.sleep_others()
        }
    }
    pub fn activate_pane(&mut self, i: usize) {
        if Some(i) != self.partner() {
            return;
        }
        self.active = i;
        self.dismiss_search();
        self.panel = Panel::Web;
        self.panel_stack.clear();
        self.scroll_to = true;
        self.focus = false;
        self.focus_page = false;
        self.find = None;
        self.dirty = true;
    }
    pub fn split_layout(&mut self, ui: &mut Ui, area: Rect) -> Option<Rect> {
        let mut pair = self.pair?;
        let other = self.partner()?;
        if self.tabs[other].failed {
            self.exit_split();
            return None;
        }
        // Keep the selected page usable when a drawer consumes most of a small window.
        if area.width() < 540. || area.height() < 180. {
            return None;
        }
        let t = self.theme();
        let (_, gutter) = pair.areas(area);
        let handle = ui
            .interact(
                gutter,
                ui.id().with("split-divider"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeHorizontal)
            .on_hover_text("Drag to resize • Double-click to center");
        if handle.double_clicked() {
            pair.ratio = 0.5;
        } else if handle.dragged()
            && let Some(p) = handle.interact_pointer_pos()
        {
            pair.ratio = ((p.x - area.left()) / area.width()).clamp(0.20, 0.80);
        }
        let (panes, gutter) = pair.areas(area);
        ui.painter().rect_filled(gutter, 0., t.top);
        ui.painter().rect_filled(
            center(gutter.center(), 3., 42.),
            2.,
            if handle.hovered() || handle.dragged() {
                t.accent
            } else {
                t.line
            },
        );
        let mut activate = None;
        let mut quit = false;
        let mut swap = false;
        for (side, r) in panes.iter().enumerate() {
            let active = self.tabs[self.active].id == pair.ids[side];
            let tab = &self.tabs[if active { self.active } else { other }];
            let header = Rect::from_min_size(r.min, vec2(r.width(), 34.));
            let hit = ui
                .interact(header, ui.id().with(("pane", side)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(&tab.url);
            let p = ui.painter();
            p.rect_filled(
                header,
                0.,
                if active || hit.hovered() {
                    t.hover
                } else {
                    t.bar
                },
            );
            if active {
                p.rect_filled(
                    Rect::from_min_size(
                        header.left_bottom() - vec2(0., 2.),
                        vec2(header.width(), 2.),
                    ),
                    0.,
                    t.accent,
                );
            }
            let at = header.left_center() + vec2(20., 0.);
            self.art.mark(p, &tab.url, at, 16., t.fg);
            left(
                p,
                at + vec2(17., 0.),
                &host(&tab.url),
                bold(12.5),
                if active { t.fg } else { t.dim },
                r.width() - 82.,
            );
            if hit.clicked() && !active {
                activate = Some(other);
            }
            let (icon, label) = if side == 0 {
                ("arrow-left-right", "Swap pages")
            } else {
                ("x", "Exit split view and keep both tabs")
            };
            if self
                .art
                .button(
                    ui,
                    center(header.right_center() - vec2(19., 0.), 26., 26.),
                    icon,
                    label,
                    16.,
                    t.dim,
                )
                .clicked()
            {
                if side == 0 { swap = true } else { quit = true }
            }
        }
        if quit {
            self.exit_split();
            ui.ctx().request_repaint();
            return None;
        }
        if swap {
            pair.ids.swap(0, 1);
            ui.ctx().request_repaint();
        }
        self.pair = Some(pair);
        if let Some(i) = activate {
            self.activate_pane(i);
            self.focus_page = true;
            ui.ctx().request_repaint();
        }
        let side = usize::from(self.tabs[self.active].id == pair.ids[1]);
        let page = |mut r: Rect| {
            r.min.y += 34.;
            r
        };
        self.second_view = Some((self.tabs[self.partner()?].id, page(panes[1 - side])));
        Some(page(panes[side]))
    }
    #[cfg(target_os = "macos")]
    pub fn sync_pane(&mut self, c: &Context) {
        use wry::WebViewExtMacOS;
        if self.second_view.is_none() {
            return;
        }
        let Some(other) = self.partner() else { return };
        if let Some(v) = &self.tabs[other].view
            && let Some(responder) = v.ns_window().firstResponder()
            && let Some(view) = responder.downcast_ref::<objc2_app_kit::NSView>()
            && view.isDescendantOf(&v.webview())
        {
            self.activate_pane(other)
        }
        c.request_repaint_after(Duration::from_millis(140));
    }
}
