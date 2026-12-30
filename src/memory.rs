//! Pause immediately, or release a clean hidden page after one asynchronous check.
//! Use deadlines so idle tabs do not cause a permanent background polling loop.
use super::*;

const WARM_TABS: usize = 3;
const GRACE: Duration = Duration::from_secs(30);

// Give the document time to finish loading and compiling scripts. Only
// transition once per load. Repeated calls during playback can fault the
// same pages back into memory and cause stutter.
#[cfg(windows)]
const SETTLE: Duration = Duration::from_secs(10);

#[cfg(windows)]
#[derive(Default)]
struct PageMemory {
    loaded: Option<Instant>,
    low: bool,
}

#[cfg(windows)]
impl PageMemory {
    fn target(&self, now: Instant, enabled: bool) -> (bool, Option<Duration>) {
        if enabled && let Some(loaded) = self.loaded {
            let age = now.saturating_duration_since(loaded);
            if age >= SETTLE {
                return (true, None);
            }
            return (false, Some(SETTLE - age));
        }
        (false, None)
    }

    fn set(&mut self, view: &WebView, low: bool) {
        if self.low != low {
            platform::low_memory(view, low);
            self.low = low;
        }
    }
}

#[derive(Default)]
pub struct Pause {
    #[cfg(windows)]
    memory: PageMemory,
    check: Option<Receiver<bool>>,
    protected: bool,
    // The pending completion handler checks this exact request, even if the
    // user switches away, back, then away again before WebView2 replies.
    #[cfg(windows)]
    ticket: Option<std::rc::Rc<std::cell::Cell<Option<bool>>>>,
}

impl Pause {
    #[cfg(windows)]
    pub fn loading(&mut self, finished: bool) {
        self.memory.loaded = finished.then(Instant::now);
    }

    #[cfg(windows)]
    fn foreground(&mut self, view: &WebView, enabled: bool) -> Option<Duration> {
        let (low, next) = self.memory.target(Instant::now(), enabled);
        self.memory.set(view, low);
        next
    }

    // Use this only for hidden views that stay live (e.g. background audio).
    // For suspended views WebView2 owns the memory level until Resume.
    fn background(&mut self, _view: &WebView) {
        #[cfg(windows)]
        if self.ticket.is_none() {
            self.memory.set(_view, true);
        }
    }

    pub fn has_edits(&self) -> bool {
        self.protected
    }
    pub fn paused(&self) -> bool {
        #[cfg(windows)]
        return self.ticket.as_ref().is_some_and(|s| s.get() == Some(true));
        #[cfg(not(windows))]
        false
    }

    pub fn cancel_check(&mut self) {
        self.check = None;
        self.protected = false;
    }

    /// Only a boolean leaves the engine. A late reply cannot affect a new
    /// selection or document because those drop the old receiver.
    fn disposable(&mut self, view: &WebView, ctx: &Context) -> Option<bool> {
        if self.protected {
            return Some(false);
        }
        if self.check.is_none() {
            let (tx, rx) = channel();
            let redraw = ctx.clone();
            let probe = r#"(() => {
                if(document.readyState!=='complete'||document.designMode==='on')return false;
                for(const n of document.querySelectorAll('audio,video,input,textarea,select,[contenteditable]')){
                    if(n.isContentEditable || n.paused===false) return false;
                    if(n.tagName==='SELECT'){
                        if(Array.from(n.options).some(o=>o.selected!==o.defaultSelected))return false;
                    }else if(n.tagName==='TEXTAREA'||n.tagName==='INPUT'){
                        if(n.type!=='hidden' && (n.value!==n.defaultValue || n.checked!==n.defaultChecked))return false;
                    }
                }
                return true;
            })()"#;
            if view
                .evaluate_script_with_callback(probe, move |r| {
                    let _ = tx.send(matches!(r.as_str(), "true" | "1"));
                    redraw.request_repaint();
                })
                .is_err()
            {
                self.protected = true;
                return Some(false);
            }
            self.check = Some(rx);
        }
        let answer = match self.check.as_ref()?.try_recv() {
            Ok(yes) => yes,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => false,
        };
        self.check = None;
        self.protected = !answer;
        Some(answer)
    }

    pub fn resume(&mut self, view: &WebView) {
        self.cancel_check();
        #[cfg(windows)]
        if self.ticket.take().is_some() {
            use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
            use windows::core::Interface;
            use wry::WebViewExtWindows;
            if let Ok(engine) = view.webview().cast::<ICoreWebView2_3>() {
                let _ = unsafe { engine.Resume() };
            }
        }
        #[cfg(not(windows))]
        let _ = view;
    }

    #[cfg(windows)]
    fn request(&mut self, view: &WebView, ctx: &Context) {
        use webview2_com::{
            Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler,
        };
        use windows::core::Interface;
        use wry::WebViewExtWindows;
        let Ok(engine) = view.webview().cast::<ICoreWebView2_3>() else {
            return;
        };
        // Avoid mixing a manually lowered target with an outstanding suspend.
        self.memory.set(view, false);
        let ticket = std::rc::Rc::new(std::cell::Cell::new(None));
        let current = std::rc::Rc::downgrade(&ticket);
        self.ticket = Some(ticket);
        let ctx = ctx.clone();
        let wake = engine.clone();
        let done = TrySuspendCompletedHandler::create(Box::new(move |result, ok| {
            let success = result.is_ok() && ok;
            if let Some(ticket) = current.upgrade() {
                ticket.set(Some(success));
                ctx.request_repaint();
            } else if success {
                // A late completion must never leave the foreground page paused.
                let _ = unsafe { wake.Resume() };
            }
            Ok(())
        }));
        if unsafe { engine.TrySuspend(&done) }.is_err() {
            self.ticket.as_ref().unwrap().set(Some(false));
        }
    }
}

fn audible(view: &WebView) -> bool {
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
        use windows::core::Interface;
        use wry::WebViewExtWindows;
        let mut playing = windows::core::BOOL::default();
        (unsafe {
            view.webview()
                .cast::<ICoreWebView2_8>()
                .and_then(|v| v.IsDocumentPlayingAudio(&mut playing))
                .is_err()
        }) || playing.as_bool()
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        view.webview().is_playing_audio()
    }
    #[cfg(target_os = "macos")]
    {
        let _ = view;
        // WKWebView schedules inactive content. The switch probe also checks HTML media.
        false
    }
}

fn deadline(minutes: u32, overflow: bool) -> Option<Duration> {
    if overflow {
        Some(GRACE)
    } else {
        (minutes > 0).then(|| Duration::from_secs(u64::from(minutes) * 60))
    }
}

// Track the small set of warm pages in one pass without allocating or
// sorting the tab list while scrolling or resizing a window.
#[derive(Default)]
struct Recent([Option<(Instant, u64)>; WARM_TABS]);

impl Recent {
    fn include(&mut self, time: Instant, id: u64) {
        let mut candidate = Some((time, id));
        for slot in &mut self.0 {
            if candidate > *slot {
                std::mem::swap(&mut candidate, slot);
            }
        }
    }

    fn has(&self, id: u64) -> bool {
        self.0.iter().flatten().any(|&(_, item)| item == id)
    }
}

impl Browser {
    pub fn manage_memory(&mut self, ctx: &Context) {
        let eligible = |i: usize, t: &Tab| {
            i != self.active
                && !self.pair.is_some_and(|pair| pair.contains(t.id))
                && t.view.is_some()
                && t.inactive.is_some()
                && !t.pinned
                && t.transfers == 0
                && !t.busy
                && !t.visible
        };
        let automatic = self.data.sleep_on_switch();
        let mut recent = Recent::default();
        if self.data.limit_background && !self.data.economy {
            for (i, tab) in self.tabs.iter().enumerate() {
                if eligible(i, tab) {
                    recent.include(tab.inactive.unwrap(), tab.id);
                }
            }
        }
        let mut next = None::<Duration>;
        let mut wait = |delay| next = Some(next.map_or(delay, |prev| prev.min(delay)));
        let mut released = false;
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            let Some(view) = &tab.view else { continue };
            if tab.pinned || self.data.keep_running {
                tab.pause.resume(view);
            }
            if tab.visible {
                #[cfg(windows)]
                if let Some(delay) = tab.pause.foreground(view, !self.data.standard_page_memory) {
                    wait(delay);
                }
                continue;
            }
            if !eligible(i, tab) {
                tab.pause.background(view);
                continue;
            }
            if automatic && !tab.pause.paused() {
                if audible(view) {
                    tab.pause.background(view);
                    wait(GRACE);
                    continue;
                }
                let safe = if self.data.disable_scripts {
                    Some(true)
                } else {
                    tab.pause.disposable(view, ctx)
                };
                match safe {
                    Some(true) => {
                        tab.sleep();
                        ctx.request_repaint();
                        continue;
                    }
                    None => continue,
                    Some(false) => {} // Prefer a reversible pause for a form or editor.
                }
            } else if !automatic {
                tab.pause.cancel_check();
            }
            let elapsed = tab.inactive.unwrap().elapsed();
            let overflow = self.data.limit_background && !recent.has(tab.id);
            if let Some(after) = deadline(self.data.idle_minutes, overflow) {
                if elapsed >= after {
                    if released {
                        // Spread expensive native view destruction over multiple frames.
                        wait(Duration::from_millis(32));
                    } else if audible(view) {
                        tab.pause.background(view);
                        wait(GRACE);
                    } else {
                        tab.sleep();
                        released = true;
                        ctx.request_repaint();
                    }
                    continue;
                }
                wait(after - elapsed);
            }
            if self.data.keep_running {
                tab.pause.background(view);
                continue;
            }
            #[cfg(windows)]
            if tab.pause.ticket.is_none() {
                if audible(view) {
                    tab.pause.background(view);
                    wait(GRACE);
                } else {
                    tab.pause.request(view, ctx);
                }
            }
        }
        if let Some(next) = next {
            ctx.request_repaint_after(next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn target_waits_for_a_completed_page_and_stops_scheduling() {
        let start = Instant::now();
        let mut page = PageMemory::default();
        assert_eq!(page.target(start, true), (false, None));
        page.loaded = Some(start);
        assert_eq!(page.target(start, true), (false, Some(SETTLE)));
        let tick = Duration::from_millis(1);
        assert_eq!(
            page.target(start + SETTLE - tick, true),
            (false, Some(tick))
        );
        assert_eq!(page.target(start + SETTLE, true), (true, None));
        assert_eq!(page.target(start + SETTLE * 8, true), (true, None));
        assert_eq!(page.target(start + SETTLE * 8, false), (false, None));
    }

    #[cfg(windows)]
    #[test]
    fn foreground_opt_out_persists_and_navigation_cancels_the_old_deadline() {
        let old: Profile = serde_json::from_str("{}").unwrap();
        assert!(!old.standard_page_memory);
        let mut opted = old;
        opted.standard_page_memory = true;
        let saved = serde_json::to_string(&opted).unwrap();
        let mut restored: Profile = serde_json::from_str(&saved).unwrap();
        restored.normalize();
        assert!(restored.standard_page_memory);
        let mut pause = Pause::default();
        pause.loading(true);
        assert!(pause.memory.loaded.is_some());
        pause.loading(false);
        assert_eq!(
            pause.memory.target(Instant::now() + SETTLE * 2, true),
            (false, None)
        );
    }

    #[test]
    fn recent_keeps_three_newest_by_time_independent_of_tab_order() {
        let mut recent = Recent::default();
        let now = Instant::now();
        for n in [7, 2, 1, 6, 9, 10, 5, 4, 8, 3] {
            recent.include(now - Duration::from_secs(n), n);
        }
        for n in 1..=10 {
            assert_eq!(recent.has(n), n <= 3);
        }
    }
    #[test]
    fn switch_policy_preserves_explicit_choices() {
        let mut p = Profile::default();
        assert!(p.sleep_on_switch());
        p.retain_background = true;
        assert!(!p.sleep_on_switch());
        for json in [
            r#"{"idle_minutes":5}"#,
            r#"{"keep_running":true}"#,
            r#"{"limit_background":true}"#,
            r#"{"economy":true}"#,
        ] {
            let p: Profile = serde_json::from_str(json).unwrap();
            assert!(!p.sleep_on_switch());
        }
    }
    #[test]
    fn timer_only_discards_by_explicit_choice() {
        assert_eq!(deadline(0, false), None);
        assert_eq!(deadline(5, false), Some(Duration::from_secs(300)));
        assert_eq!(deadline(60, true), Some(GRACE));
        assert_eq!(deadline(0, true), Some(GRACE));
    }
}
