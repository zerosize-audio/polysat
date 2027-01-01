//! What the editor, the host and the audio thread share. The audio thread never waits for a lock.

use std::sync::atomic::{AtomicU32, Ordering};

use nice_plug::params::persist::PersistentField;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use triple_buffer::{Input, Output, triple_buffer};

use crate::engine::{Engine, Live, Processor, Setup, Telemetry};
use crate::presets::FIRST;

/// What a project remembers of the editor. Nothing of it can be heard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Of the preset that was loaded or saved last.
    pub name: String,
    pub zoom: f32,
    pub has_device: bool,
    pub is_light: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self { name: FIRST.to_owned(), zoom: 1.0, has_device: true, is_light: false }
    }
}

impl Look {
    fn sanitized(mut self) -> Self {
        self.zoom = if self.zoom.is_finite() { self.zoom.clamp(0.6, 2.5) } else { 1.0 };
        self.name = tidy(&self.name);
        self
    }
}

/// A name of one line that fits in the header.
#[must_use]
pub fn tidy(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(64).collect()
}

/// Saturators on their way to the audio thread and back.
#[derive(Default)]
struct Mail {
    ready: Option<Box<Engine>>,
    /// What the audio thread is done with. The next build frees it.
    spent: Option<Box<Engine>>,
}

pub struct Shared {
    look: RwLock<Look>,
    inbox: Mutex<Output<Telemetry>>,
    mail: Mutex<Mail>,
    /// The running sample rate.
    rate: AtomicU32,
}

impl Shared {
    /// With the audio thread's end of the measurements, of which there is one.
    #[must_use]
    pub fn new() -> (Self, Input<Telemetry>) {
        let (telemetry, inbox) = triple_buffer(&Telemetry::default());
        let shared = Self {
            look: RwLock::default(),
            inbox: Mutex::new(inbox),
            mail: Mutex::default(),
            rate: AtomicU32::new(48_000),
        };
        (shared, telemetry)
    }

    #[must_use]
    pub fn look(&self) -> Look {
        self.look.read().clone()
    }

    pub fn edit(&self, f: impl FnOnce(&mut Look)) {
        f(&mut self.look.write());
    }

    /// The newest measurements.
    #[must_use]
    pub fn telemetry(&self) -> Telemetry {
        *self.inbox.lock().read()
    }

    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        self.rate.load(Ordering::Relaxed) as f32
    }

    pub fn set_sample_rate(&self, rate: f32) {
        self.rate.store(rate as u32, Ordering::Relaxed);
    }

    /// Make a saturator for the audio thread to fetch. Allocates and frees.
    pub fn build(&self, setup: Setup, live: &Live) {
        let engine = Box::new(Engine::new(setup, live));
        let mut mail = self.mail.lock();
        let old = (mail.ready.replace(engine), mail.spent.take());
        drop(mail);
        // Freed here, while the audio thread can have the lock.
        drop(old);
    }

    /// Hand `processor` the saturator for `wanted` if it is made, and take the one that it is done
    /// with (audio thread). Never waits, allocates or frees.
    pub fn exchange(&self, processor: &mut Processor, wanted: &Setup, live: &Live) {
        let Some(mut mail) = self.mail.try_lock() else {
            return;
        };
        if mail.spent.is_none() {
            mail.spent = processor.take_spent();
        }
        if processor.is_settled()
            && let Some(engine) = mail.ready.take_if(|e| e.setup() == wanted)
        {
            processor.change(engine, live);
        }
    }
}

impl PersistentField<'_, Look> for std::sync::Arc<Shared> {
    fn set(&self, look: Look) {
        self.edit(|l| *l = look.sanitized());
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Look) -> R,
    {
        f(&self.look())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{first_setup, start};

    #[test]
    fn a_saturator_goes_to_the_audio_thread_and_the_old_one_comes_back() {
        let (shared, _) = Shared::new();
        let (setup, live) = (first_setup(48_000.0), start());
        let mut p = Processor::new(Box::new(Engine::new(setup, &live)));
        let next = Setup { margin: 0.5, ..setup };
        shared.build(next, &live);
        // It is not what is wanted any more.
        shared.exchange(&mut p, &setup, &live);
        assert!(p.is_settled());
        shared.exchange(&mut p, &next, &live);
        assert!(!p.is_settled());
        let mut out = [[0.0; 2]; 64];
        for _ in 0..100 {
            p.process(&live, &[[0.1; 2]; 64], &mut out);
        }
        shared.exchange(&mut p, &next, &live);
        assert!(p.is_settled());
        assert_eq!(shared.mail.lock().spent.as_ref().map(|e| *e.setup()), Some(setup));
    }

    #[test]
    fn a_look_is_brought_into_range() {
        let look = Look { zoom: f32::NAN, name: "a\nb".repeat(90), ..Look::default() }.sanitized();
        assert_eq!((look.zoom, look.name.len()), (1.0, 64));
        assert!(!look.name.contains('\n'));
    }
}
