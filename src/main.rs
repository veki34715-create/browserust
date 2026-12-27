#![cfg_attr(windows, windows_subsystem = "windows")]
mod actions;
mod art;
mod home;
#[cfg(test)]
mod interaction;
#[cfg(target_os = "macos")]
mod mac;
mod panels;
mod platform;
mod profile;
mod scenes;
#[cfg(feature = "screenshots")]
mod screenshots;
mod search;
mod smoke;
mod tabs;
mod ui;
use actions::is_command;
use art::*;

use eframe::egui::{self, *};
use profile::*;
use std::{
    path::PathBuf,
    sync::mpsc::*,
    time::{Duration, Instant},
};
use wry::{NewWindowResponse, PageLoadEvent, WebContext, WebView, WebViewBuilder};

#[derive(Default)]
struct Tab {
    id: u64,
    url: String,
    title: String,
    private: bool,
    view: Option<WebView>,
    visible: bool,
    busy: bool,
    can_back: bool,
    can_forward: bool,
    loading_since: Option<Instant>,
    zoom: i32,
    failed: bool,
    pinned: bool,
    muted: bool,
    inactive: Option<Instant>,
}
impl Tab {
    fn refresh_navigation(&mut self) {
        if let Some(v) = &self.view {
            self.can_back = v.can_go_back().unwrap_or(false);
            self.can_forward = v.can_go_forward().unwrap_or(false);
        }
    }
    fn sleep(&mut self) {
        self.view = None;
        self.visible = false;
        self.busy = false;
        self.can_back = false;
        self.can_forward = false;
        self.loading_since = None;
        self.failed = false;
    }
}
enum Event {
    Title(String),
    Page(String, bool),
    Popup(String),
    Download(String),
    Location,
    Command(String, bool),
    Found(bool),
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum ClearTarget {
    History,
    Sites,
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Panel {
    Web,
    Bookmarks,
    History,
    Settings,
    Downloads,
    Menu,
    Tabs,
    Customize,
    Shortcut,
    Reading,
    Info,
    Edit,
    Privacy,
    Clear,
    TabTools,
    Engines,
}
struct Browser {
    tabs: Vec<Tab>,
    active: usize,
    next: u64,
    closed: Vec<String>,
    data: Profile,
    path: Option<PathBuf>,
    context: Option<WebContext>,
    tx: Sender<(u64, Event)>,
    rx: Receiver<(u64, Event)>,
    address: String,
    filter: String,
    panel: Panel,
    art: Art,
    root: PathBuf,
    ext: bool,
    scratch: String,
    name: String,
    index: Option<usize>,
    query: String,
    find: Option<String>,
    focus_find: bool,
    scroll_to: bool,
    suggestion: Option<usize>,
    suggest: bool,
    folder: String,
    fullscreen: bool,
    home_input: String,
    toast: Option<(String, Instant)>,
    menu_tab: usize,
    focus_query: bool,
    focus: bool,
    home_focus: bool,
    engine_picker: bool,
    strip_offset: usize,
    strip_width: i32,

    panel_stack: Vec<Panel>,
    quick_search: bool,
    reveal_until: Option<Instant>,
    home_highlight: Option<usize>,
    confirm_clear: Option<ClearTarget>,
    pending_close: Option<(usize, bool)>,
    #[cfg(feature = "screenshots")]
    capture: screenshots::Capture,
    editing: bool,
    dirty: bool,
    notice: String,
    downloads: Vec<String>,
    unread_download: bool,
    logo: TextureHandle,
    bounds: Option<(u64, i32, i32, u32, u32)>,
    #[cfg(target_os = "macos")]
    menu: Option<mac::AppMenu>,
    smoke: Option<smoke::Smoke>,
}
impl Browser {
    fn new(ctx: &Context, root: PathBuf, smoke: bool) -> Self {
        let file = root.join("profile.json");
        let (mut data, path, notice) =
            match std::fs::read(&file).and_then(|b| Ok(serde_json::from_slice::<Profile>(&b)?)) {
                Ok(v) => (v, Some(file), String::new()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    (Profile::default(), Some(file), String::new())
                }
                Err(_) => (
                    Profile::default(),
                    None,
                    "Profile unreadable. Changes will not be saved.".into(),
                ),
            };
        data.normalize();
        let ext = cfg!(windows) && data.extensions;
        platform::fonts(ctx);
        let art = Art::new(ctx);
        let (tx, rx) = channel();
        let icon = icon();
        let logo = ctx.load_texture(
            "mark",
            ColorImage::from_rgba_unmultiplied([256, 256], &icon.rgba),
            Default::default(),
        );
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let mut b = Self {
            tabs: vec![],
            next: 0,
            active: 0,
            closed: vec![],
            data,
            path,
            context: None,
            tx,
            rx,
            address: String::new(),
            filter: String::new(),
            panel: Panel::Web,
            art,
            root,
            ext,
            scratch: String::new(),
            name: String::new(),
            index: None,
            query: String::new(),
            find: None,
            focus_find: false,
            scroll_to: true,
            suggestion: None,
            suggest: false,
            folder: String::new(),
            fullscreen: false,
            home_input: String::new(),
            toast: None,
            menu_tab: 0,
            focus_query: false,
            focus: false,
            home_focus: false,
            engine_picker: false,
            strip_offset: 0,
            strip_width: 0,
            panel_stack: vec![],
            quick_search: false,
            reveal_until: None,
            home_highlight: None,
            pending_close: None,
            confirm_clear: None,
            #[cfg(feature = "screenshots")]
            capture: Default::default(),
            editing: false,
            dirty: false,
            notice,
            downloads: vec![],
            unread_download: false,
            logo,
            bounds: None,
            #[cfg(target_os = "macos")]
            menu: None,
            smoke: smoke.then(smoke::Smoke::start),
        };
        if smoke {
            b.open(b.smoke.as_ref().unwrap().start_url(), false)
        } else {
            for url in b.data.pins.clone().into_iter().take(50) {
                b.open(url, false);
                b.tabs[b.active].pinned = true;
            }
            if b.data.restore {
                for s in b
                    .data
                    .session
                    .clone()
                    .into_iter()
                    .filter(|s| allowed(s))
                    .take(100)
                {
                    b.open(s, false)
                }
            }
            if !b.tabs.is_empty() {
                b.select(b.data.selected.min(b.tabs.len() - 1));
            }
            for s in std::env::args().skip(1).filter(|s| allowed(s)) {
                b.open(s, false)
            }
            if b.tabs.is_empty() {
                b.open(String::new(), false)
            }
        }
        b
    }
    fn open(&mut self, url: String, private: bool) {
        self.next += 1;
        self.tabs.push(Tab {
            id: self.next,
            url,
            private,
            zoom: self.data.zoom,
            ..Default::default()
        });
        self.select(self.tabs.len() - 1)
    }
    fn select(&mut self, i: usize) {
        if let Some(old) = self.tabs.get_mut(self.active) {
            old.inactive = Some(Instant::now());
            if let Some(v) = &old.view {
                let _ = v.focus_parent();
            }
        }
        self.active = i;
        self.pending_close = None;
        self.quick_search = false;
        self.engine_picker = false;
        self.home_highlight = None;
        self.panel_stack.clear();
        self.home_focus = self.tabs[i].url.is_empty();
        self.tabs[i].inactive = None;
        self.scroll_to = true;
        self.suggest = false;
        self.suggestion = None;
        self.find = None;
        self.home_input.clear();
        self.query.clear();
        self.address = self.tabs[i].url.clone();
        self.focus = false;
        self.editing = false;
        self.panel = Panel::Web;
        self.filter.clear();
        self.dirty = true;
        if self.data.economy {
            self.sleep_others()
        }
    }
    fn sleep_others(&mut self) {
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if i != self.active {
                t.sleep()
            }
        }
    }
    fn close(&mut self, i: usize) {
        let t = self.tabs.remove(i);
        if !t.private && !t.url.is_empty() {
            self.closed.push(t.url);
            if self.closed.len() > 25 {
                self.closed.remove(0);
            }
        }
        if self.tabs.is_empty() {
            self.open(String::new(), false)
        } else if i == self.active {
            self.select(i.min(self.tabs.len() - 1))
        } else {
            if i < self.active {
                self.active -= 1;
            }
            if self.panel == Panel::TabTools {
                self.panel(Panel::Web);
            }
            self.dirty = true;
        }
    }
    fn go(&mut self, raw: &str) {
        self.suggest = false;
        self.suggestion = None;
        self.quick_search = false;
        self.home_highlight = None;
        self.engine_picker = false;
        let Some(url) = resolve(raw, self.data.search) else {
            self.notice = "Enter an HTTP or HTTPS address or a search.".into();
            return;
        };
        self.notice.clear();
        self.home_input.clear();
        self.find = None;
        let t = &mut self.tabs[self.active];
        if let Some(v) = &t.view
            && let Err(e) = v.load_url(&url)
        {
            self.notice = e.to_string();
            return;
        }
        t.busy = true;
        t.loading_since = Some(Instant::now());
        t.url = url.clone();
        t.title.clear();
        t.failed = false;
        self.address = url;
        self.panel = Panel::Web;
        self.editing = false;
        self.focus = false;
        self.dirty = true;
    }
    fn events(&mut self, ctx: &Context) {
        while let Ok((id, event)) = self.rx.try_recv() {
            let Some(i) = self
                .tabs
                .iter()
                .position(|t| t.id == id && t.view.is_some())
            else {
                continue;
            };
            let t = &mut self.tabs[i];
            match event {
                Event::Command(key, shift) => {
                    if i == self.active {
                        self.command(ctx, &key, shift)
                    }
                }
                Event::Found(ok) => {
                    if i == self.active && !ok {
                        self.flash("No match found")
                    }
                }
                Event::Location => {
                    t.refresh_navigation();
                    if let Ok(url) = t.view.as_ref().unwrap().url()
                        && allowed(&url)
                        && t.url != url
                    {
                        t.url = url.clone();
                        if i == self.active && !self.editing {
                            self.address = url
                        }
                        if !t.private {
                            self.dirty = true;
                        }
                    }
                }
                Event::Title(s) => {
                    t.title = s.chars().filter(|c| !c.is_control()).take(120).collect();
                    if !t.private
                        && !t.title.is_empty()
                        && (self.data.history.contains(&t.url)
                            || self.data.bookmarks.contains(&t.url))
                    {
                        self.data.names.insert(t.url.clone(), t.title.clone());
                        self.dirty = true;
                    }
                }
                Event::Page(s, done) => {
                    t.busy = !done;
                    t.loading_since = (!done).then(Instant::now);
                    t.refresh_navigation();
                    if allowed(&s) {
                        t.url = s.clone();
                        if i == self.active && !self.editing {
                            self.address = s.clone()
                        }
                        if !t.private && done {
                            self.data.visit(&s);
                            if !self.data.forget && !t.title.is_empty() {
                                self.data.names.insert(s.clone(), t.title.clone());
                            }
                            self.dirty = true
                        }
                    }
                }
                Event::Popup(s) => {
                    let private = t.private;
                    if i == self.active && allowed(&s) {
                        self.open(s, private)
                    }
                }
                Event::Download(s) => {
                    if !t.private {
                        self.unread_download = self.panel != Panel::Downloads;
                        self.downloads.insert(0, s);
                        self.downloads.truncate(100)
                    }
                }
            }
        }
        self.exercise(ctx);
    }
    fn display(&mut self, frame: &eframe::Frame, ctx: &Context, r: Rect) {
        let scale = ctx.pixels_per_point();
        let x = (r.left() * scale).round() as i32;
        let y = (r.top() * scale).round() as i32;
        let w = (r.width() * scale).round() as u32;
        let h = (r.height() * scale).round() as u32;
        let rect = wry::Rect {
            position: wry::dpi::PhysicalPosition::new(x, y).into(),
            size: wry::dpi::PhysicalSize::new(w, h).into(),
        };
        let show = w > 0 && h > 0;
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if (i != self.active || !show) && t.visible {
                if let Some(v) = &t.view {
                    let _ = v.set_visible(false);
                    platform::low_memory(v, true);
                }
                t.visible = false;
            }
        }
        let t = &mut self.tabs[self.active];
        if !show || t.url.is_empty() || t.failed {
            return;
        }
        if t.view.is_none() {
            self.next += 1;
            t.id = self.next;
            let id = t.id;
            let send = || {
                let tx = self.tx.clone();
                let ctx = ctx.clone();
                move |e| {
                    let _ = tx.send((id, e));
                    ctx.request_repaint()
                }
            };
            let (title, page, popup, download) = (send(), send(), send(), send());
            let controller = send();
            let context = self.context.get_or_insert_with(|| {
                WebContext::new(Some(self.root.join(if self.ext {
                    "web-extensions"
                } else {
                    "web"
                })))
            });
            let builder = WebViewBuilder::new_with_web_context(context)
                .with_incognito(t.private)
                .with_general_autofill_enabled(self.data.autofill && !t.private)
                .with_devtools(true)
                .with_back_forward_navigation_gestures(true)
                .with_bounds(rect)
                .with_url(&t.url)
                .with_navigation_handler(|s| allowed(&s) || s == "about:blank")
                .with_new_window_req_handler(move |s, _| {
                    popup(Event::Popup(s));
                    NewWindowResponse::Deny
                })
                .with_document_title_changed_handler(move |s| title(Event::Title(s)))
                .with_download_completed_handler(move |_, p, ok| {
                    download(Event::Download(if ok {
                        p.map(|v| v.display().to_string())
                            .unwrap_or("Completed".into())
                    } else {
                        "Download failed".into()
                    }))
                })
                .with_on_page_load_handler(move |e, s| {
                    page(Event::Page(s, matches!(e, PageLoadEvent::Finished)))
                });
            let builder = if self.data.deny_permissions {
                builder.with_permission_handler(|_| wry::PermissionResponse::Deny)
            } else {
                builder
            };
            let builder = if self.data.disable_scripts {
                builder.with_javascript_disabled()
            } else {
                builder
            };
            #[cfg(windows)]
            let builder = if self.ext {
                use wry::WebViewBuilderExtWindows;
                let b = builder.with_browser_extensions_enabled(true);
                let path = self.root.join("Extensions");
                if path.is_dir() && !t.private {
                    b.with_extensions_path(path)
                } else {
                    b
                }
            } else {
                builder
            };
            match builder.build_as_child(frame) {
                Ok(v) => {
                    platform::attach(&v, controller);
                    if t.muted {
                        platform::mute(&v, true);
                    }
                    t.visible = true;
                    t.busy = true;
                    t.loading_since = Some(Instant::now());
                    if t.zoom != 100 {
                        let _ = v.zoom(t.zoom as f64 / 100.);
                    }
                    t.view = Some(v);
                }
                Err(e) => {
                    t.failed = true;
                    self.notice = format!("Web engine unavailable: {e}");
                    ctx.request_repaint();
                    return;
                }
            }
        }
        let v = t.view.as_ref().unwrap();
        let key = (t.id, x, y, w, h);
        if self.bounds != Some(key) {
            let _ = v.set_bounds(rect);
            self.bounds = Some(key)
        }
        if !t.visible {
            platform::low_memory(v, false);
            let _ = v.set_visible(true);
            t.visible = true;
        }
    }
    fn save_profile(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.data.pins = self
            .tabs
            .iter()
            .filter(|t| t.pinned && !t.private && !t.url.is_empty())
            .map(|t| t.url.clone())
            .collect();
        self.data.selected = self.tabs[..self.active]
            .iter()
            .filter(|t| !t.private && !t.url.is_empty())
            .count();
        self.data.session = if self.data.restore {
            self.tabs
                .iter()
                .filter(|t| !t.pinned && !t.private && !t.url.is_empty())
                .map(|t| t.url.clone())
                .collect()
        } else {
            vec![]
        };
        if let Some(p) = &self.path
            && let Err(e) = self.data.save(p)
        {
            self.notice = format!("Profile save failed: {e}")
        }
    }
}
impl eframe::App for Browser {
    #[cfg(feature = "screenshots")]
    fn raw_input_hook(&mut self, _: &Context, input: &mut egui::RawInput) {
        if screenshots::enabled() {
            input.focused = true;
            input
                .events
                .retain(|e| matches!(e, egui::Event::Screenshot { .. }));
        }
    }
    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        #[cfg(target_os = "linux")]
        {
            for _ in 0..64 {
                if !gtk::events_pending() {
                    break;
                }
                gtk::main_iteration_do(false);
            }
            if self.tabs.iter().any(|t| t.view.is_some()) {
                ctx.request_repaint_after(Duration::from_millis(32));
            }
        }
        #[cfg(feature = "screenshots")]
        if screenshots::enabled() {
            self.screenshot_step(ctx);
            self.draw(ctx);
            return;
        }
        #[cfg(target_os = "macos")]
        {
            if self.menu.is_none() {
                self.menu = mac::AppMenu::install(ctx)
            }
            while let Some((key, shift)) = self.menu.as_ref().and_then(mac::AppMenu::take) {
                self.command(ctx, key, shift)
            }
        }
        self.events(ctx);
        if self.data.idle_minutes > 0 {
            let limit = Duration::from_secs(self.data.idle_minutes as u64 * 60);
            for t in &mut self.tabs {
                if let Some(last) = t.inactive
                    && t.view.is_some()
                    && !t.pinned
                {
                    if last.elapsed() >= limit {
                        t.sleep()
                    } else {
                        ctx.request_repaint_after(limit.saturating_sub(last.elapsed()))
                    }
                }
            }
        }
        let rect = self.draw(ctx);
        self.display(frame, ctx, rect);
        self.save_profile();
    }
}
fn icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap()
}
fn main() -> eframe::Result {
    #[cfg(target_os = "linux")]
    {
        // GTK child windows require the same X11 backend as the host.
        unsafe {
            std::env::set_var("GDK_BACKEND", "x11");
            std::env::remove_var("WAYLAND_DISPLAY");
        }
        gtk::init().expect("X11 or XWayland required");
        winit::platform::x11::register_xlib_error_hook(Box::new(|_, error| unsafe {
            (*(error as *mut x11_dl::xlib::XErrorEvent)).error_code == 170
        }));
    }
    let smoke = std::env::args().any(|a| a == "--smoke-test");
    #[cfg(feature = "screenshots")]
    let preview = screenshots::enabled();
    #[cfg(not(feature = "screenshots"))]
    let preview = false;
    let tmp = (smoke || preview || std::env::args().any(|a| a == "--temporary-profile"))
        .then(|| tempfile::tempdir().unwrap());
    let root = tmp
        .as_ref()
        .map(|t| t.path().to_owned())
        .unwrap_or_else(|| {
            directories::ProjectDirs::from("io", "Browserust", "Browserust")
                .unwrap()
                .data_local_dir()
                .to_owned()
        });
    std::fs::create_dir_all(root.join("web")).unwrap();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(icon())
            .with_active(!preview && !smoke)
            .with_decorations(!cfg!(windows))
            .with_inner_size([1280., 820.])
            .with_min_inner_size([740., 480.]),
        ..Default::default()
    };
    eframe::run_native(
        "Browserust",
        options,
        Box::new(move |cc| Ok(Box::new(Browser::new(&cc.egui_ctx, root, smoke)))),
    )?;
    if smoke {
        drop(tmp);
        let code = smoke::exit_code();
        if code != 0 {
            std::process::exit(code)
        }
    }
    Ok(())
}
