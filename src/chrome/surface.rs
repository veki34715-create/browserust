//! Native extension documents live in their own WebView, never a browsing tab.
//! WebView2 owns permissions, storage, scripts and the chrome-extension origin.
use super::*;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(super) struct Page {
    pub label: &'static str,
    url: String,
    wide: bool,
}
#[derive(Default)]
pub(super) struct Entry {
    pub pages: Vec<Page>,
    pub status: &'static str,
}

pub(super) fn identity(item: &ICoreWebView2BrowserExtension) -> Option<String> {
    let mut name = PWSTR::null();
    unsafe { item.Id(&mut name) }.ok()?;
    Some(take_pwstr(name)).filter(|id| valid_id(id))
}

fn own(url: &str, id: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "chrome-extension"
            && u.host_str() == Some(id)
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
    })
}

fn local_page(id: &str, path: &str) -> Option<String> {
    if !valid_id(id) || path.len() > 1024 || path.chars().any(char::is_control) {
        return None;
    }
    let path = path.strip_prefix('/').unwrap_or(path);
    let path = path.strip_prefix("./").unwrap_or(path);
    let file = path.split(['?', '#']).next()?;
    if !safe(file) || file.contains('%') {
        return None;
    }
    let url = url::Url::parse(&format!("chrome-extension://{id}/{path}")).ok()?;
    own(url.as_str(), id).then(|| url.to_string())
}

fn entry(id: &str, v: &serde_json::Value) -> Entry {
    let mut result = Entry {
        status: if v.get("action").is_some() {
            "No built-in page. Toolbar-only actions require Chrome support."
        } else {
            "Runs automatically on supported sites."
        },
        ..Default::default()
    };
    for (key, label, wide) in [
        ("/action/default_popup", "Open", false),
        ("/browser_action/default_popup", "Open", false),
        ("/page_action/default_popup", "Open", false),
        ("/side_panel/default_path", "Side panel", false),
        ("/options_ui/page", "Options", true),
        ("/options_page", "Options", true),
        ("/chrome_url_overrides/newtab", "New tab page", true),
    ] {
        if let Some(url) = v
            .pointer(key)
            .and_then(|p| p.as_str())
            .and_then(|p| local_page(id, p))
            && !result
                .pages
                .iter()
                .any(|e| e.url == url || e.label == label)
        {
            result.pages.push(Page { label, url, wide });
        }
    }
    result
}

// Existing installs predate the ID-to-package index. Read only extension
// paths from WebView2's profile when a registration is missing. Never write it.
#[derive(Deserialize)]
struct Preferences {
    extensions: Settings,
}
#[derive(Deserialize)]
struct Settings {
    settings: HashMap<String, Package>,
}
#[derive(Deserialize)]
struct Package {
    path: Option<PathBuf>,
}

fn legacy(root: &Path, web: &str) -> HashMap<String, PathBuf> {
    let mut dirs = HashMap::new();
    for file in ["Secure Preferences", "Preferences"] {
        let p = root.join(web).join("EBWebView/Default").join(file);
        if let Ok(f) = fs::File::open(p)
            && let Ok(p) = serde_json::from_reader::<_, Preferences>(f.take(16 * 1024 * 1024))
        {
            for (id, m) in p.extensions.settings {
                if let Some(path) = m.path {
                    dirs.entry(id).or_insert(path);
                }
            }
        }
    }
    dirs
}

pub(super) fn record(dir: &Path, item: &ICoreWebView2BrowserExtension) {
    if let Some(id) = identity(item)
        && let Some(base) = dir.parent()
        && let Some(name) = dir.file_name().and_then(|p| p.to_str())
    {
        let _ = fs::write(base.join(format!("{id}.path")), name);
    }
}

fn manifest(root: &Path, dir: &Path) -> Option<serde_json::Value> {
    if !["ChromePackages", "Extensions"]
        .iter()
        .any(|base| dir.parent() == Some(root.join(base).as_path()))
    {
        return None;
    }
    let file = dir.join("manifest.json");
    if fs::symlink_metadata(dir).ok()?.file_type().is_symlink()
        || !fs::symlink_metadata(&file).ok()?.is_file()
        || fs::metadata(&file).ok()?.len() > 1024 * 1024
    {
        return None;
    }
    let bytes = fs::read(file).ok()?;
    serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes)).ok()
}
pub(super) fn index(root: &Path, web: &str, items: &Items) -> Vec<Entry> {
    let mut previous = None;
    let base = root.join("ChromePackages");
    items
        .iter()
        .map(|(_, item)| {
            if let Some(id) = identity(item) {
                let path = fs::read_to_string(base.join(format!("{id}.path")))
                    .ok()
                    .filter(|s| s.starts_with("review-") && safe(s) && !s.contains('/'));
                let v = path
                    .and_then(|n| manifest(root, &base.join(n)))
                    .or_else(|| {
                        let dirs = previous.get_or_insert_with(|| legacy(root, web));
                        manifest(root, dirs.get(&id)?)
                    });
                if let Some(v) = v {
                    return entry(&id, &v);
                }
            }
            Entry {
                status: "Page details unavailable. Refresh under Manage extensions.",
                ..Default::default()
            }
        })
        .collect()
}

pub(super) struct Surface {
    name: String,
    id: String,
    tab: u64,
    page: Page,
    wide: bool,
    view: Option<WebView>,
    bounds: Option<(i32, i32, u32, u32)>,
    target: Option<Rect>,
    links: Option<Receiver<String>>,
}
impl Manager {
    pub(super) fn launch(&mut self, i: usize, j: usize, tab: u64) -> Checked<()> {
        let (name, item) = self.items.get(i).ok_or("Refresh the extension list.")?;
        let mut active = windows::core::BOOL::default();
        if unsafe { item.IsEnabled(&mut active) }.is_err() || !active.as_bool() {
            return Err("Enable the extension first.");
        }
        let id = identity(item).ok_or("Could not read the extension ID.")?;
        let page = self
            .entries
            .get(i)
            .and_then(|e| e.pages.get(j))
            .ok_or("Extension page unavailable.")?
            .clone();
        if !own(&page.url, &id) {
            return Err("Invalid extension page.");
        }
        self.surface = Some(Surface {
            name: name.clone(),
            id,
            tab,
            wide: page.wide,
            page,
            view: None,
            bounds: None,
            target: None,
            links: None,
        });
        self.note.clear();
        Ok(())
    }
    pub fn close_surface(&mut self) {
        self.surface = None
    }
    pub fn panel_width(&self, available: f32) -> f32 {
        match &self.surface {
            None => 362.,
            Some(p) => (available - 275.).clamp(362., if p.wide { 1280. } else { 460. }),
        }
    }
}
impl Browser {
    pub fn extension_header(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let t = self.theme();
        let Some(p) = self.chrome.surface.as_mut() else {
            return false;
        };
        let mut h = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
            r.min + vec2(12., 9.),
            vec2(r.width() - 24., 38.),
        )));
        let mut back = false;
        let mut close = false;
        h.horizontal_centered(|ui| {
            back = ui.button("‹  Back").clicked();
            ui.add_sized(
                [(ui.available_width() - 160.).max(24.), 34.],
                Label::new(RichText::new(&p.name).font(bold(14.)).color(t.fg)).truncate(),
            )
            .on_hover_text(&p.name);
            if ui
                .button(if p.wide { "Compact" } else { "Expand" })
                .clicked()
            {
                p.wide = !p.wide;
            }
            close = ui.button("Close").clicked();
        });
        p.target = Some(Rect::from_min_max(
            r.min + vec2(1., 55.),
            r.max - vec2(2., 2.),
        ));
        if back || close {
            self.chrome.close_surface();
            if close {
                self.panel(Panel::Web);
            }
            ui.ctx().request_repaint();
        }
        true
    }

    pub fn extension_display(&mut self, ctx: &Context, frame: &HostFrame) {
        let Some(p) = self.chrome.surface.as_mut() else {
            return;
        };
        let tab = &self.tabs[self.active];
        if self.panel != Panel::Extensions
            || self.addons.manage
            || tab.id != p.tab
            || tab.private
            || self.data.disable_chrome
            || !self.ext
            || self.exit.asking
        {
            if self.smoke.is_some() {
                eprintln!(
                    "View closed: {:?}, manage {}, changed tab {}",
                    self.panel,
                    self.addons.manage,
                    tab.id != p.tab
                );
            }
            self.chrome.close_surface();
            return;
        }
        if let Some(link) = p.links.as_ref().and_then(|rx| rx.try_recv().ok()) {
            if allowed(&link) && !self.data.protection.blocks_popup(&tab.url, &link) {
                self.background(link);
                ctx.request_repaint();
                return;
            }
            if own(&link, &p.id)
                && let Some(v) = &p.view
            {
                let _ = v.load_url(&link);
            }
        }
        let Some(target) = p.target.take().filter(|r| r.is_positive()) else {
            if let Some(v) = &p.view {
                let _ = v.set_visible(false);
                p.bounds = None;
            }
            if !ctx.input(|i| i.viewport().minimized == Some(true)) {
                ctx.request_repaint();
            }
            return;
        };
        let scale = ctx.pixels_per_point();
        let key = (
            (target.left() * scale).round() as i32,
            (target.top() * scale).round() as i32,
            (target.width() * scale).round() as u32,
            (target.height() * scale).round() as u32,
        );
        if p.bounds == Some(key) {
            return;
        }
        let rect = wry::Rect {
            position: wry::dpi::PhysicalPosition::new(key.0, key.1).into(),
            size: wry::dpi::PhysicalSize::new(key.2, key.3).into(),
        };
        // Cookie Editor declares a 760px minimum body. Fit the form even
        // in a narrow side panel without changing the website's zoom.
        let fit = |view: &WebView| {
            if p.id == super::menu::EDITOR {
                let _ = view.zoom((f64::from(target.width()) / 795.).clamp(0.45, 1.0));
            }
        };
        if let Some(view) = &p.view {
            fit(view);
            let _ = view.set_bounds(rect);
            let _ = view.set_visible(true);
            p.bounds = Some(key);
            return;
        }
        let origin = p.id.clone();
        let (tx, rx) = channel();
        let notify = ctx.clone();
        let host = self
            .context
            .get_or_insert_with(|| WebContext::new(Some(self.root.join(self.data.web_folder()))));
        let mut builder = WebViewBuilder::new_with_web_context(host)
            .with_browser_extensions_enabled(true)
            .with_additional_browser_args(WEB_ARGS)
            .with_navigation_handler(move |s| own(&s, &origin))
            .with_new_window_req_handler(move |s, _| {
                let _ = tx.send(s);
                notify.request_repaint();
                NewWindowResponse::Deny
            })
            .with_bounds(rect)
            .with_url(&p.page.url)
            .with_focused(self.smoke.is_none());
        if let Some(view) = tab.view.as_ref().or(self.chrome.helper.as_ref()) {
            builder = builder.with_environment(view.environment());
        }
        if p.id == super::menu::EDITOR {
            builder = builder.with_initialization_script(
                include_str!("editor-layout.js").replace("__EDITOR_ID__", super::menu::EDITOR),
            );
        }
        if !p.page.wide && allowed(&tab.url) {
            use sha2::{Digest, Sha256};
            let target = format!("{:x}", Sha256::digest(tab.url.as_bytes()));
            let script = include_str!("active-tab.js")
                .replace("__ID__", &p.id)
                .replace("__TARGET__", &target);
            builder = builder.with_initialization_script(script);
        }
        if self.data.deny_permissions {
            builder = builder.with_permission_handler(|_| wry::PermissionResponse::Deny);
        }
        match builder.build_as_child(frame) {
            Ok(view) => {
                fit(&view);
                p.bounds = Some(key);
                p.links = Some(rx);
                p.view = Some(view);
                self.chrome.helper = None;
            }
            Err(_) => {
                self.chrome.close_surface();
                self.chrome.note = "WebView2 could not open this extension page.".into();
                ctx.request_repaint();
            }
        }
    }
}

fn smoke_click(view: &WebView, button: &str, x: i32, y: i32) -> Checked<()> {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    for kind in ["mousePressed", "mouseReleased"] {
        let data = serde_json::json!({"type":kind,"x":x,"y":y,"button":button,"clickCount":1});
        unsafe {
            view.webview()
                .CallDevToolsProtocolMethod(
                    &HSTRING::from("Input.dispatchMouseEvent"),
                    &HSTRING::from(data.to_string()),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|result, _| {
                        result
                    })),
                )
                .map_err(|_| "Test input unavailable")?;
        }
    }
    Ok(())
}
impl Browser {
    // Called only from the opt-in --smoke-test in a disposable profile.
    pub fn test_extension_ui(&mut self, step: u8, ctx: &Context) -> Checked<bool> {
        use super::menu::EDITOR;
        let m = &mut self.chrome;
        if m.busy.is_some() || m.action.is_some() {
            return Ok(false);
        }
        if !m.note.is_empty() && m.note != "Done." {
            eprintln!("{}", m.note);
            return Err("WebView2 operation failed");
        }
        let package = std::env::var_os("BROWSERUST_TEST_COOKIE_EDITOR");
        match step {
            0 => {
                let base = self.root.join("ChromePackages");
                fs::create_dir_all(&base).map_err(|_| "Test directory")?;
                let review = if let Some(file) = package {
                    let bytes = fs::read(file).map_err(|_| "Test CRX")?;
                    prepare(&base, &bytes, Some(EDITOR))?
                } else {
                    let stage = tempfile::Builder::new()
                        .prefix("review-")
                        .tempdir_in(base)
                        .map_err(|_| "Test staging")?;
                    for (n, data) in [
                        (
                            "manifest.json",
                            r#"{"manifest_version":3,"name":"Browserust popup check","version":"1.0","permissions":["tabs"],"action":{"default_popup":"popup.html"},"options_page":"settings.html"}"#,
                        ),
                        (
                            "popup.html",
                            r#"<!doctype html><title>Loading</title><button>Popup</button><script src="popup.js"></script>"#,
                        ),
                        (
                            "popup.js",
                            r#"chrome.tabs.query({active:true,currentWindow:true}, tabs => { document.title=tabs[0]?.url?.startsWith('http://news.localhost:')?'Matched':'Wrong active tab'; });"#,
                        ),
                        (
                            "settings.html",
                            "<!doctype html><title>Settings</title><button>Options</button>",
                        ),
                    ] {
                        fs::write(stage.path().join(n), data).map_err(|_| "Test page")?;
                    }
                    Review {
                        stage,
                        name: "Test".into(),
                        access: String::new(),
                        store: None,
                        saved: None,
                    }
                };
                m.action = Some(Action::Add(review));
            }
            1 => m.action = Some(Action::List),
            2 => {
                let v = self.tabs[self.active]
                    .view
                    .as_ref()
                    .ok_or("Missing test tab")?;
                smoke_click(v, "right", 175, 180)?;
                println!("Requested a page context menu in the test tab.");
            }
            4 => {
                let i = m
                    .items
                    .iter()
                    .position(|(name, item)| {
                        if package.is_some() {
                            identity(item).as_deref() == Some(EDITOR)
                        } else {
                            name == "Browserust popup check"
                        }
                    })
                    .ok_or("Missing test extension")?;
                let j = usize::from(step == 4 && package.is_none());
                m.launch(i, j, self.tabs[self.active].id)?;
                println!("Opening {}", m.surface.as_ref().unwrap().page.url);
            }
            3 | 5 => {
                if let Some(rx) = &m.probe {
                    let Ok(r) = rx.try_recv() else {
                        return Ok(false);
                    };
                    m.probe = None;
                    if package.is_some()
                        && step == 3
                        && let Ok([x, y]) = serde_json::from_str::<[i32; 2]>(&r)
                    {
                        let view = m
                            .surface
                            .as_ref()
                            .and_then(|s| s.view.as_ref())
                            .ok_or("Missing editor")?;
                        smoke_click(view, "left", x, y)?;
                        println!(
                            "Clicked the Cookie Editor update button at {x},{y} on the loopback test cookie."
                        );
                        m.check_edit = true;
                    } else if r == "true" {
                        if m.check_edit {
                            println!("Verified the original test tab received the edited value.");
                            m.check_edit = false;
                        }

                        m.close_surface();
                        return Ok(true);
                    } else if !r.is_empty() && r != "false" && r != "null" {
                        eprintln!("Probe {r}");
                        return Err("Unexpected extension result");
                    }
                }
                let Some(s) = m.surface.as_ref() else {
                    return Ok(false);
                };
                let Some(v) = &s.view else { return Ok(false) };
                let (v, script) = if m.check_edit {
                    (
                        self.tabs[self.active]
                            .view
                            .as_ref()
                            .ok_or("Missing test tab")?,
                        "location.hostname==='news.localhost' && document.cookie.split('; ').includes('test_regular=edited')",
                    )
                } else {
                    (
                        v,
                        if package.is_some() && step == 3 {
                            include_str!("test-editor.js")
                        } else if package.is_some() {
                            r#"(()=>{const doc=document.querySelector('iframe')?.contentDocument;const ui=doc?.body?.shadowRoot ?? doc;return !!(chrome.runtime?.id && ui?.querySelector('button') && ui.querySelector('input') && typeof chrome.cookies?.getAll==='function')})()"#
                        } else if step == 3 {
                            r#"document.title==='Wrong active tab' ? (chrome.tabs.query.toString().includes('matches')?'wrong tab':'no query shim') : document.title==='Matched' && !!document.querySelector('button')"#
                        } else {
                            r#"document.title==='Settings' && !!chrome.runtime.id && !!document.querySelector('button')"#
                        },
                    )
                };
                let (tx, rx) = channel();
                let ctx = ctx.clone();
                v.evaluate_script_with_callback(script, move |r| {
                    let _ = tx.send(r);
                    ctx.request_repaint_after(Duration::from_millis(100));
                })
                .map_err(|_| "Test probe failed")?;
                m.probe = Some(rx);
                return Ok(false);
            }
            _ => return Err("Unknown test step"),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const ID: &str = "iphcomljdfghbkdcfndaijbokpgddeno";
    #[test]
    fn manager_is_launchable_without_popup() {
        let e = entry(
            ID,
            &json!({"action":{"default_title":"Editor"},"options_ui":{"open_in_tab":true,"page":"emanager129.html"}}),
        );
        assert_eq!(e.pages.len(), 1);
        assert!(e.pages[0].wide);
        assert_eq!(
            e.pages[0].url,
            format!("chrome-extension://{ID}/emanager129.html")
        );
    }
    #[test]
    fn popup_precedes_options_and_deduplicates() {
        let e = entry(
            ID,
            &json!({"action":{"default_popup":"/ui/app.html?mode=popup#main"},"side_panel":{"default_path":"panel.html"},"options_ui":{"page":"settings.html"},"options_page":"settings.html"}),
        );
        assert_eq!(e.pages.len(), 3);
        assert_eq!(e.pages[0].label, "Open");
        assert!(e.pages[0].url.ends_with("/ui/app.html?mode=popup#main"));
        assert!(!e.pages[0].wide);
        assert_eq!(e.pages[1].label, "Side panel");
        assert_eq!(e.pages[2].label, "Options");
        assert!(entry(ID, &json!({"background":{}})).pages.is_empty());
    }
    #[test]
    fn external_pages_and_other_extensions_cannot_occupy_panel() {
        for value in [
            "//evil.test/",
            "../p.html",
            r"..\p.html",
            "%2e%2e/test",
            "javascript:alert(1)",
            "https://example.com",
            "file:///c:/x",
            "\t",
            "/",
            "chrome-extension://other/test",
        ] {
            assert!(local_page(ID, value).is_none(), "{value}");
        }
        assert!(!own(&format!("https://{ID}/options.html"), ID));
        assert!(!own(&format!("chrome-extension://{ID}.example/a"), ID));
        assert!(!own(&format!("chrome-extension://a@{ID}/a"), ID));
        assert!(local_page("invalid", "index.html").is_none());
    }
    #[test]
    fn old_install_can_open_without_reinstall() {
        let tmp = tempfile::tempdir().unwrap();
        let package = tmp.path().join("ChromePackages/review-old");
        let prefs = tmp.path().join("web-extensions/EBWebView/Default");
        fs::create_dir_all(&package).unwrap();
        fs::create_dir_all(&prefs).unwrap();
        fs::write(
            package.join("manifest.json"),
            br#"{"options_page":"manager.html"}"#,
        )
        .unwrap();
        let config = json!({"extensions":{"settings":{(ID):{"path":package}}}});
        fs::write(prefs.join("Secure Preferences"), config.to_string()).unwrap();
        let old = legacy(tmp.path(), "web-extensions");
        let v = manifest(tmp.path(), &old[ID]).unwrap();
        assert_eq!(entry(ID, &v).pages.len(), 1);
        assert!(manifest(tmp.path(), &prefs).is_none());
        assert!(legacy(tmp.path(), "web").is_empty());
    }
}
