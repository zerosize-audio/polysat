//! The editor as the host sees it: the one of nice-plug-egui, made anew for each window.
//!
//! That one counts egui's zoom as part of the display's scale. On macOS, where hosts are told logical
//! sizes, it therefore names the size of the design and not that of the window. Here the host gets the
//! size of the real window, and a window that opens again does so at the size that the user chose last.

use std::error::Error;
use std::sync::Arc;

use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::{LogicalSize, NativeSize, Size};
use nice_plug::editor::{Editor, HostMethods, ParentWindowHandle, ResizeHint, SpawnedEditor};
use nice_plug_egui::baseview::{HandlerError, WindowSize};
use nice_plug_egui::{
    EguiEditorHandle, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};
use parking_lot::Mutex;

use super::{App, DESIGN};

const HINT: ResizeHint = ResizeHint {
    preserve_aspect_ratio: true,
    aspect_ratio_width: DESIGN.0,
    aspect_ratio_height: DESIGN.1,
    ..ResizeHint::RESIZABLE
};

/// The window that is open, or was last.
struct Window {
    /// Whether it is open.
    state: Arc<EguiEditorState>,
    size: NativeSize<u32>,
    display: f64,
}

/// The editor of the plugin.
pub struct Resizable {
    app: Arc<Mutex<App>>,
    repaint: RepaintNotifier,
    window: Arc<Mutex<Option<Window>>>,
}

impl Resizable {
    #[must_use]
    pub fn new(app: App, repaint: RepaintNotifier) -> Self {
        Self { app: Arc::new(Mutex::new(app)), repaint, window: Arc::default() }
    }

    /// The size for the next window, on a display with this scale.
    fn next(&self, display: f64) -> Size {
        let (w, h) = self.app.lock().size.next();
        let size = LogicalSize::new(w, h);
        // Until the window is there, egui's state takes the display's scale for 1.
        if cfg!(target_os = "macos") { size.into() } else { size.to_physical::<u32>(display).into() }
    }
}

impl Editor for Resizable {
    type Handle = EguiEditorHandle;

    fn spawn(
        &self,
        parent: Option<ParentWindowHandle>,
        wait_for_parent: bool,
        fallback_scale_factor: Option<f64>,
        gui: GuiContext,
        host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Self::Handle>, Box<dyn Error>> {
        // A display whose scale is not known yet counts as 1. The first frame then asks for the right size.
        let display = self.window.lock().as_ref().map_or(1.0, |w| w.display);
        let state = EguiEditorState::from_size(self.next(display), 1.0);
        let mut settings = EguiNiceSettings::default().with_resize_hint(HINT);
        // egui does its own gamma. Asking for an sRGB framebuffer changes nothing on screen, and the
        // window does not open where the driver has none.
        settings.graphics.gl_config.srgb = false;
        let page = Page { app: self.app.clone(), ctx: None, window: self.window.clone() };
        let editor = create_egui_editor(state.clone(), self.repaint.clone(), settings, page)
            .ok_or("there is no editor")?;
        let spawned = editor.spawn(parent, wait_for_parent, fallback_scale_factor, gui, host)?;
        let real = spawned.window.size();
        *self.window.lock() = Some(Window { state, size: native(real), display: real.scale_factor });
        Ok(spawned)
    }

    fn size(&self) -> NativeSize<u32> {
        let display = match &*self.window.lock() {
            Some(window) if window.state.is_open() => return window.size,
            window => window.as_ref().map_or(1.0, |w| w.display),
        };
        NativeSize::from_size(self.next(display), display)
    }

    fn resize_hint(&self) -> ResizeHint {
        HINT
    }
}

/// In the pixels that hosts on this system count in.
fn native(size: WindowSize) -> NativeSize<u32> {
    NativeSize::from_logical_or_physical(size.logical, size.physical)
}

/// The app in one window.
struct Page {
    app: Arc<Mutex<App>>,
    ctx: Option<egui::Context>,
    window: Arc<Mutex<Option<Window>>>,
}

impl NiceEguiApp for Page {
    fn build(&mut self, ctx: egui::Context, gui: GuiContext, frame: &mut Frame) -> Result<(), HandlerError> {
        self.ctx = Some(ctx.clone());
        self.app.lock().build(ctx, gui, frame)
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame) {
        self.app.lock().ui(ui, frame);
    }

    fn resized(&mut self, size: WindowSize) {
        // The scale here has egui's zoom in it.
        let zoom = self.ctx.as_ref().map_or(1.0, |ctx| f64::from(ctx.zoom_factor()));
        let real = WindowSize::from_physical(size.physical, size.scale_factor / zoom);
        if let Some(window) = &mut *self.window.lock() {
            (window.size, window.display) = (native(real), real.scale_factor);
        }
    }

    fn editor_closed(&mut self) {
        self.app.lock().editor_closed();
    }
}
