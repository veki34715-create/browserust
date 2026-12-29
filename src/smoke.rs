//! Offline installation check. The real browser engine drives this test using a
//! disposable profile and a loopback-only origin with no third-party resources.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicU8, Ordering};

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
    if path == "/pagead/banner.js" || path == "/ad.js" {
        let js = "window.probeReceived = true;";
        return write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/javascript\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{js}",
            js.len()
        );
    }
    let title = match path {
        "/start" | "/bench" => "Start",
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
        r#"<script src="/pagead/banner.js"></script><script>document.title = 'Browserust ' + (window.probeReceived ? 'Allowed' : 'Blocked');</script><div class="ad-slot">Sponsored</div>"#.to_string()
    } else if path == "/editor" {
        r#"<textarea id="draft"></textarea><script>document.getElementById('draft').value='edited';document.title='Browserust Editor';</script>"#.to_string()
    } else if path.starts_with("/probe") {
        format!(
            r#"<script src="http://localhost:{}/ad.js"></script><script>document.title = 'Browserust ' + (window.probeReceived ? 'Allowed' : 'Blocked');</script>"#,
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
        let origin = format!("http://{}", listener.local_addr().unwrap());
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
        if tab.failed || test.started.elapsed() > Duration::from_secs(42) {
            eprintln!(
                "Smoke test failed at step {step}, title {:?}, URL {:?}, busy {}, notice {:?}",
                tab.title, tab.url, tab.busy, self.notice
            );
            finish(10 + step);
            return;
        }
        c.request_repaint_after(Duration::from_millis(70));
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
                self.blocker.configure(&self.data.protection);
            }
            14 if self.blocker.ready() => self.go(&format!("{origin}/probe-allowed")),
            15 if ready("Allowed", "probe-allowed") => {
                self.data.protection.disabled = false;
                self.blocker.configure(&self.data.protection);
            }
            16 if self.blocker.ready() => self.go(&format!("{origin}/probe-reenabled")),
            17 if ready("Blocked", "probe-reenabled") => {
                self.data.protection.exceptions = vec!["127.0.0.1".into()];
                self.blocker.configure(&self.data.protection);
            }
            18 if self.blocker.ready() => self.go(&format!("{origin}/probe-exempt")),
            19 if ready("Allowed", "probe-exempt") => self.go(&format!("{origin}/same-exempt")),
            20 if ready("Allowed", "same-exempt") => {
                self.data.protection.exceptions.clear();
                self.blocker.configure(&self.data.protection);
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
                finish(0);
                return;
            }
            _ => return,
        }
        eprintln!("Verified engine step {step}.");
        self.smoke.as_mut().unwrap().step += 1;
        c.request_repaint()
    }
}
