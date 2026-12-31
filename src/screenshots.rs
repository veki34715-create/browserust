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
    ("groups", 1260., 790.),
    ("address", 1180., 660.),
    ("split", 1360., 790.),
    ("privacy", 1160., 735.),
    ("extensions", 1300., 830.),
    ("manage", 1300., 830.),
    ("review", 1300., 830.),
    ("restore", 1280., 820.),
    ("personal", 1360., 850.),
    ("personal-home", 1360., 850.),
    ("themes", 1280., 850.),
    ("vault", 1280., 820.),
    ("protection", 1280., 820.),
    ("settings", 1350., 860.),
    ("compact-settings", 740., 480.),
    ("migration", 1200., 820.),
    ("advanced", 1210., 800.),
    ("updates", 1180., 750.),
    ("menu", 1210., 755.),
    ("quick", 1200., 760.),
    ("results", 1200., 760.),
    ("engines", 1200., 760.),
    ("tabs", 1100., 760.),
    ("vertical", 1200., 810.),
    ("icons", 1040., 720.),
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
    measuring: bool,
    started: Option<Instant>,
    origin: Option<smoke::Smoke>,
}
pub fn resources() -> bool {
    std::env::args().any(|a| a == "--resource-check")
}
pub fn enabled() -> bool {
    std::env::args().any(|a| a == "--screenshots")
}
impl Browser {
    fn scene_fixture(&mut self, c: &Context, key: &str) {
        self.data.previous.clear();
        self.exit = Default::default();
        self.addons = Default::default();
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
            "personal" | "personal-home" => {
                self.pick_scene(1);
                let layout = &mut self.data.layout;
                layout.caption = "Make time for the things you love.".into();
                layout.alignment = -1;
                layout.radius = 18;
                layout.scale = -15;
                layout.size = 6;
                if key == "personal" {
                    self.panel(Panel::Personal)
                }
            }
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
            "address" | "split" => {
                self.open(
                    "https://doc.rust-lang.org/book/ch01-01-installation.html".into(),
                    false,
                );
                self.tabs[self.active].title =
                    "Installation • The Rust Programming Language".into();
                if key == "split" {
                    self.open("https://github.com/rust-lang/rust".into(), false);
                    self.tabs[self.active].title = "Rust on GitHub".into();
                    self.toggle_split(1);
                } else {
                    self.panel(Panel::Info);
                }
            }
            "groups" => {
                let pages = defaults();
                self.data.groups.push(TabGroup {
                    name: "Research".into(),
                    pages: vec![pages[1].clone(), pages[4].clone()],
                });
                self.data.groups.push(TabGroup {
                    name: "Weekend".into(),
                    pages: vec![pages[0].clone(), pages[3].clone(), pages[2].clone()],
                });
                self.panel(Panel::Groups);
            }
            "privacy" => self.panel(Panel::Privacy),
            "extensions" | "manage" | "review" => {
                self.panel(Panel::Extensions);
                #[cfg(windows)]
                self.chrome.preview();
                if key == "extensions" {
                    self.data.installed = addons::Manager::samples();
                }
                self.addons.manage = key == "manage";
                if key == "review" {
                    self.addons.sample();
                }
            }
            "restore" => self.data.previous = defaults().into_iter().map(|p| p.url).collect(),
            "themes" => self.panel(Panel::Themes),
            "protection" => self.panel(Panel::Protection),
            "vault" => self.panel(Panel::Vault),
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
            "settings" | "compact-settings" | "migration" | "advanced" | "updates" => {
                self.settings = Default::default();
                self.settings.section = match key {
                    "migration" => 1,
                    "advanced" => 14,
                    "updates" => 16,
                    _ => 0,
                };
                self.panel(Panel::Settings);
            }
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
            "tabs" | "vertical" | "icons" | "tab-tools" | "small-rail" | "small-rail-custom" => {
                self.data.rail_collapsed = key == "icons";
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
                if key == "vertical" {
                    let pages = defaults();
                    self.data.groups.push(TabGroup {
                        name: "Research".into(),
                        pages: vec![pages[1].clone(), pages[4].clone()],
                    });
                    self.data.groups.push(TabGroup {
                        name: "Weekend".into(),
                        pages: vec![pages[0].clone(), pages[3].clone()],
                    });
                    self.rail_group = Some("Research".into());
                }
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
        if self.capture.step == 5 && self.art.wall_loading() {
            c.request_repaint_after(Duration::from_millis(10));
            return;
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

// Keep each workload steady for twelve seconds so a separate process can
// sample the app and its engine children without adding a timer to the UI.
impl Browser {
    pub fn resource_step(&mut self, c: &Context) {
        if !self.capture.measuring {
            self.capture.measuring = true;
            self.capture.origin = Some(smoke::Smoke::start());
        }
        let phases = [
            "Start page",
            "One local page",
            "One local page and 20 sleeping tabs",
            "Two loaded pages",
            "One page active and one idle",
            "One active after unloading the idle page",
            "Start page after unloading",
        ];
        let step = self.capture.step;
        if step >= phases.len() {
            c.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if self.capture.started.is_none() {
            if step == 6 && self.tabs.iter().any(|t| t.view.is_some()) {
                c.request_repaint_after(Duration::from_millis(100));
                return;
            }
            if step == 4 && cfg!(windows) && !self.tabs[0].pause.paused() {
                c.request_repaint_after(Duration::from_millis(100));
                return;
            }
            if (1..=3).contains(&step) {
                let t = &self.tabs[self.active];
                if t.busy || t.view.is_none() || t.title != "Browserust Start" {
                    c.request_repaint_after(Duration::from_millis(100));
                    return;
                }
            }
            println!("{}", phases[step]);
            let _ = std::io::Write::flush(&mut std::io::stdout());
            self.capture.started = Some(Instant::now());
        }
        let duration = Duration::from_secs(12);
        let elapsed = self.capture.started.unwrap().elapsed();
        if elapsed < duration {
            c.request_repaint_after(duration - elapsed);
            return;
        }
        let origin = self
            .capture
            .origin
            .as_ref()
            .unwrap()
            .start_url()
            .replace("/start", "/bench");
        match step {
            0 => self.go(&origin),
            1 => {
                for i in 0..20 {
                    self.background(format!("{origin}?inactive={i}"))
                }
            }
            2 => {
                // Isolate live and suspended costs from the default switch policy.
                self.data.retain_background = true;
                self.data.keep_running = true;
                self.open(origin, false);
            }
            3 => {
                self.data.keep_running = false;
            }
            4 => {
                self.data.retain_background = false;
                self.sleep_others()
            }
            5 => {
                self.open(String::new(), false);
            }
            _ => {}
        }
        self.capture.started = None;
        self.capture.step += 1;
        c.request_repaint()
    }
}

pub fn video() -> bool {
    std::env::args()
        .take_while(|a| a != "--")
        .any(|a| a == "--video-check")
}

// Only in test builds with a disposable profile. Use the actual video element
// to distinguish playback from a consent screen, a network error or a stall.
impl Browser {
    pub fn video_step(&mut self, ctx: &Context) {
        let elapsed = self
            .capture
            .started
            .get_or_insert_with(Instant::now)
            .elapsed();
        let due = Duration::from_secs(2 + self.capture.step as u64 * 4);
        if elapsed < due {
            ctx.request_repaint_after(due - elapsed);
            return;
        }
        let extended = std::env::args()
            .take_while(|a| a != "--")
            .any(|a| a == "--extended");
        if self.capture.step >= if extended { 31 } else { 14 } {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if self.capture.step == 0 {
            self.data.standard_page_memory = std::env::args()
                .take_while(|a| a != "--")
                .any(|a| a == "--standard-memory");
        }
        let tab = &mut self.tabs[self.active];
        tab.muted = true;
        if let Some(view) = &tab.view {
            platform::mute(view, true);
            let seconds = elapsed.as_secs();
            let _ = view.evaluate_script_with_callback(r#"(() => {
                // The disposable test profile has no consent cookie. Decline
                // optional cookies only on the test site's consent prompt.
                const consent = location.hostname === 'www.youtube.com' &&
                    document.querySelector('ytd-consent-bump-v2-lightbox, ytd-consent-bump-lightbox, ytd-consent-bump-renderer, tp-yt-paper-dialog [role=dialog], ytd-popup-container tp-yt-paper-dialog[aria-modal=true]');
                const reject = consent && Array.from(consent.querySelectorAll('button')).find(b =>
                    /^(Reject all|Odbij sve|Odbaci sve)$/i.test((b.textContent || b.ariaLabel || '').trim()));
                if (reject && reject.getClientRects().length && !reject.dataset.benchmarkClicked) {
                    reject.dataset.benchmarkClicked = '1';
                    reject.click();
                }
                const v = document.querySelector('video');
                if(v) {
                   v.muted = true;
                   v.loop = true;
                   if (v.paused && v.readyState > 0) v.play().catch(() => {});
                }
                const q = v?.getVideoPlaybackQuality();
                const m = performance.memory;
                return {width:v?.videoWidth, height:v?.videoHeight, time:v?.currentTime,
                    visible:document.visibilityState, rate:v?.playbackRate,
                    frames:q?.totalVideoFrames, dropped:q?.droppedVideoFrames,
                    buffered:v?.buffered.length ? v.buffered.end(v.buffered.length-1) : 0,
                    heap:m && Math.round(m.usedJSHeapSize/1048576), nodes:document.getElementsByTagName('*').length,
                    status:window.ytInitialPlayerResponse?.playabilityStatus?.status, paused:v?.paused};
            })()"#, move |r| {
                let video = serde_json::from_str::<serde_json::Value>(&r).unwrap_or_default();
                println!(r#"{{"second":{seconds},"video":{video}}}"#);
                let _ = std::io::Write::flush(&mut std::io::stdout());
            });
        }
        self.capture.step += 1;
        ctx.request_repaint_after(Duration::from_secs(4));
    }
}
