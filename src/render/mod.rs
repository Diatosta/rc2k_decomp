//! The renderer's boundary: the frame's 3D as commands the game's draw-calls layer (`draw_calls::fans::noted`)
//! notes, and a `Backend` that draws them. Everything the backends must agree on is here; each
//! one's own way of drawing is in its file.

#![allow(unsafe_code)]

pub(crate) mod backend;
pub(crate) mod background;
mod batches;
mod canvas_rows;
pub(crate) mod choice;
mod counters;
pub(crate) mod dev;
mod flush;
mod frame_end;
mod gl_batching;
pub(crate) mod gles;
pub(crate) mod gpu_choice;
mod gpu_frame;
pub(crate) mod hires;
pub(crate) mod mirror;
pub(crate) mod wash;
// The handheld has no Vulkan: its GPU is reached through `gles`, by the same name here.
#[cfg(handheld)]
pub(crate) use gles as gpu;
#[cfg(not(handheld))]
pub(crate) mod gpu;
pub(crate) mod rasteriser;
#[cfg(target_arch = "aarch64")]
mod rasteriser_neon;
pub(crate) mod sampling;
pub(crate) mod session;
mod small_frame;
mod software;
mod textures;

pub use self::counters::COUNTERS;
pub use self::frame_end::*;
pub(crate) use self::textures::{
    keep_level_changes, noted_bytes, pixels_as_bgra, take_level_changes, texture_as_bgra,
};
pub use self::textures::{texture_gone, texture_written};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use rc2k_core::draw_calls::render_state::RenderState;

/// A map keyed by texture ids: the ids are two small integers, which the std hasher's SipHash
/// costs far more to hash than the lookup is worth (one per run of fans in a flush).
type TextureMap<V> =
    std::collections::HashMap<TextureId, V, std::hash::BuildHasherDefault<TextureIdHasher>>;

/// Hashes a `TextureId`'s two integers by folding each into the state with a multiply (the Fx
/// hash); it is for keys of that kind only.
#[derive(Default)]
struct TextureIdHasher(u64);

impl std::hash::Hasher for TextureIdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u32(u32::from(*byte));
        }
    }

    fn write_u32(&mut self, value: u32) {
        const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;
        self.0 = (self.0.rotate_left(5) ^ u64::from(value)).wrapping_mul(SEED);
    }
}

/// A texture level of the draw-calls layer (`draw_calls::texture_store::levels`): the number of its surface and a
/// serial no other level, past or present, has. A level let go and made again under the same
/// surface number is another id, so what a cache holds under the old one is never taken for it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TextureId {
    pub surface: u32,
    pub serial: u32,
}

/// The bytes of a noted texture's pixel: every texture is 32-bit.
pub const TEXEL_BYTES: usize = 4;

/// A texture's first level as noted: which it is and how it is laid out.
#[derive(Clone, Copy)]
pub struct TextureNote {
    /// The level, whose `len` bytes `draw_calls::texture_store::levels::level_bytes` hands out.
    pub pixels: TextureId,
    pub len: usize,
    pub width: usize,
    pub height: usize,
    pub pitch: usize,
    pub bytes: usize,
    pub masks: [u32; 4],
}

/// A fan's vertices: where they start in its list's `vertices` (`CommandList`) and how many.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct VertexSpan {
    first: u32,
    count: u32,
}

impl VertexSpan {
    /// How many vertices the fan has.
    pub fn len(self) -> usize {
        self.count as usize
    }

    fn range(self) -> std::ops::Range<usize> {
        self.first as usize..self.first as usize + self.count as usize
    }
}

pub enum Command {
    Fan {
        /// In the list's `vertices`: a fan has no vertices of its own (an allocation each).
        vertices: VertexSpan,
        /// Shared between fans with the same states, which most of a frame's are.
        state: std::sync::Arc<RenderState>,
        texture: Option<TextureNote>,
        /// The vertices' bounds on the screen: (left, top, right, bottom).
        bounds: (f32, f32, f32, f32),
    },
    /// The depth buffer back to 1.0 in a rectangle (left, top, right, bottom).
    Clear([usize; 4]),
}

/// Whether the renderer that draws keeps the game's own depth (the OpenGL backend, whose depth
/// buffer is fixed-point); otherwise fans are noted with their depth as a nearness
/// (`rc2k_core::draw_calls::depth`), cleared to 0 and compared the other way round.
pub static LINEAR_DEPTH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The depth a depth clear writes (a triangle drawn over the cleared rectangle): the farthest
/// of the depth the renderers compare, whichever form that is.
pub fn farthest_depth() -> f32 {
    if LINEAR_DEPTH.load(std::sync::atomic::Ordering::Relaxed) {
        1.0
    } else {
        rc2k_core::draw_calls::depth::CLEAR
    }
}

/// Commands in the order they were noted, with the vertices their fans name (`VertexSpan`),
/// the fans' one after another: one unit, moved and joined as one.
#[derive(Default)]
pub struct CommandList {
    pub commands: Vec<Command>,
    pub vertices: Vec<crate::render::rasteriser::Vertex>,
    /// The textures the fans read, each once, in the order they are first read: what a GPU
    /// brings up for the list is looked up once a texture, not once a fan.
    textures: Vec<TextureNote>,
}

impl CommandList {
    pub const fn new() -> Self {
        Self {
            commands: Vec::new(),
            vertices: Vec::new(),
            textures: Vec::new(),
        }
    }

    /// An empty list with room for as many commands, vertices and textures as `like` holds.
    fn with_room_of(like: &CommandList) -> Self {
        Self {
            commands: Vec::with_capacity(like.commands.capacity()),
            vertices: Vec::with_capacity(like.vertices.capacity()),
            textures: Vec::with_capacity(like.textures.capacity()),
        }
    }

    /// The textures the fans read, each once, in the order they are first read (for the
    /// handheld's GL, which brings them up).
    pub fn textures(&self) -> &[TextureNote] {
        &self.textures
    }

    /// Whether a fan reads the texture `pixels`.
    pub fn reads_texture(&self, pixels: TextureId) -> bool {
        self.textures.iter().any(|t| t.pixels == pixels)
    }

    /// `texture` among the textures read, when it is new.
    fn note_texture(&mut self, texture: &TextureNote) {
        // Most fans run on in the last one's texture: that is looked at first.
        if self
            .textures
            .last()
            .is_none_or(|t| t.pixels != texture.pixels)
            && !self.reads_texture(texture.pixels)
        {
            self.textures.push(*texture);
        }
    }

    /// The commands noted.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Everything taken out, the room kept.
    pub fn clear(&mut self) {
        self.commands.clear();
        self.vertices.clear();
        self.textures.clear();
    }

    /// A fan of `vertices` noted after the rest.
    pub fn push_fan(
        &mut self,
        vertices: &[crate::render::rasteriser::Vertex],
        state: std::sync::Arc<RenderState>,
        texture: Option<TextureNote>,
        bounds: (f32, f32, f32, f32),
    ) {
        let span = VertexSpan {
            first: self.vertices.len() as u32,
            count: vertices.len() as u32,
        };
        self.vertices.extend_from_slice(vertices);
        if !LINEAR_DEPTH.load(std::sync::atomic::Ordering::Relaxed) {
            for v in &mut self.vertices[span.range()] {
                v[2] = rc2k_core::draw_calls::depth::nearness(f32::from_bits(v[2])).to_bits();
            }
        }
        if let Some(t) = &texture {
            self.note_texture(t);
        }
        self.commands.push(Command::Fan {
            vertices: span,
            state,
            texture,
            bounds,
        });
    }

    /// The fans noted from number `from` on drawn with `strength` (0 to 255) over what is behind.
    /// With `solid` they are one thing seen from outside: each fan writes the depth alone where it
    /// stands (its number stays, which `draw_calls::states::run_states` counts by) and its colour
    /// comes after them all, where nothing of the thing is nearer.
    pub fn see_through(&mut self, from: usize, strength: u8, solid: bool) {
        use rc2k_core::draw_calls::see_through::{
            depth_only, faded_colour, faded_states, hides, whole_depth_only,
        };
        use std::sync::Arc;
        type Made = (
            Arc<RenderState>,
            Arc<RenderState>,
            Arc<RenderState>,
            Arc<RenderState>,
        );
        // The states met, with those of the depth's pass and of the colour's.
        let mut made: Vec<Made> = Vec::new();
        for n in from..self.commands.len() {
            let Command::Fan {
                vertices,
                state,
                texture,
                bounds,
            } = &mut self.commands[n]
            else {
                continue;
            };
            let known = made.iter().position(|(was, ..)| Arc::ptr_eq(was, state));
            let known = known.unwrap_or_else(|| {
                let words = state.words();
                made.push((
                    Arc::clone(state),
                    Arc::new(RenderState::new(depth_only(words))),
                    Arc::new(RenderState::new(faded_states(words, strength))),
                    Arc::new(RenderState::new(whole_depth_only(words))),
                ));
                made.len() - 1
            });
            let (was, depth, faded, whole) = &made[known];
            let mut span = *vertices;
            if solid {
                let colour = Command::Fan {
                    vertices: VertexSpan {
                        first: self.vertices.len() as u32,
                        count: span.count,
                    },
                    state: Arc::clone(faded),
                    texture: *texture,
                    bounds: *bounds,
                };
                if !hides(
                    was.words(),
                    self.vertices[span.range()].iter().map(|v| v[4]),
                ) {
                    vertices.count = 0;
                }
                // A picture with no alpha leaves out no pixel.
                if texture.as_ref().is_none_or(|t| t.masks[3] == 0) {
                    *state = Arc::clone(whole);
                    *texture = None;
                } else {
                    *state = Arc::clone(depth);
                }
                self.vertices.extend_from_within(span.range());
                span.first = self.vertices.len() as u32 - span.count;
                self.commands.push(colour);
            } else {
                *state = Arc::clone(faded);
            }
            for v in &mut self.vertices[span.range()] {
                v[4] = faded_colour(was.words(), v[4], strength);
            }
        }
    }

    /// A depth clear noted after the rest.
    pub fn push_clear(&mut self, rect: [usize; 4]) {
        self.commands.push(Command::Clear(rect));
    }

    /// A fan's vertices (`span` one of this list's fans').
    fn fan_vertices(&self, span: VertexSpan) -> &[crate::render::rasteriser::Vertex] {
        &self.vertices[span.range()]
    }

    /// `other`'s commands after this list's, its fans' vertices after this list's, its textures
    /// after this list's (those not read here already); `other` is left empty with its room.
    pub fn append(&mut self, other: &mut CommandList) {
        for t in other.textures.drain(..) {
            self.note_texture(&t);
        }
        let base = self.vertices.len() as u32;
        self.vertices.append(&mut other.vertices);
        self.commands.reserve(other.commands.len());
        for mut command in other.commands.drain(..) {
            if let Command::Fan { vertices, .. } = &mut command {
                vertices.first += base;
            }
            self.commands.push(command);
        }
    }
}

/// Drawn lists handed back (`give_back`), their room kept for the next flushes: a list grown to
/// a frame's fans each flush shows in a profile.
static SPARE_LISTS: Mutex<Vec<CommandList>> = Mutex::new(Vec::new());

/// Lists kept at most: the noted ones in flight (the GL's queues, `gles::JOBS_WAITING` and
/// `gles::BATCHED_WAITING`, and the one being batched) and the parts'.
const SPARE_LISTS_KEPT: usize = 8;

/// An empty list: a drawn one handed back, else one with `like`'s room.
pub fn spare_list(like: &CommandList) -> CommandList {
    SPARE_LISTS
        .lock()
        .unwrap()
        .pop()
        .unwrap_or_else(|| CommandList::with_room_of(like))
}

/// A list drawn: emptied and kept for `spare_list`.
pub fn give_back(mut list: CommandList) {
    if list.commands.capacity() == 0 && list.vertices.capacity() == 0 {
        return;
    }
    list.clear();
    let mut spare = SPARE_LISTS.lock().unwrap();
    if spare.len() < SPARE_LISTS_KEPT {
        spare.push(list);
    }
}

/// A command with vertices of its own, for building lists in tests (`list`).
#[cfg(test)]
#[derive(Clone)]
pub enum TestCommand {
    Fan {
        vertices: Vec<crate::render::rasteriser::Vertex>,
        state: std::sync::Arc<RenderState>,
        texture: Option<TextureNote>,
        bounds: (f32, f32, f32, f32),
    },
    Clear([usize; 4]),
}

/// The list of `commands`, in their order.
#[cfg(test)]
pub fn list(commands: impl IntoIterator<Item = TestCommand>) -> CommandList {
    let mut list = CommandList::new();
    for command in commands {
        match command {
            TestCommand::Fan {
                vertices,
                state,
                texture,
                bounds,
            } => list.push_fan(&vertices, state, texture, bounds),
            TestCommand::Clear(rect) => list.push_clear(rect),
        }
    }
    list
}

/// What the commands draw into.
#[derive(Clone, Copy, PartialEq)]
pub struct Target {
    /// The handle of the pixels (`gfx::locked_pixels`).
    pub pixels: u32,
    pub pitch: usize,
    pub width: usize,
    pub height: usize,
    pub bits: u32,
}

/// A way of drawing the commands. It draws them all, in order, before it returns: the game's
/// code may read or change the target and the textures as soon as it has. The list drawn goes
/// back to `give_back`, for the next flushes' noting.
pub trait Backend: Send {
    fn draw(&mut self, target: &Target, commands: CommandList);
}

/// The race's 3D drawn at this percent of the screen's size (`rc2k_core::gfx::render_scale`).
static RENDER_SCALE: AtomicU32 = AtomicU32::new(rc2k_core::gfx::render_scale::DEFAULT);

/// The percent of the screen's size the race's 3D is drawn at.
pub fn render_scale() -> u32 {
    RENDER_SCALE.load(Relaxed)
}

/// Sets the 3D's share (the options' load, the graphics page).
pub fn set_render_scale(percent: u32) {
    RENDER_SCALE.store(rc2k_core::gfx::render_scale::nearest(percent), Relaxed);
}

/// The share one choice on (`up`) or back.
pub fn step_render_scale(up: bool) {
    set_render_scale(rc2k_core::gfx::render_scale::step(render_scale(), up));
}

/// The percent the flush being drawn draws its 3D at: the chosen share in a race, the whole
/// screen elsewhere (a menu's 3D is drawn larger when the window shows the frame larger, see
/// `menu_high_percent`).
static FLUSH_SCALE: AtomicU32 = AtomicU32::new(100);

/// The percent of the screen's size the 3D of the flush being drawn takes.
fn flush_scale() -> u32 {
    FLUSH_SCALE.load(Relaxed)
}

/// Whether the flush being drawn is a race's.
static FLUSH_RACING: AtomicBool = AtomicBool::new(false);

/// The percent of the menus' frame the window shows it at (the frame's place in the window,
/// times the 3D's share), set by the platform; 0 for a race's frame.
static MENU_HIGH: AtomicU32 = AtomicU32::new(0);

/// Sets the size the window shows the frame at, for the menus' 3D of the next frames: the frame
/// (`frame_width` wide) is placed `placed_width` wide in the window when `menu` says it is a
/// menu's; a race's frame has no larger 3D.
pub fn set_menu_high(menu: bool, placed_width: u64, frame_width: u64) {
    let percent = if menu {
        rc2k_core::gfx::render_scale::window_share(placed_width, frame_width, render_scale())
    } else {
        0
    };
    MENU_HIGH.store(percent, Relaxed);
}

/// The percent of the frame's size the 3D of the menu flush being drawn is drawn at, when that
/// is more than the frame's own size: the menus' models then keep the window's sharpness while
/// the 2D stays the frame's pixels enlarged.
fn menu_high_percent() -> Option<u32> {
    rc2k_core::gfx::render_scale::menu_high(MENU_HIGH.load(Relaxed), FLUSH_RACING.load(Relaxed))
}

/// Whether the GPU drew 3D since the last frame's end. A menu frame with none (a fade, a list
/// of texts) goes back to the rasteriser's picture at its end, for 2D code that reads the
/// screen's memory back.
static GPU_DREW_THIS_FRAME: AtomicBool = AtomicBool::new(false);

/// Draws the commands on the backend that holds the frame; `screen` is the screen's size (the
/// rasteriser's depth buffer is kept at it), `racing` whether a race is on. A menu's 3D goes to
/// the GPU as a race's does: its 2D before and after the 3D is the canvas's written pixels, put
/// over the target at each flush.
pub fn draw(screen: (usize, usize), racing: bool, target: &Target, commands: CommandList) {
    FLUSH_SCALE.store(
        rc2k_core::gfx::render_scale::flush_share(racing, render_scale()),
        Relaxed,
    );
    FLUSH_RACING.store(racing, Relaxed);
    if target.bits == 32 {
        let mut running = backend::lock();
        if let Some(running) = running.as_mut() {
            target.require_tight_rows();
            // On the first one, the picture so far goes over as written pixels: the canvas is
            // whole.
            if !gpu_frame::set_holds_frame(true) {
                // The rasteriser's picture, written in place, unnoted.
                target.note_all_rows_written();
            }
            GPU_DREW_THIS_FRAME.store(true, Relaxed);
            running.drawing().draw(target, commands);
            return;
        }
    }
    give_frame_back(target);
    // Whatever was noted for a GPU is on the canvas before the rasteriser draws.
    gpu_frame::draw_noted_2d_on_canvas();
    software::Software { screen }.draw(target, commands);
}

/// The GPU's picture back in the canvas, if it holds the frame and something wants the true one.
pub fn bring_back(target: &Target) {
    if !gpu_frame::holds_frame() {
        return;
    }
    let began = std::time::Instant::now();
    bring_back_now(target);
    note_read_back(began);
}

/// The frames of a video being rendered, read back from the GPU one frame behind the game: the
/// frame just drawn is queued to come back, and the one queued the frame before is collected
/// (the GPU has had a whole frame of the game's time to finish it).
pub struct VideoRead {
    /// The picture queued by the last call (`None` the first time, or after a call that did not
    /// take the pipelined path).
    pub previous: Option<Vec<u8>>,
    /// Whether this frame is queued; if not the caller brings it back as `bring_back` does.
    pub started: bool,
}

/// Whether the frame ending now stays on the GPU: a race's always (`racing`), a menu's when it drew 3D or
/// kept its background on the GPU (`background`). Starts the next frame's count.
fn frame_stays_on_gpu(racing: bool) -> bool {
    let drew = GPU_DREW_THIS_FRAME.swap(false, Relaxed);
    let kept_background = background::recorded_this_frame();
    drew || kept_background || racing
}

/// The frame back for good: the rasteriser draws from here.
fn give_frame_back(target: &Target) {
    bring_back(target);
    gpu_frame::set_holds_frame(false);
}

/// A GPU backend has started and keeps textures: their changes are kept from now on (nothing
/// else asks for them).
pub(crate) fn gpu_started() {
    gpu_frame::set_started(true);
}

/// Whether a GPU backend is running: what started, not what was asked for.
pub fn gpu_running() -> bool {
    gpu_frame::started()
}

/// Whether the GPU API's device the 3D runs on is lost (`rc2k_core::gfx::device_loss`): nothing
/// more is drawn until the renderer is made again (`shell::device_lost`). The OpenGL backend
/// and the handheld's have no such device.
pub fn device_lost() -> bool {
    #[cfg(not(handheld))]
    return crate::platform::ffi::sdl_gpu::lost().is_some();
    #[cfg(handheld)]
    return false;
}

/// The window's `renderer`'s picture shown. On the 3D's own device a loss is noted here too: in a
/// page with no 3D the showing is the only thing that meets it.
#[cfg(not(handheld))]
pub fn present(renderer: crate::platform::ffi::sdl::Renderer) {
    if backend::vulkan_runs() {
        crate::platform::ffi::sdl_gpu::watching_for_loss(|| renderer.present());
    } else {
        renderer.present();
    }
}

/// The renderer that draws the 3D now, as a wish names it: OpenGL, the GPU API (on the handheld
/// its GL ES), or the software rasteriser.
pub fn running_wish() -> choice::Wish {
    if gl_running() {
        choice::Wish::Gl
    } else if gpu_running() {
        choice::Wish::GpuFirst
    } else {
        choice::Wish::Software
    }
}

impl Target {
    /// Ends the program unless the rows have no gap (`pitch` is `width * 4`): the GL and GPU
    /// backends read and write the canvas as `height` rows of `width` pixels.
    fn require_tight_rows(&self) {
        if self.pitch != self.width * 4 {
            crate::fatal::raise::end(
                "render::draw",
                crate::errors::BadInput("a 32-bit target whose rows are wider than its pixels"),
            );
        }
    }

    /// `f` on the screen's rows: for the backends, which draw while the game's code waits for
    /// the call (nothing else writes the canvas meanwhile).
    fn with_canvas<R>(&self, f: impl FnOnce(&mut [u8]) -> R) -> R {
        // SAFETY: `bytes`' promise: the backends call this on the game's thread, which waits for
        // the call, and `f` (their drawing) takes no other slice of the canvas; the slice lives
        // through `f` only, while the screen keeps its pixels.
        f(unsafe { self.bytes() })
    }

    /// The rows written through the pixels' handle since the last call (`PoolBytes::
    /// take_written_rows`), one flag a row; `None` when the pixels do not note them at the
    /// target's pitch.
    pub fn take_written_rows(&self) -> Option<Vec<bool>> {
        crate::gfx::locked_pixels::bytes_of(self.pixels)?.take_written_rows(self.pitch)
    }

    /// Every row noted as written, after a write in place (`bytes`, `pixels`).
    pub fn note_all_rows_written(&self) {
        if let Some(held) = crate::gfx::locked_pixels::bytes_of(self.pixels) {
            held.note_all_rows_written();
        }
    }

    /// The screen's rows as bytes.
    ///
    /// # Safety
    /// Nothing else may touch them while the slice lives: no other thread, no read or write
    /// through the pixels' handle (`gfx::locked_pixels`), no second slice from `bytes` or
    /// `pixels`; and the screen keeps its pixels meanwhile (the slice is not bound to them).
    pub unsafe fn bytes<'a>(&self) -> &'a mut [u8] {
        let len = self.pitch * self.height;
        let held = crate::gfx::locked_pixels::bytes_of(self.pixels).unwrap_or_else(|| {
            crate::fatal::raise::end(
                "the screen's pixels",
                crate::errors::BadInput("a screen with no pixels"),
            )
        });
        if len > held.len() {
            crate::fatal::raise::end(
                "the screen's pixels",
                crate::errors::BadInput("the screen's rows past its pixels"),
            );
        }
        // SAFETY: the pixels' bytes, `len` of them (checked above), alive as long as the screen
        // keeps them (`held` is dropped here; the screen's own handle keeps the block, the
        // caller's promise), and touched by nothing else while the slice lives (the same).
        unsafe { std::slice::from_raw_parts_mut(held.as_mut_ptr(), len) }
    }

    /// The screen's pixels for the rasteriser, rows `pitch / 4` pixels apart: its bytes
    /// (`bytes`) as 32-bit pixels. A target that is not 32 bits a pixel, not aligned to its
    /// pixels, or whose pitch is not whole pixels, ends the program.
    ///
    /// # Safety
    /// As `bytes`.
    pub unsafe fn pixels<'a>(&self) -> &'a mut [u32] {
        let size = (self.bits / 8) as usize;
        // SAFETY: the caller's promise.
        let bytes = unsafe { self.bytes() };
        let at = bytes.as_mut_ptr();
        assert!(
            size == 4 && (at as usize).is_multiple_of(size) && self.pitch.is_multiple_of(size),
            "the screen's pixels not whole aligned pixels"
        );
        let len = bytes.len() / size;
        // SAFETY: the same bytes (borrowed for 'a with them), aligned and whole pixels (checked
        // above); every bit pattern is a pixel.
        unsafe { std::slice::from_raw_parts_mut(at.cast(), len) }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, CommandList, RenderState, TestCommand, TextureId, TextureMap, list};
    use rc2k_core::draw_calls::render_state::{STATES, StateWords};
    use rc2k_core::scene::render_states::{ALPHA_BLEND_ENABLE, Z_WRITE_ENABLE};

    /// The fans of a list: each one's states' words, its corners' colours and whether it has a
    /// texture.
    fn fans(of: &CommandList) -> Vec<(StateWords, Vec<u32>, bool)> {
        of.commands
            .iter()
            .filter_map(|command| match command {
                Command::Fan {
                    vertices,
                    state,
                    texture,
                    ..
                } => Some((
                    *state.words(),
                    of.vertices[vertices.range()].iter().map(|v| v[4]).collect(),
                    texture.is_some(),
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_see_through_thing_writes_its_depth_in_place_and_its_colours_after() {
        use rc2k_core::draw_calls::see_through::{faded_states, whole_depth_only};
        use rc2k_core::scene::render_states::{DEST_BLEND, SRC_BLEND};
        let mut words: StateWords = [0; STATES];
        words[ALPHA_BLEND_ENABLE as usize] = 1;
        words[SRC_BLEND as usize] = 5;
        words[DEST_BLEND as usize] = 6;
        words[Z_WRITE_ENABLE as usize] = 1;
        let state = std::sync::Arc::new(RenderState::new(words));
        let fan = |colour: u32| TestCommand::Fan {
            vertices: vec![[0, 0, 0, 0, colour, 0, 0, 0]; 3],
            state: std::sync::Arc::clone(&state),
            texture: None,
            bounds: (0.0, 0.0, 0.0, 0.0),
        };
        // What was there before, a face of the thing and its glass.
        let noted = || list([fan(0xFF00_0001), fan(0xFF00_0002), fan(0x6000_0003)]);
        let faded = faded_states(&words, 0x80);

        let mut solid = noted();
        solid.see_through(1, 0x80, true);
        assert_eq!(
            fans(&solid),
            [
                (words, vec![0xFF00_0001; 3], false),
                (whole_depth_only(&words), vec![0xFF00_0002; 3], false),
                // The glass hides nothing: its place is kept by a fan of no corners.
                (whole_depth_only(&words), vec![], false),
                (faded, vec![0x8000_0002; 3], false),
                (faded, vec![0x3000_0003; 3], false),
            ]
        );

        let mut flat = noted();
        flat.see_through(1, 0x80, false);
        assert_eq!(
            fans(&flat),
            [
                (words, vec![0xFF00_0001; 3], false),
                (faded, vec![0x8000_0002; 3], false),
                (faded, vec![0x3000_0003; 3], false),
            ]
        );
    }

    /// A scene of `count` commands as the game notes them: fans of 3 to 12 corners (most past
    /// six), runs of shared states, textures and clears between, from a fixed seed.
    fn scene(count: usize) -> Vec<TestCommand> {
        let mut state = 0x2468_ACE1u32;
        let mut next = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state
        };
        let mut state = std::sync::Arc::new(RenderState::new([0; STATES]));
        (0..count)
            .map(|n| {
                if next() % 29 == 0 {
                    return TestCommand::Clear([n, n + 1, n + 40, n + 30]);
                }
                if next() % 7 == 0 {
                    let mut changed: StateWords = *state.words();
                    changed[ALPHA_BLEND_ENABLE as usize] = next() % 2;
                    changed[Z_WRITE_ENABLE as usize] = next() % 2;
                    state = std::sync::Arc::new(RenderState::new(changed));
                }
                let corners = 3 + (next() % 10) as usize;
                let vertices = (0..corners)
                    .map(|_| {
                        let mut v = [0u32; 8];
                        v[0] = ((next() % 640) as f32).to_bits();
                        v[1] = ((next() % 480) as f32).to_bits();
                        v[2] = (next() as f32 / u32::MAX as f32).to_bits();
                        v[3] = 1.0f32.to_bits();
                        for d in &mut v[4..] {
                            *d = next();
                        }
                        v
                    })
                    .collect();
                let texture = (next() % 3 == 0).then(|| super::TextureNote {
                    pixels: TextureId {
                        surface: next() % 4,
                        serial: 0,
                    },
                    len: 4,
                    width: 1,
                    height: 1,
                    pitch: 4,
                    bytes: 4,
                    masks: [0xFF_0000, 0xFF00, 0xFF, 0xFF00_0000],
                });
                TestCommand::Fan {
                    vertices,
                    state: std::sync::Arc::clone(&state),
                    texture,
                    bounds: (0.0, 0.0, 640.0, 480.0),
                }
            })
            .collect()
    }

    /// Whether `noted` reads back as `scene`, command by command: each fan its own vertices in
    /// order, its states (the same shared ones), texture and bounds.
    fn reads_back_as(noted: &CommandList, scene: &[TestCommand]) {
        assert_eq!(noted.len(), scene.len());
        for (n, (got, want)) in noted.commands.iter().zip(scene).enumerate() {
            match (got, want) {
                (
                    Command::Fan {
                        vertices,
                        state,
                        texture,
                        bounds,
                    },
                    TestCommand::Fan {
                        vertices: want_vertices,
                        state: want_state,
                        texture: want_texture,
                        bounds: want_bounds,
                    },
                ) => {
                    // The noted depth is the one the renderers compare, not the game's.
                    let want: Vec<_> = want_vertices
                        .iter()
                        .map(|v| {
                            let mut v = *v;
                            v[2] = rc2k_core::draw_calls::depth::nearness(f32::from_bits(v[2]))
                                .to_bits();
                            v
                        })
                        .collect();
                    assert_eq!(noted.fan_vertices(*vertices), &want[..], "{n}");
                    assert!(std::sync::Arc::ptr_eq(state, want_state), "{n}");
                    assert_eq!(
                        texture.map(|t| t.pixels),
                        want_texture.map(|t| t.pixels),
                        "{n}"
                    );
                    assert_eq!(bounds, want_bounds, "{n}");
                }
                (Command::Clear(got), TestCommand::Clear(want)) => assert_eq!(got, want, "{n}"),
                _ => panic!("command {n} of another kind"),
            }
        }
    }

    /// A scene noted in one list and the same scene noted by parts and joined in their order
    /// (`draw_calls::fans::noted::put_noted`) read back as the scene, and give the same batches, plain and
    /// with second passes joined: the fans' vertices in their list draw what each fan's own did.
    #[test]
    fn a_scene_noted_whole_or_by_parts_reads_back_and_batches_the_same() {
        let scene = scene(600);
        let whole = list(scene.iter().cloned());
        reads_back_as(&whole, &scene);
        let mut joined = CommandList::new();
        let mut rest = &scene[..];
        for cut in [0, 1, 150, 7, 200] {
            let (part, after) = rest.split_at(cut.min(rest.len()));
            let mut part = list(part.iter().cloned());
            joined.append(&mut part);
            assert!(part.is_empty() && part.vertices.is_empty());
            rest = after;
        }
        joined.append(&mut list(rest.iter().cloned()));
        reads_back_as(&joined, &scene);
        assert_eq!(joined.vertices, whole.vertices);
        // The textures read, each once, in the order the fans first read them, whole or joined.
        let mut first_read: Vec<TextureId> = Vec::new();
        for c in &scene {
            if let TestCommand::Fan {
                texture: Some(t), ..
            } = c
                && !first_read.contains(&t.pixels)
            {
                first_read.push(t.pixels);
            }
        }
        let ids =
            |l: &CommandList| -> Vec<TextureId> { l.textures().iter().map(|t| t.pixels).collect() };
        assert_eq!(ids(&whole), first_read);
        assert_eq!(ids(&joined), first_read);
        assert!(first_read.len() > 1 && whole.reads_texture(first_read[1]));
        assert!(!whole.reads_texture(TextureId {
            surface: 9,
            serial: 0
        }));
        let mut cleared = list(scene.iter().cloned());
        cleared.clear();
        assert!(cleared.textures().is_empty());
        let opaque = |t: &super::TextureNote| t.pixels.surface == 1;
        for opaque in [None, Some(&opaque as &dyn Fn(&super::TextureNote) -> bool)] {
            let a = super::batches::Batches::of(&whole, 640, 480, opaque);
            let b = super::batches::Batches::of(&joined, 640, 480, opaque);
            assert_eq!(a.vertices, b.vertices);
            assert_eq!(a.batches, b.batches);
            assert_eq!(a.seconds, b.seconds);
            assert!(a.batches.len() > 1 && a.vertices.len() > 3 * 600);
        }
    }

    /// Every id of a grid of surfaces and serials is found again under its own value, and
    /// the same hashes as a std map's lookups give the same answers.
    #[test]
    fn texture_map_finds_each_id() {
        let mut map = TextureMap::default();
        let mut reference = std::collections::HashMap::new();
        for surface in 0..0x140u32 {
            for serial in 0..8u32 {
                let id = TextureId { surface, serial };
                map.insert(id, surface * 8 + serial);
                reference.insert(id, surface * 8 + serial);
            }
        }
        assert_eq!(map.len(), reference.len());
        for (id, value) in &reference {
            assert_eq!(map.get(id), Some(value));
        }
        assert_eq!(
            map.get(&TextureId {
                surface: 0x140,
                serial: 0
            }),
            None
        );
    }
}
