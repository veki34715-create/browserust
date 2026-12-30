# Browserust content filtering

Open the shield to check **Block ads and trackers**. Protection applies across websites by default. A domain in a blocklist usually identifies a server that supplies ads to many websites. A site can also send ads from its own servers, so Browserust checks individual requests and page elements.

If an ad slips through, you can enter its server name under **Custom rules** and choose **Block domain**. That blocks subdomains too. Avoid adding the host that serves the article or video itself. If a site breaks, turn off **Protect this site** and reload. The exception applies to that exact top-level host. Changes to requests already sent and player data already processed require a reload.

## What runs locally

- Windows uses WebView2 interception and [adblock-rust](https://github.com/brave/adblock-rust) to match the URL, page origin, request type and HTTP method. With an empty exception list, it also applies early page filtering at document creation, including in frames. With exceptions, the browser checks each top-level page before applying its page filters.
- Linux and macOS use WebKit's content rule engine for the supported network subset. If the installed WebKit rejects the expanded list, the shield reports that the built-in network rules are active instead.
- All platforms filter known advertising pop-ups. With page JavaScript enabled, Browserust also applies CSS selectors for common advertising elements and the current site. The browser does not execute scripts from a filter list.
- On YouTube, Browserust filters known ad endpoints, removes recognized ad fields from initial and subsequent player responses when available, hides promoted placements and clicks visible, enabled Skip buttons during an ad. It leaves normal streams, captions, volume, speed and position alone. Some unskippable ads, promotions embedded in videos and new ad formats can still appear.
- Lists are bundled at build time. Browserust does not contact a list provider during browsing. Lists only change when the browser is updated. The blocker does not store a request log.

## Maintaining the list

[The EasyList authors](https://easylist.to/) publish the [EasyList snapshot](https://easylist.to/easylist/easylist.txt). The original snapshot is kept in [easylist.txt](../src/blocker/easylist.txt). Its SHA-256 is `0ce6521b0a570aea9ad5d70288a5003ed41ff98656e3c4f0a8e53da994c5579a`. To refresh, review the upstream changes and replace the snapshot, update this digest and [attribution](../assets/EASYLIST-LICENSE.txt), then rebuild. The compiled data is distributed under [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). The [AdAway notice](../assets/ADAWAY-LICENSE.txt) covers the domain list. The [MPL 2.0 engine](../assets/ADBLOCK-LICENSE.txt) is unmodified and its [source is available on crates.io](https://crates.io/crates/adblock/0.14.0).

Run `cargo test --release --locked` and `cargo run --release --locked -- --smoke-test`. With Playwright and its Chromium installed, run `node tools/check-youtube.cjs` for isolated, simulated page and player tests. These tests do not measure a live site's ad rate.
