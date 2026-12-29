# Browserust extensions

Open the puzzle button. **Get extensions** downloads one of the first four packages below on demand and checks it against the digest bundled with Browserust. The last four are available offline. Review site access and choose **Install extension**. You can also use **Install from link**, **Install from file**, or the puzzle icon next to a downloaded ZIP or XPI. Direct links use HTTPS without your browsing session. These external files undergo structural checks, but Browserust does not authenticate their publisher. An XPI must contain a supported content extension. Store installers and extensions using privileged APIs will not work.

| Extension | Effect | Download |
| --- | --- | --- |
| [Large type](large-type/) | Enlarge article text and list items. | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.1.0/extensions/large-type.zip) |
| [Wide code](wide-code/) | Wrap long lines in code samples. | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.1.0/extensions/wide-code.zip) |
| [Focus ring](focus-ring/) | Highlight keyboard focus with a two-tone outline. | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.1.0/extensions/focus-ring.zip) |
| [Night paper](night-paper/) | Give article pages a dark reading palette. | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.1.0/extensions/night-paper.zip) |
| [Page meter](page-meter/) | Shows your reading progress at the top of a page | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.0.0/extensions/page-meter.zip) |
| [Still](still/) | Reduces page animations and transitions | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.0.0/extensions/still.zip) |
| [Reading room](reading-room/) | Adds space and larger text to articles | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.0.0/extensions/reading-room.zip) |
| [Clear links](clear-links/) | Underlines links and highlights keyboard focus | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.0.0/extensions/clear-links.zip) |

**Install only code you trust.** Scripts share the page's JavaScript environment. They can read what you enter and send data to other sites. Styles can also make network requests. Browserust skips these packages in private tabs. Use the puzzle button to disable or remove an extension. Changes apply when a web view is created, so close and reopen existing tabs to remove previously loaded scripts.

## Create a compatible ZIP

Put `manifest.json` and your files at the archive root. The [Clear links manifest](clear-links/manifest.json) is a working starting point. Browserust supports a subset of Manifest V3 on regular top-level HTTP and HTTPS pages.

- Use `content_scripts` with `matches`, optional `exclude_matches`, and `css` or `js` lists. Match an exact host, `*.example.org` or `*` with a path of `/*`. Schemes can be `http`, `https` or `*`. The special pattern `<all_urls>` covers HTTP and HTTPS here.
- Use `document_end` for DOM changes. JS alone can run at `document_start`. Styles and mixed entries requested at start wait for DOM readiness. The default `document_idle` runs on window load. Site content security policies can block dynamically compiled JavaScript or styles.
- Keep the ZIP and its referenced content within 1 MiB and the archive within 64 files. Install up to 16 packages.
- Store installers, toolbar actions, background workers, browser APIs and isolated worlds are unsupported. The experimental Windows unpacked extension setting uses WebView2 separately.
