//! Signed, repository-specific release channel. No page, profile or CLI can set the feed or trust key.
use super::*;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use std::collections::BTreeMap;

const RELEASES: &str = "https://github.com/veki34715-create/browserust/releases";
const PUBLIC: &[u8; 32] = include_bytes!("../assets/update.pub");
type Result<T> = std::result::Result<T, &'static str>;
#[derive(Deserialize)]
struct Manifest {
    version: String,
    assets: BTreeMap<String, String>,
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut out = [0; 3];
    let mut parts = s.split('.');
    for x in &mut out {
        let p = parts.next()?;
        *x = p.parse().ok()?;
        if x.to_string() != p {
            return None;
        }
    }
    parts.next().is_none().then_some(out)
}
fn verify(buf: &[u8], key: &[u8; 32]) -> Result<Option<Manifest>> {
    const BAD: &str = "Rejected an unsigned or invalid update.";
    let (sig, body) = buf.split_at_checked(64).ok_or(BAD)?;
    VerifyingKey::from_bytes(key)
        .map_err(|_| BAD)?
        .verify_strict(body, &Signature::from_slice(sig).map_err(|_| BAD)?)
        .map_err(|_| BAD)?;
    let m: Manifest = serde_json::from_slice(body).map_err(|_| BAD)?;
    Ok(
        (version(&m.version).ok_or(BAD)? > version(env!("CARGO_PKG_VERSION")).unwrap())
            .then_some(m),
    )
}
fn fetch(url: &str, max: u64) -> Result<Vec<u8>> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(5)
        .timeout_global(Some(Duration::from_secs(if max < 65536 { 9 } else { 100 })))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut resp = agent
        .get(url)
        .header("User-Agent", "Browserust-Updater")
        .call()
        .map_err(|_| "Could not connect to GitHub. Try again later.")?;
    resp.body_mut()
        .with_config()
        .limit(max)
        .read_to_vec()
        .map_err(|_| "Could not finish downloading the update.")
}
fn package() -> &'static str {
    if cfg!(windows) {
        "Windows-x64.exe"
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "macOS-arm64.pkg"
        } else {
            "macOS-x86_64.pkg"
        }
    } else {
        "Ubuntu24-amd64.deb"
    }
}
fn asset(v: &str, suffix: &str) -> String {
    format!("Browserust-{v}-{suffix}")
}
fn download(v: &str, suffix: &str) -> String {
    format!("{RELEASES}/download/v{v}/{}", asset(v, suffix))
}
#[cfg(any(test, windows))]
fn validate(bytes: &[u8], hash: &str) -> Result<()> {
    use sha2::{Digest, Sha256};
    if format!("{:x}", Sha256::digest(bytes)) != hash {
        return Err("Update checksum mismatch. Your browser was left unchanged.");
    }
    Ok(())
}
#[cfg(windows)]
fn install(target: &std::path::Path, bytes: &[u8], hash: &str) -> std::io::Result<()> {
    use std::{
        fs,
        io::{Error, Write},
    };
    validate(bytes, hash).map_err(Error::other)?;
    let mut temp = tempfile::Builder::new().suffix(".exe").tempfile_in(
        target
            .parent()
            .ok_or_else(|| Error::other("Missing directory"))?,
    )?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    let staged = temp.into_temp_path();
    validate(&fs::read(&staged)?, hash).map_err(Error::other)?;
    let previous = target.with_extension("exe.previous");
    // A running Windows image can be renamed, but cannot be overwritten.
    // The replacement is already durable on the same volume before this step.
    fs::rename(target, &previous)?;
    if let Err(e) = staged.persist_noclobber(target) {
        fs::rename(previous, target)?;
        return Err(e.error);
    }
    Ok(())
}

enum Event {
    #[cfg(windows)]
    Ready(String, PathBuf, Vec<u8>, String),
    Checking,
    Current,
    Downloading(String),
    Installed(String),
    Offer(String),
    Error(&'static str),
}
fn check(send: &Sender<Event>) -> Result<Event> {
    let Some(m) = verify(
        &fetch(
            &format!("{RELEASES}/latest/download/browserust.update"),
            32768,
        )?,
        PUBLIC,
    )?
    else {
        return Ok(Event::Current);
    };
    let v = m.version;
    if !m.assets.contains_key(&asset(&v, package())) {
        return Err("No installer is available for this platform.");
    }
    #[cfg(windows)]
    {
        let path = std::env::current_exe().map_err(|_| "Cannot locate browser.")?;
        if path
            .file_name()
            .and_then(|f| f.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("browserust.exe"))
        {
            let suffix = "Windows-x64.bin";
            if let Some(hash) = m.assets.get(&asset(&v, suffix)) {
                let _ = send.send(Event::Downloading(v.clone()));
                let bytes = fetch(&download(&v, suffix), 134217728)?;
                validate(&bytes, hash)?;
                return Ok(Event::Ready(v, path, bytes, hash.clone()));
            }
        }
    }
    #[cfg(not(windows))]
    let _ = send;
    Ok(Event::Offer(v))
}
#[derive(Default)]
pub struct Updates {
    rx: Option<Receiver<Event>>,
    state: Option<Event>,
    offer: bool,
}
impl Updates {
    pub fn start(&mut self) {
        if self.rx.is_some() || matches!(self.state, Some(Event::Installed(_))) {
            return;
        }

        self.state = Some(Event::Checking);
        let (send, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = check(&send).unwrap_or_else(Event::Error);
            let _ = send.send(result);
        });
    }
    fn status(&self) -> String {
        match &self.state {
            None => "Check for the latest stable release.".into(),
            #[cfg(windows)]
            Some(Event::Ready(..)) => "Installing…".into(),
            Some(Event::Checking) => "Checking GitHub…".into(),
            Some(Event::Current) => "You're up to date.".into(),
            Some(Event::Downloading(v)) => format!("Downloading Browserust {v}…"),
            Some(Event::Installed(v)) => {
                format!("Version {v} installed. Reopen Browserust to use it.")
            }
            Some(Event::Offer(v)) => format!("Version {v} is available."),
            Some(Event::Error(e)) => e.to_string(),
        }
    }
    #[cfg(windows)]
    pub fn startup(&mut self) -> bool {
        // Only wait briefly for a fast connection. Slow/offline checks finish in the background.
        let Some(rx) = self.rx.as_ref() else {
            return false;
        };
        let Ok(mut event) = rx.recv_timeout(Duration::from_millis(1150)) else {
            return false;
        };
        if let Event::Downloading(ref v) = event {
            self.state = Some(Event::Downloading(v.clone()));
            let Ok(done) = rx.recv_timeout(Duration::from_secs(5)) else {
                return false;
            };
            event = done;
        }
        self.finish(event);
        matches!(self.state, Some(Event::Installed(_)))
    }
    fn finish(&mut self, event: Event) {
        #[cfg(windows)]
        let event = match event {
            Event::Ready(v, p, bytes, hash) => {
                if install(&p, &bytes, &hash).is_ok() {
                    Event::Installed(v)
                } else {
                    Event::Offer(v)
                }
            }
            e => e,
        };
        self.offer = matches!(event, Event::Offer(_));
        self.state = Some(event);
        self.rx = None;
    }
    pub fn poll(&mut self, c: &Context) {
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {
                    c.request_repaint_after(Duration::from_millis(250));
                    return;
                }
                Err(_) => self.state = Some(Event::Error("Check interrupted.")),
                Ok(Event::Downloading(v)) => {
                    self.state = Some(Event::Downloading(v));
                    c.request_repaint();
                    return;
                }
                Ok(event) => self.finish(event),
            }
            self.rx = None;
        }
    }
}
impl Browser {
    pub fn update_dialog(&mut self, c: &Context) -> bool {
        if !self.updates.offer || self.panel == Panel::Vault || !self.data.previous.is_empty() {
            return false;
        }
        let mut yes = false;
        let mut later = c.input(|i| i.key_pressed(Key::Escape));
        Modal::new(Id::new("new-release")).show(c,|ui|{
 ui.set_width(358.);
 ui.heading("Update Browserust");
 ui.label(self.updates.status());
 ui.label("Use your system installer to complete this update. Your profile stays on this device.");
 ui.horizontal(|ui|{
 later|=ui.button("Later").clicked();
 yes=panels::primary(ui,"Download update",self.theme().accent);
 });
 });
        if later || yes {
            self.updates.offer = false;
            if yes && let Some(Event::Offer(v)) = &self.updates.state {
                self.open(download(v, package()), false)
            }
            c.request_repaint()
        }
        true
    }
    pub fn update_controls(&mut self, ui: &mut Ui) {
        let t = self.theme();
        let prefs = &mut self.data.prefs;
        if toggle(ui, t, "Check on startup", &mut prefs.updates) {
            self.dirty = true;
        }
        panels::hint(
            ui,
            if cfg!(windows) {
                "Windows installs verified updates automatically. An active session can finish before the new version takes effect."
            } else {
                "Browserust checks for signed releases. Your system needs approval to install packages."
            },
        );
        ui.label(self.updates.status());
        if matches!(self.updates.state, Some(Event::Offer(_)))
            && ui.button("Download update").clicked()
        {
            self.updates.offer = true
        }
        if self.updates.rx.is_none()
            && !matches!(self.updates.state, Some(Event::Installed(_)))
            && ui.button("Check now").clicked()
        {
            self.updates.start()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    #[ignore = "Checks the latest published release against this exact build, without installing"]
    fn published_feed() {
        let data = fetch(
            &format!("{RELEASES}/latest/download/browserust.update"),
            32768,
        )
        .unwrap();
        assert!(verify(&data, PUBLIC).unwrap().is_none());
        let m: Manifest = serde_json::from_slice(&data[64..]).unwrap();
        assert_eq!(m.version, env!("CARGO_PKG_VERSION"));
        for suffix in [
            "Windows-x64.bin",
            "Windows-x64.exe",
            "macOS-x86_64.pkg",
            "macOS-arm64.pkg",
            "Ubuntu24-amd64.deb",
        ] {
            let hash = &m.assets[&asset(&m.version, suffix)];
            assert_eq!(hash.len(), 64);
            if suffix.ends_with(".bin") {
                let payload = fetch(&download(&m.version, suffix), 134217728).unwrap();
                validate(&payload, hash).unwrap();
            }
        }
    }
    #[test]
    fn rejects_forgery_downgrade_and_changed_artifacts() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let pk = key.verifying_key().to_bytes();
        for (s, new) in [("2.3.0", false), ("2.4.0", false), ("2.10.0", true)] {
            let m = format!(r#"{{"version":"{s}","assets":{{}}}}"#);
            let mut b = key.sign(m.as_bytes()).to_bytes().to_vec();
            b.extend(m.bytes());
            assert_eq!(verify(&b, &pk).unwrap().is_some(), new);
            assert!(verify(&b, PUBLIC).is_err());
            b[70] ^= 1;
            assert!(verify(&b, &pk).is_err());
        }
        assert!(version("2.5.0/..").is_none());
        assert!(validate(b"wrong", "").is_err());
    }
    #[cfg(windows)]
    #[test]
    fn replace_running_isolated_copy() {
        use sha2::{Digest, Sha256};
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("browserust.exe");
        if std::env::var_os("BR_UPDATE_SELF_TEST").is_some() {
            let path = std::env::current_exe().unwrap();
            assert!(
                path.file_name().unwrap() == "browserust.exe"
                    && path.parent().unwrap().starts_with(std::env::temp_dir())
            );
            let bytes = std::fs::read(&path).unwrap();
            let hash = format!("{:x}", Sha256::digest(&bytes));
            assert!(install(&path, b"bad", &hash).is_err());
            install(&path, &bytes, &hash).unwrap();
            return;
        }
        std::fs::copy(std::env::current_exe().unwrap(), &p).unwrap();
        assert!(
            std::process::Command::new(&p)
                .env("BR_UPDATE_SELF_TEST", "1")
                .args(["--exact", "updates::tests::replace_running_isolated_copy"])
                .status()
                .unwrap()
                .success()
        );
        assert!(p.with_extension("exe.previous").exists());
        assert!(
            std::process::Command::new(p)
                .arg("--list")
                .output()
                .unwrap()
                .status
                .success()
        );
    }
}
