//! What every page shares: text, cards, and the kit's controls bound to parameters.

use std::cell::Cell;

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Response, Stroke, StrokeKind, Ui, vec2};
use nice_plug::prelude::{Enum, EnumParam, FloatParam, Param, ParamSetter};
use zerosize_ui::{Knob, KnobSize, Segment, Skin, Slider, Type, paint_tracked};

use super::State;
use crate::engine::Telemetry;
use crate::params::{PolysatParams, gesture};
use crate::shared::Look;
use crate::spec::{Map, Spec, Unit};

/// Small text: axis labels, units, marks.
pub const TINY: Type = Type { mono: true, size: 11.0, tracking: 0.5 };
/// Steps of the kit's integer controls over a continuous range, and how many a notch of the wheel
/// takes.
const FINE: i32 = 1000;
const NOTCH: i32 = 10;

/// One frame's view of the plugin.
pub struct Cx<'a> {
    pub params: &'a PolysatParams,
    pub set: ParamSetter<'a>,
    pub now: &'a Telemetry,
    /// As it was when the frame began.
    pub look: &'a Look,
    pub skin: Skin,
}

/// `color` that covers `alpha` of what is under it. The kit's `translucent` is made for glows on
/// dark grounds, and changes the hue on a light one.
pub fn tint(color: Color32, alpha: u8) -> Color32 {
    let by = f32::from(alpha) / 255.0;
    let [r, g, b, _] = color.to_array().map(|c| (f32::from(c) * by).round() as u8);
    Color32::from_rgba_premultiplied(r, g, b, alpha)
}

/// Tracked text at `at`.
pub fn label(ui: &Ui, at: Pos2, align: Align2, text: &str, style: Type, color: Color32) {
    paint_tracked(ui.painter(), at, align, text, style, color);
}

/// A caption, from the left.
pub fn caption(ui: &Ui, cx: &Cx, at: Pos2, text: &str) {
    label(ui, at, Align2::LEFT_CENTER, text, Type::CAPTION, cx.skin.ink_2());
}

/// A sentence, from the left.
pub fn prose(ui: &Ui, at: Pos2, text: &str, color: Color32) {
    label(ui, at, Align2::LEFT_CENTER, text, Type::BODY, color);
}

/// A hairline between two parts of a page.
pub fn rule(ui: &Ui, cx: &Cx, x: egui::Rangef, y: f32) {
    ui.painter().hline(x, y, Stroke::new(1.0_f32, cx.skin.line()));
}

/// A card on the ground, for what belongs together.
pub fn card(ui: &Ui, cx: &Cx, r: Rect) {
    let line = Stroke::new(1.0_f32, cx.skin.line());
    ui.painter().rect(r, CornerRadius::same(6), cx.skin.well(), line, StrokeKind::Inside);
}

/// `ui` laid out along `rect`, left to right.
pub fn row<R>(ui: &mut Ui, rect: Rect, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut ui = ui.new_child(
        egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    ui.spacing_mut().item_spacing.x = gap;
    add(&mut ui)
}

/// The kit's inline choices from the left of `at`, on the line of the text beside them.
pub fn options(ui: &mut Ui, at: Rect, names: &[&str], i: &mut usize, salt: &'static str) {
    ui.push_id(egui::Id::unique(("options", salt)), |ui| {
        row(ui, at.translate(vec2(0.0, -2.0)), 0.0, |ui| {
            ui.add(Segment::new(i, names).style(Type::VALUE_SM).gap(18.0));
        });
    });
}

/// The choices of a parameter, with its name before them.
pub fn choice<E: Enum + PartialEq + Copy + 'static>(
    ui: &mut Ui,
    cx: &Cx,
    at: Rect,
    name_w: f32,
    p: &EnumParam<E>,
    name: &'static str,
) {
    caption(ui, cx, at.left_center(), name);
    let now = p.value().to_index();
    let mut i = now;
    options(ui, at.with_min_x(at.left() + name_w), E::variants(), &mut i, name);
    if i != now {
        gesture(&cx.set, p, E::from_index(i));
    }
}

/// Where a bipolar value has its zero.
fn origin_of(map: Map) -> i32 {
    match map {
        Map::Lin { lo, unit: Unit::Db | Unit::Bipolar, .. } if lo < 0.0 => steps(map.norm(0.0)),
        _ => 0,
    }
}

fn steps(n: f32) -> i32 {
    (n * FINE as f32).round() as i32
}

/// Write what a kit control did with `p`: to the step `i`, or to what was typed, which may lie
/// between two steps.
fn commit(cx: &Cx, resp: &Response, p: &FloatParam, i: i32, typed: Option<f32>) {
    if resp.drag_started() {
        cx.set.begin_set_parameter(p);
    }
    if let Some(n) = typed {
        gesture(&cx.set, p, n);
    } else if resp.changed() {
        let n = i as f32 / FINE as f32;
        if resp.dragged() || resp.drag_stopped() {
            cx.set.set_parameter(p, n);
        } else {
            gesture(&cx.set, p, n);
        }
    }
    if resp.drag_stopped() {
        cx.set.end_set_parameter(p);
    }
}

/// `f` with the value of `p` in steps, its text and its reader, for a control of the kit.
fn bound(
    ui: &mut Ui,
    cx: &Cx,
    st: &mut State,
    p: &FloatParam,
    spec: &Spec,
    f: impl FnOnce(&mut Ui, &mut i32, &dyn Fn(i32) -> String, &dyn Fn(&str) -> Option<i32>) -> Response,
) {
    let exact = p.unmodulated_normalized_value();
    let before = steps(exact);
    let mut i = before;
    // Between two steps the value is shown as it is.
    let format = |i: i32| spec.map.text(if i == before { exact } else { i as f32 / FINE as f32 });
    let typed = Cell::new(None);
    let parse = |t: &str| {
        let n = spec.map.read(t)?;
        typed.set(Some(n));
        Some(steps(n))
    };
    let resp = f(ui, &mut i, &format, &parse);
    if resp.hovered() || resp.dragged() {
        st.info = spec.about;
    }
    commit(cx, &resp, p, i, typed.get());
}

/// A knob whose ring has its middle at `center`. `live` is where XMOD moves it, if it does.
#[allow(clippy::too_many_arguments, reason = "each is another thing")]
pub fn knob(
    ui: &mut Ui,
    cx: &Cx,
    st: &mut State,
    center: Pos2,
    size: KnobSize,
    p: &FloatParam,
    spec: &Spec,
    live: f32,
) {
    let d = size.diameter();
    bound(ui, cx, st, p, spec, |ui, i, format, parse| {
        let knob = Knob::new(i, 0..=FINE)
            .size(size)
            .label(spec.name)
            .origin(origin_of(spec.map))
            .default(steps(spec.start()))
            .stored(steps(p.unmodulated_normalized_value()))
            .wheel_step(NOTCH)
            .format(format)
            .parse(parse)
            .id_salt(p.name());
        let wanted = knob.desired_size(ui);
        let at = Rect::from_min_size(center - vec2(wanted.x / 2.0, d / 2.0), wanted);
        knob.show_at(ui, at)
    });
    if (live - p.unmodulated_normalized_value()).abs() > 1e-4 {
        // On the sweep of the kit's ring, just outside it.
        let angle = (0.75 + 1.5 * live) * std::f32::consts::PI;
        let at = center + (d / 2.0 + 7.0) * vec2(angle.cos(), angle.sin());
        ui.painter().circle_filled(at, 3.0, cx.skin.accent);
    }
}

/// A slider over the width of `at`, with its value in a cell of `readout` at the right.
pub fn slider(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect, readout: f32, p: &FloatParam, spec: &Spec) {
    let place = Rect::from_center_size(at.center(), vec2(at.width(), Slider::HEIGHT));
    bound(ui, cx, st, p, spec, |ui, i, format, parse| {
        row(ui, place, 0.0, |ui| {
            ui.add(
                Slider::new(i, 0..=FINE)
                    .origin(origin_of(spec.map))
                    .default(steps(spec.start()))
                    .track(at.width() - Slider::GAP - readout)
                    .readout(readout)
                    .format(format)
                    .parse(parse)
                    .id_salt(p.name()),
            )
        })
    });
}
