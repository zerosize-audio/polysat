//! The editor: one fixed 1280x960 design, drawn anew every frame from the parameters and what the
//! audio thread last reported.

mod backdrop;
mod browser;
mod control;
pub mod curve;
pub mod device;
mod files;
mod history;
mod meters;
mod setup;
mod size;
mod sound;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use egui::{Align2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::ResizeHint;
use nice_plug::editor::dpi::PhysicalSize;
use nice_plug::prelude::{Enum, FloatParam};
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier, baseview,
    create_egui_editor,
};
use zerosize_ui::{Button, Chrome, Header, Neutrals, Skin, Spread, TabBar, metrics, window};

use crate::engine::Kind;
use crate::params::PolysatParams;
use crate::spec::{BALANCE, DRIVE};
pub use backdrop::Device;
use control::{Cx, TINY, card, prose};
use device::{Pose, Shot};
use files::{Done, Job};
use history::History;
use size::Size;

/// Charcoal, easy on the eyes for a long session, with cards darker than the ground, and red only for
/// what moves.
pub const SKIN: Skin =
    Skin::from_hex(0x18151A, 0xE8E2E6, 0xE23A5E).with_danger(0xFFE14D).with_neutrals(Neutrals {
        line_hi: 0.42,
        line: 0.18,
        grid: 0.34,
        // The cards, which are sunk here.
        well: 0.05,
        ..Neutrals::DEFAULT
    });
/// The size everything is laid out for.
pub const DESIGN: (u32, u32) = (1280, 960);

/// The frames drawn by all windows so far, for the check in `examples/window.rs` that they never stop.
pub static FRAMES: AtomicU32 = AtomicU32::new(0);

const FRAME: Duration = Duration::from_millis(16);
/// The bands of the header and the tabs: this much of the ink over the ground.
const BAND: f32 = 0.045;
/// How long a message stays.
const NOTE_SECONDS: f64 = 2.5;
/// The leveller's reduction at the end of the device's meter.
const METER_DB: f32 = -40.0;

pub const TABS: [&str; 3] = ["SOUND", "XMOD", "SETUP"];
const SOUND: usize = 0;
const XMOD: usize = 1;

/// The user guide.
pub const GUIDE: &str = "https://zerosize-audio.github.io/polysat/";

/// The part of the guide about the page `tab`, and on SOUND about the type `kind`.
#[must_use]
pub fn guide(tab: usize, kind: Kind) -> String {
    let part = if tab == SOUND { Kind::variants()[kind.to_index()] } else { TABS[tab] };
    format!("{GUIDE}#{}", part.to_lowercase().replace(' ', "-"))
}

/// What the editor remembers between frames.
#[derive(Default)]
struct State {
    tab: usize,
    /// The side's knobs are in view, not the mid's.
    side: bool,
    /// The list of presets is open.
    is_listing: bool,
    /// What the line at the bottom says.
    info: &'static str,
    history: History,
    job: Option<Job>,
    note: Option<(String, f64)>,
}

impl State {
    fn say(&mut self, ui: &Ui, text: String) {
        self.note = Some((text, ui.input(|i| i.time) + NOTE_SECONDS));
    }
}

/// The page, apart from the window it is in.
pub struct View {
    params: Arc<PolysatParams>,
    state: State,
}

impl View {
    #[must_use]
    pub fn new(params: Arc<PolysatParams>) -> Self {
        Self { params, state: State::default() }
    }

    /// Open the page at `tab`, an index of [`TABS`].
    pub fn open(&mut self, tab: usize) {
        self.state.tab = tab;
    }

    /// What the camera behind the page looks at.
    #[must_use]
    pub fn shot(&self) -> Shot {
        match self.state.tab {
            SOUND => Shot::SOUND,
            XMOD => Shot::XMOD,
            _ => Shot::SETUP,
        }
    }

    /// How the device behind the page stands: like the voice in view.
    #[must_use]
    pub fn pose(&self) -> Pose {
        let now = self.params.shared.telemetry();
        let voice = usize::from(self.state.side);
        let params = self.params.voice(self.state.side).all().map(FloatParam::value);
        // The four in the middle are those of the type, and rest if it has none.
        let own = self.params.kind.value().own();
        let middle = |i: usize| own.get(i).map_or(0.0, |k| params[*k]);
        let output = self.params.output.value();
        Pose {
            knobs: [params[DRIVE], middle(0), middle(1), middle(2), middle(3), params[BALANCE], output],
            needle: (now.levelling_db[voice] / METER_DB).clamp(0.0, 1.0),
            glow: now.used[voice].clamp(0.0, 1.0),
        }
    }

    /// Draw one frame on a [`DESIGN`]-sized area and act on its input.
    pub fn draw(&mut self, ui: &mut Ui, gui: &GuiContext) {
        let now = self.params.shared.telemetry();
        let look = self.params.shared.look();
        let cx = Cx { params: &self.params, set: gui.param_setter(), now: &now, look: &look, skin: SKIN };
        let st = &mut self.state;
        finish_job(ui, &cx, st);
        history::keys(ui, &cx, st);
        st.info = "";

        let screen = ui.max_rect();
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(screen.min + vec2(x, y), vec2(w, h));
        let top = at(0.0, 0.0, 1280.0, metrics::HEADER_H);
        let bar = at(0.0, 960.0 - metrics::TABBAR_H, 1280.0, metrics::TABBAR_H);
        for band in [top, bar] {
            ui.painter().rect_filled(band, 0.0, cx.skin.mix(BAND));
        }
        control::rule(ui, &cx, top.x_range(), top.bottom() - 0.5);
        header(&mut child(ui, top), &cx, st);
        let page = at(40.0, 76.0, 1200.0, 762.0);
        match st.tab {
            SOUND => sound::show(ui, &cx, st, page),
            // The page belongs to all plugins of the studio, and is laid out for the kit's frame.
            XMOD => {
                card(ui, &cx, at(24.0, 68.0, 1232.0, 804.0));
                cx.params.xmod.show(ui, metrics::content_rect(screen));
            }
            _ => setup::show(ui, &cx, st, page),
        }
        let info = match st.info {
            "" if st.tab == SOUND => "Hover any control for details.",
            text => text,
        };
        prose(ui, at(40.0, 847.0, 1200.0, 24.0).left_center(), info, cx.skin.ink_3());
        child(ui, bar).add(TabBar::new(&mut st.tab, &TABS).spread(Spread::Edges));
        st.history.follow(ui, &cx);
        note(ui, &cx, st);
    }
}

fn child(ui: &mut Ui, rect: Rect) -> Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(rect))
}

/// Take what a dialog came back with.
fn finish_job(ui: &Ui, cx: &Cx, st: &mut State) {
    let Some(done) = st.job.as_mut().and_then(Job::poll) else { return };
    st.job = None;
    match done {
        Done::Nothing => {}
        Done::Say(text) => st.say(ui, text),
        Done::Loaded(sound) => {
            st.history.begin(ui.input(|i| i.time));
            cx.params.apply(&cx.set, &sound);
        }
        Done::Saved(name) => {
            st.say(ui, format!("SAVED {}", name.to_uppercase()));
            cx.params.shared.edit(|l| l.name = crate::shared::tidy(&name));
        }
    }
}

fn header(ui: &mut Ui, cx: &Cx, st: &mut State) {
    let can = st.history.can();
    let (mut undo, mut asked) = (None, None);
    let is_xmod = st.tab == XMOD;
    Header::new("POLYSAT").show(
        ui,
        |ui| {
            if is_xmod {
                cx.params.xmod.readouts(ui);
            } else {
                browser::show(ui, cx, st);
            }
        },
        |ui| {
            asked = Some(ui.add(Button::new("?").width(metrics::BUTTON_H)));
            if is_xmod {
                cx.params.xmod.tools(ui);
                return;
            }
            for (name, forward) in [("REDO", true), ("UNDO", false)] {
                if ui.add_enabled(can[usize::from(forward)], Button::new(name)).clicked() {
                    undo = Some(forward);
                }
            }
        },
    );
    if let Some(button) = asked {
        if button.hovered() {
            st.info = "Opens the user guide in your browser, at the part about what you see.";
        }
        if button.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(guide(st.tab, cx.params.kind.value())));
        }
    }
    if let Some(forward) = undo {
        st.history.step(cx, forward);
    }
}

/// The passing message, over the lower edge of the page.
fn note(ui: &Ui, cx: &Cx, st: &mut State) {
    let time = ui.input(|i| i.time);
    st.note.take_if(|(_, until)| *until < time);
    let Some((text, _)) = &st.note else { return };
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("polysat-note"));
    let p = ui.ctx().layer_painter(layer);
    let w = zerosize_ui::tracked_width(&p, TINY, text) + 32.0;
    let center = pos2(ui.max_rect().center().x, ui.max_rect().bottom() - metrics::TABBAR_H - 14.0);
    let r = Rect::from_center_size(center, vec2(w, 26.0));
    let line = Stroke::new(1.0_f32, cx.skin.accent);
    p.rect(r, egui::CornerRadius::same(u8::MAX), cx.skin.press(), line, StrokeKind::Inside);
    zerosize_ui::paint_tracked(&p, center, Align2::CENTER_CENTER, text, TINY, cx.skin.ink);
}

/// The page in the host's window.
pub struct App {
    view: View,
    device: Device,
    gui: Option<GuiContext>,
    repaint: RepaintNotifier,
    /// The first frame of a window asks for the size of the project.
    opening: bool,
    size: Size,
}

impl NiceEguiApp for App {
    fn build(
        &mut self,
        ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), baseview::HandlerError> {
        zerosize_ui::install(&ctx, SKIN);
        self.device.reset();
        self.gui = Some(gui);
        self.opening = true;
        self.size.open(Instant::now());
        Ok(())
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
        let Some(gui) = &self.gui else { return };
        FRAMES.fetch_add(1, Ordering::Relaxed);
        let shared = self.view.params.shared.clone();
        let now = Instant::now();
        let real = frame.baseview_window().size();
        let logical = real.logical;
        let size = (logical.width.round() as u32, logical.height.round() as u32);
        window::apply_zoom(ui.ctx(), size, DESIGN);
        if let Some(zoom) = self.size.follow(now, size, real.scale_factor) {
            shared.edit(|l| l.zoom = zoom);
        }
        let look = shared.look();
        let wanted = window::scaled_size(DESIGN, look.zoom);
        if std::mem::take(&mut self.opening) && size != wanted {
            window::request_size(ui.ctx(), wanted);
        }
        // Not through egui: on macOS a request made while a frame is drawn is lost when the frame ends,
        // and egui makes no second one. This one waits for the window's timer.
        self.repaint.request_repaint();
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            self.device.is_visible = look.has_device;
            self.device.look(self.view.shot());
            self.device.pose(self.view.pose());
            let page = self.view.state.tab;
            zerosize_ui::chrome_with(ui, Chrome::Rules, page, &mut [&mut self.device]);
            self.view.draw(ui, gui);
            let grip = window::resize_grip(ui, size, DESIGN, 1.0);
            if let Some(size) = grip.request {
                window::request_size(ui.ctx(), size);
                self.size.asked(now);
            }
            if let Some(scale) = grip.settled {
                shared.edit(|l| l.zoom = scale);
                self.size.choose(now, scale);
            } else {
                // SETUP changed it.
                let zoom = shared.look().zoom;
                if zoom != look.zoom {
                    window::request_size(ui.ctx(), window::scaled_size(DESIGN, zoom));
                    self.size.choose(now, zoom);
                }
            }
        });
    }

    fn editor_closed(&mut self) {
        if let Some(zoom) = self.size.close() {
            self.view.params.shared.edit(|l| l.zoom = zoom);
        }
        // A dialog belongs to the window.
        self.gui = None;
        self.view.state.job = None;
        self.view.state.is_listing = false;
    }
}

/// The editor of a plugin with `params`.
#[must_use]
pub fn editor(params: Arc<PolysatParams>) -> Option<EguiEditor<App>> {
    let (w, h) = window::scaled_size(DESIGN, params.shared.look().zoom);
    let hint = ResizeHint {
        preserve_aspect_ratio: true,
        aspect_ratio_width: DESIGN.0,
        aspect_ratio_height: DESIGN.1,
        ..ResizeHint::RESIZABLE
    };
    let mut settings = EguiNiceSettings::default().with_resize_hint(hint);
    // egui does its own gamma. Asking for an sRGB framebuffer changes nothing on screen, and the
    // window does not open where the driver has none.
    settings.graphics.gl_config.srgb = false;
    let repaint = RepaintNotifier::new();
    create_egui_editor(
        EguiEditorState::from_size(PhysicalSize::new(w, h), 1.0),
        repaint.clone(),
        settings,
        App {
            view: View::new(params),
            device: Device::default(),
            gui: None,
            repaint,
            opening: true,
            size: Size::default(),
        },
    )
}
