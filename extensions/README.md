# Browserust extensions

## Chrome extensions on Windows

The puzzle button opens **Installed extensions**. Browserust reads the installed list from the current profile. Enable, disable or remove an extension here. Choose **Open** under an enabled extension to use its packaged popup, side panel or options page. Cookie Editor opens its manager even when it declares no popup. When a package has multiple pages, separate buttons lead to its other tools. Use **Expand** for a larger workspace and **Back** to return to the list. Switching tabs or leaving the panel closes the extension view.

On Windows, right-click a regular page and choose **Edit Cookies** to open the installed Cookie Editor manager. Choose the domain and cookie, edit the value, then select **Update / Create new**. Reload the page if it only checks cookies at startup. Other enabled tools with an interface appear under **Extensions** in the page menu. Their own site actions stay available in the normal menu. You can also use the puzzle button on sites that provide a custom right-click menu. The **Manage extensions** tab on the right contains the store, installers, gallery and developer settings.

Use **Settings → When Browserust opens → Keep sign-ins** for a persistent profile. **Start fresh** deliberately uses a temporary profile. Returning to your regular profile restores its original extensions. Downloads remain on disk in either mode.

Choose **Manage extensions** to install a package. WebView2 runs compatible Manifest V3 extensions. Browserust preserves the profile selected by older versions, including its site cookies. It never imports logins from other browsers.

1. Visit a Chrome Web Store listing and choose **Add to Browserust** in Browserust's address bar. You can also paste a store detail link or ID in the extension manager. The store's own **Add to Chrome** button is for Chrome.
2. Browserust requests the public CRX3 file directly from Google, checks the store signature and publisher proof and requires the listing ID to match. Signed local CRX3 packages are also supported. The verified archive is unpacked for WebView2 and the manifest receives its public key to retain the original extension ID.
3. Review the source and permissions, then choose **Install extension**. A valid signature does not guarantee safe behavior. Extensions can read pages and send data to other services.
4. Browserust returns to **Installed extensions**. Choose **Open** to start a tool. Extensions with only site scripts run automatically when a matching page loads. Reload affected pages. The installed files live separately from Downloads, so deleting the downloaded archive leaves installed extensions available. Source directories remain on disk after removal. Updates are manual.

**Get uBlock Origin Lite** uses a [publisher release](https://github.com/uBlockOrigin/uBOL-home/releases/tag/2026.1228.1533) with a pinned digest. Classic uBlock Origin needs Manifest V2. The optional **BROWSERUST_TEST_UBOL=1** smoke test installs, checks and removes Lite in a disposable profile. Also set **BROWSERUST_TEST_STORE=1** to verify a signed Dark Reader package in the test Downloads directory and check that its content script runs on a local page. The Windows diagnostic build with the **screenshots** feature also starts a second process using the same temporary profile and checks the extension ID, enabled state and script execution without reinstalling.

**Choose a CRX or Chrome ZIP** accepts a local file. Direct HTTPS ZIP links are also supported. Only use unsigned ZIPs from publishers you trust. Packages may contain one enclosing directory. Limits are 64 MiB downloaded, 256 MiB extracted and 15,000 entries. Choose where to save downloaded Chrome packages. You can click a downloaded CRX in **Ctrl+J** to review it again. The portable gallery uses a separate installer.

Only public, compatible listings can be downloaded. Some store packages require an account, a newer engine, or unavailable browser APIs. A manifest without a packaged interface may rely on toolbar click events that WebView2 cannot send. Dynamic popups, Chrome-specific APIs, sign-in flows and active-tab grants can still differ. The extension panel is disabled in private tabs. Developer folders remain an independent opt-in for trusted unpacked code.

## Portable extensions

Open **Manage extensions**. **Get extensions** downloads one of the first four packages below, checks the digest bundled with Browserust and saves the ZIP to your chosen folder. The last four are available offline. Review site access and choose **Install extension**. You can also use **Install from link**, **Install from file**, or the puzzle icon next to a downloaded ZIP or XPI. Direct links use HTTPS without your browsing session. These external files undergo structural checks, but Browserust does not authenticate their publisher. An XPI must contain a supported content extension. Store installers and extensions using privileged APIs will not work.

| Extension | Effect | Download |
| --- | --- | --- |
| [Large type](large-type/) | Enlarge article text and list items. | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.3.0/extensions/large-type.zip) |
| [Wide code](wide-code/) | Wrap long lines in code samples. | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.3.0/extensions/wide-code.zip) |
| [Focus ring](focus-ring/) | Highlight keyboard focus with a two-tone outline. | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.3.0/extensions/focus-ring.zip) |
| [Night paper](night-paper/) | Give article pages a dark reading palette. | [ZIP](https://raw.githubusercontent.com/veki34715-create/browserust/v2.3.0/extensions/night-paper.zip) |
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
