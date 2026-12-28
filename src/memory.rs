//! Offscreen pages keep their engine state until the user chooses to unload them.
//! Use deadlines so idle tabs do not cause a permanent background polling loop.
use super::*;

const WARM_TABS: usize = 3;
const GRACE: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Pause {
    // The pending completion handler checks this exact request, even if the
    // user switches away, back, then away again before WebView2 replies.
    #[cfg(windows)]
    ticket: Option<std::rc::Rc<std::cell::Cell<Option<bool>>>>,
}

impl Pause {
    pub fn paused(&self) -> bool {
        #[cfg(windows)]
        return self.ticket.as_ref().is_some_and(|s| s.get() == Some(true));
        #[cfg(not(windows))]
        false
    }

    pub fn resume(&mut self, view: &WebView) {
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
        // WKWebView schedules inactive content itself. Only opt-in destructive
        // modes can unload a page on macOS, where we have no audio indicator.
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
                && !t.busy
                && !t.visible
        };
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
            if !eligible(i, tab) {
                continue;
            }
            let elapsed = tab.inactive.unwrap().elapsed();
            let overflow = self.data.limit_background && !recent.has(tab.id);
            if let Some(after) = deadline(self.data.idle_minutes, overflow) {
                if elapsed >= after {
                    if released {
                        // Spread expensive native view destruction over multiple frames.
                        wait(Duration::from_millis(32));
                    } else if audible(view) {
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
            #[cfg(windows)]
            if !self.data.keep_running && tab.pause.ticket.is_none() {
                const PAUSE: Duration = Duration::from_secs(12);
                if elapsed < PAUSE {
                    wait(PAUSE - elapsed);
                } else if audible(view) {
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
    fn only_explicit_user_choices_discard_pages() {
        assert_eq!(deadline(0, false), None);
        assert_eq!(deadline(5, false), Some(Duration::from_secs(300)));
        assert_eq!(deadline(60, true), Some(GRACE));
        assert_eq!(deadline(0, true), Some(GRACE));
    }
}
