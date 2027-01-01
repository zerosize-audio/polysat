//! Draw every page of the editor to PNG files, with a sound running through the plugin.
//!
//! `cargo run --example snapshot -- <directory> [scale]`

#[path = "support/device.rs"]
mod device;
#[path = "support/headless.rs"]
mod headless;
mod support;

use std::path::{Path, PathBuf};

use device::Draft;
use headless::{Rig, SR};
use polysat_plugin::presets::FACTORY;
use polysat_plugin::ui::{DESIGN, LIGHT, SKIN, View};
use zerosize_ui::Chrome;
use zerosize_xmod::{Address, Panel, Studio};

/// Samples between two frames.
const FRAME: usize = 800;

/// A plucked line with a bass under it, so that every page has something to show.
fn music(seconds: f32) -> Vec<[f32; 2]> {
    let notes = [220.0_f32, 329.63, 440.0, 261.63];
    let (mut phase, mut low) = (0.0_f32, 0.0_f32);
    (0..(seconds * SR) as usize)
        .map(|i| {
            let beat = i as f32 / SR * 3.0;
            phase = (phase + notes[beat as usize % notes.len()] / SR).fract();
            low = (low + 55.0 / SR).fract();
            let pluck = (2.0 * phase - 1.0) * 0.5 * (-3.0 * beat.fract()).exp();
            let bass = (low * std::f32::consts::TAU).sin() * 0.25;
            [pluck + bass, pluck * 0.7 + bass]
        })
        .collect()
}

/// The page that needs company.
const XMOD: usize = 1;

fn connect(rig: &Rig, others: &[Rig]) {
    let panels = [&others[0], rig, &others[1]].map(|r| r.params.xmod.panel().expect("a place"));
    let meet = || (0..3).for_each(|_| panels.iter().for_each(Panel::tick));
    meet();
    let routes = [
        (0, "input.amp", 1, "drive", -0.4),
        (0, "xmod.audio", 1, "input.main", 0.5),
        (2, "macro_1.out", 1, "even", 0.3),
        (1, "work.leveller", 0, "output", 0.3),
        (1, "work.curve", 2, "cutoff", 0.6),
    ];
    for (from, source, to, dest, depth) in routes {
        let port = |i: usize, port: &str| Address { instance: panels[i].id(), port: port.to_owned() };
        panels[1].connect(port(from, source), port(to, dest), depth).expect("a route");
    }
    meet();
}

/// The preset called `name` on the page `tab`.
fn draw(dir: &Path, scale: f32, music: &[[f32; 2]], (name, tab, file): (&str, usize, &str)) {
    let factory = FACTORY.iter().find(|f| f.name == name).expect("a preset");
    let is_light = file.ends_with("light");
    let mut rig = Rig::new();
    rig.params.apply(&rig.gui.param_setter(), &factory.sound());
    rig.params.shared.edit(|l| l.is_light = is_light);
    rig.run(music);
    // Two more for the XMOD page, and routes in both directions.
    let studio = Studio::loopback();
    let others = vec![Rig::new(), Rig::new()];
    rig.join(&studio);
    for other in &others {
        other.join(&studio);
    }
    if tab == XMOD {
        connect(&rig, &others);
    }
    let mut view = View::new(rig.params.clone());
    view.open(tab);
    let size = egui::vec2(DESIGN.0 as f32, DESIGN.1 as f32);
    let mut device = Draft { shot: view.shot(), pose: view.pose(), size, scale, texture: None };
    let mut at = 0;
    let image = support::render(if is_light { LIGHT } else { SKIN }, size, scale, |ui| {
        zerosize_ui::chrome_with(ui, Chrome::Rules, tab, &mut [&mut device]);
        view.draw(ui, &rig.gui);
        // Time passes between frames: the meters need some.
        rig.run(&music[at..at + FRAME]);
        at = (at + FRAME) % (music.len() - FRAME);
    });
    let path = dir.join(format!("{file}.png"));
    image.save(&path);
    println!("{}", path.display());
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap_or_else(|| "target/snapshots".to_owned()));
    let scale: f32 = args.next().map_or(1.0, |s| s.parse().expect("a scale"));
    std::fs::create_dir_all(&dir).expect("the directory");
    let music = music(2.0);
    std::thread::scope(|s| {
        for shot in [
            ("Warm Iron", 0, "sound"),
            ("Hot Tape", 0, "sound-tanh"),
            ("Bass Weight", 0, "sound-bands"),
            ("Wide Grain", 0, "sound-light"),
            ("Wide Grain", 1, "xmod"),
            ("Warm Iron", 2, "setup"),
            ("Vocal Edge", 2, "setup-bands"),
        ] {
            let (dir, music) = (&dir, &music);
            s.spawn(move || draw(dir, scale, music, shot));
        }
    });
}
