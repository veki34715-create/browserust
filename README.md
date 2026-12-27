# Browserust

Browserust is a desktop browser for Windows, Linux and macOS. Its interface and application logic are written in Rust. It uses the system web engine through Wry, so a new tab can show a full start page without starting a web content process.

[Download 1.1.0](https://github.com/veki34715-create/browserust/releases/tag/v1.1.0) · [Installer checks](https://github.com/veki34715-create/browserust/actions/workflows/build.yml) · [MIT license](LICENSE)

![Browserust 1.1 with the Ember Coast start page](assets/preview.png)

## Install

| System | Installer | Runtime |
| --- | --- | --- |
| Windows x64 | [Setup EXE](https://github.com/veki34715-create/browserust/releases/download/v1.1.0/Browserust-1.1.0-Windows-x64.exe) | WebView2 and OpenGL drivers |
| Ubuntu 24.04 x64 | [Debian package](https://github.com/veki34715-create/browserust/releases/download/v1.1.0/Browserust-1.1.0-Ubuntu24-amd64.deb) | WebKitGTK 4.1 and X11 or XWayland |
| macOS Apple Silicon | [ARM64 PKG](https://github.com/veki34715-create/browserust/releases/download/v1.1.0/Browserust-1.1.0-macOS-arm64.pkg) | WKWebView |
| macOS Intel | [x86_64 PKG](https://github.com/veki34715-create/browserust/releases/download/v1.1.0/Browserust-1.1.0-macOS-x86_64.pkg) | WKWebView |

Close Browserust before installing an update. These installers have no verified publisher signature or Apple notarization. Windows and macOS may warn or block installation. The Mac app has an ad hoc signature. Use the [SHA-256 checksums](https://github.com/veki34715-create/browserust/releases/download/v1.1.0/SHA256SUMS.txt) to check your download.

On Ubuntu, run `sudo apt install ./Browserust-1.1.0-Ubuntu24-amd64.deb` in the download folder.

## Make it yours

- **Start page** — Click **Customize** for three built-in landscapes, a plain background or your own photo. Switch scenes daily, adjust brightness, set an accent color, choose light or dark controls, or reduce motion. Click the clock to switch between 12-hour and 24-hour time.
- **Shortcuts** — Add up to eight sites. Drag to reorder, right-click to edit, or middle-click to open a sleeping background tab. The eye button hides the clock and shortcuts.
- **Search** — Type straight into a new tab. Pick DuckDuckGo, Google, Brave, Bing or Ecosia from the search box. Press **Ctrl+K** to find open tabs, saved groups, bookmarks, history and commands. Start a query with `>` for commands only.
- **Tabs** — Choose the horizontal strip or a resizable vertical sidebar in **Customize**. Collapse the sidebar to icons from the title bar. Drag tabs to sort them. Right-click for pinning, duplication, unloading and bulk closing. Windows and Linux also support tab muting.
- **Split view** — With a page open, right-click another tab and choose **Split with current tab**. Drag the divider to adjust the ratio, double-click to center it or swap sides with the arrow button. Closing the split keeps both tabs. Both pages must be in the same browsing mode.
- **Tab groups** — Open **Menu → Tab groups → Save open tabs**. Choose regular pages and name the group. Reopening it reuses open pages and defers loading new background pages. Private tabs are excluded from saves.
- **Library** — Star a regular page, edit its name or folder, import or export HTML bookmarks, or save a link to the reading list. HTML exchange preserves titles and URLs. Browserust folders stay local.

| Customize | Compact vertical tabs |
| --- | --- |
| ![Wallpaper and theme controls](assets/customize.png) | ![Collapsed vertical tab sidebar](assets/vertical.png) |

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

Browserust defers creating a web view until a page is selected. A sleeping tab keeps its address. Reloading it loses the previous page's navigation stack, unsaved forms and playback. Save your work before unloading.

**Settings → Memory saver** can unload background pages immediately on a switch or unload inactive, unpinned pages after 5, 15 or 60 minutes. Both pages in split view remain active. Pinned pages reopen on startup. Optional session restore reopens up to 100 other regular addresses. Up to 50 pins are restored.

See [the resource check](docs/performance.md) for measurements and a repeatable Windows test.

## Data and limitations

Browserust keeps preferences, saved tab groups, bookmarks, reading links, up to 500 recent URLs and optional session addresses in a local JSON file. The file is unencrypted. A custom wallpaper is copied to the local profile. Use one running instance per profile to avoid competing writes. To try the app with a disposable profile, launch it with `--temporary-profile`.

Private tabs request the platform's private browsing mode and skip Browserust history, bookmarks, groups, session restore and the download list. Files you download still remain on disk. Private browsing does not hide traffic from websites or network operators. Clear history and engine site data separately under **Privacy**.

The start page uses bundled assets. Browserust has no account, cloud database or telemetry backend. Search suggestions are local. Web searches go to your chosen provider. The speed test opens Cloudflare's public speed test when selected. Websites and system engines have their own network behavior.

The platform engines contain non-Rust components. Website compatibility, permissions, pop-ups, downloads and media support vary by engine. Windows has experimental unpacked WebView2 extension support with separate site storage. Only load trusted code. There is no cross-device sync, built-in password manager, comprehensive tracking protection or automatic app updater. This project has not undergone an independent security audit. Keep your system engine updated.

## Build and test

Use current stable Rust. Windows requires MSVC and the Windows SDK. On Ubuntu install `build-essential pkg-config libwebkit2gtk-4.1-dev libxkbcommon-x11-0 libgl1-mesa-dri`. On macOS install Xcode command line tools.

```sh
cargo test --locked --release
cargo run --locked --release -- --smoke-test
cargo run --locked --release
```

The offline smoke test uses a loopback HTTP server and a disposable profile. It exercises page loading, back and forward navigation, regular and private cookie isolation, profile persistence, tab unloading, reopening, and split view. On macOS it invokes the native Back menu item.

For offline interface previews run `cargo run --locked --release --features screenshots -- --screenshots`. The app renders sample profiles to `target/previews`. The preview code is excluded from distributed builds.

[Desktop CI](.github/workflows/build.yml) packages and installs each build, then runs the installed browser's smoke test. Windows CI uses software OpenGL for testing only.

## Credits

The application uses [egui](https://github.com/emilk/egui) and [Wry](https://github.com/tauri-apps/wry). Bundled assets include [Manrope](assets/MANROPE-LICENSE.txt), [Lucide](assets/LUCIDE-LICENSE.txt) and [Simple Icons](assets/SIMPLE-ICONS-LICENSE.md). Brand marks identify their respective services. The three landscape wallpapers were generated for Browserust.
