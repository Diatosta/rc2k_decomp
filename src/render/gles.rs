//! The OpenGL backend. On the handheld it is the GPU backend: OpenGL ES 3 through the system's
//! `libmali` (no Vulkan driver there, and SDL has no display for it), drawing to `/dev/fb0`
//! through its EGL. On a PC it is the one after the GPU API in the default order, for machines
//! without Vulkan, Direct3D 12 or Metal: an OpenGL 3.3 core context on an SDL window that
//! is shown in place of the game's own, drawing into its own target, which each frame's end puts
//! on that window as the handheld puts it on its panel (the shaders are the handheld's, under desktop GLSL's version line,
//! `Gles::compile_shader`). The same frame
//! as `gpu`'s: `batches`' lists, and before each part's 3D the retained background, the canvas's
//! written pixels and the 2D quads (`layer2d`) put over the target. The GL's own thread holds
//! the context and does the driver's work (a quarter of a frame's time on this processor); the
//! game's thread hands it copies, by channel, and goes on. They pass a batching thread on the
//! way (`gl_batching`), which makes each part's batches while the GL draws the part before.
//! The calls into the library are `ffi::gl`'s.

mod big_pictures;
mod depth;
mod draw;
mod layer2d;
mod mirror;
mod multisample;
mod pipeline_change;
mod present;
mod programs;
mod sources;
mod targets;
mod textures;
mod thread;

use self::multisample::Through;
use self::sources::*;
pub use self::thread::Front;
#[cfg(handheld)]
pub use self::thread::start_if_wanted;
use self::thread::*;
#[cfg(not(handheld))]
pub use self::thread::{publish_window_size, start_on_window, stop, window};

use super::batches::{
    ArrayClass, Batch, Batches, NO_TEXTURE, PassKind, PipelineKey, PixelValues, SAMPLER_COUNT,
    ShaderKind,
};
use super::canvas_rows;
use super::dev::gpu_cut::Cuts;
use super::gl_batching::{Batched, Job, MirrorStep, Part, Picture, Written};
use super::{CommandList, Target, TextureNote};
use crate::gfx::draw2d::quads;
use crate::platform::ffi::gl::Gles;
use crate::program_log::log;
use rc2k_core::draw_calls::pixel::BlendFactor;
use rc2k_core::draw_calls::pixel::{Comparison, Mixing, ShaderBlend};
use rc2k_core::gfx::scaled_frame::{
    self, Filter, FrameSize, HighFrame, ScaledFrame, Slot, SmallFrame, Step, Surface,
};
use rc2k_core::gfx::texture_levels;
use std::collections::HashMap;
use std::ffi::CStr;
use std::sync::mpsc::{Receiver, SyncSender, channel, sync_channel};

/// The extension that lets a fragment shader read what the target holds (`gl_LastFragColorARM`).
const SHADER_FRAMEBUFFER_FETCH: &[u8] = b"GL_ARM_shader_framebuffer_fetch";
/// The one for the depth (`gl_LastFragDepthARM`): the same shaders read it.
const SHADER_FRAMEBUFFER_FETCH_DEPTH: &[u8] = b"GL_ARM_shader_framebuffer_fetch_depth_stencil";
const TEXTURE_2D: u32 = 0x0DE1;
const TEXTURE0: u32 = 0x84C0;
const TEXTURE_2D_ARRAY: u32 = 0x8C1A;
const READ_FRAMEBUFFER: u32 = 0x8CA8;
const DRAW_FRAMEBUFFER: u32 = 0x8CA9;
const UNSIGNED_SHORT: u32 = 0x1403;
const UNSIGNED_BYTE: u32 = 0x1401;
const FRAMEBUFFER: u32 = 0x8D40;
const ARRAY_BUFFER: u32 = 0x8892;
const DEPTH_TEST: u32 = 0x0B71;
const BLEND: u32 = 0x0BE2;
const SRC_COLOUR: u32 = 0x0300;
const ONE_MINUS_SRC_COLOUR: u32 = 0x0301;
const SRC_ALPHA: u32 = 0x0302;
const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const DST_ALPHA: u32 = 0x0304;
const ONE_MINUS_DST_ALPHA: u32 = 0x0305;
const DST_COLOUR: u32 = 0x0306;
const ONE_MINUS_DST_COLOUR: u32 = 0x0307;
const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const CULL_FACE: u32 = 0x0B44;
const SCISSOR_TEST: u32 = 0x0C11;
const TRIANGLES: u32 = 4;
const COLOUR_BIT: u32 = 0x4000;

/// The panel.
pub const PANEL: (i32, i32) = (720, 480);

#[derive(Clone)]
struct Quad {
    program: u32,
    flip: i32,
    /// Where a picture of another shape goes in the window (`FIT_VS`), and whether the rest is
    /// black; -1 in a quad that has none.
    fit: i32,
    bars: i32,
    /// The wash's sampler and whether there is one (`FIT_VS`'s quads); -1 in the others.
    wash: i32,
    has_wash: i32,
}

/// A picture's place in the window it is shown on.
#[derive(Clone, Copy)]
struct Placement {
    /// Left, top, width and height as fractions of the window.
    fit: [f32; 4],
    /// The window's rest is black: a race's frame (a menu's side space has its edge colours).
    bars: bool,
    /// The picture is shown with no filter.
    sharp: bool,
}

struct Locations {
    size: i32,
    /// What is painted over the first pass's picture (0 none, 1 as painted, 2 a tint as specks)
    /// and its two textures' units are fixed (`PAINT_UNITS`).
    paint: i32,
    first: ValueLocations,
    second: ValueLocations,
}

/// One of the scene's programs, and what its uniforms were last given: they are the
/// program's own and stay with it from flush to flush.
struct SceneProgram {
    name: u32,
    locations: Locations,
    size: Option<(i32, i32)>,
    first: Option<PixelValues>,
    second: Option<PixelValues>,
    /// The `paint` uniform as last given.
    paint: i32,
}

/// A pass with no alpha test, no texture and no fog: the base the kinds below change.
const PLAIN_PASS: PassKind = PassKind {
    alpha_test: None,
    mixing: Mixing::Modulate,
    textured: false,
    texel_alpha: false,
    fog: false,
};

/// A pass fogged.
const FOGGED: PassKind = PassKind {
    fog: true,
    ..PLAIN_PASS
};

/// A pass with a texture, mixed with the colour by product.
const TEXTURED: PassKind = PassKind {
    mixing: Mixing::Product,
    textured: true,
    ..PLAIN_PASS
};

/// A pass with a texture, mixed with the colour by product, and fogged.
const TEXTURED_FOGGED: PassKind = PassKind {
    fog: true,
    ..TEXTURED
};

/// A kind of one pass.
const fn alone(first: PassKind) -> ShaderKind {
    ShaderKind {
        first,
        second: None,
        first_blend: None,
        second_adds: false,
    }
}

/// The kinds of batch the game draws (menus, stages in every weather, replays), whose
/// programs are made when the renderer starts. A kind not listed still draws: its program is
/// made when first met, and the log says which it was.
const KINDS_AT_START: [ShaderKind; 9] = [
    alone(PLAIN_PASS),
    alone(PassKind {
        alpha_test: Some(Comparison::Greater),
        ..PLAIN_PASS
    }),
    alone(FOGGED),
    alone(TEXTURED),
    alone(TEXTURED_FOGGED),
    alone(PassKind {
        alpha_test: Some(Comparison::Greater),
        ..TEXTURED
    }),
    alone(PassKind {
        alpha_test: Some(Comparison::Greater),
        ..TEXTURED_FOGGED
    }),
    alone(PassKind {
        alpha_test: Some(Comparison::Greater),
        mixing: Mixing::Modulate,
        textured: true,
        texel_alpha: true,
        fog: false,
    }),
    ShaderKind {
        first: TEXTURED_FOGGED,
        second: Some(PassKind {
            alpha_test: Some(Comparison::Greater),
            ..TEXTURED_FOGGED
        }),
        first_blend: None,
        second_adds: false,
    },
];

/// A cut-out pass: textured, fogged, its alpha test keeping what is above nothing.
const CUT_OUT: PassKind = PassKind {
    alpha_test: Some(Comparison::Greater),
    ..TEXTURED_FOGGED
};

/// The kinds of a cut-out with a second pass over it, made when the renderer starts where the
/// shaders read the target (`reads_target_of`): the second pass blends by its alpha, or adds.
const KINDS_READING_THE_TARGET: [ShaderKind; 2] = [
    ShaderKind {
        first: CUT_OUT,
        second: Some(CUT_OUT),
        first_blend: Some(ShaderBlend::ByAlpha),
        second_adds: false,
    },
    ShaderKind {
        first: CUT_OUT,
        second: Some(CUT_OUT),
        first_blend: Some(ShaderBlend::ByAlpha),
        second_adds: true,
    },
];

/// Where a pass's `PixelValues` go.
#[derive(Default, Clone)]
struct ValueLocations {
    fog_colour: i32,
    alpha_reference: i32,
    window: i32,
}

/// The sizes whose textures one draw can read together: a stage's are all one of these.
/// A texture of another size has an array of its own, drawn alone.
const MAIN_SIZES: [(usize, usize); 2] = [(128, 128), (256, 256)];

/// The units the painted layer's colour and cover are bound on.
const PAINT_UNITS: [u32; 2] = [4, 5];

/// What the `paint` uniform says is drawn over a big picture: nothing, what the game painted as it
/// is, or a tint (the mud on a car) as specks.
const PAINT_NONE: i32 = 0;
const PAINT_AS_PAINTED: i32 = 1;
const PAINT_TINT: i32 = 2;

/// Layers a new array has room for; it doubles when full.
const FIRST_LAYERS: i32 = 16;

/// How many the two arrays every scene reads have. Where the pictures are kept, room for a whole
/// stage's: growing in a race sends them all again, which is seen as a halt.
const MAIN_LAYERS: i32 = if KEEPS_PICTURES { 128 } else { FIRST_LAYERS };

/// The textures of one size, each a layer of one GL texture array: batches that differ only
/// in their textures are then one draw (`Batches::of_layered`), the driver's cost per draw
/// being most of the GL thread's.
struct TextureArray {
    name: u32,
    capacity: i32,
    /// Layers below it have been handed out.
    next: i32,
    /// Layers handed out and given back.
    free: Vec<i32>,
    /// Whether the smaller levels are allocated (and kept for each uploaded layer): only once a
    /// batch asks for mipmapping, so a game that never does pays no memory for them.
    levelled: bool,
}

/// Which bound array of a pass's two a texture of `size` is read from.
fn unit_of(size: (usize, usize)) -> u16 {
    u16::from(size == MAIN_SIZES[1])
}

struct CachedTexture {
    /// Its layer of its size's `TextureArray`.
    layer: i32,
    width: usize,
    height: usize,
    /// Its picture as it was brought up, where one is kept (`KEEPS_PICTURES`).
    picture: Option<Vec<u8>>,
}

/// Whether the arrays are only ever filled from the game's pictures: these are then kept, to be sent
/// again when an array grows, and the smaller levels are there from the start. Elsewhere the GPU
/// copies the old array's layers into the bigger one and makes the levels of all of them at once.
/// On a phone's kind of GPU (seen on an Adreno 650) that left every layer with the same picture, so
/// that the whole race wore one page from the moment an array grew.
const KEEPS_PICTURES: bool = cfg!(phone);

pub struct Gpu {
    gl: Gles,
    /// The scene's shaders read the target, so that the batches join a second pass to a first
    /// pass with an alpha (`reads_target_of`).
    reads_target: bool,
    /// The diagnostic cuts in force for the flush being drawn (the live set, read once per
    /// flush), none unless asked for.
    cuts: Cuts,
    /// The scene's programs made so far.
    programs: Vec<SceneProgram>,
    /// Which of `programs` draws a kind under the shader cuts of the given bits: made on
    /// first use.
    program_numbers: HashMap<(u32, ShaderKind), usize>,
    overlay: Quad,
    canvas_quad: Quad,
    target_quad: Quad,
    /// The frame's picture with a menu's larger 3D (`MERGE_FS`).
    merge_quad: Quad,
    vertices: u32,
    /// The vertices' second passes (`Batches::seconds`).
    seconds: u32,
    /// The vertices' passes' arrays and layers (`Batches::vertex_textures`).
    layers: u32,
    /// For copying an array's layers into a bigger one.
    copy_framebuffer: u32,
    arrays: HashMap<(usize, usize), TextureArray>,
    /// The textures with a big picture (`big_pictures`), by id.
    bigs: super::TextureMap<big_pictures::BigState>,
    /// The parts drawn so far: what the big pictures' last use is counted in.
    flushes: u64,
    /// The arrays hold their smaller levels (from the first batch that asked for them on).
    mip_levels: bool,
    empty_array: u32,
    /// The vertex layers' buffers, kept between flushes.
    layer_scratch: draw::LayerScratch,
    /// The menu's wash texture (its size and number), once one has been sent.
    wash: Option<(u32, (i32, i32))>,
    scene_array: u32,
    samplers: [u32; SAMPLER_COUNT],
    framebuffer: u32,
    colour: u32,
    depth: u32,
    /// How the depth buffers of all the targets hold their depths.
    depth_form: depth::DepthForm,
    /// The target a 3D drawn smaller than the screen goes into (`render_scale`): the screen's
    /// size, the picture in its bottom-left corner; made when first needed.
    small: Option<SmallTarget>,
    /// The targets of a menu's larger 3D, made when first needed.
    high: Option<HighTarget>,
    /// Which of its `colour` holds the frame in progress, once a part of the frame has drawn 3D
    /// there.
    frame_high: Option<usize>,
    /// The canvas's textures, taken in turn: a flush's rows go into the one after the last
    /// flush's, so an upload never waits for the GPU to finish a frame still reading its texture.
    canvases: [CanvasTexture; CANVAS_TEXTURES],
    /// The one of `canvases` the last upload went into.
    canvas_now: usize,
    /// The 2D layer's atlas, program and background (`layer2d`).
    layer2d: layer2d::Layer2d,
    width: i32,
    height: i32,
    depth_is_new: bool,
    /// The programs of the start are made: one made from here on holds a frame up.
    set_up_done: bool,
    textures: super::TextureMap<CachedTexture>,
    /// The rear-view mirror's picture (`mirror`), once a frame asked for it.
    mirror: Option<mirror::MirrorLayers>,
    /// The program that stretches the frame into it.
    stretch: Option<Quad>,
    /// The program that copies the frame's picture into a multisampled target, once a draw
    /// asked for it.
    copy: Option<Quad>,
    /// The program that enlarges a smaller 3D with sharp scaling, once a frame asked for it.
    sharp: Option<Quad>,
    /// The multisampled targets (`multisample`) and the anisotropy the samplers were set to.
    multisampled: multisample::MultisampledTargets,
    anisotropy: u32,
}

/// The targets of a menu's 3D drawn larger than the menu's frame, so that it is sharp on a window
/// larger than the frame (`render::menu_high_percent`).
struct HighTarget {
    /// The picture of the frame with the 3D drawn so far, one of them being drawn into while the
    /// other is read (`Gles::frame_high`); both with `depth`.
    framebuffer: [u32; 2],
    colour: [u32; 2],
    depth: u32,
    /// The frame's colour as it was right after the 3D was drawn into it (`MERGE_FS`).
    kept_framebuffer: u32,
    kept: u32,
    /// The size of the larger ones.
    size: (i32, i32),
    /// The size of `kept`.
    kept_size: (i32, i32),
    depth_is_new: bool,
}

/// The frame buffer object of a 3D drawn smaller, and the size it was made at.
struct SmallTarget {
    framebuffer: u32,
    colour: u32,
    depth: u32,
    size: (i32, i32),
    depth_is_new: bool,
}

/// How many textures the canvas's uploads take turns in: more than the frames the GPU may
/// still have to draw when the next one's rows arrive.
const CANVAS_TEXTURES: usize = 4;

/// One of the canvas's textures, and the size it was made at.
#[derive(Clone, Copy, Default)]
struct CanvasTexture {
    texture: u32,
    size: (i32, i32),
}

/// Whether this is a phone whose 3D goes on the software rasteriser: never where this renderer
/// stands in for the GPU one (the handheld).
#[cfg(handheld)]
pub fn software_phone() -> bool {
    false
}

/// Whether the GL is to be tried: unless `--renderer software` or `RC2K_RENDERER=software` (on a
/// PC also not when another renderer is the only one asked for).
pub fn wanted() -> bool {
    #[cfg(handheld)]
    return super::choice::gpu_wanted();
    #[cfg(not(handheld))]
    super::choice::gl_wanted()
}

impl Gpu {
    fn new(open: impl FnOnce() -> Result<Gles, Failed>) -> Result<Gpu, Failed> {
        let gl = open()?;
        log(&format!("render: the GL is {}", gl.version()));
        if super::choice::forced_failure(FAILURE_STEP) {
            return Err(("made to fail".into(), gl.close_after_failure()));
        }
        if let Some(line) = Cuts::start_from_env() {
            log(&line);
        }
        let reads_target = Self::reads_target_of(&gl);
        let mut gpu = Gpu {
            reads_target,
            cuts: Cuts::default(),
            programs: Vec::new(),
            program_numbers: HashMap::new(),
            overlay: Quad {
                program: 0,
                flip: 0,
                fit: -1,
                bars: -1,
                wash: -1,
                has_wash: -1,
            },
            canvas_quad: Quad {
                program: 0,
                flip: 0,
                fit: -1,
                bars: -1,
                wash: -1,
                has_wash: -1,
            },
            target_quad: Quad {
                program: 0,
                flip: 0,
                fit: -1,
                bars: -1,
                wash: -1,
                has_wash: -1,
            },
            merge_quad: Quad {
                program: 0,
                flip: 0,
                fit: -1,
                bars: -1,
                wash: -1,
                has_wash: -1,
            },
            vertices: 0,
            seconds: 0,
            layers: 0,
            copy_framebuffer: 0,
            arrays: HashMap::new(),
            bigs: Default::default(),
            flushes: 0,
            mip_levels: KEEPS_PICTURES,
            empty_array: 0,
            layer_scratch: draw::LayerScratch::default(),
            wash: None,
            scene_array: 0,
            samplers: [0; SAMPLER_COUNT],
            framebuffer: 0,
            small: None,
            high: None,
            frame_high: None,
            colour: 0,
            depth: 0,
            depth_form: depth::DepthForm::of(&gl),
            canvases: [CanvasTexture::default(); CANVAS_TEXTURES],
            canvas_now: 0,
            layer2d: Default::default(),
            width: 0,
            height: 0,
            depth_is_new: true,
            set_up_done: false,
            textures: Default::default(),
            mirror: None,
            stretch: None,
            copy: None,
            sharp: None,
            multisampled: Default::default(),
            anisotropy: 1,
            gl,
        };
        if let Err(why) = gpu.set_up() {
            return Err((why, gpu.gl.close_after_failure()));
        }
        gpu.set_up_done = true;
        gpu.note_sampling_limits();
        Ok(gpu)
    }

    /// Whether the scene's shaders read what the target holds (the batches then join a second
    /// pass to a first pass with an alpha of its own): a mobile GL that has the extension for
    /// it. The log says which way the passes are drawn.
    fn reads_target_of(gl: &Gles) -> bool {
        let reads = !gl.is_desktop()
            && gl.has_extension(&[SHADER_FRAMEBUFFER_FETCH])
            && gl.has_extension(&[SHADER_FRAMEBUFFER_FETCH_DEPTH]);
        log(&format!(
            "render: a second pass over a first pass with an alpha is {}",
            if reads {
                "drawn in the first pass's draw (the shader reads the target: \
                 GL_ARM_shader_framebuffer_fetch and its depth)"
            } else {
                "drawn as a draw of its own (the GL cannot read the target's colour and depth in a shader)"
            }
        ));
        reads
    }

    fn set_up(&mut self) -> Result<(), String> {
        // Made now, so that no frame that needs one waits for the compiler.
        let started = std::time::Instant::now();
        let target_kinds = if self.reads_target {
            KINDS_READING_THE_TARGET.as_slice()
        } else {
            &[]
        };
        for &kind in KINDS_AT_START.iter().chain(target_kinds) {
            self.program_number(Cuts::default(), kind)?;
        }
        log(&format!(
            "render: {} scene programs made for the kinds of batch in {:.0} ms",
            KINDS_AT_START.len() + target_kinds.len(),
            started.elapsed().as_secs_f64() * 1000.0
        ));
        self.overlay = self.quad(QUAD_VS, OVERLAY_FS)?;
        self.canvas_quad = self.quad(FIT_VS, CANVAS_FS)?;
        self.target_quad = self.quad(FIT_VS, TARGET_FS)?;
        self.merge_quad = self.quad(FIT_VS, MERGE_FS)?;
        // The merge reads the frame's picture on unit 0, the wash on 1, the kept one on 2 and the
        // larger 3D on 3.
        self.gl.use_program(self.merge_quad.program);
        self.gl
            .uniform_1i(self.uniform(self.merge_quad.program, "kept"), 2);
        self.gl
            .uniform_1i(self.uniform(self.merge_quad.program, "high"), 3);
        let gl = &self.gl;
        // The attribute layout is `batches::Vertex`'s eight dwords.
        self.empty_array = gl.gen_vertex_array();
        self.scene_array = gl.gen_vertex_array();
        self.vertices = gl.gen_buffer();
        self.seconds = gl.gen_buffer();
        self.layers = gl.gen_buffer();
        gl.bind_vertex_array(self.scene_array);
        gl.bind_buffer(ARRAY_BUFFER, self.vertices);
        for (n, count, kind, normal, offset) in [
            (0u32, 4, 0x1406u32, false, 0usize),
            (1, 4, UNSIGNED_BYTE, true, 16),
            (2, 4, UNSIGNED_BYTE, true, 20),
            (3, 2, 0x1406, false, 24),
        ] {
            gl.attribute(n, count, kind, normal, 32, offset);
        }
        // The second passes' colour, specular and texture place: `Batches::seconds`.
        gl.bind_buffer(ARRAY_BUFFER, self.seconds);
        for (n, count, kind, normal, offset) in [
            (4u32, 4, UNSIGNED_BYTE, true, 0usize),
            (5, 4, UNSIGNED_BYTE, true, 4),
            (6, 2, 0x1406, false, 8),
        ] {
            gl.attribute(n, count, kind, normal, 16, offset);
        }
        // Each pass's array (of its two) and layer, as four numbers.
        gl.bind_buffer(ARRAY_BUFFER, self.layers);
        gl.attribute(7, 4, UNSIGNED_SHORT, false, 8, 0);
        self.samplers = gl.gen_samplers();
        self.set_filters();
        self.framebuffer = gl.gen_framebuffer();
        self.colour = gl.gen_texture();
        for canvas in &mut self.canvases {
            canvas.texture = gl.gen_texture();
        }
        self.depth = gl.gen_renderbuffer();
        self.copy_framebuffer = gl.gen_framebuffer();
        self.layer2d = self.make_layer2d()?;
        let gl = &self.gl;
        gl.front_face(0x0900); // the shown ones are clockwise on the screen
        // Made now: a draw binds both whichever it reads.
        for size in MAIN_SIZES {
            let array = self.make_array(size, MAIN_LAYERS);
            self.arrays.insert(size, array);
        }
        Ok(())
    }
}

/// A pass's values into `at` of the program in use, each only when it differs from what the
/// program holds (`held`, which then holds them): the batches differ in one or two.
fn set_values(gl: &Gles, at: &ValueLocations, held: &mut Option<PixelValues>, v: &PixelValues) {
    let was = held.as_ref();
    if was.is_none_or(|w| w.fog_colour != v.fog_colour) {
        gl.uniform_4fv(at.fog_colour, &v.fog_colour);
    }
    if was.is_none_or(|w| w.alpha_reference != v.alpha_reference) {
        gl.uniform_1f(at.alpha_reference, v.alpha_reference);
    }
    if was.is_none_or(|w| w.window != v.window) {
        gl.uniform_4fv(at.window, &v.window);
    }
    *held = Some(*v);
}

/// Logs a step of the GL thread's that took long (the first 300 times): which, how long and how
/// many bytes it sent, to find what makes a frame run over.
fn note_if_slow(what: &str, since: std::time::Instant, bytes: usize) {
    static LOGGED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let took = since.elapsed();
    if took.as_micros() > 4000 && LOGGED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 300 {
        log(&format!(
            "render: GL step slow: {what} took {:.1} ms for {} KB",
            took.as_secs_f64() * 1000.0,
            bytes / 1024
        ));
    }
}

/// GL's `SRC_ALPHA_SATURATE` blend factor.
const GL_SRC_ALPHA_SATURATE: u32 = 0x0308;

fn blend_factor(factor: BlendFactor) -> u32 {
    // As the rasteriser's `factor`.
    match factor {
        BlendFactor::Zero => 0,
        BlendFactor::SourceColour => SRC_COLOUR,
        BlendFactor::OneMinusSourceColour => ONE_MINUS_SRC_COLOUR,
        BlendFactor::SourceAlpha => SRC_ALPHA,
        BlendFactor::OneMinusSourceAlpha => ONE_MINUS_SRC_ALPHA,
        BlendFactor::TargetAlpha => DST_ALPHA,
        BlendFactor::OneMinusTargetAlpha => ONE_MINUS_DST_ALPHA,
        BlendFactor::TargetColour => DST_COLOUR,
        BlendFactor::OneMinusTargetColour => ONE_MINUS_DST_COLOUR,
        BlendFactor::SourceAlphaSaturate => GL_SRC_ALPHA_SATURATE,
        BlendFactor::One => 1,
    }
}
