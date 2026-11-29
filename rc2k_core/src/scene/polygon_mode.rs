//! The polygon modes: how a polygon is shaded and which of its two textures and sets of
//! coordinates its passes take. A face's mode is held as a word in the face's work record.

/// A polygon's mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolygonMode {
    /// The material's colour alone.
    Plain = 0,
    /// The light times the colour, with the first texture.
    Lit = 2,
    /// `Lit`, then the second texture blended over it.
    Blended = 3,
    /// `Lit`, then the second texture added to it.
    Added = 4,
    /// `Lit`, then the second texture as a gloss.
    Glossed = 5,
    /// The material's colour with its alpha.
    Translucent = 6,
    /// The second texture alone, blended.
    BlendedAlone = 8,
    /// The second texture alone, added.
    AddedAlone = 9,
    /// The second texture alone, as a gloss.
    GlossedAlone = 0xA,
}

/// The word of the mode a faded polygon's first pass is drawn in: no mode draws anything.
pub const FADE_PASS_WORD: u32 = 7;

impl PolygonMode {
    /// The mode a word stands for; none for a word that draws nothing.
    pub fn from_word(word: u32) -> Option<Self> {
        Some(match word {
            0 => Self::Plain,
            2 => Self::Lit,
            3 => Self::Blended,
            4 => Self::Added,
            5 => Self::Glossed,
            6 => Self::Translucent,
            8 => Self::BlendedAlone,
            9 => Self::AddedAlone,
            0xA => Self::GlossedAlone,
            _ => return None,
        })
    }

    /// The mode's word.
    pub const fn word(self) -> u32 {
        self as u32
    }

    /// The mode a two-texture mode falls back to when a texture is missing: `Lit` without the
    /// second (the second side not drawn), its own alone-mode without the first (the first
    /// side's switch 0); none for the other modes and for both present.
    pub fn without_missing_texture(self, first: bool, second: bool) -> Option<Self> {
        let alone = match self {
            Self::Blended => Self::BlendedAlone,
            Self::Added => Self::AddedAlone,
            Self::Glossed => Self::GlossedAlone,
            _ => return None,
        };
        if !second {
            Some(Self::Lit)
        } else if !first {
            Some(alone)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_the_modes() {
        for word in 0..=0xB {
            match PolygonMode::from_word(word) {
                Some(mode) => assert_eq!(mode.word(), word),
                None => assert!([1, 7, 0xB].contains(&word)),
            }
        }
        assert_eq!(PolygonMode::from_word(FADE_PASS_WORD), None);
    }

    #[test]
    fn a_missing_texture_changes_the_two_texture_modes_only() {
        use PolygonMode::*;
        assert_eq!(Blended.without_missing_texture(true, true), None);
        assert_eq!(Blended.without_missing_texture(true, false), Some(Lit));
        assert_eq!(Blended.without_missing_texture(false, false), Some(Lit));
        assert_eq!(
            Blended.without_missing_texture(false, true),
            Some(BlendedAlone)
        );
        assert_eq!(Added.without_missing_texture(false, true), Some(AddedAlone));
        assert_eq!(
            Glossed.without_missing_texture(false, true),
            Some(GlossedAlone)
        );
        assert_eq!(Lit.without_missing_texture(false, false), None);
        assert_eq!(Plain.without_missing_texture(false, true), None);
    }
}
