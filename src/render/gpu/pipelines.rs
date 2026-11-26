//! The shaders, samplers and pipelines, and the numbers that choose among them.

use super::*;

pub(super) fn sampler_number(batch: &Batch, cuts: Cuts) -> usize {
    let linear = (batch.linear || cuts.linear) && !cuts.nearest;
    linear as usize
        + 2 * batch.clamp as usize
        + 4 * (batch.mips && batch.texture.is_some()) as usize
}

/// The pipeline `key` asks for, with the state cuts applied: no blending, and no depth test
/// or writes.
pub(super) fn cut_key(key: PipelineKey, cuts: Cuts) -> PipelineKey {
    PipelineKey {
        blend: if cuts.blend { None } else { key.blend },
        // Direct3D's "always" (any number past the comparisons' seven).
        depth_function: if cuts.depth { 8 } else { key.depth_function },
        depth_write: key.depth_write && !cuts.depth,
        ..key
    }
}

pub(super) fn blend_factor(factor: u32) -> BlendFactor {
    // As the rasteriser's `factor`.
    match factor {
        1 => BlendFactor::Zero,
        3 => BlendFactor::SourceColour,
        4 => BlendFactor::OneMinusSourceColour,
        5 => BlendFactor::SourceAlpha,
        6 => BlendFactor::OneMinusSourceAlpha,
        7 => BlendFactor::TargetAlpha,
        8 => BlendFactor::OneMinusTargetAlpha,
        9 => BlendFactor::TargetColour,
        10 => BlendFactor::OneMinusTargetColour,
        11 => BlendFactor::SourceAlphaSaturate,
        _ => BlendFactor::One,
    }
}

pub(super) fn compare_op(function: u32) -> CompareOp {
    // As the rasteriser's `compare`.
    match function {
        1 => CompareOp::Never,
        2 => CompareOp::Less,
        3 => CompareOp::Equal,
        4 => CompareOp::LessOrEqual,
        5 => CompareOp::Greater,
        6 => CompareOp::NotEqual,
        7 => CompareOp::GreaterOrEqual,
        _ => CompareOp::Always,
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
    ) -> Result<Sampler, String> {
        self.device.create_sampler(linear, clamp, mips)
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
        let levels = if self.mip_levels {
            mip_levels::level_count(width as usize, height as usize) as u32
        } else {
            1
        };
        self.device.create_texture_levels(
            COLOUR_FORMAT,
            width,
            height,
            TextureUsage::SAMPLER,
            levels,
        )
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

    pub(super) fn pipeline(&mut self, key: PipelineKey) -> Result<Pipeline, String> {
        if let Some(&pipeline) = self.pipelines.get(&key) {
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
                    3 => CullMode::Back,
                    2 => CullMode::Front,
                    _ => CullMode::None,
                },
                // The triangles the game shows are clockwise on the screen.
                clockwise_front: true,
                // Clamped where the device can (see `Device::create`), clipped where it cannot.
                clamp_depth: true,
            },
            depth: Some(DepthTest {
                format: DEPTH_FORMAT,
                compare: compare_op(key.depth_function),
                write: key.depth_write,
            }),
            ..PipelineSpec::replacing(COLOUR_FORMAT)
        };
        let pipeline = self
            .device
            .create_pipeline(self.scene_vert, self.scene_frag, &spec)?;
        self.pipelines.insert(key, pipeline);
        Ok(pipeline)
    }
}
