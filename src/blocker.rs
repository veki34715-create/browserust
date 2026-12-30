//! Local native network, popup and page filtering. No request log or runtime list fetch.
mod easylist;
use egui::Context;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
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
#[cfg(windows)]
pub(crate) use windows::early_filter;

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
    "/ads/",
    "/advertscripts/",
    "/adserverjs/",
    "/adserverphp/",
    "/adtech/",
    "/admanager/",
    "/adnetwork/",
    "/adunit/",
    "/adunits/",
    "/adrotator/",
    "/adscripts-v2/",
    "/adchoices/",
    "/adserviceapi/",
    "/adsales/",
    "/advertising/scripts/",
    "/sponsorads/",
    "/dfp/",
    "/adstracking/",
    "/adclicks/",
    "/ad-delivery-api/",
    "/adrequest/",
    "/adloader/",
    "/adserve/",
    "/video-ads/",
    "/videoads/",
    "/preroll/",
    "/pagead2/",
    "/adproxy/",
    "/adimages2/",
    "/adsense/",
    "/adscript/",
    "/adsbygooglejs/",
    "/adzerk/",
    "/adroll/",
    "/adengine/",
    "/adtrack/",
    "/advertisement/",
    "/adsystemjs/",
    "/ad-bidding/",
    "/adserver-api/",
];

// Exact file names only. Do not match e.g. download.js, threads.js or
// text in a redirect/search query. Keep this table shared with WebKit.
const AD_FILES: &[&str] = &[
    "ad.js",
    "ads.js",
    "ads.min.js",
    "adsbygoogle.js",
    "adserver.js",
    "adloader.js",
    "adservice.js",
    "admanager.js",
    "advertisement.js",
    "advertising.js",
    "show_ads.js",
    "adframe.html",
    "adframe.php",
    "ads.xml",
    "adtag.js",
    "adsbygoogle.min.js",
];

// Only ad-specific endpoints. Ordinary player, manifest and video requests
// share YouTube's first-party hosts and must remain available.
const VIDEO_AD_PATHS: &[&str] = &[
    "/api/stats/ads",
    "/get_midroll_info",
    "/youtubei/v1/player/ad_break",
    "/youtubei/v1/feedback/ad_break",
];
pub fn cosmetic(view: &WebView, url: &str, enabled: bool, finished: bool) {
    if !enabled {
        let _ = view.evaluate_script("document.dispatchEvent(new Event('browserust-filter-stop'))");
        return;
    }
    let Ok(parsed) = Url::parse(url) else { return };
    let Some(host) = parsed.host_str() else {
        return;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return;
    }
    // A redirect or another navigation may win the race with evaluation.
    // Send no user preferences to the page, only its own host and selectors.
    let host = serde_json::to_string(host).unwrap();
    let script = include_str!("blocker/layout.js");
    // Serialize the sheet into the final script. Avoid holding a second
    // complete JSON string alongside the script for every navigation.
    let css = finished.then(|| easylist::css(url));
    let mut js =
        Vec::with_capacity(script.len() + host.len() + 128 + css.as_deref().map_or(0, str::len));
    js.extend_from_slice(b"if(location.hostname===");
    js.extend_from_slice(host.as_bytes());
    js.extend_from_slice(b"){(");
    js.extend_from_slice(script.as_bytes());
    js.extend_from_slice(b")(");
    serde_json::to_writer(&mut js, &css).unwrap();
    js.extend_from_slice(b")}");
    let _ = view.evaluate_script(std::str::from_utf8(&js).unwrap());
}

#[cfg(test)]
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
    pub fn blocks_popup(&self, source: &str, target: &str) -> bool {
        if !self.enabled_for(source) {
            return false;
        }
        if easylist::matches(target, source, "popup", "GET") {
            return true;
        }
        domain(target).is_some_and(|host| {
            BUILT_IN
                .lines()
                .chain(self.custom.iter().map(String::as_str))
                .any(|d| {
                    host == d
                        || host
                            .strip_suffix(d)
                            .is_some_and(|prefix| prefix.ends_with('.'))
                })
        })
    }

    pub fn enabled_for(&self, url: &str) -> bool {
        !self.disabled
            && (self.exceptions.is_empty()
                || domain(url).is_none_or(|host| !self.exceptions.contains(&host)))
    }
}

#[derive(Default)]
struct Rules {
    // Borrow bundled hostnames directly from the executable.
    blocked: BTreeSet<Cow<'static, str>>,
    exceptions: BTreeSet<String>,
}

impl Rules {
    fn new(config: &Protection, smoke: bool) -> Self {
        if config.disabled {
            return Self::default();
        }
        let mut blocked: BTreeSet<_> = BUILT_IN
            .lines()
            .map(Cow::Borrowed)
            .chain(
                config
                    .custom
                    .iter()
                    .filter_map(|s| domain(s))
                    .map(Cow::Owned),
            )
            .collect();
        if smoke {
            // Cross-origin script on the same loopback listener.
            blocked.insert(crate::smoke::PROBE_HOST.into());
        }
        Self {
            blocked,
            exceptions: config.exceptions.iter().filter_map(|s| domain(s)).collect(),
        }
    }

    #[cfg(any(windows, test))]
    fn blocks_request(&self, uri: &str, top: &str, kind: &str, method: &str) -> bool {
        let main = kind == "document";
        let source = if main || !(top.starts_with("http://") || top.starts_with("https://")) {
            uri
        } else {
            top
        };
        if self.blocked.is_empty()
            || (!self.exceptions.is_empty()
                && domain(source).is_some_and(|h| self.exceptions.contains(&h)))
        {
            return false;
        }
        self.matches(uri, !main) || easylist::matches(uri, source, kind, method)
    }

    #[cfg(any(windows, test))]
    fn matches(&self, uri: &str, subresource: bool) -> bool {
        let Ok(url) = Url::parse(uri) else {
            return false;
        };
        if !matches!(url.scheme(), "http" | "https") {
            return false;
        }
        if subresource && !self.blocked.is_empty() {
            let path = url.path().to_ascii_lowercase();
            if AD_PATHS.iter().any(|dir| path.contains(dir))
                || path
                    .rsplit_once('/')
                    .is_some_and(|(_, file)| AD_FILES.contains(&file))
                || (url.host_str().is_some_and(|host| {
                    let host = host.trim_end_matches('.');
                    ["youtube.com", "youtube-nocookie.com"].iter().any(|base| {
                        host == *base || host.strip_suffix(base).is_some_and(|s| s.ends_with('.'))
                    })
                }) && VIDEO_AD_PATHS.contains(&path.trim_end_matches('/')))
            {
                return true;
            }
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

    #[cfg(not(windows))]
    pub fn basic_only(&self) -> bool {
        self.engine.basic_only()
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
    fn youtube_ads_do_not_disable_the_player() {
        let rules = Rules::new(&Protection::default(), false);
        for url in [
            "https://ads.youtube.com/ad",
            "https://www.youtube.com/api/stats/ads?video=abcd",
            "https://www.youtube-nocookie.com/get_midroll_info",
            "https://www.youtube.com/pagead/interaction/",
            "https://www.youtube.com/api/stats/ads/foo",
            "https://imasdk.googleapis.com/js/sdkloader/ima3.js",
        ] {
            assert!(rules.matches(url, true), "{url}");
        }
        for url in [
            "https://www.youtube.com/youtubei/v1/player",
            "https://i.ytimg.com/vi/abc/hqdefault.jpg",
            "https://rr1.googlevideo.com/videoplayback?x=/ads/",
            "https://www.youtube.com/watch?v=abc",
            "https://notyoutube.com/get_midroll_info",
        ] {
            assert!(!rules.matches(url, true), "{url}");
        }
    }
    #[test]
    fn shield_applies_to_unknown_publishers_and_respects_controls() {
        let source = "https://fresh-publisher.example.com/article";
        let config = Protection::default();
        let rules = Rules::new(&config, false);
        for (resource, kind) in [
            (
                "https://fresh-publisher.example.com/bid/prebid.js",
                "script",
            ),
            ("https://fresh-publisher.example.com/ADS/widget", "xhr"),
            (
                "https://fresh-publisher.example.com/adframe.html?ab",
                "subdocument",
            ),
            (
                "https://fresh-publisher.example.com/js/ADS.Min.js?v=1",
                "script",
            ),
            ("https://dist.example.net/prebid-wrapper.js", "script"),
        ] {
            assert!(
                rules.blocks_request(resource, source, kind, "GET"),
                "{resource}"
            );
            assert!(!Rules::default().blocks_request(resource, source, kind, "GET"));
        }
        for (resource, kind) in [
            (
                "https://fresh-publisher.example.com/ads/how-it-works",
                "document",
            ),
            (
                "https://fresh-publisher.example.com/assets/threads.js",
                "script",
            ),
            (
                "https://fresh-publisher.example.com/api?q=advertising",
                "xhr",
            ),
            (
                "https://www.youtube.com/youtubei/v1/player?prettyPrint=false",
                "xhr",
            ),
            ("https://rr1.googlevideo.com/videoplayback?itag=22", "media"),
            ("https://www.youtube.com/api/timedtext?v=123", "xhr"),
        ] {
            assert!(
                !rules.blocks_request(resource, source, kind, "GET"),
                "{resource}"
            );
        }
        let popup = "https://example.net/ad.php?zone=1";
        assert!(config.blocks_popup(source, popup));
        assert!(config.blocks_popup(source, "https://ads.doubleclick.net/"));
        assert!(!config.blocks_popup(source, "https://account.example.net/signin"));
        let allowed = Protection {
            exceptions: vec!["fresh-publisher.example.com".into()],
            ..config
        };
        let rules = Rules::new(&allowed, false);
        assert!(!allowed.blocks_popup(source, popup));
        assert!(!rules.blocks_request(
            "https://ads.doubleclick.net/",
            source,
            "subdocument",
            "GET"
        ));
        assert!(!rules.blocks_request(
            "https://fresh-publisher.example.com/prebid.js",
            source,
            "script",
            "GET"
        ));
        assert!(rules.blocks_request(
            "https://fresh-publisher.example.com/prebid.js",
            "https://other.example.com/",
            "script",
            "GET"
        ));
    }

    #[test]
    fn list_is_clean_and_blocks_only_host_boundaries() {
        let rules = Rules::new(&Protection::default(), false);
        assert!(count() > 3500);
        assert_eq!(rules.blocked.len(), count());
        for host in &rules.blocked {
            assert_eq!(domain(host).as_deref(), Some(host.as_ref()));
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
        assert!(
            Rules::new(&Protection::default(), true)
                .domain_hit(&format!("http://{}:9000/", crate::smoke::PROBE_HOST))
        );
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
