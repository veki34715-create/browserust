//! Small, portable Manifest V3 content extensions. Read only the explicitly
//! referenced files in memory. Do not unpack paths or expose a native bridge.
use super::*;
use panels::{hint, primary, section};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use std::path::Path;
const MAX: usize = 1024 * 1024;
const ONLINE: [(&str, &str, &str, &str); 4] = [
    (
        "Night paper",
        "Dark backgrounds for articles",
        "night-paper",
        "322ef85f793ee01c35022398eea212f670172ebb4f1f49a22b8d0ceea921a654",
    ),
    (
        "Focus ring",
        "High-contrast keyboard focus",
        "focus-ring",
        "ee553eb03a54eb66bfccf7f0f1f45dad18bee741eb975ad66225022c9c1f198c",
    ),
    (
        "Wide code",
        "Wrap long code samples",
        "wide-code",
        "f33af2bae4b0f05f0495a691d2721ffc233417ae3649fe957360df3e0163f804",
    ),
    (
        "Large type",
        "Enlarge text and list items",
        "large-type",
        "c909a215c2d0280a1dcd59fccb744ebd783a75a03521c3f047511ec7e421d1c5",
    ),
];
const CATALOG: [(&str, &str, &[u8]); 4] = [
    (
        "Page meter",
        "arrow-down-up",
        include_bytes!("../extensions/page-meter.zip"),
    ),
    ("Still", "wind", include_bytes!("../extensions/still.zip")),
    (
        "Reading room",
        "book-open",
        include_bytes!("../extensions/reading-room.zip"),
    ),
    (
        "Clear links",
        "link",
        include_bytes!("../extensions/clear-links.zip"),
    ),
];

#[derive(Serialize, Deserialize, Clone)]
pub struct Item {
    id: String,
    name: String,
    version: String,
    access: String,
    enabled: bool,
}
#[derive(Deserialize)]
struct Manifest {
    manifest_version: u8,
    name: String,
    version: String,
    #[serde(default)]
    description: String,
    content_scripts: Vec<Content>,
    #[serde(flatten)]
    extra: std::collections::BTreeMap<String, serde_json::Value>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Content {
    matches: Vec<String>,
    #[serde(default)]
    js: Vec<String>,
    #[serde(default)]
    css: Vec<String>,
    #[serde(default)]
    run_at: String,
    #[serde(default)]
    all_frames: bool,
    #[serde(default)]
    exclude_matches: Vec<String>,
}
struct Package {
    info: Item,
    description: String,
    script: String,
    bytes: Vec<u8>,
}
#[derive(Default)]
pub struct Manager {
    pub manage: bool,
    pending: Option<Package>,
    transfer: Option<Receiver<Checked<Vec<u8>>>>,
    source: String,
    link: String,
    show_link: bool,
    scripts: Vec<String>,
    message: Option<String>,
    pub revision: u64,
    pub unavailable: Vec<String>,
}
type Checked<T> = Result<T, &'static str>;

fn catalog_url(slug: &str) -> String {
    format!(
        "https://raw.githubusercontent.com/veki34715-create/browserust/v2.4.0/extensions/{slug}.zip"
    )
}
fn download(raw: &str, expected: Option<&str>) -> Checked<Vec<u8>> {
    download_limit(raw, expected, MAX)
}
pub(crate) fn download_limit(raw: &str, expected: Option<&str>, limit: usize) -> Checked<Vec<u8>> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    if !allowed(raw)
        || !raw.starts_with("https://")
        || raw.len() > 4096
        || raw.chars().any(|c| c.is_control())
    {
        return Err("Enter a direct HTTPS link to an extension ZIP.");
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(4)
        .timeout_global(Some(Duration::from_secs(if limit > MAX { 75 } else { 30 })))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut res = agent.get(raw).call().map_err(|error| match error {
        ureq::Error::StatusCode(403 | 401) => {
            "This download requires access. Choose a public publisher package."
        }
        ureq::Error::StatusCode(404) => "Package not found. Check the listing or publisher URL.",
        ureq::Error::StatusCode(429) => "Too many requests. Wait a few minutes before retrying.",
        ureq::Error::Timeout(_) => "The download timed out. Check your connection and retry.",
        _ => "Download failed. Check the URL and try again.",
    })?;
    if res.status() == 204 {
        return Err(
            "No compatible package for this browser. Check WebView2 updates or use a publisher ZIP.",
        );
    }
    if res.status() != 200 {
        return Err("The server did not return an extension file.");
    }
    let bytes = res
        .body_mut()
        .with_config()
        .limit(limit as u64)
        .read_to_vec()
        .map_err(|_| "Download interrupted or exceeds the size limit.")?;
    if expected.is_some_and(|s| id(&bytes) != s) {
        return Err("The download differs from the published package. Installation stopped.");
    }
    Ok(bytes)
}
pub fn archive(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            e.eq_ignore_ascii_case("zip")
                || e.eq_ignore_ascii_case("xpi")
                || (cfg!(windows) && e.eq_ignore_ascii_case("crx"))
        })
}
fn id(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn read(path: &Path) -> Checked<Vec<u8>> {
    let file = std::fs::File::open(path).map_err(|_| "Could not open this ZIP.")?;
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= MAX as u64)
    {
        return Err("Choose a ZIP under 1 MiB.");
    }
    let mut buf = Vec::new();
    file.take((MAX + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| "Could not read the file.")?;
    Ok(buf)
}

fn pattern(raw: &str) -> Checked<String> {
    if raw == "<all_urls>" {
        return Ok("true".into());
    }
    let bad = "Use an HTTP or HTTPS match pattern ending in /*.";
    let (scheme, rest) = raw.split_once("://").ok_or(bad)?;
    let proto = match scheme {
        "*" => "true",
        "http" => "location.protocol==='http:'",
        "https" => "location.protocol==='https:'",
        _ => return Err(bad),
    };
    let host = rest.strip_suffix("/*").ok_or(bad)?;
    let wildcard = host.starts_with("*.");
    if host == "*" {
        return Ok(proto.into());
    }
    let base = host.strip_prefix("*.").unwrap_or(host);
    if base.is_empty()
        || base.len() > 253
        || !base
            .split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    {
        return Err(bad);
    }
    let base = base.to_ascii_lowercase();
    let sub = if wildcard {
        format!("||location.hostname.endsWith('.{base}')")
    } else {
        String::new()
    };
    Ok(format!("({proto}&&(location.hostname==='{base}'{sub}))"))
}

fn names(input: &[String]) -> Checked<String> {
    if input.len() > 64 {
        return Err("Too many match patterns.");
    }
    Ok(input
        .iter()
        .map(|s| pattern(s))
        .collect::<Checked<Vec<_>>>()?
        .join("||"))
}

fn parse(bytes: Vec<u8>) -> Checked<Package> {
    let bad = "Choose a valid extension ZIP with manifest.json at its root.";
    let big = "Extensions are limited to 1 MiB and 64 files.";
    if bytes.len() > MAX {
        return Err(big);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).map_err(|_| bad)?;
    if zip.len() > 64 {
        return Err(big);
    }
    let mut budget = MAX;
    let mut load = |name: &str| -> Checked<String> {
        if name.starts_with('/')
            || name.contains(['\\', ':', '\0'])
            || name.split('/').any(|p| matches!(p, "" | "." | ".."))
        {
            return Err("Invalid file path.");
        }
        let file = zip.by_name(name).map_err(|_| bad)?;
        if !file.is_file() || file.is_symlink() || file.encrypted() || file.size() > budget as u64 {
            return Err(big);
        }
        let mut text = String::new();
        file.take((budget + 1) as u64)
            .read_to_string(&mut text)
            .map_err(|_| bad)?;
        budget = budget.checked_sub(text.len()).ok_or(big)?;
        Ok(text)
    };
    let m: Manifest = serde_json::from_str(&load("manifest.json")?)
        .map_err(|_| "Use a Manifest V3 content extension. Unsupported options cannot run here.")?;
    if m.manifest_version != 3
        || m.content_scripts.is_empty()
        || m.content_scripts.len() > 16
        || m.extra.keys().any(|k| {
            !matches!(
                k.as_str(),
                "icons"
                    | "browser_specific_settings"
                    | "author"
                    | "homepage_url"
                    | "short_name"
                    | "version_name"
                    | "minimum_chrome_version"
            )
        })
    {
        return Err(
            "Only Manifest V3 content scripts and styles are supported. Background services, toolbar actions and privileged APIs are unavailable.",
        );
    }
    if [&m.name, &m.version].iter().any(|s| {
        s.trim().is_empty()
            || s.len() > 96
            || s.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
    }) {
        return Err("Invalid name or version.");
    }
    let mut script = String::new();
    let mut access = std::collections::BTreeSet::new();
    for content in m.content_scripts {
        if content.matches.is_empty()
            || content.all_frames
            || (content.js.is_empty() && content.css.is_empty())
        {
            return Err("Each script needs top-level site matches and a CSS or JS file.");
        }
        let mut condition = names(&content.matches)?;
        access.extend(content.matches);
        if !content.exclude_matches.is_empty() {
            condition = format!("({condition})&&!({})", names(&content.exclude_matches)?);
        }
        let mut code = String::new();
        for name in content.css {
            let css = serde_json::to_string(&load(&name)?).map_err(|_| bad)?;
            code += &format!(
                "{{const style=document.createElement('style');style.textContent={css};(document.head||document.documentElement).appendChild(style);}}\n"
            );
        }
        // Keep extension text out of the guard's syntax. Parse JS only after
        // checking the top frame and matching the current site.
        let mut js = String::new();
        for name in content.js {
            js += &load(&name)?;
            js += "\n;\n";
        }
        let compile = if js.is_empty() {
            String::new()
        } else {
            code += "execute();";
            format!(
                "const execute=Function({});",
                serde_json::to_string(&js).map_err(|_| bad)?
            )
        };
        let timing = match content.run_at.as_str() {
            "document_start" if code == "execute();" => "run();",
            "document_start" | "document_end" => {
                "document.addEventListener('DOMContentLoaded',run,{once:true});"
            }
            "" | "document_idle" => "window.addEventListener('load',run,{once:true});",
            _ => return Err("Unsupported script timing."),
        };
        script += &format!(
            "(()=>{{if(window!==window.top||!['https:','http:'].includes(location.protocol)||!({condition}))return;{compile}const run=()=>{{\n{code}\n}};{timing}}})();\n"
        );
        if script.len() > MAX * 2 {
            return Err(big);
        }
    }
    let info = Item {
        id: id(&bytes),
        name: m.name,
        version: m.version,
        access: access.into_iter().collect::<Vec<_>>().join(", "),
        enabled: true,
    };
    Ok(Package {
        info,
        description: m.description.chars().take(240).collect(),
        script,
        bytes,
    })
}

impl Manager {
    #[cfg(feature = "screenshots")]
    pub fn sample(&mut self) {
        self.manage = true;
        self.review(Ok(CATALOG[0].2.to_vec()));
    }
    #[cfg(feature = "screenshots")]
    pub fn samples() -> Vec<Item> {
        CATALOG
            .iter()
            .take(2)
            .map(|(_, _, bytes)| parse(bytes.to_vec()).unwrap().info)
            .collect()
    }
    pub fn load(root: &Path, data: &Profile, smoke: bool) -> Self {
        let mut manager = Self::default();
        for item in data.installed.iter().filter(|i| i.enabled).take(16) {
            let path = root.join("Addons").join(format!("{}.zip", item.id));
            if item.id.len() == 64
                && item.id.chars().all(|c| c.is_ascii_hexdigit())
                && let Ok(bytes) = read(&path)
                && id(&bytes) == item.id
                && let Ok(package) = parse(bytes)
            {
                manager.scripts.push(package.script);
            } else {
                manager.unavailable.push(item.name.clone());
            }
        }
        if smoke {
            manager
                .scripts
                .push(parse(CATALOG[0].2.to_vec()).expect("bundled script").script);
            manager.scripts.push(
                parse(CATALOG[3].2.to_vec())
                    .expect("bundled extension")
                    .script,
            );
        }
        manager
    }
    pub fn attach<'a>(&self, mut builder: WebViewBuilder<'a>) -> WebViewBuilder<'a> {
        for js in &self.scripts {
            builder = builder.with_initialization_script(js);
        }
        builder
    }
    fn fetch(&mut self, ctx: &Context, url: String, digest: Option<&'static str>) {
        if self.transfer.is_some() {
            return;
        }
        self.message = None;
        self.source = url::Url::parse(&url)
            .ok()
            .and_then(|v| v.host_str().map(String::from))
            .unwrap_or_default();
        let (tx, rx) = channel();
        self.transfer = Some(rx);
        let repaint = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("extension-download".into())
            .spawn(move || {
                let _ = tx.send(download(&url, digest));
                repaint.request_repaint();
            });
        ctx.request_repaint();
    }
    fn review(&mut self, bytes: Checked<Vec<u8>>) {
        self.pending = None;
        self.message = None;
        match bytes.and_then(parse) {
            Ok(p) => self.pending = Some(p),
            Err(msg) => self.message = Some(msg.into()),
        }
    }
}

impl Browser {
    pub fn review_file(&mut self, _ctx: &Context, path: &Path) {
        #[cfg(windows)]
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("crx"))
            || (path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
                && read(path).and_then(parse).is_err())
        {
            self.review_chrome(_ctx, String::new(), Some(path.to_owned()));
            return;
        }
        self.addons.transfer = None;
        self.addons.source = "Local file".into();
        self.addons.review(read(path));
        if self.panel != Panel::Extensions {
            self.panel(Panel::Extensions)
        }
        self.addons.manage = true;
    }
    fn install_addon(&mut self) -> Checked<()> {
        if self.data.installed.len() >= 16 {
            return Err("Remove one of your 16 installed extensions first.");
        }
        let p = self
            .addons
            .pending
            .as_ref()
            .ok_or("Select an extension first.")?;
        if self
            .data
            .installed
            .iter()
            .any(|i| i.id == p.info.id || i.name == p.info.name)
        {
            return Err("Already installed. Remove the old version to replace it.");
        }
        let dir = self.root.join("Addons");
        let err = "Could not save this extension.";
        std::fs::create_dir_all(&dir).map_err(|_| err)?;
        let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(|_| err)?;
        tmp.write_all(&p.bytes).map_err(|_| err)?;
        tmp.persist(dir.join(format!("{}.zip", p.info.id)))
            .map_err(|_| err)?;
        self.data.installed.push(p.info.clone());
        self.refresh_addons();
        self.save_profile();
        Ok(())
    }
    fn refresh_addons(&mut self) {
        let rev = self.addons.revision + 1;
        self.addons = Manager::load(&self.root, &self.data, false);
        self.addons.revision = rev;
        self.addons.message =
            Some("Updated for new tabs. Reopen older tabs to apply changes.".into());
        self.dirty = true;
    }
    pub fn extension_tabs(&mut self, ui: &mut Ui) {
        let t = self.theme();
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
        ui.painter().rect_filled(bar, 10., t.field);
        let width = bar.width() / 2.;
        for (manage, label) in [(false, "Installed extensions"), (true, "Manage extensions")] {
            let at = bar.left_center() + vec2(width * if manage { 1.5 } else { 0.5 }, 0.);
            let area = center(at, width - 5., 32.);
            let hit = ui
                .interact(
                    area,
                    ui.id().with(("extension-tab", manage)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            if hit.clicked() {
                self.addons.manage = manage;
            }
            let selected = self.addons.manage == manage;
            hit.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, label));
            if selected || hit.hovered() || hit.has_focus() {
                ui.painter()
                    .rect_filled(area, 8., if selected { t.accent } else { t.hover });
            }
            text(
                ui.painter(),
                at,
                label,
                bold(13.),
                if selected { ink_on(t.accent) } else { t.fg },
            );
        }
        ui.add_space(6.);
    }

    pub fn addon_tick(&mut self) {
        let Some(rx) = &self.addons.transfer else {
            return;
        };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            r => r.unwrap_or(Err("Download unavailable.")),
        };
        self.addons.transfer = None;
        self.addons.review(result);
        if let Some(p) = self.addons.pending.as_ref() {
            let file = format!("{}.zip", p.info.name.replace(['/', '\\'], "_"));
            let folder = if cfg!(test) || self.smoke.is_some() {
                self.download_folder.clone()
            } else {
                let Some(dir) = downloads::pick_folder(self.download_folder.as_deref(), &file)
                else {
                    self.addons.pending = None;
                    self.addons.message = Some("Download canceled.".into());
                    return;
                };
                Some(dir)
            };
            if let Some(path) = folder
                .as_ref()
                .and_then(|d| downloads::save(d, &file, &p.bytes).ok())
            {
                self.remember_download(path.display().to_string());
                self.addons.message =
                    Some("Package saved. Review access before installing.".into());
            } else {
                self.addons.message =
                    Some("Could not save a copy in this folder. You can still install it.".into());
            }
        }
        if self.panel != Panel::Extensions {
            self.flash("Check Manage extensions for your download");
        }
    }

    pub fn extensions_panel(&mut self, ui: &mut Ui) {
        let t = self.theme();
        if self.fresh {
            hint(
                ui,
                "Start fresh is on. Extensions installed here last only for this session. Choose Keep sign-ins and restart to use your regular profile.",
            );
        }
        if !self.addons.manage {
            self.installed_panel(ui);
            return;
        }
        if self.addons.transfer.is_some() {
            section(ui, "Downloading extension…");
            hint(ui, &self.addons.source);
            if ui.button("Cancel").clicked() {
                self.addons.transfer = None;
            }
            return;
        }
        if let Some(message) = &self.addons.message {
            hint(ui, message)
        }
        if let Some(package) = &self.addons.pending {
            section(ui, "Review extension");
            if !self.addons.source.is_empty() {
                hint(ui, &format!("Source · {}", self.addons.source))
            }
            ui.label(RichText::new(&package.info.name).font(bold(19.)));
            hint(ui, &format!("Version {}", package.info.version));
            ui.label(&package.description);
            section(ui, "Read and change pages on");
            ui.label(&package.info.access);
            hint(
                ui,
                "Extensions can read what you enter and send data to other sites. Only install code you trust. Private tabs are excluded.",
            );
            ui.add_space(10.);
            if primary(ui, "Install extension", t.accent)
                && let Err(e) = self.install_addon()
            {
                self.addons.message = Some(e.into());
            }
            if ui.button("Cancel").clicked() {
                self.addons.pending = None;
                self.addons.message = None;
            }
            return;
        }
        #[cfg(windows)]
        if self.chrome_panel(ui) {
            return;
        }
        section(ui, "Portable extensions");
        if self.row(ui, "link", "Install from link…", "HTTPS") {
            self.addons.show_link = !self.addons.show_link;
        }
        if self.addons.show_link {
            let h = ui.add(
                TextEdit::singleline(&mut self.addons.link)
                    .hint_text(if cfg!(windows) {
                        "Portable ZIP or XPI link"
                    } else {
                        "Direct ZIP or XPI link"
                    })
                    .char_limit(4096)
                    .desired_width(f32::INFINITY),
            );
            if primary(ui, "Download and review", t.accent)
                || (h.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                let url = self.addons.link.trim().to_owned();
                #[cfg(windows)]
                if chrome::store_id(&url).is_some()
                    || url
                        .split('?')
                        .next()
                        .is_some_and(|s| s.to_ascii_lowercase().ends_with(".crx"))
                {
                    self.addons.link.clear();
                    self.addons.show_link = false;
                    self.review_chrome(ui.ctx(), url, None);
                    return;
                }
                self.addons.fetch(ui.ctx(), url, None);
                self.addons.link.clear();
                self.addons.show_link = false;
                return;
            }
        }
        if self.row(
            ui,
            "folder-open",
            "Install from file…",
            if cfg!(windows) {
                "ZIP / CRX / XPI"
            } else {
                "ZIP / XPI"
            },
        ) && let Some(file) = rfd::FileDialog::new()
            .add_filter(
                "Extension",
                if cfg!(windows) {
                    &["zip", "xpi", "crx"][..]
                } else {
                    &["zip", "xpi"][..]
                },
            )
            .pick_file()
        {
            self.review_file(ui.ctx(), &file);
            return;
        }
        section(ui, "Get extensions");
        hint(
            ui,
            "Choose Add to download from GitHub and review site access.",
        );
        for (name, desc, slug, digest) in ONLINE {
            let installed = self.data.installed.iter().any(|v| v.id == digest);
            if self.row(
                ui,
                "puzzle",
                name,
                if installed { "Installed" } else { "Add" },
            ) && !installed
            {
                self.addons.fetch(ui.ctx(), catalog_url(slug), Some(digest));
                return;
            }
            hint(ui, desc);
        }
        section(ui, "Available offline");
        hint(
            ui,
            "Choose an extension to review it. Use the download button to save a ZIP.",
        );
        for (index, (name, glyph, bytes)) in CATALOG.iter().enumerate() {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 68.), Sense::hover());
            let hit = ui
                .interact(
                    Rect::from_min_max(r.min, r.max - vec2(40., 0.)),
                    ui.id().with(("catalog", index)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let p = ui.painter();
            p.rect_filled(
                r,
                12.,
                if hit.hovered() || hit.has_focus() {
                    t.hover
                } else {
                    t.field
                },
            );
            let a = r.left_center() + vec2(25., 0.);
            self.art.icon(
                p,
                glyph,
                a,
                21.,
                if self.data.light { t.fg } else { t.accent },
            );
            left(
                p,
                a + vec2(23., -10.),
                name,
                bold(14.),
                t.fg,
                r.width() - 95.,
            );
            let desc = [
                "Track reading progress",
                "Reduce motion on sites",
                "Increase article spacing",
                "Make links easier to see",
            ][index];
            left(
                p,
                a + vec2(23., 11.),
                desc,
                FontId::proportional(12.),
                t.dim,
                r.width() - 95.,
            );
            if hit.clicked() {
                self.addons.source = "Bundled with Browserust".into();
                self.addons.review(Ok(bytes.to_vec()));
                return;
            }
            if self
                .art
                .button(
                    ui,
                    center(r.right_center() - vec2(22., 0.), 32., 32.),
                    "download",
                    "Download ZIP",
                    17.,
                    t.dim,
                )
                .clicked()
            {
                let file = format!("{name}.zip");
                let Some(folder) = downloads::pick_folder(self.download_folder.as_deref(), &file)
                else {
                    return;
                };
                if let Ok(path) = downloads::save(&folder, &file, bytes) {
                    self.remember_download(path.display().to_string());
                    self.addons.message = Some("ZIP saved.".into());
                } else {
                    self.addons.message = Some("Could not save the ZIP in this folder.".into());
                }
            }
        }
        if self.row(
            ui,
            "external-link",
            "Browse downloadable extensions",
            "GitHub",
        ) {
            self.open(
                "https://github.com/veki34715-create/browserust/tree/main/extensions".into(),
                self.tabs[self.active].private,
            );
        }
        hint(
            ui,
            "Portable packages support Manifest V3 content scripts and styles. Store installers and background services are unavailable in portable mode.",
        );
        #[cfg(windows)]
        self.unpacked_extensions(ui);
    }
    fn installed_panel(&mut self, ui: &mut Ui) {
        let t = self.theme();
        if let Some(message) = &self.addons.message {
            hint(ui, message);
        }
        if (self.addons.pending.is_some() || self.addons.transfer.is_some())
            && self.row(ui, "download", "View extension download", "Manage")
        {
            self.addons.manage = true;
        }
        #[cfg(windows)]
        let chrome = self.installed_chrome(ui);
        #[cfg(not(windows))]
        let chrome = false;
        if self.data.installed.is_empty() && !chrome {
            ui.add_space(18.);
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(54., 54.), Sense::hover());
                ui.painter().circle_filled(r.center(), 26., t.field);
                self.art.icon(ui.painter(), "puzzle", r.center(), 25., t.fg);
                section(ui, "No extensions installed");
                hint(ui, "Add an extension to see it here.");
                ui.add_space(9.);
                if primary(ui, "Manage extensions", t.accent) {
                    self.addons.manage = true;
                }
            });
        }
        if self.data.disable_scripts && !self.data.installed.is_empty() {
            hint(
                ui,
                "Enable JavaScript under Privacy to run portable extensions.",
            )
        }
        if !self.addons.unavailable.is_empty() {
            hint(
                ui,
                "Some packages are missing or changed. Remove and reinstall them.",
            )
        }
        let outdated = self
            .tabs
            .iter()
            .filter(|t| !t.private && t.view.is_some() && t.revision != self.addons.revision)
            .count();
        if outdated > 0 {
            hint(
                ui,
                &format!(
                    "{outdated} older tabs keep their original scripts until closed. Reopening loses unsaved work."
                ),
            );
            if self.row(ui, "refresh-ccw", "Reopen affected tabs", "") {
                for tab in &mut self.tabs {
                    if !tab.private && tab.transfers == 0 && tab.revision != self.addons.revision {
                        tab.sleep();
                    }
                }
                self.panel(Panel::Web);
                return;
            }
        }
        if !self.data.installed.is_empty() {
            section(ui, "Portable extensions");
            for i in 0..self.data.installed.len() {
                let item = &mut self.data.installed[i];
                let changed = ui
                    .push_id(("portable", i), |ui| {
                        toggle(ui, t, &item.name, &mut item.enabled)
                    })
                    .inner;
                let access = item.access.clone();
                let version = item.version.clone();
                if changed {
                    self.refresh_addons();
                    return;
                }
                hint(ui, &access);
                if self.row(ui, "trash-2", "Remove extension", &version) {
                    let item = self.data.installed.remove(i);
                    if item.id.len() == 64 && item.id.chars().all(|c| c.is_ascii_hexdigit()) {
                        let _ = std::fs::remove_file(
                            self.root.join("Addons").join(format!("{}.zip", item.id)),
                        );
                    }
                    self.refresh_addons();
                    return;
                }
                ui.separator();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gallery_packages_match_source_and_permissions() {
        for (name, _, slug, digest) in ONLINE {
            let bytes =
                read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("extensions/{slug}.zip")))
                    .unwrap();
            assert_eq!(id(&bytes), digest);
            let p = parse(bytes).unwrap();
            assert_eq!(p.info.name, name);
            assert_eq!(p.info.access, "<all_urls>");
        }
        assert!(archive("focus.ZIP") && archive("addon.xpi") && !archive("x.zip.exe"));
        for bad in [
            "file:///tmp/test.zip",
            "http://example.org/a",
            "https://user:password@example.org/x",
        ] {
            assert!(download(bad, None).is_err());
        }
    }
    #[test]
    #[ignore = "explicit GitHub download check"]
    fn public_download() {
        let bytes=download("https://raw.githubusercontent.com/veki34715-create/browserust/v2.0.0/extensions/still.zip",Some(&id(CATALOG[1].2))).unwrap();
        assert_eq!(parse(bytes).unwrap().info.name, "Still");
    }
    #[test]
    #[ignore = "requires the published gallery tag"]
    fn public_gallery() {
        for (name, _, slug, digest) in ONLINE {
            let bytes = download(&catalog_url(slug), Some(digest)).unwrap();
            assert_eq!(parse(bytes).unwrap().info.name, name);
        }
    }
    #[test]
    fn manifest_and_access_are_checked() {
        assert!(parse(vec![1, 2, 3]).is_err());
        assert!(pattern("https://*.example.com/*").is_ok());
        for v in [
            "file://*/*",
            "https://bad'host/*",
            "*://*/*/",
            "https://../*",
        ] {
            assert!(pattern(v).is_err());
        }
        for (name, _, bytes) in CATALOG {
            assert_eq!(parse(bytes.to_vec()).unwrap().info.name, name);
        }
    }
    #[test]
    fn download_finishes_with_panel_closed_and_survives_restart_without_archive() {
        let dir = tempfile::tempdir().unwrap();
        let launch = || Browser::new(&Context::default(), dir.path().to_owned(), false);
        let mut b = launch();
        let folder = dir.path().join("Downloads");
        b.download_folder = Some(folder.clone());
        let (tx, rx) = channel();
        b.addons.transfer = Some(rx);
        tx.send(Ok(CATALOG[0].2.to_vec())).unwrap();
        b.addon_tick();
        assert_eq!(b.panel, Panel::Web);
        let path = Path::new(&b.downloads[0]);
        assert_eq!(path.parent(), Some(folder.as_path()));
        assert_eq!(std::fs::read(path).unwrap(), CATALOG[0].2);
        std::fs::remove_file(path).unwrap();
        b.install_addon().unwrap();
        drop(b);
        let mut b = launch();
        assert_eq!(b.data.installed.len(), 1);
        assert_eq!(b.addons.scripts.len(), 1);
        b.data.installed[0].enabled = false;
        b.refresh_addons();
        b.save_profile();
        drop(b);
        let b = launch();
        assert!(!b.data.installed[0].enabled);
        assert!(b.addons.scripts.is_empty());
    }
    #[test]
    fn disabled_or_modified_packages_do_not_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Browser::new(&Context::default(), dir.path().to_owned(), false);
        b.addons.review(Ok(CATALOG[0].2.to_vec()));
        assert!(b.data.installed.is_empty());
        b.install_addon().unwrap();
        assert_eq!(b.addons.scripts.len(), 1);
        b.data.installed[0].enabled = false;
        b.refresh_addons();
        assert!(b.addons.scripts.is_empty());
        b.data.installed[0].enabled = true;
        let file = dir
            .path()
            .join("Addons")
            .join(format!("{}.zip", b.data.installed[0].id));
        std::fs::write(file, CATALOG[2].2).unwrap();
        b.refresh_addons();
        assert!(b.addons.scripts.is_empty());
        assert_eq!(b.addons.unavailable.len(), 1);
    }
}
