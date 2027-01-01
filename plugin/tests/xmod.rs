//! Two instances that modulate each other, loaded and saved the way a CLAP host does it.

#[path = "../examples/support/clap.rs"]
mod clap;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use clap::Instance;
use polysat_plugin::xmod::{Rack, use_studio};
use zerosize_xmod::{Address, InstanceId, Panel, RouteState, RouteStatus, Studio, SynthInfo};

const FX: &std::ffi::CStr = c"com.zerosize-audio.polysat";
const SR: f64 = 48_000.0;
const N: usize = 256;
/// What anything here may take that waits for the plugins' background threads.
const PATIENCE: Duration = Duration::from_secs(20);

/// A studio that only this process knows. Each instance opens it anew, as if it ran in another
/// process.
fn studio() -> Studio {
    zerosize_xmod_link::studio_in(&folder())
}

fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("polysat-xmod-{}", std::process::id()))
}

/// Everybody in the studio but the one who looks, oldest first.
fn others(eye: &Panel) -> Vec<InstanceId> {
    let all = eye.instances();
    let ids = all.iter().map(|card| card.id);
    ids.filter(|id| *id != eye.id()).collect()
}

/// Try until it works out.
fn wait_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let begin = Instant::now();
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(begin.elapsed() < PATIENCE, "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// One block of a saw at `level`. Returns the peak of what comes out.
fn block(p: &Instance, level: f32) -> f32 {
    let saw: Vec<f32> = (0..N).map(|i| (i as f32 / N as f32 - 0.5) * level).collect();
    let mut main = [saw.clone(), saw];
    p.process(&mut main);
    main.iter().flatten().fold(0.0, |m, v| m.max(v.abs()))
}

#[test]
fn two_instances_modulate_each_other() {
    use_studio(studio);
    let info = SynthInfo { name: "EYE", version: "1" };
    let (engine, eye) = studio().join::<Rack>(&info, None);
    assert_eq!(eye.problem(), None);

    let a = Instance::new(FX, SR);
    let id_a = wait_for("A is there", || others(&eye).first().copied());
    let b = Instance::new(FX, SR);
    let id_b = wait_for("B is there", || others(&eye).into_iter().find(|id| *id != id_a));
    let play = |a: &Instance, b: &Instance| [block(a, 0.8), block(b, 0.0)];

    // Without a route nobody waits, and B has nothing to play.
    let unrouted = [a.latency(), b.latency()];
    for _ in 0..50 {
        assert_eq!(play(&a, &b)[1], 0.0);
    }
    assert_eq!([a.latency(), b.latency()], unrouted);

    // What A plays goes into B.
    let port = |instance, port: &str| Address { instance, port: port.to_owned() };
    let there = eye.connect(port(id_a, "xmod.audio"), port(id_b, "input.main"), 1.0).expect("a route");
    wait_for("B plays what A does", || (play(&a, &b)[1] > 0.05).then_some(()));
    assert!(b.latency() > unrouted[1], "B waits for A, and says so");
    assert_eq!(a.latency(), unrouted[0], "A waits for nobody");

    // And B moves A: a loop now, in which nobody can be the last one, and nothing runs away.
    let back = eye.connect(port(id_b, "work.curve"), port(id_a, "drive"), 1.0).expect("a route back");
    wait_for("both routes carry something", || {
        play(&a, &b);
        let live = |s: &RouteStatus| s.state == RouteState::Live && s.level > 0.0;
        let status = eye.status();
        (status.len() == 2 && status.iter().all(live)).then_some(())
    });
    for _ in 0..200 {
        assert!(play(&a, &b).iter().all(|v| v.is_finite() && *v < 16.0));
    }

    // The project brings the routes back.
    let saved = [a.save(), b.save()];
    drop((a, b));
    wait_for("both are gone", || others(&eye).is_empty().then_some(()));
    let [a, b] = [Instance::new(FX, SR), Instance::new(FX, SR)];
    a.load(&saved[0]);
    b.load(&saved[1]);
    wait_for("the routes are back", || (eye.routes().len() == 2).then_some(()));
    assert!(others(&eye).contains(&id_a) && others(&eye).contains(&id_b));
    wait_for("B plays again", || (play(&a, &b)[1] > 0.05).then_some(()));
    eye.remove(back);
    wait_for("B waits again", || {
        play(&a, &b);
        (a.latency() == unrouted[0] && b.latency() > unrouted[1]).then_some(())
    });

    // Without the routes, all is as before.
    eye.remove(there);
    wait_for("nobody waits", || {
        play(&a, &b);
        ([a.latency(), b.latency()] == unrouted).then_some(())
    });
    wait_for("B is silent", || (play(&a, &b)[1] < 1e-4).then_some(()));

    drop((a, b, eye, engine));
    // Gone is gone; what is left would only take up room.
    std::fs::remove_dir_all(folder()).ok();
}
