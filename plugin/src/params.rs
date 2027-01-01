//! The host's parameters. Projects store their ids, so they never change.

use std::sync::Arc;

use nice_plug::prelude::*;

use crate::engine::{Channels, Hardness, Kind, Live, Rate, Setup};
use crate::presets::Sound;
use crate::shared::Shared;
use crate::spec::{KNOBS, MACRO, MARGIN, OUTPUT, SPLIT_HIGH, SPLIT_LOW, Spec, VOICE, WINDOW};
use crate::xmod::Seat;

pub const MACROS: usize = 4;

/// A normalised parameter shown in the unit of `spec`.
fn of(name: impl Into<String>, spec: &Spec) -> FloatParam {
    let map = spec.map;
    FloatParam::new(name, spec.start(), FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_value_to_string(Arc::new(move |v| map.text(v)))
        .with_string_to_value(Arc::new(move |t| map.read(t)))
}

/// The knobs of one voice: of both channels in stereo and of the mid in mid/side, or of the side.
#[derive(Params)]
pub struct VoiceParams {
    #[id = "drive"]
    pub drive: FloatParam,
    #[id = "odd"]
    pub odd: FloatParam,
    #[id = "even"]
    pub even: FloatParam,
    #[id = "cutoff"]
    pub cutoff: FloatParam,
    #[id = "sat_gain"]
    pub sat_gain: FloatParam,
    #[id = "balance"]
    pub balance: FloatParam,
    #[id = "low"]
    pub low: FloatParam,
    #[id = "mid"]
    pub mid: FloatParam,
    #[id = "high"]
    pub high: FloatParam,
}

impl VoiceParams {
    fn new(prefix: &str) -> Self {
        let names =
            ["Drive", "Odd", "Even", "Cutoff", "Sat Gain", "Balance", "Low Drive", "Mid Drive", "High Drive"];
        let mut all = names.iter().zip(&VOICE).map(|(name, spec)| of(format!("{prefix}{name}"), spec));
        let mut next = || all.next().expect("a name for each knob");
        Self {
            drive: next(),
            odd: next(),
            even: next(),
            cutoff: next(),
            sat_gain: next(),
            balance: next(),
            low: next(),
            mid: next(),
            high: next(),
        }
    }

    /// In the order of [`VOICE`].
    #[must_use]
    pub fn all(&self) -> [&FloatParam; KNOBS] {
        [
            &self.drive,
            &self.odd,
            &self.even,
            &self.cutoff,
            &self.sat_gain,
            &self.balance,
            &self.low,
            &self.mid,
            &self.high,
        ]
    }
}

#[derive(Params)]
pub struct MacroParam {
    #[id = "macro"]
    pub value: FloatParam,
}

#[derive(Params)]
pub struct PolysatParams {
    #[persist = "editor"]
    pub shared: Arc<Shared>,
    /// The place among the other plugins, with the routes to this one. No preset holds it.
    #[persist = "xmod"]
    pub xmod: Seat,

    #[nested]
    pub main: VoiceParams,
    #[nested(id_prefix = "side", group = "Side")]
    pub side: VoiceParams,
    #[id = "output"]
    pub output: FloatParam,
    #[id = "auto_level"]
    pub auto_level: BoolParam,
    /// Which of the library's saturators.
    #[id = "type"]
    pub kind: EnumParam<Kind>,
    #[id = "channels"]
    pub channels: EnumParam<Channels>,
    #[id = "order"]
    pub hardness: EnumParam<Hardness>,
    #[id = "oversampling"]
    pub rate: EnumParam<Rate>,
    #[id = "window"]
    pub window: FloatParam,
    #[id = "margin"]
    pub margin: FloatParam,
    #[id = "split_low"]
    pub split_low: FloatParam,
    #[id = "split_high"]
    pub split_high: FloatParam,
    #[id = "bypass"]
    pub bypass: BoolParam,
    /// For the others on XMOD.
    #[nested(array, group = "Macro")]
    pub macros: [MacroParam; MACROS],
}

impl PolysatParams {
    #[must_use]
    pub fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            xmod: Seat::default(),
            main: VoiceParams::new(""),
            side: VoiceParams::new("Side "),
            output: of("Output", &OUTPUT),
            auto_level: BoolParam::new("Auto Level", false),
            // These take another saturator, and some change the latency. They are settings and
            // nothing to automate.
            kind: EnumParam::new("Type", Kind::default()).non_automatable(),
            channels: EnumParam::new("Channels", Channels::default()).non_automatable(),
            hardness: EnumParam::new("Order", Hardness::default()).non_automatable(),
            rate: EnumParam::new("Oversampling", Rate::default()).non_automatable(),
            window: of("Window", &WINDOW).non_automatable(),
            margin: of("Margin", &MARGIN).non_automatable(),
            split_low: of("Low Split", &SPLIT_LOW).non_automatable(),
            split_high: of("High Split", &SPLIT_HIGH).non_automatable(),
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            macros: std::array::from_fn(|m| MacroParam { value: of(format!("Macro {}", m + 1), &MACRO) }),
        }
    }

    #[must_use]
    pub fn voice(&self, side: bool) -> &VoiceParams {
        if side { &self.side } else { &self.main }
    }

    /// What may change in every block. Allocation-free.
    #[must_use]
    pub fn live(&self) -> Live {
        Live {
            voices: [&self.main, &self.side].map(|v| v.all().map(FloatParam::value)),
            output: self.output.value(),
            auto_level: self.auto_level.value(),
            bypass: self.bypass.value(),
        }
    }

    /// The saturator that is asked for. Allocation-free.
    #[must_use]
    pub fn setup(&self, sample_rate: f32) -> Setup {
        Setup {
            sample_rate,
            kind: self.kind.value(),
            channels: self.channels.value(),
            hardness: self.hardness.value(),
            rate: self.rate.value(),
            window: self.window.value(),
            margin: self.margin.value(),
            splits: [self.split_low.value(), self.split_high.value()],
        }
    }

    /// The latency in frames, with what XMOD adds. For the editor.
    #[must_use]
    pub fn latency(&self) -> u32 {
        self.setup(self.shared.sample_rate()).latency() + self.xmod.wait()
    }

    /// The whole sound as it is now. Neither the macros nor BYPASS are a part of it.
    #[must_use]
    pub fn sound(&self) -> Sound {
        let knob = FloatParam::unmodulated_normalized_value;
        Sound {
            name: self.shared.look().name,
            voices: [&self.main, &self.side].map(|v| v.all().map(knob)),
            output: knob(&self.output),
            auto_level: self.auto_level.value(),
            kind: self.kind.value(),
            channels: self.channels.value(),
            hardness: self.hardness.value(),
            rate: self.rate.value(),
            window: knob(&self.window),
            margin: knob(&self.margin),
            splits: [knob(&self.split_low), knob(&self.split_high)],
        }
    }

    /// Set everything to `sound`.
    pub fn apply(&self, set: &ParamSetter, sound: &Sound) {
        for (voice, values) in [&self.main, &self.side].into_iter().zip(sound.voices) {
            for (p, v) in voice.all().into_iter().zip(values) {
                gesture(set, p, v);
            }
        }
        gesture(set, &self.output, sound.output);
        gesture(set, &self.auto_level, sound.auto_level);
        gesture(set, &self.kind, sound.kind);
        gesture(set, &self.channels, sound.channels);
        gesture(set, &self.hardness, sound.hardness);
        gesture(set, &self.window, sound.window);
        gesture(set, &self.margin, sound.margin);
        gesture(set, &self.rate, sound.rate);
        gesture(set, &self.split_low, sound.splits[0]);
        gesture(set, &self.split_high, sound.splits[1]);
        self.shared.edit(|l| l.name.clone_from(&sound.name));
    }
}

/// Set `param` in one gesture, if it changes.
pub fn gesture<P: Param>(set: &ParamSetter, param: &P, value: P::Plain) {
    if param.unmodulated_plain_value() != value {
        set.begin_set_parameter(param);
        set.set_parameter(param, value);
        set.end_set_parameter(param);
    }
}

/// The knobs as a new instance has them.
#[must_use]
pub fn start() -> Live {
    Live { voices: [VOICE.map(|s| s.start()); 2], output: OUTPUT.start(), ..Live::default() }
}

/// The saturator of a new instance.
#[must_use]
pub fn first_setup(sample_rate: f32) -> Setup {
    Setup {
        sample_rate,
        kind: Kind::default(),
        channels: Channels::default(),
        hardness: Hardness::default(),
        rate: Rate::default(),
        window: WINDOW.start(),
        margin: MARGIN.start(),
        splits: [SPLIT_LOW.start(), SPLIT_HIGH.start()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ids_are_for_ever() {
        let params = PolysatParams::new(Arc::new(Shared::new().0));
        let ids: Vec<String> = params.param_map().into_iter().map(|p| p.0).collect();
        // Projects depend on these. Add to them, but never rename or remove one.
        let want = "drive odd even cutoff sat_gain balance low mid high \
            side_drive side_odd side_even side_cutoff side_sat_gain side_balance \
            side_low side_mid side_high \
            output auto_level type channels order oversampling window margin split_low split_high bypass macro_1 macro_2 macro_3 macro_4";
        assert_eq!(ids, want.split_whitespace().collect::<Vec<_>>());
    }

    #[test]
    fn a_new_instance_is_the_library_with_its_defaults() {
        let params = PolysatParams::new(Arc::new(Shared::new().0));
        assert_eq!(params.live(), start());
        assert_eq!(params.setup(48_000.0), first_setup(48_000.0));
        let (ours, theirs) = (params.setup(48_000.0).config(), polysat::Config::new(48_000.0));
        assert_eq!((ours.order, ours.latency()), (theirs.order, theirs.latency()));
    }
}
