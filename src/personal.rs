//! Personal layout settings and locally generated, metadata-free shortcut pictures.
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use panels::{hint, section};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutOptions {
    pub caption: String,
    pub hide_date: bool,
    pub bold: bool,
    pub scale: i8,
    pub alignment: i8,
    pub size: i8,
    pub radius: i8,
    pan_x: i8,
    pan_y: i8,
    zoom: u8,
    pub hide_home: bool,
    hidden: [bool; 7],
}
const TOOLS: [(Panel, &str); 7] = [
    (Panel::Bookmarks, "Bookmarks"),
    (Panel::Downloads, "Downloads"),
    (Panel::Protection, "Ad blocker"),
    (Panel::Extensions, "Extensions"),
    (Panel::History, "History"),
    (Panel::Reading, "Reading list"),
    (Panel::Settings, "Settings"),
];
impl LayoutOptions {
    pub fn hidden(&self, panel: Panel) -> bool {
        TOOLS
            .iter()
            .position(|(id, _)| *id == panel)
            .is_some_and(|i| self.hidden[i])
    }
    pub fn crop(&self, uv: Rect) -> Rect {
        let size = uv.size() / (1. + self.zoom.min(100) as f32 / 100.);
        let pos = vec2(
            self.pan_x.clamp(-100, 100) as f32,
            self.pan_y.clamp(-100, 100) as f32,
        ) / 200.
            + vec2(0.5, 0.5);
        Rect::from_min_size(((Vec2::splat(1.) - size) * pos).to_pos2(), size)
    }
}
type Photo = Result<String, &'static str>;
#[derive(Default)]
pub struct Photos {
    pub draft: String,
    pub cache: std::collections::HashMap<usize, Option<TextureHandle>>,
    preview: Option<TextureHandle>,
    worker: Option<std::sync::mpsc::Receiver<Photo>>,
}
fn thumbnail(bytes: &[u8]) -> Photo {
    let image = bounded_image(bytes).map_err(|_| "Choose a valid PNG, JPEG or WebP.")?;
    let square = image.resize_to_fill(96, 96, image::imageops::FilterType::Triangle);
    let mut output = Cursor::new(Vec::new());
    square
        .write_to(&mut output, image::ImageFormat::Png)
        .map_err(|_| "Could not convert that picture.")?;
    Ok(STANDARD.encode(output.into_inner()))
}
fn import(path: PathBuf) -> Photo {
    let mut bytes = Vec::new();
    const MAX: u64 = 24 * 1024 * 1024;
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX + 1).read_to_end(&mut bytes))
        .map_err(|_| "Could not read that file.")?;
    if bytes.len() as u64 > MAX {
        return Err("Choose a picture under 24 MB.");
    }
    thumbnail(&bytes)
}
fn load(c: &Context, value: &str) -> Option<TextureHandle> {
    if value.is_empty() || value.len() > 140_000 {
        return None;
    }
    let bytes = STANDARD.decode(value).ok()?;
    if image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png)
        .into_dimensions()
        .ok()?
        != (96, 96)
    {
        return None;
    }
    texture(c, &bytes).ok()
}
impl Photos {
    pub fn loading(&self) -> bool {
        self.worker.is_some()
    }
    pub fn edit(&mut self, link: Option<&profile::Link>) {
        self.draft = link.map(|l| l.photo.clone()).unwrap_or_default();
        self.preview = None;
        self.worker = None;
    }
    pub fn paint(&mut self, ui: &Ui, i: usize, photo: &str, r: Rect, radius: u8) -> bool {
        if photo.is_empty() {
            return false;
        }
        if let Some(t) = self.cache.entry(i).or_insert_with(|| load(ui.ctx(), photo)) {
            egui::Image::new((t.id(), r.size()))
                .corner_radius(radius)
                .paint_at(ui, r);
            true
        } else {
            false
        }
    }
}
impl Browser {
    pub fn photo_editor(&mut self, ui: &mut Ui) {
        section(ui, "Shortcut picture");
        if let Some(rx) = &self.photos.worker {
            match rx.try_recv() {
                Ok(Ok(value)) => {
                    self.photos.draft = value;
                    self.photos.preview = None;
                    self.photos.worker = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    return;
                }
                error => {
                    self.photos.worker = None;
                    self.flash(if let Ok(Err(message)) = error {
                        message
                    } else {
                        "Could not load picture."
                    });
                }
            }
        }
        let photos = &mut self.photos;
        if photos.preview.is_none() {
            photos.preview = load(ui.ctx(), &photos.draft);
        }
        ui.horizontal(|ui| {
            if let Some(texture) = &photos.preview {
                ui.add(egui::Image::new((texture.id(), vec2(44., 44.))).corner_radius(12));
            }
            if ui.button("Choose picture…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Picture", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
            {
                let (tx, rx) = std::sync::mpsc::channel();
                let c = ui.ctx().clone();
                photos.worker = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(import(path));
                    c.request_repaint();
                });
            }
            if !photos.draft.is_empty() && ui.button("Use site icon").clicked() {
                photos.draft.clear();
                photos.preview = None;
            }
        });
        hint(ui, "Only a small square copy is saved in this profile.");
    }
    pub fn personal(&mut self, ui: &mut Ui) {
        let t = self.theme();
        let layout = &mut self.data.layout;
        let mut changed = false;
        section(ui, "Start page");
        ui.horizontal(|ui| {
            for (id, name) in [(-1, "Left"), (0, "Center"), (1, "Right")] {
                changed |= ui
                    .selectable_value(&mut layout.alignment, id, name)
                    .changed();
            }
        });
        if self.data.clean_home || self.data.hide_clock {
            hint(ui, "Turn on the clock in Customize to see these changes.");
        }
        changed |= ui
            .add(
                TextEdit::singleline(&mut layout.caption)
                    .hint_text("Replace the date with a message")
                    .char_limit(48)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(10, 8)),
            )
            .changed();
        changed |= toggle(ui, t, "Hide caption and date", &mut layout.hide_date);
        changed |= toggle(ui, t, "Bold clock", &mut layout.bold);
        changed |= ui
            .add(
                Slider::new(&mut layout.scale, -42..=10)
                    .text("Clock size")
                    .show_value(false),
            )
            .changed();
        changed |= ui
            .add(
                Slider::new(&mut layout.size, -12..=14)
                    .text("Shortcut size")
                    .show_value(false),
            )
            .changed();
        changed |= ui
            .add(
                Slider::new(&mut layout.radius, -32..=18)
                    .text("Roundness")
                    .show_value(false),
            )
            .changed();
        hint(ui, "Right-click a shortcut to give it your own picture.");
        ui.separator();
        section(ui, "Wallpaper framing");
        changed |= ui
            .add(
                Slider::new(&mut layout.zoom, 0..=100)
                    .text("Zoom")
                    .show_value(false),
            )
            .changed();
        changed |= ui
            .add(
                Slider::new(&mut layout.pan_x, -100..=100)
                    .text("Horizontal")
                    .show_value(false),
            )
            .changed();
        changed |= ui
            .add(
                Slider::new(&mut layout.pan_y, -100..=100)
                    .text("Vertical")
                    .show_value(false),
            )
            .changed();
        ui.separator();
        section(ui, "Toolbar buttons");
        let mut home = !layout.hide_home;
        changed |= toggle(ui, t, "Home", &mut home);
        layout.hide_home = !home;
        for (i, (_, name)) in TOOLS.into_iter().enumerate() {
            let mut shown = !layout.hidden[i] && (i < 4 || self.data.show_more_tools);
            if toggle(ui, t, name, &mut shown) {
                if i >= 4 && !self.data.show_more_tools {
                    layout.hidden[4..].fill(true);
                    self.data.show_more_tools = true;
                }
                layout.hidden[i] = !shown;
                changed = true;
            }
        }
        ui.separator();
        if ui.button("Reset layout and toolbar").clicked() {
            *layout = Default::default();
            self.data.show_more_tools = false;
            changed = true;
        }
        if changed {
            self.dirty = true;
            ui.ctx().request_repaint();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framing_stays_in_bounds() {
        let uv = scenes::cover(vec2(1900., 1060.), vec2(850., 720.));
        assert_eq!(LayoutOptions::default().crop(uv), uv);
        let edge = LayoutOptions {
            pan_x: 100,
            pan_y: -100,
            zoom: 100,
            ..Default::default()
        }
        .crop(uv);
        assert_eq!(edge.right(), 1.);
        assert_eq!(edge.top(), 0.);
    }
    #[test]
    fn shortcut_picture_roundtrip() {
        assert!(thumbnail(b"not an image").is_err());
        let pic = thumbnail(include_bytes!("../assets/icon.png")).unwrap();
        let mut data = Profile::default();
        data.normalize();
        data.shortcuts.as_mut().unwrap()[0].photo = pic;
        let copy: Profile = serde_json::from_slice(&serde_json::to_vec(&data).unwrap()).unwrap();
        let c = Context::default();
        assert_eq!(
            load(&c, &copy.shortcuts.unwrap()[0].photo).unwrap().size(),
            [96, 96]
        );
        assert!(load(&c, "junk").is_none());
    }
}
