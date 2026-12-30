//! Themes contain only a display name and opaque RGB colors. No URLs, images,
//! scripts, local paths or other browser settings enter the portable format.
use super::art::Theme;
use super::*;
use egui::ecolor::Hsva;
use panels::{hint, section};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SLOTS: [&str; 11] = [
    "Accent",
    "Tab strip",
    "Toolbar",
    "Address bar",
    "Text",
    "Muted text",
    "Borders",
    "Hover",
    "Clock & date",
    "Shortcut tiles",
    "Search box",
];

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Library {
    pub active: Option<Palette>,
    saved: Vec<Named>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
    colors: Palette,
}

type Fields = BTreeMap<String, String>;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Fields", into = "Fields")]
pub struct Palette([Color32; SLOTS.len()]);

fn parse_hex(value: &str) -> Option<Color32> {
    let v = value.strip_prefix('#').unwrap_or(value);
    if v.len() != 6 || !v.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(v, 16).ok().map(rgb)
}
fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}
impl TryFrom<Fields> for Palette {
    type Error = &'static str;
    fn try_from(map: Fields) -> Result<Self, Self::Error> {
        if map.len() != SLOTS.len() {
            return Err("Unexpected color count");
        }
        let mut colors = [WHITE; SLOTS.len()];
        for (i, key) in SLOTS.iter().enumerate() {
            colors[i] = map
                .get(*key)
                .and_then(|v| parse_hex(v))
                .ok_or("Missing or invalid color")?;
        }
        Ok(Self(colors))
    }
}
impl From<Palette> for Fields {
    fn from(p: Palette) -> Self {
        SLOTS
            .iter()
            .zip(p.0)
            .map(|(key, c)| (key.to_string(), hex(c)))
            .collect()
    }
}

const PRESETS: [(&str, [u32; SLOTS.len()]); 6] = [
    (
        "Graphite",
        [
            0xa7cec7, 0x151719, 0x24272a, 0x191b1e, 0xf4f5f6, 0xb3bac1, 0x383c40, 0x34383c,
            0xfdfcf9, 0x161a1e, 0x20252a,
        ],
    ),
    (
        "Tide",
        [
            0x8fcad1, 0x101e25, 0x1b2c33, 0x102127, 0xf3fbfa, 0xabc1c5, 0x374b54, 0x2a404b,
            0xf6fcfb, 0x102129, 0x1a303a,
        ],
    ),
    (
        "Mulberry",
        [
            0xe1b5b5, 0x211c22, 0x302a30, 0x241f25, 0xf8f4f2, 0xc9bcc3, 0x494149, 0x443940,
            0xfff9f3, 0x261c24, 0x322631,
        ],
    ),
    (
        "Porcelain",
        [
            0x96b7da, 0xe3e7ec, 0xffffff, 0xf2f4f7, 0x1c242c, 0x526275, 0xd6dce4, 0xe6ebf0,
            0xffffff, 0x18232d, 0xfcfdfd,
        ],
    ),
    (
        "Sage",
        [
            0x9ec1a6, 0xd4ddd7, 0xf4f7f4, 0xe7eee9, 0x1f302a, 0x465e50, 0xc6d2c9, 0xdbe7de,
            0xf7fbf5, 0x142b23, 0xf5faf5,
        ],
    ),
    (
        "Linen",
        [
            0xe0ac80, 0xe5dcd0, 0xfbf8f3, 0xf0ebe4, 0x342d27, 0x675b50, 0xdbd0c4, 0xebe2d6,
            0xfffbf5, 0x34261c, 0xfbf7f0,
        ],
    ),
];
fn preset(i: usize) -> Palette {
    Palette(PRESETS[i].1.map(rgb))
}
impl Profile {
    pub fn palette(&self) -> Palette {
        self.themes.active.unwrap_or_else(|| {
            let mut p = preset(if self.light { 3 } else { 0 });
            p.0[0] = rgb(ACCENTS[self.accent % ACCENTS.len()]);
            p
        })
    }
    fn apply_palette(&mut self, p: Palette) {
        self.light = p.0[2].intensity() > 0.54;
        self.themes.active = Some(p);
    }
}
impl From<Palette> for Theme {
    fn from(p: Palette) -> Self {
        let [
            accent,
            top,
            bar,
            field,
            fg,
            dim,
            line,
            hover,
            clock,
            tile,
            search,
        ] = p.0;
        Self {
            accent,
            top,
            bar,
            field,
            fg: legible(fg, bar),
            dim: legible(dim, bar),
            line,
            hover,
            clock,
            tile,
            search,
        }
    }
}
impl Named {
    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut item: Named = serde_json::from_slice(bytes).ok()?;
        item.name = clean_name(&item.name)?;
        Some(item)
    }
}
fn clean_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    (!trimmed.is_empty() && trimmed.chars().count() <= 32 && !raw.chars().any(char::is_control))
        .then(|| trimmed.to_owned())
}

#[derive(Default)]
pub struct Designer {
    name: String,
    editing: Option<Picker>,
    confirm_delete: Option<usize>,
}
struct Picker {
    index: usize,
    original: Color32,
    color: Hsva,
    text: String,
}
fn hsv(c: Color32) -> Hsva {
    // The gradients are interpolated in sRGB by the UI renderer.
    Hsva::from_rgb([c.r(), c.g(), c.b()].map(|x| x as f32 / 255.))
}
fn swatch(hsv: Hsva) -> Color32 {
    let [r, g, b] = hsv.to_rgb().map(|x| (255. * x).round() as u8);
    Color32::from_rgb(r, g, b)
}
fn ramp(p: &Painter, area: Rect, a: Color32, b: Color32) {
    let mut mesh = Mesh::default();
    for (pt, col) in [
        (area.left_top(), a),
        (area.right_top(), b),
        (area.right_bottom(), b),
        (area.left_bottom(), a),
    ] {
        mesh.colored_vertex(pt, col);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(2, 3, 0);
    p.add(Shape::mesh(mesh));
}

impl Picker {
    fn new(index: usize, color: Color32) -> Self {
        Self {
            index,
            original: color,
            color: hsv(color),
            text: hex(color),
        }
    }
    // Keep the entire picker inside the drawer. Native child webviews would
    // cover the part of a popup extending over the page.
    fn show(&mut self, ui: &mut Ui, current: &mut Color32) -> bool {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(SLOTS[self.index]).font(bold(14.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = ui.button("Done").clicked();
                if ui.button("Revert").clicked() {
                    *current = self.original;
                    close = true;
                }
            });
        });
        let (plane, point) =
            ui.allocate_exact_size(vec2(ui.available_width(), 106.), Sense::click_and_drag());
        let (strip, hue) =
            ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::click_and_drag());
        let mut changed = false;
        if let Some(pos) = point
            .on_hover_cursor(CursorIcon::Crosshair)
            .interact_pointer_pos()
        {
            self.color.s = ((pos.x - plane.left()) / plane.width()).clamp(0., 1.);
            self.color.v = ((plane.bottom() - pos.y) / plane.height()).clamp(0., 1.);
            changed = true;
        }
        if let Some(pos) = hue
            .on_hover_cursor(CursorIcon::Crosshair)
            .interact_pointer_pos()
        {
            self.color.h = ((pos.x - strip.left()) / strip.width()).clamp(0., 1.);
            changed = true;
        }
        if changed {
            *current = swatch(self.color);
            self.text = hex(*current);
        }
        let p = ui.painter();
        let pure = |h| swatch(Hsva::new(h, 1., 1., 1.));
        ramp(p, plane, WHITE, pure(self.color.h));
        scenes::gradient(p, plane, Color32::TRANSPARENT, Color32::BLACK);
        for i in 0..6 {
            let x = i as f32 / 6.;
            let stop = (i + 1) as f32 / 6.;
            let band = Rect::from_min_max(
                strip.left_top() + vec2(strip.width() * x, 0.),
                strip.left_bottom() + vec2(strip.width() * stop, 0.),
            );
            ramp(p, band, pure(x), pure(stop));
        }
        for at in [
            plane.left_bottom()
                + vec2(plane.width() * self.color.s, -plane.height() * self.color.v),
            strip.left_center() + vec2(strip.width() * self.color.h, 0.),
        ] {
            p.circle_stroke(at, 6., Stroke::new(4_f32, Color32::from_black_alpha(120)));
            p.circle_stroke(at, 6., Stroke::new(2_f32, WHITE));
        }
        ui.horizontal(|ui| {
            ui.label("Hex");
            let input = ui.add(
                TextEdit::singleline(&mut self.text)
                    .char_limit(7)
                    .desired_width(91.)
                    .margin(Margin::symmetric(8, 6)),
            );
            if let Some(c) = parse_hex(&self.text) {
                if input.changed() {
                    self.color = hsv(c);
                    *current = c;
                }
                if input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    close = true;
                }
                if ui.button("Copy").clicked() {
                    ui.ctx().copy_text(hex(c));
                }
            } else {
                hint(ui, "Use six hex digits");
            }
        });
        close
    }
}

fn presets(ui: &mut Ui, current: Palette, t: Theme) -> Option<Palette> {
    let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 140.), Sense::hover());
    let mut choice = None;
    for (i, (name, _)) in PRESETS.iter().enumerate() {
        let w = (a.width() - 16.) / 3.;
        let r = Rect::from_min_size(
            a.min + vec2(i as f32 % 3. * (w + 8.), (i / 3) as f32 * 74.),
            vec2(w, 66.),
        );
        let hit = ui
            .interact(r, ui.id().with(("preset", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let palette = preset(i);
        let selected = current == palette;
        hit.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, *name)
        });
        let pl: Theme = palette.into();
        let p = ui.painter();
        p.rect_filled(r, 9., pl.bar);
        let upper = Rect::from_min_size(r.min, vec2(w, 17.));
        p.rect_filled(
            upper,
            CornerRadius {
                nw: 9,
                ne: 9,
                sw: 0,
                se: 0,
            },
            pl.top,
        );
        p.circle_filled(upper.left_center() + vec2(11., 0.), 2.7, pl.accent);
        p.rect_filled(
            Rect::from_min_size(r.min + vec2(19., 5.), vec2(w * 0.42, 12.)),
            CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            },
            pl.bar,
        );
        p.rect_filled(
            Rect::from_min_size(r.min + vec2(8., 23.), vec2(w - 16., 9.)),
            5.,
            pl.field,
        );
        p.rect_filled(
            Rect::from_min_size(r.min + vec2(13., 26.), vec2(w * 0.24, 3.)),
            2.,
            pl.dim,
        );
        text(p, r.center_bottom() - vec2(0., 18.), name, bold(13.), pl.fg);
        let stroke = if selected {
            t.accent
        } else if hit.hovered() || hit.has_focus() {
            t.fg
        } else {
            t.line
        };
        p.rect_stroke(
            r,
            9.,
            Stroke::new(if selected { 2_f32 } else { 1_f32 }, stroke),
            StrokeKind::Inside,
        );
        if hit.clicked() {
            choice = Some(palette)
        }
    }
    choice
}

fn colors(ui: &mut Ui, palette: Palette, t: Theme, editing: &mut Option<Picker>) {
    let (area, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), 6. * 37. - 5.), Sense::hover());
    let w = (area.width() - 6.) * 0.5;
    for (i, name) in SLOTS.iter().enumerate() {
        let r = Rect::from_min_size(
            area.min + vec2((i % 2) as f32 * (w + 6.), (i / 2) as f32 * 37.),
            vec2(w, 32.),
        );
        let hit = ui
            .interact(r, ui.id().with(("slot", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let active = editing.as_ref().is_some_and(|p| p.index == i);
        hit.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, *name));
        let p = ui.painter();
        if hit.hovered() || hit.has_focus() || active {
            p.rect_filled(r, 7., t.hover);
        }
        let at = r.left_center() + vec2(16., 0.);
        p.circle_filled(at, 10., palette.0[i]);
        p.circle_stroke(at, 10., Stroke::new(1_f32, t.dim.gamma_multiply(0.5)));
        left(
            p,
            at + vec2(18., 0.),
            name,
            FontId::proportional(13.),
            t.fg,
            w - 52.,
        );
        if active {
            p.rect_stroke(r, 7., Stroke::new(1_f32, t.accent), StrokeKind::Inside);
        }
        if hit.clicked() {
            *editing = (!active).then(|| Picker::new(i, palette.0[i]));
        }
        hit.on_hover_text(hex(palette.0[i]));
    }
}

impl Browser {
    pub fn pick_accent(&mut self, i: usize) {
        self.designer.editing = None;
        self.data.accent = i;
        if let Some(p) = &mut self.data.themes.active {
            p.0[0] = rgb(ACCENTS[i % ACCENTS.len()]);
        }
        self.dirty = true;
    }
    fn use_colors(&mut self, colors: Palette, name: String) {
        self.data.apply_palette(colors);
        self.dirty = true;
        self.designer = Designer {
            name,
            ..Default::default()
        };
    }
    pub fn theme_designer(&mut self, ui: &mut Ui) {
        let mut current = self.data.palette();
        let t = self.theme();
        ui.horizontal(|ui| {
            ui.add_sized(
                [62., 32.],
                Label::new(RichText::new("Presets").font(bold(15.))),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Reset colors").clicked() {
                    self.data.themes.active = None;
                    self.data.light = false;
                    self.data.accent = 0;
                    self.dirty = true;
                    self.designer = Designer::default();
                    current = self.data.palette();
                }
            });
        });
        if let Some(choice) = presets(ui, current, t) {
            self.use_colors(choice, String::new());
            current = choice;
        }
        section(ui, "Colors");
        hint(ui, "Choose a swatch to edit it live.");
        let last = self.designer.editing.as_ref().map(|p| p.index);
        colors(ui, current, t, &mut self.designer.editing);
        if let Some(edit) = &mut self.designer.editing {
            let frame = Frame::new()
                .fill(t.field)
                .corner_radius(10)
                .inner_margin(10);
            let mut next = current;
            let response = frame.show(ui, |ui| edit.show(ui, &mut next.0[edit.index]));
            if last != Some(edit.index) {
                response.response.scroll_to_me(None);
            }
            if response.inner {
                self.designer.editing = None;
            }
            if current != next {
                current = next;
                self.data.apply_palette(next);
                self.dirty = true;
            }
        }
        if t.fg != current.0[4] || t.dim != current.0[5] {
            hint(ui, "Text with low contrast is adjusted for readability.");
        }
        ui.add_space(5.);
        ui.separator();
        section(ui, "My themes");
        ui.horizontal(|ui| {
            let input = ui.add(
                TextEdit::singleline(&mut self.designer.name)
                    .desired_width((ui.available_width() - 111.).max(96.))
                    .hint_text("Name this theme")
                    .char_limit(32)
                    .margin(Margin::symmetric(10, 8)),
            );
            let name = clean_name(&self.designer.name);
            let old = self
                .data
                .themes
                .saved
                .iter()
                .position(|entry| Some(&entry.name) == name.as_ref());
            let button = RichText::new(if old.is_some() { "Update" } else { "Save" })
                .font(bold(14.))
                .color(ink_on(t.accent));
            let save = ui
                .add_enabled(
                    name.is_some(),
                    Button::new(button)
                        .fill(t.accent)
                        .corner_radius(8)
                        .min_size(vec2(ui.available_width(), 32.)),
                )
                .clicked();
            if let Some(name) = name
                && (save
                    || (old.is_none()
                        && input.lost_focus()
                        && ui.input(|i| i.key_pressed(Key::Enter))))
            {
                let item = Named {
                    name,
                    colors: current,
                };
                if let Some(i) = old {
                    self.data.themes.saved[i] = item;
                } else {
                    self.data.themes.saved.push(item);
                }
                self.dirty = true;
                self.designer.confirm_delete = None;
                self.flash("Theme saved");
            }
        });
        self.theme_list(ui, t, current);
        ui.add_space(5.);
        ui.separator();
        if self.row(ui, "folder-open", "Import theme…", "JSON") {
            self.import_theme()
        }
        if self.row(ui, "arrow-up-from-line", "Export current theme…", "JSON") {
            self.export_theme(current)
        }
        hint(ui, "Files include the theme name and colors only.");
    }

    fn theme_list(&mut self, ui: &mut Ui, t: Theme, current: Palette) {
        for i in 0..self.data.themes.saved.len() {
            let entry = &self.data.themes.saved[i];
            let selected = entry.colors == current;
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            let a = Rect::from_min_max(r.min, r.max - vec2(34., 0.));
            let hit = ui
                .interact(a, ui.id().with(("saved", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            hit.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, &entry.name)
            });
            if selected || hit.hovered() || hit.has_focus() {
                ui.painter().rect_filled(a, 8., t.hover);
            }
            for (j, slot) in [1, 2, 0].into_iter().enumerate() {
                let at = a.left_center() + vec2(15. + j as f32 * 11., 0.);
                ui.painter().circle_filled(at, 8., entry.colors.0[slot]);
                ui.painter()
                    .circle_stroke(at, 8., Stroke::new(1_f32, t.dim.gamma_multiply(0.45)));
            }
            left(
                ui.painter(),
                a.left_center() + vec2(53., 0.),
                &entry.name,
                bold(13.),
                t.fg,
                a.width() - 82.,
            );
            if selected {
                self.art.icon(
                    ui.painter(),
                    "check",
                    a.right_center() - vec2(14., 0.),
                    16.,
                    t.fg,
                )
            }
            if hit.clicked() {
                self.use_colors(entry.colors, entry.name.clone());
                return;
            }
            let del = center(r.right_center() - vec2(15., 0.), 30., 30.);
            if self
                .art
                .button(ui, del, "trash-2", "Delete saved theme", 16., t.dim)
                .clicked()
            {
                self.designer.confirm_delete = Some(i);
            }
            if self.designer.confirm_delete == Some(i) {
                let delete = ui
                    .horizontal(|ui| {
                        ui.label("Remove theme?");
                        if ui.button("Cancel").clicked() {
                            self.designer.confirm_delete = None;
                        }
                        ui.button("Remove").clicked()
                    })
                    .inner;
                if delete {
                    self.data.themes.saved.remove(i);
                    self.designer.confirm_delete = None;
                    self.dirty = true;
                    return;
                }
            }
        }
    }
    fn import_theme(&mut self) {
        use std::io::Read;
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Browserust theme", &["json"])
            .pick_file()
        else {
            return;
        };
        let mut bytes = vec![];
        let item = std::fs::File::open(path)
            .and_then(|f| f.take(8193).read_to_end(&mut bytes))
            .ok()
            .filter(|n| *n <= 8192)
            .and_then(|_| Named::parse(&bytes));
        if let Some(item) = item {
            self.use_colors(item.colors, item.name);
            self.flash("Theme applied. Save to keep a copy in My themes.");
        } else {
            self.flash("Choose a valid Browserust theme under 8 KB");
        }
    }
    fn export_theme(&mut self, colors: Palette) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Browserust theme", &["json"])
            .set_file_name("browserust-theme.json")
            .save_file()
        else {
            return;
        };
        let name = clean_name(&self.designer.name).unwrap_or_else(|| {
            PRESETS
                .iter()
                .enumerate()
                .find(|(i, _)| preset(*i) == colors)
                .map_or("My theme", |(_, p)| p.0)
                .into()
        });
        let result = serde_json::to_vec_pretty(&Named { name, colors })
            .map_err(std::io::Error::from)
            .and_then(|bytes| std::fs::write(path, bytes));
        self.flash(if result.is_ok() {
            "Theme exported"
        } else {
            "Could not write theme"
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_light_and_accent_settings_are_preserved() {
        let p: Profile = serde_json::from_str(r#"{"light":true,"accent":2}"#).unwrap();
        let t: Theme = p.palette().into();
        assert_eq!(t.bar, WHITE);
        assert_eq!(t.accent, rgb(ACCENTS[2]));
        assert_eq!(Profile::default().palette(), preset(0));
    }
    #[test]
    fn local_named_themes_and_unsaved_edits_survive_relaunch() {
        let mut p = Profile::default();
        p.themes.saved.push(Named {
            name: "Olive".into(),
            colors: preset(4),
        });
        let mut edit = preset(4);
        edit.0[10] = rgb(0x030916);
        p.apply_palette(edit);
        assert!(p.light);
        let mut restored: Profile =
            serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        restored.normalize();
        assert_eq!(restored.palette(), edit);
        assert_eq!(restored.themes.saved, p.themes.saved);
        assert_ne!(restored.themes.saved[0].colors, edit);
    }
    #[test]
    fn all_presets_roundtrip_through_portable_format_and_picker() {
        for (i, (name, _)) in PRESETS.iter().enumerate() {
            let item = Named {
                name: name.to_string(),
                colors: preset(i),
            };
            assert_eq!(
                Named::parse(&serde_json::to_vec_pretty(&item).unwrap()),
                Some(item.clone())
            );
            for c in item.colors.0 {
                assert_eq!(swatch(hsv(c)), c);
                assert_eq!(parse_hex(&hex(c)), Some(c));
            }
            let t: Theme = item.colors.into();
            assert_eq!(t.fg, item.colors.0[4]);
            assert_eq!(t.dim, item.colors.0[5]);
        }
    }
    #[test]
    fn reject_invalid_colors_or_external_data() {
        for bad in ["#abcdef00", "-0a000", "fff", "#ééé", "1234hg", "0x0000", ""] {
            assert!(parse_hex(bad).is_none());
        }
        let item = Named {
            name: "Good".into(),
            colors: preset(0),
        };
        let json = serde_json::to_value(item).unwrap();
        for (path, value) in [
            ("/name", "  "),
            ("/name", "bad\nname"),
            ("/colors/Accent", "url(https://example.org)"),
            ("/colors/Accent", "#XYZ123"),
        ] {
            let mut bad = json.clone();
            *bad.pointer_mut(path).unwrap() = value.into();
            assert!(Named::parse(&serde_json::to_vec(&bad).unwrap()).is_none());
        }
        let mut bad = json.clone();
        bad["url"] = "https://example.org".into();
        assert!(Named::parse(&serde_json::to_vec(&bad).unwrap()).is_none());
        let mut bad = json;
        bad["colors"]["Wallpaper"] = "/local/image".into();
        assert!(Named::parse(&serde_json::to_vec(&bad).unwrap()).is_none());
    }
    #[test]
    fn imported_palette_cannot_hide_its_reset_control() {
        for c in [WHITE, Color32::BLACK, rgb(0x808080)] {
            let t: Theme = Palette([c; SLOTS.len()]).into();
            assert_ne!(t.bar, t.fg);
            assert_ne!(t.bar, t.dim);
        }
    }

    #[test]
    fn drawer_applies_preset_and_custom_picker_edits_immediately() {
        let ctx = Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut b = Browser::new(&ctx, dir.path().to_owned(), false);
        b.data.plain = true;
        b.data.disable_motion = true;
        b.panel(Panel::Themes);
        let draw = |b: &mut Browser, events| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 1050.))),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| {
                    b.draw(ctx);
                },
            );
        };
        let click = |b: &mut Browser, pos| {
            draw(b, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                draw(
                    b,
                    vec![egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            draw(b, vec![]);
        };
        for _ in 0..3 {
            draw(&mut b, vec![]);
        }
        click(&mut b, pos2(1096., 209.));
        assert_eq!(b.data.palette(), preset(1));
        click(&mut b, pos2(997., 402.));
        assert_eq!(b.designer.editing.as_ref().map(|edit| edit.index), Some(0));
        click(&mut b, pos2(1112., 717.));
        assert_ne!(b.data.palette().0[0], preset(1).0[0]);
        assert_eq!(b.data.palette().0[1..], preset(1).0[1..]);
        assert!(b.dirty);
    }
}
