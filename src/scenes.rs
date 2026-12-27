use super::*;
use chrono::Datelike;

// Only the selected scene is decoded at full size. The gallery has separate 320px previews.
pub struct Scene {
    pub name: &'static str,
    pub glyph: &'static str,
    full: &'static [u8],
    preview: &'static [u8],
}
pub const SCENES: [Scene; 3] = [
    Scene {
        name: "Ember Coast",
        glyph: "waves",
        full: include_bytes!("../assets/coast.webp"),
        preview: include_bytes!("../assets/coast-preview.webp"),
    },
    Scene {
        name: "Northern Lights",
        glyph: "mountain-snow",
        full: include_bytes!("../assets/north.webp"),
        preview: include_bytes!("../assets/north-preview.webp"),
    },
    Scene {
        name: "Twilight Ridge",
        glyph: "trees",
        full: include_bytes!("../assets/summit.webp"),
        preview: include_bytes!("../assets/summit-preview.webp"),
    },
];
pub fn cover(size: Vec2, area: Vec2) -> Rect {
    let ratio = (area.x / size.x).max(area.y / size.y).max(f32::EPSILON);
    Rect::from_center_size(pos2(0.5, 0.5), area / (size * ratio))
}
pub fn gradient(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = Mesh::default();
    for (point, color) in [
        (r.left_top(), top),
        (r.right_top(), top),
        (r.right_bottom(), bottom),
        (r.left_bottom(), bottom),
    ] {
        m.colored_vertex(point, color);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}
impl Browser {
    pub fn scene_index(&self) -> usize {
        if self.data.rotate_scenes {
            chrono::Local::now().date_naive().num_days_from_ce() as usize % SCENES.len()
        } else {
            self.data.scene % SCENES.len()
        }
    }
    pub fn pick_scene(&mut self, idx: usize) {
        self.data.rotate_scenes = false;
        self.data.custom_wall = false;
        self.data.plain = false;
        self.data.scene = idx % SCENES.len();
        self.dirty = true;
    }
    pub fn wallpaper(&mut self, ui: &Ui, r: Rect) {
        let t = self.theme();
        if self.data.plain {
            self.art.wall = None;
            self.art.scene_key = None;
            ui.painter().rect_filled(r, 0., t.field);
            return;
        }
        let idx = self.scene_index();
        let key = if self.data.custom_wall {
            SCENES.len()
        } else {
            idx
        };
        if self.art.scene_key != Some(key) || self.art.wall.is_none() {
            if self.data.custom_wall {
                let file = self.root.join("wallpaper");
                self.art.wall = std::fs::metadata(&file)
                    .ok()
                    .filter(|m| m.len() <= 24 * 1024 * 1024)
                    .and_then(|_| std::fs::read(file).ok())
                    .and_then(|bytes| texture(ui.ctx(), &bytes).ok());
                if self.art.wall.is_none() {
                    self.data.custom_wall = false;
                    self.flash("Wallpaper unavailable. Using a built-in scene.");
                }
            }
            if !self.data.custom_wall {
                self.art.wall = texture(ui.ctx(), SCENES[idx].full).ok()
            }
            self.art.scene_key = Some(key);
        }
        if let Some(wall) = &self.art.wall {
            let p = ui.painter();
            p.image(wall.id(), r, cover(wall.size_vec2(), r.size()), WHITE);
            let extra = self.data.dim as f32 / 100.;
            let base = if self.data.custom_wall { 0.29 } else { 0.06 };
            let shade =
                |x: f32| Color32::from_black_alpha((255. * (base + x + extra).min(0.94)) as u8);
            let mut upper = r;
            upper.max.y = r.top() + r.height() * 0.72;
            gradient(p, upper, shade(0.16), shade(0.015));
            let mut lower = r;
            lower.min.y = upper.max.y;
            gradient(p, lower, shade(0.015), shade(0.48));
        }
    }
    pub fn choose_wall(&mut self, c: &Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Wallpaper", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
        else {
            return;
        };
        if std::fs::metadata(&path).map_or(true, |m| m.len() > 24 * 1024 * 1024) {
            self.flash("Choose an image under 24 MB");
            return;
        }
        let result = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                let wall = texture(c, &bytes)?;
                std::fs::write(self.root.join("wallpaper"), bytes).map_err(|e| e.to_string())?;
                Ok(wall)
            });
        match result {
            Ok(wall) => {
                self.art.wall = Some(wall);
                self.art.scene_key = Some(SCENES.len());
                self.data.plain = false;
                self.data.custom_wall = true;
                self.data.rotate_scenes = false;
                self.dirty = true
            }
            Err(e) => self.flash(&e),
        }
    }
    pub fn gallery(&mut self, ui: &mut Ui) {
        let t = self.theme();
        if self.art.thumbs.is_empty() {
            self.art.thumbs = SCENES
                .iter()
                .map(|s| texture(ui.ctx(), s.preview).expect("packaged scene"))
                .collect();
        }
        let w = (ui.available_width() - 10.) * 0.5;
        let h = w * 0.59;
        let (area, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), h * 2. + 10.), Sense::hover());
        for i in 0..=SCENES.len() {
            let a = Rect::from_min_size(
                area.min + vec2((i % 2) as f32 * (w + 10.), (i / 2) as f32 * (h + 10.)),
                vec2(w, h),
            );
            let res = ui
                .interact(a, ui.id().with(("scene", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let p = ui.painter();
            let plain = i == SCENES.len();
            let selected = if plain {
                self.data.plain
            } else {
                !self.data.plain && !self.data.custom_wall && i == self.scene_index()
            };
            if plain {
                p.rect_filled(a, 10., t.field);
            } else {
                let thumb = &self.art.thumbs[i];
                Image::new((thumb.id(), thumb.size_vec2()))
                    .uv(cover(thumb.size_vec2(), a.size()))
                    .corner_radius(10)
                    .paint_at(ui, a);
            }
            let label = if plain { "Plain" } else { SCENES[i].name };
            let fg = if plain { t.fg } else { WHITE };
            let anchor = a.left_bottom() + vec2(11., -16.);
            if !plain {
                p.rect_filled(
                    Rect::from_min_size(a.left_bottom() + vec2(0., -29.), vec2(a.width(), 29.)),
                    CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 10,
                        se: 10,
                    },
                    Color32::from_black_alpha(120),
                );
            }
            left(p, anchor, label, bold(12.), fg, w - 18.);
            if selected || res.hovered() {
                p.rect_stroke(
                    a.expand(2.),
                    12.,
                    Stroke::new(2_f32, if selected { t.accent } else { t.dim }),
                    StrokeKind::Inside,
                );
            }
            if selected {
                let at = a.right_top() + vec2(-16., 16.);
                p.circle_filled(at, 10., t.accent);
                self.art.icon(p, "check", at, 14., rgb(0x121720));
            }
            if res.clicked() {
                if plain {
                    self.data.plain = true;
                    self.data.rotate_scenes = false;
                    self.data.custom_wall = false;
                    self.dirty = true;
                } else {
                    self.pick_scene(i)
                }
            }
        }
        ui.add_space(4.);
        if self.row(ui, "image", "Choose a photo…", "") {
            self.choose_wall(ui.ctx())
        }
        if !self.data.custom_wall
            && self.root.join("wallpaper").is_file()
            && self.row(ui, "images", "Use my last photo", "")
        {
            self.data.custom_wall = true;
            self.data.plain = false;
            self.data.rotate_scenes = false;
            self.dirty = true;
        }
        if toggle(ui, t, "Change scene daily", &mut self.data.rotate_scenes) {
            if self.data.rotate_scenes {
                self.data.custom_wall = false;
                self.data.plain = false;
            }
            self.dirty = true
        }
        if !self.data.plain {
            ui.horizontal(|ui| {
                ui.label("Darken");
                self.dirty |= ui
                    .add(Slider::new(&mut self.data.dim, 0..=70).suffix("%"))
                    .changed();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_always_crops_centered() {
        for area in [vec2(340., 800.), vec2(1280., 720.), vec2(2560., 900.)] {
            let uv = cover(vec2(1672., 941.), area);
            assert!(uv.width() <= 1.00001 && uv.height() <= 1.00001);
            assert!((uv.center() - pos2(0.5, 0.5)).length() < 0.0001);
            assert!((uv.width() * 1672. / (uv.height() * 941.) - area.x / area.y).abs() < 0.001);
        }
    }
}
