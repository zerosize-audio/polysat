//! Whether the window has the size that the project remembers, and what the user made of it.

use std::time::{Duration, Instant};

use zerosize_ui::window::{self, ScaleLimits};

use super::DESIGN;

/// How long the host may take to answer a request for a size. What the window does in that time is
/// not the user's doing: a host that has no room for it gives another size.
const ANSWER: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Size {
    /// The window in the last frame: its logical size and the display's scale.
    last: Option<((u32, u32), f64)>,
    /// Until then the window answers a request.
    answer: Option<Instant>,
    /// What the user chose, until the window has that size or the host gave another.
    chosen: Option<f32>,
}

impl Size {
    /// A window opens, and may ask for the size of the project.
    pub fn open(&mut self, now: Instant) {
        *self = Self { answer: Some(now + ANSWER), ..Self::default() };
    }

    /// The host was asked for another size.
    pub fn asked(&mut self, now: Instant) {
        self.answer = Some(now + ANSWER);
    }

    /// The user chose `zoom`, and the host was asked for it.
    pub fn choose(&mut self, now: Instant, zoom: f32) {
        self.chosen = Some(zoom);
        self.asked(now);
    }

    /// Follow the window, once per frame. The zoom that the project has to remember instead, if the
    /// user moved the window's own edge or the host did not give the size that the user chose.
    pub fn follow(&mut self, now: Instant, size: (u32, u32), display: f64) -> Option<f32> {
        let last = self.last.replace((size, display));
        self.chosen.take_if(|zoom| window::scaled_size(DESIGN, *zoom) == size);
        if self.answer.is_some_and(|until| now < until) {
            return None;
        }
        // A move to another display changes the logical size too.
        let moved = last.is_some_and(|(old, on)| old != size && on == display);
        let refused = self.chosen.take().is_some();
        (moved || refused).then(|| zoom_of(size))
    }

    /// The window closes. The zoom to remember, if the host has not given the chosen one.
    pub fn close(&mut self) -> Option<f32> {
        self.chosen.take()?;
        self.last.map(|(size, _)| zoom_of(size))
    }
}

fn zoom_of(size: (u32, u32)) -> f32 {
    ScaleLimits::DEFAULT.clamp(window::current_scale(size, DESIGN))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_size_that_the_host_refused_is_not_remembered() {
        let start = Instant::now();
        let mut s = Size::default();
        s.open(start);
        assert_eq!(s.follow(start, DESIGN, 1.0), None);
        s.choose(after(start, 2000), 1.5);
        assert_eq!(s.follow(after(start, 2100), DESIGN, 1.0), None, "the host may still answer");
        assert_eq!(s.follow(after(start, 3100), DESIGN, 1.0), Some(1.0));
        assert_eq!(s.follow(after(start, 3200), DESIGN, 1.0), None, "once");
        s.choose(after(start, 4000), 1.5);
        assert_eq!((s.close(), s.close()), (Some(1.0), None));
    }

    #[test]
    fn a_size_that_the_host_gave_stays_as_chosen() {
        let start = Instant::now();
        let mut s = Size::default();
        s.open(start);
        s.follow(start, DESIGN, 1.0);
        s.choose(after(start, 2000), 1.5);
        assert_eq!(s.follow(after(start, 2100), (1920, 1440), 1.0), None);
        assert_eq!(s.follow(after(start, 4000), (1920, 1440), 1.0), None);
        assert_eq!(s.close(), None);
    }

    #[test]
    fn the_windows_own_edge_counts_and_what_the_user_did_not_do_does_not() {
        let start = Instant::now();
        let mut s = Size::default();
        s.open(start);
        s.follow(start, DESIGN, 1.0);
        // The host has no room for the size of the project.
        assert_eq!(s.follow(after(start, 300), (1600, 1200), 1.0), None);
        assert_eq!(s.follow(after(start, 3000), (960, 720), 1.0), Some(0.75));
        // Another display.
        assert_eq!(s.follow(after(start, 3100), (1920, 1440), 2.0), None);
    }
}
