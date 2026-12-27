//! Run real egui frames, including focus changes between pointer-down and pointer-up.
//! No platform event loop, web content, network or personal profile is involved.
use super::*;
use egui::Event as Input;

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
            self.b.draw(c);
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
