//! Use the OS-selected Downloads folder even if it is redirected. Don't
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

#[cfg(not(windows))]
pub fn start(dir: Option<&Path>, p: &mut PathBuf) -> bool {
    if let Some(path) = dir.and_then(|d| destination(d, p).ok()) {
        *p = path;
        true
    } else {
        false
    }
}

#[cfg(windows)]
pub fn attach(
    view: &wry::WebView,
    dir: Option<PathBuf>,
    started: impl Fn() + 'static,
) -> Result<(), String> {
    use webview2_com::{
        DownloadStartingEventHandler, Microsoft::Web::WebView2::Win32::*, take_pwstr,
    };
    use windows::core::{HSTRING, Interface, PWSTR};
    use wry::WebViewExtWindows;
    let Some(dir) = dir else {
        return Err("Downloads folder unavailable.".into());
    };
    let web = view.webview();
    let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        unsafe {
            let mut raw = PWSTR::null();
            args.ResultFilePath(&mut raw)?;
            let original = PathBuf::from(take_pwstr(raw));
            let Ok(path) = destination(&dir, &original) else {
                args.SetCancel(true)?;
                return Ok(());
            };
            // Leave WebView2's native download progress, security warnings,
            // cancellation and conflict handling enabled.
            if original != path {
                args.SetResultFilePath(&HSTRING::from(path.as_path()))?;
            }
        }
        started();
        Ok(())
    }));
    unsafe {
        web.cast::<ICoreWebView2_4>()
            .and_then(|v| v.add_DownloadStarting(&handler, &mut 0))
            .map_err(|e| format!("Could not configure downloads. {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
