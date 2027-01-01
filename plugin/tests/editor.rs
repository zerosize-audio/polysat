//! The editor's gestures, driven by the events a window would send.

#[path = "../examples/support/headless.rs"]
mod headless;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use headless::Rig;
use nice_plug::prelude::FloatParam;
use polysat_plugin::engine::{Channels, Hardness, Kind, Rate};
use polysat_plugin::presets::FACTORY;
use polysat_plugin::spec::{BALANCE, DRIVE, LOW, ODD, VOICE};
use polysat_plugin::ui::{DESIGN, GUIDE, LIGHT, SKIN, View};
use zerosize_ui::Skin;

struct Desk {
    rig: Rig,
    view: View,
    ctx: egui::Context,
    time: f64,
    modifiers: Modifiers,
    /// The pages the last frame asked the browser for.
    opened: Vec<String>,
}

impl Desk {
    fn new() -> Self {
        let rig = Rig::new();
        let ctx = egui::Context::default();
        zerosize_ui::install(&ctx, SKIN);
        let mut desk = Self {
            view: View::new(rig.params.clone()),
            rig,
            ctx,
            time: 1.0,
            modifiers: Modifiers::NONE,
            opened: Vec::new(),
        };
        // egui needs a frame to learn where things are.
        desk.frame(vec![]);
        desk.frame(vec![]);
        desk
    }

    fn preset(&mut self, name: &str) {
        let preset = FACTORY.iter().find(|f| f.name == name).expect("a preset").sound();
        self.rig.params.apply(&self.rig.gui.param_setter(), &preset);
        self.frame(vec![]);
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.016;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(DESIGN.0 as f32, DESIGN.1 as f32))),
            time: Some(self.time),
            events: std::iter::once(Event::ModifiersChanged(self.modifiers)).chain(events).collect(),
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.view.draw(ui, &self.rig.gui));
        });
        out.textures_delta.clear();
        self.opened = (out.platform_output.commands.into_iter())
            .filter_map(|c| match c {
                egui::OutputCommand::OpenUrl(to) => Some(to.url),
                _ => None,
            })
            .collect();
    }

    fn button(&mut self, at: Pos2, button: PointerButton, pressed: bool) {
        self.frame(vec![Event::PointerButton { pos: at, button, pressed, modifiers: self.modifiers }]);
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.button(at, PointerButton::Primary, true);
        self.button(at, PointerButton::Primary, false);
    }

    /// Clicks far enough apart not to be a double-click.
    fn wait(&mut self) {
        self.time += 1.0;
        self.frame(vec![]);
    }

    fn double_click(&mut self, at: Pos2) {
        self.wait();
        self.click(at);
        self.click(at);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.wait();
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, PointerButton::Primary, true);
        for t in [0.25, 0.5, 0.75, 1.0] {
            self.frame(vec![Event::PointerMoved(from.lerp(to, t))]);
        }
        self.button(to, PointerButton::Primary, false);
        self.frame(vec![]);
    }

    /// Replace the text of the open field and accept it.
    fn enter(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_owned())]);
        self.key(Key::Enter);
        self.frame(vec![]);
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: self.modifiers,
            }]);
        }
    }

    fn drive(&self) -> f32 {
        VOICE[DRIVE].map.value(self.rig.params.main.drive.value())
    }

    /// Long enough for the history to see that a gesture is over.
    fn settle(&mut self) {
        self.wait();
        self.frame(vec![]);
    }
}

const NEXT: Pos2 = pos2(417.0, 30.0);
const LIST: Pos2 = pos2(305.0, 30.0);
const UNDO: Pos2 = pos2(1066.0, 30.0);
const HELP: Pos2 = pos2(1222.0, 30.0);
const DRIVE_KNOB: Pos2 = pos2(132.0, 662.0);
const ODD_KNOB: Pos2 = pos2(264.0, 662.0);
const MID_SIDE: Pos2 = pos2(252.0, 801.0);
const SIDE: Pos2 = pos2(462.0, 801.0);
const ORDER_15: Pos2 = pos2(672.0, 801.0);
const AUTO_LEVEL: Pos2 = pos2(932.0, 801.0);
const TANH: Pos2 = pos2(265.0, 99.0);
const BANDS: Pos2 = pos2(345.0, 99.0);
const RATE_4X: Pos2 = pos2(642.0, 801.0);
const LOW_KNOB: Pos2 = pos2(290.0, 662.0);
const SETUP: Pos2 = pos2(1210.0, 925.0);
const COLOURS_LIGHT: Pos2 = pos2(282.0, 354.0);
const DEVICE: Pos2 = pos2(254.0, 414.0);

#[test]
fn knobs_are_dragged_typed_and_reset() {
    let mut d = Desk::new();
    let start = d.drive();
    d.drag(DRIVE_KNOB, DRIVE_KNOB - vec2(0.0, 30.0));
    assert!(d.drive() > start + 1.0, "{}", d.drive());
    d.double_click(DRIVE_KNOB);
    d.enter("-7.25 dB");
    assert!((d.drive() + 7.25).abs() < 1e-3, "{}", d.drive());
    // Nonsense changes nothing.
    d.double_click(DRIVE_KNOB);
    d.enter("loud");
    d.key(Key::Escape);
    assert!((d.drive() + 7.25).abs() < 1e-3);
}

#[test]
fn the_side_has_knobs_of_its_own() {
    let mut d = Desk::new();
    let odd = |d: &Desk| [&d.rig.params.main, &d.rig.params.side].map(|v| v.all()[ODD].value());
    let [main, side] = odd(&d);
    d.click(MID_SIDE);
    assert_eq!(d.rig.params.channels.value(), Channels::MidSide);
    d.frame(vec![]);
    d.wait();
    d.click(SIDE);
    d.double_click(ODD_KNOB);
    d.enter("35 %");
    assert_eq!(odd(&d)[0], main);
    assert!((odd(&d)[1] - 0.35).abs() < 1e-4 && side != 0.35);
}

#[test]
fn a_switch_takes_another_saturator() {
    let mut d = Desk::new();
    let before = d.rig.params.latency();
    d.click(ORDER_15);
    assert_eq!(d.rig.params.hardness.value(), Hardness::Fifteen);
    assert_ne!(d.rig.params.latency(), before);
    let was = d.rig.params.auto_level.value();
    d.wait();
    d.click(AUTO_LEVEL);
    assert_ne!(d.rig.params.auto_level.value(), was);
}

#[test]
fn every_type_has_its_own_knobs() {
    let mut d = Desk::new();
    d.click(TANH);
    assert_eq!(d.rig.params.kind.value(), Kind::Tanh);
    let before = d.rig.params.latency();
    d.wait();
    d.click(RATE_4X);
    assert_eq!(d.rig.params.rate.value(), Rate::X4);
    assert_ne!(d.rig.params.latency(), before);
    d.wait();
    d.click(BANDS);
    assert_eq!(d.rig.params.kind.value(), Kind::Bands);
    d.frame(vec![]);
    d.double_click(LOW_KNOB);
    d.enter("6 dB");
    assert!((VOICE[LOW].map.value(d.rig.params.main.low.value()) - 6.0).abs() < 1e-3);
}

#[test]
fn undo_takes_back_one_gesture_at_a_time() {
    let mut d = Desk::new();
    let start = d.rig.params.sound();
    d.click(NEXT);
    d.settle();
    let next = d.rig.params.sound();
    assert_eq!(next.name, FACTORY[1].name);
    d.drag(DRIVE_KNOB, DRIVE_KNOB - vec2(0.0, 30.0));
    d.settle();
    assert_ne!(d.rig.params.sound(), next);
    // By the button, and by the key.
    d.click(UNDO);
    d.settle();
    assert_eq!(d.rig.params.sound(), next);
    d.modifiers = Modifiers::COMMAND;
    d.key(Key::Z);
    d.settle();
    assert_eq!(d.rig.params.sound(), start);
    d.modifiers = Modifiers::COMMAND | Modifiers::SHIFT;
    d.key(Key::Z);
    d.settle();
    assert_eq!(d.rig.params.sound(), next);
}

#[test]
fn a_preset_is_chosen_from_the_list() {
    let mut d = Desk::new();
    d.preset(FACTORY[4].name);
    d.click(LIST);
    d.frame(vec![]);
    d.wait();
    d.click(LIST + vec2(0.0, 40.0));
    d.frame(vec![]);
    let name = d.rig.params.shared.look().name;
    assert_ne!(name, FACTORY[4].name);
    assert!(FACTORY.iter().any(|f| f.name == name), "{name}");
}

#[test]
fn setup_changes_the_looks() {
    let mut d = Desk::new();
    d.click(SETUP);
    d.wait();
    d.click(COLOURS_LIGHT);
    d.frame(vec![]);
    assert!(d.rig.params.shared.look().is_light);
    assert_eq!(Skin::current(&d.ctx), LIGHT);
    d.wait();
    d.click(DEVICE);
    assert!(!d.rig.params.shared.look().has_device);
}

#[test]
fn help_opens_the_guide() {
    let mut d = Desk::new();
    d.frame(vec![Event::PointerMoved(HELP)]);
    d.button(HELP, PointerButton::Primary, true);
    d.button(HELP, PointerButton::Primary, false);
    assert_eq!(d.opened, [GUIDE]);
}

#[test]
fn the_device_stands_like_the_knobs() {
    let mut d = Desk::new();
    d.preset(FACTORY[3].name);
    let pose = d.view.pose();
    let knobs = d.rig.params.main.all().map(FloatParam::value);
    assert_eq!(pose.knobs[..=BALANCE], knobs[..=BALANCE]);
    d.preset("Bass Weight");
    let pose = d.view.pose();
    assert_eq!(pose.knobs[1], d.rig.params.main.low.value());
    assert_eq!(pose.knobs[4], 0.0, "a knob that the type does not have");
}
