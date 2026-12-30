use super::*;
use std::collections::HashMap;
pub fn key_labels(label: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(target_os = "macos")
        && (label.contains("Ctrl+") || label.contains("Alt+") || label.contains("F11"))
    {
        label
            .replace("Ctrl+H", "Cmd+Shift+H")
            .replace("Ctrl+", "Cmd+")
            .replace("Alt+Left", "Cmd+[")
            .replace("Alt+Right", "Cmd+]")
            .replace("F11", "Ctrl+Cmd+F")
            .into()
    } else {
        label.into()
    }
}
pub const WHITE: Color32 = Color32::WHITE;
pub fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}
pub fn center(at: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_center_size(at, vec2(w, h))
}
pub fn text(p: &Painter, at: Pos2, s: &str, f: FontId, color: Color32) {
    p.text(at, Align2::CENTER_CENTER, s, f, color);
}
pub fn left(p: &Painter, at: Pos2, s: &str, f: FontId, color: Color32, width: f32) {
    let job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping {
            max_width: width.max(0.),
            max_rows: 1,
            break_anywhere: true,
            ..Default::default()
        },
        ..egui::text::LayoutJob::simple_singleline(s.into(), f, color)
    };
    let galley = p.layout_job(job);
    p.galley(at - vec2(0., galley.size().y / 2.), galley, color);
}
pub fn host(s: &str) -> String {
    url::Url::parse(s)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.trim_start_matches("www.").to_owned())
        })
        .unwrap_or("New tab".into())
}
pub fn title(t: &Tab) -> String {
    if t.title.is_empty() {
        if t.private && t.url.is_empty() {
            "Private tab".into()
        } else {
            host(&t.url)
        }
    } else {
        t.title.clone()
    }
}
fn brand(h: &str) -> Option<(&'static str, u32)> {
    let h = h.trim_end_matches('.');
    let brands = [
        ("youtube.com", "youtube", 0xff1934),
        ("youtu.be", "youtube", 0xff1934),
        ("mail.google.com", "gmail", 0xff5448),
        ("drive.google.com", "googledrive", 0x429c75),
        ("maps.google.com", "googlemaps", 0x4285f4),
        ("google.com", "google", 0x4285f4),
        ("reddit.com", "reddit", 0xff5019),
        ("spotify.com", "spotify", 0x1ed760),
        ("github.com", "github", 0),
        ("wikipedia.org", "wikipedia", 0),
        ("x.com", "brand-x", 0),
        ("duckduckgo.com", "duckduckgo", 0xff733e),
        ("brave.com", "brave", 0xff7034),
        ("cloudflare.com", "cloudflare", 0xf89827),
        ("facebook.com", "facebook", 0x378dff),
        ("twitch.tv", "twitch", 0xac73ff),
        ("discord.com", "discord", 0x7881ff),
        ("instagram.com", "instagram", 0xef5183),
        ("netflix.com", "netflix", 0xe50914),
        ("stackoverflow.com", "stackoverflow", 0xf48024),
        ("pinterest.com", "pinterest", 0xe60023),
        ("bsky.app", "bluesky", 0x2989ff),
        ("mastodon.social", "mastodon", 0x968cff),
    ];
    brands
        .into_iter()
        .find(|(domain, _, _)| {
            h == *domain || h.strip_suffix(domain).is_some_and(|s| s.ends_with('.'))
        })
        .map(|(_, key, color)| (key, color))
}
#[cfg(test)]
mod tests {
    #[test]
    fn brand_matches_whole_domain() {
        use super::brand;
        assert_eq!(brand("en.wikipedia.org").unwrap().0, "wikipedia");
        assert_eq!(brand("mail.google.com").unwrap().0, "gmail");
        assert!(brand("github.example").is_none());
        assert!(brand("notgithub.com").is_none());
        assert!(brand("github.com.example.org").is_none());
    }
}
pub struct Art {
    icons: TextureHandle,
    uv: HashMap<&'static str, Rect>,
    pub wall: Option<TextureHandle>,
    pub thumbs: Vec<TextureHandle>,
    pub scene_key: Option<usize>,
    pub decoder: scenes::Decoder,
}
pub(super) fn bounded_image(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(160 * 1024 * 1024);
    r.limits(limits);
    r.decode().map_err(|e| e.to_string())
}
pub(super) fn decode_image(bytes: &[u8]) -> Result<ColorImage, String> {
    let mut img = bounded_image(bytes)?;
    if img.width() > 2560 || img.height() > 1600 {
        img = img.thumbnail(2560, 1600)
    }
    Ok(pixels(img))
}

// JPEG scenes are already opaque. Building an intermediate RGBA image
// would allocate another four bytes per pixel alongside the final texture.
pub(super) fn pixels(img: image::DynamicImage) -> ColorImage {
    let size = [img.width() as usize, img.height() as usize];
    match img {
        image::DynamicImage::ImageRgb8(rgb) => ColorImage::from_rgb(size, rgb.as_raw()),
        other => ColorImage::from_rgba_unmultiplied(size, other.into_rgba8().as_raw()),
    }
}
pub(super) fn texture(c: &Context, bytes: &[u8]) -> Result<TextureHandle, String> {
    Ok(c.load_texture("art", decode_image(bytes)?, TextureOptions::LINEAR))
}
impl Art {
    pub fn new(c: &Context) -> Self {
        let atlas = include_bytes!("../assets/glyphs.png");
        let (icons, cell) = if c.pixels_per_point() <= 1.25 {
            let raw = bounded_image(atlas).unwrap();
            let mini = raw
                .thumbnail_exact(raw.width() / 2, raw.height() / 2)
                .into_rgba8();
            let pix = ColorImage::from_rgba_unmultiplied(
                [mini.width() as _, mini.height() as _],
                mini.as_raw(),
            );
            (c.load_texture("icons", pix, TextureOptions::LINEAR), 32.)
        } else {
            (texture(c, atlas).unwrap(), 64.)
        };
        let rows = icons.size_vec2().y / cell;
        let uv = include_str!("../assets/glyphs.txt")
            .split_whitespace()
            .enumerate()
            .map(|(i, name)| {
                let min = pos2((i % 16) as f32 / 16., (i / 16) as f32 / rows);
                (name, Rect::from_min_size(min, vec2(1. / 16., 1. / rows)))
            })
            .collect();
        Self {
            icons,
            uv,
            wall: None,
            thumbs: vec![],
            scene_key: None,
            decoder: Default::default(),
        }
    }
    pub fn icon(&self, p: &Painter, name: &str, at: Pos2, size: f32, color: Color32) {
        #[cfg(test)]
        assert!(
            self.uv.contains_key(name),
            "Missing icon {name} in the local glyph atlas"
        );
        if let Some(uv) = self.uv.get(name) {
            p.image(self.icons.id(), center(at, size, size), *uv, color);
        }
    }
    pub fn button(
        &self,
        ui: &mut Ui,
        area: Rect,
        name: &str,
        tip: &str,
        size: f32,
        color: Color32,
    ) -> Response {
        let r = ui
            .interact(area, ui.auto_id_with((name, tip)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        ui.skip_ahead_auto_ids(1);
        if r.hovered() || r.has_focus() || r.is_pointer_button_down_on() {
            ui.painter().rect_filled(
                area,
                7.,
                color.gamma_multiply(if r.is_pointer_button_down_on() {
                    0.21
                } else {
                    0.12
                }),
            );
        }
        self.icon(ui.painter(), name, area.center(), size, color);
        r.on_hover_text(key_labels(tip).as_ref())
    }
    pub fn mark(&self, p: &Painter, url: &str, at: Pos2, size: f32, fg: Color32) {
        let h = host(url);
        let Some((key, color)) = brand(&h) else {
            // Derive a stable monogram without making a favicon request or
            // sending the host to an external logo service.
            if let Some(first) = h.chars().find(char::is_ascii_alphanumeric) {
                let palette = [0xffae80, 0x93c5fc, 0x8cddc7, 0xf5bd74, 0xc3b5ff, 0xfbabc1];
                let idx = h
                    .bytes()
                    .fold(0usize, |n, c| n.wrapping_mul(31).wrapping_add(c as usize))
                    % palette.len();
                p.rect_filled(
                    center(at, size, size),
                    (size * 0.32) as u8,
                    rgb(palette[idx]),
                );
                text(
                    p,
                    at,
                    &first.to_ascii_uppercase().to_string(),
                    bold((size * 0.65).max(10.)),
                    rgb(0x171820),
                );
            } else {
                self.icon(p, "globe", at, size, fg);
            }
            return;
        };
        if matches!(key, "youtube" | "reddit" | "spotify") {
            p.circle_filled(
                at,
                size * if key == "youtube" { 0.22 } else { 0.39 },
                if key == "spotify" {
                    rgb(0x12161a)
                } else {
                    WHITE
                },
            );
        }
        self.icon(p, key, at, size, if color == 0 { fg } else { rgb(color) });
    }
}
pub const UV: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 { x: 1., y: 1. },
};
pub const ACCENTS: [u32; 7] = [
    0xa7cec7, 0x97b7e7, 0xa2c9a2, 0xbeb3d6, 0xe7a9ae, 0xeab780, 0xd3d6db,
];
#[derive(Clone, Copy, PartialEq)]
pub struct Theme {
    pub top: Color32,
    pub bar: Color32,
    pub field: Color32,
    pub fg: Color32,
    pub dim: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub hover: Color32,
    pub clock: Color32,
    pub tile: Color32,
    pub search: Color32,
}
pub fn ink_on(surface: Color32) -> Color32 {
    if surface.intensity() > 0.54 {
        rgb(0x171820)
    } else {
        WHITE
    }
}
// Keep the designer and its reset control legible even when importing a
// palette with identical toolbar, text and label colors.
pub fn legible(color: Color32, surface: Color32) -> Color32 {
    if (surface.intensity() - color.intensity()).abs() < 0.28 {
        ink_on(surface)
    } else {
        color
    }
}
impl Browser {
    pub fn theme(&self) -> Theme {
        self.data.palette().into()
    }
}
pub fn toggle(ui: &mut Ui, t: Theme, label: &str, value: &mut bool) -> bool {
    let (a, h) = ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::click());
    let h = h.on_hover_cursor(CursorIcon::PointingHand);
    h.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *value, label));
    if h.has_focus() || h.hovered() {
        ui.painter().rect_filled(a, 8., t.hover);
    }
    let at = a.right_center() - vec2(21., 0.);
    if h.clicked() {
        *value = !*value;
    }
    let s = if *value {
        t.accent
    } else if h.hovered() {
        t.dim
    } else {
        t.line
    };
    ui.painter().rect_filled(center(at, 34., 19.), 10., s);
    ui.painter().circle_filled(
        at + vec2(if *value { 7.5 } else { -7.5 }, 0.),
        7.,
        ink_on(s),
    );
    left(
        ui.painter(),
        a.left_center() + vec2(4., 0.),
        label,
        FontId::proportional(13.5),
        t.fg,
        a.width() - 45.,
    );
    h.clicked()
}

#[cfg(test)]
mod pixel_tests {
    use super::*;
    #[test]
    fn rgb_and_rgba_match_the_original_texture() {
        let rgb = image::RgbImage::from_raw(2, 1, vec![61, 128, 180, 0, 10, 255]).unwrap();
        let rgba = image::RgbaImage::from_raw(2, 1, vec![61, 128, 180, 10, 0, 10, 255, 0]).unwrap();
        for src in [
            image::DynamicImage::ImageRgb8(rgb),
            image::DynamicImage::ImageRgba8(rgba),
        ] {
            let expected = ColorImage::from_rgba_unmultiplied([2, 1], src.to_rgba8().as_raw());
            assert_eq!(pixels(src).pixels, expected.pixels);
        }
    }
}
