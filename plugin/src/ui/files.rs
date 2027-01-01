//! Reading and writing files through the system's dialogs, one at a time, without blocking
//! the editor.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use zerosize_dialog::AsyncFileDialog;

use crate::presets::Sound;

/// What a dialog came back with.
pub enum Done {
    /// Cancelled.
    Nothing,
    Say(String),
    /// Read from a file, or written to one under its name.
    Loaded(Sound),
    Saved(String),
}

type Outcome = Result<Done, String>;

pub struct Job(Pin<Box<dyn Future<Output = Outcome> + Send>>);

impl Job {
    fn new(work: impl Future<Output = Outcome> + Send + 'static) -> Self {
        Self(Box::pin(work))
    }

    /// Look whether it is done. Once per frame.
    pub fn poll(&mut self) -> Option<Done> {
        // Every frame asks again, so nothing has to wake it.
        match self.0.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(r) => Some(r.unwrap_or_else(|e| Done::Say(e.to_uppercase()))),
            Poll::Pending => None,
        }
    }
}

/// `path` with `extension`, which some systems' dialogs leave to the program.
fn with(path: PathBuf, extension: &str) -> PathBuf {
    let lower = path.to_string_lossy().to_lowercase();
    if lower.ends_with(&format!(".{extension}")) {
        path
    } else {
        let mut name = path.into_os_string();
        name.push(format!(".{extension}"));
        name.into()
    }
}

pub fn save_preset(mut sound: Sound) -> Job {
    let name = format!("{}.polysat.json", sound.name);
    let pick = AsyncFileDialog::new()
        .set_title("Save the preset")
        .set_file_name(name)
        .add_filter("Polysat preset", &["json"])
        .save_file();
    Job::new(async move {
        let Some(file) = pick.await else {
            return Ok(Done::Nothing);
        };
        let path = with(file.path().to_owned(), "json");
        if let Some(stem) = path.file_name() {
            let stem = stem.to_string_lossy();
            let stem = stem.trim_end_matches(".json").trim_end_matches(".polysat");
            stem.clone_into(&mut sound.name);
        }
        let text = sound.to_json()?;
        std::fs::write(&path, text).map_err(|e| format!("not saved: {e}"))?;
        Ok(Done::Saved(sound.name))
    })
}

pub fn load_preset() -> Job {
    let pick =
        AsyncFileDialog::new().set_title("Load a preset").add_filter("Polysat preset", &["json"]).pick_file();
    Job::new(async move {
        let Some(file) = pick.await else {
            return Ok(Done::Nothing);
        };
        let text = std::fs::read_to_string(file.path()).map_err(|e| format!("not read: {e}"))?;
        Sound::from_json(&text).map(Done::Loaded)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extension_is_added_once() {
        assert_eq!(with("a/b".into(), "json"), PathBuf::from("a/b.json"));
        assert_eq!(with("a/b.JSON".into(), "json"), PathBuf::from("a/b.JSON"));
        assert_eq!(with("v1.2".into(), "json"), PathBuf::from("v1.2.json"));
    }
}
