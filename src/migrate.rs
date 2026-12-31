//! User-initiated local migration. Only allow-listed settings and ordinary web URLs
//! cross the boundary. Never open login databases, session stores or cookie jars.
use super::*;
use panels::{hint, primary, section};
use serde_json::Value;
use settings::block;
use std::collections::HashSet;
use std::io::Read;
use std::path::Path;
type Result<T> = std::result::Result<T, &'static str>;
const MAX: u64 = 24 * 1024 * 1024;
const INVALID: &str =
    "No supported data found. Choose an exported file or an individual browser profile folder.";
#[derive(Default)]
struct Options {
    home: Option<String>,
    bar: Option<bool>,
    pages: Vec<String>,
    startup: Option<u8>,
    search: Option<usize>,
    light: Option<bool>,
    zoom: Option<i32>,
    suggest: Option<bool>,
}
impl Options {
    fn any(&self) -> bool {
        self.home.is_some()
            || self.bar.is_some()
            || !self.pages.is_empty()
            || self.startup.is_some()
            || self.search.is_some()
            || self.light.is_some()
            || self.zoom.is_some()
            || self.suggest.is_some()
    }
    fn apply(self, d: &mut Profile) {
        if let Some(home) = self.home {
            d.home = home
        }
        if let Some(bar) = self.bar {
            d.bar = bar
        }
        if !self.pages.is_empty() {
            d.prefs.pages = self.pages;
        }
        if let Some(start) = self.startup {
            d.prefs.startup = start
        }
        if let Some(search) = self.search {
            d.search = search
        }
        if let Some(light) = self.light {
            d.light = light;
            d.themes.active = None
        }
        if let Some(zoom) = self.zoom {
            d.zoom = zoom
        }
        if let Some(suggest) = self.suggest {
            d.no_suggestions = !suggest
        }
    }
    fn summary(&self) -> String {
        [
            (self.home.is_some(), "home page"),
            (self.bar.is_some(), "bookmarks bar"),
            (!self.pages.is_empty(), "startup URLs"),
            (self.startup.is_some(), "startup behavior"),
            (self.search.is_some(), "search engine"),
            (self.light.is_some(), "color mode"),
            (self.zoom.is_some(), "zoom"),
            (self.suggest.is_some(), "suggestions"),
        ]
        .into_iter()
        .filter_map(|(on, s)| on.then_some(s))
        .collect::<Vec<_>>()
        .join(", ")
    }
}
#[derive(Default)]
struct Batch {
    bookmarks: Vec<(String, String, String)>,
    history: Vec<(String, String)>,
    tabs: Vec<(String, String)>,
    options: Options,
    skipped: usize,
    warning: String,
}
fn safe(s: &str) -> bool {
    s.len() <= 8192 && !s.chars().any(char::is_control) && allowed(s)
}
fn title(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect()
}
fn string<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}
fn read(p: &Path) -> Result<String> {
    let f = std::fs::File::open(p).map_err(|_| "Could not open the selected file.")?;
    if !f.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX) {
        return Err("Choose a regular file under 24 MiB.");
    }
    let mut text = String::new();
    f.take(MAX + 1)
        .read_to_string(&mut text)
        .map_err(|_| "Choose a UTF-8 export.")?;
    if text.len() > MAX as usize {
        return Err(INVALID);
    }
    Ok(text)
}
fn json(p: &Path) -> Result<Value> {
    serde_json::from_str(read(p)?.trim_start_matches('\u{feff}'))
        .map_err(|_| "Invalid JSON export.")
}
fn engine(s: &str) -> Option<usize> {
    let raw = s.to_lowercase();
    SEARCH
        .iter()
        .position(|(n, _)| raw.contains(&n.to_lowercase()))
}
impl Batch {
    fn add_tab(&mut self, url: &str, name: &str) {
        if safe(url) && self.tabs.len() < 500 {
            self.tabs.push((url.into(), title(name)))
        } else {
            self.skipped += 1
        }
    }
    fn bookmark(&mut self, url: &str, name: &str, folder: &str) {
        if safe(url) && self.bookmarks.len() < 10000 {
            self.bookmarks
                .push((url.into(), title(name), title(folder)))
        } else {
            self.skipped += 1
        }
    }
    fn tree(&mut self, v: &Value, folder: &str) {
        let u = string(v, "url");
        if !u.is_empty() {
            self.bookmark(u, string(v, "name"), folder)
        }
        if let Some(kids) = v.get("children").and_then(Value::as_array) {
            let label = title(string(v, "name"));
            let next = if folder.is_empty() {
                label
            } else {
                title(&format!("{folder} / {label}"))
            };
            for child in kids {
                self.tree(child, &next)
            }
        }
    }
    fn prefs(&mut self, v: &Value) {
        let o = &mut self.options;
        o.home = v
            .get("homepage")
            .and_then(Value::as_str)
            .filter(|s| safe(s))
            .map(String::from);
        o.bar = v
            .pointer("/bookmark_bar/show_on_all_tabs")
            .and_then(Value::as_bool);
        o.suggest = v
            .get("search")
            .and_then(|x| x.get("suggest_enabled"))
            .and_then(Value::as_bool);
        o.search = v
            .pointer("/default_search_provider_data/template_url_data/short_name")
            .and_then(Value::as_str)
            .and_then(engine);
        if let Some(list) = v.pointer("/session/startup_urls").and_then(Value::as_array) {
            o.pages = list
                .iter()
                .filter_map(Value::as_str)
                .filter(|s| safe(s))
                .take(32)
                .map(String::from)
                .collect()
        }
        o.startup = match v
            .pointer("/session/restore_on_startup")
            .and_then(Value::as_i64)
        {
            Some(1) => Some(1),
            Some(5) => Some(2),
            Some(4) if !o.pages.is_empty() => Some(3),
            _ => None,
        }
    }
    fn firefox(&mut self, raw: &str) {
        for line in raw.lines() {
            let Some((name, value)) = line
                .trim()
                .strip_prefix("user_pref(")
                .and_then(|l| l.strip_suffix(");"))
                .and_then(|v| v.split_once(','))
            else {
                continue;
            };
            let o = &mut self.options;
            let raw = value.trim();
            match name.trim_matches('"') {
                "browser.startup.homepage" => {
                    if let Ok(s) = serde_json::from_str::<String>(raw) {
                        o.pages = s
                            .split('|')
                            .filter(|s| safe(s))
                            .take(32)
                            .map(String::from)
                            .collect();
                        o.home = o.pages.first().cloned()
                    }
                }
                "browser.startup.page" => {
                    o.startup = match raw {
                        "3" => Some(1),
                        "1" => Some(3),
                        "0" => Some(2),
                        _ => None,
                    }
                }
                "browser.toolbars.bookmarks.visibility" => o.bar = Some(raw == "\"always\""),
                "browser.search.suggest.enabled" => o.suggest = raw.parse().ok(),
                "browser.search.defaultenginename" => o.search = engine(raw),
                _ => {}
            }
        }
        if self.options.startup == Some(3) && self.options.pages.is_empty() {
            self.options.startup = None
        }
    }
    fn db(&mut self, path: &Path, ff: bool) -> rusqlite::Result<()> {
        use rusqlite::{Connection, OpenFlags};
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        db.busy_timeout(Duration::from_millis(450))?;
        db.execute_batch("PRAGMA query_only=ON;PRAGMA trusted_schema=OFF;")?;
        if ff {
            let mut stmt=db.prepare("SELECT substr(p.url,1,8193),substr(COALESCE(b.title,p.title,''),1,120),substr(COALESCE(f.title,''),1,120) FROM moz_bookmarks b JOIN moz_places p ON p.id=b.fk LEFT JOIN moz_bookmarks f ON f.id=b.parent WHERE b.type=1 LIMIT 10000")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                self.bookmark(
                    row.get_ref(0)?.as_str()?,
                    row.get_ref(1)?.as_str()?,
                    row.get_ref(2)?.as_str()?,
                )
            }
        }
        let mut stmt=db.prepare(if ff{"SELECT substr(url,1,8193),substr(coalesce(title,''),1,120) FROM moz_places WHERE last_visit_date>0 ORDER BY last_visit_date DESC LIMIT 10000"}else{"SELECT substr(url,1,8193),substr(coalesce(title,''),1,120) FROM urls WHERE last_visit_time>0 ORDER BY last_visit_time DESC LIMIT 10000"})?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let s: String = row.get(0)?;
            if safe(&s) {
                self.history.push((s, row.get(1)?))
            } else {
                self.skipped += 1
            }
        }
        Ok(())
    }
    fn folder(&mut self, p: &Path) {
        if p.join("Bookmarks").is_file() {
            if let Ok(v) = json(&p.join("Bookmarks")) {
                if let Some(roots) = v.get("roots").and_then(Value::as_object) {
                    for root in roots.values() {
                        self.tree(root, "")
                    }
                }
            } else {
                self.warning.push_str("Bookmarks unavailable. ")
            }
        }
        if let Ok(v) = json(&p.join("Preferences")) {
            self.prefs(&v)
        }
        if let Ok(s) = read(&p.join("prefs.js")) {
            self.firefox(&s)
        }
        for (f, ff) in [("places.sqlite", true), ("History", false)] {
            if p.join(f).is_file() && self.db(&p.join(f), ff).is_err() {
                self.warning.push_str(
                    "Some data was locked or unreadable. Close the other browser and retry. ",
                )
            }
        }
    }
    fn file(&mut self, p: &Path, tabs: bool) -> Result<()> {
        let raw = read(p)?;
        let raw = raw.trim_start_matches('\u{feff}').trim();
        if raw.starts_with('<') {
            let mut profile = Profile::default();
            profile.import(raw);
            for u in &profile.bookmarks {
                let name = profile.page_name(u).map(String::as_str).unwrap_or("");
                if tabs {
                    self.add_tab(u, name)
                } else {
                    self.bookmark(u, name, "")
                }
            }
        } else if raw.starts_with(['[', '{']) {
            let v: Value = serde_json::from_str(raw).map_err(|_| INVALID)?;
            if let Some(roots) = v.get("roots").and_then(Value::as_object) {
                for root in roots.values() {
                    self.tree(root, "")
                }
            } else if v.get("bookmarks").is_some() && v.get("history").is_some() {
                let mut profile: Profile = serde_json::from_value(v).map_err(|_| INVALID)?;
                profile.normalize();
                for u in profile.bookmarks.iter().take(10000) {
                    self.bookmark(
                        u,
                        profile.page_name(u).map(String::as_str).unwrap_or(""),
                        profile.folders.get(u).map(String::as_str).unwrap_or(""),
                    )
                }
                for u in profile
                    .pins
                    .iter()
                    .chain(&profile.previous)
                    .chain(&profile.session)
                {
                    self.add_tab(u, "")
                }
                self.history = profile
                    .history
                    .into_iter()
                    .filter(|s| safe(s))
                    .take(10000)
                    .map(|u| (u, String::new()))
                    .collect();
                self.options = Options {
                    home: Some(profile.home),
                    bar: Some(profile.bar),
                    pages: profile.prefs.pages,
                    startup: Some(profile.prefs.startup),
                    search: Some(profile.search),
                    light: Some(profile.light),
                    zoom: Some(profile.zoom),
                    suggest: Some(!profile.no_suggestions),
                };
            } else if let Some(list) = v
                .as_array()
                .or_else(|| v.get("tabs").and_then(Value::as_array))
            {
                for a in list {
                    if a.get("incognito").and_then(Value::as_bool) == Some(true) {
                        continue;
                    }
                    self.add_tab(
                        a.as_str().unwrap_or_else(|| string(a, "url")),
                        string(a, "title"),
                    )
                }
            } else {
                self.prefs(&v)
            }
        } else {
            for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
                let (u, n) = line.split_once(" | ").unwrap_or((line, ""));
                self.add_tab(u.trim(), n)
            }
        }
        Ok(())
    }
    fn load(p: &Path, tabs: bool) -> Result<Self> {
        let mut batch = Self::default();
        if p.is_dir() {
            batch.folder(p)
        } else {
            batch.file(p, tabs)?
        }
        if batch.bookmarks.is_empty()
            && batch.history.is_empty()
            && batch.tabs.is_empty()
            && !batch.options.any()
        {
            return Err(if batch.warning.is_empty() {
                INVALID
            } else {
                "Profile unavailable. Close the other browser or use an export."
            });
        }
        Ok(batch)
    }
}

#[derive(Default)]
pub struct Migration {
    worker: Option<Receiver<Result<Batch>>>,
    preview: Option<Batch>,
    source: String,
    status: String,
    choices: [bool; 4],
    paste: String,
    profiles: Option<Vec<(String, PathBuf)>>,
}
impl Migration {
    pub fn poll(&mut self, c: &Context) {
        let Some(w) = &self.worker else { return };
        match w.try_recv() {
            Err(TryRecvError::Empty) => {
                c.request_repaint_after(Duration::from_millis(150));
                return;
            }
            Err(_) => self.status = "Import interrupted.".into(),
            Ok(Err(message)) => self.status = message.into(),
            Ok(Ok(batch)) => {
                self.choices = [
                    !batch.bookmarks.is_empty(),
                    !batch.tabs.is_empty(),
                    false,
                    false,
                ];
                self.preview = Some(batch);
            }
        }
        self.worker = None;
    }
    fn start(&mut self, path: PathBuf, name: String, tabs: bool) {
        self.source = name;
        self.status.clear();
        self.preview = None;
        let (tx, rx) = channel();
        self.worker = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(Batch::load(&path, tabs));
        });
    }
}
fn discover() -> Vec<(String, PathBuf)> {
    let Some(base) = directories::BaseDirs::new() else {
        return vec![];
    };
    let mut list = vec![];
    let local = base.data_local_dir();
    let roaming = base.data_dir();
    let mut roots = vec![];
    if cfg!(windows) {
        for (name, folder) in [
            ("Chrome", "Google/Chrome"),
            ("Edge", "Microsoft/Edge"),
            ("Brave", "BraveSoftware/Brave-Browser"),
            ("Vivaldi", "Vivaldi"),
            ("Chromium", "Chromium"),
            ("Arc", "TheBrowserCompany/Arc"),
        ] {
            roots.push((name, local.join(folder).join("User Data")))
        }
        for (name, folder) in [
            ("Firefox", "Mozilla/Firefox/Profiles"),
            ("Firefox • Waterfox", "Waterfox/Profiles"),
            ("Zen", "zen/Profiles"),
            ("Opera", "Opera Software/Opera Stable"),
            ("Opera GX", "Opera Software/Opera GX Stable"),
        ] {
            roots.push((name, roaming.join(folder)))
        }
    } else if cfg!(target_os = "macos") {
        for (name, folder) in [
            ("Chrome", "Google/Chrome"),
            ("Edge", "Microsoft Edge"),
            ("Brave", "BraveSoftware/Brave-Browser"),
            ("Chromium", "Chromium"),
            ("Vivaldi", "Vivaldi"),
            ("Opera", "com.operasoftware.Opera"),
            ("Firefox", "Firefox/Profiles"),
            ("Arc", "Arc/User Data"),
            ("Zen", "zen/Profiles"),
        ] {
            roots.push((name, local.join(folder)))
        }
    } else {
        for (name, folder) in [
            ("Chrome", "google-chrome"),
            ("Brave", "BraveSoftware/Brave-Browser"),
            ("Edge", "microsoft-edge"),
            ("Vivaldi", "vivaldi"),
            ("Chromium", "chromium"),
            ("Opera", "opera"),
        ] {
            roots.push((name, base.config_dir().join(folder)))
        }
        for folder in [
            ".mozilla/firefox",
            "snap/firefox/common/.mozilla/firefox",
            ".var/app/org.mozilla.firefox/.mozilla/firefox",
        ] {
            roots.push(("Firefox", base.home_dir().join(folder)))
        }
    }
    for (name, root) in roots {
        let mut dirs = vec![root.clone()];
        if let Ok(entries) = std::fs::read_dir(&root) {
            dirs.extend(entries.flatten().take(128).map(|e| e.path()))
        }
        for dir in dirs {
            if ["places.sqlite", "Bookmarks", "Preferences"]
                .iter()
                .any(|f| dir.join(f).is_file())
            {
                let profile = dir.file_name().unwrap_or_default().to_string_lossy();
                list.push((format!("{name}  ·  {profile}"), dir));
            }
        }
    }
    list.sort();
    list
}
impl Browser {
    fn import_selected(&mut self, b: Batch, [books, tabs, hist, opt]: [bool; 4]) {
        let mut added = 0;
        let mut opened = 0;
        let mut visited = 0;
        let mut seen: HashSet<_> = self.data.bookmarks.iter().cloned().collect();
        if books {
            for (u, n, f) in b.bookmarks {
                if seen.insert(u.clone()) {
                    if !n.is_empty() {
                        self.data.aliases.insert(u.clone(), n);
                    }
                    if !f.is_empty() {
                        self.data.folders.insert(u.clone(), f);
                    }
                    self.data.bookmarks.push(u);
                    added += 1;
                }
            }
        }
        if hist {
            let max = self.data.prefs.history;
            let mut seen: HashSet<_> = self.data.history.iter().cloned().collect();
            for (u, n) in b.history {
                if self.data.history.len() >= max {
                    break;
                }
                if seen.insert(u.clone()) {
                    if !n.is_empty() {
                        self.data.names.entry(u.clone()).or_insert(n);
                    }
                    self.data.history.push(u);
                    visited += 1;
                }
            }
        }
        if opt {
            b.options.apply(&mut self.data);
            self.scratch.clone_from(&self.data.home);
        }
        if tabs {
            let mut seen: HashSet<_> = self
                .tabs
                .iter()
                .filter(|t| !t.private)
                .map(|t| t.url.clone())
                .collect();
            for (u, n) in b.tabs {
                if seen.insert(u.clone()) {
                    self.next += 1;
                    self.tabs.push(Tab {
                        id: self.next,
                        url: u,
                        title: n,
                        zoom: self.data.zoom,
                        inactive: Some(Instant::now()),
                        ..Default::default()
                    });
                    opened += 1;
                }
            }
        }
        self.dirty = true;
        self.migration.status = format!(
            "Added {added} bookmarks, {opened} tabs and {visited} history items. Existing links were kept.{}",
            if opt { " Preferences applied." } else { "" }
        );
    }
    pub fn migration_page(&mut self, ui: &mut Ui, t: art::Theme) {
        if self.fresh || self.path.is_none() {
            ui.label("Reopen Browserust with a writable regular profile before importing.");
            return;
        }
        if self.migration.worker.is_some() {
            ui.spinner();
            ui.label("Reading local data…");
            return;
        }
        if let Some(b) = &self.migration.preview {
            let mut apply = false;
            let mut cancel = false;
            block(ui, t, |ui| {
                section(ui, &format!("Review  ·  {}", self.migration.source));
                if !b.warning.is_empty() {
                    ui.label(&b.warning);
                }
                for (i, (label, count)) in [
                    ("Bookmarks", b.bookmarks.len()),
                    ("Background tabs", b.tabs.len()),
                    ("Recent history", b.history.len()),
                    ("Compatible preferences", b.options.any() as usize),
                ]
                .iter()
                .enumerate()
                {
                    if *count > 0 {
                        let text = if i < 3 {
                            format!("{label}   ·   {count}")
                        } else {
                            label.to_string()
                        };
                        toggle(ui, t, &text, &mut self.migration.choices[i]);
                        if i == 3 {
                            hint(ui, &b.options.summary())
                        }
                    }
                }
                if !b.history.is_empty() {
                    hint(
                        ui,
                        &format!(
                            "Space for {} more history links. Change the limit under Advanced.",
                            self.data
                                .prefs
                                .history
                                .saturating_sub(self.data.history.len())
                        ),
                    )
                }
                hint(
                    ui,
                    "New links are merged without replacing existing bookmarks. Tabs stay unloaded until selected. Selected preferences overwrite the corresponding settings.",
                );
                if b.skipped > 0 {
                    hint(
                        ui,
                        &format!(
                            "{} invalid, unsupported or excess entries skipped.",
                            b.skipped
                        ),
                    )
                }
                ui.horizontal_wrapped(|ui| {
                    cancel = ui.button("Cancel").clicked();
                    if self.migration.choices.contains(&true) {
                        apply = primary(ui, "Import selected", t.accent)
                    }
                });
            });
            if apply {
                let data = self.migration.preview.take().unwrap();
                self.import_selected(data, self.migration.choices)
            }
            if cancel {
                self.migration.preview = None
            }
            return;
        }
        if !self.migration.status.is_empty() {
            ui.label(&self.migration.status);
            ui.add_space(12.);
        }
        block(ui, t, |ui| {
            section(ui, "From this computer");
            hint(
                ui,
                "Close the source browser for the most complete snapshot. Choose a Chrome, Edge, Brave, Firefox or compatible profile. Review everything before importing.",
            );
            if primary(ui, "Find browser profiles", t.accent) {
                self.migration.profiles = Some(discover())
            }
            if let Some(profiles) = self.migration.profiles.clone() {
                if profiles.is_empty() {
                    hint(
                        ui,
                        "No profiles detected. Select a folder or use an export below.",
                    )
                }
                for (label, path) in profiles {
                    if self.row(ui, "globe", &label, "Review") {
                        self.migration.start(path, label, false);
                        break;
                    }
                }
            }
            if self.row(ui, "folder-open", "Choose a profile folder", "Browse")
                && let Some(path) = rfd::FileDialog::new().pick_folder()
            {
                self.migration.start(path, "Browser profile".into(), false)
            }
        });
        block(ui, t, |ui| {
            section(ui, "From a file");
            hint(
                ui,
                "Use a bookmarks HTML export from Safari or another browser. For open tabs, bookmark all tabs in a separate folder and export, or use a tab list. Only HTTP and HTTPS links are accepted.",
            );
            if self.row(ui, "external-link", "Get the tab export helper", "Guide") {
                self.open(
                    "https://github.com/veki34715-create/browserust/blob/main/docs/migration.md"
                        .into(),
                    false,
                )
            }
            for (label, kind, ext, tabs) in [
                (
                    "Bookmarks or settings",
                    "HTML / JSON",
                    &["html", "htm", "json"][..],
                    false,
                ),
                (
                    "Open tabs",
                    "TXT / JSON / HTML",
                    &["txt", "json", "html", "htm"][..],
                    true,
                ),
            ] {
                if self.row(ui, "file-down", label, kind)
                    && let Some(p) = rfd::FileDialog::new().add_filter(kind, ext).pick_file()
                {
                    self.migration.start(p, label.into(), tabs)
                }
            }
            CollapsingHeader::new("Paste tab links").show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.migration.paste)
                        .char_limit(512000)
                        .hint_text("One URL per line")
                        .desired_width(f32::INFINITY),
                );
                if ui.button("Review links").clicked() {
                    let mut b = Batch::default();
                    for line in self.migration.paste.lines() {
                        let (url, n) = line.split_once(" | ").unwrap_or((line, ""));
                        b.add_tab(url.trim(), n)
                    }
                    if b.tabs.is_empty() {
                        self.migration.status = "No web addresses found.".into()
                    } else {
                        self.migration.paste.clear();
                        self.migration.source = "Pasted links".into();
                        self.migration.preview = Some(b);
                        self.migration.choices = [false, true, false, false];
                    }
                }
            });
        });
        block(ui, t, |ui| {
            section(ui, "Saved sign-ins");
            hint(
                ui,
                "Export passwords as a CSV in your old browser, then unlock the local vault and choose Import CSV. Browserust never copies active login sessions. Sign in again where required.",
            );
            if self.row(ui, "lock-keyhole", "Open password vault", "CSV") {
                self.panel(Panel::Vault)
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;
    #[test]
    fn chromium_preview_and_merge_preserve_existing_data() {
        let dir = tempdir().unwrap();
        let p = dir.path();
        fs::write(p.join("Bookmarks"),r#"{"roots":{"bookmark_bar":{"name":"Work","children":[{"name":"Rust","url":"https://rust.test/"},{"url":"javascript:oops"},{"url":"file:///local"},{"url":"https://user:pass@bad.test/"}]}}}"#).unwrap();
        fs::write(p.join("Preferences"),r#"{"homepage":"https://home.test","session":{"restore_on_startup":4,"startup_urls":["http://a.test","file:///local"]},"bookmark_bar":{"show_on_all_tabs":true},"credential_service_enabled":true}"#).unwrap();
        let db = rusqlite::Connection::open(p.join("History")).unwrap();
        db.execute_batch("CREATE TABLE urls(url,title,last_visit_time);INSERT INTO urls VALUES ('https://recent.test','Title',2),('chrome://settings','Settings',1);").unwrap();
        drop(db);
        let load = || Batch::load(p, false).unwrap();
        let b = load();
        assert_eq!(b.skipped, 4);
        assert_eq!(b.bookmarks.len(), 1);
        assert_eq!(b.history.len(), 1);
        let mut browser = Browser::new(&Context::default(), p.into(), false);
        browser.import_selected(b, [true, false, false, false]);
        assert!(browser.data.history.is_empty());
        assert!(!browser.data.bar);
        browser
            .data
            .aliases
            .insert("https://rust.test/".into(), "Original".into());
        browser.import_selected(load(), [true, true, true, true]);
        assert!(browser.data.bar);
        assert_eq!(browser.data.aliases["https://rust.test/"], "Original");
        assert_eq!(browser.data.folders["https://rust.test/"], "Work");
        assert_eq!(browser.data.bookmarks.len(), 1);
        assert_eq!(browser.data.history, ["https://recent.test"]);
        assert_eq!(browser.data.prefs.pages, ["http://a.test"]);
        assert_eq!(browser.data.prefs.startup, 3);
    }
    #[test]
    fn firefox_places_and_preferences_are_read_only() {
        let d = tempdir().unwrap();
        let p = d.path().join("places.sqlite");
        let db = rusqlite::Connection::open(&p).unwrap();
        db.execute_batch("CREATE TABLE moz_places(id,url,title,last_visit_date);CREATE TABLE moz_bookmarks(id,type,parent,fk,title);INSERT INTO moz_places VALUES(5,'https://place.test','Site',12);INSERT INTO moz_bookmarks VALUES(1,2,0,NULL,'Saved'),(2,1,1,5,NULL);").unwrap();
        drop(db);
        let before = fs::read(&p).unwrap();
        fs::write(d.path().join("prefs.js"),"user_pref(\"browser.startup.page\", 3);\nuser_pref(\"browser.search.suggest.enabled\", false);\n").unwrap();
        let b = Batch::load(d.path(), false).unwrap();
        assert_eq!(b.history.len(), 1);
        assert_eq!(b.bookmarks[0].2, "Saved");
        assert_eq!(b.options.startup, Some(1));
        assert_eq!(b.options.suggest, Some(false));
        assert_eq!(before, fs::read(p).unwrap())
    }
    #[test]
    fn portable_tabs_exclude_private_and_unsafe_addresses() {
        let d = tempdir().unwrap();
        let p = d.path().join("tabs.json");
        for (content, n) in [
            (
                r#"{"tabs":[{"url":"https://good.test","title":"A"},{"url":"https://private.test","incognito":true},{"url":"data:ex"}]}"#,
                1,
            ),
            (
                "https://first.test | First\nhttps://second.test\njavascript:no",
                2,
            ),
            (
                r#"<a href="https://a.test/">Saved</a><a href="file:///not">Local</a>"#,
                1,
            ),
        ] {
            fs::write(&p, content).unwrap();
            let b = Batch::load(&p, true).unwrap();
            assert_eq!(b.tabs.len(), n);
            let mut browser = Browser::new(&Context::default(), d.path().into(), false);
            let current = browser.active;
            let old = browser.tabs.len();
            browser.import_selected(b, [false, true, false, false]);
            browser.import_selected(Batch::load(&p, true).unwrap(), [false, true, false, false]);
            assert_eq!(browser.active, current);
            assert_eq!(browser.tabs.len(), old + n);
            assert!(browser.tabs.iter().all(|t| t.view.is_none()));
        }
    }
}
