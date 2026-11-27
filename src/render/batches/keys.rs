use super::*;

/// What makes up a pipeline. The comparisons and factors are Direct3D's numbers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PipelineKey {
    /// Direct3D's culling: 1 none, 2 clockwise, 3 counter-clockwise on the screen.
    pub cull: u32,
    /// The depth test's comparison (always, when the test is off: writing goes on regardless,
    /// which a GPU's switched-off test would stop).
    pub depth_function: u32,
    pub depth_write: bool,
    /// The blend's source and target factors.
    pub blend: Option<(u32, u32)>,
    /// False for a depth clear: only the depth is written.
    pub colour: bool,
}

/// Which of a pipeline's states a key sets differently from the key before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PipelineChange {
    pub cull: bool,
    pub depth_function: bool,
    pub depth_write: bool,
    pub blend: bool,
    pub colour: bool,
}

impl PipelineKey {
    /// The face a GL culling mode drops (`GL_FRONT` 0x0404 or `GL_BACK` 0x0405), `None` when
    /// culling is off.
    pub fn cull_face(&self) -> Option<u32> {
        match self.cull {
            3 => Some(0x0405),
            2 => Some(0x0404),
            _ => None,
        }
    }

    /// The GL depth comparison (`GL_NEVER` .. `GL_ALWAYS`) of the key's number; a number that
    /// is no comparison passes, as the rasteriser's.
    pub fn depth_func(&self) -> u32 {
        const GL_NEVER: u32 = 0x0200;
        GL_NEVER + u32::from(Comparison::of(self.depth_function).code() - Comparison::Never.code())
    }

    /// The states that must be set after `was` (all of them when nothing was set yet). A
    /// state whose GL value is the same stays out, even when the key's number differs.
    pub fn changes_from(&self, was: Option<&PipelineKey>) -> PipelineChange {
        match was {
            None => PipelineChange {
                cull: true,
                depth_function: true,
                depth_write: true,
                blend: true,
                colour: true,
            },
            Some(was) => PipelineChange {
                cull: self.cull_face() != was.cull_face(),
                depth_function: self.depth_func() != was.depth_func(),
                depth_write: self.depth_write != was.depth_write,
                blend: self.blend != was.blend,
                colour: self.colour != was.colour,
            },
        }
    }
}

/// The pixel shader's values (`scene.frag`'s `Pixel`).
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PixelValues {
    pub fog_colour: [f32; 4],
    pub alpha_reference: f32,
    pub alpha_function: i32,
    pub mixing: i32,
    pub flags: i32,
}

impl PixelValues {
    /// The mixing as both pixel shaders' uniforms hold it: one of the `MIXING_*` codes, whichever
    /// state numbers stand for it.
    pub fn shader_mixing(&self) -> i32 {
        i32::from(Mixing::of(self.mixing as u32).code())
    }

    /// The values' dwords as the shader's uniform block holds them.
    #[cfg(not(handheld))]
    pub fn to_words(self) -> [u32; 8] {
        let [red, green, blue, alpha] = self.fog_colour;
        [
            red.to_bits(),
            green.to_bits(),
            blue.to_bits(),
            alpha.to_bits(),
            self.alpha_reference.to_bits(),
            self.alpha_function as u32,
            self.shader_mixing() as u32,
            self.flags as u32,
        ]
    }
}

// The bits of a pass's flags.
pub(super) const TEXTURED: i32 = 1;
pub(super) const TEXTURE_HAS_ALPHA: i32 = 2;
pub(super) const FOG: i32 = 4;
/// The batch draws a second pass over its first in the same draw (`Batch::second`).
pub const SECOND: i32 = 8;

/// The `#define` lines that give the pixel shader its names for the numbers it decodes: each
/// alpha test's comparison, each mixing and each flag bit, from the same values the batches
/// carry. They come first in every program's defines.
pub(super) fn pixel_constants() -> String {
    let mut lines = String::new();
    let mut define = |name: &str, value: i32| lines += &format!("#define {name} {value}\n");
    for (name, comparison) in [
        ("ALPHA_NEVER", Comparison::Never),
        ("ALPHA_LESS", Comparison::Less),
        ("ALPHA_EQUAL", Comparison::Equal),
        ("ALPHA_LESS_OR_EQUAL", Comparison::LessOrEqual),
        ("ALPHA_GREATER", Comparison::Greater),
        ("ALPHA_NOT_EQUAL", Comparison::NotEqual),
        ("ALPHA_GREATER_OR_EQUAL", Comparison::GreaterOrEqual),
    ] {
        define(name, comparison.code().into());
    }
    for (name, mixing) in [
        ("MIXING_MODULATE", Mixing::Modulate),
        ("MIXING_TEXEL", Mixing::Texel),
        ("MIXING_PRODUCT", Mixing::Product),
    ] {
        define(name, mixing.code().into());
    }
    for (name, flag) in [
        ("FLAG_TEXTURED", TEXTURED),
        ("FLAG_TEXTURE_HAS_ALPHA", TEXTURE_HAS_ALPHA),
        ("FLAG_FOG", FOG),
        ("FLAG_SECOND", SECOND),
    ] {
        define(name, flag);
    }
    lines
}

/// `source` with `defines` (whole `#define` lines) after its `#version` line, which must stay
/// the first.
pub fn with_defines(source: &str, defines: &str) -> String {
    match source.split_once('\n') {
        Some((version, rest)) => format!("{version}\n{defines}{rest}"),
        None => source.to_string(),
    }
}

/// What of one pass's values a pixel shader can be made for, in place of reading them for
/// every pixel: values that draw the same pixels have the same kind.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PassKind {
    /// The alpha test's comparison; `None` when the test discards nothing.
    pub alpha_test: Option<Comparison>,
    /// How the texel and the colour make the pixel; `Modulate` without a texture.
    pub mixing: Mixing,
    pub textured: bool,
    /// The alpha is the texel's (only where `mixing` is `Modulate`).
    pub texel_alpha: bool,
    pub fog: bool,
}

impl PassKind {
    /// The kind of `values`; `discard_free`: the pass's alpha test is known to keep every pixel.
    pub fn of(values: &PixelValues, discard_free: bool) -> PassKind {
        let textured = values.flags & TEXTURED != 0;
        let mixing = if textured {
            Mixing::of(values.mixing as u32)
        } else {
            Mixing::Modulate
        };
        PassKind {
            alpha_test: match Comparison::of(values.alpha_function as u32) {
                Comparison::Always => None,
                function => (!discard_free).then_some(function),
            },
            mixing,
            textured,
            texel_alpha: textured
                && mixing == Mixing::Modulate
                && values.flags & TEXTURE_HAS_ALPHA != 0,
            fog: values.flags & FOG != 0,
        }
    }

    /// The alpha test's comparison as the shader's number (0: no test).
    pub(super) fn alpha_code(&self) -> u8 {
        self.alpha_test.map_or(0, Comparison::code)
    }

    /// The kind as the shader's `flags` holds it.
    pub(super) fn flags(&self) -> i32 {
        let bit = |on: bool, flag: i32| if on { flag } else { 0 };
        bit(self.textured, TEXTURED) | bit(self.texel_alpha, TEXTURE_HAS_ALPHA) | bit(self.fog, FOG)
    }
}

/// What of a batch the scene's pixel shader can be made for: its pass's kind and, with a
/// second pass, that one's.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ShaderKind {
    pub first: PassKind,
    pub second: Option<PassKind>,
}

impl ShaderKind {
    pub fn of(batch: &Batch) -> ShaderKind {
        ShaderKind {
            first: PassKind::of(&batch.values, batch.discard_free),
            second: batch
                .second
                .map(|second| PassKind::of(&second.values, false)),
        }
    }

    /// The `#define` lines that make the scene's shaders this kind's: the passes' numbers as
    /// constants, and which of the vertex's values a pass reads at all.
    pub fn defines(&self) -> String {
        let mut lines = pixel_constants();
        lines += &format!(
            "#define MADE_FOR_KIND\n#define ALPHA_FUNCTION {}\n#define MIXING {}\n#define FLAGS {}\n",
            self.first.alpha_code(),
            self.first.mixing.code(),
            self.first.flags() | if self.second.is_some() { SECOND } else { 0 },
        );
        let mut define = |on: bool, name: &str| {
            if on {
                lines += &format!("#define {name}\n");
            }
        };
        define(self.first.alpha_test.is_none(), "NO_DISCARD");
        define(self.first.textured, "FIRST_TEXTURE");
        define(self.first.fog, "FIRST_FOG");
        if let Some(second) = self.second {
            define(true, "SECOND");
            define(second.textured, "SECOND_TEXTURE");
            define(second.fog, "SECOND_FOG");
            lines += &format!(
                "#define ALPHA_FUNCTION2 {}\n#define MIXING2 {}\n#define FLAGS2 {}\n",
                second.alpha_code(),
                second.mixing.code(),
                second.flags(),
            );
        }
        lines
    }

    /// The `#define` lines of the shaders made for every kind: each pass's numbers read for
    /// every pixel, every value of the vertex passed on. `discard_free`: with no alpha test.
    pub fn defines_for_any(discard_free: bool) -> String {
        let mut lines = pixel_constants();
        lines += "#define FIRST_TEXTURE\n#define FIRST_FOG\n#define SECOND\n#define SECOND_TEXTURE\n#define SECOND_FOG\n";
        if discard_free {
            lines += "#define NO_DISCARD\n";
        }
        lines
    }
}
