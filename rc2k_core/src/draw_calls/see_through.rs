//! What is already noted made see-through as one thing (a network race's ghost cars): its fans
//! first written to the depth buffer alone, then drawn over what is behind with their alpha
//! lowered. So only the nearest side of the thing is seen, not its inside through its outside.

use super::render_state::StateWords;
use crate::scene::render_states::{
    ALPHA_BLEND_ENABLE, ALPHA_REFERENCE, ALPHA_TEST_ENABLE, DEST_BLEND, FOG_COLOUR, FOG_ENABLE,
    SRC_BLEND, TEXTURE_MAP_BLEND, Z_WRITE_ENABLE,
};

/// The blend's numbers (`pixel::BlendFactor`) and the mixing's (`pixel::Mixing`).
const ZERO: u32 = 1;
const ONE: u32 = 2;
const SOURCE_ALPHA: u32 = 5;
const ONE_MINUS_SOURCE_ALPHA: u32 = 6;
const PRODUCT: u32 = 4;

fn blends(words: &StateWords) -> bool {
    words[ALPHA_BLEND_ENABLE as usize] != 0
}

/// Whether a fan with these states takes its strength from its alpha (else, blended by its
/// colour, from the colour: the gloss).
fn by_alpha(words: &StateWords) -> bool {
    !blends(words) || words[SRC_BLEND as usize] == SOURCE_ALPHA
}

/// The states `words` for the pass that writes the depth and leaves the picture as it is.
pub fn depth_only(words: &StateWords) -> StateWords {
    let mut out = *words;
    out[ALPHA_BLEND_ENABLE as usize] = 1;
    out[SRC_BLEND as usize] = ZERO;
    out[DEST_BLEND as usize] = ONE;
    out[FOG_ENABLE as usize] = 0;
    out[FOG_COLOUR as usize] = 0;
    out
}

/// Whether a fan with these states and corner colours hides what of the thing is behind it: not
/// the gloss and what is laid on a face, which write no depth, and not glass (a corner's alpha
/// below full), through which the inside is seen as in the solid thing.
pub fn hides(words: &StateWords, colours: impl IntoIterator<Item = u32>) -> bool {
    let glass =
        blends(words) && by_alpha(words) && colours.into_iter().any(|colour| colour >> 24 != 0xFF);
    words[Z_WRITE_ENABLE as usize] != 0 && !glass
}

/// `depth_only` for a fan none of whose pixels the alpha test leaves out: it needs no picture.
pub fn whole_depth_only(words: &StateWords) -> StateWords {
    let mut out = depth_only(words);
    out[ALPHA_TEST_ENABLE as usize] = 0;
    out[ALPHA_REFERENCE as usize] = 0;
    out[TEXTURE_MAP_BLEND as usize] = PRODUCT;
    out
}

/// `value` (0 to 255) of a thing drawn with `strength` (255: as it is).
fn scaled(value: u32, strength: u8) -> u32 {
    (value * u32::from(strength) + 127) / 255
}

/// The states `words` for a fan drawn with `strength`: blended by the texel's alpha times the
/// corner's, the alpha test's reference lowered as much, so that it keeps the same pixels.
pub fn faded_states(words: &StateWords, strength: u8) -> StateWords {
    let mut out = *words;
    if !by_alpha(words) {
        return out;
    }
    if !blends(words) {
        out[ALPHA_BLEND_ENABLE as usize] = 1;
        out[SRC_BLEND as usize] = SOURCE_ALPHA;
        out[DEST_BLEND as usize] = ONE_MINUS_SOURCE_ALPHA;
    }
    out[TEXTURE_MAP_BLEND as usize] = PRODUCT;
    out[ALPHA_REFERENCE as usize] = scaled(words[ALPHA_REFERENCE as usize] & 0xFF, strength);
    out
}

/// A corner's colour (alpha in the top byte) of a fan with the states `words` (as they were)
/// drawn with `strength`.
pub fn faded_colour(words: &StateWords, colour: u32, strength: u8) -> u32 {
    if by_alpha(words) {
        // A fan that is not blended is opaque whatever its corners' alpha says.
        let alpha = if blends(words) { colour >> 24 } else { 0xFF };
        return colour & 0x00FF_FFFF | scaled(alpha, strength) << 24;
    }
    [0, 8, 16]
        .into_iter()
        .fold(colour & 0xFF00_0000, |out, at| {
            out | scaled(colour >> at & 0xFF, strength) << at
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_calls::pixel::{BlendFactor, Mixing};
    use crate::draw_calls::render_state::{DrawState, STATES};
    use crate::scene::render_states::Z_FUNC;

    fn with(settings: &[(u32, u32)]) -> StateWords {
        let mut words = [0; STATES];
        for &(state, value) in settings {
            words[state as usize] = value;
        }
        words
    }

    fn by_alpha_words() -> StateWords {
        with(&[
            (ALPHA_BLEND_ENABLE, 1),
            (SRC_BLEND, 5),
            (DEST_BLEND, 6),
            (TEXTURE_MAP_BLEND, 2),
            (ALPHA_REFERENCE, 0x80),
            (Z_WRITE_ENABLE, 1),
            (Z_FUNC, 4),
        ])
    }

    #[test]
    fn the_depth_pass_changes_no_colour_and_keeps_the_depths_states() {
        let words = by_alpha_words();
        let (was, is) = (DrawState::of(&words), DrawState::of(&depth_only(&words)));
        assert_eq!(
            is.blend_factors(),
            Some((BlendFactor::Zero, BlendFactor::One))
        );
        assert_eq!(
            (is.depth_write, is.depth_function, is.alpha_reference),
            (was.depth_write, was.depth_function, was.alpha_reference)
        );
    }

    #[test]
    fn glass_and_gloss_hide_nothing_and_the_rest_does() {
        let words = by_alpha_words();
        let (full, glass) = ([0xFF12_3456; 3], [0xFF12_3456, 0x6012_3456, 0xFF12_3456]);
        assert!(hides(&words, full));
        assert!(!hides(&words, glass));
        let mut no_write = words;
        no_write[Z_WRITE_ENABLE as usize] = 0;
        assert!(!hides(&no_write, full));
        // A fan that is not blended is opaque whatever its corners' alpha says.
        assert!(hides(&with(&[(Z_WRITE_ENABLE, 1)]), glass));
    }

    #[test]
    fn a_fan_blended_by_alpha_keeps_its_blend_and_loses_alpha() {
        let words = by_alpha_words();
        let is = DrawState::of(&faded_states(&words, 0x80));
        assert_eq!(
            is.blend_factors(),
            Some((BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha))
        );
        assert_eq!((is.mixing, is.alpha_reference), (Mixing::Product, 0x40));
        assert_eq!(faded_colour(&words, 0xFF12_3456, 0x80), 0x8012_3456);
        assert_eq!(faded_colour(&words, 0x4012_3456, 0x80), 0x2012_3456);
        // At full strength the colour is as it was.
        assert_eq!(faded_colour(&words, 0x4012_3456, 0xFF), 0x4012_3456);
    }

    #[test]
    fn an_opaque_fan_becomes_blended_whatever_its_corners_alpha() {
        let words = with(&[(TEXTURE_MAP_BLEND, 2)]);
        let is = DrawState::of(&faded_states(&words, 0x80));
        assert_eq!(
            is.blend_factors(),
            Some((BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha))
        );
        assert_eq!(faded_colour(&words, 0x0012_3456, 0x80), 0x8012_3456);
    }

    #[test]
    fn a_gloss_loses_colour_not_alpha() {
        let words = with(&[(ALPHA_BLEND_ENABLE, 1), (SRC_BLEND, 1), (DEST_BLEND, 4)]);
        assert_eq!(faded_states(&words, 0x80), words);
        assert_eq!(faded_colour(&words, 0xFFFF_8000, 0x80), 0xFF80_4000);
    }
}
