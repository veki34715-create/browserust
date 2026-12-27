use super::*;
use std::collections::HashMap;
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
pub struct Art {
    icons: TextureHandle,
    uv: HashMap<&'static str, Rect>,
    pub wall: Option<TextureHandle>,
    pub thumbs: Vec<TextureHandle>,
    pub scene_key: Option<usize>,
}
pub(super) fn texture(c: &Context, bytes: &[u8]) -> Result<TextureHandle, String> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(160 * 1024 * 1024);
    r.limits(limits);
    let mut img = r.decode().map_err(|e| e.to_string())?;
    if img.width() > 2560 || img.height() > 1600 {
        img = img.thumbnail(2560, 1600)
    }
    let color = ColorImage::from_rgba_unmultiplied(
        [img.width() as _, img.height() as _],
        img.to_rgba8().as_raw(),
    );
    Ok(c.load_texture("art", color, TextureOptions::LINEAR))
}
impl Art {
    pub fn new(c: &Context) -> Self {
        let icons = texture(c, include_bytes!("../assets/glyphs.png")).unwrap();
        let rows = icons.size_vec2().y / 64.;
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
        }
    }
    pub fn icon(&self, p: &Painter, name: &str, at: Pos2, size: f32, color: Color32) {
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
        r.on_hover_text(tip)
    }
    pub fn mark(&self, p: &Painter, url: &str, at: Pos2, size: f32, fg: Color32) {
        let h = host(url);
        let domain = h.split('.').rev().nth(1).unwrap_or_default();
        let (key, color) = match domain {
            "youtube" => ("youtube", 0xff1934),
            "google" if h.starts_with("mail.") => ("gmail", 0xff5448),
            "google" => ("google", 0x4285f4),
            "reddit" => ("reddit", 0xff5019),
            "spotify" => ("spotify", 0x1ed760),
            "github" => ("github", 0),
            "wikipedia" => ("wikipedia", 0),
            "x" => ("brand-x", 0),
            "duckduckgo" => ("duckduckgo", 0xff733e),
            "brave" => ("brave", 0xff7034),
            "cloudflare" => ("cloudflare", 0xf89827),
            "facebook" => ("facebook", 0x378dff),
            "twitch" => ("twitch", 0xac73ff),
            "discord" => ("discord", 0x7881ff),
            "instagram" => ("instagram", 0xef5183),
            "netflix" => ("netflix", 0xe50914),
            _ => ("globe", 0),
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
pub const ACCENTS: [u32; 5] = [0xff9868, 0x93afff, 0x7adac0, 0xc0a1ff, 0xff91b7];
#[derive(Clone, Copy)]
pub struct Theme {
    pub top: Color32,
    pub bar: Color32,
    pub field: Color32,
    pub fg: Color32,
    pub dim: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub hover: Color32,
}
impl Browser {
    pub fn theme(&self) -> Theme {
        let light = self.data.light;
        let tint = |d, l| rgb(if light { l } else { d });
        Theme {
            top: tint(0x11151c, 0xe3e8ef),
            bar: tint(0x212732, 0xffffff),
            field: tint(0x121720, 0xf1f4f8),
            fg: tint(0xf1f2f6, 0x1b1f26),
            dim: tint(0xb6c1d3, 0x56637a),
            line: tint(0x363e4b, 0xdce3ec),
            accent: rgb(ACCENTS[self.data.accent % ACCENTS.len()]),
            hover: tint(0x303946, 0xe6ecf5),
        }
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
        if *value { rgb(0x141923) } else { WHITE },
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
