//! A banded egui painter for opaque Win32 windows. No retained framebuffer.
//! GDI copies only changed bands. All web content stays in WebView2.
use egui::{
    ColorImage, TextureId, TexturesDelta,
    epaint::{ClippedPrimitive, ImageData, Primitive, Vertex},
};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};
use windows_sys::Win32::Graphics::Gdi::*;
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

const BAND: usize = 64;
#[derive(Default)]
pub struct Painter {
    textures: HashMap<TextureId, Arc<ColorImage>>,
    pixels: Vec<u32>,
    stamps: Vec<u64>,
}
fn packed(c: egui::Color32) -> u32 {
    u32::from_be_bytes([c.a(), c.r(), c.g(), c.b()])
}
const RB: u32 = 0xff00ff;
#[inline]
fn lerp(a: u32, b: u32, k: u32) -> u32 {
    let l = 256 - k;
    let rb = (((a & RB) * l + (b & RB) * k) >> 8) & RB;
    let ag = (((a >> 8) & RB) * l + ((b >> 8) & RB) * k) & 0xff00ff00;
    ag | rb
}
#[inline]
fn over(dst: &mut u32, src: u32) {
    let a = src >> 24;
    if a == 255 {
        *dst = src;
        return;
    }
    let k = 256 - a - (a >> 7);
    *dst =
        src.wrapping_add(((((*dst & RB) * k) >> 8) & RB) | ((((*dst & 0xff00) * k) >> 8) & 0xff00));
}
#[inline]
fn tint(pixel: u32, col: u32) -> u32 {
    if col == u32::MAX {
        return pixel;
    }
    let mul = |s: u32| ((((pixel >> s) & 255) * (((col >> s) & 255) + 1)) >> 8) << s;
    mul(0) | mul(8) | mul(16) | mul(24)
}
#[inline]
fn axis(n: f32, limit: usize) -> (usize, usize, u32) {
    let v = (n - 0.5).clamp(0., (limit - 1) as f32);
    let i = v as usize;
    (i, (i + 1).min(limit - 1), ((v - i as f32) * 256.) as u32)
}
#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    uv: [f32; 2],
    col: [f32; 4],
}
impl Point {
    fn new(v: Vertex, scale: f32, tex: &ColorImage) -> Self {
        Self {
            x: v.pos.x * scale,
            y: v.pos.y * scale,
            uv: [v.uv.x * tex.width() as f32, v.uv.y * tex.height() as f32],
            col: v.color.to_array().map(f32::from),
        }
    }
    fn edge(&self, b: &Self, y: f32) -> f32 {
        self.x + (b.x - self.x) * ((y - self.y) / (b.y - self.y))
    }
}
fn start(x: f32) -> usize {
    (x - 0.5).ceil() as usize
}

struct Strip<'a> {
    buf: &'a mut [u32],
    width: usize,
    base: usize,
}
impl Strip<'_> {
    fn triangle(&mut self, mut tri: [Point; 3], tex: &ColorImage, clip: [usize; 4]) {
        tri.sort_unstable_by(|a, b| a.y.total_cmp(&b.y));
        let [a, b, d] = tri;
        let det = (b.x - a.x) * (d.y - a.y) - (d.x - a.x) * (b.y - a.y);
        if det.abs() < 1e-6 {
            return;
        }
        let dx =
            |aa: f32, bb: f32, dd: f32| ((bb - aa) * (d.y - a.y) - (dd - aa) * (b.y - a.y)) / det;
        let dy =
            |aa: f32, bb: f32, dd: f32| ((dd - aa) * (b.x - a.x) - (bb - aa) * (d.x - a.x)) / det;
        let flat = a.col == b.col && a.col == d.col;
        let solid = a.uv == [0., 0.] && b.uv == a.uv && d.uv == a.uv;
        let color = |arr: [f32; 4]| {
            let [r, g, b, a] = arr.map(|v| v.round() as u8);
            u32::from_be_bytes([a, r, g, b])
        };
        let fixed = color(a.col);
        let du = dx(a.uv[0], b.uv[0], d.uv[0]);

        let dc: [f32; 4] = std::array::from_fn(|i| dx(a.col[i], b.col[i], d.col[i]));
        let begin = start(a.y).max(clip[1]).max(self.base);
        let end = start(d.y).min(clip[3]).min(self.base + BAND);
        for row in begin..end {
            let y = row as f32 + 0.5;
            let l = a.edge(&d, y);
            let r = if y < b.y {
                a.edge(&b, y)
            } else {
                b.edge(&d, y)
            };
            let x0 = start(l.min(r)).max(clip[0]);
            let x1 = start(l.max(r)).min(clip[2]);
            if x1 <= x0 {
                continue;
            }
            let offset = (row - self.base) * self.width;
            let span = &mut self.buf[offset + x0..offset + x1];
            let value = |aa: f32, bb: f32, dd: f32| {
                aa + dx(aa, bb, dd) * (x0 as f32 + 0.5 - a.x) + dy(aa, bb, dd) * (y - a.y)
            };
            let mut col = if flat {
                a.col
            } else {
                std::array::from_fn(|i| value(a.col[i], b.col[i], d.col[i]))
            };
            let base = if flat { fixed } else { color(col) };
            if solid {
                if flat || dc == [0.; 4] {
                    if base >> 24 == 255 {
                        span.fill(base)
                    } else {
                        for dst in span {
                            over(dst, base)
                        }
                    }
                } else {
                    for dst in span {
                        over(dst, color(col));
                        for i in 0..4 {
                            col[i] += dc[i]
                        }
                    }
                }
            } else {
                // The UI's image and glyph quads have axis-aligned UVs and a constant tint.
                let mut u = value(a.uv[0], b.uv[0], d.uv[0]);
                let v = value(a.uv[1], b.uv[1], d.uv[1]);
                let (top, bottom, k) = axis(v, tex.height());
                let upper = tex.pixels.chunks_exact(tex.width()).nth(top).unwrap();
                let lower = tex.pixels.chunks_exact(tex.width()).nth(bottom).unwrap();
                for dst in span {
                    let (x, x2, j) = axis(u, tex.width());
                    let up = lerp(packed(upper[x]), packed(upper[x2]), j);
                    let down = lerp(packed(lower[x]), packed(lower[x2]), j);
                    over(dst, tint(lerp(up, down, k), base));
                    u += du;
                }
            }
        }
    }
}

impl Painter {
    pub fn invalidate(&mut self) {
        self.stamps.clear()
    }
    fn update(&mut self, id: TextureId, delta: egui::epaint::ImageDelta) {
        let ImageData::Color(img) = delta.image;
        if let Some([x, y]) = delta.pos {
            if let Some(old) = self.textures.get_mut(&id) {
                let full = Arc::make_mut(old);
                let width = full.width();
                for (row, src) in img.pixels.chunks_exact(img.width()).enumerate() {
                    let at = (row + y) * width + x;
                    full.pixels[at..at + src.len()].copy_from_slice(src);
                }
            }
        } else {
            self.textures.insert(id, img);
        }
    }
    pub fn paint(
        &mut self,
        w: &Window,
        delta: TexturesDelta,
        shapes: Vec<ClippedPrimitive>,
        scale: f32,
        capture: bool,
    ) -> Option<ColorImage> {
        if !delta.set.is_empty() || capture {
            self.invalidate()
        }
        for (id, img) in delta.set {
            self.update(id, img)
        }
        let size = w.inner_size();
        let (width, height) = (size.width as usize, size.height as usize);
        let mut shot = capture.then(|| ColorImage::filled([width, height], egui::Color32::BLACK));
        if width > 0
            && height > 0
            && let Ok(handle) = w.window_handle()
            && let RawWindowHandle::Win32(hwnd) = handle.as_raw()
        {
            let hwnd = hwnd.hwnd.get() as _;
            // GetDC is paired with ReleaseDC on the event-loop thread. The window
            // lives across the calls and every DIB is backed by width * rows u32s.
            let dc = unsafe { GetDC(hwnd) };
            if !dc.is_null() {
                self.render(dc, width, height, shapes, scale, shot.as_mut());
                unsafe {
                    ReleaseDC(hwnd, dc);
                }
            }
        }
        for id in delta.free {
            self.textures.remove(&id);
        }
        shot
    }
    fn render(
        &mut self,
        dc: HDC,
        width: usize,
        height: usize,
        shapes: Vec<ClippedPrimitive>,
        scale: f32,
        mut shot: Option<&mut ColorImage>,
    ) {
        let n = height.div_ceil(BAND);
        let full = self.stamps.len() != n;
        self.stamps.resize(n, 0);
        self.pixels.resize(width * BAND, 0);
        let mut hashes = vec![DefaultHasher::new(); n];
        let mut batches = Vec::with_capacity(
            shapes
                .iter()
                .map(|s| match &s.primitive {
                    Primitive::Mesh(m) => m.indices.len() / 3,
                    _ => 0,
                })
                .sum(),
        );
        for shape in &shapes {
            let Primitive::Mesh(m) = &shape.primitive else {
                continue;
            };
            let Some(tex) = self.textures.get(&m.texture_id) else {
                continue;
            };
            let r = shape.clip_rect * scale;
            let clip = [
                start(r.min.x),
                start(r.min.y),
                start(r.max.x).min(width),
                start(r.max.y).min(height),
            ];
            if clip[0] >= clip[2] || clip[1] >= clip[3] {
                continue;
            }
            for indices in m.indices.as_chunks::<3>().0 {
                let vs = [indices[0], indices[1], indices[2]].map(|i| m.vertices[i as usize]);
                let top = start(vs[0].pos.y.min(vs[1].pos.y).min(vs[2].pos.y) * scale).max(clip[1]);
                let end = start(vs[0].pos.y.max(vs[1].pos.y).max(vs[2].pos.y) * scale).min(clip[3]);
                if end <= top {
                    continue;
                }
                let bands = top / BAND..end.div_ceil(BAND);
                for h in &mut hashes[bands.clone()] {
                    m.texture_id.hash(h);
                    clip.hash(h);
                    for v in vs {
                        v.pos.x.to_bits().hash(h);
                        v.pos.y.to_bits().hash(h);
                        v.uv.x.to_bits().hash(h);
                        v.uv.y.to_bits().hash(h);
                        v.color.hash(h)
                    }
                }
                batches.push((bands, vs, tex, clip));
            }
        }
        for (i, h) in hashes.iter().enumerate() {
            let stamp = h.finish();
            if !full && self.stamps[i] == stamp {
                continue;
            }
            let base = i * BAND;
            let rows = BAND.min(height - base);
            let buf = &mut self.pixels[..rows * width];
            buf.fill(0x121418);
            let mut strip = Strip { buf, width, base };
            for (bands, vs, tex, clip) in &batches {
                if bands.contains(&i) {
                    strip.triangle(vs.map(|v| Point::new(v, scale, tex)), tex, *clip)
                }
            }
            if let Some(out) = shot.as_deref_mut() {
                for (dst, s) in out.pixels[base * width..].iter_mut().zip(buf.iter()) {
                    let [_, r, g, b] = s.to_be_bytes();
                    *dst = egui::Color32::from_rgb(r, g, b);
                }
            }
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width as i32;
            info.bmiHeader.biHeight = -(rows as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let result = unsafe {
                StretchDIBits(
                    dc,
                    0,
                    base as i32,
                    width as i32,
                    rows as i32,
                    0,
                    0,
                    width as i32,
                    rows as i32,
                    buf.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                )
            };
            if result > 0 {
                self.stamps[i] = stamp
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, pos2};

    #[test]
    fn strip_clips_and_blends_shared_edges_once() {
        let mut pixels = [0u32; 16];
        let mut s = Strip {
            buf: &mut pixels,
            width: 4,
            base: 64,
        };
        let tex = ColorImage::filled([1, 1], Color32::WHITE);
        let point = |x, y| {
            Point::new(
                Vertex {
                    pos: pos2(x, y),
                    uv: pos2(0., 0.),
                    color: Color32::from_rgba_premultiplied(128, 0, 0, 128),
                },
                1.,
                &tex,
            )
        };
        let [a, b, c, d] = [
            point(0., 63.),
            point(4., 63.),
            point(4., 67.),
            point(0., 67.),
        ];
        for triangle in [[a, b, c], [a, c, d]] {
            s.triangle(triangle, &tex, [1, 64, 3, 68])
        }
        for (i, p) in pixels.iter().enumerate() {
            let expected = if (1..3).contains(&(i % 4)) && i / 4 < 3 {
                128
            } else {
                0
            };
            assert_eq!(p >> 16 & 255, expected);
        }
    }
    #[test]
    fn saturated_texture_samples_and_tints_do_not_bleed() {
        assert_eq!(lerp(0xff00ff00, 0xffff00ff, 128), 0xff7f7f7f);
        assert_eq!(tint(0xffffffff, 0xff8844ff), 0xff8844ff);
        assert_eq!(axis(-1., 1), (0, 0, 0));
    }
}
