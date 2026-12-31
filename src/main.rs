#![cfg_attr(windows, windows_subsystem = "windows")]
mod actions;
mod addons;
#[cfg(windows)]
const WEB_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI --disable-breakpad --disable-sync --no-first-run --disable-domain-reliability";
mod art;
mod blocker;
#[cfg(windows)]
mod chrome;
mod downloads;
mod groups;
mod home;
#[cfg(test)]
mod interaction;
#[cfg(target_os = "macos")]
mod mac;
mod memory;
mod migrate;
mod panels;
mod personal;
mod platform;
mod profile;
mod protection;
mod scenes;
#[cfg(feature = "screenshots")]
mod screenshots;
mod search;
mod session;
mod settings;
mod smoke;
mod split;
mod system;
mod tabs;
mod themes;
mod ui;
mod updates;
mod vault;
use actions::is_command;
use art::*;

use egui::*;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod raster;
#[cfg(windows)]
type HostFrame = winit::window::Window;
#[cfg(not(windows))]
type HostFrame = eframe::Frame;
use profile::*;
use std::{
    path::PathBuf,
    sync::mpsc::*,
    time::{Duration, Instant},
};
use wry::{NewWindowResponse, PageLoadEvent, WebContext, WebView, WebViewBuilder};

#[derive(Default)]
struct Tab {
    settings: bool,
    id: u64,
    generation: u64,
    revision: u64,
    bounds: Option<(i32, i32, u32, u32)>,
    url: String,
    title: String,
    private: bool,
    transfers: usize,
    view: Option<WebView>,
    #[cfg(windows)]
    early_filter: Option<String>,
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
    pause: memory::Pause,
}
impl Tab {
    fn refresh_navigation(&mut self) {
        if let Some(v) = &self.view {
            self.can_back = v.can_go_back().unwrap_or(false);
            self.can_forward = v.can_go_forward().unwrap_or(false);
        }
    }
    fn sleep(&mut self) {
        self.pause = Default::default();
        self.view = None;
        self.bounds = None;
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
    #[cfg(windows)]
    ExtensionPage(String),
    Download(downloads::Update),
    Location,
    #[cfg(not(target_os = "macos"))]
    Focused,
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
    Groups,
    History,
    Settings,
    Downloads,
    Menu,
    Tabs,
    Customize,
    Personal,
    Shortcut,
    Reading,
    Info,
    Edit,
    Privacy,
    Protection,
    Themes,
    Vault,
    Clear,
    TabTools,
    Engines,
    Extensions,
}
struct Browser {
    settings: settings::Page,
    migration: migrate::Migration,
    updates: updates::Updates,
    style_key: Option<(art::Theme, bool, bool)>,
    photos: personal::Photos,
    release_art: Option<Instant>,
    exit: session::Exit,
    incoming: Option<system::Incoming>,
    addons: addons::Manager,
    blocker: blocker::Blocker,
    rules_input: String,
    designer: themes::Designer,
    vault: vault::Vault,
    rail_group: Option<String>,
    tabs: Vec<Tab>,
    groups: groups::GroupsUi,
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
    #[cfg(windows)]
    chrome: chrome::Manager,
    scratch: String,
    name: String,
    index: Option<usize>,
    query: String,
    find: Option<String>,
    focus_find: bool,
    scroll_to: bool,
    suggestion: Option<usize>,
    matches: Option<search::CachedResults>,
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
    save_after: Option<Instant>,
    writing: Option<std::thread::JoinHandle<std::io::Result<()>>>,
    focus_page: bool,
    window_title: String,
    #[cfg(target_os = "linux")]
    gtk_idle: u8,
    notice: String,
    download_folder: Option<PathBuf>,
    session_root: PathBuf,
    fresh: bool,
    next_fresh: bool,
    active_downloads: Vec<downloads::Transfer>,
    #[cfg(windows)]
    download_queue: downloads::Queue,
    #[cfg(windows)]
    watchers: Vec<downloads::Watch>,
    download_sizes: std::collections::HashMap<String, downloads::FileStamp>,
    downloads: Vec<String>,
    unread_download: bool,
    logo: TextureHandle,
    pair: Option<split::Pair>,
    second_view: Option<(u64, Rect)>,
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
        #[cfg(windows)]
        if smoke && std::env::var_os("BROWSERUST_TEST_UBOL").is_some() {
            data.extensions = true;
        }
        let ext = cfg!(windows) && !data.disable_chrome && (!smoke || data.extensions);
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
        let download_folder = if smoke {
            Some(root.join("Downloads"))
        } else {
            data.prefs
                .folder
                .clone()
                .filter(|p| p.is_dir())
                .or_else(downloads::folder)
        };
        let mut b = Self {
            settings: Default::default(),
            migration: Default::default(),
            updates: Default::default(),
            download_folder,
            session_root: root.clone(),
            fresh: false,
            next_fresh: false,
            style_key: None,
            photos: Default::default(),
            release_art: None,
            exit: Default::default(),
            incoming: None,
            addons: addons::Manager::load(&root, &data, smoke),
            blocker: blocker::Blocker::new(&data.protection, &root, ctx, smoke),
            rules_input: String::new(),
            designer: Default::default(),
            vault: Default::default(),
            rail_group: None,
            tabs: vec![],
            groups: Default::default(),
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
            #[cfg(windows)]
            chrome: Default::default(),
            scratch: String::new(),
            name: String::new(),
            index: None,
            query: String::new(),
            find: None,
            focus_find: false,
            scroll_to: true,
            suggestion: None,
            matches: None,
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
            save_after: None,
            writing: None,
            focus_page: false,
            window_title: String::new(),
            #[cfg(target_os = "linux")]
            gtk_idle: 0,
            notice,
            active_downloads: vec![],
            #[cfg(windows)]
            download_queue: Default::default(),
            #[cfg(windows)]
            watchers: vec![],
            download_sizes: Default::default(),
            downloads: vec![],
            unread_download: false,
            logo,
            pair: None,
            second_view: None,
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
            if b.data.prefs.startup == 1 && !b.data.previous.is_empty() {
                b.restore_previous();
            } else if b.data.prefs.startup == 2 {
                b.data.previous.clear();
                b.open(String::new(), false);
            } else if b.data.prefs.startup == 3 {
                b.data.previous.clear();
                for url in b.data.prefs.pages.clone() {
                    b.open(url, false)
                }
            } else if b.data.restore {
                for s in std::mem::take(&mut b.data.session)
                    .into_iter()
                    .filter(|s| allowed(s))
                {
                    b.open(s, false)
                }
            }
            if !b.tabs.is_empty() && b.data.prefs.startup == 0 {
                b.select(b.data.selected.min(b.tabs.len() - 1));
            }
            for s in system::arguments() {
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
        if self.pair.is_some_and(|p| !p.contains(self.tabs[i].id)) {
            self.exit_split()
        }
        if let Some(old) = self.tabs.get_mut(self.active) {
            old.inactive = self.pair.is_none().then(Instant::now);
            if let Some(v) = &old.view {
                let _ = v.focus_parent();
            }
        }
        self.active = i;
        self.matches = None;
        self.pending_close = None;
        self.quick_search = false;
        self.engine_picker = false;
        self.home_highlight = None;
        self.panel_stack.clear();
        self.home_focus = self.tabs[i].url.is_empty();
        self.focus_page = !self.home_focus;
        let target = &mut self.tabs[i];
        target.inactive = None;
        // Start waking the selected engine before laying out the toolbar.
        if let Some(view) = &target.view {
            target.pause.resume(view);
        }
        self.scroll_to = true;
        self.suggest = false;
        self.suggestion = None;
        self.find = None;
        self.home_input.clear();
        self.query.clear();
        self.address = self.tabs[i].url.clone();
        self.focus = false;
        self.editing = false;
        self.panel = if self.tabs[i].settings {
            self.home_focus = false;
            Panel::Settings
        } else {
            Panel::Web
        };
        self.filter.clear();
        self.dirty = true;
        if self.data.economy {
            self.sleep_others()
        }
    }
    fn sleep_others(&mut self) {
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if i != self.active && t.transfers == 0 && !self.pair.is_some_and(|p| p.contains(t.id))
            {
                t.sleep()
            }
        }
    }
    fn close(&mut self, i: usize) {
        let mut next = None;
        if self.pair.is_some_and(|p| p.contains(self.tabs[i].id)) {
            if i == self.active {
                next = self.partner().map(|j| if j > i { j - 1 } else { j });
            }
            self.pair = None;
            self.second_view = None;
        }
        let t = self.tabs.remove(i);
        if !t.private && !t.url.is_empty() {
            self.closed.push(t.url);
            while self.closed.len() > self.data.prefs.closed {
                self.closed.remove(0);
            }
        }
        if self.tabs.is_empty() {
            self.open(String::new(), false)
        } else if i == self.active {
            self.select(next.unwrap_or_else(|| i.min(self.tabs.len() - 1)))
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
        if raw
            .trim()
            .trim_end_matches('/')
            .eq_ignore_ascii_case("browserust://settings")
        {
            self.panel(Panel::Settings);
            return;
        }
        let Some(mut url) = resolve(raw, self.data.search) else {
            self.notice = "Enter an HTTP or HTTPS address or a search.".into();
            return;
        };
        if !allowed(raw.trim()) {
            self.data.prefs.localize(&mut url, self.data.search);
        }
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
        if t.settings {
            t.settings = false;
            self.panel = Panel::Web;
            self.panel_stack.clear();
        }
        t.busy = true;
        t.loading_since = Some(Instant::now());
        t.url = url.clone();
        t.title.clear();
        t.failed = false;
        self.address = url;
        self.focus_page = true;
        self.panel_stack.clear();
        self.panel = Panel::Web;
        self.editing = false;
        self.focus = false;
        self.dirty = true;
    }
    fn remember_download(&mut self, file: String) {
        self.unread_download = self.panel != Panel::Downloads;
        if let Some(meta) = downloads::FileStamp::read(std::path::Path::new(&file)) {
            self.download_sizes.insert(file.clone(), meta);
        }
        self.downloads.retain(|p| p != &file);
        self.downloads.insert(0, file);
        if let Some(old) = self.downloads.get(100) {
            self.download_sizes.remove(old);
        }
        self.downloads.truncate(100);
    }
    fn events(&mut self, ctx: &Context) {
        while let Ok((id, event)) = self.rx.try_recv() {
            if let Event::Download(update) = event {
                self.download_event(id, update);
                continue;
            }
            let Some(i) = self
                .tabs
                .iter()
                .position(|t| t.generation == id && t.view.is_some())
            else {
                continue;
            };
            self.matches = None;
            let t = &mut self.tabs[i];
            match event {
                #[cfg(not(target_os = "macos"))]
                Event::Focused => {
                    if i == self.active && t.visible && !self.focus && self.editing {
                        ctx.memory_mut(|m| m.surrender_focus(Id::new("address")));
                        self.dismiss_search();
                    }
                    if self.tabs[i].visible && self.second_view.is_some() && self.smoke.is_none() {
                        self.activate_pane(i);
                    }
                }
                Event::Command(key, shift) => {
                    if i != self.active && t.visible {
                        self.activate_pane(i);
                    }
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
                    t.title = s
                        .chars()
                        .filter(|c| {
                            !c.is_control()
                                && !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                        })
                        .take(120)
                        .collect();
                    if !t.private
                        && !t.title.is_empty()
                        && self.data.names.get(&t.url) != Some(&t.title)
                        && (self.data.history.contains(&t.url)
                            || self.data.bookmarks.contains(&t.url))
                    {
                        self.data.names.insert(t.url.clone(), t.title.clone());
                        self.dirty = true;
                    }
                }
                Event::Page(s, done) => {
                    t.busy = !done;
                    #[cfg(windows)]
                    t.pause.loading(done);
                    if !done {
                        t.pause.cancel_check();
                    }
                    t.loading_since = (!done).then(Instant::now);
                    t.refresh_navigation();
                    if allowed(&s) {
                        t.url = s.clone();
                        if i == self.active && !self.editing {
                            self.address = s.clone()
                        }
                        if !self.data.disable_scripts
                            && self.data.protection.enabled_for(&s)
                            && let Some(view) = &t.view
                        {
                            blocker::cosmetic(view, &s, true, done);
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
                #[cfg(windows)]
                Event::ExtensionPage(extension) => {
                    if i == self.active
                        && !t.private
                        && t.visible
                        && self.ext
                        && !self.data.disable_chrome
                        && self.panel != Panel::Vault
                        && !self.exit.asking
                    {
                        if self.panel != Panel::Extensions {
                            self.panel(Panel::Extensions);
                        }
                        self.addons.manage = false;
                        self.chrome.request_page(id, extension);
                        ctx.request_repaint();
                    }
                }
                Event::Popup(s) => {
                    let private = t.private;
                    if i == self.active
                        && self.panel != Panel::Vault
                        && allowed(&s)
                        && !self.data.prefs.deny_popups
                        && !self.data.protection.blocks_popup(&t.url, &s)
                    {
                        if self.panel == Panel::Extensions {
                            self.background(s)
                        } else {
                            self.open(s, private)
                        }
                    }
                }
                Event::Download(..) => unreachable!(),
            }
        }
        self.exercise(ctx);
    }
    fn display(&mut self, frame: &HostFrame, ctx: &Context, r: Rect) {
        let show = r.is_positive();
        let other = self.partner().and_then(|i| {
            self.second_view
                .filter(|(id, _)| *id == self.tabs[i].id)
                .map(|(_, rect)| (i, rect))
        });
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if (!show || (i != self.active && other.is_none_or(|(j, _)| i != j))) && t.visible {
                if let Some(v) = &t.view {
                    let _ = v.set_visible(false);
                }
                t.visible = false;
            }
        }
        let active = &self.tabs[self.active];
        let caption = if active.private {
            "Private tab".to_owned()
        } else {
            title(active)
        };
        if self.window_title != caption {
            ctx.send_viewport_cmd(ViewportCommand::Title(format!("{caption} — Browserust")));
            self.window_title = caption;
        }
        if !show {
            return;
        }
        if let Some((i, area)) = other {
            self.display_at(frame, ctx, i, area)
        }
        self.display_at(frame, ctx, self.active, r);
    }
    fn display_at(&mut self, frame: &HostFrame, ctx: &Context, index: usize, r: Rect) {
        let scale = ctx.pixels_per_point();
        let x = (r.left() * scale).round() as i32;
        let y = (r.top() * scale).round() as i32;
        let w = (r.width() * scale).round() as u32;
        let h = (r.height() * scale).round() as u32;
        let rect = wry::Rect {
            position: wry::dpi::PhysicalPosition::new(x, y).into(),
            size: wry::dpi::PhysicalSize::new(w, h).into(),
        };
        // Borrow a live regular environment only at webview creation. Holding
        // one permanently would keep the browser process alive on a blank tab.
        #[cfg(windows)]
        let reuse = if self.tabs[index].view.is_none() && !self.tabs[index].private {
            use wry::WebViewExtWindows;
            self.tabs
                .iter()
                .filter(|t| !t.private && !t.failed)
                .find_map(|t| t.view.as_ref().map(|v| v.environment()))
        } else {
            None
        };
        let t = &mut self.tabs[index];
        if w == 0 || h == 0 || t.url.is_empty() || t.failed {
            return;
        }
        if t.view.is_none() {
            if !self.blocker.ready() {
                return;
            }
            self.next += 1;
            t.generation = self.next;
            t.revision = self.addons.revision;
            let id = t.generation;
            let send = || {
                let tx = self.tx.clone();
                let ctx = ctx.clone();
                move |e| {
                    let _ = tx.send((id, e));
                    ctx.request_repaint()
                }
            };
            let (title, page, popup, download) = (send(), send(), send(), send());
            #[cfg(windows)]
            let menu = send();
            let controller = send();
            let download = std::rc::Rc::new(download);
            let automatic = self.smoke.is_some() || self.data.prefs.auto_download;
            let private = t.private;
            let destination = self.download_folder.clone();
            let context = self.context.get_or_insert_with(|| {
                WebContext::new(Some(self.root.join(self.data.web_folder())))
            });
            let builder = WebViewBuilder::new_with_web_context(context)
                .with_incognito(t.private)
                .with_general_autofill_enabled(self.data.autofill && !t.private)
                .with_devtools(self.data.prefs.devtools)
                .with_autoplay(self.data.prefs.autoplay)
                .with_focused(
                    index == self.active && self.smoke.is_none() && ctx.input(|i| i.focused),
                )
                .with_back_forward_navigation_gestures(self.data.prefs.gestures)
                .with_bounds(rect)
                .with_navigation_handler(|s| allowed(&s) || s == "about:blank")
                .with_new_window_req_handler(move |s, _| {
                    popup(Event::Popup(s));
                    NewWindowResponse::Deny
                })
                .with_document_title_changed_handler(move |s| title(Event::Title(s)))
                .with_on_page_load_handler(move |e, s| {
                    page(Event::Page(s, matches!(e, PageLoadEvent::Finished)))
                });
            #[cfg(target_os = "macos")]
            let builder = downloads::configure(builder, destination, automatic, private, download);
            let builder = if !t.private && !self.data.disable_scripts {
                self.addons.attach(builder)
            } else {
                builder
            };
            let builder = if self.data.prefs.large_text && !self.data.disable_scripts {
                builder.with_initialization_script("document.addEventListener('DOMContentLoaded',()=>{const s=document.createElement('style');s.textContent='body,p,li,article,button,input,textarea{font-size:max(20px,1rem)!important}';document.head?.appendChild(s)},{once:true})")
            } else {
                builder
            };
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
            #[cfg(target_os = "macos")]
            let builder = builder.with_background_throttling(if self.data.keep_running {
                wry::BackgroundThrottlingPolicy::Throttle
            } else {
                wry::BackgroundThrottlingPolicy::Suspend
            });
            #[cfg(windows)]
            let builder = {
                use wry::WebViewBuilderExtWindows;
                let builder = if let Some(env) = reuse {
                    builder.with_environment(env)
                } else {
                    builder
                };
                // Keep system phishing protection available and request no background reporting.
                builder.with_additional_browser_args(WEB_ARGS)
            };
            #[cfg(windows)]
            let builder = if self.ext {
                use wry::WebViewBuilderExtWindows;
                let b = builder.with_browser_extensions_enabled(true);
                let path = self.root.join("Extensions");
                if self.data.developer_folders.unwrap_or(self.data.extensions)
                    && path.is_dir()
                    && !t.private
                {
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
                    #[cfg(windows)]
                    if self.ext && !private && !self.data.disable_chrome {
                        let check = self.smoke.is_some()
                            && std::env::var_os("BROWSERUST_TEST_EXTENSION_UI").is_some();
                        if self.chrome.attach_menu(&v, menu, check).is_err() {
                            self.notice =
                                "Extension shortcuts unavailable. Use the Extensions panel.".into();
                        }
                        ctx.request_repaint();
                    }
                    #[cfg(target_os = "linux")]
                    downloads::attach(&v, destination, automatic, private, download);
                    #[cfg(windows)]
                    if let Err(message) = downloads::attach(
                        &v,
                        destination,
                        automatic,
                        private,
                        download,
                        self.download_queue.clone(),
                        ctx.clone(),
                    ) {
                        self.notice = message;
                    }
                    #[cfg(windows)]
                    {
                        t.early_filter = None;
                        if let Err(message) = blocker::early_filter(
                            &v,
                            &mut t.early_filter,
                            !self.data.disable_scripts
                                && !self.data.protection.disabled
                                && self.data.protection.exceptions.is_empty(),
                        ) {
                            // The ordinary page-load filter remains available.
                            self.notice = message;
                        }
                    }
                    if let Err(message) = self
                        .blocker
                        .attach(&v)
                        .and_then(|_| v.load_url(&t.url).map_err(|e| e.to_string()))
                    {
                        t.failed = true;
                        self.notice = format!("Could not start protected browsing. {message}");
                        ctx.request_repaint();
                        return;
                    }
                    if t.muted {
                        platform::mute(&v, true);
                    }
                    t.visible = true;
                    t.bounds = Some((x, y, w, h));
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
        let key = (x, y, w, h);
        if t.bounds != Some(key) {
            let _ = v.set_bounds(rect);
            t.bounds = Some(key)
        }
        if !t.visible {
            t.pause.resume(v);
            let _ = v.set_visible(true);
            t.visible = true;
        }
        if self.active == index
            && self.focus_page
            && !self.editing
            && !self.suggest
            && self.find.is_none()
            && self.panel == Panel::Web
        {
            self.focus_page = false;
            if self.smoke.is_none() && ctx.input(|i| i.focused) {
                let _ = v.focus();
            }
        }
    }
    fn persist_changes(&mut self, ctx: &Context) {
        if let Some(writer) = &self.writing {
            if !writer.is_finished() {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            self.finish_write();
        }
        if self.dirty
            && let Some(path) = self.path.clone()
        {
            // Batch profile writes during navigation, title changes and slider drags.
            let now = Instant::now();
            let due = *self
                .save_after
                .get_or_insert(now + Duration::from_millis(300));
            if now >= due {
                self.snapshot_profile();
                let snapshot = self.data.clone();
                match std::thread::Builder::new()
                    .name("profile-save".into())
                    .spawn(move || snapshot.save(&path))
                {
                    Ok(writer) => {
                        self.writing = Some(writer);
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                    Err(_) => {
                        self.dirty = true;
                        self.save_profile();
                    }
                }
            } else {
                ctx.request_repaint_after(due - now)
            }
        }
    }
    fn finish_write(&mut self) {
        if let Some(task) = self.writing.take()
            && let Err(e) = task
                .join()
                .unwrap_or_else(|_| Err(std::io::Error::other("Profile writer stopped")))
        {
            self.notice = format!("Profile save failed: {e}");
        }
    }
    fn snapshot_profile(&mut self) {
        self.dirty = false;
        self.save_after = None;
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
    }
    // A shutdown or explicit flush must never be overwritten by an older snapshot.
    fn save_profile(&mut self) {
        self.finish_write();
        if !self.dirty {
            return;
        }
        self.snapshot_profile();
        if let Some(p) = &self.path
            && let Err(e) = self.data.save(p)
        {
            self.notice = format!("Profile save failed: {e}")
        }
    }
}
#[cfg(not(windows))]
impl eframe::App for Browser {
    fn update(&mut self, ctx: &Context, frame: &mut HostFrame) {
        self.tick(ctx, frame)
    }
    #[cfg(feature = "screenshots")]
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        self.filter_input(ctx, input)
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.shutdown()
    }
}
impl Browser {
    #[cfg(feature = "screenshots")]
    fn filter_input(&mut self, _: &Context, input: &mut egui::RawInput) {
        if screenshots::enabled() {
            input.focused = true;
            input
                .events
                .retain(|e| matches!(e, egui::Event::Screenshot { .. }));
        }
    }
    fn tick(&mut self, ctx: &Context, frame: &HostFrame) {
        #[cfg(target_os = "linux")]
        {
            let mut work = false;
            for _ in 0..64 {
                if !gtk::events_pending() {
                    break;
                }
                gtk::main_iteration_do(false);
                work = true;
            }
            if self.tabs.iter().any(|t| t.view.is_some()) {
                self.gtk_idle = if work {
                    0
                } else {
                    self.gtk_idle.saturating_add(1)
                };
                // Keep the child window responsive, then back off for idle or hidden pages.
                let ms = if self.gtk_idle < 4 {
                    16
                } else if !self.tabs[self.active].visible {
                    240
                } else {
                    60
                };
                ctx.request_repaint_after(Duration::from_millis(ms));
            }
        }
        if self.exit.done {
            return;
        }
        let testing = self.smoke.is_some();
        #[cfg(feature = "screenshots")]
        let testing =
            testing || screenshots::enabled() || screenshots::resources() || screenshots::video();
        if !testing && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.ask_exit();
        }
        self.wall_tick(ctx);
        #[cfg(feature = "screenshots")]
        if screenshots::enabled() {
            self.screenshot_step(ctx);
            if self.exit.asking {
                self.exit_screen(ctx)
            } else {
                self.draw(ctx);
            }
            return;
        }
        #[cfg(target_os = "macos")]
        {
            self.sync_pane(ctx);
            if self.menu.is_none() {
                self.menu = mac::AppMenu::install(ctx)
            }
            while let Some((key, shift)) = self.menu.as_ref().and_then(mac::AppMenu::take) {
                self.command(ctx, key, shift)
            }
        }
        if self.exit.asking {
            #[cfg(windows)]
            self.chrome.close_surface();
            self.display(frame, ctx, Rect::ZERO);
            self.exit_screen(ctx);
            return;
        }
        if !testing {
            self.accept_links(ctx);
            if self.panel != Panel::Vault
                && let Some(file) =
                    ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()))
                && addons::archive(&file.to_string_lossy())
            {
                self.review_file(ctx, &file);
            }
        }
        #[cfg(windows)]
        self.chrome_tick(ctx, frame);
        #[cfg(windows)]
        {
            let choose = self.download_queue.borrow_mut().pop_front();
            if let Some(choose) = choose {
                if let Some(watch) = choose() {
                    self.watchers.push(watch);
                }
                ctx.request_repaint();
            }
            self.watchers.retain_mut(|w| w.tick(ctx));
        }
        #[cfg(target_os = "macos")]
        for item in &mut self.active_downloads {
            if let Ok(meta) = item.path.metadata() {
                item.received = meta.len();
            }
            ctx.request_repaint_after(Duration::from_millis(300));
        }
        self.updates.poll(ctx);
        self.migration.poll(ctx);
        self.addon_tick();
        self.events(ctx);
        if let Err(error) = self
            .blocker
            .update(ctx, self.tabs.iter().filter_map(|t| t.view.as_ref()))
        {
            self.notice = error;
        }
        #[cfg(feature = "screenshots")]
        if screenshots::video() {
            self.video_step(ctx)
        } else if screenshots::resources() {
            self.resource_step(ctx)
        }
        let hidden = !testing && ctx.input(|i| i.viewport().minimized == Some(true));
        let rect = if hidden { Rect::ZERO } else { self.draw(ctx) };
        self.vault_tick(ctx);
        if self.dirty || (!self.suggest && self.home_input.is_empty()) {
            self.matches = None;
        }
        if hidden || (self.panel != Panel::Vault && !self.tabs[self.active].url.is_empty()) {
            if self.art.wall.is_some() || self.art.wall_loading() || !self.photos.cache.is_empty() {
                let elapsed = self.release_art.get_or_insert_with(Instant::now).elapsed();
                let grace = Duration::from_secs(2);
                if hidden || self.data.economy || self.data.sleep_on_switch() || elapsed >= grace {
                    self.art.clear_wall();
                    self.photos.cache.clear();
                } else {
                    ctx.request_repaint_after(grace - elapsed);
                }
            }
        } else {
            self.release_art = None;
        }
        if hidden || self.panel != Panel::Customize {
            self.art.thumbs.clear();
        }
        self.display(frame, ctx, rect);
        #[cfg(windows)]
        self.extension_display(ctx, frame);
        self.manage_memory(ctx);
        self.persist_changes(ctx);
    }
    fn shutdown(&mut self) {
        if !self.exit.done {
            self.save_profile()
        }
    }
}
fn icon() -> IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .unwrap()
        .into_rgba8();
    IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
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
    let smoke = std::env::args()
        .take_while(|a| a != "--")
        .any(|a| a == "--smoke-test");
    #[cfg(feature = "screenshots")]
    let preview = screenshots::enabled() || screenshots::resources() || screenshots::video();
    #[cfg(not(feature = "screenshots"))]
    let preview = false;
    let tmp = (smoke
        || preview
        || std::env::args()
            .take_while(|a| a != "--")
            .any(|a| a == "--temporary-profile"))
    .then(|| {
        tempfile::Builder::new()
            .prefix("browserust-check-")
            .rand_bytes(16)
            .tempdir()
            .unwrap()
    });
    let root = tmp
        .as_ref()
        .map(|t| t.path().to_owned())
        .unwrap_or_else(|| {
            directories::ProjectDirs::from("io", "Browserust", "Browserust")
                .unwrap()
                .data_local_dir()
                .to_owned()
        });
    #[cfg(all(windows, feature = "screenshots"))]
    let root = if smoke {
        smoke::restart_root().unwrap_or(root)
    } else {
        root
    };
    std::fs::create_dir_all(root.join("web")).unwrap();
    let incoming = if tmp.is_none() {
        let Some(incoming) =
            system::Incoming::claim(&root).expect("Could not access Browserust profile")
        else {
            return Ok(());
        };
        Some(incoming)
    } else {
        None
    };
    let mut updates = updates::Updates::default();
    if tmp.is_none() && !session::fresh_on_launch(&root)? && settings::auto_check(&root) {
        updates.start();
        #[cfg(windows)]
        let executable = std::env::current_exe()?;
        #[cfg(windows)]
        if updates.startup() {
            drop(incoming);
            std::process::Command::new(executable)
                .arg("--")
                .args(system::arguments())
                .spawn()?;
            return Ok(());
        }
    }
    #[cfg(target_os = "macos")]
    let _events = mac::listen();
    let viewport = ViewportBuilder::default()
        .with_icon(icon())
        .with_active(!preview && !smoke)
        .with_decorations(!cfg!(windows))
        .with_inner_size([1280., 820.])
        .with_min_inner_size([740., 480.]);
    // Keep single-instance routing on the permanent directory. Fresh windows
    // use an entirely separate profile, including the vault and WebView store.
    let fresh = tmp.is_none() && session::fresh_on_launch(&root)?;
    let temp_session = fresh.then(tempfile::tempdir).transpose()?;
    let session_dir = temp_session
        .as_ref()
        .map(|d| d.path().to_owned())
        .unwrap_or_else(|| root.clone());
    let init = move |ctx: &Context| {
        let mut b = Browser::new(ctx, session_dir, smoke);
        b.updates = updates;
        b.fresh = fresh;
        b.next_fresh = fresh;
        b.session_root = root;
        if let Some(mut links) = incoming {
            links.watch(ctx);
            b.incoming = Some(links);
        }
        b
    };
    #[cfg(windows)]
    desktop::run(viewport, init, smoke || preview)?;
    #[cfg(not(windows))]
    eframe::run_native(
        "Browserust",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(init(&cc.egui_ctx)))),
    )?;
    if smoke {
        let code = smoke::exit_code();
        #[cfg(all(windows, feature = "screenshots"))]
        if code == 0
            && std::env::var_os("BROWSERUST_TEST_UBOL").is_some()
            && std::env::var_os("BROWSERUST_TEST_STORE").is_some()
            && std::env::var_os("BROWSERUST_TEST_REOPEN").is_none()
        {
            smoke::restart(tmp.as_ref().unwrap().path())?;
        }
        drop(tmp);
        if code != 0 {
            std::process::exit(code)
        }
    }
    Ok(())
}
