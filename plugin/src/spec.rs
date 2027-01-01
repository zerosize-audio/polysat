//! What a knob means: its range in the units of the library, its text, and how typed text is read.

/// A curve from a normalised value to the unit of a setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Map {
    Lin {
        lo: f32,
        hi: f32,
        unit: Unit,
    },
    /// Geometric: equal steps are equal ratios.
    Exp {
        lo: f32,
        hi: f32,
        unit: Unit,
    },
    /// Geometric, and OFF at the bottom.
    Cutoff {
        lo: f32,
        hi: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Db,
    Percent,
    /// From minus to plus.
    Bipolar,
    Ms,
    Hz,
}

/// Below this a [`Map::Cutoff`] is OFF.
const OFF_TO: f32 = 0.02;

impl Map {
    /// The value at `n`. OFF is 0.
    #[must_use]
    pub fn value(self, n: f32) -> f32 {
        let n = n.clamp(0.0, 1.0);
        match self {
            Self::Lin { lo, hi, .. } => lo + (hi - lo) * n,
            Self::Exp { lo, hi, .. } => lo * (hi / lo).powf(n),
            Self::Cutoff { .. } if n < OFF_TO => 0.0,
            Self::Cutoff { lo, hi } => lo * (hi / lo).powf((n - OFF_TO) / (1.0 - OFF_TO)),
        }
    }

    /// The normalised value of `v`, inside the range. The inverse of [`Map::value`].
    #[must_use]
    pub fn norm(self, v: f32) -> f32 {
        let n = match self {
            Self::Lin { lo, hi, .. } => (v - lo) / (hi - lo),
            Self::Exp { lo, hi, .. } => (v.max(lo) / lo).ln() / (hi / lo).ln(),
            Self::Cutoff { .. } if v <= 0.0 => 0.0,
            Self::Cutoff { lo, hi } => OFF_TO + (1.0 - OFF_TO) * (v.max(lo) / lo).ln() / (hi / lo).ln(),
        };
        if n.is_finite() { n.clamp(0.0, 1.0) } else { 0.0 }
    }

    /// The value at `n` as shown to the user.
    #[must_use]
    pub fn text(self, n: f32) -> String {
        // Adding zero turns a negative zero into a plain one.
        let round = |v: f32, by: f32| (v * by).round() / by + 0.0;
        let v = self.value(n);
        match self {
            Self::Cutoff { .. } if v == 0.0 => "OFF".to_owned(),
            Self::Cutoff { .. } if v >= 999.5 => format!("{:.2} kHz", v / 1000.0),
            Self::Cutoff { .. } => format!("{v:.0} Hz"),
            Self::Lin { unit, .. } | Self::Exp { unit, .. } => match unit {
                Unit::Db => match round(v, 10.0) {
                    0.0 => "0.0 dB".to_owned(),
                    v => format!("{v:+.1} dB"),
                },
                Unit::Percent => format!("{:.0} %", round(v, 1.0)),
                Unit::Bipolar => match round(v, 1.0) {
                    0.0 => "0 %".to_owned(),
                    v => format!("{v:+.0} %"),
                },
                Unit::Ms if v < 9.95 => format!("{v:.1} ms"),
                Unit::Ms => format!("{v:.0} ms"),
                Unit::Hz if v >= 999.5 => format!("{:.2} kHz", v / 1000.0),
                Unit::Hz => format!("{v:.0} Hz"),
            },
        }
    }

    /// Typed text to a normalised value: a number with or without its unit, `1.2k` or `off`.
    #[must_use]
    pub fn read(self, text: &str) -> Option<f32> {
        let t = text.trim().to_lowercase();
        if matches!(self, Self::Cutoff { .. }) && t == "off" {
            return Some(0.0);
        }
        let split =
            t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(t.len());
        let (number, suffix) = t.split_at(split);
        let v: f32 = number.parse().ok().filter(|v: &f32| v.is_finite())?;
        let v = match (self, suffix.trim()) {
            (Self::Cutoff { .. } | Self::Exp { unit: Unit::Hz, .. }, s) if s.starts_with('k') => v * 1000.0,
            (Self::Lin { unit: Unit::Ms, .. } | Self::Exp { unit: Unit::Ms, .. }, "s") => v * 1000.0,
            _ => v,
        };
        Some(self.norm(v))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    pub map: Map,
    /// In the unit of the map.
    pub default: f32,
    /// What it does, for the line at the bottom of the editor.
    pub about: &'static str,
}

impl Spec {
    /// The default, normalised.
    #[must_use]
    pub fn start(&self) -> f32 {
        self.map.norm(self.default)
    }
}

const fn db(lo: f32, hi: f32) -> Map {
    Map::Lin { lo, hi, unit: Unit::Db }
}

const PERCENT: Map = Map::Lin { lo: 0.0, hi: 100.0, unit: Unit::Percent };

/// The knobs that the mid and the side have each of their own, in the order of every array of them.
pub const VOICE: [Spec; KNOBS] = [
    Spec {
        name: "DRIVE",
        map: db(-24.0, 60.0),
        default: 0.0,
        about: "Gain into the curve. It is taken off again behind it, so the colour changes and quiet sounds keep their level.",
    },
    Spec {
        name: "ODD",
        map: PERCENT,
        default: 100.0,
        about: "From a straight line to the full curve: how strong the odd harmonics are.",
    },
    Spec {
        name: "EVEN",
        map: Map::Lin { lo: -50.0, hi: 50.0, unit: Unit::Bipolar },
        default: 0.0,
        about: "Moves the sound off the middle of the curve, which adds even harmonics. The sign is their polarity.",
    },
    Spec {
        name: "CUTOFF",
        map: Map::Cutoff { lo: 20.0, hi: 10_000.0 },
        default: 0.0,
        about: "Only what is above this frequency is saturated. OFF saturates everything.",
    },
    Spec {
        name: "SAT GAIN",
        map: db(-24.0, 24.0),
        default: 0.0,
        about: "Gain of the saturated band, behind the curve.",
    },
    Spec {
        name: "BALANCE",
        map: PERCENT,
        default: 100.0,
        about: "From the dry sound to the saturated one. The dry sound is delayed to match.",
    },
    Spec { name: "LOW", map: db(-24.0, 24.0), default: 0.0, about: "More or less drive for the low band." },
    Spec {
        name: "MID",
        map: db(-24.0, 24.0),
        default: 0.0,
        about: "More or less drive for the middle band.",
    },
    Spec { name: "HIGH", map: db(-24.0, 24.0), default: 0.0, about: "More or less drive for the high band." },
];
pub const KNOBS: usize = 9;
pub const DRIVE: usize = 0;
pub const ODD: usize = 1;
pub const EVEN: usize = 2;
pub const CUTOFF: usize = 3;
pub const SAT_GAIN: usize = 4;
pub const BALANCE: usize = 5;
pub const LOW: usize = 6;
pub const MID: usize = 7;
pub const HIGH: usize = 8;

pub static OUTPUT: Spec =
    Spec { name: "OUTPUT", map: db(-24.0, 24.0), default: 0.0, about: "Gain of everything that comes out." };
pub static WINDOW: Spec = Spec {
    name: "WINDOW",
    map: Map::Exp { lo: 0.5, hi: 100.0, unit: Unit::Ms },
    default: 2.0,
    about: "What the leveller averages over. Longer is cleaner on dense sounds, and half of it is latency.",
};
pub static MARGIN: Spec = Spec {
    name: "MARGIN",
    map: db(0.0, 24.0),
    default: 3.0,
    about: "How far below the top of the curve the leveller holds a loud sine.",
};
pub static SPLIT_LOW: Spec = Spec {
    name: "SPLIT LOW",
    map: Map::Exp { lo: 60.0, hi: 1000.0, unit: Unit::Hz },
    default: 300.0,
    about: "Where the low band ends and the middle one begins.",
};
pub static SPLIT_HIGH: Spec = Spec {
    name: "SPLIT HIGH",
    map: Map::Exp { lo: 1000.0, hi: 10_000.0, unit: Unit::Hz },
    default: 2500.0,
    about: "Where the middle band ends and the high one begins.",
};
pub static MACRO: Spec = Spec {
    name: "MACRO",
    map: PERCENT,
    default: 0.0,
    about: "Moves nothing here: route it to any Zerosize plugin on the XMOD page.",
};

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> impl Iterator<Item = Spec> {
        VOICE.into_iter().chain([OUTPUT, WINDOW, MARGIN, SPLIT_LOW, SPLIT_HIGH, MACRO])
    }

    #[test]
    fn a_value_comes_back_from_its_norm() {
        for spec in all() {
            for i in 0..=100 {
                let n = i as f32 / 100.0;
                let v = spec.map.value(n);
                let back = spec.map.value(spec.map.norm(v));
                assert!((back - v).abs() <= 1e-3 * v.abs().max(1.0), "{} at {n}: {v} and {back}", spec.name);
            }
            assert!((spec.map.value(spec.start()) - spec.default).abs() < 1e-4, "{}", spec.name);
        }
    }

    #[test]
    fn what_is_shown_can_be_typed() {
        for spec in all() {
            for i in 0..=40 {
                let text = spec.map.text(i as f32 / 40.0);
                let n = spec.map.read(&text).unwrap_or_else(|| panic!("{text} does not read"));
                assert_eq!(spec.map.text(n), text, "{}", spec.name);
            }
        }
        let cutoff = VOICE[CUTOFF].map;
        assert_eq!(cutoff.text(cutoff.read("1.2k").expect("a value")), "1.20 kHz");
        assert_eq!(cutoff.value(cutoff.read("off").expect("a value")), 0.0);
        assert_eq!(cutoff.read("loud"), None);
        assert_eq!(VOICE[DRIVE].map.text(VOICE[DRIVE].start()), "0.0 dB");
    }
}
