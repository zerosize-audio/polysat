//! The guide that the editor's ? opens names every knob with its range.

use polysat_plugin::spec::{MARGIN, OUTPUT, SPLIT_HIGH, SPLIT_LOW, VOICE, WINDOW};

const GUIDE: &str = include_str!("../README.md");

#[test]
fn the_guide_has_every_knob() {
    let gaps: Vec<String> = VOICE
        .iter()
        .chain([&OUTPUT, &WINDOW, &MARGIN, &SPLIT_LOW, &SPLIT_HIGH])
        .map(|s| format!("| {} | {} to {} |", s.name, s.map.text(0.0), s.map.text(1.0)))
        .filter(|line| !GUIDE.contains(line))
        .collect();
    assert!(gaps.is_empty(), "README.md lacks:\n{}", gaps.join("\n"));
}
