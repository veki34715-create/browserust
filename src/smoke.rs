//! Offline installation check. The real browser engine drives this test using a
//! disposable profile and a loopback-only origin with no third-party resources.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicU8, Ordering};

// Chromium resolves *.localhost to loopback. Use a named origin to exercise
// generic CSS, which EasyList deliberately exempts on 127.0.0.1 and localhost.
pub const PROBE_HOST: &str = if cfg!(windows) {
    "127.0.0.1"
} else {
    "localhost"
};
const PAGE_HOST: &str = if cfg!(windows) {
    "news.localhost"
} else {
    "127.0.0.1"
};

static RESULT: AtomicU8 = AtomicU8::new(1);

pub fn exit_code() -> i32 {
    RESULT.load(Ordering::SeqCst).into()
}

pub struct Smoke {
    started: Instant,
    step: u8,
    origin: String,
    wake: Option<Instant>,
    cold: Option<Instant>,
    checks: u8,
    #[cfg(windows)]
    saw_progress: bool,
    probe: Option<Receiver<Duration>>,
}

fn serve(mut stream: std::net::TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut request = BufReader::new(&stream);
    let mut first = String::new();
    request.read_line(&mut first)?;
    let path = first.split_whitespace().nth(1).unwrap_or("/");
    let mut line = String::new();
    let mut has_cookie = false;
    for _ in 0..64 {
        line.clear();
        if request.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if line.to_ascii_lowercase().starts_with("cookie:") && line.contains("test_regular=yes") {
            has_cookie = true;
        }
    }
    if path == "/attachment" {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Disposition: attachment; filename=\"browserust-check.txt\"\r\nContent-Type: text/plain\r\nContent-Length: 1048576\r\nConnection: close\r\n\r\n"
        )?;
        for _ in 0..16 {
            stream.write_all(&[b'n'; 65536])?;
            std::thread::sleep(Duration::from_millis(70));
        }
        return Ok(());
    }
    if matches!(
        path,
        "/pagead/banner.js" | "/probe.js" | "/bid/prebid.js" | "/js/ADS.min.js" | "/js/threads.js"
    ) {
        let js = match path {
            "/js/threads.js" => "window.control = true;",
            "/bid/prebid.js" => "window.bid = true;",
            "/js/ADS.min.js" => "window.slot = true;",
            _ => "window.probeReceived = true;",
        };
        return write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/javascript\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{js}",
            js.len()
        );
    }
    let title = match path {
        "/start" | "/bench" => "Start",
        "/extensions" => "Runtime",
        "/generator" => "Generator",
        "/next" if has_cookie => "Next",
        "/private" if !has_cookie => "Isolated",
        "/wake" if has_cookie => "Restored",
        _ => "Other",
    };
    let cookie = if path == "/start" {
        "Set-Cookie: test_regular=yes; Path=/; Max-Age=180; SameSite=Lax\r\n"
    } else {
        ""
    };
    let script = if path == "/same-site" || path == "/same-exempt" {
        r#"<script src="/pagead/banner.js"></script><script src="/bid/prebid.js"></script>
        <script src="/js/ADS.min.js"></script><script src="/js/threads.js"></script>
        <script>
        addEventListener('load', () => {
          const ad = document.createElement('div');
          ad.className = location.hostname === '127.0.0.1' ? 'ad-slot' : 'ad-slot--inline';
          ad.textContent = 'Sponsored';
          document.body.append(ad);
          const allowed = location.pathname === '/same-exempt';
          const verify = () => {
            const hidden = getComputedStyle(ad).display === 'none';
            const flags = [window.probeReceived, window.bid, window.slot].map(Boolean);
            if (window.control && hidden !== allowed && flags.every(x => x === allowed)) {
              document.title = 'Browserust ' + (allowed ? 'Allowed' : 'Blocked');
            } else {
              document.title = 'Waiting for shield ' + [window.control,hidden,...flags].join('/');
              setTimeout(verify,50);
            }
          };
          verify();
        });
        </script>"#
            .to_string()
    } else if path == "/editor" {
        r#"<textarea id="draft"></textarea><script>document.getElementById('draft').value='edited';document.title='Browserust Editor';</script>"#.to_string()
    } else if path.starts_with("/probe") {
        format!(
            r#"<script src="http://{PROBE_HOST}:{}/probe.js"></script><script>document.title = 'Browserust ' + (window.probeReceived ? 'Allowed' : 'Blocked');</script>"#,
            stream.local_addr()?.port()
        )
    } else {
        String::new()
    };
    let check = if path == "/start" || path == "/private" {
        r#"<script>document.addEventListener('DOMContentLoaded',()=>{const hasStyle=Array.from(document.querySelectorAll('style')).some(s=>s.textContent.includes('text-underline-offset'));const hasMeter=!!document.querySelector('div[aria-hidden="true"]');const expected=location.pathname==='/start';document.title=hasStyle===expected&&hasMeter===expected?document.title.replace('Checking ',''):'Extension isolation error';})</script>"#
    } else {
        ""
    };
    let pending = if check.is_empty() { "" } else { "Checking " };
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>{pending}Browserust {title}</title>{script}{check}<h1>{title}</h1><a href='/next'>Continue</a>"
    );
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n{cookie}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
impl Smoke {
    pub fn start() -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!(
            "http://{PAGE_HOST}:{}",
            listener.local_addr().unwrap().port()
        );
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = serve(stream);
            }
        });
        Self {
            started: Instant::now(),
            step: 0,
            origin,
            wake: None,
            cold: None,
            checks: 0,
            #[cfg(windows)]
            saw_progress: false,
            probe: None,
        }
    }
    pub fn start_url(&self) -> String {
        format!("{}/start", self.origin)
    }
}
impl Browser {
    pub fn exercise(&mut self, c: &Context) {
        let Some(test) = self.smoke.as_ref() else {
            return;
        };
        let step = test.step;
        if exit_code() != 1 {
            return;
        }
        let origin = test.origin.clone();
        let tab = &self.tabs[self.active];
        let ready = |name: &str, path: &str| {
            !tab.busy
                && tab.view.is_some()
                && tab.title == format!("Browserust {name}")
                && tab.url == format!("{origin}/{path}")
                && self.address == tab.url
        };
        let finish = |code: u8| {
            RESULT.store(code, Ordering::SeqCst);

            c.send_viewport_cmd(ViewportCommand::Close);
        };
        if let Some(error) = self.blocker.error() {
            eprintln!("Content filtering failed at step {step}: {error}");
            finish(28);
            return;
        }
        if tab.failed
            || test.started.elapsed() > Duration::from_secs(if self.ext { 100 } else { 60 })
        {
            eprintln!(
                "Smoke test failed at step {step}, title {:?}, URL {:?}, busy {}, notice {:?}",
                tab.title, tab.url, tab.busy, self.notice
            );
            finish(10 + step);
            return;
        }
        c.request_repaint_after(Duration::from_millis(70));
        #[cfg(all(windows, feature = "screenshots"))]
        if step == 0 && restart_root().is_some() {
            if ready("Start", "start") {
                self.smoke.as_mut().unwrap().step = 36;
                println!("Reopened saved profile. Checking extensions without reinstalling.");
            }
            return;
        }
        #[cfg(windows)]
        if self.ext && std::env::var_os("BROWSERUST_TEST_EXTENSION_UI").is_some() {
            if step == 0 && !ready("Start", "start") {
                return;
            }
            if step == 0 && self.panel != Panel::Extensions {
                self.panel(Panel::Extensions);
            }
            if step == 2 {
                let started = self
                    .smoke
                    .as_mut()
                    .unwrap()
                    .wake
                    .get_or_insert_with(Instant::now);
                if started.elapsed() < Duration::from_secs(2) {
                    return;
                }
                if self.panel == Panel::Extensions {
                    self.panel(Panel::Web);
                    return;
                }
            }
            match self.test_extension_ui(step, c) {
                Ok(false) => return,
                Ok(true) if step == 5 => {
                    println!(
                        "Extension page loaded, closed and reopened in an isolated WebView2 profile."
                    );
                    finish(0);
                    return;
                }
                Ok(true) => {
                    self.smoke.as_mut().unwrap().step += 1;
                    c.request_repaint();
                    return;
                }
                Err(e) => {
                    eprintln!("Extension page failure at {step}: {e}");
                    finish(50);
                    return;
                }
            }
        }
        match step {
            0 if ready("Start", "start") => {
                self.bookmark();
                self.read_later();
                self.data.restore = true;
                self.go(&format!("{origin}/next"))
            }
            1 if ready("Next", "next") && tab.can_back => {
                #[cfg(target_os = "macos")]
                self.menu
                    .as_ref()
                    .expect("AppKit menu is available")
                    .test_back();
                #[cfg(not(target_os = "macos"))]
                self.command(c, "Back", false);
            }
            2 if ready("Start", "start") && tab.can_forward => self.command(c, "Forward", false),
            3 if ready("Next", "next") => {
                self.pin(0);
                self.background(format!("{origin}/wake"));
                if self.tabs[1].view.is_some() {
                    finish(30);
                    return;
                }
                self.open(format!("{origin}/private"), true);
            }
            4 if ready("Isolated", "private") => {
                self.save_profile();
                let disk =
                    std::fs::read_to_string(self.root.join("profile.json")).unwrap_or_default();
                if disk.is_empty()
                    || disk.contains("/private")
                    || disk.contains("Isolated")
                    || !disk.contains("/wake")
                    || self.data.bookmarks.len() != 1
                    || self.data.reading.len() != 1
                {
                    finish(31);
                    return;
                }
                self.close(self.active);
                if !self.closed.is_empty() {
                    finish(32);
                    return;
                }
                self.select(1);
                self.sleep_others();
            }
            5 if ready("Restored", "wake") => {
                if self.tabs[0].view.is_some() {
                    finish(33);
                    return;
                }
                self.smoke.as_mut().unwrap().cold = Some(Instant::now());
                self.select(0);
            }
            6 if ready("Next", "next") => {
                println!(
                    "Unloaded page to native load and title events: {:.2} ms",
                    test.cold.unwrap().elapsed().as_secs_f64() * 1000.
                );
                self.close(1);
                self.reopen();
            }
            7 if ready("Restored", "wake") => {
                self.toggle_split(0);
            }
            8 if self
                .tabs
                .iter()
                .all(|t| t.visible && !t.busy && t.view.is_some())
                && self.tabs.len() == 2 =>
            {
                let mut bounds = self
                    .tabs
                    .iter()
                    .filter_map(|tab| tab.bounds)
                    .collect::<Vec<_>>();
                bounds.sort_by_key(|r| r.0);
                if bounds.len() != 2
                    || bounds[0].0 + bounds[0].2 as i32 >= bounds[1].0
                    || bounds[0].3 == 0
                    || bounds[1].3 == 0
                {
                    finish(34);
                    return;
                }
                self.data.retain_background = true;
                self.exit_split()
            }
            9 if self.tabs.iter().filter(|t| t.visible).count() == 1 => {
                self.tabs[0].pinned = false;
                self.tabs[0].inactive = Some(Instant::now());
            }
            10 if !cfg!(windows) || self.tabs[0].pause.paused() => {
                self.smoke.as_mut().unwrap().wake = Some(Instant::now());
                self.select(0);
            }
            11 if tab.visible && !tab.pause.paused() && ready("Next", "next") => {
                let (tx, rx) = channel();
                let start = test.wake.unwrap();
                let repaint = c.clone();
                let _ = tab.view.as_ref().unwrap().evaluate_script_with_callback(
                    "document.title === 'Browserust Next'",
                    move |result| {
                        if result == "true" || result == "1" {
                            let _ = tx.send(start.elapsed());
                        }
                        repaint.request_repaint();
                    },
                );
                self.smoke.as_mut().unwrap().probe = Some(rx);
            }
            12 => {
                let Ok(elapsed) = test.probe.as_ref().unwrap().try_recv() else {
                    return;
                };
                println!(
                    "Warm page to live script callback: {:.2} ms",
                    elapsed.as_secs_f64() * 1000.
                );
                if cfg!(windows) && test.checks < 4 {
                    let s = self.smoke.as_mut().unwrap();
                    s.checks += 1;
                    s.step = 9;
                    self.select(1);
                    c.request_repaint();
                    return;
                }
                self.go(&format!("{origin}/probe-blocked"));
            }
            13 if ready("Blocked", "probe-blocked") => {
                self.data.protection.disabled = true;
                self.apply_rules(c);
            }
            14 if self.blocker.ready() => self.go(&format!("{origin}/probe-allowed")),
            15 if ready("Allowed", "probe-allowed") => {
                self.data.protection.disabled = false;
                self.apply_rules(c);
            }
            16 if self.blocker.ready() => self.go(&format!("{origin}/probe-reenabled")),
            17 if ready("Blocked", "probe-reenabled") => {
                self.data.protection.exceptions = vec![PAGE_HOST.into()];
                self.apply_rules(c);
            }
            18 if self.blocker.ready() => self.go(&format!("{origin}/probe-exempt")),
            19 if ready("Allowed", "probe-exempt") => self.go(&format!("{origin}/same-exempt")),
            20 if ready("Allowed", "same-exempt") => {
                self.data.protection.exceptions.clear();
                self.apply_rules(c);
            }
            21 if self.blocker.ready() => self.go(&format!("{origin}/same-site")),
            22 if ready("Blocked", "same-site") => {
                self.data.retain_background = false;
                self.open(format!("{origin}/editor"), false);
            }
            23 if ready("Editor", "editor") && self.tabs[0].view.is_none() => {
                self.smoke.as_mut().unwrap().cold = Some(Instant::now());
                self.select(0);
            }
            24 if ready("Blocked", "same-site")
                && self.tabs[2].view.is_some()
                && self.tabs[2].pause.has_edits() =>
            {
                println!(
                    "Automatic unload to native load and title events: {:.2} ms",
                    test.cold.unwrap().elapsed().as_secs_f64() * 1000.
                );
                self.select(2);
            }
            25 if ready("Editor", "editor") && tab.visible => {
                let (tx, rx) = channel();
                let ctx = c.clone();
                let _ = tab.view.as_ref().unwrap().evaluate_script_with_callback(
                    "document.getElementById('draft').value==='edited'",
                    move |result| {
                        if result == "true" || result == "1" {
                            let _ = tx.send(Duration::ZERO);
                        }
                        ctx.request_repaint();
                    },
                );
                self.smoke.as_mut().unwrap().probe = Some(rx);
            }
            26 if test.probe.as_ref().unwrap().try_recv().is_ok() => {
                println!(
                    "Browserust engine, navigation, extension scripts, private isolation, split view, unload, restore, resume and content filter checks passed."
                );
                #[cfg(windows)]
                tab.view.as_ref().unwrap().evaluate_script("const file=document.createElement('a'); file.href='/attachment'; file.download='browserust-check.txt'; file.click()").unwrap();
                #[cfg(not(windows))]
                {
                    finish(0);
                    return;
                }
            }
            #[cfg(windows)]
            27 if self.active_downloads.iter().any(|item| {
                item.received > 0 && item.received < 1048576 && item.total == Some(1048576)
            }) =>
            {
                self.smoke.as_mut().unwrap().saw_progress = true;
                return;
            }
            #[cfg(windows)]
            27 if self.downloads.len() == 1 && tab.transfers == 0 => {
                let file = std::path::Path::new(&self.downloads[0]);
                if file.parent() != self.download_folder.as_deref()
                    || !test.saw_progress
                    || std::fs::read(file).ok() != Some(vec![b'n'; 1048576])
                {
                    eprintln!("Unexpected attachment location or content {file:?}");
                    finish(48);
                    return;
                }
                // WebView2 intentionally prompts on repeated automatic downloads
                // from the same document. Exercise a separate page instead.
                self.open(format!("{origin}/generator"), false);
            }
            #[cfg(windows)]
            28 if ready("Generator", "generator") => {
                tab.view.as_ref().unwrap().evaluate_script("const blob=document.createElement('a');blob.href=URL.createObjectURL(new Blob(['generated'],{type:'text/plain'}));blob.download='browserust-check.txt';blob.click()").unwrap();
            }
            #[cfg(windows)]
            29 if self.downloads.len() == 2 && tab.transfers == 0 => {
                let file = std::path::Path::new(&self.downloads[0]);
                if file.parent() != self.download_folder.as_deref()
                    || std::fs::read(file).as_deref().ok() != Some(b"generated")
                    || std::fs::metadata(&self.downloads[1]).map(|m| m.len()).ok() != Some(1048576)
                {
                    eprintln!("Generated download or filename collision failure {file:?}");
                    finish(48);
                    return;
                }
                println!(
                    "Live byte progress, downloads folder, duplicate name, HTTP attachment and blob checks passed."
                );
                if !self.ext {
                    finish(0);
                    return;
                }
            }
            #[cfg(windows)]
            35 if self.ext && !self.chrome.store_started() => {
                self.review_chrome(c,"https://chromewebstore.google.com/detail/dark-reader/eimadpbcbfnmbkopoojfekhnkhdbieeh".into(),None);
                self.panel(Panel::Web);
                return;
            }
            #[cfg(windows)]
            30..=37 if self.ext => match self.chrome.exercise(step - 3, &self.root) {
                Ok(false) => return,
                Err(error) => {
                    eprintln!("Chrome extension check failed at {step}: {error}");
                    finish(49);
                    return;
                }
                Ok(true) if step == 34 => {
                    println!("WebView2 installed, enabled, listed and removed uBlock Origin Lite.");
                    if std::env::var_os("BROWSERUST_TEST_STORE").is_none() {
                        finish(0);
                        return;
                    }
                }
                Ok(true) if step == 37 => self.go(&format!("{origin}/extensions")),
                Ok(true) => {}
            },
            #[cfg(windows)]
            38 if ready("Runtime", "extensions") => {
                let (tx, rx) = channel();
                let ctx = c.clone();
                let _=tab.view.as_ref().unwrap().evaluate_script_with_callback(
                    "!!document.querySelector('style.darkreader,meta[name=darkreader],html[data-darkreader-mode]')",
                    move|r|{let _=tx.send(if r=="true"{Duration::ZERO}else{Duration::from_secs(1)});ctx.request_repaint();});
                self.smoke.as_mut().unwrap().probe = Some(rx);
            }
            #[cfg(windows)]
            39 => {
                let Ok(result) = test.probe.as_ref().unwrap().try_recv() else {
                    return;
                };
                if result.is_zero() {
                    println!("Verified Dark Reader executing on a real WebView2 page.");
                    finish(0);
                    return;
                }
                self.smoke.as_mut().unwrap().step = 38;
                c.request_repaint_after(Duration::from_millis(120));
                return;
            }
            _ => return,
        }
        eprintln!("Verified engine step {step}.");
        self.smoke.as_mut().unwrap().step += 1;
        c.request_repaint()
    }
}

// The parent owns a disposable directory until the child exits. Only the
// optional diagnostic build can reopen one, and only from the OS temp root.
#[cfg(all(windows, feature = "screenshots"))]
pub fn restart_root() -> Option<PathBuf> {
    let name = std::env::var("BROWSERUST_TEST_REOPEN").ok()?;
    let token = name.strip_prefix("browserust-check-")?;
    if token.len() != 16 || !token.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let path = std::env::temp_dir().join(name);
    (path.join("ChromePackages").is_dir() && path.join("Downloads").is_dir()).then_some(path)
}

#[cfg(all(windows, feature = "screenshots"))]
pub fn restart(root: &std::path::Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    // Allow the previous WebView2 process to flush its profile.
    std::thread::sleep(Duration::from_secs(2));
    let out = std::process::Command::new(std::env::current_exe()?)
        .creation_flags(0x08000000)
        .arg("--smoke-test")
        .env("BROWSERUST_TEST_REOPEN", root.file_name().unwrap())
        .output()?;
    std::io::stdout().write_all(&out.stdout)?;
    std::io::stderr().write_all(&out.stderr)?;
    if !out.status.success() {
        return Err(std::io::Error::other("Extension restart check failed"));
    }
    println!("Verified extension persistence in a second Browserust process.");
    Ok(())
}
