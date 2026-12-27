use serde::{Deserialize, Serialize};
use std::{io, path::Path};
use url::Url;

pub const SEARCH: [(&str, &str); 3] = [
    ("DuckDuckGo", "https://duckduckgo.com/"),
    ("Google", "https://www.google.com/search"),
    ("Brave", "https://search.brave.com/search"),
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
    let explicit = s.contains("://") && !host.contains(' ');
    let local = host.split(':').next() == Some("localhost")
        || host.starts_with("127.")
        || host.starts_with("[::1]");
    if explicit || (!host.contains(' ') && (local || host.contains('.') || host.starts_with('['))) {
        let candidate = if explicit {
            s.to_owned()
        } else {
            format!("{}://{s}", if local { "http" } else { "https" })
        };
        return allowed(&candidate).then(|| Url::parse(&candidate).unwrap().to_string());
    }
    if Url::parse(s).is_ok() {
        return None;
    }
    let mut u = Url::parse(SEARCH.get(engine)?.1).ok()?;
    u.query_pairs_mut().append_pair("q", s);
    Some(u.into())
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub bookmarks: Vec<String>,
    pub history: Vec<String>,
    pub session: Vec<String>,
    pub restore: bool,
    pub light: bool,
    pub search: usize,
    pub forget: bool,
    pub economy: bool,
}
impl Profile {
    pub fn visit(&mut self, s: &str) {
        if self.forget || !allowed(s) {
            return;
        }
        self.history.retain(|v| v != s);
        self.history.insert(0, s.into());
        self.history.truncate(500)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        serde_json::to_writer(&mut f, self)?;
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
