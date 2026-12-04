//! What the pixel stage's render states mean: the comparison of the depth and alpha tests, the
//! blend's factors, the culling, and how a texel and a colour make a pixel. The renderers decode the states' numbers here, and
//! the shaders are given the same codes.

/// A test's comparison (Direct3D's numbering): the pixel stays where `value <op> reference`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Comparison {
    Never = 1,
    Less = 2,
    Equal = 3,
    LessOrEqual = 4,
    Greater = 5,
    NotEqual = 6,
    GreaterOrEqual = 7,
    Always = 8,
}

impl Comparison {
    /// Every comparison, in numbering order.
    pub const ALL: [Comparison; 8] = [
        Comparison::Never,
        Comparison::Less,
        Comparison::Equal,
        Comparison::LessOrEqual,
        Comparison::Greater,
        Comparison::NotEqual,
        Comparison::GreaterOrEqual,
        Comparison::Always,
    ];

    /// The comparison a state's number stands for; a number that is none (0, 9 and up) passes
    /// everything, as `Always`.
    pub fn of(state: u32) -> Comparison {
        match state {
            1 => Comparison::Never,
            2 => Comparison::Less,
            3 => Comparison::Equal,
            4 => Comparison::LessOrEqual,
            5 => Comparison::Greater,
            6 => Comparison::NotEqual,
            7 => Comparison::GreaterOrEqual,
            _ => Comparison::Always,
        }
    }

    /// The comparison's number.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Whether `value` stays against `reference`.
    pub fn keeps(self, value: f32, reference: f32) -> bool {
        match self {
            Comparison::Never => false,
            Comparison::Less => value < reference,
            Comparison::Equal => value == reference,
            Comparison::LessOrEqual => value <= reference,
            Comparison::Greater => value > reference,
            Comparison::NotEqual => value != reference,
            Comparison::GreaterOrEqual => value >= reference,
            Comparison::Always => true,
        }
    }

    /// Whether a value equal to the reference stays: the depth test passes again at the depth
    /// a fragment has just written.
    pub fn keeps_equal(self) -> bool {
        self.keeps(0.5, 0.5)
    }
}

/// A blend's source or target factor (Direct3D's numbering).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum BlendFactor {
    Zero = 1,
    One = 2,
    SourceColour = 3,
    OneMinusSourceColour = 4,
    SourceAlpha = 5,
    OneMinusSourceAlpha = 6,
    TargetAlpha = 7,
    OneMinusTargetAlpha = 8,
    TargetColour = 9,
    OneMinusTargetColour = 10,
    /// The smaller of the source alpha and the target's alpha left; alpha 1.
    SourceAlphaSaturate = 11,
}

impl BlendFactor {
    /// The factor a state's number stands for; a number that is none (0 and 12 up) is `One`.
    pub fn of(state: u32) -> BlendFactor {
        match state {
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

    /// The factor's number.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// A blend a shader can make itself, for a pass it draws onto what is behind (`ShaderBlend::of`):
/// the target's colour and alpha are read, the blend made, and the result written.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ShaderBlend {
    /// The pass's colour is what the target holds afterwards.
    Replace,
    /// The pass's colour by its alpha over the target (source alpha / inverse source alpha).
    ByAlpha,
    /// The pass's colour times its alpha added to the target's (source alpha / one).
    Additive,
}

impl ShaderBlend {
    /// The blend that `factors` (the source's and the target's; `None`: no blend) stand for, when
    /// it is one of the two.
    pub fn of(factors: Option<(BlendFactor, BlendFactor)>) -> Option<ShaderBlend> {
        match factors {
            None | Some((BlendFactor::One, BlendFactor::Zero)) => Some(ShaderBlend::Replace),
            Some((BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha)) => {
                Some(ShaderBlend::ByAlpha)
            }
            Some((BlendFactor::SourceAlpha, BlendFactor::One)) => Some(ShaderBlend::Additive),
            Some(_) => None,
        }
    }
}

/// Which triangles are dropped by their winding on the screen (Direct3D's numbering).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Culling {
    /// None dropped.
    Off = 1,
    /// The clockwise ones dropped.
    Clockwise = 2,
    /// The counter-clockwise ones dropped.
    CounterClockwise = 3,
}

impl Culling {
    /// The culling a state's number stands for: 0 (never set) is Direct3D's default, the
    /// counter-clockwise ones; any number past the three drops nothing.
    pub fn of(state: u32) -> Culling {
        match state {
            0 | 3 => Culling::CounterClockwise,
            2 => Culling::Clockwise,
            _ => Culling::Off,
        }
    }
}

/// The bits a pixel's alpha is filled with when a texture of `bytes` bytes a pixel has the usual
/// masks (8-bit channels in the order red, green, blue, then alpha or none): `Some(0)` with an
/// alpha mask (the texel's own), `Some(0xFF00_0000)` without one (opaque); `None` for other
/// textures.
pub fn usual_alpha_fill(bytes: usize, masks: &[u32; 4]) -> Option<u32> {
    let colours = bytes == 4 && masks[..3] == [0xFF, 0xFF00, 0xFF_0000];
    match masks[3] {
        0 if colours => Some(0xFF00_0000),
        0xFF00_0000 if colours => Some(0),
        _ => None,
    }
}

/// How a texture's texel and the vertex colour make the pixel.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Mixing {
    /// The texel's colours times the colour's; the alpha is the texel's where the texture has
    /// one, else the colour's (every number not named below).
    Modulate = 0,
    /// The texel alone (the states 1 and 7).
    Texel = 1,
    /// The texel times the colour, the alpha too (the state 4).
    Product = 4,
}

impl Mixing {
    /// The mixing a state's number stands for.
    pub fn of(state: u32) -> Mixing {
        match state {
            1 | 7 => Mixing::Texel,
            4 => Mixing::Product,
            _ => Mixing::Modulate,
        }
    }

    /// The mixing's number, as the shaders are given it.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparisons_keep_what_their_operator_keeps() {
        let (low, high) = (0.25, 0.75);
        let kept =
            |c: Comparison| [(low, high), (high, high), (high, low)].map(|(v, r)| c.keeps(v, r));
        assert_eq!(kept(Comparison::Never), [false; 3]);
        assert_eq!(kept(Comparison::Less), [true, false, false]);
        assert_eq!(kept(Comparison::Equal), [false, true, false]);
        assert_eq!(kept(Comparison::LessOrEqual), [true, true, false]);
        assert_eq!(kept(Comparison::Greater), [false, false, true]);
        assert_eq!(kept(Comparison::NotEqual), [true, false, true]);
        assert_eq!(kept(Comparison::GreaterOrEqual), [false, true, true]);
        assert_eq!(kept(Comparison::Always), [true; 3]);
    }

    #[test]
    fn only_the_comparisons_that_keep_what_is_equal_pass_at_an_equal_depth() {
        let equal_keepers: Vec<_> = Comparison::ALL
            .into_iter()
            .filter(|c| c.keeps_equal())
            .collect();
        assert_eq!(
            equal_keepers,
            [
                Comparison::Equal,
                Comparison::LessOrEqual,
                Comparison::GreaterOrEqual,
                Comparison::Always
            ]
        );
    }

    #[test]
    fn a_shader_makes_the_blends_that_replace_or_go_by_alpha() {
        use BlendFactor::*;
        assert_eq!(ShaderBlend::of(None), Some(ShaderBlend::Replace));
        assert_eq!(
            ShaderBlend::of(Some((One, Zero))),
            Some(ShaderBlend::Replace)
        );
        assert_eq!(
            ShaderBlend::of(Some((SourceAlpha, OneMinusSourceAlpha))),
            Some(ShaderBlend::ByAlpha)
        );
        assert_eq!(
            ShaderBlend::of(Some((SourceAlpha, One))),
            Some(ShaderBlend::Additive)
        );
        // Plain adding, multiplying and the swapped factors are not made by the shader.
        assert_eq!(ShaderBlend::of(Some((One, One))), None);
        assert_eq!(ShaderBlend::of(Some((Zero, SourceColour))), None);
        assert_eq!(
            ShaderBlend::of(Some((OneMinusSourceAlpha, SourceAlpha))),
            None
        );
    }

    #[test]
    fn a_number_that_is_no_comparison_keeps_everything() {
        for state in [0, 9, 10, u32::MAX] {
            assert_eq!(Comparison::of(state), Comparison::Always);
        }
        for comparison in Comparison::ALL {
            assert_eq!(Comparison::of(u32::from(comparison.code())), comparison);
        }
    }

    #[test]
    fn the_factors_and_cullings_numbers() {
        for number in 1..=11u32 {
            assert_eq!(u32::from(BlendFactor::of(number).code()), number);
        }
        assert_eq!(BlendFactor::of(0), BlendFactor::One);
        assert_eq!(BlendFactor::of(12), BlendFactor::One);
        assert_eq!(
            [0, 1, 2, 3, 4, 7].map(Culling::of),
            [
                Culling::CounterClockwise,
                Culling::Off,
                Culling::Clockwise,
                Culling::CounterClockwise,
                Culling::Off,
                Culling::Off
            ]
        );
    }

    #[test]
    fn usual_masks_fill_the_alpha() {
        let usual = [0xFF, 0xFF00, 0xFF_0000];
        assert_eq!(
            usual_alpha_fill(4, &[usual[0], usual[1], usual[2], 0]),
            Some(0xFF00_0000)
        );
        assert_eq!(
            usual_alpha_fill(4, &[usual[0], usual[1], usual[2], 0xFF00_0000]),
            Some(0)
        );
        assert_eq!(
            usual_alpha_fill(4, &[usual[0], usual[1], usual[2], 0xF000]),
            None
        );
        assert_eq!(usual_alpha_fill(4, &[0xFF_0000, 0xFF00, 0xFF, 0]), None);
        assert_eq!(
            usual_alpha_fill(2, &[usual[0], usual[1], usual[2], 0]),
            None
        );
    }

    #[test]
    fn the_mixings_numbers() {
        assert_eq!(Mixing::of(1), Mixing::Texel);
        assert_eq!(Mixing::of(7), Mixing::Texel);
        assert_eq!(Mixing::of(4), Mixing::Product);
        for state in [0, 2, 3, 5, 6, 8, 100] {
            assert_eq!(Mixing::of(state), Mixing::Modulate);
        }
        assert_eq!(
            [Mixing::Modulate, Mixing::Texel, Mixing::Product].map(Mixing::code),
            [0, 1, 4]
        );
    }
}
