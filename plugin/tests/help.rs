//! The user guide and the README name every knob with its range, and the guide every preset.

use nice_plug::prelude::Enum;
use polysat_plugin::engine::{Hardness, Kind, Rate};
use polysat_plugin::presets::FACTORY;
use polysat_plugin::spec::{MARGIN, OUTPUT, SPLIT_HIGH, SPLIT_LOW, Spec, VOICE, WINDOW};
use polysat_plugin::ui::{GUIDE, SKIN, TABS, guide};

const README: &str = include_str!("../README.md");
const PAGE: &str = include_str!("../../docs/index.html");
const STYLE: &str = include_str!("../../docs/help/help.css");

fn knobs() -> impl Iterator<Item = &'static Spec> {
    VOICE.iter().chain([&OUTPUT, &WINDOW, &MARGIN, &SPLIT_LOW, &SPLIT_HIGH])
}

fn range(spec: &Spec) -> String {
    format!("{} to {}", spec.map.text(0.0), spec.map.text(1.0))
}

fn check(name: &str, text: &str, lines: impl Iterator<Item = String>) {
    let gaps: Vec<String> = lines.filter(|line| !text.contains(line)).collect();
    assert!(gaps.is_empty(), "{name} lacks:\n{}", gaps.join("\n"));
}

#[test]
fn the_readme_has_every_knob() {
    check("README.md", README, knobs().map(|s| format!("| {} | {} |", s.name, range(s))));
}

#[test]
fn the_guide_has_every_knob_and_choice() {
    let row = |name: &str, what: &str| format!("<tr><th>{name}</th><td>{what}</td>");
    let choices = [row("ORDER", &Hardness::variants().join(", ")), row("RATE", &Rate::variants().join(", "))];
    check("docs/index.html", PAGE, knobs().map(|s| row(s.name, &range(s))).chain(choices));
}

#[test]
fn the_guide_has_every_preset() {
    let line = |name: &str, about: &str| format!("<dt>{name}</dt><dd>{about}</dd>");
    check("docs/index.html", PAGE, FACTORY.iter().map(|f| line(f.name, f.about)));
    assert_eq!(PAGE.matches("<dt>").count(), FACTORY.len());
}

#[test]
fn every_help_button_leads_to_a_part_of_the_guide() {
    for tab in 0..TABS.len() {
        for kind in (0..Kind::variants().len()).map(Kind::from_index) {
            let url = guide(tab, kind);
            let id = url.strip_prefix(GUIDE).and_then(|rest| rest.strip_prefix('#'));
            let id = id.expect("an anchor in the guide");
            assert!(PAGE.contains(&format!("id=\"{id}\"")), "{url}");
        }
    }
}

#[test]
fn the_guide_wears_the_colours_of_the_editor() {
    for (name, color) in
        [("ground", SKIN.ground), ("card", SKIN.well()), ("ink", SKIN.ink), ("accent", SKIN.accent)]
    {
        let line = format!("--{name}: #{:02x}{:02x}{:02x};", color.r(), color.g(), color.b());
        assert!(STYLE.contains(&line), "help.css lacks {line}");
    }
}
