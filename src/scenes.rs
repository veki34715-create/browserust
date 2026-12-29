use super::*;
use chrono::Datelike;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const MAX_FILE: u64 = 24 * 1024 * 1024;
enum Source {
    Scene(usize, bool),
    Photo(PathBuf),
    Import { path: PathBuf, root: PathBuf },
}

struct Ready {
    image: ColorImage,
    // Stage bytes beside the profile. Only the currently selected import
    // may replace the user's last photo, after a successful decode.
    staged: Option<tempfile::NamedTempFile>,
}
type Decoded = Result<Ready, &'static str>;

impl Source {
    fn decode(self) -> Decoded {
        let (path, root) = match self {
            Self::Scene(i, compact) => {
                let bytes = SCENES[i].full;
                let image = if compact {
                    let img = bounded_image(bytes)
                        .map_err(|_| "Could not load scene")?
                        .thumbnail(1320, 744)
                        .into_rgba8();
                    ColorImage::from_rgba_unmultiplied(
                        [img.width() as usize, img.height() as usize],
                        img.as_raw(),
                    )
                } else {
                    decode_image(bytes).map_err(|_| "Could not load scene")?
                };
                return Ok(Ready {
                    image,
                    staged: None,
                });
            }
            Self::Photo(path) => (path, None),
            Self::Import { path, root } => (path, Some(root)),
        };
        let read_error = "Could not read the selected photo";
        let size_error = "Choose an image under 24 MB";
        let save_error = "Could not save your wallpaper";
        let meta = std::fs::metadata(&path).map_err(|_| read_error)?;
        if !meta.is_file() || meta.len() > MAX_FILE {
            return Err(size_error);
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX_FILE + 1).read_to_end(&mut bytes))
            .map_err(|_| read_error)?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(size_error);
        }
        let image =
            decode_image(&bytes).map_err(|_| "Choose a smaller, valid PNG, JPEG or WebP image")?;
        let staged = if let Some(root) = root {
            let mut f = tempfile::NamedTempFile::new_in(root).map_err(|_| save_error)?;
            f.write_all(&bytes).map_err(|_| save_error)?;
            Some(f)
        } else {
            None
        };
        Ok(Ready { image, staged })
    }
}

// One worker at most, with one replaceable waiting request. It exits when
// idle. No UI operation waits for a decode, read or write to finish.
#[derive(Default)]
struct Queue {
    generation: u64,
    running: bool,
    next: Option<Source>,
    result: Option<Decoded>,
}

#[derive(Default)]
pub struct Decoder {
    queue: Arc<Mutex<Queue>>,
    waiting: bool,
    importing: bool,
}
impl Decoder {
    fn cancel(&mut self) {
        if self.waiting {
            let mut q = self.queue.lock().unwrap();
            q.generation = q.generation.wrapping_add(1);
            q.next = None;
            q.result = None;
            self.waiting = false;
            self.importing = false;
        }
    }
    fn start(&mut self, c: &Context, source: Source) {
        self.waiting = true;
        self.importing = matches!(source, Source::Import { .. });
        {
            let mut q = self.queue.lock().unwrap();
            q.generation = q.generation.wrapping_add(1);
            q.next = Some(source);
            q.result = None;
            if q.running {
                return;
            }
            q.running = true;
        }
        let queue = self.queue.clone();
        let ctx = c.clone();
        let spawn = std::thread::Builder::new()
            .name("wallpaper".into())
            .spawn(move || {
                loop {
                    let (source, generation) = {
                        let mut q = queue.lock().unwrap();
                        let Some(source) = q.next.take() else {
                            q.running = false;
                            return;
                        };
                        (source, q.generation)
                    };
                    let decoded = std::panic::catch_unwind(|| source.decode())
                        .unwrap_or(Err("Wallpaper unavailable"));
                    let mut q = queue.lock().unwrap();
                    if generation == q.generation {
                        q.result = Some(decoded);
                        drop(q);
                        ctx.request_repaint();
                    }
                }
            });
        if spawn.is_err() {
            let mut q = self.queue.lock().unwrap();
            q.running = false;
            q.next = None;
            q.result = Some(Err("Could not start wallpaper decoder"));
            drop(q);
            c.request_repaint();
        }
    }
    fn take(&mut self) -> Option<Decoded> {
        if !self.waiting {
            return None;
        }
        let value = self.queue.lock().unwrap().result.take()?;
        self.waiting = false;
        self.importing = false;
        Some(value)
    }
}

impl Art {
    pub fn clear_wall(&mut self) {
        self.wall = None;
        self.scene_key = None;
        // A user-selected import still needs to finish, even if they have
        // switched to a web page or started from a plain background.
        if !self.decoder.importing {
            self.decoder.cancel();
        }
    }
    pub fn wall_loading(&self) -> bool {
        self.decoder.waiting
    }
}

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
        self.art.decoder.cancel();
        self.art.clear_wall();
        self.data.rotate_scenes = false;
        self.data.custom_wall = false;
        self.data.plain = false;
        self.data.scene = idx % SCENES.len();
        self.dirty = true;
    }
    pub fn wall_tick(&mut self, ctx: &Context) {
        let import = self.art.decoder.importing;
        let Some(decoded) = self.art.decoder.take() else {
            return;
        };
        let result = decoded.and_then(|ready| {
            if let Some(file) = ready.staged {
                file.persist(self.root.join("wallpaper"))
                    .map_err(|_| "Could not save your wallpaper")?;
                self.art.scene_key = Some(SCENES.len());
                self.data.plain = false;
                self.data.custom_wall = true;
                self.data.rotate_scenes = false;
                self.dirty = true;
            }
            Ok(ready.image)
        });
        match result {
            Ok(image) => {
                self.art.wall = Some(ctx.load_texture("wallpaper", image, TextureOptions::LINEAR))
            }
            Err(e) if import => {
                self.art.clear_wall();
                self.flash(e)
            }
            Err(_) if self.data.custom_wall => {
                self.data.custom_wall = false;
                self.dirty = true;
                self.art.clear_wall();
                self.flash("Wallpaper unavailable. Using a built-in scene.")
            }
            Err(e) => self.flash(e),
        }
    }

    pub fn wallpaper(&mut self, ui: &Ui, r: Rect) {
        let t = self.theme();
        if self.data.plain {
            self.art.clear_wall();
            ui.painter().rect_filled(r, 0., t.field);
            return;
        }
        let idx = self.scene_index();
        let key = if self.data.custom_wall {
            SCENES.len()
        } else {
            idx
        };
        if self.art.scene_key != Some(key) && !self.art.decoder.importing {
            let source = if self.data.custom_wall {
                self.art.wall = None;
                Source::Photo(self.root.join("wallpaper"))
            } else {
                self.art.wall = self
                    .art
                    .thumbs
                    .get(idx)
                    .cloned()
                    .or_else(|| texture(ui.ctx(), SCENES[idx].preview).ok());
                let size = r.size() * ui.ctx().pixels_per_point();
                Source::Scene(idx, size.x <= 1320. && size.y <= 744.)
            };
            self.art.scene_key = Some(key);
            self.art.decoder.start(ui.ctx(), source);
        }
        if self.art.wall.is_none() {
            ui.painter().rect_filled(r, 0., rgb(0x171c29));
        }
        if let Some(wall) = &self.art.wall {
            let p = ui.painter();
            p.image(
                wall.id(),
                r,
                self.data.layout.crop(cover(wall.size_vec2(), r.size())),
                WHITE,
            );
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
        self.art.decoder.start(
            c,
            Source::Import {
                path,
                root: self.root.clone(),
            },
        );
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
                self.art.icon(p, "check", at, 14., ink_on(t.accent));
            }
            if res.clicked() {
                if plain {
                    self.art.decoder.cancel();
                    self.art.clear_wall();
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
        let action = if self.art.wall_loading() && self.art.decoder.importing {
            "Loading photo…"
        } else {
            "Choose a photo…"
        };
        if self.row(ui, "image", action, "") {
            self.choose_wall(ui.ctx())
        }
        if !self.data.custom_wall
            && self.root.join("wallpaper").is_file()
            && self.row(ui, "images", "Use my last photo", "")
        {
            self.art.decoder.cancel();
            self.art.clear_wall();
            self.data.custom_wall = true;
            self.data.plain = false;
            self.data.rotate_scenes = false;
            self.dirty = true;
        }
        if toggle(ui, t, "Change scene daily", &mut self.data.rotate_scenes) {
            if self.data.rotate_scenes {
                self.art.decoder.cancel();
                self.art.clear_wall();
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

    fn settle(b: &mut Browser, c: &Context) {
        let start = Instant::now();
        while b.art.wall_loading() {
            assert!(start.elapsed() < Duration::from_secs(12));
            b.wall_tick(c);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn preview_precedes_full_texture_and_plain_mode_releases_it() {
        let c = Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut b = Browser::new(&c, dir.path().to_owned(), false);
        let show = |b: &mut Browser| {
            let _ = c.run(RawInput::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| b.wallpaper(ui, ui.max_rect()));
            });
        };
        show(&mut b);
        assert!(b.art.wall_loading());
        assert!(b.art.wall.as_ref().unwrap().size()[0] <= 320);
        b.pick_scene(2);
        show(&mut b);
        settle(&mut b, &c);
        assert_eq!(b.art.scene_key, Some(2));
        assert!(b.art.wall.as_ref().unwrap().size()[0] > 320);
        b.data.plain = true;
        show(&mut b);
        assert!(!b.art.wall_loading());
        assert!(b.art.wall.is_none());
        assert!(b.art.scene_key.is_none());
    }

    #[test]
    fn only_a_current_successful_photo_import_replaces_previous_bytes() {
        let c = Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut b = Browser::new(&c, dir.path().to_owned(), false);
        let original = dir.path().join("wallpaper");
        let selected = dir.path().join("new.webp");
        let invalid = dir.path().join("invalid.webp");
        std::fs::write(&original, SCENES[0].preview).unwrap();
        std::fs::write(&selected, SCENES[1].preview).unwrap();
        std::fs::write(&invalid, b"corrupt").unwrap();
        let import = |path: &std::path::Path| Source::Import {
            path: path.to_path_buf(),
            root: dir.path().to_owned(),
        };
        b.art.decoder.start(&c, import(&selected));
        b.pick_scene(2);
        b.art.decoder.start(&c, import(&invalid));
        settle(&mut b, &c);
        assert!(!b.data.custom_wall);
        assert_eq!(std::fs::read(&original).unwrap(), SCENES[0].preview);
        b.art.decoder.start(&c, import(&selected));
        b.art.clear_wall(); // Economy mode may evict the previous texture.
        settle(&mut b, &c);
        assert!(b.data.custom_wall);
        assert_eq!(std::fs::read(&original).unwrap(), SCENES[1].preview);
        b.art.clear_wall();
        std::fs::remove_file(&original).unwrap();
        b.art.decoder.start(&c, Source::Photo(original));
        settle(&mut b, &c);
        assert!(!b.data.custom_wall);
        assert!(b.art.wall.is_none());
    }

    #[test]
    fn reject_oversized_wallpaper_before_decoding() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.webp");
        std::fs::File::create(&path)
            .unwrap()
            .set_len(MAX_FILE + 1)
            .unwrap();
        assert_eq!(
            Source::Photo(path).decode().err(),
            Some("Choose an image under 24 MB")
        );
    }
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
