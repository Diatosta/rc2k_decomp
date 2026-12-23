//! The commands as a GPU wants them: triangles in one list, and runs of them drawn alike. What a
//! state means is decided here, the same for every GPU backend; nothing here touches one.

use rc2k_core::draw_calls::pixel::{BlendFactor, Comparison, Culling, Mixing, ShaderBlend};
use rc2k_core::draw_calls::render_state::DrawState;

use super::{Command, CommandList, TextureId, TextureNote};

/// A vertex as the game makes it: x, y, z, 1/w, colour, specular, u, v.
pub type Vertex = crate::render::rasteriser::Vertex;
mod build;
mod keys;

pub use self::build::*;
pub use self::keys::*;

/// A second pass drawn over a batch's own in the same draw: the face drawn again at once
/// without depth writes, blended by its alpha (the ground's second texture). Its vertices' colour,
/// specular and texture place are in `Batches::seconds`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Second {
    pub values: PixelValues,
    pub texture: Option<u32>,
    pub linear: bool,
    pub clamp: bool,
    /// Read from the texture's smaller levels as the face shrinks (the game's mip filter).
    pub mips: bool,
    /// How the batch's own pass is blended onto the target by the shader, which reads what the
    /// target holds (`Layering::reads_target`): the pass has an alpha of its own (a cut-out), so
    /// what the second pass lands on depends on what is behind. `None`: the pass leaves exactly
    /// its colour (an opaque texture and colours), so the draw never reads the target.
    pub first_blend: Option<ShaderBlend>,
    /// How this pass lands on what the first pass left: by its alpha, or (only where the shader
    /// reads the target, `Layering::reads_target`) added by its alpha.
    pub blend: ShaderBlend,
}

/// How many samplers there are: a filter, a wrap and the mipmapping, each on or off.
pub const SAMPLER_COUNT: usize = 8;
/// The bits of a sampler's place among the `SAMPLER_COUNT` (`sampler_index`).
pub const SAMPLER_LINEAR: usize = 1;
pub const SAMPLER_CLAMP: usize = 2;
pub const SAMPLER_MIPS: usize = 4;

/// The place of the sampler with this filter, wrap and mipmapping among the `SAMPLER_COUNT`.
pub const fn sampler_index(linear: bool, clamp: bool, mips: bool) -> usize {
    linear as usize * SAMPLER_LINEAR + clamp as usize * SAMPLER_CLAMP + mips as usize * SAMPLER_MIPS
}

impl Second {
    /// The place of the sampler this pass reads its texture with (`sampler_index`).
    pub const fn sampler_index(&self) -> usize {
        sampler_index(self.linear, self.clamp, self.mips)
    }
}

/// What the GPU's drawing lets the layered batches (`Batches::of_layered`) do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layering {
    /// Each fan's batch is told what it can leave out (`fan_fast_path`).
    pub fast_path: bool,
    /// The fragment shader can read what the target holds (framebuffer fetch): a second pass
    /// over a first pass with an alpha of its own joins it too, the first pass blended in the
    /// shader (`Second::first_blend`), and so does one that adds its colour (`Second::blend`).
    pub reads_target: bool,
}

impl Layering {
    /// The layering with the fast path as given and no reading of the target.
    #[cfg(test)]
    pub const fn with_fast_path(fast_path: bool) -> Layering {
        Layering {
            fast_path,
            reads_target: false,
        }
    }
}

impl Batch {
    /// The place of the sampler this batch's first pass reads its texture with
    /// (`sampler_index`).
    pub const fn sampler_index(&self) -> usize {
        sampler_index(self.linear, self.clamp, self.mips)
    }
}

/// A run of triangles drawn alike.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Batch {
    pub first_vertex: u32,
    pub vertices: u32,
    pub pipeline: PipelineKey,
    pub values: PixelValues,
    /// Which of `Batches::textures`.
    pub texture: Option<u32>,
    pub linear: bool,
    pub clamp: bool,
    /// Read from the texture's smaller levels as the face shrinks (the game's mip filter).
    pub mips: bool,
    /// Scissor rectangle for a depth clear: left, top, right, bottom.
    pub scissor: Option<[u32; 4]>,
    pub second: Option<Second>,
    /// The fragment shader may leave out its alpha test: it cannot discard a pixel of this
    /// batch (`fan_fast_path`). A GPU that draws such a batch with a shader with no `discard`
    /// can reject hidden pixels before running it. Only set by `of_layered` (the handheld's).
    pub discard_free: bool,
}

/// The arrays a gathering builds the batches' vertices and layers in (`Batches::gather`): swapped
/// for the batches' own, so that both keep their room for the next flush.
#[derive(Default)]
struct Gathered {
    vertices: Vec<Vertex>,
    vertex_textures: Vec<[u16; 2]>,
}

#[derive(Default)]
pub struct Batches {
    pub vertices: Vec<Vertex>,
    pub batches: Vec<Batch>,
    pub textures: Vec<TextureNote>,
    /// With second passes joined (`of`), each vertex's second pass's colour, specular and
    /// texture place (vertices of batches without one: zeros).
    pub seconds: Vec<[u32; 4]>,
    /// Layered (`of_layered`): each vertex's first and second pass's texture, by number in
    /// `textures` (`NO_TEXTURE` for none).
    pub vertex_textures: Vec<[u16; 2]>,
    /// Layered: textures are read from arrays by their `ArrayClass`, and only those of one class
    /// are read in one draw.
    layered: bool,
    /// Layered: the class of each of `textures`.
    pub texture_classes: Vec<ArrayClass>,
    /// Layered: the class of every texture the commands name, by id (given to `of_layered`).
    class_by_texture: super::TextureMap<ArrayClass>,
    /// Fans are given their `fan_fast_path` (`Layering::fast_path`).
    fast_path: bool,
    /// Second passes join first passes with an alpha (`Layering::reads_target`).
    reads_target: bool,
    /// The target's width and height (`apart`).
    size: (f64, f64),
    /// The pixels each batch can touch, while they are being gathered.
    areas: Vec<Area>,
    /// Layered, each triangle's area, by its number (its first vertex over 3), while the batches
    /// are being gathered.
    triangle_areas: Vec<Area>,
    /// Room for the next gathering's vertices.
    spare: Gathered,
    /// Whether the second passes are being made (`of` with a say on opaque textures): `seconds`
    /// has a place for every vertex.
    with_seconds: bool,
    /// The second passes' values of the vertices that have one, by the vertex's number, in that
    /// order, until the gathering has put each vertex where it goes and writes them to `seconds`.
    second_values: Vec<(u32, [u32; 4])>,
    /// The last fan, while it can still take a second pass.
    last_fan: Option<LastFan>,
    /// How the last fan is drawn, while its batch is the last one (`push_fan`).
    repeat: Option<Repeat>,
    /// Each of `textures`' number, by its id; the last one numbered (`texture_number`).
    texture_numbers: super::TextureMap<u32>,
    last_texture: Option<(TextureId, u32)>,
}

/// Which arrays a texture is read from, for a GPU that holds its textures as layers of arrays
/// (`Batches::of_layered`): the textures of one class are read in one draw.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArrayClass {
    /// The two sizes most textures are (128 x 128 and 256 x 256), whose arrays are bound together.
    Main,
    /// Any other size: an array of its own.
    Sized(usize, usize),
    /// A texture with a big picture (`render::hires`) that this renderer draws: the big picture
    /// is read from an array of its own, the game's copy (of size `copy`) from the array of its
    /// size until the big picture is up. `painted`: what the game paints into it is drawn over.
    Big {
        texture: TextureId,
        copy: (usize, usize),
        painted: bool,
    },
}

/// A pass without a texture, in `Batches::vertex_textures`.
pub const NO_TEXTURE: u16 = u16::MAX;

impl Batches {
    /// Everything taken out, the vectors' room kept.
    fn clear(&mut self) {
        let Batches {
            vertices,
            batches,
            textures,
            seconds,
            vertex_textures,
            layered,
            texture_classes,
            class_by_texture,
            fast_path,
            reads_target,
            size,
            areas,
            triangle_areas,
            spare,
            with_seconds,
            second_values,
            last_fan,
            repeat,
            texture_numbers,
            last_texture,
        } = self;
        vertices.clear();
        batches.clear();
        textures.clear();
        seconds.clear();
        vertex_textures.clear();
        *layered = false;
        texture_classes.clear();
        class_by_texture.clear();
        *fast_path = false;
        *reads_target = false;
        *size = (0.0, 0.0);
        areas.clear();
        triangle_areas.clear();
        spare.vertices.clear();
        spare.vertex_textures.clear();
        *with_seconds = false;
        second_values.clear();
        *last_fan = None;
        *repeat = None;
        texture_numbers.clear();
        *last_texture = None;
    }
}

/// Batches drawn and handed back (`give_back_batches`), their room kept for the next flushes:
/// the vectors grown to a frame's fans are most of the batching's time.
static SPARE_BATCHES: std::sync::Mutex<Vec<Batches>> = std::sync::Mutex::new(Vec::new());

/// Batches kept at most: the ones in flight between the batching thread and the GL's, and the
/// one being drawn.
const SPARE_BATCHES_KEPT: usize = 4;

/// Empty batches: drawn ones handed back, else new.
fn spare_batches() -> Batches {
    SPARE_BATCHES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pop()
        .unwrap_or_default()
}

/// Batches drawn: emptied and kept for the next flushes.
pub(super) fn give_back_batches(mut batches: Batches) {
    batches.clear();
    let mut spare = SPARE_BATCHES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if spare.len() < SPARE_BATCHES_KEPT {
        spare.push(batches);
    }
}

#[cfg(test)]
mod recorded_tests;
#[cfg(test)]
mod shader_kind_tests;
#[cfg(test)]
mod tests;
