//! What goes in, what is done to it, and what comes out.

use egui::{Align2, Rect, Stroke, Ui, pos2, vec2};
use zerosize_ui::Type;

use super::control::{Cx, caption, label};
use crate::engine::Kind;

/// The quietest level on a meter.
const FLOOR_DB: f32 = -60.0;
/// The end of the meters of a gain. More is written, not drawn.
const GAIN_DB: f32 = 48.0;

fn db(peak: f32) -> f32 {
    20.0 * peak.max(1e-6).log10()
}

pub fn show(ui: &Ui, cx: &Cx, voice: usize, at: Rect) {
    const GAP: f32 = 28.0;
    let w = (at.width() - 3.0 * GAP) / 4.0;
    let cell = |i: usize| Rect::from_min_size(at.min + vec2(i as f32 * (w + GAP), 0.0), vec2(w, at.height()));
    let t = cx.now;
    level(ui, cx, cell(0), "IN", t.input);
    let by = t.levelling_db[voice].min(0.0);
    // What takes level: the leveller, or the curve itself.
    let name = if cx.params.kind.value() == Kind::Polynomial { "LEVELLER" } else { "TANH" };
    gain(ui, cx, cell(1), name, by);
    gain(ui, cx, cell(2), "MAKE-UP", if t.live.auto_level { t.make_up_db[voice] } else { 0.0 });
    level(ui, cx, cell(3), "OUT", t.output);
}

fn title(ui: &Ui, cx: &Cx, r: Rect, name: &str, value: &str) {
    let y = r.top() + 8.0;
    caption(ui, cx, pos2(r.left(), y), name);
    label(ui, pos2(r.right(), y), Align2::RIGHT_CENTER, value, Type::VALUE_SM, cx.skin.ink);
}

/// Two bars for left and right, from the left edge. What passes full scale is in danger's colour.
fn level(ui: &Ui, cx: &Cx, r: Rect, name: &str, peaks: [f32; 2]) {
    /// Above full scale there is room for this.
    const HEAD_DB: f32 = 6.0;
    let loudest = db(peaks[0].max(peaks[1]));
    let value = if loudest < FLOOR_DB { "-inf".to_owned() } else { format!("{loudest:+.1}") };
    title(ui, cx, r, name, &value);
    let x = |db: f32| egui::remap_clamp(db, FLOOR_DB..=HEAD_DB, r.x_range().min..=r.x_range().max);
    let p = ui.painter();
    for (i, peak) in peaks.into_iter().enumerate() {
        let y = r.top() + 28.0 + 8.0 * i as f32;
        let bar = |a: f32, b: f32| Rect::from_min_max(pos2(a, y), pos2(b, y + 5.0));
        p.rect_filled(bar(r.left(), r.right()), 1.0, cx.skin.mix(0.12));
        let at = db(peak);
        p.rect_filled(bar(r.left(), x(at.min(0.0))), 1.0, cx.skin.ink_2());
        if at > 0.0 {
            p.rect_filled(bar(x(0.0), x(at)), 1.0, cx.skin.danger);
        }
    }
    p.vline(x(0.0), r.top() + 26.0..=r.top() + 43.0, Stroke::new(1.0_f32, cx.skin.ink_3()));
}

/// A bar from the right for what is taken, and from the left for what is given.
fn gain(ui: &Ui, cx: &Cx, r: Rect, name: &str, db: f32) {
    let db = (db * 10.0).round() / 10.0 + 0.0;
    title(ui, cx, r, name, &if db == 0.0 { "0.0".to_owned() } else { format!("{db:+.1}") });
    let way = Rect::from_min_size(r.min + vec2(0.0, 28.0), vec2(r.width(), 13.0));
    let p = ui.painter();
    p.rect_filled(way, 1.0, cx.skin.mix(0.12));
    let w = way.width() * (db.abs() / GAIN_DB).min(1.0);
    let bar = if db < 0.0 { way.with_min_x(way.right() - w) } else { way.with_max_x(way.left() + w) };
    p.rect_filled(bar, 1.0, cx.skin.accent);
}
