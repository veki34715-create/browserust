//! Capture only application-rendered mock profiles for offline UI review.
//! This feature isn't included in distributed binaries.
use super::*;

const VIEWS: &[(&str, f32, f32)] = &[
    ("home", 1360., 850.),
    ("aurora", 1280., 820.),
    ("ridge", 1200., 760.),
    ("customize", 1340., 840.),
    ("private", 1200., 760.),
    ("compact", 740., 480.),
    ("compact-custom", 740., 480.),
    ("compact-private", 740., 480.),
    ("plain", 1060., 750.),
    ("library", 1300., 830.),
    ("settings", 1130., 735.),
    ("menu", 1210., 755.),
    ("quick", 1200., 760.),
    ("results", 1200., 760.),
    ("engines", 1200., 760.),
    ("tabs", 1100., 760.),
    ("vertical", 1200., 810.),
    ("short", 900., 480.),
    ("short-results", 760., 500.),
    ("tab-tools", 1200., 800.),
    ("editor", 1150., 720.),
    ("history", 1060., 700.),
    ("downloads", 1140., 790.),
    ("light-panel", 1080., 710.),
    ("clean", 1200., 760.),
    ("small-rail", 870., 525.),
    ("small-rail-custom", 870., 525.),
];
#[derive(Default)]
pub struct Capture {
    index: usize,
    step: usize,
}
pub fn enabled() -> bool {
    std::env::args().any(|a| a == "--screenshots")
}
impl Browser {
    fn scene_fixture(&mut self, c: &Context, key: &str) {
        self.tabs.clear();
        self.active = 0;
        self.data = Profile::default();
        self.data.normalize();
        self.data.disable_motion = true;
        self.closed.clear();
        self.suggest = false;
        self.quick_search = false;
        self.toast = None;
        self.open(String::new(), false);
        self.home_focus = false;
        c.memory_mut(|m| m.stop_text_input());
        let load_library = |b: &mut Self| {
            for link in defaults() {
                b.data.names.insert(link.url.clone(), link.name);
                b.data.bookmarks.push(link.url.clone());
                b.data.visit(&link.url);
            }
        };
        match key {
            "aurora" => {
                self.pick_scene(1);
                self.data.twelve = true;
            }
            "ridge" => {
                self.pick_scene(2);
                self.data.search = 1;
            }
            "customize" | "compact-custom" => self.panel(Panel::Customize),
            "private" | "compact-private" => self.open(String::new(), true),
            "library" => {
                load_library(self);
                self.data.bar = true;
                self.data.light = true;
                self.panel(Panel::Bookmarks);
            }
            "history" => {
                load_library(self);
                self.panel(Panel::History);
            }
            "downloads" => self.panel(Panel::Downloads),
            "settings" => self.panel(Panel::Settings),
            "light-panel" => {
                self.data.light = true;
                self.panel(Panel::Customize)
            }
            "menu" => self.panel(Panel::Menu),
            "plain" => {
                self.data.plain = true;
                self.data.light = true;
            }
            "clean" => {
                self.pick_scene(1);
                self.data.clean_home = true
            }
            "quick" => self.command(c, "K", false),
            "results" | "short-results" => {
                load_library(self);
                self.home_input = "git".into();
                self.home_focus = true;
            }
            "engines" => self.engine_picker = true,
            "tabs" | "vertical" | "tab-tools" | "small-rail" | "small-rail-custom" => {
                self.data.vertical = !matches!(key, "tabs" | "tab-tools");
                for link in defaults()
                    .into_iter()
                    .cycle()
                    .take(if key == "tabs" { 20 } else { 5 })
                {
                    self.open(link.url, false);
                    self.tabs[self.active].title = link.name;
                }
                self.open(String::new(), false);
                if key == "tab-tools" {
                    self.menu_tab = 1;
                    self.panel(Panel::TabTools)
                }
                if key == "small-rail-custom" {
                    self.panel(Panel::Customize)
                }
            }
            "editor" => self.edit_link(Some(1)),
            "short" => {
                self.data.twelve = true;
                self.data.bar = true;
                self.data.shortcuts = Some(defaults().into_iter().cycle().take(8).collect());
            }
            _ => {}
        }
    }
    pub fn screenshot_step(&mut self, c: &Context) {
        let Some(&(name, w, h)) = VIEWS.get(self.capture.index) else {
            c.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        let dir = std::path::Path::new("target/previews");
        if self.capture.step == 0 {
            std::fs::create_dir_all(dir).unwrap();
            self.scene_fixture(c, name);
            c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
        }
        if self.capture.step == 5 {
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        self.capture.step += 1;
        if let Some(img) = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let bytes: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
            image::save_buffer(
                dir.join(format!("{name}.png")),
                &bytes,
                img.width() as u32,
                img.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            self.capture.index += 1;
            self.capture.step = 0;
        }
        c.request_repaint()
    }
}
