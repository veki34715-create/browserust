//! Offline native network policy and static cosmetic rules. No request log or remote list.
use egui::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use url::Url;
use wry::WebView;

#[cfg(any(not(windows), test))]
mod webkit;
#[cfg(not(windows))]
use webkit::Engine;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::Engine;

const BUILT_IN: &str = include_str!("blocker/domains.txt");

// Match complete directory boundaries in subresources, never a search query.
pub(super) const AD_PATHS: &[&str] = &[
    "/pagead/",
    "/gampad/",
    "/adserver/",
    "/adserving/",
    "/adsbygoogle/",
    "/adverts/",
    "/advertisements/",
    "/prebid/",
    "/bannerads/",
    "/ad-banners/",
    "/adslots/",
    "/adservice/",
    "/ad-delivery/",
    "/adimages/",
    "/ad-scripts/",
    "/adscripts/",
    "/adclick/",
    "/adview/",
    "/adframe/",
    "/adsystem/",
];

pub fn cosmetic(view: &WebView, enabled: bool) {
    // No page data, callbacks or mutation polling. CSS covers late-inserted slots.
    let script = if enabled {
        r#"(()=>{
        if(!document.head||document.getElementById('browserust-ad-layout'))return;
        const el=document.createElement('style');el.id='browserust-ad-layout';
        el.textContent='ins.adsbygoogle,[data-ad-slot],[data-ad-client^="ca-pub-"],[id^="div-gpt-ad-"],[id^="google_ads_iframe_"],iframe[src*="doubleclick.net/"],.ad-slot,.ad-banner,.ad-container,.advertisement,.sponsored-ad,.ad-placement,.ad-leaderboard,.ad-unit,.dfp-ad,.taboola-ad,.OUTBRAIN,#ad-banner,#ad-container,ytd-ad-slot-renderer,ytd-promoted-sparkles-web-renderer,ytd-display-ad-renderer,ytd-in-feed-ad-layout-renderer,.ytp-ad-overlay-container{display:none!important}';
        document.head.appendChild(el);
    })()"#
    } else {
        "document.querySelector('style#browserust-ad-layout')?.remove()"
    };
    let _ = view.evaluate_script(script);
}
pub fn count() -> usize {
    BUILT_IN.lines().count()
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Protection {
    pub disabled: bool,
    pub custom: Vec<String>,
    pub exceptions: Vec<String>,
}

/// Allow a pasted URL or host. Never let a wildcard, regex metacharacter,
/// path or credential enter either engine's compiled hostname patterns.
pub fn domain(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty()
        || input.starts_with('/')
        || input.contains(['\\', '\0'])
        || input.chars().any(|c| c.is_ascii_control())
    {
        return None;
    }
    let url = if input.contains("://") {
        Url::parse(input).ok()?
    } else {
        Url::parse(&format!("https://{input}")).ok()?
    };
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let raw = url.host_str()?;
    let host = raw.strip_suffix('.').unwrap_or(raw);
    (host.len() <= 253
        && (host.contains('.') || host == "localhost")
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        }))
    .then(|| host.to_owned())
}

impl Protection {
    pub fn enabled_for(&self, url: &str) -> bool {
        !self.disabled
            && (self.exceptions.is_empty()
                || domain(url).is_none_or(|host| !self.exceptions.contains(&host)))
    }
}

#[derive(Default)]
struct Rules {
    blocked: BTreeSet<String>,
    exceptions: BTreeSet<String>,
}

impl Rules {
    fn new(config: &Protection, smoke: bool) -> Self {
        if config.disabled {
            return Self::default();
        }
        let mut blocked: BTreeSet<_> = BUILT_IN
            .lines()
            .map(String::from)
            .chain(config.custom.iter().filter_map(|s| domain(s)))
            .collect();
        if smoke {
            // The test page uses 127.0.0.1. Its probe script uses a different
            // hostname on the same local listener, with no external DNS.
            blocked.insert("localhost".into());
        }
        Self {
            blocked,
            exceptions: config.exceptions.iter().filter_map(|s| domain(s)).collect(),
        }
    }

    #[cfg(any(windows, test))]
    fn matches(&self, uri: &str, subresource: bool) -> bool {
        let Ok(url) = Url::parse(uri) else {
            return false;
        };
        if !matches!(url.scheme(), "http" | "https") {
            return false;
        }
        if subresource
            && !self.blocked.is_empty()
            && AD_PATHS.iter().any(|dir| url.path().contains(dir))
        {
            return true;
        }
        let Some(mut name) = url.host_str().map(|h| h.trim_end_matches('.')) else {
            return false;
        };
        loop {
            if self.blocked.contains(name) {
                return true;
            }
            match name.split_once('.') {
                Some((_, rest)) => name = rest,
                None => return false,
            }
        }
    }
}

pub struct Blocker {
    engine: Engine,
    smoke: bool,
    error: Option<String>,
}

impl Blocker {
    pub fn new(config: &Protection, root: &Path, _ctx: &Context, smoke: bool) -> Self {
        Self {
            engine: Engine::new(root, Rules::new(config, smoke)),
            smoke,
            error: None,
        }
    }

    pub fn configure(&mut self, config: &Protection) {
        self.engine.configure(Rules::new(config, self.smoke));
        self.error = None;
    }

    pub fn ready(&self) -> bool {
        self.engine.ready()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn update<'a>(
        &mut self,
        ctx: &Context,
        views: impl Iterator<Item = &'a WebView>,
    ) -> Result<(), String> {
        self.engine
            .update(ctx, views)
            .inspect_err(|err| self.error = Some(err.clone()))
    }

    pub fn attach(&self, view: &WebView) -> Result<(), String> {
        if let Some(err) = self.error() {
            return Err(err.to_owned());
        }
        self.engine.attach(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Rules {
        fn domain_hit(&self, uri: &str) -> bool {
            self.matches(uri, false)
        }
    }
    #[test]
    fn path_rules_only_block_ad_resources() {
        let rules = Rules::new(&Protection::default(), false);
        for dir in AD_PATHS {
            let src = format!("https://example.org/static{dir}ad.js");
            assert!(rules.matches(&src, true));
            assert!(!rules.matches(&src, false));
            assert!(!rules.matches(&format!("https://example.org/?q={dir}"), true));
            assert!(!Rules::default().matches(&src, true));
        }
    }
    #[test]
    fn list_is_clean_and_blocks_only_host_boundaries() {
        let rules = Rules::new(&Protection::default(), false);
        assert!(count() > 100);
        assert_eq!(rules.blocked.len(), count());
        for host in &rules.blocked {
            assert_eq!(domain(host).as_ref(), Some(host));
            assert!(rules.domain_hit(&format!("https://{host}/")));
            assert!(rules.domain_hit(&format!("http://cdn.{host}.:8045/tag")));
            assert!(!rules.domain_hit(&format!("https://not-{host}/")));
            assert!(!rules.domain_hit(&format!("https://{host}.example.org/")));
            assert!(!rules.domain_hit(&format!("https://example.org/?return={host}")));
        }
        assert!(rules.domain_hit("https://Stats.G.Doubleclick.NET/"));
        assert!(!rules.domain_hit("https://doubleclick.net:pass@news.example.com/"));
        assert!(!rules.domain_hit("https://www.google.com/search?q=ad"));
        assert!(!rules.domain_hit("http://localhost:9000/"));
        assert!(Rules::new(&Protection::default(), true).domain_hit("http://localhost:9000/"));
    }

    #[test]
    fn rules_are_normalized_and_reject_patterns_and_credentials() {
        assert_eq!(
            domain("  https://BÜCHER.example.:8000/test?q=2  ").as_deref(),
            Some("xn--bcher-kva.example")
        );
        assert_eq!(
            domain("ADS.example.invalid:444/").as_deref(),
            Some("ads.example.invalid")
        );
        for bad in [
            "",
            "*.foo.com",
            "https://foo.com@bar.com/",
            "foo.com|bar",
            "file:///etc",
            "foo..bar",
            ".net",
            "com",
            "example\n.com",
            "/example.com",
            "-host.domain",
            "x_.org",
            "[]",
        ] {
            assert!(domain(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn custom_rules_and_exact_site_exceptions_are_local_preferences() {
        let mut config: Protection = serde_json::from_str("{}").unwrap();
        config.custom.push("ads.example.invalid".into());
        config.exceptions.push("news.example.org".into());
        assert!(!config.enabled_for("https://NEWS.example.org.:998/page"));
        assert!(config.enabled_for("https://other.news.example.org"));
        assert!(config.enabled_for("https://news.example.org.invalid"));
        let rules = Rules::new(&config, false);
        assert!(rules.domain_hit("https://static.ads.example.invalid/x.js"));
        assert!(!rules.domain_hit("https://example.invalid/x.js"));
        assert!(rules.exceptions.contains("news.example.org"));
        config.disabled = true;
        assert!(!config.enabled_for("https://other.example.org"));
        assert!(Rules::new(&config, false).blocked.is_empty());
    }
}
