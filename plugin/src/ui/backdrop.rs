//! Draws the [device](super::device) behind the pages, with OpenGL.
//!
//! It is a hidden-line drawing: the solids fill the depth buffer in the colour of the ground,
//! then their sharp edges, and the outlines of their round parts, which the vertex shader picks,
//! are drawn over them. All colours come from the skin. The vertex shader also turns the knobs and
//! the needle.
//!
//! The scene goes into a multisampled buffer of its own, because egui's has neither samples nor,
//! in every host, a depth buffer. The objects live and die with the window's context, so
//! [`Device::reset`] has to be called whenever one opens.

use std::sync::Arc;
use std::time::Duration;

use egui::{Color32, PaintCallback, PaintCallbackInfo, Rect, Shape};
use egui_glow::{CallbackFn, glow, glow::HasContext as _};
use parking_lot::Mutex;
use zerosize_ui::{Backdrop, Skin};

use super::device::{Edge, Joint, Model, Part, Pose, Shot, V};

/// Vertices of one kind in the common buffer: the first, and how many.
type Span = (i32, i32);

/// What is drawn and turned together.
struct Group {
    part: Part,
    joint: Joint,
    solids: Span,
    lines: Span,
}

/// Everything there is to draw, in one buffer. A vertex is a position, the middle of its edge and
/// the normals of the faces beside that edge; without normals it is always drawn.
#[derive(Default)]
struct Geometry {
    data: Vec<f32>,
    groups: Vec<Group>,
}

/// Numbers of a vertex, in the order of [`ATTRIBUTES`].
const SIZES: [i32; 4] = [3; 4];
const FLOATS: usize = 12;

impl Geometry {
    fn new(model: &Model) -> Self {
        let mut g = Self::default();
        for (part, joint) in Part::ALL.into_iter().flat_map(|p| Joint::all().map(move |j| (p, j))) {
            let first = g.data.len();
            for f in model.faces.iter().filter(|f| (f.part, f.joint) == (part, joint)) {
                f.shape.iter().for_each(|p| g.vertex(*p, *p, [[0.0; 3]; 2]));
            }
            let solids = g.since(first);
            let first = g.data.len();
            for e in model.edges.iter().filter(|e| (e.part, e.joint) == (part, joint)) {
                let Edge { ends: [a, b], normals } = e.shape;
                let middle = [0, 1, 2].map(|k| f32::midpoint(a[k], b[k]));
                for p in [a, b] {
                    g.vertex(p, middle, normals);
                }
            }
            let lines = g.since(first);
            if solids.1 + lines.1 > 0 {
                g.groups.push(Group { part, joint, solids, lines });
            }
        }
        g
    }

    fn vertex(&mut self, p: V, middle: V, normals: [V; 2]) {
        for v in [p, middle, normals[0], normals[1]] {
            self.data.extend(v);
        }
    }

    fn since(&self, first: usize) -> Span {
        let first = first / FLOATS;
        (first as i32, (self.data.len() / FLOATS - first) as i32)
    }
}

const VERTEX: &str = "#version 150 core
in vec3 aPoint;
in vec3 aMiddle;
in vec3 aNormalA;
in vec3 aNormalB;
uniform mat4 uMatrix;
uniform vec3 uEye;
uniform vec4 uTurn;
uniform float uPull;
vec3 turn(vec3 v) {
    return vec3(v.x * uTurn.w - v.y * uTurn.z, v.x * uTurn.z + v.y * uTurn.w, v.z);
}
void main() {
    vec3 pivot = vec3(uTurn.xy, 0.0);
    vec3 seen = uEye - (turn(aMiddle - pivot) + pivot);
    if (dot(turn(aNormalA), seen) * dot(turn(aNormalB), seen) > 0.0) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    vec3 p = turn(aPoint - pivot) + pivot;
    // Moved along the line of sight, an edge comes out of its own surface and stays where it is
    // on the screen.
    gl_Position = uMatrix * vec4((p - uEye) * uPull, 1.0);
}
";

const FRAGMENT: &str = "#version 150 core
uniform vec4 uColor;
out vec4 oColor;
void main() {
    oColor = uColor;
}
";

const ATTRIBUTES: [&str; 4] = ["aPoint", "aMiddle", "aNormalA", "aNormalB"];

/// OpenGL objects, deleted together. Collected one by one, so that a failure half way leaves
/// nothing behind.
#[derive(Default)]
struct Objects {
    programs: Vec<glow::Program>,
    arrays: Vec<glow::VertexArray>,
    buffers: Vec<glow::Buffer>,
    frames: Vec<glow::Framebuffer>,
    renders: Vec<glow::Renderbuffer>,
}

impl Objects {
    /// # Safety
    /// The context that made the objects must be current.
    unsafe fn delete(self, gl: &glow::Context) {
        // SAFETY: the caller's promise.
        unsafe {
            self.programs.iter().for_each(|&x| gl.delete_program(x));
            self.arrays.iter().for_each(|&x| gl.delete_vertex_array(x));
            self.buffers.iter().for_each(|&x| gl.delete_buffer(x));
            self.frames.iter().for_each(|&x| gl.delete_framebuffer(x));
            self.renders.iter().for_each(|&x| gl.delete_renderbuffer(x));
        }
    }

    /// # Safety
    /// `gl` must be current.
    unsafe fn program(&mut self, gl: &glow::Context) -> Result<glow::Program, String> {
        // SAFETY: the caller's promise.
        unsafe {
            let program = gl.create_program()?;
            self.programs.push(program);
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                let compiled = gl.get_shader_compile_status(shader);
                let log = gl.get_shader_info_log(shader);
                gl.attach_shader(program, shader);
                // Goes with the program.
                gl.delete_shader(shader);
                if !compiled {
                    return Err(log);
                }
            }
            for (i, name) in (0..).zip(ATTRIBUTES) {
                gl.bind_attrib_location(program, i, name);
            }
            gl.link_program(program);
            if gl.get_program_link_status(program) {
                Ok(program)
            } else {
                Err(gl.get_program_info_log(program))
            }
        }
    }

    /// The buffer with `data` and how it is read. Leaves nothing bound.
    ///
    /// # Safety
    /// `gl` must be current.
    unsafe fn array(&mut self, gl: &glow::Context, data: &[f32]) -> Result<glow::VertexArray, String> {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_ne_bytes()).collect();
        // SAFETY: the caller's promise; the layout is the one that `Geometry` writes.
        unsafe {
            let array = gl.create_vertex_array()?;
            self.arrays.push(array);
            let buffer = gl.create_buffer()?;
            self.buffers.push(buffer);
            gl.bind_vertex_array(Some(array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            let mut at = 0;
            for (i, size) in (0..).zip(SIZES) {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, size, glow::FLOAT, false, FLOATS as i32 * 4, at);
                at += size * 4;
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(array)
        }
    }

    /// A framebuffer with a renderbuffer for every attachment. Leaves it bound.
    ///
    /// # Safety
    /// `gl` must be current.
    unsafe fn frame(
        &mut self,
        gl: &glow::Context,
        [w, h]: [i32; 2],
        samples: i32,
        attachments: &[(u32, u32)],
    ) -> Result<glow::Framebuffer, String> {
        // SAFETY: the caller's promise.
        unsafe {
            let frame = gl.create_framebuffer()?;
            self.frames.push(frame);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            for &(attachment, format) in attachments {
                let render = gl.create_renderbuffer()?;
                self.renders.push(render);
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(render));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, format, w, h);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, attachment, glow::RENDERBUFFER, Some(render));
            }
            gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            match gl.check_framebuffer_status(glow::FRAMEBUFFER) {
                glow::FRAMEBUFFER_COMPLETE => Ok(frame),
                status => Err(format!("framebuffer status {status:#x}")),
            }
        }
    }
}

/// Where the scene is drawn, and where its samples are averaged.
struct Target {
    size: [i32; 2],
    drawn: glow::Framebuffer,
    resolved: glow::Framebuffer,
    objects: Objects,
}

impl Target {
    /// # Safety
    /// `gl` must be current.
    unsafe fn new(gl: &glow::Context, size: [i32; 2]) -> Result<Self, String> {
        const COLOR: (u32, u32) = (glow::COLOR_ATTACHMENT0, glow::RGBA8);
        const DEPTH: (u32, u32) = (glow::DEPTH_ATTACHMENT, glow::DEPTH_COMPONENT24);
        let mut objects = Objects::default();
        // SAFETY: the caller's promise.
        unsafe {
            let samples = gl.get_parameter_i32(glow::MAX_SAMPLES).clamp(0, 4);
            let made = objects
                .frame(gl, size, samples, &[COLOR, DEPTH])
                .and_then(|drawn| Ok((drawn, objects.frame(gl, size, 0, &[COLOR])?)));
            match made {
                Ok((drawn, resolved)) => Ok(Self { size, drawn, resolved, objects }),
                Err(e) => {
                    objects.delete(gl);
                    Err(e)
                }
            }
        }
    }
}

/// All that one frame needs, computed before egui paints.
#[derive(Clone, Copy)]
struct Picture {
    shot: Shot,
    pose: Pose,
    ground: V,
    ink: V,
    accent: V,
    /// Physical pixels per logical one. Lines are one logical pixel wide.
    backing: f32,
}

struct Uniforms {
    matrix: Option<glow::UniformLocation>,
    eye: Option<glow::UniformLocation>,
    turn: Option<glow::UniformLocation>,
    pull: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
}

struct Scene {
    /// Address of the context the objects belong to.
    context: usize,
    geometry: Geometry,
    program: glow::Program,
    array: glow::VertexArray,
    uniforms: Uniforms,
    objects: Objects,
    target: Option<Target>,
}

fn address(gl: &glow::Context) -> usize {
    std::ptr::from_ref(gl).addr()
}

impl Scene {
    /// # Safety
    /// `gl` must be current.
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let mut geometry = Geometry::new(&Model::new());
        let data = std::mem::take(&mut geometry.data);
        let mut objects = Objects::default();
        // SAFETY: the caller's promise.
        unsafe {
            let made = objects.program(gl).and_then(|program| Ok((program, objects.array(gl, &data)?)));
            match made {
                Ok((program, array)) => {
                    let at = |name| gl.get_uniform_location(program, name);
                    let uniforms = Uniforms {
                        matrix: at("uMatrix"),
                        eye: at("uEye"),
                        turn: at("uTurn"),
                        pull: at("uPull"),
                        color: at("uColor"),
                    };
                    Ok(Self {
                        context: address(gl),
                        geometry,
                        program,
                        array,
                        uniforms,
                        objects,
                        target: None,
                    })
                }
                Err(e) => {
                    objects.delete(gl);
                    Err(e)
                }
            }
        }
    }

    /// # Safety
    /// The context that the scene was made in must be current.
    unsafe fn delete(self, gl: &glow::Context) {
        // SAFETY: the caller's promise.
        unsafe {
            if let Some(target) = self.target {
                target.objects.delete(gl);
            }
            self.objects.delete(gl);
        }
    }

    /// # Safety
    /// As for [`scene`](Self::scene), which calls it with the program in use.
    unsafe fn draw(&self, gl: &glow::Context, mode: u32, (first, count): Span, [r, g, b]: V, pull: f32) {
        // SAFETY: the caller's promise; the span is inside the buffer.
        unsafe {
            gl.uniform_1_f32(self.uniforms.pull.as_ref(), pull);
            gl.uniform_4_f32(self.uniforms.color.as_ref(), r, g, b, 1.0);
            gl.draw_arrays(mode, first, count);
        }
    }

    /// # Safety
    /// The context that the scene was made in must be current, and the framebuffer bound.
    unsafe fn scene(&self, gl: &glow::Context, picture: &Picture, [w, h]: [i32; 2]) {
        let Picture { shot, pose, ground, ink, accent, .. } = *picture;
        let g = &self.geometry;
        // SAFETY: the caller's promise.
        unsafe {
            gl.viewport(0, 0, w, h);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::CULL_FACE);
            gl.color_mask(true, true, true, true);
            gl.depth_mask(true);
            gl.clear_color(ground[0], ground[1], ground[2], 1.0);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.array));
            let matrix = shot.matrix(w as f32 / h as f32);
            gl.uniform_matrix_4_f32_slice(self.uniforms.matrix.as_ref(), false, &matrix);
            gl.uniform_3_f32_slice(self.uniforms.eye.as_ref(), &shot.eye().0);
            let turn = |joint: Joint| {
                let ([x, y], (sin, cos)) = (joint.pivot(), pose.angle(joint).sin_cos());
                gl.uniform_4_f32(self.uniforms.turn.as_ref(), x, y, sin, cos);
            };

            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LESS);
            gl.disable(glow::BLEND);
            for group in &g.groups {
                turn(group.joint);
                self.draw(gl, glow::TRIANGLES, group.solids, ground, 1.0);
            }

            // Of lines on top of each other the strongest counts. Added up, small parts would
            // become as strong as the text.
            gl.depth_mask(false);
            gl.depth_func(glow::LEQUAL);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE);
            let is_dark = ink.iter().sum::<f32>() > ground.iter().sum();
            gl.blend_equation(if is_dark { glow::MAX } else { glow::MIN });
            for group in &g.groups {
                let to = if group.part == Part::Glow { accent } else { ink };
                let strength = group.part.strength(pose.glow);
                let color = [0, 1, 2].map(|k| ground[k] + (to[k] - ground[k]) * strength);
                turn(group.joint);
                self.draw(gl, glow::LINES, group.lines, color, 0.999);
            }
            gl.blend_equation(glow::FUNC_ADD);

            // As egui leaves things.
            gl.depth_mask(true);
            gl.depth_func(glow::LESS);
            gl.disable(glow::DEPTH_TEST);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    }

    /// Draw the picture and copy it to `onto`, which stays bound.
    ///
    /// # Safety
    /// The context that the scene was made in must be current.
    unsafe fn paint(
        &mut self,
        gl: &glow::Context,
        info: &PaintCallbackInfo,
        onto: Option<glow::Framebuffer>,
        picture: &Picture,
    ) -> Result<(), String> {
        let page = info.viewport_in_pixels();
        if page.width_px <= 0 || page.height_px <= 0 {
            return Ok(());
        }
        let size =
            [page.width_px, page.height_px].map(|n| ((n as f32 / picture.backing).round() as i32).max(1));
        // SAFETY: the caller's promise.
        unsafe {
            if self.target.as_ref().is_none_or(|t| t.size != size) {
                if let Some(old) = self.target.take() {
                    old.objects.delete(gl);
                }
                let made = Target::new(gl, size);
                gl.bind_framebuffer(glow::FRAMEBUFFER, onto);
                self.target = Some(made?);
            }
            let Some(target) = &self.target else {
                return Ok(());
            };
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.drawn));
            self.scene(gl, picture, size);

            let [w, h] = size;
            let copy = |from, to, [x0, y0, x1, y1]: [i32; 4], filter| {
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(from));
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, to);
                gl.blit_framebuffer(0, 0, w, h, x0, y0, x1, y1, glow::COLOR_BUFFER_BIT, filter);
            };
            // Samples can only be averaged at the same size and format.
            let whole = [0, 0, w, h];
            copy(target.drawn, Some(target.resolved), whole, glow::NEAREST);
            let clip = info.clip_rect_in_pixels();
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
            let (x, y) = (page.left_px, page.from_bottom_px);
            let to = [x, y, x + page.width_px, y + page.height_px];
            copy(target.resolved, onto, to, glow::LINEAR);
            gl.bind_framebuffer(glow::FRAMEBUFFER, onto);
        }
        Ok(())
    }
}

/// The renderer, which lives and dies with the window's OpenGL context.
#[derive(Default)]
enum Renderer {
    #[default]
    None,
    Ready(Box<Scene>),
    /// Not tried again until the next window.
    Failed,
}

impl Renderer {
    /// # Safety
    /// `gl` must be current.
    unsafe fn paint(
        &mut self,
        gl: &glow::Context,
        info: &PaintCallbackInfo,
        onto: Option<glow::Framebuffer>,
        picture: &Picture,
    ) {
        let scene = match std::mem::take(self) {
            Self::Failed => {
                *self = Self::Failed;
                return;
            }
            Self::Ready(scene) if scene.context == address(gl) => Ok(scene),
            // Another context's objects went with it.
            // SAFETY: the caller's promise.
            _ => unsafe { Scene::new(gl) }.map(Box::new),
        };
        let painted = scene.and_then(|mut scene| {
            // SAFETY: the caller's promise; the scene is this context's.
            unsafe { scene.paint(gl, info, onto, picture) }.map(|()| scene)
        });
        *self = match painted {
            Ok(scene) => Self::Ready(scene),
            Err(e) => {
                nice_plug::nice_error!("The 3D background cannot be drawn: {e}");
                Self::Failed
            }
        };
    }
}

/// The device and the camera, as a layer behind the page.
pub struct Device {
    pub is_visible: bool,
    now: Shot,
    goal: Shot,
    /// Follows the pointer a little.
    lean: [f32; 2],
    pointer: [f32; 2],
    /// Seconds, for a slow sway.
    time: f32,
    /// How it stands, and how it is asked to.
    pose: Pose,
    asked: Pose,
    backing: f32,
    renderer: Arc<Mutex<Renderer>>,
}

impl Default for Device {
    fn default() -> Self {
        Self {
            is_visible: true,
            now: Shot::SOUND,
            goal: Shot::SOUND,
            lean: [0.0; 2],
            pointer: [0.0; 2],
            time: 0.0,
            pose: Pose::REST,
            asked: Pose::REST,
            backing: 1.0,
            renderer: Arc::default(),
        }
    }
}

impl Device {
    /// Forget the objects of a context that is gone. For every new window.
    pub fn reset(&self) {
        *self.renderer.lock() = Renderer::None;
    }

    pub fn look(&mut self, goal: Shot) {
        self.goal = goal;
    }

    /// Turn the knobs and the needle, and let it glow.
    pub fn pose(&mut self, pose: Pose) {
        self.asked = pose;
    }

    fn shot(&self) -> Shot {
        Shot {
            yaw: self.now.yaw + self.lean[0] + 1.2 * (self.time * 0.15).sin(),
            pitch: self.now.pitch + self.lean[1],
            ..self.now
        }
    }
}

impl Backdrop for Device {
    fn prepare(&mut self, ctx: &egui::Context) {
        let native = ctx.input(|i| i.viewport().native_pixels_per_point);
        let backing = native.unwrap_or_else(|| ctx.pixels_per_point() / ctx.zoom_factor());
        self.backing = backing.clamp(1.0, 4.0);
        if ctx.input(|i| i.pointer.hover_pos()).is_none() {
            self.pointer = [0.0; 2];
        }
    }

    fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        self.time += dt;
        let k = 1.0 - (-dt * 4.0).exp();
        self.now = self.now.towards(self.goal, k);
        let lean = [self.pointer[0] * 2.0, self.pointer[1] * 1.2];
        for (now, to) in self.lean.iter_mut().zip(lean) {
            *now += (to - *now) * k;
        }
        // As fast as the eye can follow, and as slow as a needle has weight.
        self.pose = self.pose.towards(self.asked, 1.0 - (-dt * 14.0).exp());
    }

    fn set_pointer(&mut self, x: f32, y: f32) {
        self.pointer = [x, y];
    }

    fn repaint_after(&self) -> Option<Duration> {
        self.is_visible.then_some(super::FRAME)
    }

    fn shape(&mut self, rect: Rect, skin: &Skin) -> Option<Shape> {
        let renderer = Arc::clone(&self.renderer);
        let callback = if self.is_visible {
            let rgb = |c: Color32| [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0);
            let picture = Picture {
                shot: self.shot(),
                pose: self.pose,
                ground: rgb(skin.ground),
                ink: rgb(skin.ink),
                accent: rgb(skin.accent),
                backing: self.backing,
            };
            CallbackFn::new(move |info, painter| {
                let onto = painter.intermediate_fbo();
                // SAFETY: egui paints with its context current.
                unsafe { renderer.lock().paint(painter.gl(), &info, onto, &picture) };
            })
        } else if matches!(*renderer.lock(), Renderer::Ready(_)) {
            CallbackFn::new(move |_, painter| {
                let gl = painter.gl();
                if let Renderer::Ready(scene) = std::mem::take(&mut *renderer.lock())
                    && scene.context == address(gl)
                {
                    // SAFETY: egui paints with its context current.
                    unsafe { scene.delete(gl) };
                }
            })
        } else {
            return None;
        };
        Some(Shape::Callback(PaintCallback { rect, callback: Arc::new(callback) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_arrives() {
        let mut device = Device::default();
        device.look(Shot::SETUP);
        (0..400).for_each(|_| device.step(0.016));
        assert_eq!(device.now, Shot::SETUP);
    }

    #[test]
    fn the_knobs_arrive_too() {
        let mut device = Device::default();
        let asked = Pose { knobs: [0.9; 7], needle: 0.7, glow: 1.0 };
        device.pose(asked);
        (0..100).for_each(|_| device.step(0.016));
        assert!((device.pose.knobs[3] - 0.9).abs() < 1e-3 && (device.pose.needle - 0.7).abs() < 1e-3);
    }

    #[test]
    fn every_vertex_is_whole() {
        let g = Geometry::new(&Model::new());
        assert_eq!(SIZES.iter().sum::<i32>() as usize, FLOATS);
        let spans = g.groups.iter().map(|g| g.solids.1 + g.lines.1);
        assert_eq!(spans.sum::<i32>() as usize * FLOATS, g.data.len());
    }
}
