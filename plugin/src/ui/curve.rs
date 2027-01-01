//! The curve, how much of it the sound uses, and the harmonics that it makes of a sine.

use egui::{Align2, Pos2, Rect, Shape, Stroke, Ui, pos2, vec2};
use polysat::Curve;

use super::control::{Cx, TINY, caption, label, tint};
use crate::engine::{Kind, REFERENCE};
use crate::spec::{EVEN, MARGIN, ODD, VOICE};

/// Points of the curve, and of one period of the sine: many, for what `tanh` makes above the last
/// harmonic that is shown folds back.
const POINTS: usize = 128;
const PERIOD: usize = 512;
/// The weakest harmonic that is drawn.
const FLOOR_DB: f32 = -96.0;
/// Below this a sound uses too little of the curve to show.
const QUIET: f32 = 0.002;

/// The highest harmonic that is shown of `tanh`, which has no end of them.
const LAST: usize = 15;

/// The levels of the harmonics 1 to `count` that `curve` makes of a sine with `peak`, in dB under the
/// first one.
#[must_use]
pub fn harmonics(curve: impl Fn(f64) -> f64, count: usize, peak: f64) -> Vec<f32> {
    let wave: Vec<f64> =
        (0..PERIOD).map(|i| curve(peak * (std::f64::consts::TAU * i as f64 / PERIOD as f64).sin())).collect();
    let level = |k: usize| {
        let (re, im) = wave.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, v)| {
            let (sin, cos) = (std::f64::consts::TAU * (i * k % PERIOD) as f64 / PERIOD as f64).sin_cos();
            (re + v * cos, im + v * sin)
        });
        re.hypot(im)
    };
    let first = level(1).max(1e-30);
    (1..=count).map(|k| (20.0 * (level(k) / first).log10()) as f32).collect()
}

/// The card's content for the voice in view.
pub fn show(ui: &Ui, cx: &Cx, voice: usize, at: Rect) {
    let plot = Rect::from_min_max(at.min + vec2(0.0, 24.0), pos2(at.right(), at.top() + 272.0));
    let corner = |y: f32, what: &str| {
        label(ui, pos2(at.right(), y), Align2::RIGHT_CENTER, what, TINY, cx.skin.ink_3());
    };
    let (title, below) = (at.top() + 6.0, plot.bottom() + 26.0);
    caption(ui, cx, pos2(at.left(), title), "CURVE");
    caption(ui, cx, pos2(at.left(), below), "HARMONICS");
    let bars = Rect::from_min_max(pos2(at.left(), below + 18.0), at.max - vec2(0.0, 18.0));
    let as_loud = |is_quiet| if is_quiet { "OF A LOUD SINE" } else { "OF A SINE AS LOUD AS THIS" };

    let kind = cx.params.kind.value();
    if kind != Kind::Polynomial {
        corner(title, &format!("TANH, {}x", cx.params.rate.value().oversampling().ratio()));
        let drives = cx.now.live.drives(voice, kind);
        let reach = cx.now.reach[voice];
        let bands: &[&str] = if kind == Kind::Bands { &["LOW", "MID", "HIGH"] } else { &[""] };
        let wide = plot.width() / bands.len() as f32;
        for (i, name) in bands.iter().enumerate() {
            let r = Rect::from_min_size(plot.min + vec2(wide * i as f32, 0.0), vec2(wide, plot.height()));
            let r = if bands.len() > 1 { r.shrink2(vec2(5.0, 0.0)) } else { r };
            let d = drives[i];
            graph(ui, cx, r, |u| (d * u).tanh() / d, 1.0, reach[i]);
            label(ui, r.left_top() + vec2(4.0, 8.0), Align2::LEFT_CENTER, name, TINY, cx.skin.ink_2());
        }
        // Those of the band that is driven hardest.
        let driven = |i: usize| drives[i] * f64::from(reach[i]);
        let most = (0..bands.len()).max_by(|a, b| driven(*a).total_cmp(&driven(*b))).unwrap_or(0);
        let is_quiet = reach[most] < QUIET;
        corner(below, if bands.len() > 1 && !is_quiet { "OF THE HARDEST BAND" } else { as_loud(is_quiet) });
        let peak = if is_quiet { REFERENCE } else { reach[most].into() };
        spectrum(ui, cx, bars, &harmonics(|u| (drives[most] * u).tanh(), LAST, peak), is_quiet);
        return;
    }

    let live = &cx.now.live.voices[voice];
    let order = cx.params.hardness.value().order();
    let value = |k: usize| f64::from(VOICE[k].map.value(live[k])) / 100.0;
    let curve = Curve::new(order, value(ODD), value(EVEN));
    let bias = value(EVEN).abs() as f32;
    let range = curve.range();
    // What the sound reaches, without the shift, as a part of the range.
    let used = (cx.now.reach[voice][0] - bias).clamp(0.0, 1.0 - bias);
    let n = order.n();
    corner(title, &format!("DEGREE {}, {}x", 2 * n + 1, n + 1));
    graph(ui, cx, plot, |u| curve.eval(u), range, used);
    let is_quiet = used < QUIET;
    corner(below, as_loud(is_quiet));
    let margin = MARGIN.map.value(cx.params.margin.value());
    let peak = if is_quiet { range * 10_f64.powf(f64::from(-margin) / 20.0) } else { used.into() };
    spectrum(ui, cx, bars, &harmonics(|u| curve.eval(u), 2 * n + 1, peak), is_quiet);
}

/// `curve` from `-range` to `range`, in a picture that goes from -1 to 1.
fn graph(ui: &Ui, cx: &Cx, r: Rect, curve: impl Fn(f64) -> f64, range: f64, used: f32) {
    let p = ui.painter();
    let top = curve(range).abs().max(curve(-range).abs()).max(1e-9);
    let place = |u: f64, v: f64| {
        let (x, y) = (u as f32, (v / top) as f32);
        r.center() + vec2(x * r.width() / 2.0, -y * (r.height() / 2.0 - 6.0))
    };
    let hair = Stroke::new(1.0_f32, cx.skin.line());
    p.hline(r.x_range(), r.center().y, hair);
    p.vline(r.center().x, r.y_range(), hair);
    // What would come out without a curve, until it leaves the picture.
    let slope = (curve(1e-4) - curve(-1e-4)) / 2e-4;
    let end = (top / slope.max(1e-6)).min(1.0);
    let line = [place(-end, -end * slope), place(end, end * slope)];
    p.extend(Shape::dashed_line(&line, Stroke::new(1.0_f32, cx.skin.grid()), 4.0, 4.0));

    let between = |lo: f64, hi: f64| -> Vec<Pos2> {
        (0..=POINTS).map(|i| lo + (hi - lo) * i as f64 / POINTS as f64).map(|u| place(u, curve(u))).collect()
    };
    p.line(between(-range, range), Stroke::new(1.5_f32, cx.skin.ink_2()));
    if used >= QUIET {
        let u = f64::from(used).min(range);
        let band = Rect::from_x_y_ranges(place(-u, 0.0).x..=place(u, 0.0).x, r.y_range());
        p.rect_filled(band, 0.0, tint(cx.skin.accent, 22));
        p.line(between(-u, u), Stroke::new(3.0_f32, cx.skin.accent));
        for u in [-u, u] {
            p.circle_filled(place(u, curve(u)), 4.0, cx.skin.accent);
        }
    }
}

fn spectrum(ui: &Ui, cx: &Cx, r: Rect, levels: &[f32], is_quiet: bool) {
    let p = ui.painter();
    // The levels are written to the right of the bars.
    let step = (r.width() - 26.0) / levels.len() as f32;
    let width = (step * 0.5).clamp(3.0, 14.0);
    for db in [-24.0, -48.0, -72.0] {
        let y = egui::remap(db, FLOOR_DB..=0.0, r.y_range().max..=r.y_range().min);
        p.hline(r.x_range(), y, Stroke::new(1.0_f32, tint(cx.skin.ink, 14)));
        label(ui, pos2(r.right(), y - 7.0), Align2::RIGHT_CENTER, &format!("{db}"), TINY, cx.skin.ink_3());
    }
    p.hline(r.x_range(), r.bottom(), Stroke::new(1.0_f32, cx.skin.line_hi()));
    for (i, db) in levels.iter().enumerate() {
        let x = r.left() + step * (i as f32 + 0.5);
        let k = i + 1;
        if levels.len() < 16 || k % 4 == 1 || k == levels.len() {
            let at = pos2(x, r.bottom() + 11.0);
            label(ui, at, Align2::CENTER_CENTER, &k.to_string(), TINY, cx.skin.ink_3());
        }
        if *db <= FLOOR_DB {
            continue;
        }
        let y = egui::remap(*db, FLOOR_DB..=0.0, r.y_range().max..=r.y_range().min);
        let bar = Rect::from_min_max(pos2(x - width / 2.0, y), pos2(x + width / 2.0, r.bottom()));
        // The first one is the sound itself.
        let color = match (i, is_quiet) {
            (0, _) => cx.skin.ink_2(),
            (_, true) => cx.skin.line_hi(),
            _ => cx.skin.accent,
        };
        p.rect_filled(bar, 1.0, color);
    }
}

#[cfg(test)]
mod tests {
    use polysat::Order;

    use super::*;

    #[test]
    fn a_curve_makes_the_harmonics_of_its_degree() {
        for order in [Order::Three, Order::Seven, Order::Fifteen] {
            let of = |odd, even, peak| {
                let curve = Curve::new(order, odd, even);
                harmonics(|u| curve.eval(u), 2 * order.n() + 1, peak)
            };
            let odd = of(1.0, 0.0, 0.9);
            assert_eq!(odd.len(), 2 * order.n() + 1);
            assert!(odd[2] > -40.0, "the third: {}", odd[2]);
            assert!(odd.iter().skip(1).step_by(2).all(|db| *db < -200.0), "no even ones");
            let even = of(1.0, 0.3, 0.6);
            assert!(even[1] > -30.0, "the second: {}", even[1]);
            let none = of(0.0, 0.0, 0.9);
            assert!(none[1..].iter().all(|db| *db < -200.0));
        }
    }

    #[test]
    fn hard_driven_tanh_is_a_square() {
        let levels = harmonics(|u| (1000.0 * u).tanh(), LAST, 1.0);
        for k in [3, 5, 7] {
            let want = -20.0 * (k as f32).log10();
            assert!((levels[k - 1] - want).abs() < 0.3, "{k}: {}", levels[k - 1]);
        }
        assert!(levels[1] < -200.0);
    }
}
