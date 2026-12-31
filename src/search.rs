use super::*;
const LIMIT: usize = 6;
const HEIGHT: f32 = 47.;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Switch(u64),
    Group(usize),
    ToggleRail,
    Open(String),
    Panel(Panel),
    Action(&'static str, bool),
}
#[derive(Clone, Debug)]
pub struct Match {
    pub target: Target,
    name: String,
    detail: String,
    kind: &'static str,
    icon: &'static str,
}
pub struct CachedResults {
    tab: u64,
    input: String,
    quick: bool,
    matches: std::rc::Rc<[Match]>,
}

fn paint_address(p: &Painter, r: Rect, raw: &str, t: art::Theme) {
    use url::Position;
    let Ok(url) = url::Url::parse(raw) else {
        return;
    };
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    for (part, font_id, color) in [
        (
            &url[..Position::BeforeHost],
            FontId::proportional(13.5),
            t.dim,
        ),
        (
            &url[Position::BeforeHost..Position::AfterPort],
            bold(13.5),
            t.fg,
        ),
        (
            &url[Position::AfterPort..],
            FontId::proportional(13.5),
            t.dim,
        ),
    ] {
        job.append(
            part,
            0.,
            TextFormat {
                font_id,
                color,
                ..Default::default()
            },
        );
    }
    let g = p.layout_job(job);
    p.galley(r.left_center() - vec2(0., g.size().y * 0.5), g, t.fg);
}
impl Match {
    fn page(name: String, url: &str, kind: &'static str, target: Target) -> Self {
        Self {
            target,
            name,
            detail: url.into(),
            kind,
            icon: "",
        }
    }
}
pub fn rows_available(h: f32) -> usize {
    ((h - 12.) / HEIGHT).floor().max(0.) as usize
}
pub fn navigate(c: &Context, n: usize, idx: &mut Option<usize>) {
    if n == 0 {
        *idx = None;
        return;
    }
    if c.input(|i| i.key_pressed(Key::ArrowDown)) {
        *idx = Some(idx.map_or(0, |v| (v + 1) % n))
    }
    if c.input(|i| i.key_pressed(Key::ArrowUp)) {
        *idx = Some(idx.map_or(n - 1, |v| (v + n - 1) % n))
    }
}
fn relevant(name: &str, url: &str, words: &[&str]) -> bool {
    if words.is_empty() {
        return true;
    }
    let name = name.to_lowercase();
    let url = url.to_lowercase();
    words.iter().all(|w| name.contains(w) || url.contains(w))
}
fn commands() -> [(&'static str, &'static str, &'static str, Target); 24] {
    [
        ("New tab", "Ctrl+T", "plus", Target::Action("T", false)),
        (
            "Extensions",
            "Install add-ons and manage access",
            "puzzle",
            Target::Panel(Panel::Extensions),
        ),
        (
            "Password vault",
            "Encrypted on this device",
            "lock-keyhole",
            Target::Panel(Panel::Vault),
        ),
        (
            "Ad blocker",
            "Site exceptions and custom filters",
            "shield-check",
            Target::Panel(Panel::Protection),
        ),
        (
            "Theme designer",
            "Create, import and share colors",
            "palette",
            Target::Panel(Panel::Themes),
        ),
        (
            "Switch tab layout",
            "Vertical or horizontal tabs",
            "panel-left",
            Target::ToggleRail,
        ),
        (
            "Toggle split view",
            "Ctrl+Shift+E",
            "columns-2",
            Target::Action("E", true),
        ),
        (
            "Tab groups",
            "Save and reopen a set of tabs",
            "layers",
            Target::Panel(Panel::Groups),
        ),
        (
            "New private tab",
            "Ctrl+Shift+N",
            "hat-glasses",
            Target::Action("N", true),
        ),
        (
            "Reopen closed tab",
            "Ctrl+Shift+T",
            "clock-arrow-up",
            Target::Action("T", true),
        ),
        (
            "Layout and toolbar",
            "Clock, tiles and wallpaper crop",
            "sliders-horizontal",
            Target::Panel(Panel::Personal),
        ),
        (
            "Customize start page",
            "Wallpaper, shortcuts, tabs",
            "palette",
            Target::Panel(Panel::Customize),
        ),
        (
            "Settings",
            "Home page, startup & memory",
            "settings",
            Target::Panel(Panel::Settings),
        ),
        (
            "Search open tabs",
            "Ctrl+Shift+A",
            "panels-top-left",
            Target::Panel(Panel::Tabs),
        ),
        (
            "Bookmarks",
            "Ctrl+Shift+O",
            "star",
            Target::Panel(Panel::Bookmarks),
        ),
        (
            "Reading list",
            "Pages saved for later",
            "book-open",
            Target::Panel(Panel::Reading),
        ),
        (
            "History",
            "Ctrl+H",
            "history",
            Target::Panel(Panel::History),
        ),
        (
            "Downloads",
            "Ctrl+J",
            "download",
            Target::Panel(Panel::Downloads),
        ),
        (
            "Search engine",
            "Change default provider",
            "search",
            Target::Panel(Panel::Engines),
        ),
        (
            "Privacy",
            "Site permissions and suggestions",
            "shield-check",
            Target::Panel(Panel::Privacy),
        ),
        (
            "Toggle bookmarks bar",
            "Ctrl+Shift+B",
            "panel-top",
            Target::Action("B", true),
        ),
        (
            "Full screen",
            "F11",
            "maximize",
            Target::Action("F11", false),
        ),
        (
            "Find on page",
            "Ctrl+F",
            "text-search",
            Target::Action("F", false),
        ),
        (
            "Print this page",
            "Ctrl+P",
            "printer",
            Target::Action("P", false),
        ),
    ]
}
impl Browser {
    // A long bookmarks file should only be searched once per changed query.
    pub fn suggestions(&mut self, home: bool) -> std::rc::Rc<[Match]> {
        let input = if home {
            &self.home_input
        } else {
            &self.address
        };
        let quick = !home && self.quick_search;
        let id = self.tabs[self.active].id;
        if let Some(cached) = &self.matches
            && cached.tab == id
            && cached.input == *input
            && cached.quick == quick
        {
            return cached.matches.clone();
        }
        let matches: std::rc::Rc<[Match]> = self.search_results(input, quick).into();
        self.matches = Some(CachedResults {
            tab: id,
            input: input.clone(),
            quick,
            matches: matches.clone(),
        });
        matches
    }
    pub fn search_results(&self, raw: &str, quick: bool) -> Vec<Match> {
        let query = raw.trim().to_lowercase();
        let only_actions = query.starts_with('>');
        let q = query.trim_start_matches('>').trim();
        if q.is_empty() && !quick && !only_actions {
            return vec![];
        }
        let mut results = vec![];
        let private = self.tabs[self.active].private;
        let words: Vec<&str> = q.split_whitespace().collect();
        if !only_actions && (quick || (!private && !self.data.no_suggestions)) {
            for (i, t) in self.tabs.iter().enumerate() {
                if i == self.active || t.url.is_empty() || t.private != private {
                    continue;
                }
                let name = title(t);
                if relevant(&name, &t.url, &words) {
                    results.push(Match::page(
                        name,
                        &t.url,
                        "Switch to tab",
                        Target::Switch(t.id),
                    ));
                    if results.len() == LIMIT {
                        return results;
                    }
                }
            }
        }
        if quick && !private && !only_actions && !q.is_empty() {
            for (i, g) in self.data.groups.iter().enumerate() {
                if relevant(&g.name, "", &words) {
                    results.push(Match {
                        target: Target::Group(i),
                        name: g.name.clone(),
                        detail: format!("{} saved • Open group", g.pages.len()),
                        kind: "Tab group",
                        icon: "layers",
                    });
                    if results.len() == LIMIT {
                        return results;
                    }
                }
            }
        }
        if !only_actions && !self.data.no_suggestions && !private && !q.is_empty() {
            for (list, kind) in [
                (&self.data.bookmarks, "Bookmark"),
                (&self.data.reading, "Reading list"),
                (&self.data.history, "History"),
            ] {
                for url in list {
                    let name = self
                        .data
                        .page_name(url)
                        .map(String::as_str)
                        .unwrap_or_default();
                    if !relevant(name, url, &words) || results.iter().any(|r| r.detail == *url) {
                        continue;
                    }
                    results.push(Match::page(
                        if name.is_empty() {
                            host(url)
                        } else {
                            name.into()
                        },
                        url,
                        kind,
                        Target::Open(url.clone()),
                    ));
                    if results.len() == LIMIT {
                        return results;
                    }
                }
            }
        }
        if only_actions || quick {
            for (name, detail, icon, target) in commands() {
                if target == Target::Action("E", true)
                    && self.pair.is_none()
                    && self.split_candidate(self.active).is_none()
                {
                    continue;
                }
                if self.closed.is_empty() && target == Target::Action("T", true) {
                    continue;
                }
                if self.tabs[self.active].url.is_empty()
                    && matches!(target, Target::Action("F" | "P", _))
                {
                    continue;
                }
                if !relevant(name, detail, &words) {
                    continue;
                }
                results.push(Match {
                    target,
                    name: name.into(),
                    detail: key_labels(detail).into_owned(),
                    kind: "Command",
                    icon,
                });
                if results.len() == LIMIT {
                    break;
                }
            }
        }
        results
    }
    pub fn launch(&mut self, c: &Context, item: Match) {
        self.suggest = false;
        self.editing = false;
        c.memory_mut(|m| m.surrender_focus(Id::new("address")));
        self.quick_search = false;
        self.suggestion = None;
        self.home_highlight = None;
        self.address = self.tabs[self.active].url.clone();
        self.home_input.clear();
        match item.target {
            Target::Switch(id) => {
                if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                    self.select(i)
                }
            }
            Target::Open(url) => self.go(&url),
            Target::Group(i) => self.open_group(i),
            Target::ToggleRail => {
                self.data.vertical = !self.data.vertical;
                self.scroll_to = true;
                self.dirty = true;
            }
            Target::Panel(p) => self.panel(p),
            Target::Action(key, shift) => self.command(c, key, shift),
        }
        c.request_repaint()
    }
    pub fn result_list(
        &self,
        ui: &mut Ui,
        r: Rect,
        items: &[Match],
        selected: Option<usize>,
        home: bool,
    ) -> Option<Match> {
        let n = items.len().min(rows_available(r.height()));
        if n == 0 {
            return None;
        }
        let t = self.theme();
        let outer = Rect::from_min_size(r.min, vec2(r.width(), n as f32 * HEIGHT + 12.));
        let p = ui.painter();
        if home {
            p.add(
                Shadow {
                    offset: [0, 8],
                    blur: 28,
                    spread: 0,
                    color: Color32::from_black_alpha(65),
                }
                .as_shape(outer, 18),
            );
        }
        p.rect_filled(outer, if home { 18. } else { 11. }, t.bar);
        p.rect_stroke(
            outer,
            if home { 18. } else { 11. },
            Stroke::new(1_f32, t.line),
            StrokeKind::Inside,
        );
        for (i, item) in items.iter().take(n).enumerate() {
            let row = Rect::from_min_size(
                outer.min + vec2(6., 6. + i as f32 * HEIGHT),
                vec2(outer.width() - 12., HEIGHT),
            );
            let hit = ui
                .interact(row, ui.id().with(("result", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if Some(i) == selected || hit.hovered() {
                p.rect_filled(row, 9., t.hover);
            }
            let start = row.left_center();
            if item.icon.is_empty() {
                self.art
                    .mark(p, &item.detail, start + vec2(21., 0.), 19., t.fg)
            } else {
                self.art
                    .icon(p, item.icon, start + vec2(21., 0.), 18., t.dim)
            }
            let wide = row.width() > 328.;
            let w = row.width() - if wide { 164. } else { 76. };
            left(p, start + vec2(42., -9.), &item.name, bold(13.), t.fg, w);
            left(
                p,
                start + vec2(42., 9.),
                &item.detail,
                FontId::proportional(11.5),
                t.dim,
                w,
            );
            if wide {
                p.text(
                    row.right_center() - vec2(36., 0.),
                    Align2::RIGHT_CENTER,
                    item.kind,
                    FontId::proportional(11.5),
                    t.dim,
                );
            }
            self.art.icon(
                p,
                if Some(i) == selected {
                    "corner-down-left"
                } else {
                    "arrow-up-right"
                },
                row.right_center() - vec2(18., 0.),
                15.,
                t.dim,
            );
            if hit.clicked() {
                return Some(item.clone());
            }
        }
        None
    }
    pub fn address_input(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme();
        let c = ui.ctx().clone();
        let id = Id::new("address");
        let settings_url = String::from("browserust://settings");
        let page = if self.tabs[self.active].settings {
            &settings_url
        } else {
            &self.tabs[self.active].url
        };
        if !page.is_empty()
            && !self.focus
            && !self.editing
            && !self.suggest
            && !self.quick_search
            && !ui.memory(|m| m.has_focus(id))
        {
            self.address.clone_from(page);
            let hit = ui
                .interact(r, id, Sense::click())
                .on_hover_cursor(CursorIcon::Text);
            paint_address(ui.painter(), r, page, t);
            if hit.clicked() || hit.gained_focus() {
                // A native child can own keyboard focus even while egui sees pointer input.
                self.command(&c, "L", false);
                c.request_repaint()
            }
            return;
        }
        let mut sub = ui.new_child(
            UiBuilder::new()
                .max_rect(r)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let hint = if self.quick_search {
            "Find tabs, pages and commands"
        } else {
            "Search or enter an address"
        };
        let mut out = TextEdit::singleline(&mut self.address)
            .id(Id::new("address"))
            .hint_text(RichText::new(hint).color(t.dim))
            .font(FontId::proportional(13.5))
            .margin(Margin::ZERO)
            .frame(false)
            .desired_width(r.width())
            .show(&mut sub);
        let hit = out.response;
        if self.focus || hit.gained_focus() {
            self.focus = false;
            hit.request_focus();
            self.engine_picker = false;
            out.state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(self.address.chars().count()),
                )));
            out.state.store(&c, hit.id);
        }
        self.editing =
            hit.has_focus() || (ui.memory(|m| m.has_focus(id)) && !c.input(|i| i.focused));
        if hit.is_pointer_button_down_on() {
            self.focus_page = false;
            if let Some(view) = &self.tabs[self.active].view {
                let _ = view.focus_parent();
            }
        }
        let modes = self.quick_search || self.address.trim_start().starts_with('>');
        if hit.changed() || self.quick_search {
            if hit.changed() {
                self.suggestion = None;
            }
            self.suggest = modes || !self.suggestions(false).is_empty()
        }
        let enter = hit.lost_focus() && c.input(|i| i.key_pressed(Key::Enter));
        if self.suggest {
            let items = self.suggestions(false);
            let visible = items.len().min(rows_available(
                c.content_rect().height() - r.bottom() - 118.,
            ));
            if modes && self.suggestion.is_none() && visible > 0 {
                self.suggestion = Some(0)
            }
            navigate(&c, visible, &mut self.suggestion);
            if enter {
                if let Some(item) = self.suggestion.and_then(|i| items.get(i)).cloned() {
                    self.launch(&c, item);
                    return;
                }
                if self.address.trim_start().starts_with('>') {
                    self.flash("No matching command");
                    self.dismiss_search();
                    return;
                }
            }
        }
        if enter && !self.address.trim().is_empty() {
            self.go(&self.address.clone())
        } else if !self.editing && !self.suggest {
            self.address.clone_from(&self.tabs[self.active].url)
        }
    }
    pub fn dismiss_search(&mut self) {
        self.matches = None;
        self.suggest = false;
        self.suggestion = None;
        self.quick_search = false;
        self.editing = false;
        self.address.clone_from(&self.tabs[self.active].url);
    }
    pub fn show_suggestions(&mut self, ui: &mut Ui, area: Rect, body: Rect) -> f32 {
        let items = self.suggestions(false);
        let count = items.len().min(rows_available(body.height() - 90.));
        let h = if count == 0 {
            42.
        } else {
            count as f32 * HEIGHT + 12.
        };
        let r = Rect::from_min_size(pos2(area.left(), body.top()), vec2(area.width(), h));
        let t = self.theme();
        let overlay = self.tabs[self.active].url.is_empty();
        let r = if overlay {
            r.translate(vec2(0., 8.))
        } else {
            r
        };
        if !overlay {
            ui.painter().rect_filled(
                Rect::from_min_size(body.min, vec2(body.width(), h + 6.)),
                0.,
                t.bar,
            );
        } else if count == 0 {
            ui.painter().rect_filled(r, 12., t.bar);
        }
        if count == 0 {
            left(
                ui.painter(),
                r.left_center() + vec2(13., 0.),
                if self.address.trim_start().starts_with('>') {
                    "No matching command"
                } else {
                    "Press Enter to search the web"
                },
                FontId::proportional(13.),
                t.dim,
                r.width() - 20.,
            );
        } else if let Some(item) = self.result_list(ui, r, &items, self.suggestion, overlay) {
            self.launch(ui.ctx(), item)
        }
        if !self.editing
            && !ui.input(|i| {
                i.pointer.interact_pos().is_some_and(|p| r.contains(p)) && i.pointer.any_down()
            })
        {
            self.dismiss_search();
            ui.ctx().request_repaint();
        }
        h + 6.
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn match_across_name_and_address() {
        assert!(relevant(
            "History of navigation",
            "https://example.org",
            &["hist", "exam"]
        ));
        assert!(!relevant("History", "https://example.org", &["missing"]));
    }
}
