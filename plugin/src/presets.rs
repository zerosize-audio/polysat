//! Sounds as data: what undo keeps, what a `.polysat.json` file holds, and the presets that come
//! with the plugin.

use serde::{Deserialize, Serialize};

use crate::engine::{Channels, Hardness, Kind, Rate};
use crate::shared::tidy;
use crate::spec::{KNOBS, MARGIN, OUTPUT, SPLIT_HIGH, SPLIT_LOW, VOICE, WINDOW};

/// The preset of a new instance.
pub const FIRST: &str = "Power On";
/// The format of a file. A reader accepts anything up to its own.
pub const VERSION: u32 = 1;
const FORMAT: &str = "polysat";

/// Everything that is heard, with knobs normalised.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub name: String,
    pub voices: [[f32; KNOBS]; 2],
    pub output: f32,
    pub auto_level: bool,
    pub kind: Kind,
    pub channels: Channels,
    pub hardness: Hardness,
    pub rate: Rate,
    pub window: f32,
    pub margin: f32,
    pub splits: [f32; 2],
}

/// One voice, in the units that the editor shows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Voice {
    pub drive_db: f32,
    pub odd_percent: f32,
    pub even_percent: f32,
    pub cutoff_hz: f32,
    pub sat_gain_db: f32,
    pub balance_percent: f32,
    /// Drive of the bands, for `tanh` on three of them.
    pub low_db: f32,
    pub mid_db: f32,
    pub high_db: f32,
}

impl Voice {
    const START: Self = {
        let mut all = [0.0; KNOBS];
        let mut i = 0;
        while i < KNOBS {
            all[i] = VOICE[i].default;
            i += 1;
        }
        Self::of(all)
    };

    /// In the order of [`VOICE`].
    const fn of(
        [
            drive_db,
            odd_percent,
            even_percent,
            cutoff_hz,
            sat_gain_db,
            balance_percent,
            low_db,
            mid_db,
            high_db,
        ]: [f32; KNOBS],
    ) -> Self {
        Self {
            drive_db,
            odd_percent,
            even_percent,
            cutoff_hz,
            sat_gain_db,
            balance_percent,
            low_db,
            mid_db,
            high_db,
        }
    }

    const fn all(self) -> [f32; KNOBS] {
        [
            self.drive_db,
            self.odd_percent,
            self.even_percent,
            self.cutoff_hz,
            self.sat_gain_db,
            self.balance_percent,
            self.low_db,
            self.mid_db,
            self.high_db,
        ]
    }
}

impl Default for Voice {
    fn default() -> Self {
        Self::START
    }
}

/// A sound in the units that the editor shows, for files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub format: String,
    pub version: u32,
    pub name: String,
    /// Which of the saturators.
    #[serde(rename = "type")]
    pub kind: Kind,
    pub channels: Channels,
    pub order: Hardness,
    pub window_ms: f32,
    pub margin_db: f32,
    pub oversampling: Rate,
    pub split_low_hz: f32,
    pub split_high_hz: f32,
    pub auto_level: bool,
    pub output_db: f32,
    /// Both channels, or the mid.
    pub main: Voice,
    pub side: Voice,
}

impl Default for Preset {
    fn default() -> Self {
        Self::from(&FACTORY[0])
    }
}

impl From<&Sound> for Preset {
    fn from(s: &Sound) -> Self {
        // No more digits than there are behind them, so that a file is pleasant to read.
        let neat = |v: f32| (v * 1000.0).round() / 1000.0;
        let voice = |k: [f32; KNOBS]| Voice::of(std::array::from_fn(|i| neat(VOICE[i].map.value(k[i]))));
        Self {
            format: FORMAT.to_owned(),
            version: VERSION,
            name: s.name.clone(),
            kind: s.kind,
            channels: s.channels,
            order: s.hardness,
            oversampling: s.rate,
            split_low_hz: neat(SPLIT_LOW.map.value(s.splits[0])),
            split_high_hz: neat(SPLIT_HIGH.map.value(s.splits[1])),
            window_ms: neat(WINDOW.map.value(s.window)),
            margin_db: neat(MARGIN.map.value(s.margin)),
            auto_level: s.auto_level,
            output_db: neat(OUTPUT.map.value(s.output)),
            main: voice(s.voices[0]),
            side: voice(s.voices[1]),
        }
    }
}

impl From<&Preset> for Sound {
    /// Every value is brought into its range.
    fn from(p: &Preset) -> Self {
        let voice = |v: Voice| {
            let all = v.all();
            std::array::from_fn(|i| VOICE[i].map.norm(all[i]))
        };
        Self {
            name: tidy(&p.name),
            voices: [voice(p.main), voice(p.side)],
            output: OUTPUT.map.norm(p.output_db),
            auto_level: p.auto_level,
            kind: p.kind,
            channels: p.channels,
            hardness: p.order,
            rate: p.oversampling,
            splits: [SPLIT_LOW.map.norm(p.split_low_hz), SPLIT_HIGH.map.norm(p.split_high_hz)],
            window: WINDOW.map.norm(p.window_ms),
            margin: MARGIN.map.norm(p.margin_db),
        }
    }
}

impl Sound {
    /// # Errors
    ///
    /// If it cannot be written, which no sound that plays is known to do.
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(&Preset::from(self)).map_err(|e| e.to_string())
    }

    /// # Errors
    ///
    /// If `text` is no preset, or one of a later version.
    pub fn from_json(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Mark {
            format: String,
            version: u32,
        }
        let mark: Mark = serde_json::from_str(text).map_err(|_| "not a Polysat preset")?;
        if mark.format != FORMAT {
            return Err("not a Polysat preset".to_owned());
        }
        if mark.version > VERSION {
            return Err("made by a later version of Polysat".to_owned());
        }
        let preset: Preset = serde_json::from_str(text).map_err(|e| format!("not a Polysat preset: {e}"))?;
        Ok(Self::from(&preset))
    }
}

/// A preset that comes with the plugin.
pub struct Factory {
    pub name: &'static str,
    /// What it is for, for the line at the bottom of the editor.
    pub about: &'static str,
    kind: Kind,
    channels: Channels,
    order: Hardness,
    window_ms: f32,
    margin_db: f32,
    splits_hz: [f32; 2],
    auto_level: bool,
    output_db: f32,
    main: Voice,
    side: Voice,
}

impl From<&Factory> for Preset {
    fn from(f: &Factory) -> Self {
        Self {
            format: FORMAT.to_owned(),
            version: VERSION,
            name: f.name.to_owned(),
            kind: f.kind,
            channels: f.channels,
            order: f.order,
            oversampling: Rate::X8,
            split_low_hz: f.splits_hz[0],
            split_high_hz: f.splits_hz[1],
            window_ms: f.window_ms,
            margin_db: f.margin_db,
            auto_level: f.auto_level,
            output_db: f.output_db,
            main: f.main,
            side: f.side,
        }
    }
}

impl Factory {
    #[must_use]
    pub fn sound(&self) -> Sound {
        Sound::from(&Preset::from(self))
    }

    /// Stereo, order 7 and everything as in a new instance but for the voice. It levels itself.
    const fn new(name: &'static str, about: &'static str, main: Voice) -> Self {
        Self {
            name,
            about,
            kind: Kind::Polynomial,
            splits_hz: [SPLIT_LOW.default, SPLIT_HIGH.default],
            channels: Channels::Stereo,
            order: Hardness::Seven,
            window_ms: WINDOW.default,
            margin_db: MARGIN.default,
            auto_level: true,
            output_db: 0.0,
            main,
            side: Voice::START,
        }
    }

    /// One `tanh`.
    const fn tanh(name: &'static str, about: &'static str, drive: f32, balance: f32) -> Self {
        let mut preset = Self::new(name, about, voice(drive, 100.0, 0.0, 0.0, 0.0, balance));
        preset.kind = Kind::Tanh;
        preset
    }

    /// `tanh` on three bands, with more or less drive for each.
    const fn bands(
        name: &'static str,
        about: &'static str,
        drive: f32,
        [low, mid, high]: [f32; 3],
        balance: f32,
    ) -> Self {
        let mut preset = Self::tanh(name, about, drive, balance);
        preset.kind = Kind::Bands;
        (preset.main.low_db, preset.main.mid_db, preset.main.high_db) = (low, mid, high);
        preset
    }

    const fn output(mut self, db: f32) -> Self {
        self.output_db = db;
        self
    }

    const fn splits(mut self, hz: [f32; 2]) -> Self {
        self.splits_hz = hz;
        self
    }

    const fn order(mut self, order: Hardness) -> Self {
        self.order = order;
        self
    }

    const fn leveller(mut self, window_ms: f32, margin_db: f32) -> Self {
        (self.window_ms, self.margin_db) = (window_ms, margin_db);
        self
    }

    const fn side(mut self, side: Voice) -> Self {
        (self.channels, self.side) = (Channels::MidSide, side);
        self
    }
}

const fn voice(drive: f32, odd: f32, even: f32, cutoff: f32, gain: f32, balance: f32) -> Voice {
    Voice::of([drive, odd, even, cutoff, gain, balance, 0.0, 0.0, 0.0])
}

/// In the order of the list. The first one is that of a new instance.
pub static FACTORY: [Factory; 26] = [
    Factory {
        auto_level: false,
        ..Factory::new(
            FIRST,
            "As the library starts: full scale just reaches the top of the curve.",
            Voice::START,
        )
    },
    Factory::new(
        "Mix Bus",
        "A little of everything, for a whole mix. Leave it on.",
        voice(3.0, 70.0, 4.0, 0.0, 0.0, 100.0),
    )
    .order(Hardness::Three)
    .leveller(10.0, 6.0),
    Factory::new(
        "Warm Iron",
        "Warm: odd and even in balance, for voices and bass.",
        voice(12.0, 85.0, 18.0, 0.0, 0.0, 100.0),
    )
    .order(Hardness::Three),
    Factory::new(
        "Single Triode",
        "Mostly the second harmonic, like one triode.",
        voice(8.0, 55.0, 42.0, 0.0, 0.0, 100.0),
    )
    .order(Hardness::Three)
    .leveller(5.0, 6.0),
    Factory::new(
        "Red Panel",
        "Dense and thick, without a hard edge.",
        voice(24.0, 100.0, 10.0, 0.0, 0.0, 100.0),
    ),
    Factory::new(
        "Into the Rails",
        "The hardest curve with all the drive it can use.",
        voice(36.0, 100.0, 0.0, 0.0, 0.0, 100.0),
    )
    .order(Hardness::Fifteen)
    .leveller(2.0, 0.0),
    Factory::new(
        "Parallel Path",
        "Strong saturation under the dry sound, which keeps its attacks.",
        voice(30.0, 100.0, 12.0, 0.0, 0.0, 35.0),
    ),
    Factory::new(
        "Drum Bus",
        "For a drum bus: body from the curve, punch from the dry sound.",
        voice(18.0, 100.0, 8.0, 0.0, 0.0, 60.0),
    )
    .leveller(4.0, 3.0),
    Factory::new(
        "Air Band",
        "Air: only the top is saturated, and mixed in louder.",
        voice(24.0, 100.0, 15.0, 5000.0, 2.0, 55.0),
    ),
    Factory::new(
        "Presence",
        "Presence from 2 kHz up, for dull recordings.",
        voice(18.0, 90.0, 20.0, 2000.0, 1.5, 65.0),
    ),
    Factory::new(
        "Clean Sub",
        "Everything above 120 Hz growls, and the sub stays as it is.",
        voice(27.0, 100.0, 15.0, 120.0, 0.0, 100.0),
    ),
    Factory::new(
        "Small Speaker",
        "Harmonics of a low bass that a telephone can play.",
        voice(33.0, 100.0, 30.0, 40.0, 0.0, 70.0),
    )
    .leveller(8.0, 3.0),
    Factory::new(
        "Wide Grain",
        "Mid and side apart: the sides get the grain, and the middle stays clear.",
        voice(3.0, 60.0, 0.0, 0.0, 0.0, 100.0),
    )
    .side(voice(24.0, 100.0, 15.0, 300.0, 2.0, 100.0)),
    Factory::new(
        "Driven Centre",
        "The middle is driven and the sides are left alone.",
        voice(21.0, 100.0, 12.0, 0.0, 0.0, 100.0),
    )
    .side(voice(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)),
    Factory::new(
        "Slow Glue",
        "A slow leveller before a soft curve: even and close, for a bus.",
        voice(30.0, 60.0, 5.0, 0.0, 0.0, 100.0),
    )
    .order(Hardness::Three)
    .leveller(60.0, 9.0),
    Factory::new(
        "Fast Attack",
        "As fast as the leveller gets. Attacks go deep into the curve.",
        voice(42.0, 100.0, 25.0, 0.0, 0.0, 85.0),
    )
    .order(Hardness::Fifteen)
    .leveller(0.5, 0.0),
    Factory::new(
        "Half Wave",
        "Asymmetric and half dry, for keys and guitars.",
        voice(15.0, 75.0, -35.0, 80.0, 0.0, 50.0),
    ),
    Factory::new(
        "Curve Bypassed",
        "No curve at all: the leveller alone, as a clean and quick one.",
        voice(24.0, 0.0, 0.0, 0.0, 0.0, 100.0),
    )
    .leveller(20.0, 6.0),
    Factory::tanh(
        "Classic Tanh",
        "TANH: the saturation that everybody knows, with a gentle push.",
        9.0,
        100.0,
    )
    .output(-3.0),
    Factory::tanh("Hot Tape", "TANH: loud sounds get dense and the quiet ones come up.", 18.0, 100.0)
        .output(-8.0),
    Factory::tanh("Fuzz Box", "TANH: nearly a square. It aliases a little, as such boxes do.", 36.0, 100.0)
        .output(-14.0),
    Factory::tanh("Tanh Underneath", "TANH: a driven copy under the dry sound.", 24.0, 40.0).output(-1.5),
    Factory::bands(
        "Three Bands",
        "TANH 3-BAND: every band is driven alone, so a loud bass does not bury what is above it.",
        12.0,
        [0.0, 0.0, 0.0],
        100.0,
    )
    .output(-5.5),
    Factory::bands(
        "Bass Weight",
        "TANH 3-BAND: the low band is driven, the top stays open.",
        9.0,
        [12.0, 0.0, -9.0],
        100.0,
    )
    .output(-2.5),
    Factory::bands(
        "Vocal Edge",
        "TANH 3-BAND: bite in the middle, for voices and guitars.",
        12.0,
        [-9.0, 6.0, 0.0],
        80.0,
    )
    .output(-3.5)
    .splits([250.0, 4000.0]),
    Factory::bands(
        "Bright Dust",
        "TANH 3-BAND: grain on the top only, for a dull mix.",
        6.0,
        [-15.0, -6.0, 15.0],
        70.0,
    )
    .output(-2.0)
    .splits([400.0, 5000.0]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Engine, Live, Processor, Setup};
    use crate::spec::DRIVE;

    #[test]
    fn a_file_brings_the_sound_back() {
        for factory in &FACTORY {
            let sound = factory.sound();
            let text = sound.to_json().expect("it is written");
            let back = Sound::from_json(&text).expect("it is read");
            // Hertz and decibels are rounded on their way to a knob.
            for (a, b) in back.voices.iter().flatten().zip(sound.voices.iter().flatten()) {
                assert!((a - b).abs() < 1e-5, "{}: {a} is not {b}", factory.name);
            }
            assert_eq!(Sound { voices: sound.voices, ..back }, sound, "{}", factory.name);
        }
    }

    #[test]
    fn other_files_are_refused_and_bad_values_repaired() {
        for text in ["", "{}", "[1]", r#"{"format":"array","version":1}"#] {
            assert!(Sound::from_json(text).is_err(), "{text}");
        }
        let later = r#"{"format":"polysat","version":99}"#;
        assert!(Sound::from_json(later).expect_err("too new").contains("later"));
        let wild = r#"{"format":"polysat","version":1,"main":{"drive_db":1e9},"window_ms":-5}"#;
        let sound = Sound::from_json(wild).expect("repaired");
        assert_eq!((sound.voices[0][DRIVE], sound.window), (1.0, 0.0));
        let short = Sound::from_json(r#"{"format":"polysat","version":1}"#).expect("a start");
        assert_eq!(short, FACTORY[0].sound());
    }

    #[test]
    fn the_presets_have_names_of_their_own_and_fit_their_ranges() {
        let mut names: Vec<_> = FACTORY.iter().map(|f| f.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), FACTORY.len());
        for f in &FACTORY {
            // Nothing was cut off on the way in.
            let mut there = Preset::from(f);
            let back = Preset::from(&f.sound());
            there.name.clone_from(&back.name);
            for (a, b) in [(there.main, back.main), (there.side, back.side)] {
                assert!(
                    a.all().iter().zip(b.all()).all(|(a, b)| (a - b).abs() < 0.01 * a.abs().max(1.0)),
                    "{}",
                    f.name
                );
            }
            assert!((there.window_ms - back.window_ms).abs() < 0.01 && there.margin_db == back.margin_db);
        }
    }

    /// A preset must not be a surprise for the ears: a plucked chord keeps about its loudness, and
    /// never gets past full scale by much.
    #[test]
    fn the_presets_are_about_as_loud_as_what_goes_in() {
        const SR: f32 = 48_000.0;
        let input: Vec<[f32; 2]> = (0..SR as usize * 2)
            .map(|i| {
                let t = i as f32 / SR;
                let env = (-4.0 * (t * 4.0).fract()).exp() * 0.25;
                let v = |hz: f32| (2.0 * (t * hz).fract() - 1.0) * env;
                [v(110.0) + v(165.4), v(110.0) + v(277.7)]
            })
            .collect();
        let rms = |x: &[[f32; 2]]| (x.iter().flatten().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let mut off = Vec::new();
        for f in &FACTORY {
            let s = f.sound();
            let setup = Setup {
                sample_rate: SR,
                kind: s.kind,
                channels: s.channels,
                hardness: s.hardness,
                rate: s.rate,
                window: s.window,
                margin: s.margin,
                splits: s.splits,
            };
            let live = Live { voices: s.voices, output: s.output, auto_level: s.auto_level, bypass: false };
            let mut p = Processor::new(Box::new(Engine::new(setup, &live)));
            let mut out = vec![[0.0; 2]; input.len()];
            for (x, y) in input.chunks(64).zip(out.chunks_mut(64)) {
                p.process(&live, x, y);
            }
            let half = input.len() / 2;
            let change = 20.0 * (rms(&out[half..]) / rms(&input[half..])).log10();
            let peak = out.iter().flatten().fold(0.0_f32, |m, v| m.max(v.abs()));
            println!("{:16} {change:+.1} dB, peak {peak:.2}", f.name);
            if change.abs() >= 3.0 || peak >= 1.3 {
                off.push(f.name);
            }
        }
        assert!(off.is_empty(), "{off:?}");
    }
}
