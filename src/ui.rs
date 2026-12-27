use super::*;
const CORAL: Color32 = Color32::from_rgb(255, 154, 107);
const INK: Color32 = Color32::from_rgb(20, 25, 34);
fn action(ui: &mut Ui, s: &str, tip: &str) -> bool {
    let r = ui.add_sized([32., 32.], Button::new("").frame(false));
    let center = r.rect.center();
    let painter = ui.painter();
    let color = if r.hovered() {
        CORAL
    } else {
        ui.visuals().text_color()
    };
    let line = Stroke::new(1.7_f32, color);
    match s {
        "←" | "→" => {
            let d = if s == "←" { 1. } else { -1. };
            let tip = center - vec2(d * 7., 0.);
            painter.line_segment([tip, center + vec2(d * 7., 0.)], line);
            for y in [-6., 6.] {
                painter.line_segment([tip, center + vec2(-d, y)], line);
            }
        }
        "⋯" => {
            for x in [-6., 0., 6.] {
                painter.circle_filled(center + vec2(x, 0.), 1.8, color);
            }
        }
        "☰" => {
            painter.rect_stroke(
                Rect::from_center_size(center, vec2(18., 15.)),
                3.,
                line,
                StrokeKind::Inside,
            );
            painter.line_segment([center + vec2(-3., -7.), center + vec2(-3., 7.)], line);
        }
        _ => {
            painter.text(
                center,
                Align2::CENTER_CENTER,
                s,
                FontId::proportional(18.),
                if s == "★" { CORAL } else { color },
            );
        }
    }
    r.on_hover_text(tip).clicked()
}
fn label(s: &str) -> String {
    url::Url::parse(s)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.trim_start_matches("www.").to_owned())
        })
        .unwrap_or("New tab".into())
}
impl Browser {
    pub fn draw(&mut self, c: &Context) -> Rect {
        let light = self.data.light;
        let base = if light {
            Color32::from_rgb(245, 247, 251)
        } else {
            INK
        };
        let surface = if light {
            Color32::WHITE
        } else {
            Color32::from_rgb(31, 38, 50)
        };
        let accent = if light {
            Color32::from_rgb(172, 65, 21)
        } else {
            CORAL
        };
        let mut vis = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        vis.panel_fill = surface;
        vis.extreme_bg_color = base;
        vis.selection.bg_fill = Color32::from_rgb(54, 89, 132);
        vis.widgets.inactive.bg_fill = if light {
            Color32::from_rgb(228, 232, 240)
        } else {
            Color32::from_rgb(44, 54, 70)
        };
        vis.widgets.inactive.weak_bg_fill = vis.widgets.inactive.bg_fill;
        vis.weak_text_color = Some(if light {
            Color32::from_rgb(85, 97, 116)
        } else {
            Color32::from_rgb(160, 174, 195)
        });
        vis.widgets.inactive.fg_stroke.color = if light {
            INK
        } else {
            Color32::from_rgb(221, 227, 236)
        };
        c.set_visuals(vis);
        c.style_mut(|s| {
            s.spacing.button_padding = vec2(10., 7.);
            s.spacing.item_spacing = vec2(6., 6.);
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(15.));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(14.));
        });
        if let Some(key) = c.input(|i| {
            i.modifiers
                .command
                .then(|| {
                    [Key::T, Key::W, Key::L, Key::D, Key::R, Key::H]
                        .into_iter()
                        .find(|k| i.key_pressed(*k))
                })
                .flatten()
        }) {
            match key {
                Key::T if c.input(|i| i.modifiers.shift) => self.reopen(),
                Key::T => self.open(String::new(), false),
                Key::W => self.close(self.active),
                Key::L => self.focus = true,
                Key::D => self.bookmark(),
                Key::R => {
                    if let Some(v) = &self.tabs[self.active].view {
                        let _ = v.reload();
                    }
                }
                Key::H => self.panel = Panel::History,
                _ => {}
            }
        }
        if !self.collapsed {
            SidePanel::left("rail")
                .exact_width(212.)
                .resizable(false)
                .frame(Frame::new().fill(base).inner_margin(12))
                .show(c, |ui| {
                    ui.horizontal(|ui| {
                        ui.image((self.logo.id(), vec2(34., 34.)));
                        ui.label(RichText::new("Browserust").strong().size(21.));
                    });
                    ui.add_space(12.);
                    ui.horizontal(|ui| {
                        if ui
                            .add_sized(
                                [110., 34.],
                                Button::new(RichText::new("+  New tab").color(INK).strong())
                                    .fill(CORAL),
                            )
                            .clicked()
                        {
                            self.open(String::new(), false)
                        }
                        if ui.add_sized([70., 34.], Button::new("Private")).clicked() {
                            self.open(String::new(), true)
                        }
                    });
                    ui.add_space(8.);
                    for (p, s) in [
                        (Panel::Bookmarks, "Bookmarks"),
                        (Panel::History, "History"),
                        (Panel::Downloads, "Downloads"),
                        (Panel::Settings, "Settings"),
                    ] {
                        if ui
                            .add_sized(
                                [186., 27.],
                                Button::new(s).frame(false).selected(p == self.panel),
                            )
                            .clicked()
                        {
                            self.panel = if p == self.panel { Panel::Web } else { p };
                            self.filter.clear()
                        }
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.weak(format!("TABS   {}", self.tabs.len()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !self.closed.is_empty(),
                                    Button::new("Reopen").frame(false),
                                )
                                .clicked()
                            {
                                self.reopen()
                            }
                        });
                    });
                    let mut select = None;
                    let mut close = None;
                    ScrollArea::vertical()
                        .max_height((ui.available_height() - 77.).max(60.))
                        .show(ui, |ui| {
                            for (i, t) in self.tabs.iter().enumerate() {
                                let name = if t.title.is_empty() {
                                    label(&t.url)
                                } else {
                                    t.title.clone()
                                };
                                let mark = if t.private {
                                    "P  "
                                } else if t.busy {
                                    "...  "
                                } else if t.view.is_none() && !t.url.is_empty() {
                                    "z  "
                                } else {
                                    ""
                                };
                                ui.horizontal(|ui| {
                                    if ui
                                        .add_sized(
                                            [147., 32.],
                                            Button::new(format!("{mark}{name}"))
                                                .truncate()
                                                .selected(i == self.active)
                                                .frame(i == self.active),
                                        )
                                        .on_hover_text(&t.url)
                                        .clicked()
                                    {
                                        select = Some(i)
                                    }
                                    if action(ui, "×", "Close tab") {
                                        close = Some(i)
                                    }
                                });
                            }
                        });
                    if let Some(i) = select {
                        self.select(i)
                    }
                    if let Some(i) = close {
                        self.close(i)
                    }
                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                        if ui
                            .add_sized([184., 31.], Button::new("Unload other tabs"))
                            .on_hover_text("Releases pages and discards unsaved work in other tabs")
                            .clicked()
                        {
                            self.sleep_others()
                        }
                        ui.weak(format!(
                            "{} live pages",
                            self.tabs.iter().filter(|t| t.view.is_some()).count()
                        ));
                    });
                });
        }
        TopBottomPanel::top("bar")
            .frame(Frame::new().fill(surface).inner_margin(8))
            .show(c, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    if action(ui, "☰", "Toggle sidebar") {
                        self.collapsed = !self.collapsed
                    }
                    if self.collapsed && action(ui, "+", "New tab") {
                        self.open(String::new(), false)
                    }
                    if action(ui, "←", "Back") {
                        if self.panel != Panel::Web {
                            self.panel = Panel::Web
                        } else if let Some(v) = &self.tabs[self.active].view {
                            let _ = v.go_back();
                        }
                    }
                    if action(ui, "→", "Forward") {
                        if let Some(v) = &self.tabs[self.active].view {
                            let _ = v.go_forward();
                        }
                    }
                    if action(ui, "↻", "Reload") {
                        if let Some(v) = &self.tabs[self.active].view {
                            let _ = v.reload();
                        } else {
                            self.tabs[self.active].failed = false;
                        }
                    }
                    let t = &self.tabs[self.active];
                    if t.private {
                        ui.colored_label(accent, "Private");
                    }
                    if t.url.starts_with("http:") {
                        ui.colored_label(accent, "HTTP");
                    }
                    let width = (ui.available_width() - 113.).max(85.);
                    let mut out = TextEdit::singleline(&mut self.address)
                        .hint_text("Search or enter an address")
                        .desired_width(width - 20.)
                        .margin(Margin::symmetric(10, 8))
                        .show(ui);
                    let r = out.response;
                    if self.focus || r.gained_focus() {
                        self.focus = false;
                        r.request_focus();
                        out.state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(self.address.chars().count()),
                            )));
                        out.state.store(c, r.id);
                    }
                    self.editing = r.has_focus();
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.address = self.tabs[self.active].url.clone()
                    }
                    let go = ui.button("Go");
                    if (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) || go.clicked() {
                        self.go(&self.address.clone())
                    } else if !self.editing
                        && !go.is_pointer_button_down_on()
                        && !self.tabs[self.active].url.is_empty()
                    {
                        self.address.clone_from(&self.tabs[self.active].url);
                    }
                    let star = if self.data.bookmarks.contains(&self.tabs[self.active].url) {
                        "★"
                    } else {
                        "☆"
                    };
                    if action(ui, star, "Toggle bookmark") {
                        self.bookmark()
                    }
                    if action(ui, "⋯", "Page tools and settings") {
                        self.panel = if self.panel == Panel::Settings {
                            Panel::Web
                        } else {
                            Panel::Settings
                        }
                    }
                });
                if !self.notice.is_empty() {
                    ui.horizontal(|ui| {
                        if ui.small_button("×").clicked() {
                            self.notice.clear()
                        }
                        ui.colored_label(accent, &self.notice);
                    });
                }
            });
        CentralPanel::default()
            .frame(Frame::new().fill(base))
            .show(c, |ui| {
                let rect = ui.max_rect();
                if self.panel != Panel::Web || self.tabs[self.active].url.is_empty() {
                    ScrollArea::vertical().id_salt("content").show(ui, |ui| {
                        let pad = ((ui.available_width() - 640.) / 2.).max(20.);
                        Frame::new()
                            .inner_margin(Margin::symmetric(pad.min(120.) as i8, 24))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.set_max_width(640.);
                                    if self.panel == Panel::Web {
                                        self.home(ui, accent)
                                    } else {
                                        self.library(ui)
                                    }
                                });
                            });
                    });
                } else if self.tabs[self.active].failed {
                    ui.centered_and_justified(|ui| {
                        ui.label("Page unavailable. Use reload to retry.");
                    });
                }
                rect
            })
            .inner
    }
    fn bookmark(&mut self) {
        let t = &self.tabs[self.active];
        if t.private || t.url.is_empty() {
            return;
        }
        if self.data.bookmarks.contains(&t.url) {
            self.data.bookmarks.retain(|v| v != &t.url)
        } else {
            self.data.bookmarks.insert(0, t.url.clone())
        }
        self.dirty = true;
    }
    fn reopen(&mut self) {
        if let Some(s) = self.closed.pop() {
            self.open(s, false)
        }
    }
    fn home(&mut self, ui: &mut Ui, accent: Color32) {
        let private = self.tabs[self.active].private;
        ui.add_space((ui.available_height() * 0.13).min(96.));
        ui.image((self.logo.id(), vec2(82., 82.)));
        ui.add_space(6.);
        ui.label(
            RichText::new(if private { "Private tab" } else { "Browserust" })
                .size(38.)
                .strong(),
        );
        ui.weak(if private {
            "No local history or session restore. Downloads stay on disk."
        } else {
            "Search above or choose a shortcut."
        });
        ui.add_space(26.);
        let shortcuts = [
            ("Search", SEARCH[self.data.search.min(2)].1),
            ("Wikipedia", "https://www.wikipedia.org/"),
            ("GitHub", "https://github.com/"),
            ("Speed test", "https://speed.cloudflare.com/"),
        ];
        let width = ((ui.available_width() - 24.) / 4.).min(142.);
        ui.allocate_ui_with_layout(
            vec2(width * 4. + 18., 68.),
            Layout::left_to_right(Align::Center),
            |ui| {
                for (s, url) in shortcuts {
                    if ui
                        .add_sized(
                            [width, 62.],
                            Button::new(RichText::new(s).color(accent).strong()).corner_radius(12),
                        )
                        .on_hover_text(url)
                        .clicked()
                    {
                        self.go(url)
                    }
                }
            },
        );
        if !private && !self.data.bookmarks.is_empty() {
            ui.add_space(24.);
            ui.weak("BOOKMARKS");
            for s in self
                .data
                .bookmarks
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
            {
                if ui.button(label(&s)).on_hover_text(&s).clicked() {
                    self.go(&s)
                }
            }
        }
    }
    fn library(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading(match self.panel {
                Panel::History => "History",
                Panel::Downloads => "Downloads",
                Panel::Bookmarks => "Bookmarks",
                _ => "Settings",
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Done").clicked() {
                    self.panel = Panel::Web
                }
            });
        });
        ui.separator();
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
 match self.panel{
 Panel::Settings=>{
 let t=&mut self.tabs[self.active];
 ui.heading("Page tools");
 ui.horizontal(|ui|{
 for (s,delta) in [("−",-10),("Reset",0),("+",10)]{if ui.button(s).clicked(){t.zoom=if delta==0{100}else{(t.zoom+delta).clamp(50,250)};if let Some(v)=&t.view{let _=v.zoom(t.zoom as f64/100.);}}}
 ui.label(format!("{}%",t.zoom));
 if ui.button("Print").clicked(){if let Some(v)=&t.view{let _=v.print();}}
 });
 ui.separator();ui.heading("Preferences");
 for (field,s) in [(&mut self.data.light,"Light appearance"),(&mut self.data.restore,"Restore regular tabs at startup"),(&mut self.data.forget,"Pause history"),(&mut self.data.economy,"Unload tabs on switch")]{
 if ui.checkbox(field,s).changed(){self.dirty=true}
 }
 ui.weak("Unloading discards forms, playback and page navigation. The URL stays in the tab.");
 ui.separator();ui.heading("Search engine");
 for(i,(s,_))in SEARCH.iter().enumerate(){if ui.radio_value(&mut self.data.search,i,*s).changed(){self.dirty=true}}
 }
 Panel::Web=>{}
 p=>{
 if p==Panel::History && ui.button("Clear history and recently closed tabs").clicked(){self.data.history.clear();self.closed.clear();self.dirty=true}
 ui.add(TextEdit::singleline(&mut self.filter).hint_text("Filter").desired_width(f32::INFINITY));
 let list=match p{Panel::Bookmarks=>&self.data.bookmarks,Panel::History=>&self.data.history,_=>&self.downloads};
 if list.is_empty(){ui.weak("Nothing here yet.");}
 let filter=self.filter.to_lowercase();let mut remove=None;let mut open=None;
 for(i,s)in list.iter().enumerate().filter(|(_,s)|s.to_lowercase().contains(&filter)){
 ui.horizontal(|ui|{
 if ui.small_button("×").clicked(){remove=Some(i)}
 if p==Panel::Downloads{ui.label(s);}else if ui.add(Button::new(s).truncate().frame(false)).on_hover_text(s).clicked(){open=Some(s.clone())}
 });
 }
 if let Some(i)=remove{match p{Panel::Bookmarks=>self.data.bookmarks.remove(i),Panel::History=>self.data.history.remove(i),_=>self.downloads.remove(i)};self.dirty=true}
 if let Some(s)=open{self.go(&s)}
 }
 }
 });
    }
}
