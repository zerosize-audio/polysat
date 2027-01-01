//! SOUND: the curve, what it does to the sound now, and every knob.

use egui::{Rect, Ui, pos2, vec2};
use zerosize_ui::{Capsule, KnobSize, Type};

use super::control::{Cx, caption, choice, knob, options, rule, slider};
use super::{State, curve, meters};
use crate::engine::{Channels, Kind};
use crate::params::gesture;
use crate::spec::{BALANCE, DRIVE, MACRO, OUTPUT, VOICE};

/// The gap between two things side by side.
const GAP: f32 = 48.0;

pub fn show(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect) {
    let part = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(at.min + vec2(x, y), vec2(w, h));
    st.side &= cx.params.channels.value() == Channels::MidSide;
    let voice = usize::from(st.side);

    switches(ui, cx, st, part(0.0, 0.0, 1200.0, 44.0), voice);
    rule(ui, cx, at.x_range(), at.top() + 54.0);
    let half = (at.width() - GAP) / 2.0;
    curve::show(ui, cx, voice, [part(0.0, 76.0, half, 344.0), part(half + GAP, 76.0, half, 344.0)]);
    meters::show(ui, cx, voice, part(0.0, 448.0, 1200.0, 48.0));
    rule(ui, cx, at.x_range(), at.top() + 516.0);
    knobs(ui, cx, st, part(0.0, 538.0, 1200.0, 150.0), voice);
    macros(ui, cx, st, part(0.0, 718.0, 1200.0, 40.0));
}

/// Everything that is chosen, not turned, in one line.
fn switches(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect, voice: usize) {
    let p = cx.params;
    let kind = p.kind.value();
    let cell = |x: f32, w: f32| Rect::from_min_size(at.min + vec2(x, 0.0), vec2(w, at.height()));
    let [types, channels, edit, quality, auto] =
        [cell(0.0, 320.0), cell(352.0, 236.0), cell(612.0, 156.0), cell(796.0, 196.0), cell(1004.0, 196.0)];

    choice(ui, cx, types, 64.0, &p.kind, "TYPE");
    choice(ui, cx, channels, 92.0, &p.channels, "CHANNELS");
    if p.channels.value() == Channels::MidSide {
        caption(ui, cx, edit.left_center(), "EDIT");
        let mut i = voice;
        options(ui, edit.with_min_x(edit.left() + 50.0), &["MID", "SIDE"], &mut i, "voice");
        st.side = i == 1;
        if ui.rect_contains_pointer(edit) {
            st.info = "Whose knobs, curve and leveller you see. OUTPUT and the switches are for both.";
        }
    }
    let about = if kind == Kind::Polynomial {
        choice(ui, cx, quality, 64.0, &p.hardness, "ORDER");
        "How hard the curve bends at its top. 3 is soft, 15 is hard, and both are free of aliasing."
    } else {
        choice(ui, cx, quality, 54.0, &p.rate, "RATE");
        "How many times the sample rate tanh runs at. More aliases less, and costs more."
    };
    caption(ui, cx, auto.left_center(), "AUTO LEVEL");
    let w = Capsule::width_for(ui, "OFF");
    super::control::row(ui, auto.with_min_x(auto.right() - w), 0.0, |ui| {
        let now = p.auto_level.value();
        let mut on = now;
        ui.add(Capsule::new(&mut on, if now { "ON" } else { "OFF" }).width(w));
        if on != now {
            gesture(&cx.set, &p.auto_level, on);
        }
    });
    let about_type = match kind {
        Kind::Polynomial => "POLYNOMIAL: a leveller and a curve that cannot alias below 20 kHz.",
        Kind::Tanh => {
            "TANH: the classic. It distorts more the louder the sound, and aliases when driven hard."
        }
        Kind::Bands => "TANH 3-BAND: low, middle and high apart, so a loud bass does not bury the rest.",
    };
    for (r, about) in [
        (types, about_type),
        (channels, "MID/SIDE gives the middle and the sides of the stereo image knobs of their own."),
        (quality, about),
        (auto, "Gives back the level that the saturation takes, so that DRIVE does not change the loudness."),
    ] {
        if ui.rect_contains_pointer(r) {
            st.info = about;
        }
    }
}

fn knobs(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect, voice: usize) {
    let p = cx.params;
    let all = p.voice(st.side).all();
    let live = &cx.now.live;
    let edge = KnobSize::Large.diameter() / 2.0;
    // DRIVE and OUTPUT keep their places, and the others share the room between them.
    let of_voice: Vec<usize> =
        ([DRIVE].iter().chain(p.kind.value().own()).copied()).chain([BALANCE]).collect();
    let (first, y) = (at.left() + 24.0 + edge, at.top() + edge);
    let way = at.width() - 48.0 - 2.0 * edge;
    let step = way / of_voice.len() as f32;
    for (i, k) in of_voice.into_iter().enumerate() {
        let at = pos2(first + step * i as f32, y);
        knob(ui, cx, st, at, KnobSize::Large, all[k], &VOICE[k], live.voices[voice][k]);
    }
    knob(ui, cx, st, pos2(first + way, y), KnobSize::Large, &p.output, &OUTPUT, live.output);
}

/// Four values for other plugins to follow.
fn macros(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect) {
    const NAME_W: f32 = 148.0;
    caption(ui, cx, at.left_center(), "XMOD MACROS");
    let n = cx.params.macros.len() as f32;
    let w = (at.width() - NAME_W - (n - 1.0) * 36.0) / n;
    for (i, m) in cx.params.macros.iter().enumerate() {
        let x = NAME_W + (w + 36.0) * i as f32;
        let r = Rect::from_min_size(at.min + vec2(x, 0.0), vec2(w, at.height()));
        let name = (i + 1).to_string();
        let ink = cx.skin.ink_2();
        super::control::label(ui, r.left_center(), egui::Align2::LEFT_CENTER, &name, Type::VALUE_SM, ink);
        slider(ui, cx, st, r.with_min_x(r.left() + 24.0), 48.0, &m.value, &MACRO);
    }
}
