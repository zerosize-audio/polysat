//! The plugin without a host: parameters that change when they are set, and an audio thread
//! that runs when it is told to.

use std::sync::Arc;

use nice_plug::context::PluginApi;
use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::prelude::{ParamPtr, PluginState};
use polysat_plugin::engine::{Engine, Processor, Telemetry};
use polysat_plugin::params::PolysatParams;
use polysat_plugin::shared::Shared;
use triple_buffer::Input;

pub const SR: f32 = 48_000.0;

/// A host that accepts every change.
struct Host;

impl GuiContextInner for Host {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }

    unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {}

    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        // SAFETY: the parameter belongs to the `PolysatParams` that the caller holds.
        unsafe { param._internal_set_normalized_value(normalized) };
    }

    unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {}

    fn get_state(&self) -> PluginState {
        unimplemented!("the editor keeps its own presets")
    }

    fn set_state(&self, _state: PluginState) {
        unimplemented!("the editor keeps its own presets")
    }

    fn request_restart(&self) {}
}

pub struct Rig {
    pub params: Arc<PolysatParams>,
    pub gui: GuiContext,
    telemetry: Input<Telemetry>,
    processor: Processor,
}

impl Rig {
    /// Take the place in `studio` that the plugin takes when a host starts it. Without it, the
    /// XMOD page has nothing to show.
    #[allow(dead_code, reason = "each user takes a part of this module")]
    pub fn join(&self, studio: &zerosize_xmod::Studio) {
        let format = zerosize_xmod::Format {
            host_rate: SR.into(),
            engine_rate: SR.into(),
            host_buffer: 512,
            engine_buffer: polysat_plugin::xmod::CHUNK,
        };
        self.params.xmod.prepare(|| studio.clone(), format, false);
    }

    pub fn new() -> Self {
        let (shared, telemetry) = Shared::new();
        shared.set_sample_rate(SR);
        let params = Arc::new(PolysatParams::new(Arc::new(shared)));
        let engine = Engine::new(params.setup(SR), &params.live());
        Self {
            gui: GuiContext::new(Arc::new(Host)),
            telemetry,
            processor: Processor::new(Box::new(engine)),
            params,
        }
    }

    /// Process `input` in blocks as the plugin does, and report. Returns the output.
    #[allow(dead_code, reason = "each user takes a part of this module")]
    pub fn run(&mut self, input: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let params = &self.params;
        let wanted = params.setup(SR);
        params.shared.build(wanted, &params.live());
        let mut out = vec![[0.0; 2]; input.len()];
        for (x, out) in input.chunks(64).zip(out.chunks_mut(64)) {
            let live = params.live();
            params.shared.exchange(&mut self.processor, &wanted, &live);
            self.processor.process(&live, x, out);
        }
        self.telemetry.write(self.processor.report());
        out
    }
}
