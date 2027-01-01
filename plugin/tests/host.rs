//! The plugin, loaded the way a CLAP host loads it.

#[path = "../examples/support/clap.rs"]
mod clap;

use clap::{Instance, ids};
use clap_sys::ext::gui::{CLAP_EXT_GUI, clap_plugin_gui};
use clap_sys::ext::params::{CLAP_EXT_PARAMS, clap_plugin_params};

const ID: &std::ffi::CStr = c"com.zerosize-audio.polysat";

/// A saw at half of full scale, in blocks of uneven sizes. Returns the peak.
fn play(p: &Instance, blocks: usize) -> f32 {
    let (mut phase, mut peak) = (0.0_f32, 0.0_f32);
    for n in [512, 1, 37, 256, 480].into_iter().cycle().take(blocks) {
        let saw: Vec<f32> = (0..n)
            .map(|_| {
                phase = (phase + 220.0 / 48_000.0).fract();
                phase - 0.5
            })
            .collect();
        let mut main = [saw.clone(), saw];
        p.process(&mut main);
        for v in main.iter().flatten() {
            assert!(v.is_finite());
            peak = peak.max(v.abs());
        }
    }
    peak
}

#[test]
fn it_plays_and_has_an_editor() {
    clap::alone();
    assert_eq!(ids(), [ID]);
    let p = Instance::new(ID, 48_000.0);
    let peak = play(&p, 200);
    assert!((0.1..1.5).contains(&peak), "{peak}");
    assert!(p.extension::<clap_plugin_gui>(CLAP_EXT_GUI).is_some());
}

#[test]
fn a_click_comes_out_as_late_as_it_says() {
    clap::alone();
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let p = Instance::new(ID, rate);
        play(&p, 20);
        // Until the leveller has let go.
        for _ in 0..100 {
            p.process(&mut [vec![0.0; 512], vec![0.0; 512]]);
        }
        let mut heard = Vec::new();
        for block in 0..4 {
            let mut x = [vec![0.0; 512], vec![0.0; 512]];
            if block == 0 {
                x[0][0] = 0.01;
                x[1][0] = 0.01;
            }
            p.process(&mut x);
            heard.extend_from_slice(&x[0]);
        }
        let loudest = (0..heard.len()).max_by(|a, b| heard[*a].abs().total_cmp(&heard[*b].abs()));
        assert_eq!(loudest, Some(p.latency() as usize), "at {rate} Hz");
    }
}

#[test]
fn state_survives_and_carries_over() {
    clap::alone();
    let a = Instance::new(ID, 44_100.0);
    play(&a, 10);
    let state = a.save();
    assert_ne!(state, Vec::<u8>::new());
    let b = Instance::new(ID, 96_000.0);
    b.load(&state);
    play(&b, 10);
    assert_eq!(b.save(), state);
}

#[test]
fn the_parameters_are_fixed() {
    clap::alone();
    let p = Instance::new(ID, 48_000.0);
    let params: &clap_plugin_params = p.extension(CLAP_EXT_PARAMS).expect("params");
    // SAFETY: the extension belongs to the living plugin.
    assert_eq!(unsafe { params.count.expect("count")(p.0) }, 33);
}
