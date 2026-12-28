//! Named snapshots of regular tabs. Only the chosen tab loads on restore.
use super::*;
use panels::{field, hint, primary, section};
use std::collections::HashSet;

#[derive(Default)]
pub struct GroupsUi {
    expanded: Option<usize>,
    removing: bool,
    editing: bool,
    name: String,
    pages: Vec<(bool, profile::Link)>,
    focus: bool,
}
impl GroupsUi {
    pub fn cancel_edit(&mut self) -> bool {
        if self.editing || self.removing {
            *self = Default::default();
            true
        } else {
            false
        }
    }
}
impl Browser {
    fn regular_pages(&self) -> Vec<profile::Link> {
        let mut urls = HashSet::new();
        self.tabs
            .iter()
            .filter(|tab| !tab.private && !tab.url.is_empty() && urls.insert(&tab.url))
            .map(|tab| profile::Link {
                photo: String::new(),
                name: title(tab),
                url: tab.url.clone(),
            })
            .collect()
    }
    pub fn edit_group(&mut self, index: Option<usize>) {
        let g = index.and_then(|i| self.data.groups.get(i));
        let mut pages = g.map(|v| v.pages.clone()).unwrap_or_default();
        let original = pages.len();
        let open = self.regular_pages();
        if g.is_some() {
            let saved: HashSet<_> = pages.iter().map(|l| l.url.clone()).collect();
            pages.extend(open.into_iter().filter(|l| !saved.contains(&l.url)));
        } else {
            pages = open;
        }
        self.groups = GroupsUi {
            expanded: index,
            editing: true,
            name: g.map(|v| v.name.clone()).unwrap_or_default(),
            pages: pages
                .into_iter()
                .enumerate()
                .map(|(i, l)| (g.is_none() || i < original, l))
                .collect(),
            focus: true,
            ..Default::default()
        };
    }
    pub fn save_group(&mut self) -> bool {
        let name: String = self.groups.name.trim().chars().take(60).collect();
        if name.is_empty() {
            self.flash("Name your tab group");
            self.groups.focus = true;
            return false;
        }
        let existing = self.groups.expanded;
        if self
            .data
            .groups
            .iter()
            .enumerate()
            .any(|(i, g)| Some(i) != existing && g.name.to_lowercase() == name.to_lowercase())
        {
            self.flash("That group name is in use");
            return false;
        }
        let pages: Vec<_> = self
            .groups
            .pages
            .iter()
            .filter(|(on, l)| *on && allowed(&l.url))
            .map(|(_, l)| l.clone())
            .collect();
        if pages.is_empty() {
            self.flash("Choose at least one page");
            return false;
        }
        let group = TabGroup { name, pages };
        let index = match existing {
            Some(i) if i < self.data.groups.len() => {
                self.data.groups[i] = group;
                i
            }
            _ => {
                self.data.groups.insert(0, group);
                0
            }
        };
        self.groups = GroupsUi {
            expanded: Some(index),
            ..Default::default()
        };
        self.rail_group = Some(self.data.groups[index].name.clone());
        self.dirty = true;
        self.flash("Tab group saved");
        true
    }
    pub fn open_group(&mut self, i: usize) {
        let Some(g) = self.data.groups.get(i) else {
            return;
        };
        let pages = g.pages.clone();
        let private = self.tabs[self.active].private;
        let mut first = None;
        let mut created = 0;
        for link in pages {
            if !allowed(&link.url) {
                continue;
            }
            let n = if let Some(idx) = self
                .tabs
                .iter()
                .position(|tab| tab.private == private && tab.url == link.url)
            {
                idx
            } else {
                self.background(link.url);
                let idx = self.tabs.len() - 1;
                self.tabs[idx].title = link.name;
                created += 1;
                idx
            };
            first.get_or_insert(n);
        }
        if let Some(idx) = first {
            self.select(idx);
            self.flash(&match created {
                0 => "All pages already open".into(),
                1 => "Opened 1 new tab".into(),
                n => format!("Opened {n} new tabs"),
            })
        }
    }
    fn open_group_page(&mut self, page: profile::Link) {
        let private = self.tabs[self.active].private;
        if let Some(i) = self
            .tabs
            .iter()
            .position(|tab| tab.url == page.url && tab.private == private)
        {
            self.select(i);
        } else {
            self.open(page.url, private);
            self.tabs[self.active].title = page.name;
        }
    }

    pub(super) fn rail_groups(&mut self, ui: &mut Ui) {
        let t = self.theme();
        let can_save = self
            .tabs
            .iter()
            .any(|tab| !tab.private && !tab.url.is_empty());
        ui.horizontal(|ui| {
            let width = ui.available_width() - if can_save { 36. } else { 0. };
            ui.allocate_ui(vec2(width, 32.), |ui| {
                ui.set_width(width);
                if self.row(ui, "layers", "Tab groups", "") {
                    self.panel(Panel::Groups);
                }
            });
            if can_save {
                let (r, _) = ui.allocate_exact_size(vec2(28., 28.), Sense::hover());
                if self
                    .art
                    .button(ui, r, "plus", "Save a group from open tabs", 17., t.dim)
                    .clicked()
                {
                    if self.panel != Panel::Groups {
                        self.panel(Panel::Groups);
                    }
                    self.edit_group(None);
                }
            }
        });
        let private = self.tabs[self.active].private;
        for (index, group) in self.data.groups.iter().enumerate() {
            let expanded = self.rail_group.as_ref() == Some(&group.name);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
            let mut label = r;
            label.max.x -= 30.;
            let h = ui
                .interact(label, ui.id().with(("rail-group", index)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            h.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, expanded, &group.name));
            if h.hovered() || h.has_focus() {
                ui.painter().rect_filled(label, 7., t.hover);
            }
            self.art.icon(
                ui.painter(),
                if expanded {
                    "chevron-down"
                } else {
                    "chevron-right"
                },
                label.left_center() + vec2(13., 0.),
                15.,
                t.dim,
            );
            left(
                ui.painter(),
                label.left_center() + vec2(27., 0.),
                &group.name,
                bold(13.),
                t.fg,
                label.width() - 52.,
            );
            text(
                ui.painter(),
                label.right_center() - vec2(12., 0.),
                &group.pages.len().to_string(),
                FontId::proportional(11.),
                t.dim,
            );
            if h.clicked() {
                self.rail_group = (!expanded).then(|| group.name.clone());
            }
            if h.secondary_clicked() {
                if self.panel != Panel::Groups {
                    self.panel(Panel::Groups);
                }
                self.edit_group(Some(index));
                return;
            }
            h.on_hover_text(format!("{} • Right-click to edit", group.name));
            if self
                .art
                .button(
                    ui,
                    center(r.right_center() - vec2(14., 0.), 27., 27.),
                    "arrow-up-right",
                    if private {
                        "Open group in private tabs"
                    } else {
                        "Open group"
                    },
                    16.,
                    t.dim,
                )
                .clicked()
            {
                self.open_group(index);
                return;
            }
            if !expanded {
                continue;
            }
            for page in &group.pages {
                let (r, h) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::click());
                let h = h.on_hover_cursor(CursorIcon::PointingHand);
                let live = self
                    .tabs
                    .iter()
                    .position(|tab| tab.url == page.url && tab.private == private);
                let mut row = r;
                row.min.x += 21.;
                if h.hovered() || h.has_focus() || live == Some(self.active) {
                    ui.painter().rect_filled(row, 7., t.hover);
                }
                let line = r.left_center().x + 13.;
                ui.painter().vline(
                    line,
                    r.top() - 4. ..=r.bottom() + 4.,
                    Stroke::new(1_f32, t.line),
                );
                self.art.mark(
                    ui.painter(),
                    &page.url,
                    row.left_center() + vec2(14., 0.),
                    15.,
                    t.fg,
                );
                left(
                    ui.painter(),
                    row.left_center() + vec2(29., 0.),
                    &page.name,
                    FontId::proportional(12.5),
                    t.fg,
                    row.width() - 46.,
                );
                if live.is_some() {
                    ui.painter()
                        .circle_filled(row.right_center() - vec2(9., 0.), 3., t.accent);
                }
                if h.clicked() {
                    self.open_group_page(page.clone());
                    return;
                }
                if h.middle_clicked() {
                    self.background(page.url.clone());
                    return;
                }
                h.on_hover_text(&page.url);
            }
        }
    }
    fn group_editor(&mut self, ui: &mut Ui) {
        let t = self.theme();
        section(
            ui,
            if self.groups.expanded.is_some() {
                "Edit group"
            } else {
                "Save open tabs"
            },
        );
        let h = field(ui, &mut self.groups.name, "Group name");
        if self.groups.focus {
            h.request_focus();
            self.groups.focus = false
        }
        let enter = h.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let count = self.groups.pages.iter().filter(|(on, _)| *on).count();
        let save = ui
            .horizontal(|ui| {
                let save = primary(ui, "Save group", t.accent);
                if ui.button("Cancel").clicked() {
                    self.groups = GroupsUi::default();
                    return false;
                }
                hint(ui, &format!("{count} selected"));
                save || enter
            })
            .inner;
        if save && self.save_group() {
            return;
        }
        ui.add_space(6.);
        hint(ui, "Choose the pages to keep. Private tabs are excluded.");
        ui.separator();
        for (on, link) in &mut self.groups.pages {
            let (r, h) = ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::click());
            let h = h.on_hover_cursor(CursorIcon::PointingHand);
            if h.clicked() {
                *on = !*on;
            }
            if h.hovered() || h.has_focus() {
                ui.painter().rect_filled(r, 9., t.hover);
            }
            let pos = r.left_center() + vec2(16., 0.);
            self.art.mark(ui.painter(), &link.url, pos, 18., t.fg);
            left(
                ui.painter(),
                pos + vec2(20., -9.),
                &link.name,
                bold(13.),
                t.fg,
                r.width() - 71.,
            );
            left(
                ui.painter(),
                pos + vec2(20., 9.),
                &host(&link.url),
                FontId::proportional(12.),
                t.dim,
                r.width() - 71.,
            );
            let check = r.right_center() - vec2(15., 0.);
            ui.painter().rect_filled(
                center(check, 18., 18.),
                6.,
                if *on { t.accent } else { t.field },
            );
            if *on {
                self.art
                    .icon(ui.painter(), "check", check, 15., rgb(0x171820));
            }
            h.on_hover_text(&link.url);
        }
    }
    pub fn group_list(&mut self, ui: &mut Ui) {
        if self.groups.editing {
            self.group_editor(ui);
            return;
        }
        let t = self.theme();
        let can_create = self
            .tabs
            .iter()
            .any(|tab| !tab.private && !tab.url.is_empty());
        if can_create && primary(ui, "Save open tabs", t.accent) {
            self.edit_group(None);
            return;
        }
        if self.data.groups.is_empty() {
            ui.add_space(34.);
            ui.vertical_centered(|ui|{
                let (r,_)=ui.allocate_exact_size(vec2(54.,54.),Sense::hover());
                ui.painter().circle_filled(r.center(),27.,t.field);
                self.art.icon(ui.painter(),"layers",r.center(),24.,if self.data.light{t.fg}else{t.accent});
                ui.add_space(8.);
                ui.label(RichText::new("Come back to a set of tabs").font(bold(15.)));
                hint(ui,"Open a few regular pages, then save them as a group. Only the first page loads when you reopen it.");
            });
            return;
        }
        if self.tabs[self.active].private {
            hint(ui, "Groups open in private tabs here.");
        } else {
            hint(
                ui,
                "Open a group to continue. Pages already open are reused.",
            );
        }
        ui.add_space(6.);
        for i in 0..self.data.groups.len() {
            let g = &self.data.groups[i];
            let open = self.groups.expanded == Some(i);
            let (r, h) = ui.allocate_exact_size(vec2(ui.available_width(), 62.), Sense::click());
            let h = h.on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().rect_filled(
                r,
                11.,
                if open || h.hovered() || h.has_focus() {
                    t.hover
                } else {
                    t.field
                },
            );
            let a = r.left_center();
            self.art.icon(
                ui.painter(),
                if open {
                    "chevron-down"
                } else {
                    "chevron-right"
                },
                a + vec2(17., 0.),
                16.,
                t.dim,
            );
            left(
                ui.painter(),
                a + vec2(35., -11.),
                &g.name,
                bold(14.),
                t.fg,
                r.width() - 91.,
            );
            let mut dx = 43.;
            for link in g.pages.iter().take(4) {
                self.art
                    .mark(ui.painter(), &link.url, a + vec2(dx, 11.), 15., t.fg);
                dx += 21.;
            }
            let n = g.pages.len();
            left(
                ui.painter(),
                a + vec2(dx, 11.),
                &format!("{n} {}", if n == 1 { "page" } else { "pages" }),
                FontId::proportional(12.),
                t.dim,
                r.width() - dx - 42.,
            );
            if self
                .art
                .button(
                    ui,
                    center(r.right_center() - vec2(23., 0.), 32., 32.),
                    "arrow-up-right",
                    "Open group",
                    20.,
                    t.fg,
                )
                .clicked()
            {
                self.open_group(i);
                return;
            }
            if h.clicked() {
                self.groups.expanded = (!open).then_some(i);
                self.groups.removing = false;
            }
            if !open {
                continue;
            }
            if self.groups.removing {
                hint(ui, "Delete this group? Open tabs stay where they are.");
                let delete = ui
                    .horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.groups.removing = false;
                        }
                        primary(ui, "Delete group", t.accent)
                    })
                    .inner;
                if delete {
                    self.data.groups.remove(i);
                    self.groups = GroupsUi::default();
                    self.dirty = true;
                    self.flash("Group deleted");
                    return;
                }
            } else {
                let action = ui
                    .horizontal(|ui| {
                        if primary(ui, "Open all", t.accent) {
                            1
                        } else if ui.button("Edit").clicked() {
                            2
                        } else if ui.button("Delete").clicked() {
                            3
                        } else {
                            0
                        }
                    })
                    .inner;
                match action {
                    1 => {
                        self.open_group(i);
                        return;
                    }
                    2 => {
                        self.edit_group(Some(i));
                        return;
                    }
                    3 => {
                        self.groups.removing = true;
                        return;
                    }
                    _ => {}
                }
            }
            for link in &g.pages {
                let (r, h) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 33.), Sense::click());
                let h = h.on_hover_cursor(CursorIcon::PointingHand);
                if h.hovered() || h.has_focus() {
                    ui.painter().rect_filled(r, 8., t.hover);
                }
                self.art.mark(
                    ui.painter(),
                    &link.url,
                    r.left_center() + vec2(18., 0.),
                    17.,
                    t.fg,
                );
                left(
                    ui.painter(),
                    r.left_center() + vec2(36., 0.),
                    &link.name,
                    FontId::proportional(13.),
                    t.fg,
                    r.width() - 45.,
                );
                if h.clicked() {
                    self.open_group_page(link.clone());
                    return;
                }
                if h.middle_clicked() {
                    self.background(link.url.clone());
                    return;
                }
                h.on_hover_text(&link.url);
            }
            ui.add_space(6.);
        }
    }
}
