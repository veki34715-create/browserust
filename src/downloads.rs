//! Ask for a destination, starting at the OS Downloads folder. Don't
//! derive filenames from a URL (downloads may come from POST or blob:).
use std::{
    io,
    path::{Path, PathBuf},
};

pub fn folder() -> Option<PathBuf> {
    let users = directories::UserDirs::new()?;
    Some(
        users
            .download_dir()
            .map(Path::to_owned)
            .unwrap_or_else(|| users.home_dir().join("Downloads")),
    )
    .filter(|p| p.is_absolute())
}

fn name(suggested: &Path) -> String {
    let file = suggested
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Download");
    let clean: String = file.chars().map(|c| {
        if c.is_control() || matches!(c, '/'|'\\'|':'|'*'|'?'|'"'|'<'|'>'|'|'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') { '_' } else { c }
    }).collect();
    let clean = clean.trim_matches(['.', ' ']);
    let stem = clean
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if clean.is_empty() {
        return "Download".into();
    }
    let reserved = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.chars().count() == 4
        && stem.ends_with(|c: char| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³')));
    let mut result = if reserved {
        format!("_{clean}")
    } else {
        clean.to_owned()
    };
    if result.len() > 180 {
        let suffix = Path::new(&result)
            .extension()
            .and_then(|s| s.to_str())
            .filter(|s| s.len() <= 16)
            .map(|s| format!(".{s}"))
            .unwrap_or_default();
        result.truncate(result.floor_char_boundary(160));
        result.push_str(&suffix);
    }
    result
}

fn next(dir: &Path, file: &str, n: usize) -> PathBuf {
    if n == 0 {
        return dir.join(file);
    }
    let (base, ext) = file
        .rsplit_once('.')
        .map_or((file, String::new()), |(stem, ext)| {
            (stem, format!(".{ext}"))
        });
    dir.join(format!("{base} ({n}){ext}"))
}

fn destination(dir: &Path, proposed: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let file = name(proposed);
    for n in 0..10_000 {
        let p = next(dir, &file, n);
        match p.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(p),
            Err(e) => return Err(e),
            _ => {}
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}

pub fn save(dir: &Path, suggested: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    use io::Write;
    std::fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    let file = name(Path::new(suggested));
    for n in 0..10_000 {
        let p = next(dir, &file, n);
        match temp.persist_noclobber(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => temp = e.file,
            Err(e) => return Err(e.error),
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}

use super::{Browser, Event, Panel};
use std::rc::Rc;
#[cfg(not(target_os = "macos"))]
use std::time::{Duration, Instant};

pub struct Transfer {
    pub id: u64,
    pub path: PathBuf,
    pub received: u64,
    pub total: Option<u64>,
    pub private: bool,
    pub paused: bool,
    #[cfg(target_os = "linux")]
    pub handle: Option<gtk::glib::SendWeakRef<webkit2gtk::Download>>,
}
impl Transfer {
    fn new(path: PathBuf, private: bool) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            path,
            received: 0,
            paused: false,
            #[cfg(target_os = "linux")]
            handle: None,
            total: None,
            private,
        }
    }
    pub fn label(&self) -> String {
        if self.paused {
            return format!("Paused  ·  {}", size(self.received));
        }
        if let Some(total) = self.total.filter(|&n| n > 0 && self.received >= n) {
            return format!("{} of {}  ·  Review", size(self.received), size(total));
        }
        match self.total.filter(|&n| n > 0) {
            Some(n) => format!(
                "{} of {}  ·  {}%",
                size(self.received),
                size(n),
                ((self.received as f64 / n as f64) * 100.).min(99.) as u64
            ),
            None => format!("{} received", size(self.received)),
        }
    }
}
pub fn size(n: u64) -> String {
    match n {
        0..=999 => format!("{n} B"),
        1000..=999_999 => format!("{:.1} KB", n as f64 / 1e3),
        1_000_000..=999_999_999 => format!("{:.2} MB", n as f64 / 1e6),
        _ => format!("{:.2} GB", n as f64 / 1e9),
    }
}
type SendEvent = Rc<dyn Fn(Event)>;
pub fn pick_folder(dir: Option<&Path>, for_file: &str) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(format!("Choose folder for {for_file}"));
    if let Some(d) = dir.filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(d);
    }
    dialog.pick_folder()
}
fn choose(dir: Option<&Path>, suggested: &Path, automatic: bool) -> io::Result<Option<PathBuf>> {
    let selected = if automatic {
        Some(dir.ok_or(io::ErrorKind::NotFound)?.to_owned())
    } else {
        pick_folder(dir, &name(suggested))
    };
    selected
        .map(|folder| destination(&folder, suggested))
        .transpose()
}

impl Browser {
    pub fn download_event(&mut self, source: u64, e: Update) {
        match e {
            Update::Begin(item) => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.generation == source) {
                    t.transfers += 1;
                }
                self.active_downloads.insert(0, item);
                self.unread_download = self.panel != Panel::Downloads;
            }
            #[cfg(not(target_os = "macos"))]
            Update::Bytes(id, n, total, paused) => {
                if let Some(t) = self.active_downloads.iter_mut().find(|t| t.id == id) {
                    t.received = n;
                    t.paused = paused;
                    t.total = total.filter(|&x| x > 0 && x != u64::MAX);
                }
            }
            Update::End(id, result) => {
                let Some(i) = self.active_downloads.iter().position(|t| t.id == id) else {
                    return;
                };
                let item = self.active_downloads.remove(i);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.generation == source) {
                    t.transfers = t.transfers.saturating_sub(1);
                }
                if let Some(path) = result {
                    if !item.private {
                        self.remember_download(path.display().to_string());
                    }
                    self.flash("Download complete");
                } else {
                    self.flash("Download canceled or interrupted");
                }
            }
            Update::Error => self.flash("Could not save in this folder"),
        }
    }
}
pub enum Update {
    Begin(Transfer),
    #[cfg(not(target_os = "macos"))]
    Bytes(u64, u64, Option<u64>, bool),
    End(u64, Option<PathBuf>),
    Error,
}
fn post(send: &SendEvent, e: Update) {
    send(Event::Download(e))
}
#[cfg(windows)]
type Pending = Box<dyn FnOnce() -> Option<Watch>>;
#[cfg(windows)]
pub type Queue = Rc<std::cell::RefCell<std::collections::VecDeque<Pending>>>;

#[cfg(windows)]
pub struct Watch {
    pub id: u64,
    op: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation,
    send: SendEvent,
    dialog: Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_9>,
    offered: bool,
    next: Instant,
    last: Option<(u64, Option<u64>, bool)>,
}

#[cfg(windows)]
impl Watch {
    pub fn review(&self) -> bool {
        self.dialog
            .as_ref()
            .is_some_and(|web| unsafe { web.OpenDefaultDownloadDialog().is_ok() })
    }
    pub fn control(&mut self, cancel: bool) -> bool {
        self.next = Instant::now();
        unsafe {
            if cancel {
                self.op.Cancel()
            } else if self.last.is_some_and(|p| p.2) {
                self.op.Resume()
            } else {
                self.op.Pause()
            }
        }
        .is_ok()
    }
    // A transfer can receive its final bytes while the user is still in the picker.
    // Read a live snapshot even when WebView2 has no new change event to deliver.
    pub fn tick(&mut self, ctx: &egui::Context) -> bool {
        use webview2_com::{Microsoft::Web::WebView2::Win32::*, take_pwstr};
        use windows::core::PWSTR;
        let now = Instant::now();
        if now >= self.next {
            unsafe {
                let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NONE;
                let valid = self.op.State(&mut state).is_ok();
                let _ = self.op.InterruptReason(&mut reason);
                let paused = reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED;
                if !valid
                    || state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED
                    || (state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED && !paused)
                {
                    let mut raw = PWSTR::null();
                    let path = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED
                        && self.op.ResultFilePath(&mut raw).is_ok()
                    {
                        Some(PathBuf::from(take_pwstr(raw)))
                    } else {
                        None
                    };
                    post(&self.send, Update::End(self.id, path));
                    return false;
                }
                let mut n = 0;
                let mut total = -1;
                let _ = self.op.TotalBytesToReceive(&mut total);
                if self.op.BytesReceived(&mut n).is_ok() {
                    let sample = (n.max(0) as u64, total.try_into().ok(), paused);
                    if !self.offered
                        && total > 0
                        && n >= total
                        && !paused
                        && self.last == Some(sample)
                    {
                        self.offered = self.review();
                    }
                    if self.last != Some(sample) {
                        self.last = Some(sample);
                        post(
                            &self.send,
                            Update::Bytes(self.id, sample.0, sample.1, paused),
                        );
                    }
                }
                self.next = now + Duration::from_millis(if paused { 850 } else { 160 });
            }
        }
        ctx.request_repaint_after(self.next.saturating_duration_since(now));
        true
    }
}
#[cfg(windows)]
pub fn attach(
    view: &wry::WebView,
    dir: Option<PathBuf>,
    automatic: bool,
    private: bool,
    send: SendEvent,
    queue: Queue,
    ctx: egui::Context,
) -> Result<(), String> {
    use webview2_com::{
        DownloadStartingEventHandler, Microsoft::Web::WebView2::Win32::*, take_pwstr,
    };
    use windows::core::{HSTRING, Interface, PWSTR};
    use wry::WebViewExtWindows;
    let handler = DownloadStartingEventHandler::create(Box::new(move |sender, args| {
        let Some(args) = args else { return Ok(()) };
        let deferral = unsafe { args.GetDeferral()? };
        let (send, dir) = (send.clone(), dir.clone());
        // Leave the native callback before opening a modal system dialog.
        queue.borrow_mut().push_back(Box::new(move || unsafe {
            let mut watch = None;
            let mut configure = || -> windows::core::Result<()> {
                let mut raw = PWSTR::null();
                args.ResultFilePath(&mut raw)?;
                let proposed = PathBuf::from(take_pwstr(raw));
                let path = match choose(dir.as_deref(), &proposed, automatic) {
                    Ok(Some(p)) => p,
                    Ok(None) => return args.SetCancel(true),
                    Err(_) => {
                        post(&send, Update::Error);
                        return args.SetCancel(true);
                    }
                };
                args.SetHandled(false)?;
                args.SetResultFilePath(&HSTRING::from(path.as_path()))?;
                let op = args.DownloadOperation()?;
                let item = Transfer::new(path, private);
                watch = Some(Watch {
                    id: item.id,
                    op,
                    send: send.clone(),
                    dialog: sender.as_ref().and_then(|w| w.cast().ok()),
                    offered: false,
                    next: Instant::now(),
                    last: None,
                });
                post(&send, Update::Begin(item));
                Ok(())
            };
            if configure().is_err() {
                let _ = args.SetCancel(true);
                post(&send, Update::Error);
            }
            if deferral.Complete().is_err() {
                if let Some(item) = watch {
                    post(&send, Update::End(item.id, None));
                }
                return None;
            }
            watch
        }));
        ctx.request_repaint();
        Ok(())
    }));
    unsafe {
        view.webview()
            .cast::<ICoreWebView2_4>()
            .and_then(|v| v.add_DownloadStarting(&handler, &mut 0))
            .map_err(|e| format!("Could not configure downloads. {e}"))
    }
}

#[cfg(target_os = "linux")]
pub fn attach(
    view: &wry::WebView,
    dir: Option<PathBuf>,
    automatic: bool,
    private: bool,
    send: SendEvent,
) {
    use gtk::prelude::{ObjectExt, WidgetExt};
    use webkit2gtk::{DownloadExt, URIResponseExt, WebContextExt, WebViewExt};
    use wry::WebViewExtUnix;
    let web = view.webview();
    let Some(context) = web.context() else { return };
    let weak = web.downgrade();
    let handler = context.connect_download_started(move |_, dl| {
        let Some(owner) = weak.upgrade() else { return };
        if dl.web_view().as_ref() != Some(&owner) {
            return;
        }
        let (send, dir) = (send.clone(), dir.clone());
        dl.connect_decide_destination(move |dl, hint| {
            let path = match choose(dir.as_deref(), Path::new(hint), automatic) {
                Ok(Some(p)) => p,
                other => {
                    if other.is_err() {
                        post(&send, Update::Error);
                    }
                    dl.cancel();
                    return true;
                }
            };
            let mut item = Transfer::new(path.clone(), private);
            item.handle = Some(dl.downgrade().into());
            let id = item.id;
            let progress = send.clone();
            let last = std::cell::Cell::new(None::<Instant>);
            dl.connect_received_data(move |dl, _| {
                if last
                    .get()
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(100))
                {
                    post(
                        &progress,
                        Update::Bytes(
                            id,
                            dl.received_data_length(),
                            dl.response().map(|r| r.content_length()),
                            false,
                        ),
                    );
                    last.set(Some(Instant::now()));
                }
            });
            let failed = send.clone();
            dl.connect_failed(move |_, _| post(&failed, Update::End(id, None)));
            let done = send.clone();
            let target = path.clone();
            dl.connect_finished(move |_| post(&done, Update::End(id, Some(target.clone()))));
            post(&send, Update::Begin(item));
            dl.set_destination(&path.to_string_lossy());
            true
        });
    });
    let token = std::cell::Cell::new(Some(handler));
    web.connect_destroy(move |_| {
        if let Some(h) = token.take() {
            context.disconnect(h)
        }
    });
}

#[cfg(target_os = "macos")]
pub fn configure<'a>(
    builder: wry::WebViewBuilder<'a>,
    dir: Option<PathBuf>,
    automatic: bool,
    private: bool,
    send: SendEvent,
) -> wry::WebViewBuilder<'a> {
    // WKWebView's completion callback in Wry doesn't include the selected path.
    let pending = Rc::new(std::cell::RefCell::new(Vec::new()));
    let active = pending.clone();
    let start = send.clone();
    builder
        .with_download_started_handler(move |url, path| {
            match choose(dir.as_deref(), path, automatic) {
                Ok(Some(p)) => {
                    *path = p.clone();
                    let item = Transfer::new(p.clone(), private);
                    active.borrow_mut().push((url, item.id, p));
                    post(&start, Update::Begin(item));
                    true
                }
                other => {
                    if other.is_err() {
                        post(&start, Update::Error);
                    }
                    false
                }
            }
        })
        .with_download_completed_handler(move |url, _, ok| {
            let mut list = pending.borrow_mut();
            if let Some(i) = list.iter().position(|(key, _, _)| *key == url) {
                let (_, id, path) = list.remove(i);
                post(&send, Update::End(id, ok.then_some(path)));
            }
        })
}

#[derive(PartialEq)]
pub struct FileStamp {
    pub size: u64,
    modified: std::time::SystemTime,
    created: Option<std::time::SystemTime>,
}
impl FileStamp {
    pub fn read(path: &Path) -> Option<Self> {
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        Some(Self {
            size: meta.len(),
            modified: meta.modified().ok()?,
            created: meta.created().ok(),
        })
    }
    pub fn delete(&self, path: &Path) -> bool {
        Self::read(path).as_ref() == Some(self) && std::fs::remove_file(path).is_ok()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deleted_files_are_verified_before_removal() {
        let dir = tempfile::tempdir().unwrap();
        let file = save(dir.path(), "notes.txt", b"old").unwrap();
        let stamp = FileStamp::read(&file).unwrap();
        std::fs::write(&file, b"new version").unwrap();
        assert!(!stamp.delete(&file));
        assert!(FileStamp::read(&file).unwrap().delete(&file));
        assert!(!file.exists());
        assert!(FileStamp::read(dir.path()).is_none());
    }
    #[test]
    fn progress_labels() {
        let mut d = Transfer::new("test".into(), false);
        d.received = 123_450_000;
        assert_eq!(d.label(), "123.45 MB received");
        d.total = Some(1_234_500_000);
        assert_eq!(d.label(), "123.45 MB of 1.23 GB  ·  10%");
        assert_eq!(size(0), "0 B");
        d.received = 1_234_500_000;
        assert!(d.label().contains("Review"));
        d.paused = true;
        assert!(d.label().contains("Paused"));
    }
    #[test]
    fn stays_in_folder_even_with_untrusted_names() {
        let tmp = tempfile::tempdir().unwrap();
        for input in [
            "../folder/../../photo.jpg",
            "a\\b:meta",
            "../CON.txt",
            "foo\u{202e}.txt",
            "NUL",
            "..",
            "..//",
            "report?.csv",
        ] {
            let path = destination(tmp.path(), Path::new(input)).unwrap();
            assert_eq!(path.parent(), Some(tmp.path()));
            assert!(
                !path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .contains(['\\', ':', '?', '\u{202e}'])
            );
        }
        assert_eq!(name(Path::new("CON.TXT")), "_CON.TXT");
    }
    #[test]
    fn never_replaces_a_previous_download() {
        let tmp = tempfile::tempdir().unwrap();
        let a = save(tmp.path(), "notes.txt", b"old").unwrap();
        let b = save(tmp.path(), "notes.txt", b"new").unwrap();
        assert_eq!(std::fs::read(a).unwrap(), b"old");
        assert_eq!(b.file_name().unwrap(), "notes (1).txt");
        assert_eq!(std::fs::read(b).unwrap(), b"new");
        assert_eq!(
            destination(tmp.path(), Path::new("notes.txt")).unwrap(),
            tmp.path().join("notes (2).txt")
        );
    }
}
