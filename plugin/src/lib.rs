//! POLYSAT: the saturator of the `polysat` library as an audio effect.

pub mod engine;
pub mod params;
pub mod presets;
pub mod shared;
pub mod spec;
pub mod ui;
pub mod xmod;

use std::sync::Arc;

use nice_plug::prelude::*;
use triple_buffer::Input;
use zerosize_xmod::{Clock, Format, LateInput, LateValue};

use engine::{Engine, Live, Processor, Setup, Telemetry};
use params::PolysatParams;
use shared::Shared;
use xmod::{CHUNK, Rack, Wiring};

/// Editor updates per second.
const TELEMETRY_HZ: f32 = 90.0;

pub struct Polysat {
    params: Arc<PolysatParams>,
    telemetry: Input<Telemetry>,
    rack: Rack,
    wiring: Wiring,
    late: Late,
    /// The saturator that was asked for last.
    asked: Option<Setup>,
    /// What the host was told.
    latency: u32,
    /// Frames until the next telemetry.
    until_report: usize,
    report_every: usize,
}

/// The host's input on its way to the processor. It waits for those that modulate us, or passes
/// straight through if nobody does.
struct Late {
    /// Frames since the plugin was made.
    now: u64,
    live: LateValue<Live>,
    main: LateInput,
}

/// Work for another thread.
#[derive(Clone, Copy, Debug)]
pub enum Task {
    Build(Setup),
}

impl Default for Polysat {
    fn default() -> Self {
        let (shared, telemetry) = Shared::new();
        Self {
            params: Arc::new(PolysatParams::new(Arc::new(shared))),
            telemetry,
            rack: Rack::default(),
            wiring: Wiring::default(),
            late: Late { now: 0, live: LateValue::new(), main: LateInput::new() },
            asked: None,
            latency: 0,
            until_report: 0,
            report_every: 512,
        }
    }
}

impl Plugin for Polysat {
    const NAME: &'static str = "Polysat";
    const VENDOR: &'static str = "Zerosize Audio";
    const URL: &'static str = "https://github.com/zerosize-audio/polysat";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: Some(new_nonzero_u32(2)),
        main_output_channels: Some(new_nonzero_u32(2)),
        ..AudioIOLayout::const_default()
    }];

    type Editor = nice_plug_egui::EguiEditor<ui::App>;
    type SysExMessage = ();
    type BackgroundTask = Task;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn task_executor(&mut self) -> TaskExecutor<Self> {
        let params = self.params.clone();
        Box::new(move |Task::Build(setup)| params.shared.build(setup, &params.live()))
    }

    fn editor(&mut self, _executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        ui::editor(self.params.clone())
    }

    fn activate(
        &mut self,
        _layout: &AudioIOLayout,
        config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let sr = config.sample_rate;
        self.params.shared.set_sample_rate(sr);
        self.report_every = (sr / TELEMETRY_HZ) as usize;
        let setup = self.params.setup(sr);
        let processor = Processor::new(Box::new(Engine::new(setup, &self.params.live())));
        self.asked = Some(setup);
        let format = Format {
            host_rate: sr.into(),
            engine_rate: sr.into(),
            host_buffer: config.max_buffer_size.max(1) as usize,
            engine_buffer: CHUNK,
        };
        let seat = &self.params.xmod;
        let offline = config.process_mode == ProcessMode::Offline;
        seat.prepare(xmod::studio, format, offline);
        seat.follow(&mut self.wiring);
        if let Some(engine) = &mut self.wiring.engine {
            engine.prepare(format);
            engine.set_offline(offline);
        }
        self.latency = processor.latency() + self.wiring.wait.frames();
        self.rack.processor = Some(processor);
        context.set_latency_samples(self.latency);
        true
    }

    fn reset(&mut self) {
        if let Some(p) = &mut self.rack.processor {
            p.reset();
        }
        self.late.main.clear();
    }

    fn deactivate(&mut self) {
        self.rack.processor = None;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Self { params, rack, wiring, late, .. } = self;
        let Some(processor) = &mut rack.processor else {
            return ProcessStatus::Error("not activated");
        };
        params.xmod.follow(wiring);
        // One value for the whole buffer.
        let wait = wiring.wait.frames();
        rack.live = late.live.next(late.now, params.live(), wait);
        let wanted = params.setup(context.transport().sample_rate);
        if self.asked != Some(wanted) {
            self.asked = Some(wanted);
            context.execute_background(Task::Build(wanted));
        }
        params.shared.exchange(processor, &wanted, &rack.live);

        let frames = buffer.samples();
        let [left, right] = buffer.as_slice() else {
            return ProcessStatus::Error("needs stereo");
        };
        let clock = clock(context.transport(), wait);
        let macros = params.macros.each_ref().map(|m| m.value.value());
        for at in (0..frames).step_by(CHUNK) {
            let end = (at + CHUNK).min(frames);
            for (i, x) in (at..end).zip(&mut rack.main) {
                *x = late.main.next([left[i], right[i]], wait);
            }
            let out = [&mut left[at..end], &mut right[at..end]];
            if let Some(engine) = &mut wiring.engine {
                let passed = if clock.playing { at as f64 } else { 0.0 };
                let clock = Clock { song: clock.song + passed, ..clock };
                engine.render(rack, clock, &[], macros, out);
            } else {
                rack.alone(out);
            }
        }
        late.now += frames as u64;

        let Some(processor) = &mut rack.processor else {
            return ProcessStatus::Error("not activated");
        };
        let latency = processor.latency() + wait;
        if latency != self.latency {
            self.latency = latency;
            context.set_latency_samples(latency);
        }
        if self.until_report <= frames {
            self.telemetry.write(processor.report());
            self.until_report = self.report_every;
        } else {
            self.until_report -= frames;
        }
        // Others can play into us through XMOD while our own input is silent.
        ProcessStatus::KeepAlive
    }
}

/// Where the song is for input that comes `wait` frames late.
fn clock(transport: &Transport, wait: u32) -> Clock {
    let song = transport.pos_samples().filter(|_| transport.playing);
    Clock {
        song: song.map_or(0.0, |s| s as f64 - f64::from(wait)),
        playing: song.is_some(),
        tempo: transport.tempo.unwrap_or(120.0),
    }
}

impl ClapPlugin for Polysat {
    const CLAP_ID: &'static str = "com.zerosize-audio.polysat";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A saturator that does not alias below 20 kHz");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(ui::GUIDE);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] =
        &[ClapFeature::AudioEffect, ClapFeature::Stereo, ClapFeature::Distortion, ClapFeature::Mastering];
}

impl Vst3Plugin for Polysat {
    const VST3_CLASS_ID: [u8; 16] = *b"ZerosizePolysat1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion, Vst3SubCategory::Stereo];
}

nice_export_clap!(Polysat);
nice_export_vst3!(Polysat);

/// The Audio Unit entry point, which wraps the CLAP one.
#[cfg(target_os = "macos")]
mod audio_unit {
    clap_wrapper::export_auv2!();
}
