//! Everything that Polysat shares, and why it does not share the rest.
//!
//! Projects store the ids, so they never change. `ids.txt` lists them. Those of host parameters
//! are the host's.

use std::sync::Arc;

use nice_plug::prelude::Params;
use zerosize_xmod::{DestInfo, Fold, PortId, Rate, Scope, Share, SourceInfo, Unit, ports};

use crate::engine::{Heard, Offsets};
use crate::params::PolysatParams;
use crate::shared::Shared;
use crate::spec::{BALANCE, CUTOFF, DRIVE, EVEN, HIGH, LOW, MID, ODD, SAT_GAIN, VOICE};

ports! {
    /// What the others hear, beside what the SDK makes of the output and the macros.
    pub enum Source { Amp, Leveller, Curve }
}

pub(super) fn source(source: Source) -> Share<SourceInfo> {
    let (id, group, name) = match source {
        Source::Amp => ("input.amp", "INPUT", "AMP"),
        Source::Leveller => ("work.leveller", "WORK", "LEVELLER"),
        Source::Curve => ("work.curve", "WORK", "CURVE"),
    };
    Share::Shared(SourceInfo {
        id: PortId(id),
        group,
        name,
        rate: Rate::Control,
        scope: Scope::Global,
        fold: Fold::Sum,
        glide_ms: 0.0,
        bipolar: false,
    })
}

pub(super) fn signal(source: Source, heard: &Heard) -> f32 {
    match source {
        Source::Amp => heard.amp,
        Source::Leveller => heard.levelling,
        Source::Curve => heard.used,
    }
}

/// What a destination is.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// A voice and its knob.
    Knob(usize, usize),
    Output,
    Audio,
    /// Not shared, and why.
    Kept(&'static str),
}

const SWITCH: &str = "a switch, with nothing in between";
const REBUILD: &str = "it takes another saturator, so the host would hear the latency change";
const GIVEN: &str = "it moves nothing here, and is a source for the others already";

/// One line for each destination: its name here, its id for ever, and what it is.
macro_rules! dests {
    ($($port:ident $id:literal => $place:expr,)*) => {
        ports! {
            /// What the others can move, then what they cannot.
            pub enum Dest { $($port),* }
        }

        impl Dest {
            const fn id(self) -> PortId {
                match self { $(Self::$port => PortId($id),)* }
            }

            const fn place(self) -> Place {
                match self { $(Self::$port => $place,)* }
            }
        }
    };
}

dests! {
    Input "input.main" => Place::Audio,
    Drive "drive" => Place::Knob(0, DRIVE),
    Odd "odd" => Place::Knob(0, ODD),
    Even "even" => Place::Knob(0, EVEN),
    Cutoff "cutoff" => Place::Knob(0, CUTOFF),
    SatGain "sat_gain" => Place::Knob(0, SAT_GAIN),
    Balance "balance" => Place::Knob(0, BALANCE),
    Low "low" => Place::Knob(0, LOW),
    Mid "mid" => Place::Knob(0, MID),
    High "high" => Place::Knob(0, HIGH),
    Output "output" => Place::Output,
    SideDrive "side_drive" => Place::Knob(1, DRIVE),
    SideOdd "side_odd" => Place::Knob(1, ODD),
    SideEven "side_even" => Place::Knob(1, EVEN),
    SideCutoff "side_cutoff" => Place::Knob(1, CUTOFF),
    SideSatGain "side_sat_gain" => Place::Knob(1, SAT_GAIN),
    SideBalance "side_balance" => Place::Knob(1, BALANCE),
    SideLow "side_low" => Place::Knob(1, LOW),
    SideMid "side_mid" => Place::Knob(1, MID),
    SideHigh "side_high" => Place::Knob(1, HIGH),

    // What is not shared.
    AutoLevel "auto_level" => Place::Kept(SWITCH),
    Bypass "bypass" => Place::Kept(SWITCH),
    Type "type" => Place::Kept(REBUILD),
    Channels "channels" => Place::Kept(REBUILD),
    Order "order" => Place::Kept(REBUILD),
    Oversampling "oversampling" => Place::Kept(REBUILD),
    SplitLow "split_low" => Place::Kept(REBUILD),
    SplitHigh "split_high" => Place::Kept(REBUILD),
    Window "window" => Place::Kept(REBUILD),
    Margin "margin" => Place::Kept(REBUILD),
    Macro1 "macro_1" => Place::Kept(GIVEN),
    Macro2 "macro_2" => Place::Kept(GIVEN),
    Macro3 "macro_3" => Place::Kept(GIVEN),
    Macro4 "macro_4" => Place::Kept(GIVEN),
}

pub(super) fn dest(dest: Dest) -> Share<DestInfo> {
    let info = |group, name, rate, unit| {
        let scope = Scope::Global;
        Share::Shared(DestInfo { id: dest.id(), group, name, rate, scope, unit, max_depth: 1.0 })
    };
    // Of a knob's way, whatever its unit.
    let knob = |group, name| info(group, name, Rate::Control, Unit::Normalized);
    match dest.place() {
        Place::Kept(why) => Share::NotShared { id: dest.id(), why },
        Place::Audio => info("INPUT", "MAIN", Rate::Audio, Unit::Sample),
        Place::Output => knob("OUTPUT", "GAIN"),
        Place::Knob(voice, k) => knob(["MAIN", "SIDE"][voice], VOICE[k].name),
    }
}

/// Puts what `arrives` at each knob where the processor takes it.
pub(super) fn plug(to: &mut Offsets, arrives: impl Fn(Dest) -> f32) {
    use zerosize_xmod::Ports as _;
    for dest in Dest::ALL {
        match dest.place() {
            Place::Knob(voice, k) => to.voices[voice][k] = arrives(*dest),
            Place::Output => to.output = arrives(*dest),
            Place::Audio | Place::Kept(_) => {}
        }
    }
}

/// Every setting there is, by the names that the host gives them.
pub(super) fn inventory() -> Vec<String> {
    let params = PolysatParams::new(Arc::new(Shared::new().0));
    params.param_map().into_iter().map(|(id, _, _)| id).collect()
}
