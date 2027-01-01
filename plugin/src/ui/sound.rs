//! SOUND: the curve, what it does to the sound now, and every knob.

use egui::{Rect, Ui, pos2, vec2};
use zerosize_ui::{Capsule, KnobSize, Type};

use super::control::{Cx, caption, card, choice, knob, options, rule, slider};
use super::{State, curve, meters};
use crate::engine::{Channels, Kind};
use crate::params::gesture;
use crate::spec::{BALANCE, DRIVE, MACRO, OUTPUT, VOICE};

pub fn show(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect) {
    let part = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(at.min + vec2(x, y), vec2(w, h));
    let is_split = cx.params.channels.value() == Channels::MidSide;
    st.side &= is_split;
    let voice = usize::from(st.side);

    types(ui, cx, st, part(0.0, 0.0, 796.0, 50.0));
    // The device has the rest of the upper left.
    let right = part(820.0, 0.0, 380.0, 480.0);
    card(ui, cx, right);
    curve::show(ui, cx, voice, right.shrink2(vec2(20.0, 16.0)));
    let strip = part(0.0, 404.0, 796.0, 76.0);
    card(ui, cx, strip);
    meters::show(ui, cx, voice, strip.shrink2(vec2(20.0, 14.0)));
    knobs(ui, cx, st, part(0.0, 500.0, 1200.0, 262.0), voice);
}

/// Which of the three saturators.
fn types(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect) {
    card(ui, cx, at);
    choice(ui, cx, at.shrink2(vec2(20.0, 0.0)), 92.0, &cx.params.kind, "TYPE");
    if ui.rect_contains_pointer(at) {
        st.info = match cx.params.kind.value() {
            Kind::Polynomial => "POLYNOMIAL: a leveller and a curve that cannot alias below 20 kHz.",
            Kind::Tanh => {
                "TANH: the classic. It distorts more the louder the sound, and aliases when driven hard."
            }
            Kind::Bands => "TANH 3-BAND: low, middle and high apart, so a loud bass does not bury the rest.",
        };
    }
}

fn knobs(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect, voice: usize) {
    card(ui, cx, at);
    let p = cx.params;
    let all = p.voice(st.side).all();
    let live = &cx.now.live;
    let y = at.top() + 86.0;
    let kind = p.kind.value();
    // DRIVE and OUTPUT keep their places, and the others share the room between them.
    let between: Vec<usize> = kind.own().iter().copied().chain([BALANCE]).collect();
    let step = 792.0 / (between.len() + 1) as f32;
    let first = at.left() + 92.0;
    knob(ui, cx, st, pos2(first, y), KnobSize::Large, all[DRIVE], &VOICE[DRIVE], live.voices[voice][DRIVE]);
    for (i, k) in between.into_iter().enumerate() {
        let at = pos2(first + step * (i + 1) as f32, y);
        knob(ui, cx, st, at, KnobSize::Medium, all[k], &VOICE[k], live.voices[voice][k]);
    }
    knob(ui, cx, st, pos2(first + 792.0, y), KnobSize::Medium, &p.output, &OUTPUT, live.output);

    let line = at.bottom() - 74.0;
    rule(ui, cx, egui::Rangef::new(at.left() + 20.0, at.left() + 952.0), line);
    let cell = |x: f32, w: f32| Rect::from_min_size(pos2(at.left() + x, line + 8.0), vec2(w, 58.0));
    choice(ui, cx, cell(24.0, 300.0), 92.0, &p.channels, "CHANNELS");
    if p.channels.value() == Channels::MidSide {
        let r = cell(316.0, 160.0);
        caption(ui, cx, r.left_center(), "EDIT");
        let mut i = voice;
        options(ui, r.with_min_x(r.left() + 50.0), &["MID", "SIDE"], &mut i, "voice");
        st.side = i == 1;
        if ui.rect_contains_pointer(r) {
            st.info = "Whose knobs, curve and leveller you see. OUTPUT and the switches are for both.";
        }
    }
    let quality = cell(508.0, 220.0);
    let about = if kind == Kind::Polynomial {
        choice(ui, cx, quality, 64.0, &p.hardness, "ORDER");
        "How hard the curve bends at its top. 3 is soft, 15 is hard, and both are free of aliasing."
    } else {
        choice(ui, cx, quality, 54.0, &p.rate, "RATE");
        "How many times the sample rate tanh runs at. More aliases less, and costs more."
    };
    let auto = cell(736.0, 220.0);
    caption(ui, cx, auto.left_center(), "AUTO LEVEL");
    super::control::row(ui, auto.with_min_x(auto.left() + 116.0), 0.0, |ui| {
        let now = p.auto_level.value();
        let mut on = now;
        let w = Capsule::width_for(ui, "OFF");
        ui.add(Capsule::new(&mut on, if now { "ON" } else { "OFF" }).width(w));
        if on != now {
            gesture(&cx.set, &p.auto_level, on);
        }
    });
    for (r, about) in [
        (
            cell(24.0, 280.0),
            "MID/SIDE gives the middle and the sides of the stereo image knobs of their own.",
        ),
        (quality, about),
        (auto, "Gives back the level that the saturation takes, so that DRIVE does not change the loudness."),
    ] {
        if ui.rect_contains_pointer(r) {
            st.info = about;
        }
    }
    macros(
        ui,
        cx,
        st,
        Rect::from_min_max(pos2(at.left() + 976.0, at.top()), at.max).shrink2(vec2(20.0, 20.0)),
    );
}

/// Four values for other plugins to follow.
fn macros(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect) {
    let edge = at.left() - 20.0;
    let hair = egui::Stroke::new(1.0_f32, cx.skin.line());
    ui.painter().vline(edge, at.y_range(), hair);
    caption(ui, cx, at.left_top() + vec2(0.0, 6.0), "XMOD MACROS");
    for (i, m) in cx.params.macros.iter().enumerate() {
        let r = Rect::from_min_size(at.min + vec2(0.0, 34.0 + 46.0 * i as f32), vec2(at.width(), 40.0));
        let name = (i + 1).to_string();
        super::control::label(
            ui,
            r.left_center(),
            egui::Align2::LEFT_CENTER,
            &name,
            Type::VALUE_SM,
            cx.skin.ink_2(),
        );
        slider(ui, cx, st, r.with_min_x(r.left() + 24.0), 48.0, &m.value, &MACRO);
    }
}
