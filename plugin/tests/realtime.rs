//! The audio thread neither allocates nor frees, whatever saturator it is asked for.

use std::sync::Arc;

use nice_assert_no_alloc::assert_no_alloc;
use nice_plug::prelude::Params;
use polysat_plugin::engine::{Channels, Engine, Frame, Hardness, Kind, Processor, Setup};
use polysat_plugin::params::PolysatParams;
use polysat_plugin::presets::FACTORY;
use polysat_plugin::shared::Shared;

const SR: f32 = 48_000.0;

/// The framework installs the watching allocator, which ends the process. Make sure it does,
/// in a process of its own.
#[test]
#[cfg(debug_assertions)]
fn the_watch_is_on() {
    const CHILD: &str = "POLYSAT_ALLOCATE_ON_PURPOSE";
    if std::env::var_os(CHILD).is_some() {
        assert_no_alloc(|| drop(std::hint::black_box(vec![1_u8])));
        return;
    }
    let child = std::process::Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "the_watch_is_on"])
        .env(CHILD, "1")
        .output()
        .expect("runs");
    assert!(!child.status.success());
}

#[test]
fn processing_never_allocates() {
    let (shared, _telemetry) = Shared::new();
    let params = PolysatParams::new(Arc::new(shared));
    let mut processor = Processor::new(Box::new(Engine::new(params.setup(SR), &params.live())));
    let input: Vec<Frame> = (0..6400_u32)
        .map(|i| {
            let v = i.wrapping_mul(2_654_435_769) as f32 / u32::MAX as f32 - 0.5;
            [v, -v * 0.7]
        })
        .collect();
    let mut out = vec![[0.0; 2]; input.len()];
    // Every kind of saturator, with a crossfade to it each time.
    let mut latencies = Vec::new();
    for channels in [Channels::MidSide, Channels::Stereo] {
        for (kind, hardness, window) in [
            (Kind::Polynomial, Hardness::Three, 0.1),
            (Kind::Tanh, Hardness::Three, 0.1),
            (Kind::Polynomial, Hardness::Seven, 0.5),
            (Kind::Bands, Hardness::Three, 0.1),
            (Kind::Polynomial, Hardness::Fifteen, 1.0),
        ] {
            let wanted = Setup { kind, channels, hardness, window, ..params.setup(SR) };
            let live = params.live();
            params.shared.build(wanted, &live);
            assert_no_alloc(|| {
                std::hint::black_box((params.live(), params.setup(SR)));
                for (x, y) in input.chunks(64).zip(out.chunks_mut(64)) {
                    params.shared.exchange(&mut processor, &wanted, &live);
                    processor.process(&live, x, y);
                }
                std::hint::black_box((processor.report(), processor.heard()));
                processor.reset();
            });
            assert!(out.iter().flatten().all(|v| v.is_finite()));
            assert_eq!(processor.latency(), wanted.latency());
            latencies.push(wanted.latency());
        }
    }
    assert!(latencies.windows(2).all(|l| l[0] != l[1]), "{latencies:?}");
}

#[test]
fn a_project_comes_back_as_it_was() {
    let make = || PolysatParams::new(Arc::new(Shared::new().0));
    let a = make();
    a.shared.edit(|l| {
        l.name = FACTORY[3].name.to_owned();
        l.zoom = 1.5;
        l.has_device = false;
        l.is_light = true;
    });
    let stored = a.serialize_fields();
    let b = make();
    b.deserialize_fields(&stored);
    assert_eq!(b.shared.look(), a.shared.look());
    assert_eq!(b.serialize_fields(), stored);
}
