//! What is behind the pages: the rack unit that Polysat would be if it were one, and where the
//! camera stands on each page.
//!
//! The front has what the plugin has: a scope with the curve, a knob for each of its own, a meter
//! for the leveller and switches. Inside, a card for each doubling of the sample rate stands before
//! the two bottles that bend the sound.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use crate::spec::{BALANCE, CUTOFF, DRIVE, EVEN, ODD, SAT_GAIN};

/// DRIVE, the four that the type has for itself, BALANCE and OUTPUT.
pub const KNOBS: usize = 7;

pub type V = [f32; 3];

pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn times(a: V, by: f32) -> V {
    a.map(|v| v * by)
}

pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: V) -> V {
    times(a, dot(a, a).sqrt().max(1e-12).recip())
}

/// What a solid belongs to, which decides how strongly it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The rack and its other units.
    Rack,
    /// Walls and panels.
    Case,
    /// What the case holds.
    Inside,
    /// Knobs, switches and sockets.
    Control,
    /// Scales and everything else that is printed.
    Print,
    /// What lights up with the work: the trace, the heaters and the needle.
    Glow,
}

impl Part {
    pub const ALL: [Self; 6] = [Self::Rack, Self::Case, Self::Inside, Self::Control, Self::Print, Self::Glow];

    /// How far its lines are from the ground's colour to the ink's, or to the accent if it glows.
    pub const fn strength(self, glow: f32) -> f32 {
        match self {
            Self::Rack => 0.20,
            Self::Case => 0.46,
            Self::Inside => 0.34,
            Self::Control => 0.66,
            Self::Print => 0.36,
            Self::Glow => 0.55 + 0.45 * glow,
        }
    }
}

/// What turns about an axis that comes out of the front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Still,
    Needle,
    /// A knob of the voice, and then OUTPUT.
    Knob(usize),
}

impl Joint {
    pub fn all() -> impl Iterator<Item = Self> {
        [Self::Still, Self::Needle].into_iter().chain((0..KNOBS).map(Self::Knob))
    }

    /// Where its axis is on the front.
    pub fn pivot(self) -> [f32; 2] {
        match self {
            Self::Still => [0.0; 2],
            Self::Needle => NEEDLE,
            Self::Knob(k) => DIALS[k].0,
        }
    }
}

/// How the device stands: every knob and the needle from 0 to 1, and how brightly it glows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub knobs: [f32; KNOBS],
    pub needle: f32,
    pub glow: f32,
}

impl Pose {
    pub const REST: Self = Self { knobs: [0.5; KNOBS], needle: 0.0, glow: 0.0 };

    /// The angle of `joint`, to the left in radians. Everything is built pointing up.
    pub fn angle(&self, joint: Joint) -> f32 {
        match joint {
            Joint::Still => 0.0,
            Joint::Needle => (0.5 - self.needle) * SWING,
            Joint::Knob(k) => (0.5 - self.knobs[k]) * SWEEP,
        }
    }

    /// `k` of the way to `to`.
    #[must_use]
    pub fn towards(self, to: Self, k: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Self {
            knobs: std::array::from_fn(|i| mix(self.knobs[i], to.knobs[i])),
            needle: mix(self.needle, to.needle),
            glow: mix(self.glow, to.glow),
        }
    }
}

/// `p` turned to the left by `angle` about the axis through `pivot`.
pub fn turned(p: V, [x, y]: [f32; 2], angle: f32) -> V {
    let (sin, cos) = angle.sin_cos();
    let (a, b) = (p[0] - x, p[1] - y);
    [x + a * cos - b * sin, y + a * sin + b * cos, p[2]]
}

/// A line and the normals of the two faces that meet there. Without normals it is always drawn.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub ends: [V; 2],
    pub normals: [V; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Piece<T> {
    pub part: Part,
    pub joint: Joint,
    pub shape: T,
}

#[derive(Default)]
pub struct Model {
    /// Corners of triangles.
    pub faces: Vec<Piece<[V; 3]>>,
    pub edges: Vec<Piece<Edge>>,
}

type Polygon = Vec<V>;

/// `n` points around `middle`, across `axis`.
fn circle(middle: V, axis: V, radius: f32, n: usize) -> Polygon {
    let axis = unit(axis);
    let away = if axis[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = unit(cross(axis, away));
    let v = cross(axis, u);
    (0..n)
        .map(|i| {
            let (sin, cos) = (TAU * (i as f32 + 0.5) / n as f32).sin_cos();
            add(middle, add(times(u, cos * radius), times(v, sin * radius)))
        })
        .collect()
}

/// The surface through `rings` of points, with a lid on both ends.
fn skin(rings: &[Polygon]) -> Vec<Polygon> {
    let n = rings[0].len();
    let mut faces: Vec<Polygon> = rings
        .windows(2)
        .flat_map(|pair| {
            (0..n).map(move |i| {
                let j = (i + 1) % n;
                vec![pair[0][i], pair[0][j], pair[1][j], pair[1][i]]
            })
        })
        .collect();
    faces.push(rings[0].iter().rev().copied().collect());
    faces.push(rings[rings.len() - 1].clone());
    faces
}

/// A body of revolution: `profile` has distances along `axis` from `from`, and radii.
fn lathe(from: V, axis: V, profile: &[[f32; 2]], n: usize) -> Vec<Polygon> {
    let axis = unit(axis);
    let ring = |&[along, radius]: &[f32; 2]| circle(add(from, times(axis, along)), axis, radius, n);
    skin(&profile.iter().map(ring).collect::<Vec<_>>())
}

/// A trunk or a branch from `a` to `b`, thinner at the end.
fn limb(a: V, b: V, [from, to]: [f32; 2], n: usize) -> Vec<Polygon> {
    let way = sub(b, a);
    lathe(a, way, &[[0.0, from], [dot(way, way).sqrt(), to]], n)
}

/// A box from one corner to the other.
fn block(a: V, b: V) -> Vec<Polygon> {
    let side = |z: f32| vec![[a[0], a[1], z], [b[0], a[1], z], [b[0], b[1], z], [a[0], b[1], z]];
    skin(&[side(a[2]), side(b[2])])
}

/// A box with its middle at `x` and `y`, `w` wide and `h` high, from `back` to `front`.
fn plate([x, y]: [f32; 2], [w, h]: [f32; 2], back: f32, front: f32) -> Vec<Polygon> {
    block([x - w / 2.0, y - h / 2.0, back], [x + w / 2.0, y + h / 2.0, front])
}

const OUT: V = [0.0, 0.0, 1.0];
const UP: V = [0.0, 1.0, 0.0];

// One unit is a decimetre, and the front of the panel is at z = 0. A panel of 19 inches is 482.6 mm
// wide, and a unit of height 44.45 mm.
const WIDE: f32 = 4.826;
const UNIT: f32 = 0.4445;
/// The panel: three units high, with a little air.
const HIGH: f32 = 3.0 * UNIT - 0.01;
const PANEL: f32 = 0.035;
/// The case behind it, which fits between the rails.
const BODY: f32 = 4.36;
const DEEP: f32 = 2.9;
const WALL: f32 = 0.03;

const SCOPE: [f32; 2] = [-1.56, 0.0];
const SCOPE_R: f32 = 0.40;
/// The knobs in the order of the voice, and then OUTPUT: where, and their radius.
const DIALS: [([f32; 2], f32); KNOBS] = {
    let mut all = [([0.0; 2], 0.115); KNOBS];
    all[DRIVE] = ([-0.65, 0.0], 0.27);
    all[ODD].0 = [-0.06, 0.28];
    all[EVEN].0 = [0.34, 0.28];
    all[CUTOFF].0 = [0.74, 0.28];
    all[SAT_GAIN].0 = [-0.06, -0.28];
    all[BALANCE].0 = [0.34, -0.28];
    all[KNOBS - 1].0 = [0.74, -0.28];
    all
};
const SWEEP: f32 = 1.5 * PI;
/// The middle of the meter's glass, its size, and where its needle turns.
const METER: [f32; 2] = [1.50, 0.16];
const GLASS: [f32; 2] = [0.86, 0.56];
const NEEDLE: [f32; 2] = [1.50, -0.07];
const SWING: f32 = 0.5 * PI;

impl Model {
    pub fn new() -> Self {
        let mut m = Self::default();
        m.rack();
        m.case();
        m.scope();
        m.knobs();
        m.meter();
        m.switches();
        m.inside();
        m.back();
        m
    }

    /// Take a closed solid. Between two faces that are nearly flat there is no line, and between
    /// the facets of a round part only its outline.
    fn solid(&mut self, part: Part, joint: Joint, mut faces: Vec<Polygon>) {
        // From a corner of its own, as it is small and far from the middle of the scene.
        let o = faces[0][0];
        let sixth = |f: &Polygon, i: usize| dot(sub(f[0], o), cross(sub(f[i - 1], o), sub(f[i], o)));
        let volume: f32 = faces.iter().map(|f| (2..f.len()).map(|i| sixth(f, i)).sum::<f32>()).sum();
        if volume < 0.0 {
            for f in &mut faces {
                f.reverse();
            }
        }
        let key = |p: V| p.map(|v| (v * 2e5).round() as i32);
        let mut open: HashMap<_, V> = HashMap::new();
        for f in &faces {
            // Newell's: right for any flat polygon, and for one that is a little bent.
            let from = f[0];
            let around = (0..f.len()).map(|i| cross(sub(f[i], from), sub(f[(i + 1) % f.len()], from)));
            let normal = unit(around.fold([0.0; 3], add));
            for i in 0..f.len() {
                let (a, b) = (f[i], f[(i + 1) % f.len()]);
                let Some(other) = open.remove(&(key(b), key(a))) else {
                    open.insert((key(a), key(b)), normal);
                    continue;
                };
                let flat = dot(normal, other);
                if flat < 0.9995 {
                    let normals = if flat < 0.3 { [[0.0; 3]; 2] } else { [normal, other] };
                    self.edges.push(Piece { part, joint, shape: Edge { ends: [a, b], normals } });
                }
            }
            let fan = (2..f.len()).map(|i| Piece { part, joint, shape: [f[0], f[i - 1], f[i]] });
            self.faces.extend(fan);
        }
        debug_assert!(open.is_empty(), "an open solid in {part:?}");
    }

    fn still(&mut self, part: Part, faces: Vec<Polygon>) {
        self.solid(part, Joint::Still, faces);
    }

    /// Lines from point to point that always show, unless something is before them.
    fn trace(&mut self, part: Part, joint: Joint, points: &[V]) {
        for pair in points.windows(2) {
            let shape = Edge { ends: [pair[0], pair[1]], normals: [[0.0; 3]; 2] };
            self.edges.push(Piece { part, joint, shape });
        }
    }

    fn ring(&mut self, part: Part, middle: V, axis: V, radius: f32, n: usize) {
        let mut points = circle(middle, axis, radius, n);
        points.push(points[0]);
        self.trace(part, Joint::Still, &points);
    }

    /// The rails, and the units above and below.
    fn rack(&mut self) {
        let (low, high) = (-4.0 * UNIT, 3.5 * UNIT);
        for side in [-1.0, 1.0] {
            let x = side * (WIDE / 2.0 - 0.08);
            self.still(Part::Rack, block([x - 0.08, low, -0.16], [x + 0.08, high, -PANEL - 0.005]));
            let edge = side * (WIDE / 2.0 + 0.03);
            let rear = -DEEP - 0.35;
            self.still(Part::Rack, block([edge - 0.03, low, rear], [edge + 0.03, low + 0.10, -0.16]));
            self.still(Part::Rack, block([edge - 0.08, low, rear], [edge + 0.08, high, rear + 0.10]));
            // The holes of the rails, where no panel hides them.
            for i in 0..5 {
                let y = HIGH / 2.0 + 0.10 + 0.14 * i as f32;
                let (a, b) = (x - 0.035, x + 0.035);
                let z = -PANEL;
                let hole = [[a, y, z], [b, y, z], [b, y + 0.07, z], [a, y + 0.07, z], [a, y, z]];
                self.trace(Part::Rack, Joint::Still, &hole);
            }
        }
        // A panel for the air below, with two rows of slots.
        let y = -1.5 * UNIT - UNIT / 2.0 - 0.005;
        self.still(Part::Rack, plate([0.0, y], [WIDE, UNIT - 0.02], -PANEL, 0.0));
        for (i, row) in (0..26).flat_map(|i| [(i, 0.09), (i, -0.09)]) {
            let x = (i as f32 - 12.5) * 0.15;
            self.slot(Part::Rack, [x, y + row], [0.05, 0.13]);
        }
    }

    /// A hole with round ends in a panel, `w` and `h` over all.
    fn slot(&mut self, part: Part, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        let r = w.min(h) / 2.0;
        let (a, b) = (w / 2.0 - r, h / 2.0 - r);
        let points: Vec<V> = (0..=12)
            .map(|i| {
                let (sin, cos) = (TAU * (i as f32 + 0.5) / 12.0).sin_cos();
                [x + a * cos.signum() + r * cos, y + b * sin.signum() + r * sin, 0.004]
            })
            .collect();
        self.trace(part, Joint::Still, &points);
    }

    /// The panel with its screws and handles, and the case without its lid.
    fn case(&mut self) {
        self.still(Part::Case, plate([0.0, 0.0], [WIDE, HIGH], -PANEL, 0.0));
        for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let at = [x * (WIDE / 2.0 - 0.08), y * 0.50];
            self.slot(Part::Print, at, [0.11, 0.075]);
            let screw = lathe([at[0], at[1], 0.0], OUT, &[[0.005, 0.045], [0.03, 0.045], [0.045, 0.02]], 12);
            self.still(Part::Control, screw);
        }
        for side in [-1.0, 1.0] {
            let x = side * (WIDE / 2.0 - 0.24);
            let bar = |a: V, b: V| limb(a, b, [0.035, 0.035], 10);
            for y in [-0.42, 0.42] {
                self.still(Part::Case, lathe([x, y, 0.0], OUT, &[[0.0, 0.06], [0.02, 0.06]], 12));
                self.still(Part::Case, bar([x, y, 0.02], [x, y, 0.27]));
            }
            self.still(Part::Case, bar([x, -0.455, 0.27], [x, 0.455, 0.27]));
        }
        let (x, y) = (BODY / 2.0, HIGH / 2.0 - 0.02);
        self.still(Part::Case, block([-x, -y, -DEEP], [x, -y + WALL, -PANEL]));
        for side in [-1.0, 1.0] {
            let (a, b) = (side * x, side * (x - WALL));
            self.still(Part::Case, block([a.min(b), -y + WALL, -DEEP], [a.max(b), y, -PANEL]));
        }
        self.still(Part::Case, block([-x + WALL, -y + WALL, -DEEP], [x - WALL, y, -DEEP + WALL]));
    }

    /// The scope, with the curve of order 7 on its screen.
    fn scope(&mut self) {
        let [x, y] = SCOPE;
        let bezel = [[0.0, SCOPE_R + 0.09], [0.04, SCOPE_R + 0.09], [0.07, SCOPE_R + 0.03]];
        self.still(Part::Control, lathe([x, y, 0.0], OUT, &bezel, 40));
        let z = 0.074;
        self.ring(Part::Control, [x, y, z], OUT, SCOPE_R, 40);
        for i in -3_i8..=3 {
            let at = f32::from(i) * SCOPE_R / 4.0;
            let half = (SCOPE_R * SCOPE_R - at * at).sqrt();
            self.trace(Part::Print, Joint::Still, &[[x + at, y - half, z], [x + at, y + half, z]]);
            self.trace(Part::Print, Joint::Still, &[[x - half, y + at, z], [x + half, y + at, z]]);
        }
        let curve = polysat::Curve::new(polysat::Order::Seven, 1.0, 0.0);
        let top = curve.eval(1.0);
        let points: Vec<V> = (0..=48)
            .map(|i| {
                let u = f64::from(i) / 24.0 - 1.0;
                let v = (curve.eval(u) / top) as f32;
                [x + u as f32 * SCOPE_R * 0.84, y + v * SCOPE_R * 0.5, z + 0.004]
            })
            .collect();
        self.trace(Part::Glow, Joint::Still, &points);
    }

    fn knobs(&mut self) {
        for (k, ([x, y], r)) in DIALS.into_iter().enumerate() {
            let is_large = k == DRIVE;
            let n = if is_large { 36 } else { 24 };
            let marks = if is_large { 21 } else { 11 };
            for i in 0..marks {
                let angle = SWEEP * (i as f32 / (marks - 1) as f32 - 0.5);
                let long = if i % 5 == 0 { 0.055 } else { 0.03 };
                let at = |r: f32| turned([x, y + r, 0.004], [x, y], angle);
                self.trace(Part::Print, Joint::Still, &[at(r + 0.03), at(r + 0.03 + long)]);
            }
            let joint = Joint::Knob(k);
            let high = if is_large { 0.24 } else { 0.16 };
            let profile = [[0.0, r], [0.05, r], [0.06, r * 0.80], [high - 0.015, r * 0.74], [high, r * 0.66]];
            self.solid(Part::Control, joint, lathe([x, y, 0.008], OUT, &profile, n));
            // The edge of the cap, and a pointer over the skirt and the cap.
            let (skirt, top) = (0.063, high + 0.012);
            let mut edge = circle([x, y, high + 0.01], OUT, r * 0.66, n);
            edge.push(edge[0]);
            self.trace(Part::Control, joint, &edge);
            self.trace(Part::Control, joint, &[[x, y + r * 0.82, skirt], [x, y + r * 0.99, skirt]]);
            let (w, from, to) = (r * 0.045, y + r * 0.10, y + r * 0.62);
            let bar = [[x - w, from, top], [x - w, to, top], [x + w, to, top], [x + w, from, top]];
            self.trace(Part::Control, joint, &bar);
            // Its grip.
            for i in 0..n / 2 {
                let angle = TAU * (i as f32 + 0.5) / (n / 2) as f32;
                let at = |r: f32, z: f32| turned([x, y + r, z], [x, y], angle);
                self.trace(Part::Print, joint, &[at(r * 0.805, 0.075), at(r * 0.745, high - 0.01)]);
            }
        }
    }

    /// The meter for what the leveller takes.
    fn meter(&mut self) {
        let [x, y] = METER;
        let [w, h] = GLASS;
        self.still(Part::Control, plate(METER, [w + 0.12, h + 0.12], 0.0, 0.05));
        let z = 0.054;
        let glass = |w: f32, h: f32| {
            [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5), (-0.5, -0.5)]
                .map(|(a, b)| [x + a * w, y + b * h, z])
        };
        self.trace(Part::Control, Joint::Still, &glass(w, h));
        // The scale, on an arc around the needle's axis.
        let at = |r: f32, t: f32| turned([NEEDLE[0], NEEDLE[1] + r, z], NEEDLE, (0.5 - t) * SWING);
        let arc: Vec<V> = (0..=24).map(|i| at(0.37, i as f32 / 24.0)).collect();
        self.trace(Part::Print, Joint::Still, &arc);
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let long = if i % 5 == 0 { 0.07 } else { 0.04 };
            self.trace(Part::Print, Joint::Still, &[at(0.37, t), at(0.37 + long, t)]);
        }
        let hub: Vec<V> = (0..=10).map(|i| at(0.05, i as f32 / 5.0 - 0.5)).collect();
        self.trace(Part::Control, Joint::Still, &hub);
        let [x, y] = NEEDLE;
        let needle = [[x, y + 0.05, z + 0.004], [x, y + 0.42, z + 0.004]];
        self.trace(Part::Glow, Joint::Needle, &needle);
    }

    /// CHANNELS, ORDER and AUTO LEVEL, the switch for the power and its lamp.
    fn switches(&mut self) {
        for (x, lean) in [(1.14, 0.06), (1.34, -0.06), (1.54, 0.06)] {
            let foot = [x, -0.42, 0.0];
            self.still(Part::Control, lathe(foot, OUT, &[[0.0, 0.05], [0.025, 0.05]], 6));
            self.still(Part::Control, lathe(foot, OUT, &[[0.025, 0.03], [0.05, 0.026]], 10));
            self.still(Part::Control, limb([x, -0.42, 0.05], [x, -0.42 + lean, 0.17], [0.013, 0.022], 8));
        }
        self.still(Part::Control, plate([1.82, -0.42], [0.16, 0.24], 0.0, 0.025));
        self.still(Part::Control, plate([1.82, -0.36], [0.11, 0.10], 0.025, 0.05));
        let lamp = lathe([-1.99, 0.48, 0.0], OUT, &[[0.0, 0.045], [0.02, 0.045], [0.05, 0.02]], 12);
        self.still(Part::Glow, lamp);
    }

    /// From left to right the way of the sound: up through the cards, the bottles and down again.
    /// The power is at the back.
    fn inside(&mut self) {
        let floor = -HIGH / 2.0 + 0.01 + WALL;
        let board = floor + 0.07;
        self.still(Part::Inside, block([-1.95, board - 0.02, -1.55], [1.95, board, -0.25]));
        // A card for each doubling, and each higher than the one before.
        for (side, k) in [-1.0, 1.0].into_iter().flat_map(|side| (0..4_u8).map(move |k| (side, k))) {
            let x = side * (1.75 - 0.27 * f32::from(k));
            let top = board + 0.42 + 0.13 * f32::from(k);
            self.still(Part::Inside, block([x - 0.015, board, -1.40], [x + 0.015, top, -0.40]));
            // As many chips as it has times the rate, in two rows.
            let chips = 2_u8 << (k / 2);
            for i in 0..chips {
                let z = -1.40 + (f32::from(i) + 0.5) / f32::from(chips) - 0.06;
                for y in [board + 0.10, board + 0.28] {
                    let (a, b) = (x + 0.015, x + 0.045);
                    self.still(Part::Inside, block([a, y, z], [b, y + 0.10, z + 0.12]));
                }
            }
        }
        for x in [-0.30, 0.30] {
            self.bottle([x, board, -0.85]);
        }
        // The transformer, two capacitors and the fins that cool the regulators.
        let donut: Vec<[f32; 2]> = vec![[0.0, 0.34], [0.05, 0.42], [0.28, 0.42], [0.33, 0.34]];
        self.still(Part::Inside, lathe([-1.35, floor, -2.25], UP, &donut, 28));
        self.still(Part::Inside, lathe([-1.35, floor + 0.33, -2.25], UP, &[[0.0, 0.16], [0.02, 0.16]], 20));
        for x in [-0.55, -0.15, 0.25] {
            let can = [[0.0, 0.15], [0.56, 0.15], [0.59, 0.13]];
            self.still(Part::Inside, lathe([x, floor, -2.35], UP, &can, 20));
            let (y, r) = (floor + 0.594, 0.08);
            let at = [x, y, -2.35];
            self.trace(Part::Inside, Joint::Still, &[add(at, [-r, 0.0, 0.0]), add(at, [r, 0.0, 0.0])]);
            self.trace(Part::Inside, Joint::Still, &[add(at, [0.0, 0.0, -r]), add(at, [0.0, 0.0, r])]);
        }
        self.still(Part::Inside, block([0.75, floor, -2.62], [1.95, floor + 0.06, -2.02]));
        for i in 0..9 {
            let x = 0.78 + 0.138 * i as f32;
            self.still(Part::Inside, block([x, floor + 0.06, -2.62], [x + 0.035, floor + 0.60, -2.02]));
        }
    }

    /// A tube on its socket. Its glass hides nothing, so there is only its outline.
    fn bottle(&mut self, foot: V) {
        self.still(Part::Inside, lathe(foot, UP, &[[0.0, 0.17], [0.08, 0.17], [0.09, 0.14]], 20));
        let glass = [[0.09, 0.13], [0.14, 0.155], [0.62, 0.155], [0.72, 0.12], [0.77, 0.05], [0.80, 0.012]];
        let mut alone = Self::default();
        alone.still(Part::Control, lathe(foot, UP, &glass, 24));
        self.edges.extend(alone.edges.into_iter().filter(|e| e.shape.normals != [[0.0; 3]; 2]));
        self.still(Part::Inside, lathe(add(foot, [0.0, 0.18, 0.0]), UP, &[[0.0, 0.075], [0.36, 0.075]], 10));
        for y in [0.16, 0.56] {
            self.still(Part::Inside, lathe(add(foot, [0.0, y, 0.0]), UP, &[[0.0, 0.11], [0.015, 0.11]], 16));
        }
        // The heater looks out above and below the anode.
        for (a, b) in [(0.10, 0.16), (0.575, 0.64)] {
            let wire = [[-0.03, a], [-0.02, b], [0.0, a], [0.02, b], [0.03, a]];
            for turn in [0.0_f32, PI / 2.0] {
                let points = wire.map(|[r, y]| add(foot, [r * turn.cos(), y, r * turn.sin()]));
                self.trace(Part::Glow, Joint::Still, &points);
            }
        }
    }

    /// Sockets for the sound, the mains and XMOD, with cables in some of them.
    fn back(&mut self) {
        let rear = [0.0, 0.0, -1.0];
        let z = -DEEP;
        for (i, x) in [1.75, 1.33, 0.75, 0.33].into_iter().enumerate() {
            self.still(Part::Control, plate([x, 0.20], [0.30, 0.36], z - 0.02, z));
            self.still(Part::Control, lathe([x, 0.20, z - 0.02], rear, &[[0.0, 0.125], [0.03, 0.125]], 20));
            for pin in 0..3 {
                let (sin, cos) = (TAU * (pin as f32 + 0.25) / 3.0).sin_cos();
                let at = [x + 0.06 * cos, 0.20 + 0.06 * sin, z - 0.052];
                self.ring(Part::Control, at, rear, 0.016, 8);
            }
            if i % 2 == 0 {
                self.cable([x, 0.20, z - 0.05], 0.09, -1.55 - 0.25 * i as f32);
            }
        }
        // XMOD: eight small jacks, as many plugins as one likes to meet.
        for i in 0..8 {
            let at = [-0.18 - 0.19 * i as f32, 0.28, z];
            self.still(Part::Control, lathe(at, rear, &[[0.0, 0.055], [0.03, 0.055], [0.045, 0.04]], 6));
            if [1, 2, 5].contains(&i) {
                self.cable([at[0], at[1], z - 0.045], 0.032, -1.2 - 0.3 * i as f32);
            }
        }
        // The mains: socket, fuse, and a plate for the number.
        self.still(Part::Control, plate([-1.78, -0.22], [0.42, 0.34], z - 0.03, z));
        for (x, y) in [(-1.86, -0.26), (-1.70, -0.26), (-1.78, -0.17)] {
            self.still(Part::Control, plate([x, y], [0.03, 0.07], z - 0.05, z - 0.03));
        }
        self.still(
            Part::Control,
            lathe([-1.35, -0.22, z], rear, &[[0.0, 0.08], [0.06, 0.08], [0.07, 0.06]], 16),
        );
        let label = |w: f32, h: f32| {
            [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5), (-0.5, -0.5)]
                .map(|(a, b)| [0.9 + a * w, -0.32 + b * h, z - 0.004])
        };
        self.trace(Part::Print, Joint::Still, &label(1.4, 0.36));
        for i in 0..4 {
            let y = -0.20 - 0.08 * i as f32;
            let end = 0.9 + [0.55, 0.25, 0.45, 0.1][i];
            self.trace(Part::Print, Joint::Still, &[[0.3, y, z - 0.004], [end, y, z - 0.004]]);
        }
    }

    /// A plug of `radius` in a socket at the back, and its cable, which hangs down to the side.
    fn cable(&mut self, from: V, radius: f32, aside: f32) {
        let rear = [0.0, 0.0, -1.0];
        let plug = [[0.0, radius], [0.20, radius], [0.28, radius * 0.5]];
        self.still(Part::Control, lathe(from, rear, &plug, 14));
        // A curve of Bézier's, as rings across it.
        let p0 = add(from, [0.0, 0.0, -0.27]);
        let ends = [p0, add(p0, [0.0, 0.0, -0.5]), add(p0, [aside * 0.3, -1.1, -0.5]), {
            add(p0, [aside * 0.6, -2.6, 0.1])
        }];
        let at = |t: f32| {
            let s = 1.0 - t;
            let share = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            share.into_iter().zip(ends).fold([0.0; 3], |sum, (k, p)| add(sum, times(p, k)))
        };
        // Across its own way the ring must not roll, so all of them share one direction.
        let side = [1.0, 0.0, 0.0];
        let rings: Vec<Polygon> = (0..=18)
            .map(|i| {
                let t = i as f32 / 18.0;
                let way = unit(sub(at((t + 0.01).min(1.0)), at((t - 0.01).max(0.0))));
                let v = unit(cross(way, side));
                let u = cross(v, way);
                (0..10)
                    .map(|k| {
                        let (sin, cos) = (TAU * k as f32 / 10.0).sin_cos();
                        add(at(t), times(add(times(u, cos), times(v, sin)), radius * 0.45))
                    })
                    .collect()
            })
            .collect();
        self.still(Part::Case, skin(&rings));
    }
}

/// Where the camera stands: angles in degrees, and what it looks at from how far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: V,
    /// Where on the page that is: 1 is the right or the upper edge.
    pub at: [f32; 2],
}

/// Height of the page over the distance to it, twice.
const FOCAL: f32 = 2.7;
const NEAR: f32 = 0.05;
const FAR: f32 = 60.0;

impl Shot {
    const fn new(yaw: f32, pitch: f32, distance: f32, target: V) -> Self {
        Self { yaw, pitch, distance, target, at: [0.0; 2] }
    }

    const fn aside(mut self, at: [f32; 2]) -> Self {
        self.at = at;
        self
    }

    /// From the left and above, over the controls: the front, and the bottles behind it.
    pub const SOUND: Self = Self::new(-24.0, 36.0, 13.0, [0.0, 0.0, -1.0]).aside([-0.315, 0.35]);
    /// Over the cards and the bottles.
    pub const XMOD: Self = Self::new(32.0, 40.0, 6.0, [0.0, 0.0, -1.2]);
    /// The back, with its cables.
    pub const SETUP: Self = Self::new(160.0, 16.0, 8.4, [0.0, -0.1, -2.0]).aside([0.0, -0.46]);

    /// `k` of the way to `to`.
    #[must_use]
    pub fn towards(self, to: Self, k: f32) -> Self {
        let mix = |a: f32, b: f32| if (b - a).abs() < 1e-3 { b } else { a + (b - a) * k };
        Self {
            yaw: mix(self.yaw, to.yaw),
            pitch: mix(self.pitch, to.pitch),
            distance: mix(self.distance, to.distance),
            target: std::array::from_fn(|i| mix(self.target[i], to.target[i])),
            at: std::array::from_fn(|i| mix(self.at[i], to.at[i])),
        }
    }

    /// The eye, and the directions to the right, up and back from there.
    pub fn eye(&self) -> (V, [V; 3]) {
        let (sy, cy) = self.yaw.to_radians().sin_cos();
        let (sp, cp) = self.pitch.to_radians().sin_cos();
        let back = [sy * cp, sp, cy * cp];
        let right = [cy, 0.0, -sy];
        (add(self.target, times(back, self.distance)), [right, cross(back, right), back])
    }

    /// Clip space from a place relative to the eye, column by column.
    pub fn matrix(&self, aspect: f32) -> [f32; 16] {
        let (_, [right, up, back]) = self.eye();
        let depth = (FAR + NEAR) / (NEAR - FAR);
        let mut m = [0.0; 16];
        for k in 0..3 {
            m[4 * k] = right[k] * FOCAL / aspect - back[k] * self.at[0];
            m[4 * k + 1] = up[k] * FOCAL - back[k] * self.at[1];
            m[4 * k + 2] = back[k] * depth;
            m[4 * k + 3] = -back[k];
        }
        m[14] = 2.0 * FAR * NEAR / (NEAR - FAR);
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_solid_is_closed_and_every_number_real() {
        // An open solid would stop `new`.
        let m = Model::new();
        let corners = m.faces.iter().flat_map(|f| f.shape).chain(m.edges.iter().flat_map(|e| e.shape.ends));
        for p in corners {
            assert!(p.iter().all(|v| v.is_finite() && v.abs() < 8.0), "{p:?}");
        }
        for part in Part::ALL {
            assert!(m.edges.iter().any(|e| e.part == part), "{part:?}");
        }
        for joint in Joint::all() {
            assert!(m.edges.iter().any(|e| e.joint == joint), "{joint:?}");
        }
        assert!((2_000..30_000).contains(&m.faces.len()), "{} faces", m.faces.len());
    }

    #[test]
    fn what_turns_stays_clear_of_the_rest() {
        for (i, ([x, y], r)) in DIALS.into_iter().enumerate() {
            for ([u, v], other) in &DIALS[i + 1..] {
                assert!((x - u).hypot(y - v) > r + other + 0.1);
            }
            assert!((x - SCOPE[0]).hypot(y - SCOPE[1]) > r + SCOPE_R + 0.17);
            assert!(x + r + 0.1 < METER[0] - GLASS[0] / 2.0 - 0.06);
            assert!(y.abs() + r + 0.1 < HIGH / 2.0);
        }
        // The needle stays on its glass.
        for needle in [0.0, 0.5, 1.0] {
            let angle = Pose { needle, ..Pose::REST }.angle(Joint::Needle);
            let tip = turned([NEEDLE[0], NEEDLE[1] + 0.42, 0.0], NEEDLE, angle);
            assert!((0..2).all(|k| (tip[k] - METER[k]).abs() < GLASS[k] / 2.0), "{tip:?}");
        }
    }

    #[test]
    fn knobs_turn_to_the_right() {
        let pose = Pose { knobs: [1.0; KNOBS], ..Pose::REST };
        let at = turned([0.0, 1.0, 0.0], [0.0; 2], pose.angle(Joint::Knob(0)) / 1.5);
        assert!((at[0] - 1.0).abs() < 1e-5 && at[1].abs() < 1e-5);
    }

    #[test]
    fn the_target_is_where_the_page_wants_it() {
        for shot in [Shot::SOUND, Shot::XMOD, Shot::SETUP] {
            let p = sub(shot.target, shot.eye().0);
            let m = shot.matrix(4.0 / 3.0);
            let row = |r: usize| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r];
            assert!((row(0) / row(3) - shot.at[0]).abs() < 1e-5);
            assert!((row(1) / row(3) - shot.at[1]).abs() < 1e-5);
        }
    }
}
