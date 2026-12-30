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
}
impl Transfer {
    fn new(path: PathBuf, private: bool) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            path,
            received: 0,
            total: None,
            private,
        }
    }
    pub fn label(&self) -> String {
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
            Update::Bytes(id, n, total) => {
                if let Some(t) = self.active_downloads.iter_mut().find(|t| t.id == id) {
                    t.received = n;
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
    Bytes(u64, u64, Option<u64>),
    End(u64, Option<PathBuf>),
    Error,
}
fn post(send: &SendEvent, e: Update) {
    send(Event::Download(e))
}
#[cfg(windows)]
pub type Queue = Rc<std::cell::RefCell<std::collections::VecDeque<Box<dyn FnOnce()>>>>;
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
        BytesReceivedChangedEventHandler, DownloadStartingEventHandler,
        Microsoft::Web::WebView2::Win32::*, StateChangedEventHandler, take_pwstr,
    };
    use windows::core::{HSTRING, Interface, PWSTR};
    use wry::WebViewExtWindows;
    let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let deferral = unsafe { args.GetDeferral()? };
        let (send, dir) = (send.clone(), dir.clone());
        // Leave the native callback before opening a modal system dialog.
        queue.borrow_mut().push_back(Box::new(move || unsafe {
            let configure = || -> windows::core::Result<()> {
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
                args.SetResultFilePath(&HSTRING::from(path.as_path()))?;
                let op = args.DownloadOperation()?;
                let mut item = Transfer::new(path, private);
                let id = item.id;
                let mut total = -1;
                let _ = op.TotalBytesToReceive(&mut total);
                item.total = u64::try_from(total).ok().filter(|n| *n > 0);
                let progress = send.clone();
                let mut last = None::<Instant>;
                op.add_BytesReceivedChanged(
                    &BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                        if let Some(op) = op
                            && last.is_none_or(|t| t.elapsed() >= Duration::from_millis(100))
                        {
                            let mut n = 0;
                            op.BytesReceived(&mut n)?;
                            let _ = op.TotalBytesToReceive(&mut total);
                            post(
                                &progress,
                                Update::Bytes(id, n.max(0) as u64, total.try_into().ok()),
                            );
                            last = Some(Instant::now());
                        }
                        Ok(())
                    })),
                    &mut 0,
                )?;
                let done = send.clone();
                op.add_StateChanged(
                    &StateChangedEventHandler::create(Box::new(move |op, _| {
                        let Some(op) = op else { return Ok(()) };
                        let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                        op.State(&mut state)?;
                        if state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                            let mut path = PWSTR::null();
                            let result = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED
                                && op.ResultFilePath(&mut path).is_ok()
                            {
                                Some(PathBuf::from(take_pwstr(path)))
                            } else {
                                None
                            };
                            post(&done, Update::End(id, result));
                        }
                        Ok(())
                    })),
                    &mut 0,
                )?;
                post(&send, Update::Begin(item));
                Ok(())
            };
            if configure().is_err() {
                let _ = args.SetCancel(true);
                post(&send, Update::Error);
            }
            let _ = deferral.Complete();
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
            let item = Transfer::new(path.clone(), private);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_labels() {
        let mut d = Transfer::new("test".into(), false);
        d.received = 123_450_000;
        assert_eq!(d.label(), "123.45 MB received");
        d.total = Some(1_234_500_000);
        assert_eq!(d.label(), "123.45 MB of 1.23 GB  ·  10%");
        assert_eq!(size(0), "0 B");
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
