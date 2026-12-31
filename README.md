# Browserust

Browserust is a desktop browser for Windows, Linux and macOS. Its interface and application logic are written in Rust. It uses the system web engine through Wry, so a new tab can show a full start page without starting a web content process.

[Download 2.4.0](https://github.com/veki34715-create/browserust/releases/tag/v2.4.0) · [Installer checks](https://github.com/veki34715-create/browserust/actions/workflows/build.yml) · [MIT license](LICENSE)

![Browserust 2.0 with a personalized start page](assets/preview.png)

## Install

| System | Installer | Runtime |
| --- | --- | --- |
| Windows x64 | [Setup EXE](https://github.com/veki34715-create/browserust/releases/download/v2.4.0/Browserust-2.4.0-Windows-x64.exe) | WebView2 |
| Ubuntu 24.04 x64 | [Debian package](https://github.com/veki34715-create/browserust/releases/download/v2.4.0/Browserust-2.4.0-Ubuntu24-amd64.deb) | WebKitGTK 4.1 and X11 or XWayland |
| macOS Apple Silicon | [ARM64 PKG](https://github.com/veki34715-create/browserust/releases/download/v2.4.0/Browserust-2.4.0-macOS-arm64.pkg) | WKWebView |
| macOS Intel | [x86_64 PKG](https://github.com/veki34715-create/browserust/releases/download/v2.4.0/Browserust-2.4.0-macOS-x86_64.pkg) | WKWebView |

Close Browserust before installing an update. These installers have no verified publisher signature or Apple notarization. Windows and macOS may warn or block installation. The Mac app has an ad hoc signature. Use the [SHA-256 checksums](https://github.com/veki34715-create/browserust/releases/download/v2.4.0/SHA256SUMS.txt) to check your download.

On Ubuntu, run `sudo apt install ./Browserust-2.4.0-Ubuntu24-amd64.deb` in the download folder.

## What's new in 2.4.0

- **Full-page settings** — Press Ctrl+, (Cmd+, on Mac) to open the searchable Settings tab. Personalize your local profile, choose your startup pages, set a download folder, change text size and tune history, tabs and media in Advanced. No Browserust account required.
- **[Import data](docs/migration.md)** — Review bookmarks, history and compatible settings from another profile. Bring over open tabs with a local export, and import saved sign-ins from a password CSV into your encrypted vault. Sites may require you to sign in again.
- **[Updates](docs/updates.md)** — Install 2.4.0 once if you have an earlier version. From then on Windows checks for signed updates at startup and installs verified replacements automatically where possible. macOS and Ubuntu offer the new installer on launch. Manage startup checks in About Browserust.

![Settings open as a full Browserust tab](assets/settings.png)

## More features

- **Downloads** — Choose the destination folder for each file. The toolbar and Downloads panel show transferred bytes and, when available, the total and percentage. Windows reads live transfer state and Linux uses engine progress events. On Windows choose **Pause**, **Resume**, **Cancel** or **Review** in Downloads. If a security warning appears, review it before closing the tab. Linux also offers **Cancel**. On macOS, the file size is shown as it becomes available, without an estimated total. Use the folder icon beside a finished download to open its location. The × removes a record from the list. The trash button permanently deletes the file after confirmation.
- **Address bar** — Click the address or press Ctrl+L to select it, copy it or type a replacement. Click again to position the caret.
- **Report a problem** — Open Settings to start a public [GitHub issue](https://github.com/veki34715-create/browserust/issues/new). Omit sensitive information.

## Browser features

- **Extension menus on Windows** — Right-click a page to use **Edit Cookies** with Cookie Editor or open another compatible tool under **Extensions**.
- **Content filtering** — The shield adds EasyList rules, site-specific controls and more YouTube filtering. [See how filtering works](docs/filtering.md).

- **Chrome Web Store on Windows** — Open a listing and select **Add to Browserust** in the address bar, or paste its link or extension ID under **Extensions → Manage extensions**. Browserust checks the store and developer signatures, shows the requested permissions and asks before installing. The extension manager also offers uBlock Origin Lite, the Chromium Manifest V3 edition. [Read about compatibility and updates](extensions/README.md).
- **Sign-ins** — In **Settings → When Browserust opens**, choose **Keep sign-ins** to reuse the existing profile, subject to each site's login expiry. **Start fresh** opens a blank temporary profile each launch. In this mode, changes such as bookmarks, passwords, extensions and settings are temporary. Switch back to **Keep sign-ins** and restart to use your original profile. Downloaded files remain on disk. A temporary profile is not a secure erase feature.
- **Personalization** — Use **Customize → Theme designer** for six palettes, individual colors, and theme export/import. **Layout and toolbar** adjusts button order, spacing, address field corners, search field size, opacity, vertical placement, tiles and wallpaper framing.

## Getting started

- **Default browser** — Install Browserust, then open **Settings → Set as default browser**. Confirm the change in your system settings if prompted. Choose Browserust for both HTTP and HTTPS. A link from another app opens in a regular tab in the current window or starts Browserust. Apps using an embedded viewer can ignore this choice.
- **Extensions** — The puzzle button opens **Installed extensions** with controls for installed Chrome and portable extensions. On Windows, select **Open** under an enabled extension to use its popup, side panel or settings. You can also right-click a regular page and choose **Edit Cookies** for Cookie Editor or **Extensions** for other supported tools. Choose **Manage extensions** on the right, then **Add** in the gallery. Browserust downloads the package over HTTPS, verifies its digest, saves a copy in your chosen folder and shows a site access review. Choose **Install extension** to finish. You can also paste a direct HTTPS link, choose a local ZIP or XPI, or use the puzzle icon beside a compatible file in Downloads. The four original extensions remain available offline. Review the [supported Manifest V3 features](extensions/README.md) before installing third-party code. The portable gallery is independent of the Windows Chrome extension manager. Scripts and styles can read or transmit data. Only install extensions you trust. Reopen older tabs after saving your work.
- **Session recovery** — Quitting saves regular tab addresses. Choose **Restore** on the next launch or **Start new session** to forget them. Pinned pages reopen separately. Private tabs, form contents, scroll positions and page navigation stacks are excluded. Finish active downloads before closing the browser.

| Layout and toolbar |
| --- |
| ![Personal layout and custom clock](assets/personal.png) |

## Privacy tools

- **Ad blocker** — The shield is on by default for all sites, including private tabs. It checks requests, rejects known ad pop-ups and hides ad slots even when a page inserts them later. You can block an additional domain, pause filtering for one exact site or turn it off globally. Reload the page after a change. See [how filtering works](docs/filtering.md) for YouTube support and limits.
- **Password vault** — Open **Menu → Password vault**. Create a passphrase of at least 12 characters. Add a login or generate a 24-character password. The vault hides the page while open, reveals a password for up to 15 seconds on request, and locks when you leave it, switch tabs or spend two minutes idle. Save edits before leaving. Use manual entry or import a password CSV. Browserust does not capture site logins, copy vault passwords to the clipboard or inject them into pages.
- **Storage** — The vault stores both login metadata and passwords in a separate encrypted file called `vault.br` beside `profile.json`. It uses [Argon2id](https://www.rfc-editor.org/rfc/rfc9106.html#section-4) with 64 MiB of memory, three passes and four lanes, plus [XChaCha20-Poly1305](https://docs.rs/chacha20poly1305/0.10.1/chacha20poly1305/) with a fresh nonce on each save. Browserust has no sync or recovery service. **Losing the passphrase or the file means losing access.** Check your own OS backup and folder sync settings. A temporary profile is discarded on exit.
- **Network** — No Browserust account, telemetry, remote rule downloads or cloud database. Search suggestions stay local. Searches go to your selected provider. The optional speed test opens Cloudflare when clicked. Sites, extensions, operating systems and system engines can make their own network requests.

The project has not undergone an independent security audit. An unlocked vault cannot protect secrets from software with access to the running process or screen.

## Make it yours

- **Themes** — Under **Customize → Theme designer**, choose one of six presets, adjust 11 colors with live previews or hex values, and save named themes locally. Import or export a JSON file containing just the name and colors. Use **Reset colors** to return to the default palette.
- **Start page** — Click **Customize** for three built-in landscapes, a plain background or your own photo. Switch scenes daily, adjust brightness, set an accent color, choose light or dark controls, or reduce motion. Click the clock to switch between 12-hour and 24-hour time.
- **Layout and toolbar** — Adjust the wallpaper crop and zoom, move the start page controls left or right, change the clock size and weight, add a personal message, change tile size and roundness, or choose individual toolbar buttons. The menu remains available.
- **Shortcuts** — Add up to eight sites. Right-click a tile and choose **Choose picture** to use a custom image. A small PNG copy is saved in your profile. Drag to reorder, right-click to edit, or middle-click to open a sleeping background tab. The eye button hides the clock and shortcuts.
- **Search** — Type straight into a new tab. Pick DuckDuckGo, Google, Brave, Bing or Ecosia from the search box. Press **Ctrl+K** to find open tabs, saved groups, bookmarks, history and commands. Start a query with `>` for commands only.
- **Tabs** — Choose the horizontal strip or a resizable vertical sidebar in **Customize**. Collapse the sidebar to icons from the title bar. Drag tabs to sort them. Right-click for pinning, duplication, unloading and bulk closing. Windows and Linux also support tab muting.
- **Split view** — With a page open, right-click another tab and choose **Split with current tab**. Drag the divider to adjust the ratio, double-click to center it or swap sides with the arrow button. Closing the split keeps both tabs. Both pages must be in the same browsing mode.
- **Tab groups** — Open **Menu → Tab groups → Save open tabs**. Choose regular pages and name the group. Reopening it reuses open pages and defers loading new background pages. In the expanded sidebar, click a group name to browse it, a page to open or focus it, or the arrow to open the entire group. Right-click a group to edit it. Private tabs are excluded from saves.
- **Library** — Star a regular page, edit its name or folder, import or export HTML bookmarks, or save a link to the reading list. HTML exchange preserves titles and URLs. Browserust folders stay local.

| Theme designer | Vertical tabs and groups |
| --- | --- |
| ![Live color controls](assets/customize.png) | ![Groups in the vertical sidebar](assets/vertical.png) |

## Keyboard shortcuts

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| Focus the address bar | Ctrl+L | Cmd+L |
| Quick switch | Ctrl+K | Cmd+K |
| Search open tabs | Ctrl+Shift+A | Cmd+Shift+A |
| New tab in the current mode | Ctrl+T | Cmd+T |
| New private tab | Ctrl+Shift+N | Cmd+Shift+N |
| Close or reopen a tab | Ctrl+W / Ctrl+Shift+T | Cmd+W / Cmd+Shift+T |
| Toggle split view | Ctrl+Shift+E | Cmd+Shift+E |
| Back or forward | Alt+Left / Alt+Right | Cmd+[ / Cmd+] |
| Reload or find | Ctrl+R / Ctrl+F | Cmd+R / Cmd+F |
| Bookmark a page | Ctrl+D | Cmd+D |
| Bookmarks / bookmarks bar | Ctrl+Shift+O / Ctrl+Shift+B | Cmd+Shift+O / Cmd+Shift+B |
| History / downloads | Ctrl+H / Ctrl+J | Cmd+Shift+H / Cmd+J |
| Settings | Ctrl+, | Cmd+, |
| Full screen | F11 | Ctrl+Cmd+F |

Use the arrow keys and Enter to choose a search result. Escape dismisses the active search or panel. Some shortcuts depend on page focus and platform support.

## Memory and startup

On Windows, the Rust interface paints changed strips directly to the desktop without a separate OpenGL renderer. WebView2 handles web content. New tabs, saved groups and restored tabs can wait until selected before starting a web view.

**Settings → Memory saver → Reduce memory on active pages** is on by default on Windows. Browserust gives pages ten seconds after loading, then asks WebView2 for a lower memory target. The page stays interactive and the browser leaves the video quality and playback rate alone. Windows may page out less-used data, so turning this off can help if switching back or interacting with a busy page feels slower. The [WebView2 memory target](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19#put_memoryusagetargetlevel) is a request and has no fixed RAM limit.

**Sleep on tab switch** is on by default unless you already chose a different idle policy. Browserust releases eligible background pages after checking for active playback and common edited form fields. Pinned pages and both sides of split view are excluded. The check is best effort. Custom editors, frames and sites with scripting disabled may lose state. Pin important work first.

**An unloaded page reloads from its address. Playback, unsaved forms, scroll position and page history can be lost.** For faster switching or stateful sites, turn off **Settings → Memory saver → Sleep on tab switch**. Windows requests an immediate reversible pause for eligible hidden pages. macOS and Linux use their WebKit scheduling policies. Choose **Keep 3 recent tabs ready** for a 30-second grace period on older pages, or set a 5, 15 or 60 minute timer. The manual unload and **Force unload on every switch** options can include pinned tabs.

See [the resource check](docs/performance.md) for measurements and a repeatable Windows test.

## Data and limitations

Browserust keeps preferences, saved tab groups, bookmarks, reading links, up to 500 recent URLs and optional session addresses in a local JSON file. The file is unencrypted. A custom wallpaper is copied to the local profile. Subsequent launches send links to the running profile through a local inbox. To try the app with a disposable profile, launch it with `--temporary-profile`.

Private tabs request the platform's private browsing mode and skip Browserust history, bookmarks, groups, session restore and the download list. Files you download still remain on disk. Private browsing does not hide traffic from websites or network operators. Clear history and engine site data separately under **Privacy**.

The platform engines contain non-Rust components. Website compatibility, permissions, pop-ups, downloads, background activity and media support vary by engine. Windows uses WebView2 for compatible Chromium extensions. Existing installations retain their selected profile. Only load trusted code. Keep the system engine updated and use About Browserust to check for app updates.

## Build and test

Use current stable Rust. Windows requires MSVC and the Windows SDK. On Ubuntu install `build-essential pkg-config libssl-dev libwebkit2gtk-4.1-dev libxkbcommon-x11-0 libgl1-mesa-dri`. On macOS install Xcode command line tools.

```sh
cargo test --locked --release
cargo run --locked --release -- --smoke-test
cargo run --locked --release
```

The offline smoke test uses a loopback HTTP server and a disposable profile. It exercises page loading, back and forward navigation, regular and private cookie isolation, profile persistence, tab unloading, reopening, split view, tab wake-up and native filtering. It tests cross-origin and same-site ad scripts, a delayed ad slot, a normal control script, disabling and re-enabling protection and an exact site exception. On macOS it invokes the native Back menu item.

For offline interface previews run `cargo run --locked --release --features screenshots -- --screenshots`. The app renders sample profiles to `target/previews`. The preview code is excluded from distributed builds.

[Desktop CI](.github/workflows/build.yml) builds all four installers. Windows, Linux and Intel macOS run unit tests and an installed smoke test. Apple Silicon is packaged without running the tests.

## Credits

Filtering uses [adblock-rust](assets/ADBLOCK-LICENSE.txt), [EasyList](assets/EASYLIST-LICENSE.txt) and [AdAway](assets/ADAWAY-LICENSE.txt). The application uses [egui](https://github.com/emilk/egui) and [Wry](https://github.com/tauri-apps/wry). Bundled assets include [Manrope](assets/MANROPE-LICENSE.txt), [Lucide](assets/LUCIDE-LICENSE.txt) and [Simple Icons](assets/SIMPLE-ICONS-LICENSE.md). Brand marks identify their respective services. The three landscape wallpapers were generated for Browserust.
