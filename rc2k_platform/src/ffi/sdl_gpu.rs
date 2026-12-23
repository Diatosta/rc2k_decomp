#![allow(unsafe_code)]
//! SDL3's GPU API (`SDL_GPU*`; Vulkan on the PC, Metal on macOS), the only place that calls it. The objects are
//! small `Copy` handles (a raw pointer kept private, `NONE` for "not made yet"); making and
//! releasing them is explicit, on `Device`, and the caller releases each once and stops using
//! it, as it would the SDL calls. Nothing here keeps a count or checks a handle against the
//! device: what the wrappers do check is what Rust memory is read or written, which is that a
//! slice is at least as long as the call needs and that a copy stays inside the transfer buffer,
//! the buffer or the texture it names, and a draw inside the vertex buffer (their sizes are kept
//! in the handles; a call past one panics with the reason). Errors are SDL's own text.
//!
//! The handles are used under `Gpu`'s lock, one thread at a time, as SDL asks: `unsafe impl
//! Send` on each, for that reason. The wrappers on the per-draw path are `#[inline]`.

use rc2k_core::gfx::gpu_extent::{level_size, rectangle_inside};
use sdl3_sys::everything::*;
use std::cell::Cell;
use std::ffi::CStr;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the device made can clamp depth (see `Device::create`).
static DEPTH_CLAMP: AtomicBool = AtomicBool::new(true);

/// Whether the device made clamps depth; a pipeline that wants the clamp clips when not.
pub fn depth_clamp() -> bool {
    DEPTH_CLAMP.load(Ordering::Relaxed)
}

/// Whether the device made filters textures anisotropically (see `Device::create`).
static ANISOTROPY: AtomicBool = AtomicBool::new(false);

/// The largest anisotropy the Vulkan and Metal devices take once the feature is on: every driver
/// that has the feature reports at least this.
const MAX_ANISOTROPY: u32 = 16;

/// A pass SDL began. SDL gives none (null) when it cannot (a lost device): every later call
/// on a pass reads through it, inside SDL, so a null one ends here with SDL's reason.
fn began<T>(pass: *mut T) -> *mut T {
    assert!(
        !pass.is_null(),
        "a GPU pass SDL could not begin: {}",
        error()
    );
    pass
}

/// SDL's text for the call that has just failed. One that says the device is lost is kept
/// (`lost`).
pub fn error() -> String {
    let text = super::sdl::error();
    note_if_lost(&text);
    text
}

/// Why the device made last is lost, once a call on it has said so.
static LOST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn lost_reason() -> std::sync::MutexGuard<'static, Option<String>> {
    LOST.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Keeps `text` as the device's loss when it is one; the first reason stays.
fn note_if_lost(text: &str) {
    if rc2k_core::gfx::device_loss::is_loss(text) {
        lost_reason().get_or_insert_with(|| text.to_string());
    }
}

/// Why the device is lost, or none while it works. Nothing made on a lost device draws any
/// more; the next device made (`Device::create`) starts as one that works.
pub fn lost() -> Option<String> {
    lost_reason().clone()
}

/// What SDL's own renderer did on the device (its frame's showing says nothing of a failure):
/// `call` made, and a loss of the device it met kept.
pub fn watching_for_loss(call: impl FnOnce()) {
    super::sdl::clear_error();
    call();
    note_if_lost(&super::sdl::error());
}

/// How the next devices are made to get the card the player chose (`set_selection`).
static SELECTION: std::sync::Mutex<rc2k_core::gfx::gpu_choice::Selection> =
    std::sync::Mutex::new(rc2k_core::gfx::gpu_choice::Selection {
        prefer_low_power: false,
        only: None,
    });

/// The card the devices made from now on are to get; the default (`Selection::default`) leaves
/// the choice to SDL.
pub fn set_selection(selection: rc2k_core::gfx::gpu_choice::Selection) {
    *SELECTION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = selection;
}

/// The selection, with the driver loader shown only one card while `make` runs, where the system
/// has the Mesa device selection layer to do it (Linux and the other Unix systems; elsewhere
/// the preference is all there is).
fn with_selection<T>(make: impl FnOnce(bool) -> T) -> T {
    let selection = *SELECTION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    #[cfg(unix)]
    if let Some((vendor, device)) = selection.only {
        const VARIABLE: &str = "MESA_VK_DEVICE_SELECT";
        let before = std::env::var_os(VARIABLE);
        // SAFETY: the game's thread, while it waits for the device: nothing else reads or
        // writes this variable, and it is put back before the thread goes on.
        unsafe { std::env::set_var(VARIABLE, format!("{vendor:04x}:{device:04x}!")) };
        let made = make(selection.prefer_low_power);
        // SAFETY: as above.
        unsafe {
            match before {
                Some(value) => std::env::set_var(VARIABLE, value),
                None => std::env::remove_var(VARIABLE),
            }
        }
        return made;
    }
    make(selection.prefer_low_power)
}

/// What a device says of itself (SDL's text for it, empty where it gives none).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceFacts {
    /// The card's name.
    pub name: String,
    /// The driver's name, version and own description.
    pub driver_name: String,
    pub driver_version: String,
    pub driver_info: String,
}

/// SDL's video subsystem started (the test's: the application starts it elsewhere).
#[cfg(any(test, feature = "test-support"))]
pub fn init_video() {
    // SAFETY: no pointers; SDL's start-up.
    unsafe { SDL_Init(SDL_INIT_VIDEO) };
}

macro_rules! handle {
    ($(#[$meta:meta])* $name:ident($raw:ty)) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct $name($raw);
        // SAFETY: SDL's object, used one thread at a time (see the module header).
        unsafe impl Send for $name {}
        impl $name {
            /// Not made.
            pub const NONE: $name = $name(null_mut());
            /// Whether it is not made.
            pub fn is_none(self) -> bool {
                self.0.is_null()
            }
        }
    };
}
/// A GPU device.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Device(*mut SDL_GPUDevice);
// SAFETY: SDL's object, used one thread at a time (see the module header).
unsafe impl Send for Device {}
impl Device {
    /// The SDL object, for the platform's own SDL calls.
    pub fn as_raw(self) -> *mut SDL_GPUDevice {
        self.0
    }
}
handle!(Shader(*mut SDL_GPUShader));
handle!(Sampler(*mut SDL_GPUSampler));

/// A texture on the GPU, with the size and the mipmap levels it was made with (what the
/// calls that read or write it are checked against).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Texture {
    raw: *mut SDL_GPUTexture,
    /// Width and height of level 0, in pixels.
    size: (u32, u32),
    /// The mipmap levels.
    levels: u32,
}
// SAFETY: SDL's object, used one thread at a time (see the module header).
unsafe impl Send for Texture {}
impl Texture {
    /// Not made.
    pub const NONE: Texture = Texture {
        raw: null_mut(),
        size: (0, 0),
        levels: 0,
    };
    /// Whether it is not made.
    pub fn is_none(self) -> bool {
        self.raw.is_null()
    }
    /// The SDL object, for the platform's own SDL calls.
    pub fn as_raw(self) -> *mut SDL_GPUTexture {
        self.raw
    }
    /// The picture of `size` at (`x`, `y`) of mipmap level `level` lies inside the texture, or
    /// the call that names it is refused.
    #[track_caller]
    fn require_inside(self, level: u32, at: (u32, u32), size: (u32, u32)) {
        assert!(
            level < self.levels.max(1),
            "mipmap level {level} of a texture of {} levels",
            self.levels
        );
        let signed = |(x, y): (u32, u32)| (i64::from(x), i64::from(y));
        let level_extent = level_size(signed(self.size), level);
        if let Err(why) = rectangle_inside(signed(at), signed(size), level_extent) {
            panic!("the GPU was asked to go past a texture: {why}");
        }
    }
}

/// A graphics pipeline, with the pitch of its one vertex buffer (0: it reads none).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pipeline {
    raw: *mut SDL_GPUGraphicsPipeline,
    /// The bytes of one vertex of its vertex buffer.
    vertex_pitch: u32,
}
// SAFETY: SDL's object, used one thread at a time (see the module header).
unsafe impl Send for Pipeline {}
impl Pipeline {
    /// Not made.
    pub const NONE: Pipeline = Pipeline {
        raw: null_mut(),
        vertex_pitch: 0,
    };
    /// Whether it is not made.
    pub fn is_none(self) -> bool {
        self.raw.is_null()
    }
}

macro_rules! sized_handle {
    ($(#[$meta:meta])* $name:ident($raw:ty)) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct $name($raw, u32);
        // SAFETY: SDL's object, used one thread at a time (see the module header).
        unsafe impl Send for $name {}
        impl $name {
            /// Not made.
            pub const NONE: $name = $name(null_mut(), 0);
            pub fn is_none(self) -> bool {
                self.0.is_null()
            }
        }
    };
}
sized_handle!(
    /// A buffer on the GPU, with its size in bytes.
    Buffer(*mut SDL_GPUBuffer)
);
sized_handle!(
    /// A buffer the CPU maps, with its size in bytes.
    Transfer(*mut SDL_GPUTransferBuffer)
);

impl Transfer {
    /// The size it was made with, in bytes.
    pub fn size(self) -> u32 {
        self.1
    }
}

/// A submitted command buffer's fence: it is signalled when the GPU has done the buffer.
#[derive(Debug)]
pub struct Fence(*mut SDL_GPUFence);
// SAFETY: SDL's object, used one thread at a time (see the module header).
unsafe impl Send for Fence {}

/// A command buffer, until it is submitted.
pub struct CommandBuffer(*mut SDL_GPUCommandBuffer);
/// A copy pass, until it is ended.
pub struct CopyPass(*mut SDL_GPUCopyPass);
/// A render pass, until it is ended, with the vertices its draws read: the pitch of the bound
/// pipeline's vertex buffer and the size of the bound vertex buffer (what a draw is checked
/// against).
pub struct RenderPass {
    raw: *mut SDL_GPURenderPass,
    vertex_pitch: Cell<u32>,
    vertex_bytes: Cell<u32>,
}

impl RenderPass {
    /// The pass SDL began, with no pipeline or vertex buffer bound yet.
    fn begun(raw: *mut SDL_GPURenderPass) -> RenderPass {
        RenderPass {
            raw: began(raw),
            vertex_pitch: Cell::new(0),
            vertex_bytes: Cell::new(0),
        }
    }
}

/// Which stage of the pipeline a shader runs in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShaderStage {
    Vertex,
    Fragment,
}

impl ShaderStage {
    fn raw(self) -> SDL_GPUShaderStage {
        match self {
            ShaderStage::Vertex => SDL_GPU_SHADERSTAGE_VERTEX,
            ShaderStage::Fragment => SDL_GPU_SHADERSTAGE_FRAGMENT,
        }
    }
}

/// The pixel formats of the textures the renderer makes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextureFormat {
    /// Blue, green, red, alpha: a byte each.
    Colour,
    /// One 32-bit float of depth.
    Depth,
    /// One byte (a video frame's luma plane).
    Luma,
    /// Two bytes (a video frame's interleaved chroma planes).
    Chroma,
}

impl TextureFormat {
    fn raw(self) -> SDL_GPUTextureFormat {
        match self {
            TextureFormat::Colour => SDL_GPU_TEXTUREFORMAT_B8G8R8A8_UNORM,
            TextureFormat::Depth => SDL_GPU_TEXTUREFORMAT_D32_FLOAT,
            TextureFormat::Luma => SDL_GPU_TEXTUREFORMAT_R8_UNORM,
            TextureFormat::Chroma => SDL_GPU_TEXTUREFORMAT_R8G8_UNORM,
        }
    }
}

/// SDL's name for a number of samples a pixel has: 1, 2, 4 or 8.
fn sample_count(samples: u32) -> SDL_GPUSampleCount {
    match samples {
        1 => SDL_GPU_SAMPLECOUNT_1,
        2 => SDL_GPU_SAMPLECOUNT_2,
        4 => SDL_GPU_SAMPLECOUNT_4,
        8 => SDL_GPU_SAMPLECOUNT_8,
        other => panic!("{other} samples a pixel: the GPU has 1, 2, 4 or 8"),
    }
}

/// What a texture is used for (combined with `|`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TextureUsage(SDL_GPUTextureUsageFlags);

impl TextureUsage {
    /// Read by a fragment shader through a sampler.
    pub const SAMPLER: TextureUsage = TextureUsage(SDL_GPU_TEXTUREUSAGE_SAMPLER);
    /// Drawn into as a colour target.
    pub const COLOUR_TARGET: TextureUsage = TextureUsage(SDL_GPU_TEXTUREUSAGE_COLOR_TARGET);
    /// Drawn into as the depth target.
    pub const DEPTH_TARGET: TextureUsage = TextureUsage(SDL_GPU_TEXTUREUSAGE_DEPTH_STENCIL_TARGET);
}

impl std::ops::BitOr for TextureUsage {
    type Output = TextureUsage;
    fn bitor(self, other: TextureUsage) -> TextureUsage {
        TextureUsage(self.0 | other.0)
    }
}

/// Which way a transfer buffer's bytes travel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransferUsage {
    /// From the program to the GPU.
    Upload,
    /// From the GPU to the program.
    Download,
}

impl TransferUsage {
    fn raw(self) -> SDL_GPUTransferBufferUsage {
        match self {
            TransferUsage::Upload => SDL_GPU_TRANSFERBUFFERUSAGE_UPLOAD,
            TransferUsage::Download => SDL_GPU_TRANSFERBUFFERUSAGE_DOWNLOAD,
        }
    }
}

/// A blending factor: what the source or the target colour is multiplied by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlendFactor {
    Zero,
    One,
    SourceColour,
    OneMinusSourceColour,
    SourceAlpha,
    OneMinusSourceAlpha,
    TargetAlpha,
    OneMinusTargetAlpha,
    TargetColour,
    OneMinusTargetColour,
    SourceAlphaSaturate,
}

impl BlendFactor {
    fn raw(self) -> SDL_GPUBlendFactor {
        match self {
            BlendFactor::Zero => SDL_GPU_BLENDFACTOR_ZERO,
            BlendFactor::One => SDL_GPU_BLENDFACTOR_ONE,
            BlendFactor::SourceColour => SDL_GPU_BLENDFACTOR_SRC_COLOR,
            BlendFactor::OneMinusSourceColour => SDL_GPU_BLENDFACTOR_ONE_MINUS_SRC_COLOR,
            BlendFactor::SourceAlpha => SDL_GPU_BLENDFACTOR_SRC_ALPHA,
            BlendFactor::OneMinusSourceAlpha => SDL_GPU_BLENDFACTOR_ONE_MINUS_SRC_ALPHA,
            BlendFactor::TargetAlpha => SDL_GPU_BLENDFACTOR_DST_ALPHA,
            BlendFactor::OneMinusTargetAlpha => SDL_GPU_BLENDFACTOR_ONE_MINUS_DST_ALPHA,
            BlendFactor::TargetColour => SDL_GPU_BLENDFACTOR_DST_COLOR,
            BlendFactor::OneMinusTargetColour => SDL_GPU_BLENDFACTOR_ONE_MINUS_DST_COLOR,
            BlendFactor::SourceAlphaSaturate => SDL_GPU_BLENDFACTOR_SRC_ALPHA_SATURATE,
        }
    }
}

/// Additive blending: the source times its factor plus the target times its factor, for the
/// colour and (with its own factors) for the alpha.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Blend {
    pub colour_source: BlendFactor,
    pub colour_target: BlendFactor,
    pub alpha_source: BlendFactor,
    pub alpha_target: BlendFactor,
}

impl Blend {
    /// The same factors for the colour and the alpha.
    pub fn same(source: BlendFactor, target: BlendFactor) -> Blend {
        Blend {
            colour_source: source,
            colour_target: target,
            alpha_source: source,
            alpha_target: target,
        }
    }
}

/// How a fragment's depth is compared with the depth target's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompareOp {
    Never,
    Less,
    Equal,
    LessOrEqual,
    Greater,
    NotEqual,
    GreaterOrEqual,
    Always,
}

impl CompareOp {
    fn raw(self) -> SDL_GPUCompareOp {
        match self {
            CompareOp::Never => SDL_GPU_COMPAREOP_NEVER,
            CompareOp::Less => SDL_GPU_COMPAREOP_LESS,
            CompareOp::Equal => SDL_GPU_COMPAREOP_EQUAL,
            CompareOp::LessOrEqual => SDL_GPU_COMPAREOP_LESS_OR_EQUAL,
            CompareOp::Greater => SDL_GPU_COMPAREOP_GREATER,
            CompareOp::NotEqual => SDL_GPU_COMPAREOP_NOT_EQUAL,
            CompareOp::GreaterOrEqual => SDL_GPU_COMPAREOP_GREATER_OR_EQUAL,
            CompareOp::Always => SDL_GPU_COMPAREOP_ALWAYS,
        }
    }
}

/// Which triangles are not drawn: those facing away (`Back`), toward (`Front`) the viewer, or none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CullMode {
    None,
    Front,
    Back,
}

impl CullMode {
    fn raw(self) -> SDL_GPUCullMode {
        match self {
            CullMode::None => SDL_GPU_CULLMODE_NONE,
            CullMode::Front => SDL_GPU_CULLMODE_FRONT,
            CullMode::Back => SDL_GPU_CULLMODE_BACK,
        }
    }
}

/// How the triangles are filled and which are shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rasterizer {
    pub cull: CullMode,
    /// Whether the triangles that face the viewer are the clockwise ones on the screen
    /// (otherwise the counter-clockwise).
    pub clockwise_front: bool,
    /// Depth is clamped to the target's range where the device can (see `depth_clamp`),
    /// clipped where it cannot; otherwise left alone.
    pub clamp_depth: bool,
}

impl Rasterizer {
    /// No culling, counter-clockwise fronts, depth left alone.
    pub const PLAIN: Rasterizer = Rasterizer {
        cull: CullMode::None,
        clockwise_front: false,
        clamp_depth: false,
    };

    fn raw(self) -> SDL_GPURasterizerState {
        SDL_GPURasterizerState {
            fill_mode: SDL_GPU_FILLMODE_FILL,
            cull_mode: self.cull.raw(),
            front_face: if self.clockwise_front {
                SDL_GPU_FRONTFACE_CLOCKWISE
            } else {
                SDL_GPU_FRONTFACE_COUNTER_CLOCKWISE
            },
            enable_depth_clip: self.clamp_depth && !depth_clamp(),
            ..Default::default()
        }
    }
}

/// The depth target of a pipeline and how a fragment is tested against it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DepthTest {
    pub format: TextureFormat,
    pub compare: CompareOp,
    /// Whether the fragments that pass write their depth.
    pub write: bool,
}

/// The type of one vertex attribute.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VertexFormat {
    /// Two 32-bit floats.
    Float2,
    /// Four 32-bit floats.
    Float4,
    /// Four bytes, each read as 0..1.
    Byte4Normalised,
}

impl VertexFormat {
    fn raw(self) -> SDL_GPUVertexElementFormat {
        match self {
            VertexFormat::Float2 => SDL_GPU_VERTEXELEMENTFORMAT_FLOAT2,
            VertexFormat::Float4 => SDL_GPU_VERTEXELEMENTFORMAT_FLOAT4,
            VertexFormat::Byte4Normalised => SDL_GPU_VERTEXELEMENTFORMAT_UBYTE4_NORM,
        }
    }
}

/// One field of the vertex buffer's records: the shader's input `location` reads a value of
/// `format` at byte `offset` of a record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VertexAttribute {
    pub location: u32,
    pub format: VertexFormat,
    pub offset: u32,
}

impl VertexAttribute {
    pub const fn new(location: u32, format: VertexFormat, offset: u32) -> VertexAttribute {
        VertexAttribute {
            location,
            format,
            offset,
        }
    }

    fn raw(self) -> SDL_GPUVertexAttribute {
        SDL_GPUVertexAttribute {
            location: self.location,
            buffer_slot: 0,
            format: self.format.raw(),
            offset: self.offset,
        }
    }
}

/// What a graphics pipeline is made of besides its shaders (the pipelines have one colour
/// target and triangle lists).
pub struct PipelineSpec<'a> {
    /// The one vertex buffer's pitch and the attributes read from it; none: no vertices.
    pub vertices: Option<(u32, &'a [VertexAttribute])>,
    /// The colour target's format.
    pub colour_format: TextureFormat,
    /// How the colour is blended with the target's; none: it replaces it.
    pub blend: Option<Blend>,
    /// Whether colour is written at all (a depth-only pass writes none).
    pub write_colour: bool,
    pub rasterizer: Rasterizer,
    /// The depth target and test; none: no depth target.
    pub depth: Option<DepthTest>,
    /// The samples a pixel of the targets has (1, 2, 4 or 8): the pipeline draws only into
    /// targets made with as many (`Device::create_multisampled_texture`).
    pub samples: u32,
}

impl PipelineSpec<'_> {
    /// No vertices, no blending, no depth: every pixel of a target of `colour_format` replaced.
    pub const fn replacing(colour_format: TextureFormat) -> PipelineSpec<'static> {
        PipelineSpec {
            vertices: None,
            colour_format,
            blend: None,
            write_colour: true,
            rasterizer: Rasterizer::PLAIN,
            depth: None,
            samples: 1,
        }
    }

    fn colour_target(&self) -> SDL_GPUColorTargetDescription {
        let mut blend_state = SDL_GPUColorTargetBlendState {
            enable_color_write_mask: !self.write_colour,
            ..Default::default()
        };
        if let Some(blend) = self.blend {
            blend_state.enable_blend = true;
            blend_state.src_color_blendfactor = blend.colour_source.raw();
            blend_state.dst_color_blendfactor = blend.colour_target.raw();
            blend_state.color_blend_op = SDL_GPU_BLENDOP_ADD;
            blend_state.src_alpha_blendfactor = blend.alpha_source.raw();
            blend_state.dst_alpha_blendfactor = blend.alpha_target.raw();
            blend_state.alpha_blend_op = SDL_GPU_BLENDOP_ADD;
        }
        SDL_GPUColorTargetDescription {
            format: self.colour_format.raw(),
            blend_state,
        }
    }
}

/// A shader's code in each format a device may take: SPIR-V (Vulkan), and on Apple systems also
/// Metal's source (MSL, made from the SPIR-V by `tools/compile_shaders.sh`).
#[derive(Clone, Copy)]
pub struct ShaderCode {
    pub spirv: &'static [u8],
    #[cfg(apple)]
    pub msl: &'static [u8],
}

impl Device {
    /// A device that takes our shaders (SPIR-V; on macOS SPIR-V or MSL); none (SDL's error is
    /// `error()`) when the system has no such.
    ///
    /// SDL's Vulkan driver refuses a device that lacks a feature it was not told to do without, and
    /// by default asks for three the renderer never uses (shader clip distance, anisotropic
    /// filtering, indirect draws with a first instance), which some phones' drivers (Mali) do not
    /// offer. The clip distance and the indirect draw are switched off here on every system:
    /// nothing drawn changes. Depth clamping and anisotropic filtering the renderer does use (the
    /// latter only when the player chooses it), so a device is tried with both first and, when the
    /// system has none that takes them, again without one and then the other (`depth_clamp()` and
    /// `anisotropy_limit()` then say what was had; the pipelines clip instead of clamping).
    pub fn create() -> Option<Device> {
        *lost_reason() = None;
        for clamp in [true, false] {
            for anisotropy in [true, false] {
                if let Some(device) = Self::create_with(clamp, anisotropy) {
                    DEPTH_CLAMP.store(clamp, Ordering::Relaxed);
                    ANISOTROPY.store(anisotropy, Ordering::Relaxed);
                    return Some(device);
                }
            }
        }
        None
    }

    fn create_with(depth_clamp: bool, anisotropy: bool) -> Option<Device> {
        with_selection(|low_power| Self::create_preferring(depth_clamp, anisotropy, low_power))
    }

    fn create_preferring(depth_clamp: bool, anisotropy: bool, low_power: bool) -> Option<Device> {
        // SAFETY: the properties are made, filled with names that are NUL-ended constants and
        // plain values, used by one call and destroyed after it.
        let device = unsafe {
            let props = SDL_CreateProperties();
            // SDL's properties default to its debug mode (validation, which on Metal stops the
            // program at its first complaint); the plain device, as `SDL_CreateGPUDevice`'s
            // `debug_mode` false gave.
            SDL_SetBooleanProperty(props, SDL_PROP_GPU_DEVICE_CREATE_DEBUGMODE_BOOLEAN, false);
            SDL_SetBooleanProperty(
                props,
                SDL_PROP_GPU_DEVICE_CREATE_PREFERLOWPOWER_BOOLEAN,
                low_power,
            );
            SDL_SetBooleanProperty(
                props,
                SDL_PROP_GPU_DEVICE_CREATE_SHADERS_SPIRV_BOOLEAN,
                true,
            );
            #[cfg(apple)]
            SDL_SetBooleanProperty(props, SDL_PROP_GPU_DEVICE_CREATE_SHADERS_MSL_BOOLEAN, true);
            SDL_SetBooleanProperty(
                props,
                SDL_PROP_GPU_DEVICE_CREATE_FEATURE_CLIP_DISTANCE_BOOLEAN,
                false,
            );
            SDL_SetBooleanProperty(
                props,
                SDL_PROP_GPU_DEVICE_CREATE_FEATURE_ANISOTROPY_BOOLEAN,
                anisotropy,
            );
            SDL_SetBooleanProperty(
                props,
                SDL_PROP_GPU_DEVICE_CREATE_FEATURE_INDIRECT_DRAW_FIRST_INSTANCE_BOOLEAN,
                false,
            );
            SDL_SetBooleanProperty(
                props,
                SDL_PROP_GPU_DEVICE_CREATE_FEATURE_DEPTH_CLAMPING_BOOLEAN,
                depth_clamp,
            );
            let device = SDL_CreateGPUDeviceWithProperties(props);
            SDL_DestroyProperties(props);
            device
        };
        (!device.is_null()).then_some(Device(device))
    }

    /// The device destroyed. Only for one nothing else holds: no renderer, texture, buffer or
    /// pipeline made on it is alive.
    pub fn destroy(self) {
        // SAFETY: a device `create` made, which the caller says nothing uses; it is not used
        // again (`Device` is `Copy`, and the caller drops its copies).
        unsafe { SDL_DestroyGPUDevice(self.0) };
    }

    /// The format the device's shaders are made from, of the ones asked for (SPIR-V where it
    /// takes it), its code in `code`, and the code's entry point (spirv-cross names MSL's
    /// `main0`).
    fn shader_format(
        self,
        code: ShaderCode,
    ) -> (SDL_GPUShaderFormat, &'static [u8], &'static CStr) {
        #[cfg(apple)]
        {
            // SAFETY: no pointers.
            let formats = unsafe { SDL_GetGPUShaderFormats(self.0) };
            if formats & SDL_GPU_SHADERFORMAT_SPIRV == 0 {
                return (SDL_GPU_SHADERFORMAT_MSL, code.msl, c"main0");
            }
        }
        (SDL_GPU_SHADERFORMAT_SPIRV, code.spirv, c"main")
    }

    /// The name of the driver the device runs on.
    pub fn driver(self) -> String {
        // SAFETY: the device's own constant text, copied at once.
        unsafe { std::ffi::CStr::from_ptr(SDL_GetGPUDeviceDriver(self.0)) }
            .to_string_lossy()
            .into_owned()
    }

    /// The card and driver the device runs on, as SDL tells them.
    pub fn facts(self) -> DeviceFacts {
        let text = |name: *const std::ffi::c_char| {
            // SAFETY: the device is alive; the property's text (or null) is SDL's own, valid
            // until the property changes, copied at once.
            unsafe {
                let props = SDL_GetGPUDeviceProperties(self.0);
                let value = SDL_GetStringProperty(props, name, c"".as_ptr());
                CStr::from_ptr(value).to_string_lossy().into_owned()
            }
        };
        DeviceFacts {
            name: text(SDL_PROP_GPU_DEVICE_NAME_STRING),
            driver_name: text(SDL_PROP_GPU_DEVICE_DRIVER_NAME_STRING),
            driver_version: text(SDL_PROP_GPU_DEVICE_DRIVER_VERSION_STRING),
            driver_info: text(SDL_PROP_GPU_DEVICE_DRIVER_INFO_STRING),
        }
    }

    /// The most samples a pixel of the colour and depth targets can have on this device (1 when
    /// it takes no multisampling): 2, 4 or 8.
    pub fn max_samples(self) -> u32 {
        [8, 4, 2]
            .into_iter()
            .find(|&samples| {
                [TextureFormat::Colour, TextureFormat::Depth]
                    .into_iter()
                    .all(|format| {
                        // SAFETY: the device is alive; plain values.
                        unsafe {
                            SDL_GPUTextureSupportsSampleCount(
                                self.0,
                                format.raw(),
                                sample_count(samples),
                            )
                        }
                    })
            })
            .unwrap_or(1)
    }

    /// The most anisotropy a sampler of this device takes (1: none).
    pub fn anisotropy_limit(self) -> u32 {
        if ANISOTROPY.load(Ordering::Relaxed) {
            MAX_ANISOTROPY
        } else {
            1
        }
    }

    /// A shader from its code in the device's format.
    pub fn create_shader(
        self,
        code: ShaderCode,
        stage: ShaderStage,
        samplers: u32,
        uniforms: u32,
    ) -> Result<Shader, String> {
        let (format, code, entry) = self.shader_format(code);
        let info = SDL_GPUShaderCreateInfo {
            code_size: code.len(),
            code: code.as_ptr(),
            entrypoint: entry.as_ptr(),
            format,
            stage: stage.raw(),
            num_samplers: samplers,
            num_uniform_buffers: uniforms,
            ..Default::default()
        };
        // SAFETY: `info` and the code it points to live through the call.
        let shader = unsafe { SDL_CreateGPUShader(self.0, &raw const info) };
        (!shader.is_null())
            .then_some(Shader(shader))
            .ok_or_else(error)
    }

    /// A sampler: nearest or linear filtering, clamped to the edge or repeating, with the
    /// picture's smaller levels readable or not, and with `anisotropy` samples along a slanted
    /// surface (1: none; only a linear filter takes them, and the smaller levels are then
    /// blended, as the filter needs them to be).
    pub fn create_sampler(
        self,
        linear: bool,
        clamp: bool,
        mips: bool,
        anisotropy: u32,
    ) -> Result<Sampler, String> {
        let anisotropic = linear && anisotropy > 1;
        assert!(
            anisotropy <= self.anisotropy_limit(),
            "an anisotropy of {anisotropy} on a device that takes {}",
            self.anisotropy_limit()
        );
        let filter = if linear {
            SDL_GPU_FILTER_LINEAR
        } else {
            SDL_GPU_FILTER_NEAREST
        };
        let address = if clamp {
            SDL_GPU_SAMPLERADDRESSMODE_CLAMP_TO_EDGE
        } else {
            SDL_GPU_SAMPLERADDRESSMODE_REPEAT
        };
        let info = SDL_GPUSamplerCreateInfo {
            min_filter: filter,
            mag_filter: filter,
            // Nearest within a level; the levels past the first are read only by the mipmapping
            // samplers (`max_lod` 0 keeps the others to the full picture).
            mipmap_mode: if anisotropic {
                SDL_GPU_SAMPLERMIPMAPMODE_LINEAR
            } else {
                SDL_GPU_SAMPLERMIPMAPMODE_NEAREST
            },
            max_lod: if mips { 1000.0 } else { 0.0 },
            enable_anisotropy: anisotropic,
            max_anisotropy: if anisotropic { anisotropy as f32 } else { 1.0 },
            address_mode_u: address,
            address_mode_v: address,
            address_mode_w: address,
            ..Default::default()
        };
        // SAFETY: `info` is plain values (no pointers) and lives through the call.
        let sampler = unsafe { SDL_CreateGPUSampler(self.0, &raw const info) };
        (!sampler.is_null())
            .then_some(Sampler(sampler))
            .ok_or_else(error)
    }

    pub fn create_texture(
        self,
        format: TextureFormat,
        width: u32,
        height: u32,
        usage: TextureUsage,
    ) -> Result<Texture, String> {
        self.create_texture_levels(format, width, height, usage, 1)
    }

    /// As `create_texture`, with `levels` mipmap levels (the full size counts as one).
    pub fn create_texture_levels(
        self,
        format: TextureFormat,
        width: u32,
        height: u32,
        usage: TextureUsage,
        levels: u32,
    ) -> Result<Texture, String> {
        let info = SDL_GPUTextureCreateInfo {
            r#type: SDL_GPU_TEXTURETYPE_2D,
            format: format.raw(),
            usage: usage.0,
            width,
            height,
            layer_count_or_depth: 1,
            num_levels: levels,
            sample_count: SDL_GPU_SAMPLECOUNT_1,
            props: SDL_PropertiesID(0),
        };
        // SAFETY: `info` lives through the call.
        let texture = unsafe { SDL_CreateGPUTexture(self.0, &raw const info) };
        (!texture.is_null())
            .then_some(Texture {
                raw: texture,
                size: (width, height),
                levels,
            })
            .ok_or_else(error)
    }

    /// A target of `samples` samples a pixel (2, 4 or 8; `max_samples` says what the device
    /// takes): a colour or depth target only, which a pass resolves into a single-sample colour
    /// texture (`CommandBuffer::begin_multisampled_pass`) rather than being read.
    pub fn create_multisampled_texture(
        self,
        format: TextureFormat,
        width: u32,
        height: u32,
        usage: TextureUsage,
        samples: u32,
    ) -> Result<Texture, String> {
        assert!(
            samples > 1 && samples <= self.max_samples(),
            "a texture of {samples} samples on a device that takes {}",
            self.max_samples()
        );
        assert!(
            usage.0 & SDL_GPU_TEXTUREUSAGE_SAMPLER == 0,
            "a multisampled texture is a target, not read by a shader"
        );
        let info = SDL_GPUTextureCreateInfo {
            r#type: SDL_GPU_TEXTURETYPE_2D,
            format: format.raw(),
            usage: usage.0,
            width,
            height,
            layer_count_or_depth: 1,
            num_levels: 1,
            sample_count: sample_count(samples),
            props: SDL_PropertiesID(0),
        };
        // SAFETY: `info` lives through the call.
        let texture = unsafe { SDL_CreateGPUTexture(self.0, &raw const info) };
        (!texture.is_null())
            .then_some(Texture {
                raw: texture,
                size: (width, height),
                levels: 1,
            })
            .ok_or_else(error)
    }

    /// A graphics pipeline of triangle lists from the two shaders.
    pub fn create_pipeline(
        self,
        vertex_shader: Shader,
        fragment_shader: Shader,
        spec: &PipelineSpec,
    ) -> Result<Pipeline, String> {
        let buffer = spec.vertices.map(|(pitch, _)| {
            [SDL_GPUVertexBufferDescription {
                slot: 0,
                pitch,
                input_rate: SDL_GPU_VERTEXINPUTRATE_VERTEX,
                instance_step_rate: 0,
            }]
        });
        let attributes: Vec<SDL_GPUVertexAttribute> = spec
            .vertices
            .map_or(&[][..], |(_, attributes)| attributes)
            .iter()
            .map(|attribute| attribute.raw())
            .collect();
        let colour = [spec.colour_target()];
        let mut info = SDL_GPUGraphicsPipelineCreateInfo {
            vertex_shader: vertex_shader.0,
            fragment_shader: fragment_shader.0,
            primitive_type: SDL_GPU_PRIMITIVETYPE_TRIANGLELIST,
            rasterizer_state: spec.rasterizer.raw(),
            multisample_state: SDL_GPUMultisampleState {
                sample_count: sample_count(spec.samples),
                ..Default::default()
            },
            target_info: SDL_GPUGraphicsPipelineTargetInfo {
                color_target_descriptions: colour.as_ptr(),
                num_color_targets: 1,
                ..Default::default()
            },
            ..Default::default()
        };
        if let Some(buffer) = &buffer {
            info.vertex_input_state = SDL_GPUVertexInputState {
                vertex_buffer_descriptions: buffer.as_ptr(),
                num_vertex_buffers: 1,
                vertex_attributes: attributes.as_ptr(),
                num_vertex_attributes: attributes.len() as u32,
            };
        }
        if let Some(depth) = spec.depth {
            info.depth_stencil_state = SDL_GPUDepthStencilState {
                compare_op: depth.compare.raw(),
                enable_depth_test: true,
                enable_depth_write: depth.write,
                ..Default::default()
            };
            info.target_info.depth_stencil_format = depth.format.raw();
            info.target_info.has_depth_stencil_target = true;
        }
        // SAFETY: `info` and the arrays it points to (`colour`, `buffer`, the attributes) live
        // through the call.
        let pipeline = unsafe { SDL_CreateGPUGraphicsPipeline(self.0, &raw const info) };
        (!pipeline.is_null())
            .then_some(Pipeline {
                raw: pipeline,
                vertex_pitch: spec.vertices.map_or(0, |(pitch, _)| pitch),
            })
            .ok_or_else(error)
    }

    pub fn create_transfer(self, usage: TransferUsage, size: u32) -> Result<Transfer, String> {
        let info = SDL_GPUTransferBufferCreateInfo {
            usage: usage.raw(),
            size,
            props: SDL_PropertiesID(0),
        };
        // SAFETY: `info` lives through the call.
        let transfer = unsafe { SDL_CreateGPUTransferBuffer(self.0, &raw const info) };
        (!transfer.is_null())
            .then_some(Transfer(transfer, size))
            .ok_or_else(error)
    }

    /// A buffer of `size` bytes for vertices.
    pub fn create_vertex_buffer(self, size: u32) -> Result<Buffer, String> {
        let info = SDL_GPUBufferCreateInfo {
            usage: SDL_GPU_BUFFERUSAGE_VERTEX,
            size,
            props: SDL_PropertiesID(0),
        };
        // SAFETY: `info` lives through the call.
        let buffer = unsafe { SDL_CreateGPUBuffer(self.0, &raw const info) };
        (!buffer.is_null())
            .then_some(Buffer(buffer, size))
            .ok_or_else(error)
    }

    /// Lets go of a texture (not `NONE`); SDL waits for the work that uses it.
    pub fn release_texture(self, texture: Texture) {
        // SAFETY: the caller's, made by this device and released once.
        unsafe { SDL_ReleaseGPUTexture(self.0, texture.raw) };
    }

    /// Lets go of a shader (a pipeline made from it keeps its own copy).
    pub fn release_shader(self, shader: Shader) {
        // SAFETY: as `release_texture`.
        unsafe { SDL_ReleaseGPUShader(self.0, shader.0) };
    }

    pub fn release_sampler(self, sampler: Sampler) {
        // SAFETY: as `release_texture`.
        unsafe { SDL_ReleaseGPUSampler(self.0, sampler.0) };
    }

    pub fn release_pipeline(self, pipeline: Pipeline) {
        // SAFETY: as `release_texture`.
        unsafe { SDL_ReleaseGPUGraphicsPipeline(self.0, pipeline.raw) };
    }

    pub fn release_transfer(self, transfer: Transfer) {
        // SAFETY: as `release_texture`.
        unsafe { SDL_ReleaseGPUTransferBuffer(self.0, transfer.0) };
    }

    pub fn release_buffer(self, buffer: Buffer) {
        // SAFETY: as `release_texture`.
        unsafe { SDL_ReleaseGPUBuffer(self.0, buffer.0) };
    }

    /// `bytes` into the transfer buffer at `at`; `cycle` for a buffer the GPU may still be
    /// reading.
    pub fn fill_transfer(
        self,
        transfer: Transfer,
        at: usize,
        bytes: &[u8],
        cycle: bool,
    ) -> Result<(), String> {
        assert!(
            within(at, bytes.len(), transfer.1),
            "past the transfer buffer"
        );
        // SAFETY: the buffer holds `at + bytes.len()` bytes (checked above), mapped only here
        // and unmapped before the end.
        unsafe {
            let map = SDL_MapGPUTransferBuffer(self.0, transfer.0, cycle);
            if map.is_null() {
                return Err(error());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), map.cast::<u8>().add(at), bytes.len());
            SDL_UnmapGPUTransferBuffer(self.0, transfer.0);
        }
        Ok(())
    }

    /// Each of `parts` (a byte offset and its bytes) into the transfer buffer, in one mapping,
    /// which cycles the buffer: the bytes between the parts are undefined afterwards.
    pub fn fill_transfer_parts(
        self,
        transfer: Transfer,
        parts: &[(usize, &[u8])],
    ) -> Result<(), String> {
        assert!(
            parts
                .iter()
                .all(|(at, bytes)| within(*at, bytes.len(), transfer.1)),
            "past the transfer buffer"
        );
        // SAFETY: every part lies within the buffer (checked above); the mapping is made only
        // here and unmapped before the end.
        unsafe {
            let map = SDL_MapGPUTransferBuffer(self.0, transfer.0, true);
            if map.is_null() {
                return Err(error());
            }
            for (at, bytes) in parts {
                std::ptr::copy_nonoverlapping(
                    bytes.as_ptr(),
                    map.cast::<u8>().add(*at),
                    bytes.len(),
                );
            }
            SDL_UnmapGPUTransferBuffer(self.0, transfer.0);
        }
        Ok(())
    }

    /// The first `out.len()` bytes of a transfer buffer the GPU has written (the caller has
    /// waited for it) into `out`.
    pub fn read_transfer(self, transfer: Transfer, out: &mut [u8]) -> Result<(), String> {
        assert!(out.len() <= transfer.1 as usize, "past the transfer buffer");
        // SAFETY: the buffer holds `out.len()` bytes (checked above), mapped only here and
        // unmapped before the end.
        unsafe {
            let map = SDL_MapGPUTransferBuffer(self.0, transfer.0, false);
            if map.is_null() {
                return Err(error());
            }
            std::ptr::copy_nonoverlapping(map.cast::<u8>(), out.as_mut_ptr(), out.len());
            SDL_UnmapGPUTransferBuffer(self.0, transfer.0);
        }
        Ok(())
    }

    /// Waits until the GPU has done what `fence` is for, then releases the fence.
    pub fn wait_fence(self, fence: Fence) {
        // SAFETY: the fence is ours (made by `submit_with_fence`) and is given up here.
        unsafe {
            // A wait that fails is a lost device's: nothing is left to wait for.
            if !SDL_WaitForGPUFences(self.0, true, &raw const fence.0, 1) {
                error();
            }
            SDL_ReleaseGPUFence(self.0, fence.0);
        }
    }

    pub fn acquire_command_buffer(self) -> Result<CommandBuffer, String> {
        // SAFETY: the device is alive; the buffer is the caller's until submitted.
        let buffer = unsafe { SDL_AcquireGPUCommandBuffer(self.0) };
        (!buffer.is_null())
            .then_some(CommandBuffer(buffer))
            .ok_or_else(error)
    }
}

impl CommandBuffer {
    /// The smaller levels of `texture` made from its first (outside a pass); the texture is
    /// ours, made with both the sampler and the colour target usage and with its levels.
    pub fn generate_mipmaps(&self, texture: Texture) {
        // SAFETY: our open command buffer, no pass open; the texture is ours.
        unsafe { SDL_GenerateMipmapsForGPUTexture(self.0, texture.raw) };
    }

    pub fn begin_copy_pass(&self) -> CopyPass {
        // SAFETY: our open command buffer.
        CopyPass(began(unsafe { SDL_BeginGPUCopyPass(self.0) }))
    }

    /// A render pass over `colour` (its contents kept) and `depth` (cleared to 0.0, the farthest of a nearness, when
    /// `clear_depth`, else kept; stored).
    pub fn begin_render_pass(
        &self,
        colour: Texture,
        depth: Texture,
        clear_depth: bool,
    ) -> RenderPass {
        let colour = SDL_GPUColorTargetInfo {
            texture: colour.raw,
            load_op: SDL_GPU_LOADOP_LOAD,
            store_op: SDL_GPU_STOREOP_STORE,
            ..Default::default()
        };
        let depth = SDL_GPUDepthStencilTargetInfo {
            texture: depth.raw,
            clear_depth: 0.0,
            load_op: if clear_depth {
                SDL_GPU_LOADOP_CLEAR
            } else {
                SDL_GPU_LOADOP_LOAD
            },
            store_op: SDL_GPU_STOREOP_STORE,
            stencil_load_op: SDL_GPU_LOADOP_DONT_CARE,
            stencil_store_op: SDL_GPU_STOREOP_DONT_CARE,
            ..Default::default()
        };
        // SAFETY: our open command buffer; the two records live through the call.
        RenderPass::begun(unsafe {
            SDL_BeginGPURenderPass(self.0, &raw const colour, 1, &raw const depth)
        })
    }

    /// A render pass over the multisampled `colour` (its contents kept from the pass before, and
    /// not kept after it) and `depth` (cleared to 0.0, the farthest of a nearness, when `clear_depth`, else kept; stored), whose samples are
    /// resolved into `resolve_into` when it ends: a single-sample colour target of the same size,
    /// whose old pixels the resolve replaces.
    pub fn begin_multisampled_pass(
        &self,
        colour: Texture,
        depth: Texture,
        resolve_into: Texture,
        clear_depth: bool,
    ) -> RenderPass {
        assert_eq!(
            colour.size, resolve_into.size,
            "a multisampled colour resolved into a texture of another size"
        );
        let colour = SDL_GPUColorTargetInfo {
            texture: colour.raw,
            load_op: SDL_GPU_LOADOP_LOAD,
            store_op: SDL_GPU_STOREOP_RESOLVE,
            resolve_texture: resolve_into.raw,
            ..Default::default()
        };
        let depth = SDL_GPUDepthStencilTargetInfo {
            texture: depth.raw,
            clear_depth: 0.0,
            load_op: if clear_depth {
                SDL_GPU_LOADOP_CLEAR
            } else {
                SDL_GPU_LOADOP_LOAD
            },
            store_op: SDL_GPU_STOREOP_STORE,
            stencil_load_op: SDL_GPU_LOADOP_DONT_CARE,
            stencil_store_op: SDL_GPU_STOREOP_DONT_CARE,
            ..Default::default()
        };
        // SAFETY: our open command buffer; the two records live through the call.
        RenderPass::begun(unsafe {
            SDL_BeginGPURenderPass(self.0, &raw const colour, 1, &raw const depth)
        })
    }

    /// A render pass into `colour` alone, without a depth target; the target's old pixels are
    /// not kept (every pixel is written).
    pub fn begin_plain_pass(&self, colour: Texture) -> RenderPass {
        let colour = SDL_GPUColorTargetInfo {
            texture: colour.raw,
            load_op: SDL_GPU_LOADOP_DONT_CARE,
            store_op: SDL_GPU_STOREOP_STORE,
            ..Default::default()
        };
        // SAFETY: our open command buffer; the record lives through the call; no depth target
        // is a null pointer.
        RenderPass::begun(unsafe {
            SDL_BeginGPURenderPass(self.0, &raw const colour, 1, std::ptr::null())
        })
    }

    /// The top-left `from` (width, height) pixels of `source` copied to the top-left `to` pixels
    /// of `destination`, each destination pixel the nearest source pixel, or with `smooth` the
    /// bilinear mean of the four around it (outside a pass). Both
    /// textures are ours, made for blitting (a sampler and a colour target), and the regions must
    /// be inside them.
    #[track_caller]
    pub fn blit(
        &self,
        source: Texture,
        from: (u32, u32),
        destination: Texture,
        to: (u32, u32),
        smooth: bool,
    ) {
        self.blit_into_level(source, from, destination, 0, to, smooth);
    }

    /// As `blit`, into mipmap level `level` of `destination`.
    #[track_caller]
    pub fn blit_into_level(
        &self,
        source: Texture,
        from: (u32, u32),
        destination: Texture,
        level: u32,
        to: (u32, u32),
        smooth: bool,
    ) {
        source.require_inside(0, (0, 0), from);
        destination.require_inside(level, (0, 0), to);
        let region = |texture: Texture, level: u32, (w, h): (u32, u32)| SDL_GPUBlitRegion {
            texture: texture.raw,
            mip_level: level,
            w,
            h,
            ..Default::default()
        };
        let info = SDL_GPUBlitInfo {
            source: region(source, 0, from),
            destination: region(destination, level, to),
            load_op: SDL_GPU_LOADOP_DONT_CARE,
            filter: if smooth {
                SDL_GPU_FILTER_LINEAR
            } else {
                SDL_GPU_FILTER_NEAREST
            },
            ..Default::default()
        };
        // SAFETY: our open command buffer, no pass open; `info` lives through the call; both regions
        // are inside their textures (checked above).
        unsafe { SDL_BlitGPUTexture(self.0, &raw const info) };
    }

    /// Two floats for the vertex shader's uniform buffer `slot`.
    pub fn push_vertex_uniform(&self, slot: u32, values: &[f32; 2]) {
        // SAFETY: eight bytes, copied by the call.
        unsafe { SDL_PushGPUVertexUniformData(self.0, slot, values.as_ptr().cast(), 8) };
    }

    /// Dwords for the fragment shader's uniform buffer `slot` (as many as the block holds).
    #[inline]
    pub fn push_fragment_uniform(&self, slot: u32, values: &[u32]) {
        let bytes = u32::try_from(4 * values.len()).expect("a uniform block of a few dwords");
        // SAFETY: `bytes` bytes, the slice's own, copied by the call.
        unsafe { SDL_PushGPUFragmentUniformData(self.0, slot, values.as_ptr().cast(), bytes) };
    }

    /// Submitted; the picture is the GPU's from here.
    pub fn submit(self) -> Result<(), String> {
        // SAFETY: our command buffer, given up here.
        if unsafe { SDL_SubmitGPUCommandBuffer(self.0) } {
            Ok(())
        } else {
            Err(error())
        }
    }

    /// Submitted, with a fence to wait for later (`Device::wait_fence`).
    pub fn submit_with_fence(self) -> Result<Fence, String> {
        // SAFETY: our command buffer, given up here; the fence is handed to the caller, who
        // gives it back to `Device::wait_fence`.
        let fence = unsafe { SDL_SubmitGPUCommandBufferAndAcquireFence(self.0) };
        if fence.is_null() {
            Err(error())
        } else {
            Ok(Fence(fence))
        }
    }

    /// Submitted, and waited for until the GPU has done it.
    pub fn submit_and_wait(self, device: Device) -> Result<(), String> {
        // SAFETY: our command buffer, given up here; the fence is ours, waited for and released.
        unsafe {
            let fence = SDL_SubmitGPUCommandBufferAndAcquireFence(self.0);
            if fence.is_null() {
                return Err(error());
            }
            let waited = SDL_WaitForGPUFences(device.0, true, &raw const fence, 1);
            let result = if waited { Ok(()) } else { Err(error()) };
            SDL_ReleaseGPUFence(device.0, fence);
            result
        }
    }
}

impl CopyPass {
    /// `size` bytes of the transfer buffer's start into the start of `buffer`.
    pub fn upload_buffer(&self, transfer: Transfer, buffer: Buffer, size: u32) {
        assert!(size <= transfer.1 && size <= buffer.1, "past the buffers");
        let from = SDL_GPUTransferBufferLocation {
            transfer_buffer: transfer.0,
            offset: 0,
        };
        let to = SDL_GPUBufferRegion {
            buffer: buffer.0,
            offset: 0,
            size,
        };
        // SAFETY: our open pass; the records live through the call; the sizes are within both
        // buffers (checked above).
        unsafe { SDL_UploadToGPUBuffer(self.0, &raw const from, &raw const to, true) };
    }

    /// A whole picture of `width` x `height` four-byte pixels from the transfer buffer at
    /// `offset` into `texture`.
    pub fn upload_texture(
        &self,
        transfer: Transfer,
        offset: u32,
        texture: Texture,
        width: u32,
        height: u32,
    ) {
        self.upload_texture_level(transfer, offset, texture, 0, width, height);
    }

    /// As `upload_texture`, into mipmap level `level` (`width` x `height` its size).
    pub fn upload_texture_level(
        &self,
        transfer: Transfer,
        offset: u32,
        texture: Texture,
        level: u32,
        width: u32,
        height: u32,
    ) {
        assert!(
            u64::from(offset) + u64::from(width) * u64::from(height) * 4 <= u64::from(transfer.1),
            "past the transfer buffer"
        );
        texture.require_inside(level, (0, 0), (width, height));
        let from = SDL_GPUTextureTransferInfo {
            transfer_buffer: transfer.0,
            offset,
            pixels_per_row: width,
            rows_per_layer: height,
        };
        let to = SDL_GPUTextureRegion {
            texture: texture.raw,
            mip_level: level,
            w: width,
            h: height,
            d: 1,
            ..Default::default()
        };
        // The first level may take a fresh backing (the GPU may still be reading the old one); a
        // later level must not, or it would discard the levels already sent.
        // SAFETY: our open pass; the records live through the call; the picture is within the
        // transfer buffer (checked above).
        unsafe { SDL_UploadToGPUTexture(self.0, &raw const from, &raw const to, level == 0) };
    }

    /// `rows` rows of `width` four-byte pixels from the transfer buffer at `offset` into
    /// `texture`, from its row `first`; the texture's other rows are kept (it is not cycled).
    pub fn upload_texture_rows(
        &self,
        transfer: Transfer,
        offset: u32,
        texture: Texture,
        first: u32,
        width: u32,
        rows: u32,
    ) {
        assert!(
            u64::from(offset) + u64::from(width) * u64::from(rows) * 4 <= u64::from(transfer.1),
            "past the transfer buffer"
        );
        texture.require_inside(0, (0, first), (width, rows));
        let from = SDL_GPUTextureTransferInfo {
            transfer_buffer: transfer.0,
            offset,
            pixels_per_row: width,
            rows_per_layer: rows,
        };
        let to = SDL_GPUTextureRegion {
            texture: texture.raw,
            y: first,
            w: width,
            h: rows,
            d: 1,
            ..Default::default()
        };
        // SAFETY: our open pass; the records live through the call; the rows are within the
        // transfer buffer (checked above).
        unsafe { SDL_UploadToGPUTexture(self.0, &raw const from, &raw const to, false) };
    }

    /// The `width` x `height` four-byte pixels from the transfer buffer at `offset` into
    /// `texture` at (`x`, `y`); the texture's other pixels are kept (it is not cycled).
    pub fn upload_texture_region(
        &self,
        transfer: Transfer,
        offset: u32,
        texture: Texture,
        [x, y, width, height]: [u32; 4],
    ) {
        assert!(
            u64::from(offset) + u64::from(width) * u64::from(height) * 4 <= u64::from(transfer.1),
            "past the transfer buffer"
        );
        texture.require_inside(0, (x, y), (width, height));
        let from = SDL_GPUTextureTransferInfo {
            transfer_buffer: transfer.0,
            offset,
            pixels_per_row: width,
            rows_per_layer: height,
        };
        let to = SDL_GPUTextureRegion {
            texture: texture.raw,
            x,
            y,
            w: width,
            h: height,
            d: 1,
            ..Default::default()
        };
        // SAFETY: our open pass; the records live through the call; the pixels are within the
        // transfer buffer (checked above).
        unsafe { SDL_UploadToGPUTexture(self.0, &raw const from, &raw const to, false) };
    }

    /// `texture`'s `width` x `height` pixels into the start of the transfer buffer.
    pub fn download_texture(&self, texture: Texture, width: u32, height: u32, transfer: Transfer) {
        self.download_texture_at(texture, (width, height), 4, transfer, 0);
    }

    /// As `download_texture` for a texture of `bytes_per_pixel` bytes a pixel, its picture
    /// written `offset` bytes into the transfer buffer.
    pub fn download_texture_at(
        &self,
        texture: Texture,
        (width, height): (u32, u32),
        bytes_per_pixel: u32,
        transfer: Transfer,
        offset: u32,
    ) {
        assert!(
            u64::from(width) * u64::from(height) * u64::from(bytes_per_pixel) + u64::from(offset)
                <= u64::from(transfer.1),
            "past the transfer buffer"
        );
        texture.require_inside(0, (0, 0), (width, height));
        let region = SDL_GPUTextureRegion {
            texture: texture.raw,
            w: width,
            h: height,
            d: 1,
            ..Default::default()
        };
        let to = SDL_GPUTextureTransferInfo {
            transfer_buffer: transfer.0,
            offset,
            ..Default::default()
        };
        // SAFETY: our open pass; the records live through the call; the picture fits the
        // transfer buffer (checked above).
        unsafe { SDL_DownloadFromGPUTexture(self.0, &raw const region, &raw const to) };
    }

    pub fn end(self) {
        // SAFETY: our open pass, given up here.
        unsafe { SDL_EndGPUCopyPass(self.0) };
    }
}

impl RenderPass {
    #[inline]
    pub fn bind_pipeline(&self, pipeline: Pipeline) {
        self.vertex_pitch.set(pipeline.vertex_pitch);
        // SAFETY: our open pass; the caller's pipeline.
        unsafe { SDL_BindGPUGraphicsPipeline(self.raw, pipeline.raw) };
    }

    pub fn bind_vertex_buffer(&self, buffer: Buffer) {
        let binding = SDL_GPUBufferBinding {
            buffer: buffer.0,
            offset: 0,
        };
        self.vertex_bytes.set(buffer.1);
        // SAFETY: our open pass; `binding` lives through the call.
        unsafe { SDL_BindGPUVertexBuffers(self.raw, 0, &raw const binding, 1) };
    }

    /// `texture` sampled by `sampler` in the fragment shader's slot 0.
    #[inline]
    pub fn bind_fragment_sampler(&self, texture: Texture, sampler: Sampler) {
        let bound = SDL_GPUTextureSamplerBinding {
            texture: texture.raw,
            sampler: sampler.0,
        };
        // SAFETY: our open pass; `bound` lives through the call.
        unsafe { SDL_BindGPUFragmentSamplers(self.raw, 0, &raw const bound, 1) };
    }

    /// Three textures with their samplers in the fragment shader's slots 0 to 2.
    pub fn bind_fragment_samplers3(&self, bindings: [(Texture, Sampler); 3]) {
        let bound = bindings.map(|(texture, sampler)| SDL_GPUTextureSamplerBinding {
            texture: texture.raw,
            sampler: sampler.0,
        });
        // SAFETY: our open pass; `bound` lives through the call.
        unsafe { SDL_BindGPUFragmentSamplers(self.raw, 0, bound.as_ptr(), 3) };
    }

    /// The viewport over the target's top-left `width` by `height` pixels, depth 0 to 1.
    pub fn set_viewport(&self, width: f32, height: f32) {
        let viewport = SDL_GPUViewport {
            x: 0.0,
            y: 0.0,
            w: width,
            h: height,
            min_depth: 0.0,
            max_depth: 1.0,
        };
        // SAFETY: our open pass; `viewport` lives through the call.
        unsafe { SDL_SetGPUViewport(self.raw, &raw const viewport) };
    }

    #[inline]
    pub fn set_scissor(&self, x: i32, y: i32, width: i32, height: i32) {
        let rect = SDL_Rect {
            x,
            y,
            w: width,
            h: height,
        };
        // SAFETY: our open pass; `rect` lives through the call.
        unsafe { SDL_SetGPUScissor(self.raw, &raw const rect) };
    }

    /// `count` vertices from `first`, one instance, which the bound vertex buffer must hold at
    /// the bound pipeline's pitch.
    #[inline]
    pub fn draw(&self, count: u32, first: u32) {
        let end = (u64::from(first) + u64::from(count)) * u64::from(self.vertex_pitch.get());
        assert!(
            end <= u64::from(self.vertex_bytes.get()),
            "a draw of {count} vertices from {first} past the {} bytes of the vertex buffer",
            self.vertex_bytes.get()
        );
        // SAFETY: our open pass; the vertices are inside the vertex buffer (checked above).
        unsafe { SDL_DrawGPUPrimitives(self.raw, count, 1, first, 0) };
    }

    pub fn end(self) {
        // SAFETY: our open pass, given up here.
        unsafe { SDL_EndGPURenderPass(self.raw) };
    }
}

/// Whether `len` bytes from byte `at` lie within a buffer of `size` bytes (an `at` so large that
/// the end would wrap round is outside).
fn within(at: usize, len: usize, size: u32) -> bool {
    at.checked_add(len).is_some_and(|end| end <= size as usize)
}

/// The records' dwords as bytes, for a transfer buffer.
pub fn words_as_bytes<const N: usize>(records: &[[u32; N]]) -> &[u8] {
    // SAFETY: dwords as bytes: same memory, a smaller alignment, every value valid.
    unsafe { std::slice::from_raw_parts(records.as_ptr().cast(), size_of_val(records)) }
}

#[cfg(test)]
mod within_tests {
    use super::within;

    #[test]
    fn a_range_is_within_a_buffer_only_when_its_end_is() {
        assert!(within(0, 16, 16));
        assert!(within(16, 0, 16));
        assert!(within(8, 8, 16));
        assert!(!within(8, 9, 16));
        assert!(!within(17, 0, 16));
        // An end that would wrap round to a small number is still outside.
        assert!(!within(usize::MAX, 2, 16));
        assert!(!within(2, usize::MAX, 16));
    }
}
