//! The shaders, samplers and pipelines, and the numbers that choose among them.

use super::*;
use rc2k_core::draw_calls::pixel::{BlendFactor as StateFactor, Comparison, Culling};

/// The sampler a batch's texture is read with: the batch's own, the smaller levels only when it
/// has a texture.
pub(super) fn sampler_number(batch: &Batch) -> usize {
    let index = batch.sampler_index();
    if batch.texture.is_none() {
        index & !SAMPLER_MIPS
    } else {
        index
    }
}

pub(super) fn blend_factor(factor: StateFactor) -> BlendFactor {
    // As the rasteriser's `factor`.
    match factor {
        StateFactor::Zero => BlendFactor::Zero,
        StateFactor::One => BlendFactor::One,
        StateFactor::SourceColour => BlendFactor::SourceColour,
        StateFactor::OneMinusSourceColour => BlendFactor::OneMinusSourceColour,
        StateFactor::SourceAlpha => BlendFactor::SourceAlpha,
        StateFactor::OneMinusSourceAlpha => BlendFactor::OneMinusSourceAlpha,
        StateFactor::TargetAlpha => BlendFactor::TargetAlpha,
        StateFactor::OneMinusTargetAlpha => BlendFactor::OneMinusTargetAlpha,
        StateFactor::TargetColour => BlendFactor::TargetColour,
        StateFactor::OneMinusTargetColour => BlendFactor::OneMinusTargetColour,
        StateFactor::SourceAlphaSaturate => BlendFactor::SourceAlphaSaturate,
    }
}

pub(super) fn compare_op(function: Comparison) -> CompareOp {
    // As the rasteriser's `compare`.
    match function {
        Comparison::Never => CompareOp::Never,
        Comparison::Less => CompareOp::Less,
        Comparison::Equal => CompareOp::Equal,
        Comparison::LessOrEqual => CompareOp::LessOrEqual,
        Comparison::Greater => CompareOp::Greater,
        Comparison::NotEqual => CompareOp::NotEqual,
        Comparison::GreaterOrEqual => CompareOp::GreaterOrEqual,
        Comparison::Always => CompareOp::Always,
    }
}

impl Gpu {
    pub(super) fn shader(
        &self,
        code: ShaderCode,
        stage: ShaderStage,
        samplers: u32,
        uniforms: u32,
    ) -> Result<Shader, String> {
        self.device.create_shader(code, stage, samplers, uniforms)
    }

    pub(super) fn make_sampler(
        &self,
        linear: bool,
        clamp: bool,
        mips: bool,
        anisotropy: u32,
    ) -> Result<Sampler, String> {
        self.device.create_sampler(linear, clamp, mips, anisotropy)
    }

    /// The scene's samplers, one for each filter, wrap and mipmapping (`sampler_index`), with
    /// the anisotropy chosen.
    pub(super) fn make_samplers(&mut self) -> Result<(), String> {
        for mips in [false, true] {
            for clamp in [false, true] {
                for linear in [false, true] {
                    self.samplers[sampler_index(linear, clamp, mips)] =
                        self.make_sampler(linear, clamp, mips, self.anisotropy)?;
                }
            }
        }
        Ok(())
    }

    pub(in crate::render) fn make_texture(
        &self,
        width: u32,
        height: u32,
        usage: TextureUsage,
    ) -> Result<Texture, String> {
        self.make_texture_of(COLOUR_FORMAT, width, height, usage)
    }

    /// A texture for the game's picture of `width` x `height`, with its smaller levels when they
    /// are being made.
    pub(super) fn make_picture_texture(&self, width: u32, height: u32) -> Result<Texture, String> {
        self.make_picture_texture_for(width, height, TextureUsage::SAMPLER)
    }

    /// As `make_picture_texture`, for `usage`.
    pub(super) fn make_picture_texture_for(
        &self,
        width: u32,
        height: u32,
        usage: TextureUsage,
    ) -> Result<Texture, String> {
        let levels = if self.mip_levels {
            texture_levels::level_count(width as usize, height as usize) as u32
        } else {
            1
        };
        self.device
            .create_texture_levels(COLOUR_FORMAT, width, height, usage, levels)
    }

    pub(in crate::render) fn make_texture_of(
        &self,
        format: TextureFormat,
        width: u32,
        height: u32,
        usage: TextureUsage,
    ) -> Result<Texture, String> {
        self.device.create_texture(format, width, height, usage)
    }

    pub(super) fn make_overlay_pipeline(
        &self,
        vertex_shader: Shader,
        fragment_shader: Shader,
    ) -> Result<Pipeline, String> {
        let spec = PipelineSpec {
            // Translucent pixels (a button picture's edge, `overlay.frag`) blend with the target;
            // opaque ones have alpha 1 and replace it.
            blend: Some(Blend {
                colour_source: BlendFactor::SourceAlpha,
                colour_target: BlendFactor::OneMinusSourceAlpha,
                alpha_source: BlendFactor::One,
                alpha_target: BlendFactor::OneMinusSourceAlpha,
            }),
            ..PipelineSpec::replacing(COLOUR_FORMAT)
        };
        self.device
            .create_pipeline(vertex_shader, fragment_shader, &spec)
    }

    /// The merge of a menu's larger 3D and its frame (`merge.frag`): every pixel replaced.
    pub(super) fn make_merge_pipeline(
        &self,
        vertex_shader: Shader,
        fragment_shader: Shader,
    ) -> Result<Pipeline, String> {
        let spec = PipelineSpec::replacing(COLOUR_FORMAT);
        self.device
            .create_pipeline(vertex_shader, fragment_shader, &spec)
    }

    pub(super) fn pipeline(&mut self, key: PipelineKey, samples: u32) -> Result<Pipeline, String> {
        if let Some(&pipeline) = self.pipelines.get(&(key, samples)) {
            return Ok(pipeline);
        }
        let attributes = [
            VertexAttribute::new(0, VertexFormat::Float4, 0),
            VertexAttribute::new(1, VertexFormat::Byte4Normalised, 16),
            VertexAttribute::new(2, VertexFormat::Byte4Normalised, 20),
            VertexAttribute::new(3, VertexFormat::Float2, 24),
        ];
        let spec = PipelineSpec {
            vertices: Some((VERTEX_BYTES, &attributes)),
            blend: key
                .blend
                .map(|(source, target)| Blend::same(blend_factor(source), blend_factor(target))),
            write_colour: key.colour,
            rasterizer: Rasterizer {
                cull: match key.cull {
                    Culling::CounterClockwise => CullMode::Back,
                    Culling::Clockwise => CullMode::Front,
                    Culling::Off => CullMode::None,
                },
                // The triangles the game shows are clockwise on the screen.
                clockwise_front: true,
                // Clamped where the device can (see `Device::create`), clipped where it cannot.
                clamp_depth: true,
            },
            depth: Some(DepthTest {
                format: DEPTH_FORMAT,
                compare: compare_op(rc2k_core::draw_calls::depth::flipped(key.depth_function)),
                write: key.depth_write,
            }),
            samples,
            ..PipelineSpec::replacing(COLOUR_FORMAT)
        };
        let pipeline = self
            .device
            .create_pipeline(self.scene_vert, self.scene_frag, &spec)?;
        self.pipelines.insert((key, samples), pipeline);
        Ok(pipeline)
    }
}
