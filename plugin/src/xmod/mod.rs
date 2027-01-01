//! XMOD: modulation between all Zerosize instruments and effects that run on this computer.
//!
//! [`Rack`] is the processor as the others see it: what they hear of it and what they move.
//! [`Seat`] is Polysat's place in the studio. It is saved with the project and has the page.
//!
//! Nothing here writes to a parameter: what others add to a knob is added for one block.

mod ports;
mod seat;

use zerosize_xmod::{DestInfo, ModBlock, Modulate, Ports as _, Share, SourceInfo};

use crate::engine::{Frame, Live, Offsets, Processor};

pub use ports::{Dest, Source};
pub use seat::{Seat, Wiring, studio, use_studio};

/// Frames given to the processor at a time. The knobs move once in each.
pub const CHUNK: usize = 64;

/// The loudest output while others move the knobs: 24 dB over full scale. In a feedback loop the gains
/// of the curve and of the output would otherwise add up to 48 dB.
const LOUDEST: f32 = 16.0;
/// Frames for which that stays so after the last route went, as the knobs take a moment to come back.
const GUARD: usize = 1 << 14;

/// The processor with all that it needs for a block.
pub struct Rack {
    /// None while the host has not started the plugin.
    pub processor: Option<Processor>,
    pub live: Live,
    /// The input. A block takes as many frames as it is long.
    pub main: [Frame; CHUNK],
    /// What is left of [`GUARD`].
    pub guard: usize,
}

impl Default for Rack {
    fn default() -> Self {
        Self { processor: None, live: Live::default(), main: [[0.0; 2]; CHUNK], guard: 0 }
    }
}

impl Rack {
    /// Render a block of at most [`CHUNK`] frames, with `live` for the knobs.
    fn play(&mut self, [left, right]: [&mut [f32]; 2], live: &Live) {
        let n = left.len();
        let mut out = [[0.0; 2]; CHUNK];
        if let Some(processor) = &mut self.processor {
            processor.process(live, &self.main[..n], &mut out[..n]);
        }
        for ((l, r), out) in left.iter_mut().zip(right).zip(&out) {
            [*l, *r] = *out;
        }
    }

    /// Render a block on our own.
    pub fn alone(&mut self, out: [&mut [f32]; 2]) {
        let live = self.live;
        self.play(out, &live);
    }
}

impl Modulate for Rack {
    type Source = Source;
    type Dest = Dest;

    fn source(source: Source) -> Share<SourceInfo> {
        ports::source(source)
    }

    fn dest(dest: Dest) -> Share<DestInfo> {
        ports::dest(dest)
    }

    fn inventory(&self) -> Vec<String> {
        ports::inventory()
    }

    fn render(&mut self, block: &mut ModBlock<'_, Self>, out: [&mut [f32]; 2]) {
        let frames = out[0].len();
        if frames == 0 {
            return;
        }
        let mut live = self.live;
        let is_moved = !live.bypass && Dest::ALL.iter().any(|dest| block.audio(*dest, None).is_some());
        // BYPASS lets nobody in.
        if !live.bypass {
            let mut offsets = Offsets::default();
            ports::plug(&mut offsets, |dest| block.audio(dest, None).map_or(0.0, |v| v[0]));
            live = live.moved(&offsets);
            if let Some(extra) = block.audio(Dest::Input, None) {
                for (x, extra) in self.main.iter_mut().zip(extra) {
                    *x = x.map(|x| x + extra);
                }
            }
        }
        let [left, right] = out;
        self.play([&mut *left, &mut *right], &live);
        self.guard = if is_moved { GUARD } else { self.guard.saturating_sub(frames) };
        if self.guard > 0 {
            left.iter_mut().chain(right).for_each(|x| *x = x.clamp(-LOUDEST, LOUDEST));
        }
        let heard = self.processor.as_ref().map(Processor::heard).unwrap_or_default();
        for source in [Source::Amp, Source::Leveller, Source::Curve] {
            if block.wanted(source) {
                block.hold(source, None, ports::signal(source, &heard));
            }
        }
    }
}

#[cfg(test)]
mod tests;
