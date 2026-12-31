//! Run real egui frames, including focus changes between pointer-down and pointer-up.
//! No platform event loop, web content, network or personal profile is involved.
use super::*;
use egui::Event as Input;

#[test]
fn exit_saves_without_prompt_and_restore_on_launch() {
    let mut s = Shell::new();
    s.b.go("https://session.example/");
    s.b.ask_exit();
    s.settle();
    assert!(s.b.exit.done);
    s.b = Browser::new(&s.ctx, s._dir.path().to_owned(), false);
    s.settle();
    assert_eq!(s.b.data.previous.len(), 1);
    s.press(Key::Enter, NONE);
    assert_eq!(s.b.tabs[s.b.active].url, "https://session.example/");
    assert!(s.b.data.previous.is_empty());
}

struct Shell {
    ctx: Context,
    b: Browser,
    _dir: tempfile::TempDir,
    time: f64,
    size: Vec2,
}

impl Shell {
    fn new() -> Self {
        let ctx = Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut b = Browser::new(&ctx, dir.path().to_owned(), false);
        b.data.plain = true;
        b.data.disable_motion = true;
        let mut shell = Self {
            ctx,
            b,
            _dir: dir,
            time: 0.,
            size: vec2(1280., 820.),
        };
        shell.settle();
        shell
    }
    fn frame(&mut self, events: Vec<Input>, modifiers: Modifiers) {
        self.time += 1. / 60.;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            modifiers,
            focused: true,
            ..Default::default()
        };
        let _ = self.ctx.run(input, |c| {
            if self.b.exit.asking {
                self.b.exit_screen(c)
            } else {
                self.b.draw(c);
            }
        });
    }
    fn settle(&mut self) {
        for _ in 0..3 {
            self.frame(vec![], Modifiers::NONE);
        }
    }
    fn type_text(&mut self, text: &str) {
        self.frame(vec![Input::Text(text.into())], Modifiers::NONE);
        self.settle()
    }
    fn press(&mut self, key: Key, mods: Modifiers) {
        for pressed in [true, false] {
            self.frame(
                vec![Input::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: mods,
                }],
                mods,
            );
        }
        self.settle()
    }
    fn click(&mut self, x: f32, y: f32) {
        self.button(pos2(x, y), PointerButton::Primary)
    }
    fn button(&mut self, pos: Pos2, button: PointerButton) {
        let modifiers = Modifiers::NONE;
        self.frame(vec![Input::PointerMoved(pos)], modifiers);
        for pressed in [true, false] {
            self.frame(
                vec![Input::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                }],
                modifiers,
            );
        }
        self.settle()
    }
    fn url(&self) -> &str {
        &self.b.tabs[self.b.active].url
    }
}
const CMD: Modifiers = Modifiers::COMMAND;
const NONE: Modifiers = Modifiers::NONE;

#[test]
fn start_page_and_omnibox_keyboard_navigation() {
    let mut s = Shell::new();
    s.type_text("example.com");
    assert_eq!(s.b.home_input, "example.com");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://example.com/");
    s.press(Key::L, CMD);
    s.type_text("new search term");
    assert_eq!(s.b.address, "new search term");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://duckduckgo.com/?q=new+search+term");
    s.press(Key::T, CMD);
    s.type_text("rust-lang.org");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://rust-lang.org/");
    s.press(Key::W, CMD);
    assert_eq!(s.b.tabs.len(), 1);
    s.press(Key::T, CMD | Modifiers::SHIFT);
    assert_eq!(s.url(), "https://rust-lang.org/");
}
#[test]
fn submit_arrow_navigates_without_selecting_a_suggestion() {
    let mut s = Shell::new();
    s.b.data.visit("https://example.com/");
    s.type_text("example");
    s.click(940., 428.);
    assert_eq!(s.url(), "https://duckduckgo.com/?q=example");
    s.press(Key::T, CMD);
    s.type_text("example.org");
    s.click(940., 428.);
    assert_eq!(s.url(), "https://example.org/");
}
#[test]
fn clicks_and_keys_choose_local_results() {
    let mut s = Shell::new();
    s.b.data.visit("https://example.com/");
    s.type_text("exam");
    s.click(500., 495.);
    assert_eq!(s.url(), "https://example.com/");
    s.press(Key::T, CMD);
    s.type_text("exam");
    s.press(Key::ArrowDown, NONE);
    s.press(Key::Enter, NONE);
    assert_eq!(s.b.active, 0);
    assert_eq!(s.b.tabs.len(), 2);
}
#[test]
fn quick_search_opens_settings_and_esc_restores_the_url() {
    let mut s = Shell::new();
    s.press(Key::K, CMD);
    assert!(s.b.quick_search && s.b.suggest);
    s.type_text("settings");
    s.press(Key::Enter, NONE);
    assert_eq!(s.b.panel, Panel::Settings);
    s.press(Key::Escape, NONE);
    assert_eq!(s.b.panel, Panel::Web);
    s.b.go("example.com");
    s.press(Key::L, CMD);
    s.type_text("different.example");
    s.press(Key::Escape, NONE);
    assert_eq!(s.b.address, "https://example.com/");
    assert!(!s.b.editing);
}
#[test]
fn private_shortcut_and_tab_history_are_isolated() {
    let mut s = Shell::new();
    s.b.data.visit("https://example.com/");
    s.press(Key::N, CMD | Modifiers::SHIFT);
    assert_eq!(s.b.tabs.len(), 2);
    assert!(s.b.tabs[s.b.active].private);
    assert!(s.b.search_results("exam", true).is_empty());
    s.type_text("secret.example");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://secret.example/");
    s.press(Key::D, CMD);
    assert!(s.b.data.bookmarks.is_empty());
    s.press(Key::W, CMD);
    assert!(s.b.closed.is_empty());
    assert_eq!(s.b.tabs.len(), 1)
}
#[test]
fn start_page_controls_and_panel_stack() {
    let mut s = Shell::new();
    s.click(1210., 780.);
    assert_eq!(s.b.panel, Panel::Customize);
    s.press(Key::Escape, NONE);
    assert_eq!(s.b.panel, Panel::Web);
    s.click(920., 428.);
    assert!(s.b.engine_picker);
    s.press(Key::Escape, NONE);
    assert!(!s.b.engine_picker);
    s.b.panel(Panel::Menu);
    s.b.panel(Panel::Settings);
    s.b.panel(Panel::Privacy);
    for expected in [Panel::Settings, Panel::Menu, Panel::Web] {
        s.press(Key::Escape, NONE);
        assert_eq!(s.b.panel, expected);
    }
}
#[test]
fn narrow_tab_strip_preserves_selection() {
    let mut s = Shell::new();
    for n in 0..26 {
        s.b.open(format!("https://example.com/{n}"), false);
    }
    s.settle();
    let start = s.b.strip_offset;
    s.size = vec2(740., 480.);
    s.settle();
    assert!(s.b.strip_offset > start);
    s.press(Key::Num1, CMD);
    assert_eq!(s.b.strip_offset, 0);
    assert_eq!(s.b.active, 0);
    s.press(Key::Num9, CMD);
    assert_eq!(s.b.active, 26);
    assert!(s.b.strip_offset > 0)
}

#[test]
fn groups_keep_only_selected_regular_tabs_and_reuse_loaded_pages() {
    let mut s = Shell::new();
    s.b.go("https://docs.example/");
    s.b.open("https://bugs.example/".into(), false);
    s.b.open("https://private.example/".into(), true);
    s.b.open("https://docs.example/".into(), false);
    s.press(Key::K, CMD);
    s.type_text("tab groups");
    s.press(Key::Enter, NONE);
    assert_eq!(s.b.panel, Panel::Groups);
    s.click(1008., 165.);
    s.type_text("Project Alpha");
    s.press(Key::Enter, NONE);
    assert_eq!(s.b.data.groups.len(), 1);
    let g = &s.b.data.groups[0];
    assert_eq!(g.name, "Project Alpha");
    assert_eq!(g.pages.len(), 2);
    assert_eq!(g.pages[0].url, "https://docs.example/");
    assert_eq!(g.pages[1].url, "https://bugs.example/");
    s.b.save_profile();
    let disk = std::fs::read_to_string(s.b.root.join("profile.json")).unwrap();
    assert!(!disk.contains("private.example"));
    s.b.close(3);
    s.b.close(2);
    s.b.close(1);
    s.b.open_group(0);
    assert_eq!(s.b.tabs.len(), 2);
    assert_eq!(s.b.active, 0);
    assert_eq!(s.b.tabs[1].url, "https://bugs.example/");
    assert!(s.b.tabs[1].view.is_none());
    s.b.open_group(0);
    assert_eq!(s.b.tabs.len(), 2);
    s.b.open(String::new(), true);
    assert!(s.b.search_results("Project Alpha", true).is_empty());
    s.b.open_group(0);
    assert!(s.b.tabs[s.b.active].private);
    assert_eq!(s.b.tabs.len(), 5);
}

#[test]
fn bookmarks_and_history_search_open_with_enter() {
    let mut s = Shell::new();
    s.b.data.visit("https://rust-lang.org/");
    s.b.data.visit("https://wikipedia.org/");
    s.press(Key::H, CMD);
    s.type_text("rust");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://rust-lang.org/");
    s.press(Key::D, CMD);
    s.press(Key::T, CMD);
    s.press(Key::O, CMD | Modifiers::SHIFT);
    s.type_text("rust");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://rust-lang.org/");
    s.press(Key::T, CMD);
    s.press(Key::A, CMD | Modifiers::SHIFT);
    s.type_text("rust");
    s.press(Key::Enter, NONE);
    assert_eq!(s.b.active, 0);
}

#[test]
fn saves_and_restores_pins_active_page_and_preferences() {
    let mut s = Shell::new();
    s.b.data.restore = true;
    s.b.data.vertical = true;
    s.b.pick_scene(2);
    s.b.go("book.example");
    s.b.open("https://pin.example/".into(), false);
    s.b.pin(1);
    s.b.open("https://private.example/".into(), true);
    s.b.open("https://active.example/".into(), false);
    s.b.save_profile();
    let restored = Browser::new(&Context::default(), s.b.root.clone(), false);
    assert_eq!(restored.tabs.len(), 3);
    assert_eq!(restored.tabs[0].url, "https://pin.example/");
    assert!(restored.tabs[0].pinned);
    assert_eq!(
        restored.tabs[restored.active].url,
        "https://active.example/"
    );
    assert!(restored.data.vertical);
    assert_eq!(restored.scene_index(), 2);
    assert!(restored.tabs.iter().all(|t| t.view.is_none()));
}

#[test]
fn search_engine_picker_and_dismissal() {
    let mut s = Shell::new();
    s.click(920., 428.);
    s.click(840., 529.);
    assert_eq!(s.b.data.search, 1);
    assert!(!s.b.engine_picker);
    s.type_text("rust book");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://www.google.com/search?q=rust+book");
    s.press(Key::K, CMD);
    s.type_text("nothing here");
    s.click(600., 292.);
    assert!(!s.b.editing && !s.b.suggest);
    assert_eq!(s.b.address, s.url());
}

#[test]
fn unknown_commands_do_not_leave_the_browser() {
    let mut s = Shell::new();
    s.type_text("> no such command");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "");
    s.press(Key::Escape, NONE);
    s.press(Key::L, CMD);
    s.type_text(" > invalid");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "");
    s.press(Key::L, CMD);
    s.type_text("> privacy");
    s.press(Key::Enter, NONE);
    assert_eq!(s.b.panel, Panel::Privacy);
}

#[test]
fn middle_click_background_and_right_click_shortcut_edit() {
    let mut s = Shell::new();
    s.button(pos2(405., 521.), PointerButton::Middle);
    assert_eq!(s.b.tabs[1].url, "https://www.youtube.com/");
    assert_eq!(s.b.active, 0);
    s.button(pos2(499., 521.), PointerButton::Secondary);
    assert_eq!(s.b.panel, Panel::Shortcut);
    assert_eq!(s.b.scratch, "https://github.com/");
    s.press(Key::Escape, NONE);
    assert_eq!(s.b.panel, Panel::Web);
}

#[test]
fn split_view_follows_tabs_through_focus_reorder_and_close() {
    let mut s = Shell::new();
    s.b.go("https://a.example/");
    s.b.open("https://b.example/".into(), false);
    s.press(Key::E, CMD | Modifiers::SHIFT);
    assert_eq!(s.b.partner(), Some(0));
    let right = s.b.second_view.unwrap().1;
    assert!(right.left() > 640. && right.top() > 100.);
    s.click(900., 99.);
    assert_eq!(s.url(), "https://a.example/");
    assert_eq!(s.b.address, s.url());
    assert_eq!(s.b.partner(), Some(1));
    s.b.move_tab(1, 0);
    s.settle();
    assert_eq!(s.b.partner(), Some(0));
    assert_eq!(s.url(), "https://a.example/");
    s.press(Key::W, CMD);
    assert_eq!(s.url(), "https://b.example/");
    assert!(s.b.pair.is_none());
    assert!(s.b.second_view.is_none());
}
#[test]
fn split_only_pairs_pages_in_the_same_browsing_mode() {
    let mut s = Shell::new();
    s.b.go("https://docs.example/");
    s.b.open("https://privacy.example/".into(), true);
    s.b.toggle_split(0);
    assert!(s.b.pair.is_none());
    s.b.open("https://second.example/".into(), true);
    s.b.toggle_split(1);
    assert_eq!(s.b.partner(), Some(1));
    s.b.select(0);
    assert!(s.b.pair.is_none());
    assert_eq!(s.url(), "https://docs.example/");
}

#[test]
fn collapse_expand_and_reorder_vertical_tabs() {
    let mut s = Shell::new();
    s.b.data.vertical = true;
    s.b.go("https://a.example/");
    s.b.open("https://b.example/".into(), false);
    s.b.open("https://c.example/".into(), false);
    s.settle();
    s.click(189., 21.);
    assert!(s.b.data.rail_collapsed);
    s.click(32., 202.);
    assert_eq!(s.url(), "https://a.example/");
    s.click(189., 21.);
    assert!(!s.b.data.rail_collapsed);
    let from = pos2(63., 200.);
    let to = pos2(63., 288.);
    s.frame(vec![Input::PointerMoved(from)], NONE);
    s.frame(
        vec![Input::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: NONE,
        }],
        NONE,
    );
    s.frame(vec![Input::PointerMoved(to)], NONE);
    s.frame(
        vec![Input::PointerButton {
            pos: to,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: NONE,
        }],
        NONE,
    );
    s.settle();
    assert_eq!(s.b.active, 2);
    assert_eq!(s.url(), "https://a.example/");
    s.press(Key::K, CMD);
    s.type_text("horizontal");
    s.press(Key::Enter, NONE);
    assert!(!s.b.data.vertical);
}

#[test]
fn all_drawers_and_both_themes_have_icons_at_minimum_size() {
    let mut s = Shell::new();
    s.size = vec2(740., 480.);
    s.b.go("https://github.com/");
    s.b.bookmark();
    s.b.read_later();
    s.b.open("https://example.org/".into(), false);
    s.b.data.visit("https://example.org/");
    s.b.data.bar = true;
    s.b.data.show_more_tools = true;
    for light in [false, true] {
        s.b.data.light = light;
        for panel in [
            Panel::Menu,
            Panel::Settings,
            Panel::Privacy,
            Panel::Clear,
            Panel::Vault,
            Panel::Extensions,
            Panel::Protection,
            Panel::Themes,
            Panel::Customize,
            Panel::Personal,
            Panel::Groups,
            Panel::Bookmarks,
            Panel::Reading,
            Panel::Edit,
            Panel::History,
            Panel::Info,
            Panel::Tabs,
            Panel::TabTools,
            Panel::Downloads,
            Panel::Engines,
            Panel::Shortcut,
        ] {
            s.b.panel(panel);
            s.settle();
        }
    }
}

#[test]
fn confirm_before_clearing_history_and_keep_saved_items() {
    let mut s = Shell::new();
    s.b.data.visit("https://a.example/");
    s.b.data.bookmarks.push("https://a.example/".into());
    s.b.panel(Panel::Clear);
    s.settle();
    s.click(978., 246.);
    assert_eq!(s.b.confirm_clear, Some(ClearTarget::History));
    assert_eq!(s.b.data.history.len(), 1);
    s.click(1069., 246.);
    assert!(s.b.data.history.is_empty());
    assert_eq!(s.b.data.bookmarks.len(), 1);
}

#[test]
fn clicking_address_replaces_the_whole_url_and_escape_restores_it() {
    let mut s = Shell::new();
    s.b.go("https://example.com/long/path?q=7");
    s.settle();
    s.click(260., 62.);
    s.type_text("replacement.example");
    assert_eq!(s.b.address, "replacement.example");
    s.press(Key::Escape, NONE);
    assert_eq!(s.b.address, "https://example.com/long/path?q=7");
    s.click(650., 62.);
    s.type_text("replacement.example");
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://replacement.example/");
}
#[test]
fn cached_suggestions_are_reset_across_private_boundary() {
    let mut s = Shell::new();
    s.b.data.visit("https://example.com/");
    s.type_text("example");
    let a = s.b.suggestions(true);
    let b = s.b.suggestions(true);
    assert!(std::rc::Rc::ptr_eq(&a, &b));
    assert_eq!(a.len(), 1);
    s.press(Key::N, CMD | Modifiers::SHIFT);
    s.type_text("example");
    assert!(s.b.suggestions(true).is_empty());
}

#[test]
fn encrypted_vault_themes_and_protection_are_searchable() {
    let mut s = Shell::new();
    for (q, expected) in [
        ("vault", Panel::Vault),
        ("ad blocker", Panel::Protection),
        ("theme designer", Panel::Themes),
    ] {
        s.press(Key::K, CMD);
        s.type_text(q);
        s.press(Key::Enter, NONE);
        assert_eq!(s.b.panel, expected);
        s.press(Key::Escape, NONE);
        assert_eq!(s.b.panel, Panel::Web);
    }
}

#[test]
fn toolbar_shield_adds_and_persists_only_normalized_hosts() {
    let mut s = Shell::new();
    s.click(1150., 62.);
    assert_eq!(s.b.panel, Panel::Protection);
    // WebKit can show an extra "Applying rules" line above this widget.
    let input = s.ctx.read_response(Id::new("ad-domain-input")).unwrap();
    s.button(input.rect.center(), PointerButton::Primary);
    s.type_text("https://Ads.EXAMPLE.org/ad.js?private=123");
    s.press(Key::Enter, NONE);
    assert_eq!(s.b.data.protection.custom, ["ads.example.org"]);
    s.b.save_profile();
    let raw = std::fs::read_to_string(s.b.root.join("profile.json")).unwrap();
    assert!(!raw.contains("private=123"));
    let restored = Browser::new(&Context::default(), s.b.root.clone(), false);
    assert_eq!(restored.data.protection.custom, ["ads.example.org"]);
    assert!(!restored.data.protection.disabled);
}

#[test]
fn sidebar_expands_saved_groups_and_reuses_one_or_all_pages() {
    let mut s = Shell::new();
    s.b.data.vertical = true;
    s.b.data.groups.push(TabGroup {
        name: "Work".into(),
        pages: defaults().into_iter().take(2).collect(),
    });
    s.b.go("https://github.com/");
    s.b.open(String::new(), false);
    s.settle();
    s.click(60., 236.);
    assert_eq!(s.b.rail_group.as_deref(), Some("Work"));
    s.click(66., 309.);
    assert_eq!(s.url(), "https://github.com/");
    assert_eq!(s.b.tabs.len(), 2);
    s.click(191., 237.);
    assert_eq!(s.url(), "https://www.youtube.com/");
    assert_eq!(s.b.tabs.len(), 3);
    s.click(60., 236.);
    assert!(s.b.rail_group.is_none());
}

#[test]
fn final_save_waits_for_older_snapshot_and_preserves_latest_changes() {
    let mut s = Shell::new();
    s.b.data.restore = true;
    s.b.go("https://initial.example/");
    s.b.save_after = Some(Instant::now());
    s.b.persist_changes(&s.ctx);
    assert!(s.b.writing.is_some());
    s.b.go("https://final.example/");
    s.b.open("https://private.example/".into(), true);
    s.b.save_profile();
    let raw = std::fs::read_to_string(s.b.root.join("profile.json")).unwrap();
    assert!(!raw.contains("private.example"));
    let restored: Profile = serde_json::from_str(&raw).unwrap();
    assert_eq!(restored.session, ["https://final.example/"]);
}

#[test]
fn extension_tabs_start_installed_and_switch_with_pointer() {
    let mut s = Shell::new();
    s.b.panel(Panel::Extensions);
    s.settle();
    assert!(!s.b.addons.manage);
    s.click(1175., 165.);
    assert!(s.b.addons.manage);
    s.click(1008., 165.);
    assert!(!s.b.addons.manage);
    s.click(1175., 165.);
    assert!(s.b.addons.manage);
    s.b.panel(Panel::Web);
    s.b.panel(Panel::Extensions);
    assert!(!s.b.addons.manage);
}

#[test]
fn populated_address_copies_and_accepts_paste() {
    let mut s = Shell::new();
    let url = "https://example.org/a?b=1";
    s.b.go(url);
    s.settle();
    s.click(344., 62.);
    s.time += 1. / 60.;
    let out = s.ctx.run(
        RawInput {
            time: Some(s.time),
            focused: true,
            events: vec![Input::Copy],
            ..Default::default()
        },
        |ctx| {
            s.b.draw(ctx);
        },
    );
    assert!(
        out.platform_output
            .commands
            .iter()
            .any(|cmd| matches!(cmd,OutputCommand::CopyText(value) if value==url))
    );
    s.frame(vec![Input::Paste("https://example.org/new".into())], NONE);
    s.press(Key::Enter, NONE);
    assert_eq!(s.url(), "https://example.org/new");
}

#[test]
fn dismiss_startup_offer_keeps_new_window_blank() {
    let mut s = Shell::new();
    s.b.data.restore = true;
    s.b.go("https://saved.example/");
    s.b.ask_exit();
    s.settle();
    s.b = Browser::new(&s.ctx, s._dir.path().to_owned(), false);
    s.settle();
    assert_eq!(s.b.data.previous.len(), 1);
    s.press(Key::Escape, NONE);
    assert!(s.b.data.previous.is_empty() && s.url().is_empty());
}

#[test]
fn settings_page_is_a_reusable_local_tab() {
    let mut s = Shell::new();
    s.b.go("https://example.test/");
    let id = s.b.tabs[s.b.active].id;
    s.b.panel(Panel::Settings);
    s.settle();
    assert!(s.b.tabs[s.b.active].settings);
    assert_eq!(title(&s.b.tabs[s.b.active]), "Settings");
    s.b.panel(Panel::Settings);
    s.settle();
    assert_eq!(s.b.tabs.len(), 2);
    for size in [vec2(740., 480.), vec2(1350., 860.)] {
        s.size = size;
        for n in 0..17 {
            s.b.settings.section = n;
            s.settle();
        }
    }
    s.b.snapshot_profile();
    assert!(s.b.data.pins.is_empty());
    assert!(
        !s.b.data
            .history
            .iter()
            .any(|u| u.starts_with("browserust:"))
    );
    s.press(Key::Escape, NONE);
    assert_eq!(s.b.tabs[s.b.active].id, id);
    s.b.go("browserust://settings");
    s.settle();
    s.b.go("https://other.example/");
    s.settle();
    assert!(!s.b.tabs[s.b.active].settings);
    assert_eq!(s.url(), "https://other.example/");
}
#[test]
fn startup_choices_keep_private_pages_out() {
    for mode in [1, 2, 3] {
        let mut s = Shell::new();
        s.b.data.prefs.startup = mode;
        s.b.data.prefs.pages = vec!["https://startup.test".into()];
        s.b.go("https://resume.test");
        s.b.open("https://private.test".into(), true);
        s.b.ask_exit();
        s.settle();
        let b = Browser::new(&s.ctx, s._dir.path().to_owned(), false);
        assert_eq!(b.tabs.len(), 1);
        assert_eq!(
            b.tabs[0].url,
            match mode {
                1 => "https://resume.test/",
                2 => "",
                _ => "https://startup.test",
            }
        );
        assert!(b.data.previous.is_empty());
    }
}
