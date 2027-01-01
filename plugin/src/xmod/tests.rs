//! What the SDK asks of every plugin, with settings that together use every port.

use zerosize_xmod::conformance::{Conformance, id_list};

use super::*;
use crate::engine::{Channels, Engine, Kind, Setup};
use crate::params::{first_setup, start};
use crate::spec::{BALANCE, CUTOFF, DRIVE, EVEN, ODD, VOICE};

const SR: f32 = 48_000.0;
const FRAMES: usize = 12_000;
/// Tests that the conformance check is split into.
const PARTS: usize = 4;

/// The side plays only in mid/side. All knobs stand where a move both ways can be heard.
fn rack(kind: Kind) -> Rack {
    let mut live = start();
    for voice in &mut live.voices {
        voice[DRIVE] = VOICE[DRIVE].map.norm(18.0);
        voice[ODD] = 0.6;
        voice[EVEN] = 0.7;
        voice[CUTOFF] = 0.4;
        voice[BALANCE] = 0.6;
    }
    let setup = Setup { kind, channels: Channels::MidSide, ..first_setup(SR) };
    Rack {
        processor: Some(Processor::new(Box::new(Engine::new(setup, &live)))),
        live,
        guard: 0,
        // Every block hears the same, so it is a tone with overtones.
        main: std::array::from_fn(|i| {
            let saw = i as f32 / CHUNK as f32 - 0.5;
            [saw * 0.6, saw * saw - 0.1]
        }),
    }
}

fn conforms(part: usize) {
    Conformance::new(|| rack(Kind::Polynomial), |_, _, _| {})
        .also(|| rack(Kind::Tanh))
        .also(|| rack(Kind::Bands))
        .length(FRAMES, CHUNK)
        .ids(include_str!("ids.txt"))
        .share(part, PARTS)
        .check()
        .unwrap_or_else(|problems| panic!("\n{problems}\nThe ids now:\n{}", id_list::<Rack>()));
}

#[test]
fn conforms_1() {
    conforms(0);
}

#[test]
fn conforms_2() {
    conforms(1);
}

#[test]
fn conforms_3() {
    conforms(2);
}

#[test]
fn conforms_4() {
    conforms(3);
}
