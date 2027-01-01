//! The size of the window. All windows of this plugin on the computer share it through a small file, and
//! no project holds it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use zerosize_ui::window::{self, ScaleLimits};

use super::DESIGN;

/// How long the host may take to answer a request for a size. What the window does in that time is
/// not the user's doing: a host that has no room for it gives another size.
const ANSWER: Duration = Duration::from_secs(1);
/// How long a window that the user resizes has to rest before its size counts.
const REST: Duration = Duration::from_millis(400);

#[derive(Serialize, Deserialize)]
struct File {
    zoom: f32,
}

/// Where the size is kept, if this user has a folder for data. In a macOS sandbox it is the host's own.
fn place() -> Option<PathBuf> {
    let home = || std::env::home_dir().filter(|h| h.is_absolute());
    let data = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        data.filter(|d| d.is_absolute()).or_else(|| home().map(|h| h.join(".local/share")))
    };
    Some(data.filter(|d| d.is_absolute())?.join("Zerosize Audio").join("Polysat").join("window.json"))
}

fn read(path: &Path) -> Option<f32> {
    let file: File = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    file.zoom.is_finite().then(|| ScaleLimits::DEFAULT.clamp(file.zoom))
}

fn write(path: &Path, zoom: f32) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // Whole or not at all: another window may be reading it.
    let new = path.with_extension(format!("{}.new", std::process::id()));
    std::fs::write(&new, serde_json::to_vec(&File { zoom })?)?;
    std::fs::rename(&new, path).inspect_err(|_| drop(std::fs::remove_file(&new)))
}

/// What a window's size should be, and whether the user changed it.
pub struct Size {
    file: Option<PathBuf>,
    /// 1 is the size of the design.
    zoom: f32,
    /// The window in the last frame: its logical size and the display's scale.
    last: Option<((u32, u32), f64)>,
    /// Until then the window answers a request.
    answer: Option<Instant>,
    /// The user chose the size, and until then the host may give it.
    chosen: Option<Instant>,
    /// When the user last moved the window's edge, until that is saved.
    moved: Option<Instant>,
}

impl Size {
    /// The size that the next window opens at.
    #[must_use]
    pub fn load() -> Self {
        Self::from_file(place())
    }

    fn from_file(file: Option<PathBuf>) -> Self {
        let zoom = file.as_deref().and_then(read).unwrap_or(1.0);
        Self { file, zoom, last: None, answer: None, chosen: None, moved: None }
    }

    #[must_use]
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// In logical points.
    #[must_use]
    pub fn wanted(&self) -> (u32, u32) {
        window::scaled_size(DESIGN, self.zoom)
    }

    /// What the next window of this instance opens at, in logical points. Another may have been resized.
    #[must_use]
    pub fn next(&self) -> (u32, u32) {
        let zoom = self.file.as_deref().and_then(read).unwrap_or(self.zoom);
        window::scaled_size(DESIGN, zoom)
    }

    /// A window opens. Another may have been resized since the last one.
    pub fn open(&mut self, now: Instant) {
        if let Some(zoom) = self.file.as_deref().and_then(read) {
            self.zoom = zoom;
        }
        (self.last, self.chosen, self.moved) = (None, None, None);
        self.asked(now);
    }

    /// The host was asked for another size.
    pub fn asked(&mut self, now: Instant) {
        self.answer = Some(now + ANSWER);
    }

    /// Follow the window, once per frame. The host can resize it by its own edge.
    pub fn follow(&mut self, now: Instant, size: (u32, u32), display: f64) {
        let last = self.last.replace((size, display));
        if let Some((old, old_display)) = last
            && old != size
        {
            // A move to another display changes the logical size too.
            let is_user = old_display == display && self.answer.is_none_or(|until| now >= until);
            self.moved = is_user.then_some(now);
            if is_user {
                self.zoom = ScaleLimits::DEFAULT.clamp(window::current_scale(size, DESIGN));
            }
        }
        if self.chosen.is_some() && size == self.wanted() {
            self.chosen = None;
        } else if self.chosen.is_some_and(|until| now >= until) {
            self.refused(size);
        }
        if self.moved.is_some_and(|at| now >= at + REST) {
            self.save();
        }
    }

    /// The user chose `zoom`, and the host is asked for it.
    pub fn choose(&mut self, now: Instant, zoom: f32) {
        self.zoom = ScaleLimits::DEFAULT.clamp(zoom);
        self.asked(now);
        self.chosen = self.answer;
        self.save();
    }

    /// The host did not give what the user chose: no window may open at a size that none had.
    fn refused(&mut self, size: (u32, u32)) {
        self.chosen = None;
        self.zoom = ScaleLimits::DEFAULT.clamp(window::current_scale(size, DESIGN));
        self.save();
    }

    /// The window closes, perhaps before its edge came to rest.
    pub fn close(&mut self) {
        if self.chosen.is_some()
            && let Some((size, _)) = self.last
            && size != self.wanted()
        {
            self.refused(size);
        }
        if self.moved.is_some() {
            self.save();
        }
    }

    fn save(&mut self) {
        self.moved = None;
        if let Some(file) = &self.file {
            // Without it the size still holds for this instance. There is nothing the user could do here.
            let _ = write(file, self.zoom);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of its own for the test `name`, which does not exist yet.
    fn file(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("polysat-size-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder.join("a folder").join("window.json")
    }

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn every_instance_opens_at_the_size_that_was_chosen_last() {
        let file = file("chosen");
        let now = Instant::now();
        let mut a = Size::from_file(Some(file.clone()));
        let mut b = Size::from_file(Some(file.clone()));
        assert_eq!(a.wanted(), DESIGN);
        a.choose(now, 0.75);
        assert_eq!(Size::from_file(Some(file)).wanted(), (960, 720));
        // One that was there before takes it when its window opens.
        assert_eq!((b.wanted(), b.next()), (DESIGN, (960, 720)));
        b.open(now);
        assert_eq!(b.wanted(), (960, 720));
    }

    #[test]
    fn a_window_resized_by_its_edge_is_saved_when_it_rests_or_closes() {
        let file = file("edge");
        let start = Instant::now();
        let mut a = Size::from_file(Some(file.clone()));
        a.open(start);
        a.follow(start, DESIGN, 1.0);
        a.follow(after(start, 1100), (1000, 750), 1.0);
        a.follow(after(start, 1200), (960, 720), 1.0);
        assert_eq!((a.wanted(), read(&file)), ((960, 720), None));
        a.follow(after(start, 1700), (960, 720), 1.0);
        assert_eq!(read(&file), Some(0.75));
        a.follow(after(start, 1800), (1920, 1440), 1.0);
        a.close();
        assert_eq!(read(&file), Some(1.5));
    }

    #[test]
    fn what_the_user_did_not_do_is_not_saved() {
        let file = file("not");
        let start = Instant::now();
        let mut a = Size::from_file(Some(file.clone()));
        a.choose(start, 2.0);
        a.open(start);
        // The host has no room for that.
        a.follow(start, DESIGN, 1.0);
        a.follow(after(start, 300), (1600, 1200), 1.0);
        a.follow(after(start, 3000), (1600, 1200), 1.0);
        // Another display.
        a.follow(after(start, 3100), (800, 600), 2.0);
        a.follow(after(start, 5000), (800, 600), 2.0);
        a.close();
        assert_eq!((a.zoom(), read(&file)), (2.0, Some(2.0)));
    }

    #[test]
    fn a_size_that_the_host_refused_is_not_kept() {
        let file = file("refused");
        let start = Instant::now();
        let mut a = Size::from_file(Some(file.clone()));
        a.open(start);
        a.follow(start, DESIGN, 1.0);
        a.choose(after(start, 2000), 1.5);
        a.follow(after(start, 2100), DESIGN, 1.0);
        assert_eq!(a.zoom(), 1.5, "the host may still answer");
        a.follow(after(start, 3100), DESIGN, 1.0);
        assert_eq!((a.zoom(), read(&file)), (1.0, Some(1.0)));
        // The window closes before that.
        a.choose(after(start, 4000), 1.5);
        a.close();
        assert_eq!((a.zoom(), read(&file)), (1.0, Some(1.0)));
        // This one the host gives.
        a.choose(after(start, 5000), 1.5);
        a.follow(after(start, 5100), (1920, 1440), 1.0);
        a.follow(after(start, 7000), (1920, 1440), 1.0);
        a.close();
        assert_eq!((a.zoom(), read(&file)), (1.5, Some(1.5)));
    }

    #[test]
    fn a_damaged_file_does_no_harm() {
        let file = file("damaged");
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        for (text, zoom) in [("", 1.0), ("{}", 1.0), ("{\"zoom\":null}", 1.0), ("{\"zoom\":99}", 2.5)] {
            std::fs::write(&file, text).expect("written");
            assert_eq!(Size::from_file(Some(file.clone())).zoom(), zoom, "{text}");
        }
        assert_eq!(Size::from_file(None).zoom(), 1.0);
    }
}
