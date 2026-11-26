//! What the pixel stage's render states mean: the comparison of the depth and alpha tests and
//! how a texel and a colour make a pixel. The renderers decode the states' numbers here, and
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
    fn a_number_that_is_no_comparison_keeps_everything() {
        for state in [0, 9, 10, u32::MAX] {
            assert_eq!(Comparison::of(state), Comparison::Always);
        }
        for comparison in Comparison::ALL {
            assert_eq!(Comparison::of(u32::from(comparison.code())), comparison);
        }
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
