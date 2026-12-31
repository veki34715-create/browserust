use serde::{Deserialize, Serialize};
use std::{io, path::Path};
use url::Url;

pub const SEARCH: [(&str, &str); 5] = [
    ("DuckDuckGo", "https://duckduckgo.com/"),
    ("Google", "https://www.google.com/search"),
    ("Brave", "https://search.brave.com/search"),
    ("Bing", "https://www.bing.com/search"),
    ("Ecosia", "https://www.ecosia.org/search"),
];

pub fn allowed(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
pub fn resolve(raw: &str, engine: usize) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.chars().any(char::is_control) {
        return None;
    }
    let host = s.split(['/', '?', '#']).next()?;
    let explicit = s
        .split_once("://")
        .is_some_and(|(prefix, _)| !prefix.contains(char::is_whitespace));
    let local = host.split(':').next() == Some("localhost")
        || host.starts_with("127.")
        || host.starts_with("[::1]");
    if !explicit && (s.starts_with("//") || host.contains('@') && !s.contains(' ')) {
        return None;
    }
    let operator = [
        "site:",
        "filetype:",
        "inurl:",
        "intitle:",
        "related:",
        "define:",
    ]
    .iter()
    .any(|op| s.starts_with(op));
    if explicit
        || (!operator
            && !s.contains(char::is_whitespace)
            && (local || host.contains('.') || host.starts_with('[')))
    {
        let candidate = if explicit {
            s.to_owned()
        } else {
            format!("{}://{s}", if local { "http" } else { "https" })
        };
        return allowed(&candidate).then(|| Url::parse(&candidate).unwrap().to_string());
    }
    if Url::parse(s).is_ok() && !operator {
        return None;
    }
    let mut u = Url::parse(SEARCH.get(engine)?.1).ok()?;
    u.query_pairs_mut().append_pair("q", s);
    Some(u.into())
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Link {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub photo: String,
    pub name: String,
    pub url: String,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct TabGroup {
    pub name: String,
    pub pages: Vec<Link>,
}
pub fn defaults() -> Vec<Link> {
    [
        ("YouTube", "https://www.youtube.com/"),
        ("GitHub", "https://github.com/"),
        ("Reddit", "https://www.reddit.com/"),
        ("Spotify", "https://open.spotify.com/"),
        ("Wikipedia", "https://www.wikipedia.org/"),
    ]
    .into_iter()
    .map(|(name, url)| Link {
        photo: String::new(),
        name: name.into(),
        url: url.into(),
    })
    .collect()
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub prefs: crate::settings::Prefs,
    pub layout: crate::personal::LayoutOptions,
    pub previous: Vec<String>,
    pub previous_index: usize,
    pub installed: Vec<crate::addons::Item>,
    pub themes: crate::themes::Library,
    pub protection: crate::blocker::Protection,
    pub keep_running: bool,
    /// Set when the user explicitly chooses to keep loaded tabs or schedule unloading.
    pub retain_background: bool,
    pub limit_background: bool,
    pub groups: Vec<TabGroup>,
    pub bookmarks: Vec<String>,
    pub history: Vec<String>,
    pub session: Vec<String>,
    pub restore: bool,
    pub light: bool,
    pub search: usize,
    pub forget: bool,
    pub economy: bool,
    /// Opt out of WebView2's lower memory target on loaded foreground pages.
    pub standard_page_memory: bool,
    pub reading: Vec<String>,
    pub names: std::collections::BTreeMap<String, String>,
    pub shortcuts: Option<Vec<Link>>,
    pub pins: Vec<String>,
    pub selected: usize,
    pub bar: bool,
    pub vertical: bool,
    pub rail_collapsed: bool,
    pub rail_width: u16,
    pub scene: usize,
    pub plain: bool,
    pub dim: u8,
    pub clean_home: bool,
    pub show_more_tools: bool,
    pub disable_motion: bool,
    pub hide_labels: bool,
    pub rotate_scenes: bool,
    pub aliases: std::collections::BTreeMap<String, String>,
    pub twelve: bool,
    pub hide_clock: bool,
    pub hide_links: bool,
    pub deny_permissions: bool,
    pub autofill: bool,
    pub disable_scripts: bool,
    // Preserve the cookie store selected by earlier installations.
    pub extensions: bool,
    pub disable_chrome: bool,
    pub developer_folders: Option<bool>,
    pub custom_wall: bool,
    pub home: String,
    pub no_suggestions: bool,
    pub idle_minutes: u32,
    pub accent: usize,
    pub folders: std::collections::BTreeMap<String, String>,
    pub zoom: i32,
}
impl Profile {
    pub fn web_folder(&self) -> &'static str {
        if cfg!(windows) && self.extensions {
            "web-extensions"
        } else {
            "web"
        }
    }
    pub fn sleep_on_switch(&self) -> bool {
        !self.retain_background
            && !self.keep_running
            && !self.limit_background
            && self.idle_minutes == 0
            && !self.economy
    }
    pub fn normalize(&mut self) {
        self.prefs.normalize();
        if self.search >= SEARCH.len() {
            self.search = 0
        }
        if !(50..=250).contains(&self.zoom) {
            self.zoom = 100
        }
        let shortcuts = self.shortcuts.get_or_insert_with(defaults);
        shortcuts.retain(|v| allowed(&v.url));
        if !(172..=350).contains(&self.rail_width) {
            self.rail_width = 210;
        }
        self.dim = self.dim.min(70);
        for group in &mut self.groups {
            let mut seen = std::collections::HashSet::new();
            group
                .pages
                .retain(|l| allowed(&l.url) && seen.insert(l.url.clone()));
        }
        self.groups.retain(|g| !g.pages.is_empty());
        for list in [
            &mut self.bookmarks,
            &mut self.history,
            &mut self.session,
            &mut self.previous,
            &mut self.reading,
            &mut self.pins,
        ] {
            list.retain(|s| allowed(s))
        }
        self.history.truncate(self.prefs.history);
        let saved: std::collections::HashSet<_> = self.bookmarks.iter().collect();
        self.aliases.retain(|k, _| saved.contains(k));
        self.folders.retain(|k, _| saved.contains(k));
        self.names.retain(|k, _| {
            saved.contains(k) || self.history.contains(k) || self.reading.contains(k)
        });
        if !allowed(&self.home) {
            self.home.clear()
        }
    }
    pub fn page_name<'a>(&'a self, url: &str) -> Option<&'a String> {
        self.aliases.get(url).or_else(|| self.names.get(url))
    }
    pub fn remove_bookmark(&mut self, u: &str) {
        self.bookmarks.retain(|x| x != u);
        self.aliases.remove(u);
        self.folders.remove(u);
        self.forget_unused_title(u);
    }
    pub fn remove_reading(&mut self, u: &str) {
        self.reading.retain(|x| x != u);
        self.forget_unused_title(u);
    }
    pub fn forget_unused_title(&mut self, u: &str) {
        if !self
            .history
            .iter()
            .chain(&self.reading)
            .chain(&self.bookmarks)
            .any(|s| s == u)
        {
            self.names.remove(u);
        }
    }
    pub fn forget_url(&mut self, s: &str) {
        self.history.retain(|a| a != s);
        self.forget_unused_title(s);
    }
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.names
            .retain(|u, _| self.bookmarks.contains(u) || self.reading.contains(u));
    }
    pub fn import(&mut self, raw: &str) -> usize {
        let doc = scraper::Html::parse_document(raw);
        let links = scraper::Selector::parse("a[href]").unwrap();
        let mut existing: std::collections::HashSet<String> =
            self.bookmarks.iter().cloned().collect();
        let mut n = 0;
        for a in doc.select(&links).take(10000) {
            let url = a.attr("href").unwrap();
            if !allowed(url) || url.len() > 8192 || !existing.insert(url.to_string()) {
                continue;
            }
            let name: String = a
                .text()
                .collect::<String>()
                .trim()
                .chars()
                .take(120)
                .collect();
            self.bookmarks.push(url.into());
            if !name.is_empty() {
                self.aliases.insert(url.into(), name);
            }
            n += 1;
        }
        n
    }
    pub fn export(&self) -> String {
        fn esc(s: &str) -> String {
            s.replace('&', "&amp;")
                .replace('"', "&quot;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        }
        let mut out = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
        );
        for u in &self.bookmarks {
            out.push_str(&format!(
                "<DT><A HREF=\"{}\">{}</A>\n",
                esc(u),
                esc(self.page_name(u).unwrap_or(u))
            ))
        }
        out.push_str("</DL><p>\n");
        out
    }
    pub fn visit(&mut self, s: &str) {
        if self.forget || !allowed(s) {
            return;
        }
        self.history.retain(|v| v != s);
        self.history.insert(0, s.into());
        while self.history.len() > self.prefs.history {
            let last = self.history.pop().unwrap();
            self.forget_url(&last)
        }
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        {
            use io::Write;
            let mut writer = io::BufWriter::new(f.as_file_mut());
            serde_json::to_writer(&mut writer, self)?;
            writer.flush()?;
        }
        f.persist(path)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address() {
        assert_eq!(
            resolve(" rust-lang.org ", 0).unwrap(),
            "https://rust-lang.org/"
        );
        assert_eq!(
            resolve("localhost:9000/x", 0).unwrap(),
            "http://localhost:9000/x"
        );
    }
    #[test]
    fn reject() {
        for s in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://person:pw@host.com",
            "data:text/html,test",
            "",
        ] {
            assert!(resolve(s, 0).is_none(), "{s}")
        }
    }
    #[test]
    fn search() {
        assert_eq!(
            resolve("a & b", 0).unwrap(),
            "https://duckduckgo.com/?q=a+%26+b"
        )
    }
    #[test]
    fn history() {
        let mut p = Profile::default();
        for i in 0..505 {
            p.visit(&format!("https://example.com/{i}"))
        }
        p.visit("https://example.com/7");
        p.forget = true;
        p.visit("https://secret.com");
        assert_eq!(p.history.len(), 500);
        assert!(p.history[0].ends_with("/7"))
    }
    #[test]
    fn legacy_profile() {
        let mut p: Profile =
            serde_json::from_str(r#"{"search":27,"bookmarks":["https://a.com","file:///tmp/x"]}"#)
                .unwrap();
        p.normalize();
        assert_eq!(p.bookmarks, ["https://a.com"]);
        assert_eq!(p.search, 0);
        assert_eq!(p.zoom, 100);
        assert_eq!(p.shortcuts.unwrap().len(), 5);
    }
    #[test]
    fn exchange() {
        let mut p = Profile::default();
        assert_eq!(p.import(r#"<a href="javascript:alert(1)">bad</a><a href='https://a.b/?q=a&amp;b=2'>A &amp; B</a>"#),1);
        let mut other = Profile::default();
        assert_eq!(other.import(&p.export()), 1);
        assert_eq!(other.import(&p.export()), 0);
        assert_eq!(p.aliases, other.aliases);
    }
    #[test]
    fn clear_titles() {
        let mut p = Profile::default();
        p.names.insert("https://a.b".into(), "Example".into());
        p.visit("https://a.b");
        p.clear_history();
        assert!(p.names.is_empty());
    }
    #[test]
    fn search_contains_dot() {
        assert_eq!(
            resolve("site:rust-lang.org", 0).as_deref(),
            Some("https://duckduckgo.com/?q=site%3Arust-lang.org")
        );
        assert_eq!(
            resolve("youtube.com/@example", 0).as_deref(),
            Some("https://youtube.com/@example")
        );
        assert!(
            resolve("site:example.com rust", 1)
                .unwrap()
                .contains("google.com/search")
        );
        assert!(
            resolve("rust-lang.org news", 0)
                .unwrap()
                .contains("duckduckgo.com")
        );
    }
    #[test]
    fn storage() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("profile");
        let mut p = Profile::default();
        p.save(&f).unwrap();
        p.visit("https://example.com");
        p.save(&f).unwrap();
        let saved: Profile = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
        assert_eq!(p.history, saved.history)
    }
}
