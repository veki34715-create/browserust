use super::Rules;
use serde_json::json;

fn rules_json(rules: &Rules, extended: bool) -> String {
    let mut list: Vec<_> = rules
        .blocked
        .iter()
        .map(|domain| {
            // Anchor at the authority and require a port or the end of the host.
            // This excludes lookalike domains and hostnames embedded in URL paths.
            let host = domain.replace('.', r"\.");
            let pattern = format!(r"^https?://([^/?#]*[.@])?{host}\.?(:[0-9]+)?/");
            json!({
                "trigger": {"url-filter": pattern},
                "action": {"type": "block"}
            })
        })
        .collect();
    if !rules.blocked.is_empty() {
        for site in [r"youtube\.com", r"youtube-nocookie\.com"] {
            list.extend(super::VIDEO_AD_PATHS.iter().map(|path| {
                let pattern = format!(r"^https?://([^/?#]*[.@])?{site}\.?(:[0-9]+)?{path}/?([?#].*)?$");
                json!({
                    "trigger": {"url-filter": pattern, "resource-type": ["raw","image","script","media"]},
                    "action": {"type":"block"}
                })
            }));
        }
        list.extend(super::AD_PATHS.iter().map(|dir| {
            json!({
                "trigger": {
                    "url-filter": format!("^https?://[^?#]*{dir}"),
                    "url-filter-is-case-sensitive": false,
                    "resource-type": ["script","image","media","style-sheet","raw"]
                },
                "action": {"type":"block"}
            })
        }));
        list.extend(super::AD_FILES.iter().map(|file| {
            let file = file.replace('.', r"\.");
            json!({
                "trigger": {
                    "url-filter": format!(r"^https?://[^?#]*/{file}([?#].*)?$"),
                    "resource-type": ["script","image","media","style-sheet","raw"]
                },
                "action": {"type":"block"}
            })
        }));
    }
    if !rules.exceptions.is_empty() {
        // One final exception instead of duplicating the allowlist across
        // every rule. Match only a top-level host, never its path or query.
        let sites: Vec<_> = rules
            .exceptions
            .iter()
            .map(|host| format!(r"^https?://{}\.?(:[0-9]+)?/", host.replace('.', r"\.")))
            .collect();
        list.push(json!({
            "trigger": {"url-filter": ".*", "if-top-url": sites},
            "action": {"type": "ignore-previous-rules"}
        }));
    }
    let basic = serde_json::Value::Array(list).to_string();
    if !extended || rules.blocked.is_empty() {
        return basic;
    }
    // Concatenate the arrays without materializing tens of thousands of
    // JSON objects on the UI thread. User rules take precedence over EasyList.
    let mut source = String::from_utf8(super::easylist::unpack(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/webkit.z"
    ))))
    .unwrap();
    source.pop();
    source.push(',');
    source.push_str(&basic[1..]);
    source
}

#[cfg(not(windows))]
pub(super) use compiler::Engine;

#[cfg(not(windows))]
mod compiler {
    use super::{Rules, rules_json};
    use egui::Context;
    use sha2::{Digest, Sha256};
    use std::{
        cell::Cell,
        path::{Path, PathBuf},
        rc::Rc,
        time::{Duration, Instant},
    };
    use wry::WebView;

    #[cfg(target_os = "linux")]
    use super::gtk_filter as native;
    #[cfg(target_os = "macos")]
    use super::wk_filter as native;

    pub(super) type ResultSlot = Rc<Cell<Option<Result<native::Filter, String>>>>;
    pub(in crate::blocker) struct Engine {
        path: PathBuf,
        queued: Option<Rules>,
        compiling: Option<(Instant, ResultSlot, [u8; 32])>,
        current: Option<([u8; 32], native::Filter)>,
        enabled: bool,
        fallback: Option<Rules>,
        basic_only: bool,
    }

    impl Engine {
        pub(in crate::blocker) fn new(root: &Path, config: Rules) -> Self {
            Self {
                path: root.join("content-filter"),
                queued: Some(config),
                compiling: None,
                current: None,
                enabled: false,
                fallback: None,
                basic_only: false,
            }
        }

        pub(in crate::blocker) fn configure(&mut self, rules: Rules) {
            self.queued = Some(rules);
            // Old in-flight callbacks retain only their own detached slot.
            self.compiling = None;
            self.fallback = None;
        }

        pub(in crate::blocker) fn ready(&self) -> bool {
            self.queued.is_none() && self.compiling.is_none()
        }

        pub(in crate::blocker) fn update<'a>(
            &mut self,
            ctx: &Context,
            views: impl Iterator<Item = &'a WebView>,
        ) -> Result<(), String> {
            if let Some(rules) = self.queued.take() {
                // Switching protection back on can reuse the last compiled list.
                // Recheck the whole policy, including any site exceptions.
                let source = rules_json(&rules, !self.basic_only);
                let key: [u8; 32] = Sha256::digest(source.as_bytes()).into();
                if rules.blocked.is_empty() || self.current.as_ref().is_some_and(|(k, _)| *k == key)
                {
                    self.enabled = !rules.blocked.is_empty();
                    for view in views {
                        self.attach(view)?;
                    }
                    return Ok(());
                }
                std::fs::create_dir_all(&self.path)
                    .map_err(|e| format!("Could not open the content filter folder. {e}"))?;
                let result = ResultSlot::default();
                native::compile(&self.path, source, result.clone())?;
                if !self.basic_only {
                    self.fallback = Some(rules);
                }
                self.compiling = Some((Instant::now(), result, key));
            }
            if let Some((started, slot, key)) = &self.compiling {
                if let Some(result) = slot.take() {
                    let key = *key;
                    self.compiling = None;
                    if result.is_err() && self.retry_basic(ctx) {
                        return Ok(());
                    }
                    self.fallback = None;
                    self.current = Some((key, result?));
                    self.enabled = true;
                    for view in views {
                        self.attach(view)?;
                    }
                } else if started.elapsed() > Duration::from_secs(30) {
                    self.compiling = None;
                    if self.retry_basic(ctx) {
                        return Ok(());
                    }
                    return Err(
                        "WebKit timed out preparing content blocking. Toggle protection to retry."
                            .into(),
                    );
                } else {
                    // Linux pumps GTK events in update even with no tabs yet.
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }
            Ok(())
        }

        // A system WebKit version may reject an unsupported pattern or
        // exceed its list limit. Keep the local domain/path shield usable.
        fn retry_basic(&mut self, ctx: &Context) -> bool {
            if let Some(rules) = self.fallback.take() {
                self.basic_only = true;
                self.queued = Some(rules);
                ctx.request_repaint();
                return true;
            }
            false
        }

        pub(in crate::blocker) fn basic_only(&self) -> bool {
            self.basic_only && self.enabled
        }

        pub(in crate::blocker) fn attach(&self, view: &WebView) -> Result<(), String> {
            let list = self
                .current
                .as_ref()
                .filter(|_| self.enabled)
                .map(|(_, filter)| filter);
            native::apply(view, list)
        }
    }
}

#[cfg(target_os = "macos")]
mod wk_filter {
    use super::compiler::ResultSlot;
    use block2::RcBlock;
    use objc2::{MainThreadMarker, rc::Retained};
    use objc2_foundation::{NSError, NSString, NSURL};
    use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};
    use std::path::Path;
    use wry::{WebView, WebViewExtMacOS};

    pub(super) type Filter = Retained<WKContentRuleList>;

    pub(super) fn compile(path: &Path, source: String, slot: ResultSlot) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("WebKit requires the main thread.")?;
        let url =
            NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&path.to_string_lossy()), true);
        let id = NSString::from_str("browserust");
        let text = NSString::from_str(&source);
        // All WebKit calls and the completion are on the app's main thread.
        // Retain the list before WebKit releases its borrowed callback value.
        let store = unsafe { WKContentRuleListStore::storeWithURL(Some(&url), mtm) }
            .ok_or("Could not open WebKit's content rule store.")?;
        let keep_alive = store.clone();
        let done = RcBlock::new(move |list: *mut WKContentRuleList, _: *mut NSError| {
            let _store = &keep_alive;
            let rule = unsafe { Retained::retain(list) }
                .ok_or_else(|| "WebKit could not compile content blocking rules.".to_string());
            slot.set(Some(rule));
        });
        unsafe {
            store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&id),
                Some(&text),
                Some(&done),
            );
        }
        Ok(())
    }

    pub(super) fn apply(view: &WebView, filter: Option<&Filter>) -> Result<(), String> {
        let manager = view.manager();
        unsafe {
            manager.removeAllContentRuleLists();
            if let Some(filter) = filter {
                manager.addContentRuleList(filter);
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod gtk_filter {
    use super::compiler::ResultSlot;
    use std::{
        ffi::{CString, c_void},
        os::unix::ffi::OsStrExt,
        path::Path,
        ptr::{NonNull, null_mut},
    };
    use webkit2gtk::{
        UserContentManagerExt, WebViewExt, ffi, gio,
        glib::{self, translate::ToGlibPtr},
    };
    use wry::{WebView, WebViewExtUnix};

    // webkit2gtk has no safe wrapper for the boxed UserContentFilter type.
    // The full reference from save_finish belongs to us until dropped.
    pub(super) struct Filter(NonNull<ffi::WebKitUserContentFilter>);
    impl Drop for Filter {
        fn drop(&mut self) {
            unsafe { ffi::webkit_user_content_filter_unref(self.0.as_ptr()) };
        }
    }

    unsafe extern "C" fn compiled(
        source: *mut glib::gobject_ffi::GObject,
        result: *mut gio::ffi::GAsyncResult,
        data: *mut c_void,
    ) {
        // GIO delivers exactly one callback on the initiating GTK context.
        let slot = unsafe { Box::from_raw(data.cast::<ResultSlot>()) };
        let filter = unsafe {
            ffi::webkit_user_content_filter_store_save_finish(source.cast(), result, null_mut())
        };
        slot.set(Some(NonNull::new(filter).map(Filter).ok_or_else(|| {
            "WebKitGTK could not compile content blocking rules.".to_string()
        })));
    }

    pub(super) fn compile(path: &Path, source: String, slot: ResultSlot) -> Result<(), String> {
        let folder =
            CString::new(path.as_os_str().as_bytes()).map_err(|_| "Invalid filter directory.")?;
        let bytes = glib::Bytes::from_owned(source.into_bytes());
        unsafe {
            let store = ffi::webkit_user_content_filter_store_new(folder.as_ptr());
            if store.is_null() {
                return Err("Could not open WebKitGTK's content filter store.".into());
            }
            // WebKit retains the GBytes and store for the async operation.
            ffi::webkit_user_content_filter_store_save(
                store,
                c"browserust".as_ptr(),
                bytes.to_glib_none().0,
                null_mut(),
                Some(compiled),
                Box::into_raw(Box::new(slot)).cast(),
            );
            glib::gobject_ffi::g_object_unref(store.cast());
        }
        Ok(())
    }

    pub(super) fn apply(view: &WebView, filter: Option<&Filter>) -> Result<(), String> {
        let manager = view
            .webview()
            .user_content_manager()
            .ok_or("The tab has no WebKitGTK content manager.")?;
        manager.remove_all_filters();
        if let Some(filter) = filter {
            unsafe {
                ffi::webkit_user_content_manager_add_filter(
                    manager.to_glib_none().0,
                    filter.0.as_ptr(),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocker::Protection;

    #[test]
    fn compiled_patterns_anchor_hostnames_and_apply_top_site_exceptions_last() {
        let rules = Rules::new(
            &Protection {
                custom: vec!["ads.example.invalid".into(), "*.evil".into()],
                exceptions: vec!["example.org".into()],
                ..Default::default()
            },
            false,
        );
        let json: serde_json::Value = serde_json::from_str(&rules_json(&rules, false)).unwrap();
        let list = json.as_array().unwrap();
        assert_eq!(
            list.len(),
            crate::blocker::count()
                + 2
                + crate::blocker::AD_PATHS.len()
                + crate::blocker::AD_FILES.len()
                + 2 * crate::blocker::VIDEO_AD_PATHS.len()
        );
        let extended: serde_json::Value = serde_json::from_str(&rules_json(&rules, true)).unwrap();
        let all = extended.as_array().unwrap();
        assert!(all.len() > list.len() + 50_000);
        assert!(all.ends_with(list));
        assert_eq!(rules_json(&Rules::default(), true), "[]");
        let last = list.last().unwrap();
        assert_eq!(last["action"]["type"], "ignore-previous-rules");
        assert_eq!(
            last["trigger"]["if-top-url"][0],
            r"^https?://example\.org\.?(:[0-9]+)?/"
        );
        assert!(list.iter().any(|rule| {
            let pattern = rule["trigger"]["url-filter"].as_str().unwrap();
            pattern.starts_with("^https?://")
                && pattern.ends_with(r"ads\.example\.invalid\.?(:[0-9]+)?/")
        }));
    }
}
