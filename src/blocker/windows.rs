use super::Rules;
use ::windows::core::{HSTRING, Interface, PWSTR, w};
use egui::Context;
use std::{cell::RefCell, path::Path, rc::Rc};
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, Microsoft::Web::WebView2::Win32::*,
    WebResourceRequestedEventHandler, take_pwstr,
};
use wry::{WebView, WebViewExtWindows};

// Install before the first site script runs, including on subsequent
// navigations. Keep the registration with its tab so settings can revoke it.
// With exceptions, let the host make the per-navigation decision instead of
// sharing the user's allowlist with frame scripts.
pub(crate) fn early_filter(
    view: &WebView,
    id: &mut Option<String>,
    on: bool,
) -> Result<(), String> {
    let webview = view.webview();
    if let Some(key) = id.as_deref() {
        if !on {
            unsafe { webview.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(key)) }
                .map_err(|e| format!("Could not disable the page filter. {e}"))?;
            *id = None;
        }
    } else if on {
        let registration = Rc::new(RefCell::new(None));
        let result = registration.clone();
        let js = HSTRING::from(format!("({})(null)", include_str!("layout.js")));
        AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe {
                webview
                    .AddScriptToExecuteOnDocumentCreated(&js, &handler)
                    .map_err(Into::into)
            }),
            Box::new(move |status, key| {
                status?;
                *result.borrow_mut() = Some(key);
                Ok(())
            }),
        )
        .map_err(|e| format!("Could not prepare early page filtering. {e}"))?;
        *id = registration.take();
    }
    Ok(())
}

// Two native filters cover all network requests. Registering thousands of
// wildcard filters per WebView makes tab creation and wake-up expensive.
fn filters(webview: &ICoreWebView2, old: &Rules, new: &Rules) -> ::windows::core::Result<()> {
    if old.blocked.is_empty() == new.blocked.is_empty() {
        return Ok(());
    }
    let v22 = webview.cast::<ICoreWebView2_22>().ok();
    let all = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
    let sources = COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL;
    for pattern in [w!("https://*"), w!("http://*")] {
        unsafe {
            match (&v22, new.blocked.is_empty()) {
                (Some(v), false) => {
                    v.AddWebResourceRequestedFilterWithRequestSourceKinds(pattern, all, sources)?
                }
                (Some(v), true) => {
                    v.RemoveWebResourceRequestedFilterWithRequestSourceKinds(pattern, all, sources)?
                }
                (None, false) => webview.AddWebResourceRequestedFilter(pattern, all)?,
                (None, true) => webview.RemoveWebResourceRequestedFilter(pattern, all)?,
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
                let request = args.Request()?;
                request.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                let mut method = PWSTR::null();
                request.Method(&mut method)?;
                let method = take_pwstr(method);
                let mut kind = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
                let _ = args.ResourceContext(&mut kind);
                let resource = match kind {
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => {
                        // Both top-level navigations and iframe loads report DOCUMENT.
                        let mut dest = PWSTR::null();
                        if request
                            .Headers()
                            .and_then(|h| h.GetHeader(w!("Sec-Fetch-Dest"), &mut dest))
                            .is_ok()
                            && matches!(take_pwstr(dest).as_str(), "iframe" | "frame")
                        {
                            "subdocument"
                        } else {
                            "document"
                        }
                    }
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
                    | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xhr",
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
                    _ => "other",
                };
                let mut top = PWSTR::null();
                let top = if let Some(webview) = source
                    && webview.Source(&mut top).is_ok()
                {
                    take_pwstr(top)
                } else {
                    String::new()
                };
                if !rules.blocks_request(&uri, &top, resource, &method) {
                    return Ok(());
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
