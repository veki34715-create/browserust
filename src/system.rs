//! HTTP(S) associations use a per-profile lock and an OS file notification.
//! No listening port, timer or page-facing messaging channel.
use super::*;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

pub fn arguments() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .filter_map(|s| s.into_string().ok())
        .filter(|s| allowed(s) && s.len() <= 65536 && !s.chars().any(char::is_control))
        .take(32)
        .collect()
}

pub struct Incoming {
    _lock: File,
    dir: PathBuf,
    watcher: Option<RecommendedWatcher>,
    pending: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

fn forward(dir: &Path, urls: &[String]) -> io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut tmp, urls)?;
    tmp.flush()?;
    let name = tmp.path().with_extension("open");
    tmp.persist_noclobber(name)?;
    Ok(())
}

impl Incoming {
    pub fn claim(root: &Path) -> io::Result<Option<Self>> {
        let dir = root.join("inbox");
        std::fs::create_dir_all(&dir)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("window.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self {
                _lock: file,
                dir,
                watcher: None,
                pending: Default::default(),
            })),
            Err(std::fs::TryLockError::WouldBlock) => {
                forward(&dir, &arguments())?;
                Ok(None)
            }
            Err(std::fs::TryLockError::Error(e)) => Err(e),
        }
    }

    pub fn watch(&mut self, c: &Context) {
        let ctx = c.clone();
        let pending = self.pending.clone();
        if let Ok(mut watcher) =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if event.is_ok_and(|e| {
                    !e.kind.is_access()
                        && (e.kind.is_create()
                            || e.kind.is_modify()
                            || e.need_rescan()
                            || e.paths
                                .iter()
                                .any(|p| p.extension().is_some_and(|s| s == "open")))
                }) {
                    pending.store(true, std::sync::atomic::Ordering::Release);
                    ctx.request_repaint();
                }
            })
            && watcher
                .watch(&self.dir, RecursiveMode::NonRecursive)
                .is_ok()
        {
            self.watcher = Some(watcher);
        }
        self.pending
            .store(true, std::sync::atomic::Ordering::Release);
    }

    fn drain(&self, c: &Context) -> Vec<String> {
        if self.watcher.is_none() {
            c.request_repaint_after(Duration::from_secs(2));
        } else if !self
            .pending
            .swap(false, std::sync::atomic::Ordering::AcqRel)
        {
            return Vec::new();
        }
        let mut links = vec![];
        for entry in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|s| s != "open")
                || !entry.file_type().is_ok_and(|t| t.is_file())
            {
                continue;
            }
            if !entry.metadata().is_ok_and(|m| m.len() <= 4 * 1024 * 1024) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if std::fs::remove_file(&path).is_err() {
                continue;
            }
            if let Ok(request) = serde_json::from_slice::<Vec<String>>(&bytes) {
                if request.is_empty() {
                    links.push(String::new())
                }
                links.extend(
                    request
                        .into_iter()
                        .filter(|url| {
                            url.len() <= 65536 && !url.chars().any(char::is_control) && allowed(url)
                        })
                        .take(32),
                );
            }
        }
        links
    }
}

impl Browser {
    pub fn accept_links(&mut self, ctx: &Context) {
        let mut links = self
            .incoming
            .as_ref()
            .map(|inbox| inbox.drain(ctx))
            .unwrap_or_default();
        #[cfg(target_os = "macos")]
        links.extend(mac::take_links(ctx));
        if !links.is_empty() {
            for link in links.drain(..) {
                if link.is_empty() || allowed(&link) {
                    self.open(link, false);
                }
            }
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }
    pub fn default_browser(&mut self, ui: &mut Ui) {
        panels::section(ui, "Default browser");
        let text = if cfg!(windows) {
            "Choose Browserust in Windows Settings for HTTP and HTTPS links."
        } else if cfg!(target_os = "macos") {
            "Confirm Browserust as the default for web links in macOS."
        } else {
            "Use Browserust for web links in your desktop environment."
        };
        panels::hint(ui, text);
        if self.row(ui, "globe", "Set as default browser", "") {
            #[cfg(windows)]
            {
                match std::process::Command::new("explorer.exe")
                    .arg("ms-settings:defaultapps?registeredAppUser=Browserust")
                    .spawn()
                {
                    Ok(_) => self.flash("Choose Browserust in Default apps"),
                    Err(_) => {
                        self.notice =
                            "Open Settings → Apps → Default apps and choose Browserust.".into()
                    }
                }
            }
            #[cfg(target_os = "macos")]
            mac::make_default(ui.ctx());
            #[cfg(target_os = "linux")]
            {
                let set = std::process::Command::new("xdg-settings")
                    .args(["set", "default-web-browser", "browserust.desktop"])
                    .status()
                    .is_ok_and(|s| s.success());
                let verified = set
                    && std::process::Command::new("xdg-settings")
                        .args(["get", "default-web-browser"])
                        .output()
                        .is_ok_and(|o| {
                            o.status.success()
                                && String::from_utf8_lossy(&o.stdout).trim() == "browserust.desktop"
                        });
                if verified {
                    self.flash("Browserust is the default browser")
                } else {
                    self.notice =
                        "Choose Browserust in your desktop’s Default Applications settings.".into()
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(message) = mac::status() {
            panels::hint(ui, message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handoff_passes_only_web_links_and_consumes_each_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut q = Incoming::claim(dir.path()).unwrap().unwrap();
        let c = Context::default();
        q.watch(&c);
        assert!(q.drain(&c).is_empty());
        assert!(Incoming::claim(dir.path()).unwrap().is_none());
        let until = Instant::now() + Duration::from_secs(4);
        loop {
            let got = q.drain(&c);
            if !got.is_empty() {
                assert_eq!(got, [""]);
                break;
            }
            assert!(
                Instant::now() < until,
                "second launch did not wake the primary"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        forward(
            &q.dir,
            &[
                "https://example.org/a?q=test&x=3".into(),
                "file:///etc/hosts".into(),
                "javascript:alert(1)".into(),
            ],
        )
        .unwrap();
        loop {
            let got = q.drain(&c);
            if !got.is_empty() {
                assert_eq!(got, ["https://example.org/a?q=test&x=3"]);
                break;
            }
            assert!(
                Instant::now() < until,
                "web link did not reach running browser"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(q.drain(&c).is_empty());
        assert_eq!(std::fs::read_dir(&q.dir).unwrap().count(), 0);
    }
}
