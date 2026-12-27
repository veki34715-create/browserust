use super::*;

pub fn attach(view: &WebView, send: impl Fn(Event) + 'static) {
    #[cfg(windows)]
    {
        use webview2_com::{
            AcceleratorKeyPressedEventHandler, FocusChangedEventHandler,
            HistoryChangedEventHandler, Microsoft::Web::WebView2::Win32::*,
            SourceChangedEventHandler,
        };
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        use wry::WebViewExtWindows;
        let send = std::rc::Rc::new(send);
        let source = send.clone();
        let focused = send.clone();
        let focus_change = FocusChangedEventHandler::create(Box::new(move |_, _| {
            focused(Event::Focused);
            Ok(())
        }));
        let history = send.clone();
        let history_change = HistoryChangedEventHandler::create(Box::new(move |_, _| {
            history(Event::Location);
            Ok(())
        }));
        let change = SourceChangedEventHandler::create(Box::new(move |_, _| {
            source(Event::Location);
            Ok(())
        }));
        // Only accept real accelerators from the controller. No page IPC can invoke commands.
        let key = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                unsafe {
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                    args.KeyEventKind(&mut kind)?;
                    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                    {
                        return Ok(());
                    }
                    let mut k = 0;
                    args.VirtualKey(&mut k)?;
                    let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                    let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                    let alt = GetKeyState(VK_MENU.0 as i32) < 0;
                    let cmd = match (ctrl, alt, k) {
                        (true, false, 65..=90) => char::from_u32(k).map(|c| c.to_string()),
                        (true, false, 48..=57) => char::from_u32(k).map(|c| c.to_string()),
                        (true, false, 9) => Some("Tab".into()),
                        (true, false, 188) => Some("Settings".into()),
                        (true, false, 187 | 107) => Some("Plus".into()),
                        (true, false, 189 | 109) => Some("Minus".into()),
                        (false, false, 116) => Some("R".into()),
                        (false, false, 122) => Some("F11".into()),
                        (false, false, 123) => Some("F12".into()),
                        (false, true, 37) => Some("Back".into()),
                        (false, true, 39) => Some("Forward".into()),
                        _ => None,
                    };
                    if let Some(cmd) = cmd.filter(|s| is_command(s, shift)) {
                        args.SetHandled(true)?;
                        send(Event::Command(cmd, shift));
                    }
                }
            }
            Ok(())
        }));
        let mut token = 0;
        unsafe {
            use windows::core::Interface;
            // Keep engine password storage independent from regular form autofill.
            let _ = view
                .webview()
                .Settings()
                .and_then(|s| s.cast::<ICoreWebView2Settings4>())
                .and_then(|s| s.SetIsPasswordAutosaveEnabled(false));
            let _ = view
                .controller()
                .add_AcceleratorKeyPressed(&key, &mut token);
            let _ = view.controller().add_GotFocus(&focus_change, &mut token);
            let _ = view.webview().add_SourceChanged(&change, &mut token);
            let _ = view
                .webview()
                .add_HistoryChanged(&history_change, &mut token);
        }
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        use wry::WebViewExtUnix;
        let v = view.webview();
        let send = std::rc::Rc::new(send);
        let source = send.clone();
        v.connect_notify_local(Some("uri"), move |_, _| source(Event::Location));
        let focus = send.clone();
        v.connect_focus_in_event(move |_, _| {
            focus(Event::Focused);
            gtk::glib::Propagation::Proceed
        });
        v.connect_key_press_event(move |_, event| {
            let state = event.state();
            let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let alt = state.contains(gtk::gdk::ModifierType::MOD1_MASK);
            let name = event
                .keyval()
                .name()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let k = match name.as_str() {
                "Left" if alt => "Back".into(),
                "Right" if alt => "Forward".into(),
                "Tab" | "ISO_Left_Tab" => "Tab".into(),
                "comma" => "Settings".into(),
                "plus" | "equal" => "Plus".into(),
                "minus" => "Minus".into(),
                "F5" => "R".into(),
                _ => name.to_uppercase(),
            };
            if ((ctrl && !alt)
                || matches!(k.as_str(), "Back" | "Forward")
                || matches!(name.as_str(), "F5" | "F11" | "F12"))
                && is_command(&k, shift)
            {
                send(Event::Command(k, shift));
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
    }
    #[cfg(target_os = "macos")]
    let _ = (view, send);
}
pub fn low_memory(view: &WebView, low: bool) {
    #[cfg(windows)]
    {
        use wry::{MemoryUsageLevel, WebViewExtWindows};
        let _ = view.set_memory_usage_level(if low {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        });
    }
    #[cfg(not(windows))]
    let _ = (view, low);
}
pub fn mute(view: &WebView, on: bool) -> bool {
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
        use windows::core::Interface;
        use wry::WebViewExtWindows;
        unsafe {
            view.webview()
                .cast::<ICoreWebView2_8>()
                .and_then(|v| v.SetIsMuted(on))
                .is_ok()
        }
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        view.webview().set_is_muted(on);
        true
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (view, on);
        false
    }
}
pub fn fonts(ctx: &Context) {
    // Ship the same UI typeface on every OS. Egui's bundled faces remain symbol fallbacks.
    let mut defs = FontDefinitions::default();
    let fallback = defs.families[&FontFamily::Proportional].clone();
    let faces: [(&str, &'static [u8]); 3] = [
        ("ui", include_bytes!("../assets/Manrope_500Medium.ttf")),
        ("strong", include_bytes!("../assets/Manrope_700Bold.ttf")),
        ("clock", include_bytes!("../assets/Manrope_400Regular.ttf")),
    ];
    for (name, bytes) in faces {
        let mut list = fallback.clone();
        defs.font_data
            .insert(name.to_string(), FontData::from_static(bytes).into());
        list.insert(0, name.to_string());
        let family = if name == "ui" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(name.into())
        };
        defs.families.insert(family, list);
    }
    ctx.set_fonts(defs);
}
