//! Windows-only, opt-in WebView2 extensions. Review untrusted archives in a
//! staging directory outside the folders automatically loaded by Wry.
use super::*;
mod menu;
mod surface;
use panels::{hint, primary, section};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};
use webview2_com::{
    BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, ProfileAddBrowserExtensionCompletedHandler,
    ProfileGetBrowserExtensionsCompletedHandler, take_pwstr,
};
use windows::core::{HSTRING, Interface, PWSTR};
use wry::{WebViewBuilderExtWindows, WebViewExtWindows};
const URL: &str = "https://github.com/uBlockOrigin/uBOL-home/releases/download/2026.1228.1533/uBOLite_2026.1228.1533.chromium.zip";
const HASH: &str = "df2da56b58a3322df722771caad81fdf334a482f44254f9f010956d978a7daf0";
// Bound downloads and streamed extraction separately. Rule sets and
// dictionaries can be much larger than ordinary content extensions.
const LIMIT: usize = 64 * 1024 * 1024;
const EXPANDED: u64 = 256 * 1024 * 1024;
const ENTRIES: usize = 15_000;
type Checked<T> = Result<T, &'static str>;
struct Review {
    stage: tempfile::TempDir,
    name: String,
    access: String,
    store: Option<String>,
    saved: Option<PathBuf>,
}
enum Action {
    Add(Review),
    List,
    Remove(ICoreWebView2BrowserExtension),
    Enable(ICoreWebView2BrowserExtension, bool),
}
type Items = Vec<(String, ICoreWebView2BrowserExtension)>;
#[derive(Default)]
pub struct Manager {
    installing: bool,
    pending: Option<Review>,
    loading: Option<Receiver<Checked<Review>>>,
    action: Option<Action>,
    busy: Option<Receiver<Checked<Items>>>,
    items: Items,
    entries: Vec<surface::Entry>,
    menu: menu::Menu,
    surface: Option<surface::Surface>,
    probe: Option<Receiver<String>>,
    check_edit: bool,
    helper: Option<WebView>,
    refresh: bool,
    note: String,
    source: String,
    link: String,
}
#[cfg(test)]
const UBOL_ID: &str = "ddkjiahejlhfcafbddmgiahcphecmpfh";
const UBO_ID: &str = "cjpalhdlnbpafiamejdnhcphjbkeiagm";

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| (b'a'..=b'p').contains(&c))
}

pub fn store_id(value: &str) -> Option<String> {
    if valid_id(value) {
        return Some(value.to_owned());
    }
    let u = url::Url::parse(value).ok()?;
    if u.scheme() != "https"
        || u.port().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return None;
    }
    let prefix = match u.host_str()? {
        "chromewebstore.google.com" => "/detail/",
        "chrome.google.com" => "/webstore/detail/",
        _ => return None,
    };
    let path = u.path().strip_prefix(prefix)?.trim_end_matches('/');
    let listing = path
        .strip_suffix("/reviews")
        .or_else(|| path.strip_suffix("/support"))
        .or_else(|| path.strip_suffix("/related"))
        .unwrap_or(path);
    let id = listing.rsplit('/').next()?;
    valid_id(id).then(|| id.to_owned())
}

fn store_url(id: &str) -> Checked<String> {
    if !valid_id(id) {
        return Err("Use a Chrome Web Store extension link.");
    }
    if id == UBO_ID {
        return Err(
            "Classic uBlock Origin needs Manifest V2. Choose uBlock Origin Lite below for the current engine.",
        );
    }
    let mut version = PWSTR::null();
    let v = unsafe {
        GetAvailableCoreWebView2BrowserVersionString(None, &mut version)
            .map_err(|_| "Could not identify the installed WebView2 version.")?;
        take_pwstr(version)
    };
    let version = v
        .split_whitespace()
        .next()
        .filter(|v| v.bytes().all(|c| c.is_ascii_digit() || c == b'.'))
        .ok_or("Unknown WebView2 version.")?;
    Ok(format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&prodversion={version}&acceptformat=crx3&x=id%3D{id}%26installsource%3Dondemand%26uc"
    ))
}

fn get_package(raw: &str) -> Checked<(Vec<u8>, Option<String>)> {
    let value = raw.trim();
    let normalized;
    let value = if value.starts_with("chromewebstore.google.com/detail/")
        || value.starts_with("chrome.google.com/webstore/detail/")
    {
        normalized = format!("https://{value}");
        &normalized
    } else {
        value
    };
    if let Some(id) = store_id(value) {
        let url = store_url(&id)?;
        let bytes = addons::download_limit(&url, None, LIMIT)?;
        if !bytes.starts_with(b"Cr24") {
            return Err(
                "No compatible public store download. This item may be unavailable, restricted or require a newer engine.",
            );
        }
        return Ok((bytes, Some(id)));
    }
    if !allowed(value)
        || !value.starts_with("https://")
        || url::Url::parse(value).ok().is_some_and(|u| {
            matches!(
                u.host_str(),
                Some("chromewebstore.google.com" | "chrome.google.com")
            )
        })
    {
        return Err("Paste an extension detail link, a 32-letter ID or an HTTPS ZIP link.");
    }
    Ok((
        addons::download_limit(value, (value == URL).then_some(HASH), LIMIT)?,
        None,
    ))
}

// WebView2 loads unpacked extensions. Check both the store and developer
// signatures before touching the payload and bind the result to the listing.
fn verify_crx(bytes: &[u8], expected: Option<&str>) -> Checked<crx3::Verified> {
    let verified = crx3::verify(
        bytes,
        &crx3::Policy::new().required_keys(&[crx3::WEBSTORE_PUBLISHER_KEY_HASH]),
    )
    .map_err(|_| "Chrome Web Store signature check failed. Choose an original signed CRX3 file.")?;
    if verified.diff || expected.is_some_and(|id| id != verified.id) {
        return Err("The package does not match the requested Chrome Web Store listing.");
    }
    Ok(verified)
}
fn safe(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 230
        && !name.contains(['\\', ':', '\0', '*', '?', '<', '>', '"', '|'])
        && name.split('/').all(|c| {
            let stem = c.split('.').next().unwrap_or("").trim().to_uppercase();
            !c.is_empty()
                && !c.ends_with(['.', ' '])
                && !c.chars().any(char::is_control)
                && !matches!(
                    stem.as_str(),
                    "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
                )
                && !((stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.chars().count() == 4
                    && stem.ends_with(|c: char| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³')))
        })
}
fn unpack(root: &Path, bytes: Vec<u8>) -> Checked<Review> {
    prepare(root, &bytes, None)
}

fn prepare(root: &Path, bytes: &[u8], expected: Option<&str>) -> Checked<Review> {
    let bad = "Choose a Chrome Manifest V3 ZIP with manifest.json at its root.";
    let big = "Maximum package size is 64 MiB compressed, 256 MiB extracted and 15,000 files.";
    let io = "Could not stage extension files. Check folder permissions or duplicate names.";
    if bytes.len() > LIMIT {
        return Err(big);
    }
    let crx = if expected.is_some() || bytes.starts_with(b"Cr24") {
        Some(verify_crx(bytes, expected)?)
    } else {
        None
    };
    let offset = crx.as_ref().map_or(0, |v| v.archive_offset as usize);
    let mut zip =
        zip::ZipArchive::new(Cursor::new(bytes.get(offset..).ok_or(bad)?)).map_err(|_| bad)?;
    if zip.len() > ENTRIES {
        return Err(big);
    }
    let stage = tempfile::Builder::new()
        .prefix("review-")
        .tempdir_in(root)
        .map_err(|_| io)?;
    let prefix = if zip.index_for_name("manifest.json").is_some() {
        String::new()
    } else if crx.is_none() {
        let mut candidates = zip
            .file_names()
            .filter_map(|n| n.strip_suffix("/manifest.json"))
            .filter(|dir| safe(dir));
        let folder = candidates.next().ok_or(bad)?.to_owned();
        if candidates.next().is_some() {
            return Err("Several manifests found. Choose the built extension archive.");
        }
        format!("{folder}/")
    } else {
        return Err(bad);
    };
    let mut left = EXPANDED;
    for i in 0..zip.len() {
        let f = zip.by_index(i).map_err(|_| bad)?;
        let path = f.name().strip_suffix('/').unwrap_or(f.name());
        if f.is_symlink() || f.encrypted() || !safe(path) {
            return Err("Unsafe or encrypted file in ZIP.");
        }
        let Some(path) = path.strip_prefix(&prefix) else {
            continue;
        };
        if f.is_dir() || (crx.is_some() && path.starts_with("_metadata/")) {
            continue;
        }
        if !f.is_file() || f.size() > left {
            return Err(big);
        }
        let out = stage.path().join(path);
        fs::create_dir_all(out.parent().ok_or(bad)?).map_err(|_| io)?;
        let mut dst = fs::File::create_new(out).map_err(|_| io)?;
        let n = std::io::copy(&mut f.take(left + 1), &mut dst).map_err(|_| io)?;
        left = left.checked_sub(n).ok_or(big)?;
    }
    let manifest = stage.path().join("manifest.json");
    if fs::metadata(&manifest).map_err(|_| bad)?.len() > 1024 * 1024 {
        return Err(big);
    }
    let json = fs::read(&manifest).map_err(|_| bad)?;
    let mut v: serde_json::Value =
        serde_json::from_slice(json.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&json))
            .map_err(|_| bad)?;
    if v["manifest_version"] == 2 {
        return Err(
            "This package uses Manifest V2. Choose a Manifest V3 version from its publisher.",
        );
    }
    if v["manifest_version"] != 3 {
        return Err(bad);
    }
    if let Some(proof) = &crx {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        // WebView2 otherwise derives a different ID from each staging path.
        v["key"] = STANDARD.encode(&proof.public_key).into();
        fs::write(&manifest, serde_json::to_vec(&v).map_err(|_| bad)?).map_err(|_| io)?;
    }
    let finish = |stage, name: &str| {
        let mut review = finish_review(stage, &v, name, bad)?;
        review.store = crx.map(|proof| proof.id);
        Ok(review)
    };
    let name = v["name"].as_str().ok_or(bad)?;
    if let Some(key) = name
        .strip_prefix("__MSG_")
        .and_then(|s| s.strip_suffix("__"))
    {
        for lang in [Some("en"), Some("en_US"), v["default_locale"].as_str()]
            .into_iter()
            .flatten()
        {
            if lang.is_empty()
                || lang.len() > 32
                || !lang
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            {
                continue;
            }
            let messages = stage
                .path()
                .join("_locales")
                .join(lang)
                .join("messages.json");
            if fs::metadata(&messages).is_ok_and(|m| m.len() < 1024 * 1024)
                && let Ok(data) = fs::read(messages)
                && let Ok(locale) = serde_json::from_slice::<serde_json::Value>(&data)
                && let Some((_, entry)) = locale
                    .as_object()
                    .and_then(|o| o.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)))
                && let Some(local) = entry["message"].as_str()
            {
                return finish(stage, local);
            }
        }
    }
    finish(stage, name)
}
fn finish_review(
    stage: tempfile::TempDir,
    v: &serde_json::Value,
    name: &str,
    bad: &'static str,
) -> Checked<Review> {
    let ver = v["version"].as_str().ok_or(bad)?;
    if name.is_empty()
        || name.len() > 160
        || ver.len() > 40
        || name
            .chars()
            .chain(ver.chars())
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err(bad);
    }
    let mut permissions = std::collections::BTreeSet::new();
    for key in [
        "permissions",
        "host_permissions",
        "optional_permissions",
        "optional_host_permissions",
    ] {
        for item in v[key].as_array().into_iter().flatten() {
            permissions.insert(item.as_str().ok_or(bad)?);
        }
    }
    for script in v["content_scripts"].as_array().into_iter().flatten() {
        for item in script["matches"].as_array().ok_or(bad)? {
            permissions.insert(item.as_str().ok_or(bad)?);
        }
    }
    if v.get("background").is_some() {
        permissions.insert("background worker");
    }
    let access = permissions.into_iter().collect::<Vec<_>>().join(", ");
    if access.len() > 4096
        || access
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err("Cannot display this permission list safely.");
    }
    Ok(Review {
        store: None,
        saved: None,
        stage,
        name: format!("{name}  {ver}"),
        access,
    })
}
fn list(items: ICoreWebView2BrowserExtensionList) -> windows::core::Result<Items> {
    let mut out = vec![];
    unsafe {
        let mut count = 0;
        items.Count(&mut count)?;
        for i in 0..count {
            let item = items.GetValueAtIndex(i)?;
            let mut s = PWSTR::null();
            item.Name(&mut s)?;
            out.push((take_pwstr(s), item));
        }
    }
    Ok(out)
}
fn run(
    view: &WebView,
    action: Action,
    tx: Sender<Checked<Items>>,
    ctx: Context,
) -> windows::core::Result<()> {
    let done = move |r| {
        let _ = tx.send(r);
        ctx.request_repaint();
    };
    unsafe {
        let profile = view
            .webview()
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile7>()?;
        match action {
            Action::List => {
                profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(
                    Box::new(move |result, items| {
                        done(
                            result
                                .ok()
                                .and(items)
                                .and_then(|v| list(v).ok())
                                .ok_or("Could not read the WebView2 extension list."),
                        );
                        Ok(())
                    }),
                ))
            }
            Action::Add(review) => {
                let path = HSTRING::from(review.stage.path());
                let mut held = Some(review.stage);
                let handle = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
                    move |result, item| {
                        if let (Ok(()), Some(item)) = (result, item) {
                            if let Some(dir) = held.take() {
                                surface::record(dir.path(), &item);
                                let _ = dir.keep();
                            }
                            done(Ok(vec![]));
                        } else {
                            done(Err(
                                "WebView2 rejected this extension. Check its manifest and runtime compatibility.",
                            ));
                        }
                        Ok(())
                    },
                ));
                profile.AddBrowserExtension(&path, &handle)
            }
            Action::Enable(item, on) => item.Enable(
                on,
                &BrowserExtensionEnableCompletedHandler::create(Box::new(move |result| {
                    done(
                        result
                            .map(|_| vec![])
                            .map_err(|_| "This extension cannot change its enabled state."),
                    );
                    Ok(())
                })),
            ),
            Action::Remove(item) => item.Remove(&BrowserExtensionRemoveCompletedHandler::create(
                Box::new(move |result| {
                    done(
                        result
                            .map(|_| vec![])
                            .map_err(|_| "Could not remove this extension."),
                    );
                    Ok(())
                }),
            )),
        }
    }
}
impl Browser {
    pub fn chrome_tick(&mut self, ctx: &Context, frame: &HostFrame) {
        if let Some(rx) = &self.chrome.loading {
            let ready = match rx.try_recv() {
                Err(TryRecvError::Empty) => None,
                r => Some(r.unwrap_or(Err("Package unavailable."))),
            };
            if let Some(result) = ready {
                self.chrome.loading = None;
                match result {
                    Ok(mut review) => {
                        if let Some(path) = review.saved.take() {
                            self.remember_download(path.display().to_string());
                            self.chrome.note =
                                "Package saved. Review permissions to install.".into();
                        }
                        self.chrome.pending = Some(review);
                    }
                    Err(e) => self.chrome.note = e.into(),
                }
                if self.panel != Panel::Extensions {
                    self.flash("Check Manage extensions for your download");
                }
            }
        }
        let m = &mut self.chrome;
        if self.panel != Panel::Extensions || self.addons.manage {
            m.menu.pending = None;
        }
        if let Some(rx) = &m.busy {
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                r => r.unwrap_or(Err("WebView2 interrupted the request.")),
            };
            m.busy = None;
            match result {
                Err(e) => {
                    m.note = e.into();
                    m.installing = false;
                    m.menu.pending = None;
                }
                Ok(items) => {
                    m.entries = surface::index(&self.root, self.data.web_folder(), &items);
                    m.items = items;
                    if !m.refresh {
                        m.update_menu();
                        m.resolve_menu(
                            &self.tabs[self.active],
                            self.panel == Panel::Extensions && !self.addons.manage,
                        );
                    }
                    if self.smoke.is_some() {
                        m.note = "Done.".into();
                    } else if m.refresh {
                        if m.installing {
                            self.addons.manage = false;
                            m.note = "Installed. Choose Open below, or reload a page for site extensions.".into();
                        } else {
                            m.note = "Updated. Reload open pages to apply changes.".into();
                        }
                        m.installing = false;
                        m.action = Some(Action::List);
                    }
                }
            }
        }
        if self.panel != Panel::Extensions && self.smoke.is_none() && m.action.is_none() {
            m.items.clear();
            m.entries.clear();
            m.helper = None;
        }
        let Some(action) = m.action.take() else {
            return;
        };
        if !self.ext || self.data.disable_chrome {
            return;
        }
        let (tx, rx) = channel();
        m.installing = matches!(action, Action::Add(_));
        let view = if let Some(helper) = m.helper.as_ref() {
            helper
        } else if let Some(view) = self
            .tabs
            .iter()
            .find(|t| !t.private && t.view.is_some())
            .and_then(|t| t.view.as_ref())
        {
            view
        } else {
            let web = self.context.get_or_insert_with(|| {
                WebContext::new(Some(self.root.join(self.data.web_folder())))
            });
            let Ok(v) = WebViewBuilder::new_with_web_context(web)
                .with_visible(false)
                .with_focused(false)
                .with_browser_extensions_enabled(true)
                .with_additional_browser_args(super::WEB_ARGS)
                .build_as_child(frame)
            else {
                m.note = "Open a regular page first, then try again.".into();
                return;
            };
            m.helper.insert(v)
        };
        m.refresh = !matches!(action, Action::List);
        if run(view, action, tx, ctx.clone()).is_ok() {
            m.busy = Some(rx)
        } else {
            m.helper = None;
            m.note = "Extension API unavailable. Update WebView2 and try again.".into();
        }
    }
    pub fn review_chrome(&mut self, ctx: &Context, raw: String, local: Option<PathBuf>) {
        if self.panel != Panel::Extensions {
            self.panel(Panel::Extensions);
        }
        self.addons.manage = true;
        let m = &mut self.chrome;
        if self.tabs[self.active].private || self.data.disable_chrome || !self.ext {
            return;
        }
        if m.loading.is_some() {
            self.flash("Another extension is downloading");
            return;
        }
        m.note.clear();
        m.pending = None;
        m.link.clear();
        m.source = local
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| raw.clone());
        let root = self.root.join("ChromePackages");
        let folder = if local.is_none() && self.smoke.is_none() {
            let Some(chosen) =
                downloads::pick_folder(self.download_folder.as_deref(), "extension package")
            else {
                m.note = "Download canceled.".into();
                return;
            };
            Some(chosen)
        } else {
            self.download_folder.clone()
        };
        let repaint = ctx.clone();
        let (tx, rx) = channel();
        m.loading = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                fs::create_dir_all(&root).map_err(|_| "Cannot create the package folder.")?;
                let (bytes, expected) = if let Some(path) = &local {
                    let mut v = vec![];
                    fs::File::open(path)
                        .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut v))
                        .map_err(|_| "Cannot read the extension package.")?;
                    (v, None)
                } else {
                    get_package(&raw)?
                };
                let mut review = prepare(&root, &bytes, expected.as_deref())?;
                if local.is_none() {
                    let ext = if review.store.is_some() { "crx" } else { "zip" };
                    let file = format!("{}.{ext}", review.name.replace(['/', '\\'], "_"));
                    let directory = folder.ok_or("Downloads folder unavailable.")?;
                    review.saved=Some(downloads::save(&directory,&file,&bytes)
                        .map_err(|_|"Cannot save this package in the chosen folder. Check disk space and permissions.")?);
                }
                Ok(review)
            })();
            let _ = tx.send(result);
            repaint.request_repaint();
        });
        ctx.request_repaint();
    }

    pub fn installed_chrome(&mut self, ui: &mut Ui) -> bool {
        if self.tabs[self.active].private {
            hint(ui, "Open a regular tab to see Chrome extensions.");
            return false;
        }
        let t = self.theme();
        let m = &mut self.chrome;
        if !self.ext || self.data.disable_chrome {
            hint(ui, "Chrome extensions are off. See Manage extensions.");
            return false;
        }
        if !m.note.is_empty() {
            hint(ui, &m.note);
        }
        if (m.loading.is_some() || m.pending.is_some())
            && ui.button("View extension download").clicked()
        {
            self.addons.manage = true;
        }
        if m.action.is_some() || m.busy.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                hint(ui, "Checking extensions…");
            });
            return true;
        }
        if m.items.is_empty() {
            return false;
        }
        section(ui, "Chrome extensions");
        let mut launch = None;
        for (i, (name, item)) in m.items.iter().enumerate() {
            let mut active = windows::core::BOOL::default();
            if unsafe { item.IsEnabled(&mut active) }.is_err() {
                hint(
                    ui,
                    "Extension state unavailable. Refresh under Manage extensions.",
                );
                continue;
            }
            ui.push_id(("chrome", i), |ui| {
                let mut enabled = active.as_bool();
                if toggle(ui, t, name, &mut enabled) {
                    m.action = Some(Action::Enable(item.clone(), enabled));
                    ui.ctx().request_repaint();
                }
                let entry = &m.entries[i];
                if active.as_bool() && entry.pages.is_empty() {
                    hint(ui, entry.status);
                }
                ui.horizontal_wrapped(|ui| {
                    if active.as_bool() {
                        for (j, page) in entry.pages.iter().enumerate() {
                            let clicked = if j == 0 {
                                primary(ui, "Open", t.accent)
                            } else {
                                ui.button(page.label).clicked()
                            };
                            if clicked {
                                launch = Some((i, j));
                            }
                        }
                    } else {
                        hint(ui, "Disabled");
                    }
                    if ui.small_button("Remove").clicked() {
                        m.action = Some(Action::Remove(item.clone()));
                        ui.ctx().request_repaint();
                    }
                });
            });
            ui.separator();
        }
        if let Some((i, j)) = launch {
            if let Err(e) = m.launch(i, j, self.tabs[self.active].id) {
                m.note = e.into();
            }
            ui.ctx().request_repaint();
        }
        true
    }

    pub fn chrome_panel(&mut self, ui: &mut Ui) -> bool {
        let accent = self.theme().accent;
        section(ui, "Chrome extensions");
        if self.tabs[self.active].private {
            hint(ui, "Switch to a regular tab to manage Chrome extensions.");
            return false;
        }
        if self.data.disable_chrome || !self.ext {
            hint(
                ui,
                "Enable the Chrome runtime under Developer folders and restart Browserust.",
            );
            return false;
        }
        let active_page = self.tabs[self.active].url.clone();
        let m = &mut self.chrome;
        if !m.note.is_empty() {
            ui.label(&m.note);
        }
        if m.busy.is_some() || m.action.is_some() {
            ui.spinner();
            return true;
        }
        if m.loading.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                hint(ui, "Downloading and verifying…");
            });
            if ui.button("Cancel").clicked() {
                m.loading = None;
            }
            return true;
        }
        if let Some(review) = &m.pending {
            section(ui, "Review Chrome extension");
            if let Some(id) = &review.store {
                ui.label("Verified Chrome Web Store package");
                ui.add(egui::Label::new(id).wrap());
            } else if m.source == URL {
                ui.label("Publisher download · SHA-256 verified");
            } else {
                ui.label("Unverified ZIP");
                ui.add(egui::Label::new(&m.source).wrap());
            }
            ui.label(&review.name);
            hint(ui, "Requested and optional access");
            ui.label(if review.access.is_empty() {
                "No permissions listed"
            } else {
                &review.access
            });
            hint(
                ui,
                "Extensions can read pages and run in the background. Install only code you trust. Updates are manual.",
            );
            let duplicate = m.items.iter().any(|(name, item)| {
                let mut id = PWSTR::null();
                if let Some(expected) = review.store.as_ref() {
                    return unsafe { item.Id(&mut id) }.is_ok() && take_pwstr(id) == *expected;
                }
                review
                    .name
                    .strip_prefix(name)
                    .is_some_and(|tail| tail.starts_with("  "))
            });
            if duplicate {
                hint(ui, "Already installed.");
                if primary(ui, "Show installed extensions", accent) {
                    m.pending = None;
                    m.note.clear();
                    self.addons.manage = false;
                    ui.ctx().request_repaint();
                }
            } else if primary(ui, "Install extension", accent) {
                m.action = m.pending.take().map(Action::Add);
                m.note = "Installing extension…".into();
                ui.ctx().request_repaint();
            }
            if ui.button("Cancel").clicked() {
                m.pending = None;
                m.note.clear();
            }
            return true;
        }
        if store_id(&active_page).is_some() && primary(ui, "Add this store extension", accent) {
            self.review_chrome(ui.ctx(), active_page, None);
            return true;
        }
        if self.row(ui, "external-link", "Browse Chrome Web Store", "") {
            self.open(
                "https://chromewebstore.google.com/category/extensions".into(),
                false,
            );
            return true;
        }
        hint(
            ui,
            "On a listing, use Add to Browserust in the address bar. You can also paste the link below.",
        );
        let m = &mut self.chrome;
        let input = ui.add(
            TextEdit::singleline(&mut m.link)
                .hint_text("Store link, extension ID, CRX or ZIP URL")
                .char_limit(4096)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 8)),
        );
        let direct = primary(ui, "Download and review", accent)
            || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
        if direct {
            let raw = m.link.trim().to_owned();
            self.review_chrome(ui.ctx(), raw, None);
            return true;
        }
        if self.row(ui, "folder-open", "Choose a Chrome package", "CRX / ZIP")
            && let Some(file) = rfd::FileDialog::new()
                .add_filter("Chrome extension", &["crx", "zip"])
                .pick_file()
        {
            self.review_chrome(ui.ctx(), String::new(), Some(file));
            return true;
        }
        if self
            .chrome
            .items
            .iter()
            .any(|(name, _)| name.to_lowercase().contains("ublock origin lite"))
        {
            hint(ui, "uBlock Origin Lite is installed.");
        } else if self.row(ui, "shield-check", "Get uBlock Origin Lite", "Publisher") {
            self.review_chrome(ui.ctx(), URL.into(), None);
            return true;
        }
        if self.row(ui, "refresh-ccw", "Refresh installed extensions", "") {
            self.chrome.refresh_list();
            self.addons.manage = false;
            ui.ctx().request_repaint();
            return true;
        }
        hint(
            ui,
            "WebView2 runs compatible Manifest V3 extensions. Some toolbar actions, browser APIs and sign-ins require Chrome.",
        );
        ui.separator();
        false
    }
}

impl Manager {
    #[cfg(feature = "screenshots")]
    pub fn preview(&mut self) {
        self.action = None;
    }
    pub fn refresh_list(&mut self) {
        if self.action.is_none() && self.busy.is_none() {
            self.action = Some(Action::List);
            if self.pending.is_none() && self.loading.is_none() {
                self.note.clear();
            }
        }
    }
    pub fn store_started(&self) -> bool {
        !self.source.is_empty()
    }

    /// Explicit opt-in checks use a disposable profile.
    pub fn exercise(&mut self, step: u8, root: &Path) -> Checked<bool> {
        if self.busy.is_some() || self.action.is_some() || self.loading.is_some() {
            return Ok(false);
        }
        if self.pending.is_none() && !self.note.is_empty() && !self.note.starts_with("Done.") {
            eprintln!("{}", self.note);
            return Err("WebView2 operation failed");
        }
        match step {
            27 => {
                let data = addons::download_limit(URL, Some(HASH), LIMIT)?;
                let review = unpack(root, data)?;
                println!("Reviewed {} {}", review.name, review.access);
                self.action = Some(Action::Add(review));
            }
            28 | 30 | 33 => self.action = Some(Action::List),
            32 => {
                let review = self
                    .pending
                    .take()
                    .ok_or("Download failed to produce a review")?;
                let file = root.join("Downloads").join(format!("{}.crx", review.name));
                let data = fs::read(&file).map_err(|_| "Missing downloaded CRX")?;
                verify_crx(&data, Some("eimadpbcbfnmbkopoojfekhnkhdbieeh"))?;
                println!("Verified signed {} on disk in Downloads", review.name);
                fs::remove_file(file).map_err(|_| "Could not remove disposable download")?;
                self.note.clear();
                self.action = Some(Action::Add(review));
            }
            34 => {
                let ext = self
                    .items
                    .iter()
                    .find(|(name, _)| name.contains("Dark Reader"))
                    .ok_or("Missing Dark Reader")?;
                let mut enabled = windows::core::BOOL::default();
                let mut id = PWSTR::null();
                unsafe {
                    ext.1
                        .IsEnabled(&mut enabled)
                        .map_err(|_| "Extension status unavailable")?;
                    ext.1.Id(&mut id).map_err(|_| "No extension ID")?;
                }
                if !enabled.as_bool() || take_pwstr(id) != "eimadpbcbfnmbkopoojfekhnkhdbieeh" {
                    return Err("Dark Reader ID or activation mismatch");
                }
                println!("WebView2 reports the original store ID and enabled state.");
            }
            29 => {
                let ext = self
                    .items
                    .iter()
                    .find(|(name, _)| name.contains("uBlock"))
                    .ok_or("Missing uBlock Origin Lite")?;
                let mut enabled = windows::core::BOOL::default();
                unsafe {
                    ext.1
                        .IsEnabled(&mut enabled)
                        .map_err(|_| "Missing uBlock Origin Lite state")?;
                }
                if !enabled.as_bool() {
                    return Err("uBlock Origin Lite was disabled");
                }
                self.action = Some(Action::Remove(ext.1.clone()));
            }
            31 => {
                if self.items.iter().any(|(name, _)| name.contains("uBlock")) {
                    return Err("Extension was not removed");
                }
            }
            _ => return Err("Invalid check"),
        }
        Ok(true)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extension_links_are_bound_to_listing_ids() {
        let url =
            format!("https://chromewebstore.google.com/detail/ublock-origin-lite/{UBOL_ID}?hl=en");
        assert_eq!(store_id(&url).as_deref(), Some(UBOL_ID));
        for suffix in ["reviews", "support", "related"] {
            let deep = format!(
                "https://chromewebstore.google.com/detail/example/{UBOL_ID}/{suffix}?hl=en"
            );
            assert_eq!(store_id(&deep).as_deref(), Some(UBOL_ID));
        }
        assert_eq!(
            store_id(&format!(
                "https://chrome.google.com/webstore/detail/{UBOL_ID}"
            ))
            .as_deref(),
            Some(UBOL_ID)
        );
        assert!(store_id(&url.replace("google.com", "google.com.example.org")).is_none());
        assert!(store_id(&url.replace("https:", "http:")).is_none());
        assert!(store_id(&url.replace(UBOL_ID, "fake")).is_none());
        assert!(verify_crx(b"Cr24fake", None).is_err());
    }
    #[test]
    #[ignore = "downloads a real public signed Chrome Web Store extension"]
    fn real_signed_store_package() {
        let dir = tempfile::tempdir().unwrap();
        let id = "eimadpbcbfnmbkopoojfekhnkhdbieeh";
        let (mut bytes, expected) = get_package(id).unwrap();
        let review = prepare(dir.path(), &bytes, expected.as_deref()).unwrap();
        assert_eq!(review.store.as_deref(), Some(id));
        assert!(
            review.name.to_lowercase().contains("dark reader"),
            "{}",
            review.name
        );
        assert!(verify_crx(&bytes, Some(UBOL_ID)).is_err());
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        assert!(verify_crx(&bytes, Some(id)).is_err());
    }
    #[test]
    fn validate_windows_archive_names() {
        for bad in [
            "../escape",
            "a/b/..",
            "/a",
            "d:/a",
            "nul.txt",
            "AUX",
            "a/file:stream",
            "a./foo",
            "folder/COM1.js",
            "a//b",
        ] {
            assert!(!safe(bad), "{bad}");
        }
        assert!(safe("content/comp/code.js"));
    }
    #[test]
    fn review_extracts_sites_and_cleans_cancelled_files() {
        let tmp = tempfile::tempdir().unwrap();
        let v = unpack(
            tmp.path(),
            include_bytes!("../extensions/clear-links.zip").to_vec(),
        )
        .unwrap();
        assert!(!v.access.is_empty());
        let folder = v.stage.path().to_owned();
        assert!(folder.join("manifest.json").exists());
        drop(v);
        assert!(!folder.exists());
    }
}
