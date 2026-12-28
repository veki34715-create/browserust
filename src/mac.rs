//! Send AppKit menu actions through the same command path as the Rust controls.
//! These remain available when the first responder is WKWebView.
use eframe::egui::Context;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags as Mods, NSMenu, NSMenuItem};
use objc2_foundation::{MainThreadMarker, NSObject, NSString};
use std::sync::mpsc::{Receiver, Sender, channel};

struct State {
    tx: Sender<(&'static str, bool)>,
    ctx: Context,
}

// Menu, label, key equivalent, shift modifier, and Browserust action.
const ITEMS: &[(&str, &str, &str, bool, &str)] = &[
    ("File", "New Tab", "t", false, "T"),
    ("File", "New Regular Tab", "n", false, "N"),
    ("File", "New Private Tab", "n", true, "N"),
    ("File", "Reopen Closed Tab", "t", true, "T"),
    ("File", "Close Tab", "w", false, "W"),
    ("File", "Print…", "p", false, "P"),
    ("View", "Focus Address Bar", "l", false, "L"),
    ("View", "Quick Switch", "k", false, "K"),
    ("View", "Find on Page", "f", false, "F"),
    ("View", "Split View", "e", true, "E"),
    ("View", "Search Tabs", "a", true, "A"),
    ("View", "Show or Hide Bookmarks Bar", "b", true, "B"),
    ("View", "Zoom In", "=", false, "Plus"),
    ("View", "Zoom Out", "-", false, "Minus"),
    ("View", "Actual Size", "0", false, "0"),
    ("View", "Toggle Full Screen", "f", false, "F11"),
    ("Go", "Back", "[", false, "Back"),
    ("Go", "Forward", "]", false, "Forward"),
    ("Go", "Reload", "r", false, "R"),
    ("Go", "History", "h", true, "H"),
    ("Go", "Downloads", "j", false, "J"),
    ("Go", "Bookmark This Page", "d", false, "D"),
    ("Go", "Show Bookmarks", "o", true, "O"),
    ("Go", "Settings…", ",", false, "Settings"),
];

define_class!(
    // SAFETY: NSObject has no extra subclassing requirements and MenuTarget
    // only receives its own tagged menu items on the AppKit main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    struct MenuTarget;
    impl MenuTarget {
        #[unsafe(method(browserustQuit:))]
        fn request_quit(&self,_sender:&NSMenuItem) {
            let state=self.ivars();
            let _=state.tx.send(("Quit",false));
            state.ctx.request_repaint();
        }
        #[unsafe(method(browserustCommand:))]
        fn invoke(&self, sender: &NSMenuItem) {
            if let Some(&(_,_,_,shift,key)) = ITEMS.get(sender.tag() as usize) {
                let state=self.ivars();
                let _ = state.tx.send((key,shift));
                state.ctx.request_repaint();
            }
        }
    }
);

pub struct AppMenu {
    _target: Retained<MenuTarget>,
    go: Retained<NSMenu>,
    rx: Receiver<(&'static str, bool)>,
}
impl AppMenu {
    pub fn install(ctx: &Context) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let menu = NSApplication::sharedApplication(mtm).mainMenu()?;
        let (tx, rx) = channel();
        let this = MenuTarget::alloc(mtm).set_ivars(State {
            tx,
            ctx: ctx.clone(),
        });
        // SAFETY: NSObject init on the freshly allocated, initialized subclass.
        let target: Retained<MenuTarget> = unsafe { msg_send![super(this), init] };
        if let Some(app) = menu.itemAtIndex(0).and_then(|i| i.submenu()) {
            for i in 0..app.numberOfItems() {
                if let Some(item) = app.itemAtIndex(i)
                    && item.action() == Some(sel!(terminate:))
                {
                    unsafe {
                        item.setTarget(Some(&target));
                        item.setAction(Some(sel!(browserustQuit:)));
                    }
                }
            }
        }
        let mut go = None;
        for group in ["File", "View", "Go"] {
            let item = NSMenuItem::new(mtm);
            let section = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(group));
            item.setSubmenu(Some(&section));
            menu.addItem(&item);
            for (idx, &(g, label, key, shift, action)) in ITEMS.iter().enumerate() {
                if g != group {
                    continue;
                }
                // SAFETY: The action takes exactly the NSMenuItem sender.
                // AppMenu holds its target for the lifetime of the browser.
                let button = unsafe {
                    let b = NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &NSString::from_str(label),
                        Some(sel!(browserustCommand:)),
                        &NSString::from_str(key),
                    );
                    b.setTarget(Some(&target));
                    b
                };
                let mut mods = Mods::Command;
                if shift {
                    mods |= Mods::Shift;
                }
                if action == "F11" {
                    mods |= Mods::Control;
                }
                button.setKeyEquivalentModifierMask(mods);
                button.setTag(idx as isize);
                section.addItem(&button)
            }
            if group == "Go" {
                go = Some(section);
            }
        }
        Some(Self {
            _target: target,
            go: go?,
            rx,
        })
    }
    pub fn take(&self) -> Option<(&'static str, bool)> {
        self.rx.try_recv().ok()
    }
    pub fn test_back(&self) {
        self.go.performActionForItemAtIndex(0)
    }
}

use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSBundle, NSError};
use std::sync::Mutex;
static LINKS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static WAKE: Mutex<Option<Context>> = Mutex::new(None);
static MESSAGE: Mutex<Option<&'static str>> = Mutex::new(None);

define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[ivars=()]
    pub struct LinkTarget;
    impl LinkTarget {
        #[unsafe(method(browserustURL:reply:))]
        fn open_link(&self,event:&NSAppleEventDescriptor,_reply:*mut NSAppleEventDescriptor){
            if let Some(s)=event.paramDescriptorForKeyword(u32::from_be_bytes(*b"----")).and_then(|d|d.stringValue()){
                let url=s.to_string();
                if super::allowed(&url) && url.len()<=65536 {
                    LINKS.lock().unwrap().push(url);
                    if let Some(ctx)=WAKE.lock().unwrap().as_ref(){ctx.request_repaint();}
                }
            }
        }
    }
);
pub fn listen() -> Retained<LinkTarget> {
    let mtm = MainThreadMarker::new().unwrap();
    let this = LinkTarget::alloc(mtm).set_ivars(());
    let target: Retained<LinkTarget> = unsafe { msg_send![super(this), init] };
    let id = u32::from_be_bytes(*b"GURL");
    // Install before launching the event loop so a cold-start URL is retained.
    unsafe {
        NSAppleEventManager::sharedAppleEventManager()
            .setEventHandler_andSelector_forEventClass_andEventID(
                &target,
                sel!(browserustURL:reply:),
                id,
                id,
            )
    };
    target
}
pub fn take_links(c: &Context) -> Vec<String> {
    WAKE.lock().unwrap().get_or_insert_with(|| c.clone());
    std::mem::take(&mut *LINKS.lock().unwrap())
}
pub fn status() -> Option<&'static str> {
    *MESSAGE.lock().unwrap()
}
pub fn make_default(c: &Context) {
    if objc2::available!(macos = 12.0) {
        set_scheme(c.clone(), "https");
    } else {
        *MESSAGE.lock().unwrap() = Some("Choose Browserust under General in System Preferences.");
    }
}
fn set_scheme(c: Context, scheme: &'static str) {
    let done = block2::RcBlock::new(move |err: *mut NSError| {
        if err.is_null() && scheme == "https" {
            set_scheme(c.clone(), "http");
            return;
        }
        *MESSAGE.lock().unwrap() = Some(if err.is_null() {
            "Browserust is the default web browser."
        } else {
            "Choose Browserust under Default web browser in System Settings."
        });
        c.request_repaint();
    });
    objc2_app_kit::NSWorkspace::sharedWorkspace()
        .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
            &NSBundle::mainBundle().bundleURL(),
            &NSString::from_str(scheme),
            Some(&done),
        );
}
