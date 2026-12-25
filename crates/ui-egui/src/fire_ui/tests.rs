use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{Event, Modifiers, PointerButton, RawInput, pos2, vec2};
use laserfoundry_device::{Protocol, Transport};

use super::*;
use crate::{NoPlatform, Session};

mod holding {
    use super::*;

    #[test]
    fn a_press_fires_once_and_letting_go_switches_off() {
        let mut h = Harness::ready();
        h.press(true);
        h.frame(vec![]);
        h.frame(vec![]);
        assert_eq!(h.lines(), ["M3 S10"]);
        h.press(false);
        assert_eq!(h.lines(), ["M3 S10", "M5 S0"]);
        assert!(!h.app.fire.held);
    }

    #[test]
    fn a_lost_focus_switches_off_and_does_not_fire_again_while_still_down() {
        let mut h = Harness::ready();
        h.press(true);
        h.focused = false;
        h.frame(vec![Event::WindowFocused(false)]);
        assert_eq!(h.lines(), ["M3 S10", "M5 S0"]);
        h.focused = true;
        h.frame(vec![Event::WindowFocused(true)]);
        h.frame(vec![]);
        assert_eq!(h.lines(), ["M3 S10", "M5 S0"]);
    }

    #[test]
    fn dragging_off_the_button_switches_off() {
        let mut h = Harness::ready();
        h.press(true);
        h.frame(vec![Event::PointerMoved(pos2(700.0, 500.0))]);
        h.frame(vec![]);
        assert_eq!(h.lines(), ["M3 S10", "M5 S0"]);
    }

    #[test]
    fn the_button_no_longer_being_drawn_switches_off() {
        let mut h = Harness::ready();
        h.press(true);
        // The whole app, whose inspector has no connected Fire button held by this pointer.
        h.app.show_inspector = false;
        let app = &mut h.app;
        h.ctx.run_ui(RawInput::default(), |ui| app.ui(ui)).drop_without_applying_deltas();
        assert!(!h.app.fire.held);
        h.settle_link();
        assert_eq!(h.lines(), ["M3 S10", "M5 S0"]);
    }

    #[test]
    fn escape_soft_resets() {
        let mut h = Harness::ready();
        h.press(true);
        let key = Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        h.frame(vec![key]);
        h.frame(vec![]);
        assert!(h.wire.lock().unwrap().contains(&0x18));
    }
}

mod settings_and_gates {
    use super::*;

    #[test]
    fn hidden_until_enabled_and_confirmed() {
        for saved in [Saved::default(), Saved { enabled: true, ..Saved::default() }] {
            let mut h = Harness::ready();
            h.app.fire.saved = saved;
            h.frame(vec![]);
            h.press(true);
            assert!(h.lines().is_empty(), "{saved:?}: {:?}", h.lines());
        }
    }

    #[test]
    fn saved_text_round_trips_and_damage_is_the_safe_default() {
        let saved = Saved { enabled: true, confirmed: true, percent: 2.5 };
        assert_eq!(Saved::parse(&saved.to_text()), saved);
        for text in ["", "garbage", "enabled=yes confirmed=true", "percent=NaN", "percent=inf", "percent=50", "percent=0", "percent=-1", "= ="] {
            assert_eq!(Saved::parse(text), Saved::default(), "{text}");
        }
    }

    #[test]
    fn a_different_machine_does_not_inherit_the_opt_in() {
        let mut h = Harness::ready();
        h.app.session.doc.machine.name = "another".into();
        load(&mut h.app);
        assert_eq!(h.app.fire.saved, Saved::default());
    }
}

/// Draws just the Fire section and the end-of-frame check, over a scripted GRBL link that records what it is sent.
struct Harness {
    ctx: egui::Context,
    app: LaserFoundryApp,
    wire: Arc<Mutex<Vec<u8>>>,
    button: egui::Pos2,
    focused: bool,
    time: f64,
}

impl Harness {
    fn ready() -> Self {
        let wire = Arc::new(Mutex::new(Vec::new()));
        let replies = ["<Idle|MPos:0.000,0.000,0.000|FS:0,0>", "$30=1000", "$32=1"].map(String::from).into();
        let mut app = LaserFoundryApp::new(Session::new(), Box::new(NoPlatform));
        app.link = Some(Link::connect_inline_with(Box::new(Scripted { wire: Arc::clone(&wire), replies }), Protocol::Grbl));
        load(&mut app);
        app.fire.saved = Saved { enabled: true, confirmed: true, percent: 1.0 };
        let mut h = Harness { ctx: egui::Context::default(), app, wire, button: pos2(0.0, 0.0), focused: true, time: 0.0 };
        h.settle_link();
        h.frame(vec![]);
        h.frame(vec![]);
        h.button = h.app.fire.button.map(|r| r.center()).unwrap_or_default();
        h
    }

    fn settle_link(&mut self) {
        if let Some(link) = &self.app.link {
            for _ in 0..8 {
                link.tick();
            }
            self.app.snap = Some(link.snapshot());
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.016;
        let screen = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let input = RawInput { screen_rect: Some(screen), time: Some(self.time), focused: self.focused, events, ..Default::default() };
        let app = &mut self.app;
        let run = |ui: &mut egui::Ui| {
            begin_frame(app, ui.ctx());
            section(app, ui);
            end_frame(app, ui.ctx());
        };
        self.ctx.run_ui(input, run).drop_without_applying_deltas();
        self.settle_link();
    }

    fn press(&mut self, pressed: bool) {
        let pos = self.button;
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        self.frame(vec![]);
    }

    /// The laser lines sent so far.
    fn lines(&self) -> Vec<String> {
        // Real-time bytes (status polls) sit between the lines.
        let text = String::from_utf8_lossy(&self.wire.lock().unwrap()).replace(['?', '\u{18}'], "");
        text.lines().filter(|l| l.starts_with('M')).map(String::from).collect()
    }
}

struct Scripted {
    wire: Arc<Mutex<Vec<u8>>>,
    replies: std::collections::VecDeque<String>,
}

impl Transport for Scripted {
    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.wire.lock().unwrap().extend_from_slice(bytes);
        Ok(())
    }

    fn read_line(&mut self, _: Duration) -> io::Result<Option<String>> {
        Ok(self.replies.pop_front())
    }
}
