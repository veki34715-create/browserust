# Browserust

A desktop browser with vertical tabs, an address bar that doubles as search, and an option to unload background pages. The application and interface are written in Rust using egui and Wry. Pages run in the system web engine, which includes non-Rust code.

[Download Browserust 1.0](https://github.com/veki34715-create/browserust/releases/tag/v1.0.0) · [Desktop tests](https://github.com/veki34715-create/browserust/actions/workflows/build.yml) · [MIT license](LICENSE)

![Browserust new tab on Windows](assets/preview.png)

## Install

| System | Download | Requirements |
| --- | --- | --- |
| Windows x64 | [Setup EXE](https://github.com/veki34715-create/browserust/releases/download/v1.0.0/Browserust-1.0.0-Windows-x64.exe) | Current WebView2 runtime and OpenGL drivers |
| Ubuntu 24.04 x64 | [Debian package](https://github.com/veki34715-create/browserust/releases/download/v1.0.0/Browserust-1.0.0-Ubuntu24-amd64.deb) | X11 or XWayland and WebKitGTK 4.1 |
| macOS Apple Silicon | [ARM64 PKG](https://github.com/veki34715-create/browserust/releases/download/v1.0.0/Browserust-1.0.0-macOS-arm64.pkg) | WKWebView |
| macOS Intel | [x86_64 PKG](https://github.com/veki34715-create/browserust/releases/download/v1.0.0/Browserust-1.0.0-macOS-x86_64.pkg) | WKWebView |

The packages have no publisher signature or Apple notarization. Operating systems may warn or block installation. Check the SHA256SUMS.txt release asset or build from source. On Ubuntu run `sudo apt install ./Browserust-1.0.0-Ubuntu24-amd64.deb` in the download folder.

## Using Browserust

- Enter a URL or search terms. Choose DuckDuckGo, Google or Brave Search under Settings.
- Click the star to save a regular page. Filter bookmarks or recent history in the sidebar. Reopen restores the last closed regular URL.
- **Unload other tabs** releases background views. To keep only one page running, enable **Unload tabs on switch**. Selecting an unloaded tab reloads its address. Save work first because unloading loses forms, playback and back/forward history.
- Turn on session restore to reopen up to 100 regular URLs on startup. Only the selected tab loads immediately.
- Use the three dots for zoom, printing and appearance. Download completion reporting depends on the system engine.
- While the Rust interface has keyboard focus, Ctrl or Command with L, T, Shift+T, W, R, D or H focuses the address bar, opens, reopens, closes, reloads, bookmarks or shows history respectively. Embedded pages may consume shortcuts.

## Data and limits

Browserust saves bookmarks, preferences, up to 500 recent URLs and optional session URLs as plain JSON in the local app data directory. Clearing history leaves bookmarks, restored sessions and engine cookies intact. Private tabs request the engine's private mode and skip the app's history, session and download lists. Files saved to disk remain. Use one application window at a time to avoid competing profile writes.

There is no Browserust account, telemetry backend or cloud database. The Speed test shortcut opens Cloudflare's public network test. Websites, search providers and system runtimes have their own network behavior.

This first release has no extension platform, account sync, built-in password manager, comprehensive tracking protection or automatic app updates. Some sign-in flows, downloads and pop-ups may behave differently across engines. It has not undergone an independent security audit. Keep the system engine updated and use a mature browser for sensitive sessions.

## Build and test

Use current stable Rust with the platform's native build tools. Windows needs MSVC and the Windows SDK. On Ubuntu install `build-essential pkg-config libwebkit2gtk-4.1-dev libxkbcommon-x11-0 libgl1-mesa-dri`. On macOS install Xcode command line tools.

```sh
cargo test --locked --release
cargo run --locked --release -- --smoke-test
cargo run --locked --release
```

The smoke test opens a loopback HTTP page with a temporary profile and exits successfully when the engine reports its expected title. Packaging commands are in [the workflow](.github/workflows/build.yml). Windows CI uses software OpenGL for testing only.

In one Windows check with example.com open, the app and its WebView2 children used about 308 MiB of private committed memory. After unloading the page, about 141 MiB remained. This is a single process-tree sample. Private commit differs from physical RAM and varies by hardware, graphics driver, page and runtime. No cross-browser performance ranking has been established.
