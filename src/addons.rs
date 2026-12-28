//! Small, portable Manifest V3 content extensions. Read only the explicitly
//! referenced files in memory. Do not unpack paths or expose a native bridge.
use super::*;
use panels::{hint, primary, section};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use std::path::Path;
const MAX: usize = 1024 * 1024;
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
    pending: Option<Package>,
    scripts: Vec<String>,
    message: Option<String>,
    pub revision: u64,
    pub unavailable: Vec<String>,
}
type Checked<T> = Result<T, &'static str>;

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
        self.review(Ok(CATALOG[0].2.to_vec()));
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
    fn review(&mut self, bytes: Checked<Vec<u8>>) {
        self.message = None;
        match bytes.and_then(parse) {
            Ok(p) => self.pending = Some(p),
            Err(msg) => self.message = Some(msg.into()),
        }
    }
}

impl Browser {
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
    pub fn extensions_panel(&mut self, ui: &mut Ui) {
        let t = self.theme();
        if let Some(message) = &self.addons.message {
            hint(ui, message)
        }
        if let Some(package) = &self.addons.pending {
            section(ui, "Review extension");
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
        if self.data.disable_scripts {
            hint(
                ui,
                "Enable JavaScript under Privacy to run these extensions.",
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
                    if !tab.private && tab.revision != self.addons.revision {
                        tab.sleep();
                    }
                }
                self.panel(Panel::Web);
                return;
            }
        }
        if self.row(ui, "folder-open", "Install from ZIP…", "MV3")
            && let Some(file) = rfd::FileDialog::new()
                .add_filter("Content extension", &["zip"])
                .pick_file()
        {
            self.addons.review(read(&file));
            return;
        }
        if !self.data.installed.is_empty() {
            section(ui, "Installed");
            for i in 0..self.data.installed.len() {
                let item = &mut self.data.installed[i];
                let changed = toggle(ui, t, &item.name, &mut item.enabled);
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
        section(ui, "Explore");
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
                && let Some(file) = rfd::FileDialog::new()
                    .set_file_name(format!("{name}.zip"))
                    .save_file()
            {
                self.addons.message = Some(
                    if std::fs::write(file, bytes).is_ok() {
                        "Extension saved."
                    } else {
                        "Could not save extension."
                    }
                    .into(),
                );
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
            "Supports Manifest V3 content scripts and styles. Browser APIs, background workers and store installers are unsupported.",
        );
        #[cfg(windows)]
        self.unpacked_extensions(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
