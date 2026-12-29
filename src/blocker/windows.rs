use super::Rules;
use ::windows::core::{HSTRING, Interface, PWSTR, w};
use egui::Context;
use std::{cell::RefCell, path::Path, rc::Rc};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler, take_pwstr,
};
use wry::{WebView, WebViewExtWindows};

/// Pre-filter by host in WebView2, so the common case of an ordinary resource
/// need not cross into Rust on the UI thread. The event handler then checks
/// actual URL authority and label boundaries before substituting a response.
fn filters(webview: &ICoreWebView2, old: &Rules, new: &Rules) -> ::windows::core::Result<()> {
    let v22 = webview.cast::<ICoreWebView2_22>().ok();
    let all = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
    let sources = COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL;
    unsafe {
        if old.blocked.is_empty() != new.blocked.is_empty() {
            for dir in super::AD_PATHS {
                let pattern = HSTRING::from(format!("*{dir}*"));
                match (&v22, new.blocked.is_empty()) {
                    (Some(v), false) => v.AddWebResourceRequestedFilterWithRequestSourceKinds(
                        &pattern, all, sources,
                    )?,
                    (Some(v), true) => v.RemoveWebResourceRequestedFilterWithRequestSourceKinds(
                        &pattern, all, sources,
                    )?,
                    (None, false) => webview.AddWebResourceRequestedFilter(&pattern, all)?,
                    (None, true) => webview.RemoveWebResourceRequestedFilter(&pattern, all)?,
                }
            }
        }
        for host in new.blocked.difference(&old.blocked) {
            let pattern = HSTRING::from(format!("*://*{host}*"));
            if let Some(v) = &v22 {
                v.AddWebResourceRequestedFilterWithRequestSourceKinds(&pattern, all, sources)?;
            } else {
                webview.AddWebResourceRequestedFilter(&pattern, all)?;
            }
        }
        for host in old.blocked.difference(&new.blocked) {
            let pattern = HSTRING::from(format!("*://*{host}*"));
            if let Some(v) = &v22 {
                v.RemoveWebResourceRequestedFilterWithRequestSourceKinds(&pattern, all, sources)?;
            } else {
                webview.RemoveWebResourceRequestedFilter(&pattern, all)?;
            }
        }
    }
    Ok(())
}

pub(super) struct Engine {
    rules: Rc<RefCell<Rules>>,
    pending: Option<Rules>,
}

impl Engine {
    pub(super) fn new(_: &Path, rules: Rules) -> Self {
        Self {
            rules: Rc::new(RefCell::new(rules)),
            pending: None,
        }
    }

    pub(super) fn configure(&mut self, rules: Rules) {
        self.pending = Some(rules);
    }

    pub(super) fn ready(&self) -> bool {
        self.pending.is_none()
    }

    pub(super) fn update<'a>(
        &mut self,
        _: &Context,
        views: impl Iterator<Item = &'a WebView>,
    ) -> Result<(), String> {
        if let Some(rules) = self.pending.take() {
            for view in views {
                filters(&view.webview(), &self.rules.borrow(), &rules)
                    .map_err(|e| format!("Could not refresh content blocking. {e}"))?;
            }
            self.rules.replace(rules);
        }
        Ok(())
    }

    pub(super) fn attach(&self, view: &WebView) -> Result<(), String> {
        let rules = self.rules.clone();
        let env = view.environment();
        let webview = view.webview();
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |source, args| {
            let Some(args) = args else { return Ok(()) };
            let rules = rules.borrow();
            unsafe {
                let mut uri = PWSTR::null();
                args.Request()?.Uri(&mut uri)?;
                let mut kind = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
                let _ = args.ResourceContext(&mut kind);
                let subresource = matches!(
                    kind,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE
                        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT
                        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA
                        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET
                );
                if !rules.matches(&take_pwstr(uri), subresource) {
                    return Ok(());
                }
                if !rules.exceptions.is_empty()
                    && let Some(webview) = source
                {
                    let mut top = PWSTR::null();
                    if webview.Source(&mut top).is_ok()
                        && super::domain(&take_pwstr(top))
                            .is_some_and(|host| rules.exceptions.contains(&host))
                    {
                        return Ok(());
                    }
                }
                let response = env.CreateWebResourceResponse(
                    None,
                    403,
                    w!("Blocked by Browserust"),
                    w!("Content-Type: text/plain\r\nCache-Control: no-store\r\nContent-Length: 0\r\n"),
                )?;
                args.SetResponse(&response)?;
            }
            Ok(())
        }));
        // The controller owns its callback. The closure never retains the
        // controller or webview, so closing a tab breaks all references.
        unsafe {
            webview
                .add_WebResourceRequested(&handler, &mut 0)
                .and_then(|_| filters(&webview, &Rules::default(), &self.rules.borrow()))
                .map_err(|e| format!("Could not start content blocking. {e}"))
        }
    }
}
