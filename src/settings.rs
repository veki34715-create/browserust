//! Native settings tab. It never has a WebView, site permissions or a session URL.
use super::*;
use panels::{hint, primary, section};
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub updates: bool,
    pub folder: Option<PathBuf>,
    pub auto_download: bool,
    pub startup: u8,
    pub pages: Vec<String>,
    pub history: usize,
    pub closed: usize,
    pub deny_popups: bool,
    pub devtools: bool,
    pub gestures: bool,
    pub autoplay: bool,
    pub language: usize,
    pub name: String,
    pub avatar: usize,
    pub clear_exit: bool,
    pub large_text: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            updates: true,
            folder: None,
            auto_download: false,
            startup: 0,
            pages: vec![],
            history: 500,
            closed: 25,
            deny_popups: false,
            devtools: true,
            gestures: true,
            autoplay: false,
            language: 0,
            name: "Personal".into(),
            avatar: 0,
            clear_exit: false,
            large_text: false,
        }
    }
}
const LANG: [(&str, &str); 12] = [
    ("Automatic", ""),
    ("English", "en"),
    ("Hrvatski", "hr"),
    ("Deutsch", "de"),
    ("Español", "es"),
    ("Français", "fr"),
    ("Italiano", "it"),
    ("Português", "pt"),
    ("Nederlands", "nl"),
    ("Polski", "pl"),
    ("Türkçe", "tr"),
    ("Svenska", "sv"),
];
const AVATARS: [&str; 6] = [
    "user-round",
    "compass",
    "mountain",
    "trees",
    "moon",
    "heart",
];
impl Prefs {
    pub fn normalize(&mut self) {
        self.history = self.history.clamp(50, 10000);
        self.closed = self.closed.clamp(1, 100);
        self.pages.retain(|p| allowed(p) && p.len() <= 8192);
        self.pages.truncate(32);
        if self.startup > 3 {
            self.startup = 0
        }
        if self.language >= LANG.len() {
            self.language = 0
        }
        self.avatar %= AVATARS.len();
        self.name = self.name.chars().take(32).collect();
    }
    pub fn localize(&self, url: &mut String, engine: usize) {
        if self.language == 0 {
            return;
        }
        let l = LANG[self.language].1;
        let param = match engine {
            1 => "hl",
            2 => "search_lang",
            3 => "setlang",
            _ => return,
        };
        if let Ok(mut u) = url::Url::parse(url)
            && url.starts_with(SEARCH[engine].1)
            && u.query_pairs().any(|(k, _)| k == "q")
        {
            u.query_pairs_mut().append_pair(param, l);
            *url = u.into()
        }
    }
}
pub fn auto_check(root: &Path) -> bool {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Boot {
        prefs: Prefs,
    }
    match std::fs::read(root.join("profile.json")) {
        Ok(raw) => serde_json::from_slice::<Boot>(&raw).is_ok_and(|p| p.prefs.updates),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}
#[derive(Default)]
pub struct Page {
    pub from: Option<u64>,
    pub section: usize,
    query: String,
    url: String,
    reset: bool,
}
const SECTIONS: [(&str, &str, &str); 17] = [
    (
        "house",
        "Get started",
        "profile name icon default browser welcome switching",
    ),
    (
        "folder-input",
        "Import data",
        "transfer move bookmarks history tabs settings passwords sign ins firefox chrome edge safari brave",
    ),
    (
        "palette",
        "Appearance",
        "dark light theme wallpaper vertical tabs toolbar layout bookmarks bar",
    ),
    (
        "layout-grid",
        "New tab page",
        "home shortcut clock time labels search wallpaper",
    ),
    (
        "clock-arrow-up",
        "On startup",
        "restore reopen session continue pages home keep sign ins fresh",
    ),
    (
        "search",
        "Search engine",
        "duckduckgo brave google bing ecosia suggestions",
    ),
    (
        "shield-check",
        "Privacy and security",
        "cookies history data clear permissions javascript private popups",
    ),
    (
        "shield-ban",
        "Shields",
        "ad blocker trackers filters exceptions protection",
    ),
    (
        "lock-keyhole",
        "Autofill and passwords",
        "logins vault csv sign ins",
    ),
    (
        "puzzle",
        "Extensions",
        "plugins developer folders chrome web store",
    ),
    ("earth", "Languages", "search results locale"),
    (
        "download",
        "Downloads",
        "ask save choose location files directory",
    ),
    (
        "type",
        "Accessibility",
        "zoom font motion text animation shortcuts keyboard",
    ),
    (
        "leaf",
        "Performance",
        "memory system saver sleep idle active tabs battery background unload",
    ),
    (
        "sliders-horizontal",
        "Advanced",
        "developer tools devtools gestures media autoplay audio muted tabs limits history",
    ),
    ("rotate-ccw", "Reset settings", "restore defaults undo"),
    (
        "badge-info",
        "About Browserust",
        "version update github releases report problem help",
    ),
];
impl Page {
    fn switch(&mut self, n: usize) {
        self.section = n;
        self.query.clear();
        self.reset = false;
    }
    fn matches(&self, n: usize) -> bool {
        let (_, name, keywords) = SECTIONS[n];
        let hay = format!("{name} {keywords}").to_lowercase();
        self.query
            .to_lowercase()
            .split_whitespace()
            .all(|w| hay.contains(w))
    }
}
pub fn block(ui: &mut Ui, t: art::Theme, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(t.bar)
        .stroke(Stroke::new(1_f32, t.line))
        .corner_radius(15)
        .inner_margin(Margin::symmetric(19, 15))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 7.;
            add(ui);
        });
    ui.add_space(12.);
}
impl Browser {
    pub fn settings_page(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme();
        let narrow = r.width() < 665.;
        let rail = if narrow {
            58.
        } else {
            (r.width() * 0.247).clamp(197., 251.)
        };
        let header = 66.;
        let p = ui.painter();
        p.rect_filled(r, 0., t.top);
        p.rect_filled(
            Rect::from_min_size(r.min, vec2(rail, r.height())),
            0.,
            t.bar,
        );
        p.rect_filled(
            Rect::from_min_size(r.min, vec2(r.width(), header)),
            0.,
            t.bar,
        );
        p.hline(r.x_range(), r.top() + header, Stroke::new(1_f32, t.line));
        p.vline(
            r.left() + rail,
            r.top() + header..=r.bottom(),
            Stroke::new(1_f32, t.line),
        );
        p.image(
            self.logo.id(),
            center(r.min + vec2(31., 33.), 30., 30.),
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            WHITE,
        );
        if !narrow {
            left(
                p,
                r.min + vec2(57., 33.),
                "Settings",
                bold(21.),
                t.fg,
                rail - 61.,
            )
        }
        let avail = r.width() - rail;
        let mid = r.left() + rail + avail / 2.;
        let search = center(
            pos2(mid, r.top() + 33.),
            (avail - 100.).clamp(118., 534.),
            38.,
        );
        p.rect_filled(search, 11., t.field);
        self.art.icon(
            p,
            "search",
            search.left_center() + vec2(20., 0.),
            17.,
            t.dim,
        );
        let mut s = ui.new_child(
            UiBuilder::new()
                .id_salt("find-setting")
                .max_rect(search.shrink2(vec2(37., 5.))),
        );
        let find = s.add(
            TextEdit::singleline(&mut self.settings.query)
                .frame(false)
                .desired_width(f32::INFINITY)
                .hint_text("Search settings")
                .margin(Margin::symmetric(0, 5)),
        );
        if find.changed() {
            self.settings.reset = false;
        }
        if !self.settings.query.is_empty()
            && self
                .art
                .button(
                    ui,
                    center(search.right_center() - vec2(18., 0.), 28., 28.),
                    "x",
                    "Clear search",
                    15.,
                    t.dim,
                )
                .clicked()
        {
            self.settings.query.clear()
        }
        if self
            .art
            .button(
                ui,
                center(r.right_top() + vec2(-25., 33.), 31., 31.),
                "x",
                "Close settings",
                18.,
                t.dim,
            )
            .clicked()
        {
            self.close(self.active);
            return;
        }
        let list = Rect::from_min_max(
            r.min + vec2(7., header + 9.),
            pos2(r.left() + rail - 7., r.bottom() - 5.),
        );
        let mut nav = ui.new_child(UiBuilder::new().id_salt("settings-nav").max_rect(list));
        nav.set_clip_rect(list);
        nav.spacing_mut().item_spacing.y = 2.;
        ScrollArea::vertical()
            .id_salt("settings-categories")
            .auto_shrink([false, false])
            .show(&mut nav, |ui| {
                for (n, &(icon, label, _)) in SECTIONS.iter().enumerate() {
                    if matches!(n, 5 | 10 | 15) {
                        ui.add_space(4.);
                        ui.separator();
                        ui.add_space(4.);
                    }
                    let on = self.settings.section == n && self.settings.query.is_empty();
                    let (a, h) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
                    let h = h.on_hover_cursor(CursorIcon::PointingHand);
                    h.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, label));
                    if on || h.hovered() || h.has_focus() {
                        ui.painter().rect_filled(
                            a,
                            10.,
                            if on {
                                t.accent.linear_multiply(0.16)
                            } else {
                                t.hover
                            },
                        );
                    }
                    let color = if on { t.accent } else { t.dim };
                    self.art.icon(
                        ui.painter(),
                        icon,
                        a.left_center() + vec2(20., 0.),
                        17.,
                        color,
                    );
                    if !narrow {
                        left(
                            ui.painter(),
                            a.left_center() + vec2(41., 0.),
                            label,
                            if on {
                                bold(13.5)
                            } else {
                                FontId::proportional(13.5)
                            },
                            t.fg,
                            a.width() - 45.,
                        )
                    }
                    if h.clicked() {
                        self.settings.switch(n);
                        self.scratch.clone_from(&self.data.home);
                    }
                    if narrow {
                        h.on_hover_text(label);
                    }
                }
            });
        let padding = ((avail - 788.) / 2.).max(if avail < 490. { 10. } else { 28. });
        let area = Rect::from_min_max(
            pos2(r.left() + rail + padding, r.top() + header + 1.),
            r.right_bottom() - vec2(padding, 0.),
        );
        let mut main = ui.new_child(UiBuilder::new().id_salt("settings-content").max_rect(area));
        main.set_clip_rect(area);
        let n = self.settings.section;
        let search = !self.settings.query.trim().is_empty();
        ScrollArea::vertical()
            .id_salt(("settings-section", n, search))
            .auto_shrink([false, false])
            .show(&mut main, |ui| {
                ui.add_space(26.);
                ui.label(
                    RichText::new(if search {
                        "Search results"
                    } else {
                        SECTIONS[n].1
                    })
                    .font(bold(24.))
                    .color(t.fg),
                );
                ui.add_space(15.);
                if search {
                    block(ui, t, |ui| {
                        let mut count = 0;
                        for (i, &(glyph, label, _)) in SECTIONS.iter().enumerate() {
                            if self.settings.matches(i) {
                                count += 1;
                                if self.row(ui, glyph, label, "Open")
                                    || (count == 1
                                        && find.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter)))
                                {
                                    self.settings.switch(i);
                                    break;
                                }
                            }
                        }
                        if count == 0 {
                            ui.label("No matching settings. Try “tabs”, “passwords” or “updates”.");
                        }
                    });
                } else {
                    ui.push_id(n, |ui| self.settings_content(ui, n, t));
                }
                ui.add_space(32.);
            });
    }
    fn settings_content(&mut self, ui: &mut Ui, n: usize, t: art::Theme) {
        match n {
            0 => {
                block(ui, t, |ui| {
                    ui.horizontal(|ui| {
                        let (a, _) = ui.allocate_exact_size(vec2(49., 49.), Sense::hover());
                        ui.painter().circle_filled(a.center(), 23., t.accent);
                        self.art.icon(
                            ui.painter(),
                            AVATARS[self.data.prefs.avatar],
                            a.center(),
                            24.,
                            ink_on(t.accent),
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(if self.data.prefs.name.trim().is_empty() {
                                    "Personal"
                                } else {
                                    &self.data.prefs.name
                                })
                                .font(bold(17.)),
                            );
                            hint(
                                ui,
                                if self.fresh {
                                    "Temporary session"
                                } else {
                                    "Local profile on this device"
                                },
                            );
                        });
                    });
                    ui.separator();
                    if self.row(
                        ui,
                        "folder-input",
                        "Import from another browser",
                        "Choose data",
                    ) {
                        self.settings.switch(1)
                    }
                    CollapsingHeader::new("Profile name and icon").show(ui, |ui| {
                        self.dirty |= ui
                            .add(
                                TextEdit::singleline(&mut self.data.prefs.name)
                                    .char_limit(32)
                                    .hint_text("Profile name"),
                            )
                            .changed();
                        ui.horizontal_wrapped(|ui| {
                            for (i, g) in AVATARS.iter().enumerate() {
                                let (r, h) = ui.allocate_exact_size(vec2(36., 36.), Sense::click());
                                if h.hovered() || self.data.prefs.avatar == i {
                                    ui.painter().rect_filled(r, 8., t.hover);
                                }
                                self.art.icon(ui.painter(), g, r.center(), 18., t.fg);
                                if h.clicked() {
                                    self.data.prefs.avatar = i;
                                    self.dirty = true
                                }
                            }
                        });
                    });
                });
                block(ui, t, |ui| self.default_browser(ui));
                block(ui, t, |ui| self.startup_choices(ui));
                block(ui, t, |ui| {
                    if self.row(ui, "layout-grid", "Customize the new tab page", "Open") {
                        self.settings.switch(3)
                    }
                    if self.row(ui, "sliders-horizontal", "Advanced settings", "Open") {
                        self.settings.switch(14)
                    }
                });
            }
            1 => self.migration_page(ui, t),
            2 => block(ui, t, |ui| self.custom(ui)),
            3 => {
                block(ui, t, |ui| self.new_tab_settings(ui));
                block(ui, t, |ui| self.home_setting(ui));
            }
            4 => {
                block(ui, t, |ui| self.startup_choices(ui));
                block(ui, t, |ui| self.sign_in_settings(ui));
                block(ui, t, |ui| self.home_setting(ui));
            }
            5 => block(ui, t, |ui| {
                section(ui, "Address bar search");
                for (i, (name, _)) in SEARCH.iter().enumerate() {
                    self.dirty |= ui.radio_value(&mut self.data.search, i, *name).changed();
                }
                ui.separator();
                self.dirty |= toggle(
                    ui,
                    t,
                    "Hide local suggestions",
                    &mut self.data.no_suggestions,
                );
                if self.row(
                    ui,
                    "earth",
                    "Search language",
                    LANG[self.data.prefs.language].0,
                ) {
                    self.settings.switch(10)
                }
            }),
            6 => {
                block(ui, t, |ui| self.privacy(ui));
                block(ui, t, |ui| {
                    self.dirty |= toggle(
                        ui,
                        t,
                        "Block all new website windows",
                        &mut self.data.prefs.deny_popups,
                    );
                    self.dirty |= toggle(
                        ui,
                        t,
                        "Clear browsing history on exit",
                        &mut self.data.prefs.clear_exit,
                    );
                    hint(
                        ui,
                        "Session restore, pins and saved bookmarks are separate from history.",
                    );
                });
            }
            7 => block(ui, t, |ui| self.protection_panel(ui)),
            8 => block(ui, t, |ui| {
                section(ui, "Saved sign-ins");
                hint(
                    ui,
                    "Open your encrypted vault to add a login or import passwords from a CSV export. Your vault stays on this device.",
                );
                if self.row(ui, "lock-keyhole", "Password vault", "Open") {
                    self.panel(Panel::Vault)
                }
                if cfg!(windows) {
                    self.dirty |= toggle(
                        ui,
                        t,
                        "Form autofill on new regular pages",
                        &mut self.data.autofill,
                    );
                }
                self.sign_in_settings(ui);
            }),
            9 => block(ui, t, |ui| {
                section(ui, "Manage add-ons");
                hint(
                    ui,
                    "Review permissions and install extensions. Enable only code you trust.",
                );
                if self.row(ui, "puzzle", "Extensions and catalog", "Manage") {
                    self.panel(Panel::Extensions)
                }
                #[cfg(windows)]
                self.unpacked_extensions(ui);
            }),
            10 => block(ui, t, |ui| {
                section(ui, "Preferred search language");
                hint(
                    ui,
                    "Applies to Google, Bing and Brave searches from the address bar. Browserust menus stay in English.",
                );
                for (i, (name, _)) in LANG.iter().enumerate() {
                    self.dirty |= ui
                        .radio_value(&mut self.data.prefs.language, i, *name)
                        .changed()
                }
            }),
            11 => block(ui, t, |ui| {
                section(ui, "Save files to");
                ui.label(
                    self.download_folder
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or("Choose a folder".into()),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Change folder").clicked()
                        && let Some(p) = rfd::FileDialog::new().pick_folder()
                    {
                        self.data.prefs.folder = Some(p.clone());
                        self.download_folder = Some(p);
                        self.dirty = true
                    }
                    if ui.button("Use default").clicked() {
                        self.download_folder = downloads::folder();
                        self.data.prefs.folder = None;
                        self.dirty = true
                    }
                });
                ui.separator();
                let mut ask = !self.data.prefs.auto_download;
                if toggle(ui, t, "Ask where to save each download", &mut ask) {
                    self.data.prefs.auto_download = !ask;
                    self.dirty = true
                }
                hint(
                    ui,
                    "Applies to newly opened pages. Extension packages still require a destination.",
                );
                if self.row(ui, "download", "Show downloads", "Ctrl+J") {
                    self.panel(Panel::Downloads)
                }
            }),
            12 => block(ui, t, |ui| {
                self.zoom_setting(ui);
                if ui.button("Apply zoom to open tabs").clicked() {
                    for tab in &mut self.tabs {
                        tab.zoom = self.data.zoom;
                        if let Some(v) = &tab.view {
                            let _ = v.zoom(tab.zoom as f64 / 100.);
                        }
                    }
                }
                self.dirty |= toggle(ui, t, "Reduce motion", &mut self.data.disable_motion);
                self.dirty |= toggle(
                    ui,
                    t,
                    "Larger text on new pages",
                    &mut self.data.prefs.large_text,
                );
                hint(
                    ui,
                    "Larger text applies a 20 px minimum to standard page text where scripts are enabled.",
                );
                section(ui, "Keyboard");
                hint(
                    ui,
                    "Ctrl+L   Address bar      Ctrl+K   Quick switch      Ctrl+,   Settings\nCtrl+Shift+T   Reopen tab      Ctrl+0   Reset zoom\nUse Command on Mac.",
                );
            }),
            13 => block(ui, t, |ui| self.performance_settings(ui)),
            14 => {
                block(ui, t, |ui| {
                    section(ui, "New pages");
                    self.dirty |=
                        toggle(ui, t, "Allow media autoplay", &mut self.data.prefs.autoplay);
                    self.dirty |= toggle(
                        ui,
                        t,
                        "Enable developer tools",
                        &mut self.data.prefs.devtools,
                    );
                    self.dirty |= toggle(
                        ui,
                        t,
                        "Back and forward gestures",
                        &mut self.data.prefs.gestures,
                    );
                    self.dirty |= toggle(
                        ui,
                        t,
                        "Deny new permission requests",
                        &mut self.data.deny_permissions,
                    );
                    self.dirty |= toggle(
                        ui,
                        t,
                        "Block website pop-ups",
                        &mut self.data.prefs.deny_popups,
                    );
                    hint(
                        ui,
                        "Changes take effect in new tabs, subject to engine and operating system support.",
                    );
                });
                block(ui, t, |ui| {
                    section(ui, "Local storage limits");
                    ui.label("History entries");
                    if ui
                        .add(
                            Slider::new(&mut self.data.prefs.history, 50..=10000).logarithmic(true),
                        )
                        .changed()
                    {
                        self.dirty = true
                    }
                    ui.label("Recently closed tabs");
                    if ui
                        .add(Slider::new(&mut self.data.prefs.closed, 1..=100))
                        .changed()
                    {
                        self.dirty = true;
                    }
                    hint(ui, "Lower limits are applied as new entries are added.");
                    if self.row(ui, "leaf", "Memory and tab unloading", "Manage") {
                        self.settings.switch(13)
                    }
                });
            }
            15 => block(ui, t, |ui| {
                section(ui, "Restore browser defaults");
                hint(
                    ui,
                    "Resets appearance, layout, startup pages, search, downloads and performance. Keeps tabs, website data, history, bookmarks, privacy and permissions, extensions, saved themes and passwords.",
                );
                if !self.settings.reset {
                    self.settings.reset = ui.button("Reset settings…").clicked()
                } else {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.settings.reset = false
                        }
                        if primary(ui, "Confirm reset", t.accent) {
                            self.reset_preferences();
                            self.settings.reset = false;
                            self.flash("Browser settings reset")
                        }
                    });
                }
            }),
            _ => {
                block(ui, t, |ui| {
                    ui.horizontal(|ui| {
                        ui.image((self.logo.id(), vec2(44., 44.)));
                        ui.label(
                            RichText::new(concat!("Browserust  ", env!("CARGO_PKG_VERSION")))
                                .font(bold(19.)),
                        );
                    });
                    self.update_controls(ui);
                });
                block(ui, t, |ui| {
                    for (icon, label, path) in [
                        ("github", "Release notes", "releases"),
                        ("circle-alert", "Report a problem", "issues/new"),
                    ] {
                        if self.row(ui, icon, label, "GitHub") {
                            self.open(
                                format!("https://github.com/veki34715-create/browserust/{path}"),
                                false,
                            )
                        }
                    }
                });
            }
        }
    }
    fn startup_choices(&mut self, ui: &mut Ui) {
        section(ui, "On startup");
        for (i, s) in [
            "Ask whether to restore tabs",
            "Continue where you left off",
            "Open a new tab",
            "Open specific pages",
        ]
        .iter()
        .enumerate()
        {
            self.dirty |= ui
                .radio_value(&mut self.data.prefs.startup, i as u8, *s)
                .changed();
        }
        if self.data.prefs.startup == 3 {
            let mut remove = None;
            for (i, url) in self.data.prefs.pages.iter().enumerate() {
                if self.row(ui, "x", url, "Remove") {
                    remove = Some(i)
                }
            }
            if let Some(i) = remove {
                self.data.prefs.pages.remove(i);
                self.dirty = true;
            }
            panels::field(ui, &mut self.settings.url, "https://example.com");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Add page").clicked() {
                    if let Some(p) = actions::shortcut_url(&self.settings.url)
                        && !self.data.prefs.pages.contains(&p)
                        && self.data.prefs.pages.len() < 32
                    {
                        self.data.prefs.pages.push(p);
                        self.settings.url.clear();
                        self.dirty = true;
                    } else {
                        self.flash("Enter a new web address, up to 32 pages")
                    }
                }
                if ui.button("Use current tabs").clicked() {
                    self.data.prefs.pages = self
                        .tabs
                        .iter()
                        .filter(|t| !t.private && !t.pinned && allowed(&t.url))
                        .take(32)
                        .map(|t| t.url.clone())
                        .collect();
                    self.dirty = true;
                }
            });
        }
        hint(
            ui,
            "Pinned pages open separately. Private tabs are never restored.",
        );
    }
    fn reset_preferences(&mut self) {
        let d = &mut self.data;
        d.prefs = Prefs {
            updates: d.prefs.updates,
            clear_exit: d.prefs.clear_exit,
            deny_popups: d.prefs.deny_popups,
            name: d.prefs.name.clone(),
            avatar: d.prefs.avatar,
            ..Default::default()
        };
        d.zoom = 100;
        d.layout = Default::default();
        d.home.clear();
        d.search = 0;
        d.restore = false;
        d.session.clear();
        d.light = false;
        d.themes.active = None;
        d.accent = 0;
        d.vertical = false;
        d.bar = false;
        d.plain = false;
        d.dim = 0;
        d.scene = 0;
        d.clean_home = false;
        d.custom_wall = false;
        d.show_more_tools = false;
        d.rotate_scenes = false;
        d.hide_clock = false;
        d.hide_labels = false;
        d.hide_links = false;
        d.twelve = false;
        d.rail_collapsed = false;
        d.rail_width = 210;
        d.economy = false;
        d.retain_background = false;
        d.limit_background = false;
        d.keep_running = false;
        d.idle_minutes = 0;
        d.standard_page_memory = false;
        self.download_folder = downloads::folder();
        self.scratch.clear();
        self.dirty = true;
    }
}
