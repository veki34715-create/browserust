//! The only input here is the snapshot compiled by build.rs. Never load an
//! engine binary or JavaScript supplied by a page or downloaded at runtime.
use adblock::{Engine, request::Request};
use flate2::read::ZlibDecoder;
use std::{borrow::Cow, io::Read, sync::LazyLock};

pub(super) fn unpack(data: &[u8]) -> Vec<u8> {
    // Inflate directly into a single, exactly sized allocation. read_to_end
    // repeatedly grows the buffer and can hold two large copies at a time.
    let (size, compressed) = data.split_at(4);
    let mut buffer = vec![0; u32::from_le_bytes(size.try_into().unwrap()) as usize];
    let mut decoder = ZlibDecoder::new(compressed);
    decoder
        .read_exact(&mut buffer)
        .expect("bundled filter data");
    assert_eq!(decoder.read(&mut [0]).expect("end of filter data"), 0);
    buffer
}

thread_local! {
    // All the WebViews use one UI thread. The start page doesn't need this.
    static ENGINE: Engine = {
        let data = unpack(include_bytes!(concat!(env!("OUT_DIR"), "/easylist.z")));
        let mut engine = Engine::default();
        // SAFETY: the owned Vec holds the immutable snapshot from this build.
        // No other owner, mutable reference or external mapping exists.
        unsafe { engine.deserialize_from_owner(data) }.expect("engine compiled with this build");
        engine
    };
}

pub(super) fn matches(uri: &str, source: &str, kind: &str, method: &str) -> bool {
    let Ok(request) = Request::new(uri, source, kind, method) else {
        return false;
    };
    ENGINE.with(|engine| engine.check_network_request(&request).should_block())
}

const HIDE: &str = "{display:none!important}\n";

// Retain just the ready-to-use stylesheet. Bundled simple selectors contain
// neither commas nor braces, so exceptions can be filtered from that copy.
static DEFAULT_CSS: LazyLock<String> = LazyLock::new(|| {
    let source = String::from_utf8(unpack(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/generic.z"
    ))))
    .unwrap();
    groups(source.lines(), source.len())
});

fn groups<'a>(selectors: impl Iterator<Item = &'a str>, size: usize) -> String {
    let mut css = String::with_capacity(size + 3000);
    for (n, selector) in selectors.enumerate() {
        if n != 0 {
            if n % 128 == 0 {
                css.push_str(HIDE);
            } else {
                css.push(',');
            }
        }
        css.push_str(selector);
    }
    if !css.is_empty() {
        css.push_str(HIDE);
    }
    css
}

fn generic_css(exceptions: &std::collections::HashSet<String>) -> Cow<'static, str> {
    if exceptions.is_empty() {
        return Cow::Borrowed(&DEFAULT_CSS);
    }
    let selectors = DEFAULT_CSS
        .split_terminator(HIDE)
        .flat_map(|group| group.split(','))
        .filter(|s| !exceptions.contains(*s));
    Cow::Owned(groups(selectors, DEFAULT_CSS.len()))
}

pub(super) fn css(url: &str) -> Cow<'static, str> {
    let page = ENGINE.with(|engine| engine.url_cosmetic_resources(url));
    let mut css = if page.generichide {
        Cow::Borrowed("")
    } else {
        generic_css(&page.exceptions)
    };
    // Only validated CSS hide selectors, no procedural actions or scriptlets.
    // Isolate each complex selector so an unsupported one can't void a group.
    for selector in page.hide_selectors {
        if !selector.contains(['{', '}']) {
            let sheet = css.to_mut();
            sheet.push_str(&selector);
            sheet.push_str(HIDE);
        }
    }
    css
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn types_sites_and_exceptions() {
        let news = "https://news.example.org/";
        assert!(matches(
            "https://news.example.org/prebid.js",
            news,
            "script",
            "GET"
        ));
        assert!(!matches(
            "https://news.example.org/prebid.js",
            news,
            "image",
            "GET"
        ));
        assert!(!matches(
            "https://prebid.org/prebid.js",
            "https://prebid.org/",
            "script",
            "GET"
        ));
        assert!(matches(
            "https://dist.example.net/prebid-wrapper.js",
            news,
            "script",
            "GET"
        ));
        assert!(!matches(
            "https://news.example.org/prebid-wrapper.js",
            news,
            "script",
            "GET"
        ));
        assert!(matches(
            "https://news.example.org/ad.php?zone=1",
            news,
            "popup",
            "GET"
        ));
        assert!(!matches(
            "https://news.example.org/login",
            news,
            "popup",
            "GET"
        ));
    }

    #[test]
    fn generic_rules_share_one_sheet_and_preserve_filtered_groups() {
        let sheet = generic_css(&Default::default());
        assert!(matches!(sheet, Cow::Borrowed(_)));
        let retained = generic_css(&[".not-in-the-bundled-list".into()].into());
        assert_eq!(sheet, retained);
        let source = String::from_utf8(unpack(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/generic.z"
        ))))
        .unwrap();
        let skipped: std::collections::HashSet<_> =
            source.lines().step_by(23).map(String::from).collect();
        let filtered = generic_css(&skipped);
        assert!(
            filtered
                .split_terminator(HIDE)
                .flat_map(|group| group.split(','))
                .eq(source.lines().filter(|s| !skipped.contains(*s)))
        );
    }

    #[test]
    fn site_rules_do_not_cross_domains() {
        let youtube = css("https://www.youtube.com/watch?v=abc");
        let lookalike = css("https://youtube.com.example.org/");
        assert!(youtube.contains("yt-overlay-product-sticker"));
        assert!(!lookalike.contains("yt-overlay-product-sticker"));
        assert!(lookalike.contains(".ad-slot--inline"));
        assert!(
            !generic_css(&[".ad-slot--inline".into()].into())
                .split([',', '{'])
                .any(|s| s == ".ad-slot--inline")
        );
    }
}
