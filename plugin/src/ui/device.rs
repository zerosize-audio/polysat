//! What is behind the pages: the unit that Polysat would be on a table, with its lid off, and where
//! the camera stands on each page.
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
    pub const ALL: [Self; 5] = [Self::Case, Self::Inside, Self::Control, Self::Print, Self::Glow];

    /// How far its lines are from the ground's colour to the ink's, or to the accent if it glows.
    pub const fn strength(self, glow: f32) -> f32 {
        match self {
            Self::Case => 0.17,
            Self::Inside => 0.12,
            Self::Control => 0.15,
            Self::Print => 0.09,
            Self::Glow => 0.16 + 0.20 * glow,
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

/// The strokes of a letter on a grid 2 wide and 4 high: each pair of digits is a point.
fn strokes(c: char) -> &'static [&'static str] {
    match c {
        'A' => &["0003142320", "0222"],
        'B' => &["00041423120212211000"],
        'C' => &["24040020"],
        'D' => &["00041423211000"],
        'E' => &["24040020", "0212"],
        'F' => &["240400", "0212"],
        'G' => &["240400202212"],
        'H' => &["0004", "2024", "0222"],
        'I' | '1' => &["1014"],
        'L' => &["040020"],
        'M' => &["0004122420"],
        'N' => &["00042024"],
        'O' | '0' => &["0004242000"],
        'P' => &["0004242202"],
        'R' => &["0004242202", "1220"],
        'S' | '5' => &["240402222000"],
        'T' => &["0424", "1410"],
        'U' => &["04002024"],
        'V' => &["041024"],
        'W' => &["0400122024"],
        'X' => &["0024", "0420"],
        'Y' => &["041224", "1210"],
        '/' => &["0024"],
        '2' => &["042422020020"],
        '3' => &["04242000", "0222"],
        '4' => &["040222", "2420"],
        '6' => &["240400202202"],
        '7' => &["042410"],
        '8' => &["0004242000", "0222"],
        _ => &[],
    }
}

const OUT: V = [0.0, 0.0, 1.0];
const UP: V = [0.0, 1.0, 0.0];

// One unit is a decimetre, and the front of the panel is at z = 0.
const WIDE: f32 = 4.5;
const HIGH: f32 = 1.32;
const PANEL: f32 = 0.035;
const DEEP: f32 = 2.9;
const WALL: f32 = 0.03;
/// The cheeks at both ends: how thick, and how far they stand out around the case.
const CHEEK: f32 = 0.15;
const PROUD: f32 = 0.05;
/// What the feet stand on.
const TABLE: f32 = -HIGH / 2.0 - 0.17;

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
/// What is printed over them, where they do not hide it. Those of the curve are the bands' in the third type.
const NAMES: [&str; KNOBS] = {
    let mut all = ["OUTPUT"; KNOBS];
    all[DRIVE] = "DRIVE";
    all[ODD] = "ODD/LOW";
    all[EVEN] = "EVEN/MID";
    all[CUTOFF] = "CUT/HIGH";
    all[SAT_GAIN] = "GAIN";
    all[BALANCE] = "BALANCE";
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

    /// Printed text, `high`, with its middle at `at`. On the back it reads from there.
    fn print(&mut self, text: &str, at: V, high: f32, is_back: bool) {
        let (unit, step) = (high / 4.0, high * 0.82);
        let across = if is_back { -1.0 } else { 1.0 };
        let start = -step * (text.len() as f32 - 1.0) / 2.0;
        for (i, c) in text.chars().enumerate() {
            let middle = start + step * i as f32;
            for stroke in strokes(c) {
                let digit = |b: u8| f32::from(b - b'0');
                let points: Vec<V> = (stroke.as_bytes().chunks(2))
                    .map(|p| {
                        let (x, y) = (middle + (digit(p[0]) - 1.0) * unit, (digit(p[1]) - 2.0) * unit);
                        add(at, [across * x, y, 0.0])
                    })
                    .collect();
                self.trace(Part::Print, Joint::Still, &points);
            }
        }
    }

    /// The head of a screw, with a cross in it.
    fn screw(&mut self, part: Part, at: V, axis: V, radius: f32) {
        self.still(part, lathe(at, axis, &[[0.0, radius], [0.012, radius], [0.02, radius * 0.7]], 12));
        let cross = circle(add(at, times(unit(axis), 0.022)), axis, radius * 0.45, 4);
        self.trace(part, Joint::Still, &[cross[0], cross[2]]);
        self.trace(part, Joint::Still, &[cross[1], cross[3]]);
    }

    /// A hole with round ends in a wall that faces to the back or the front.
    fn slot(&mut self, [x, y, z]: V, [w, h]: [f32; 2]) {
        let r = w.min(h) / 2.0;
        let (a, b) = (w / 2.0 - r, h / 2.0 - r);
        let points: Vec<V> = (0..=12)
            .map(|i| {
                let (sin, cos) = (TAU * (i as f32 + 0.5) / 12.0).sin_cos();
                [x + a * cos.signum() + r * cos, y + b * sin.signum() + r * sin, z]
            })
            .collect();
        self.trace(Part::Print, Joint::Still, &points);
    }

    fn ring(&mut self, part: Part, middle: V, axis: V, radius: f32, n: usize) {
        let mut points = circle(middle, axis, radius, n);
        points.push(points[0]);
        self.trace(part, Joint::Still, &points);
    }

    /// The panel between two cheeks, and the case without its lid, on four feet.
    fn case(&mut self) {
        self.still(Part::Case, plate([0.0, 0.0], [WIDE, HIGH], -PANEL, 0.0));
        // A groove around the panel, its screws, and the name.
        let (a, b, z) = (WIDE / 2.0 - 0.05, HIGH / 2.0 - 0.05, 0.004);
        self.trace(Part::Print, Joint::Still, &[[-a, -b, z], [a, -b, z], [a, b, z], [-a, b, z], [-a, -b, z]]);
        for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            self.screw(Part::Control, [x * (a - 0.07), y * (b - 0.07), 0.0], OUT, 0.035);
        }
        for x in [-1.03, 0.97] {
            self.trace(Part::Print, Joint::Still, &[[x, -0.52, z], [x, 0.52, z]]);
        }
        self.print("POLYSAT", [-0.65, 0.53, z], 0.085, false);
        let (x, y) = (WIDE / 2.0, HIGH / 2.0 - 0.02);
        self.still(Part::Case, block([-x, -y, -DEEP], [x, -y + WALL, -PANEL]));
        for side in [-1.0, 1.0] {
            let (a, b) = (side * x, side * (x - WALL));
            self.still(Part::Case, block([a.min(b), -y + WALL, -DEEP], [a.max(b), y, -PANEL]));
            self.cheek(side);
            for z in [-0.35, -DEEP + 0.35] {
                let foot = [side * (x - 0.30), -y, z];
                let down = [0.0, -1.0, 0.0];
                let high = -y - TABLE;
                let profile = [[0.0, 0.17], [high - 0.03, 0.15], [high, 0.13]];
                self.still(Part::Case, lathe(foot, down, &profile, 20));
            }
        }
        self.still(Part::Case, block([-x + WALL, -y + WALL, -DEEP], [x - WALL, y, -DEEP + WALL]));
    }

    /// A board with round corners and a bevel on its outside, held by two bolts.
    fn cheek(&mut self, side: f32) {
        const ROUND: f32 = 0.16;
        let outline = |x: f32, by: f32| -> Polygon {
            let (top, front, back) = (HIGH / 2.0 + PROUD - by, PROUD - by, -DEEP - PROUD + by);
            let r = ROUND - by;
            let corners = [(front, top, 0.0), (back, top, 1.0), (back, -top, 2.0), (front, -top, 3.0)];
            (corners.into_iter().flat_map(|(z, y, quarter)| (0..=5).map(move |i| (z, y, quarter, i))))
                .map(|(z, y, quarter, i)| {
                    let (sin, cos) = (PI / 2.0 * (quarter + i as f32 / 5.0)).sin_cos();
                    [x, y - r * y.signum() + r * sin, z + if z > -1.0 { -r } else { r } + r * cos]
                })
                .collect()
        };
        let inner = side * (WIDE / 2.0 + 0.003);
        let outer = inner + side * CHEEK;
        let rings = [outline(inner, 0.0), outline(outer - side * 0.035, 0.0), outline(outer, 0.035)];
        self.still(Part::Case, skin(&rings));
        // The grain of the wood, which bends around a knot.
        for i in 0..13 {
            let y = (i as f32 - 6.0) * 0.095;
            let points: Vec<V> = (0..=24)
                .map(|k| {
                    let z = -0.10 - (DEEP - 0.20) * k as f32 / 24.0;
                    let near = (-((z + 1.75) / 0.34).powi(2)).exp() * 0.085 * (-(y / 0.30).powi(2)).exp();
                    let bend = near * if y < 0.0 { -1.0 } else { 1.0 } + 0.014 * (z * 2.3 + y * 4.0).sin();
                    [outer + side * 0.004, y + bend, z]
                })
                .collect();
            self.trace(Part::Print, Joint::Still, &points);
        }
        for z in [-0.45, -DEEP + 0.45] {
            let bolt =
                lathe([outer, 0.0, z], [side, 0.0, 0.0], &[[0.0, 0.07], [0.02, 0.07], [0.03, 0.055]], 16);
            self.still(Part::Control, bolt);
            self.ring(Part::Control, [outer + side * 0.034, 0.0, z], [side, 0.0, 0.0], 0.028, 6);
        }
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
        for i in 0..4 {
            let at = turned([x, y + SCOPE_R + 0.055, 0.052], SCOPE, TAU * (i as f32 + 0.5) / 4.0);
            self.ring(Part::Control, at, OUT, 0.016, 8);
        }
        // Small steps on the two middle lines of the screen.
        for i in -15_i8..=15 {
            let at = f32::from(i) * SCOPE_R / 16.0;
            self.trace(Part::Print, Joint::Still, &[[x + at, y - 0.012, z], [x + at, y + 0.012, z]]);
            self.trace(Part::Print, Joint::Still, &[[x - 0.012, y + at, z], [x + 0.012, y + at, z]]);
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
            let marks = if is_large { 41 } else { 21 };
            let high = if is_large { 0.05 } else { 0.036 };
            self.print(NAMES[k], [x, y + r + 0.125, 0.004], high, false);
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
            // Its grip, and a dish in the cap.
            let mut dish = circle([x, y, high + 0.011], OUT, r * 0.5, n);
            dish.push(dish[0]);
            self.trace(Part::Print, joint, &dish);
            for i in 0..n {
                let angle = TAU * (i as f32 + 0.5) / n as f32;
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
        let inner: Vec<V> = (0..=24).map(|i| at(0.33, i as f32 / 24.0)).collect();
        self.trace(Part::Print, Joint::Still, &inner);
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            let long = if i % 5 == 0 { 0.07 } else { 0.035 };
            self.trace(Part::Print, Joint::Still, &[at(0.37, t), at(0.37 + long, t)]);
        }
        for (text, t) in [("0", 0.0), ("20", 0.5), ("40", 1.0)] {
            self.print(text, at(0.47, t), 0.035, false);
        }
        self.print("LEVEL", [x, y + 0.03, z], 0.04, false);
        for (a, b) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            self.ring(Part::Control, [x + a * (w / 2.0 + 0.03), y + b * (h / 2.0 + 0.03), z], OUT, 0.014, 8);
        }
        let hub: Vec<V> = (0..=10).map(|i| at(0.05, i as f32 / 5.0 - 0.5)).collect();
        self.trace(Part::Control, Joint::Still, &hub);
        let [x, y] = NEEDLE;
        let needle = [[x, y + 0.05, z + 0.004], [x, y + 0.42, z + 0.004]];
        self.trace(Part::Glow, Joint::Needle, &needle);
    }

    /// CHANNELS, ORDER and AUTO LEVEL, the switch for the power and its lamp.
    fn switches(&mut self) {
        self.print("POWER", [1.82, -0.25, 0.004], 0.034, false);
        for (x, lean, name) in [(1.14, 0.06, "M/S"), (1.34, -0.06, "ORDER"), (1.54, 0.06, "AUTO")] {
            self.print(name, [x, -0.25, 0.004], 0.034, false);
            let foot = [x, -0.42, 0.0];
            self.ring(Part::Print, [x, -0.42, 0.004], OUT, 0.072, 16);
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
        self.parts(board);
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
                    for leg in 0..5 {
                        let z = z + 0.012 + 0.024 * f32::from(leg as u8);
                        for (y, to) in [(y, y - 0.018), (y + 0.10, y + 0.118)] {
                            self.trace(Part::Print, Joint::Still, &[[b, y, z], [a + 0.004, to, z]]);
                        }
                    }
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
        // Its winding goes around the ring.
        for i in 0..44 {
            let (sin, cos) = (TAU * i as f32 / 44.0).sin_cos();
            let at = |r: f32, y: f32| [-1.35 + r * cos, floor + y, -2.25 + r * sin];
            let turn = [at(0.17, 0.334), at(0.34, 0.334), at(0.424, 0.28), at(0.424, 0.05)];
            self.trace(Part::Print, Joint::Still, &turn);
        }
        self.screw(Part::Inside, [-1.35, floor + 0.35, -2.25], UP, 0.06);
        for x in [-0.55, -0.15, 0.25] {
            let can = [[0.0, 0.15], [0.56, 0.15], [0.59, 0.13]];
            self.still(Part::Inside, lathe([x, floor, -2.35], UP, &can, 20));
            let (y, r) = (floor + 0.594, 0.08);
            let at = [x, y, -2.35];
            self.trace(Part::Inside, Joint::Still, &[add(at, [-r, 0.0, 0.0]), add(at, [r, 0.0, 0.0])]);
            self.trace(Part::Inside, Joint::Still, &[add(at, [0.0, 0.0, -r]), add(at, [0.0, 0.0, r])]);
            self.ring(Part::Print, [x, floor + 0.50, -2.35], UP, 0.152, 20);
            self.ring(Part::Print, [x, floor + 0.10, -2.35], UP, 0.152, 20);
            self.still(Part::Inside, lathe([x, floor, -2.35], UP, &[[0.0, 0.18], [0.05, 0.18]], 20));
        }
        self.still(Part::Inside, block([0.75, floor, -2.62], [1.95, floor + 0.06, -2.02]));
        for i in 0..9 {
            let x = 0.78 + 0.138 * i as f32;
            self.still(Part::Inside, block([x, floor + 0.06, -2.62], [x + 0.035, floor + 0.60, -2.02]));
        }
        // Three regulators are screwed to its foot.
        for x in [0.95, 1.35, 1.75] {
            self.still(Part::Inside, block([x - 0.07, floor, -2.00], [x + 0.07, floor + 0.20, -1.95]));
            self.screw(Part::Inside, [x, floor + 0.15, -1.95], OUT, 0.03);
            for leg in [-0.04, 0.0, 0.04] {
                let (x, y) = (x + leg, floor + 0.01);
                self.trace(Part::Print, Joint::Still, &[[x, y, -1.95], [x, y, -1.86]]);
            }
        }
    }

    /// What is soldered to the board: resistors, small capacitors, relays, and the tracks between them.
    fn parts(&mut self, board: f32) {
        for (x, z) in [(-1.88, -0.32), (1.88, -0.32), (-1.88, -1.48), (1.88, -1.48), (0.0, -0.32)] {
            self.screw(Part::Inside, [x, board, z], UP, 0.04);
        }
        for side in [-1.0, 1.0] {
            for i in 0..6 {
                let z = -1.43 + 0.085 * i as f32;
                let (a, b) = (side * 0.58, side * 0.78);
                let y = board + 0.03;
                self.still(Part::Inside, limb([a, y, z], [b, y, z], [0.022, 0.022], 8));
                self.trace(Part::Print, Joint::Still, &[[a - side * 0.05, board, z], [a, y, z]]);
                self.trace(Part::Print, Joint::Still, &[[b, y, z], [b + side * 0.05, board, z]]);
                for band in [0.25, 0.4, 0.55] {
                    self.ring(Part::Print, [a + (b - a) * band, y, z], [1.0, 0.0, 0.0], 0.024, 8);
                }
            }
            for i in 0..3 {
                let foot = [side * 0.68, board, -0.38 - 0.16 * i as f32];
                self.still(Part::Inside, lathe(foot, UP, &[[0.0, 0.055], [0.17, 0.055], [0.18, 0.045]], 14));
                self.ring(Part::Print, add(foot, [0.0, 0.02, 0.0]), UP, 0.057, 14);
            }
            // Tracks from the cards to the bottles, each around the one before.
            for i in 0..5 {
                let (y, by) = (board + 0.003, 0.035 * i as f32);
                let way = [[side * 0.90, y, -1.02 + by], [side * (0.62 - by), y, -1.02 + by]];
                self.trace(Part::Print, Joint::Still, &way);
                self.trace(Part::Print, Joint::Still, &[way[1], [side * 0.49, y, -0.89 + by * 0.4]]);
            }
            self.still(
                Part::Inside,
                block([side * 0.16 - 0.10, board, -1.46], [side * 0.16 + 0.10, board + 0.14, -1.30]),
            );
        }
        // Relays behind the board, which take the whole unit out of the way of the sound.
        let floor = board - 0.07;
        for i in 0..4 {
            let x = -0.72 + 0.36 * i as f32;
            self.still(Part::Inside, block([x, floor, -1.92], [x + 0.26, floor + 0.20, -1.72]));
            let y = floor + 0.204;
            let label =
                [[x + 0.04, y, -1.88], [x + 0.22, y, -1.88], [x + 0.22, y, -1.76], [x + 0.04, y, -1.76]];
            self.trace(Part::Print, Joint::Still, &label);
            self.trace(Part::Print, Joint::Still, &[label[3], label[0]]);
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
        // The grid's wire, its two rods, the getter under the top, and the pins.
        for i in 0..9 {
            self.ring(Part::Print, add(foot, [0.0, 0.21 + 0.038 * i as f32, 0.0]), UP, 0.078, 12);
        }
        for x in [-0.095, 0.095] {
            self.trace(Part::Print, Joint::Still, &[add(foot, [x, 0.12, 0.0]), add(foot, [x, 0.60, 0.0])]);
        }
        self.ring(Part::Print, add(foot, [0.0, 0.67, 0.0]), UP, 0.05, 14);
        self.ring(Part::Print, add(foot, [0.0, 0.69, 0.0]), UP, 0.05, 14);
        for i in 0..9 {
            let (sin, cos) = (TAU * i as f32 / 10.0).sin_cos();
            let at = |y: f32| add(foot, [0.10 * cos, y, 0.10 * sin]);
            self.trace(Part::Print, Joint::Still, &[at(0.092), at(0.14)]);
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

    /// Sockets for the sound, the mains and XMOD.
    fn back(&mut self) {
        let rear = [0.0, 0.0, -1.0];
        let z = -DEEP;
        for x in [1.75, 1.33, 0.75, 0.33] {
            self.still(Part::Control, plate([x, 0.20], [0.30, 0.36], z - 0.02, z));
            self.still(Part::Control, lathe([x, 0.20, z - 0.02], rear, &[[0.0, 0.125], [0.03, 0.125]], 20));
            for (a, b) in [(-0.115, 0.145), (0.115, -0.145)] {
                self.screw(Part::Control, [x + a, 0.20 + b, z - 0.02], rear, 0.018);
            }
            self.still(Part::Control, plate([x, 0.345], [0.07, 0.035], z - 0.05, z - 0.02));
            self.ring(Part::Control, [x, 0.20, z - 0.052], rear, 0.105, 20);
            for pin in 0..3 {
                let (sin, cos) = (TAU * (pin as f32 + 0.25) / 3.0).sin_cos();
                let at = [x + 0.06 * cos, 0.20 + 0.06 * sin, z - 0.052];
                self.ring(Part::Control, at, rear, 0.016, 8);
            }
        }
        // XMOD: eight small jacks, as many plugins as one likes to meet.
        for i in 0..8 {
            let at = [-0.18 - 0.19 * i as f32, 0.28, z];
            self.ring(Part::Control, add(at, [0.0, 0.0, -0.047]), rear, 0.022, 10);
            self.print(&(i + 1).to_string(), [at[0], 0.18, z - 0.004], 0.04, true);
            self.still(Part::Control, lathe(at, rear, &[[0.0, 0.055], [0.03, 0.055], [0.045, 0.04]], 6));
        }
        for (text, x, y, high) in [
            ("IN L", 1.75, -0.05, 0.05),
            ("IN R", 1.33, -0.05, 0.05),
            ("OUT L", 0.75, -0.05, 0.05),
            ("OUT R", 0.33, -0.05, 0.05),
            ("XMOD", -0.845, 0.42, 0.06),
            ("FUSE", -1.35, -0.36, 0.045),
            ("MAINS", -1.78, 0.02, 0.045),
            ("POLYSAT", 0.90, -0.205, 0.065),
        ] {
            self.print(text, [x, y, z - 0.005], high, true);
        }
        // The air for the bottles, and a post for the earth.
        for (i, y) in (0..14).flat_map(|i| [(i, -0.10), (i, -0.29), (i, -0.48)]) {
            self.slot([-0.06 - 0.075 * i as f32, y, z - 0.004], [0.032, 0.14]);
        }
        self.still(Part::Control, lathe([2.08, -0.32, z], rear, &[[0.0, 0.05], [0.04, 0.05]], 6));
        self.still(Part::Control, lathe([2.08, -0.32, z - 0.04], rear, &[[0.0, 0.028], [0.07, 0.028]], 12));
        for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0), (0.0, 1.0), (0.0, -1.0)] {
            self.screw(Part::Control, [x * (WIDE / 2.0 - 0.10), y * 0.55, z], rear, 0.032);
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
            let y = -0.28 - 0.055 * i as f32;
            let end = 0.9 + [0.55, 0.25, 0.45, 0.1][i];
            self.trace(Part::Print, Joint::Still, &[[0.3, y, z - 0.004], [end, y, z - 0.004]]);
        }
    }
}

/// Where the camera stands: angles in degrees, and what it looks at from how far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: V,
}

/// Height of the page over the distance to it, twice.
const FOCAL: f32 = 2.7;
const NEAR: f32 = 0.05;
const FAR: f32 = 60.0;

impl Shot {
    const fn new(yaw: f32, pitch: f32, distance: f32, target: V) -> Self {
        Self { yaw, pitch, distance, target }
    }

    /// From the left and above: the front, and the bottles behind it.
    pub const SOUND: Self = Self::new(-24.0, 34.0, 8.6, [0.0, 0.0, -1.2]);
    /// Over the cards and the bottles.
    pub const XMOD: Self = Self::new(32.0, 40.0, 6.0, [0.0, 0.0, -1.2]);
    /// The back, with its sockets.
    pub const SETUP: Self = Self::new(158.0, 26.0, 8.6, [0.0, 0.0, -1.8]);

    /// `k` of the way to `to`.
    #[must_use]
    pub fn towards(self, to: Self, k: f32) -> Self {
        let mix = |a: f32, b: f32| if (b - a).abs() < 1e-3 { b } else { a + (b - a) * k };
        Self {
            yaw: mix(self.yaw, to.yaw),
            pitch: mix(self.pitch, to.pitch),
            distance: mix(self.distance, to.distance),
            target: std::array::from_fn(|i| mix(self.target[i], to.target[i])),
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
            m[4 * k] = right[k] * FOCAL / aspect;
            m[4 * k + 1] = up[k] * FOCAL;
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
    fn the_target_is_in_the_middle_of_the_page() {
        for shot in [Shot::SOUND, Shot::XMOD, Shot::SETUP] {
            let p = sub(shot.target, shot.eye().0);
            let m = shot.matrix(4.0 / 3.0);
            let row = |r: usize| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r];
            assert!((row(0) / row(3)).abs() < 1e-5);
            assert!((row(1) / row(3)).abs() < 1e-5);
        }
    }
}
