//! SETUP: what is set once and left alone.

use egui::{Align2, Rect, Ui, pos2, vec2};
use zerosize_ui::{Capsule, Stepper, Type};

use super::State;
use super::control::{Cx, caption, card, label, options, prose, row, rule, slider};
use crate::engine::Kind;
use crate::spec::{MARGIN, SPLIT_HIGH, SPLIT_LOW, WINDOW};

const ROW: f32 = 60.0;
/// Width of the names, and where the remarks begin.
const NAME_W: f32 = 150.0;
const ABOUT_X: f32 = 460.0;
const SLIDER_W: f32 = 270.0;

pub fn show(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect) {
    let p = cx.params;
    let shared = &p.shared;
    let samples = p.latency();
    let ms = samples as f32 / shared.sample_rate() * 1000.0;
    let kind = p.kind.value();
    let latency = format!("{samples} samples, {ms:.1} ms.");
    let (latency, clean) = if kind == Kind::Polynomial {
        let clean = p.setup(shared.sample_rate()).config().clean_below_hz() / 1000.0;
        (
            latency + " TYPE, WINDOW and ORDER change it.",
            format!("Nothing aliases below {clean:.1} kHz at this sample rate."),
        )
    } else {
        (
            latency + " TYPE and RATE change it.",
            "Of the three types, only POLYNOMIAL is free of aliasing.".to_owned(),
        )
    };
    // What only the type in use has comes first.
    let own: &[_] = match kind {
        Kind::Polynomial => &[
            ("What the leveller averages over. Longer is cleaner, half is latency.", &p.window, &WINDOW),
            ("How far below the top of the curve a loud sine is held.", &p.margin, &MARGIN),
        ],
        Kind::Tanh => &[],
        Kind::Bands => {
            &[(SPLIT_LOW.about, &p.split_low, &SPLIT_LOW), (SPLIT_HIGH.about, &p.split_high, &SPLIT_HIGH)]
        }
    };
    let common = [
        ("LATENCY", latency.as_str()),
        ("ZOOM", "Or drag the lower right corner."),
        ("COLOURS", "Of the editor, in this project."),
        ("DEVICE", "The rack unit behind the pages."),
    ];
    let rows: Vec<_> = own.iter().map(|(about, _, spec)| (spec.name, *about)).chain(common).collect();
    // The device has the lower part of the page.
    let sheet = Rect::from_min_size(at.min, vec2(at.width(), ROW * rows.len() as f32 + 16.0));
    card(ui, cx, sheet);
    let sheet = sheet.shrink2(vec2(24.0, 8.0));
    let line = |i: usize| {
        let y = sheet.top() + ROW * i as f32;
        Rect::from_min_size(pos2(sheet.left(), y), vec2(sheet.width(), ROW))
    };
    for (i, (name, about)) in rows.iter().copied().enumerate() {
        let r = line(i);
        caption(ui, cx, r.left_center(), name);
        prose(ui, r.left_center() + vec2(ABOUT_X, 0.0), about, cx.skin.ink_3());
        if i + 1 < rows.len() {
            rule(ui, cx, r.x_range(), r.bottom());
        }
    }
    let body = |i: usize| line(i).with_min_x(sheet.left() + NAME_W);
    let track = |i: usize| body(i).with_max_x(sheet.left() + NAME_W + SLIDER_W);
    for (i, (_, param, spec)) in own.iter().copied().enumerate() {
        slider(ui, cx, st, track(i), 72.0, param, spec);
    }
    let n = own.len();
    let value = format!("{ms:.1} ms");
    label(ui, body(n).left_center(), Align2::LEFT_CENTER, &value, Type::VALUE_SM, cx.skin.ink);
    row(ui, body(n + 1), 0.0, |ui| {
        let mut percent = (cx.look.zoom * 100.0).round() as i32;
        let text = |v: i32| format!("{v} %");
        let stepper =
            Stepper::new(&mut percent, 60..=250).step(10).default(100).format(&text).style(Type::VALUE_SM);
        if ui.add(stepper).changed() {
            shared.edit(|l| l.zoom = percent as f32 / 100.0);
        }
    });
    let mut look = usize::from(cx.look.is_light);
    options(ui, body(n + 2), &["DARK", "LIGHT"], &mut look, "colours");
    if (look == 1) != cx.look.is_light {
        shared.edit(|l| l.is_light = look == 1);
    }
    row(ui, body(n + 3), 0.0, |ui| {
        let mut on = cx.look.has_device;
        let name = if on { "ON" } else { "OFF" };
        let w = Capsule::width_for(ui, "OFF");
        if ui.add(Capsule::new(&mut on, name).width(w)).changed() {
            shared.edit(|l| l.has_device = on);
        }
    });
    let foot = at.left_bottom() - vec2(0.0, 12.0);
    let version = concat!("Polysat ", env!("CARGO_PKG_VERSION"), " by Zerosize Audio. ");
    prose(ui, foot, &format!("{version}{clean}"), cx.skin.ink_2());
}
