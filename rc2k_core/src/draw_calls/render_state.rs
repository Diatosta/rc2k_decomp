//! The render states a drawn fan carries: the game's 0x40 state words as the device keeps them,
//! and the decoded record every renderer reads (`DrawState`), made once where the fan is noted.
//! The rasteriser, the batches and the diagnostics read its fields, never state numbers.

use super::pixel::{BlendFactor, Comparison, Culling, Mixing};
use crate::scene::render_states::{
    ALPHA_BLEND_ENABLE, ALPHA_FUNC, ALPHA_REFERENCE, ALPHA_TEST_ENABLE, CULL_MODE, DEST_BLEND,
    FOG_COLOUR, FOG_ENABLE, SRC_BLEND, TEXTURE_ADDRESS, TEXTURE_MAG, TEXTURE_MAP_BLEND,
    TEXTURE_MIN, TEXTURE_WINDOW, Z_ENABLE, Z_FUNC, Z_WRITE_ENABLE,
};

/// How many render states the device keeps (the states the game uses are all below this).
pub const STATES: usize = 0x40;

/// The state words, each state at its own number.
pub type StateWords = [u32; STATES];

/// The texture filter number that samples between texels.
const FILTER_LINEAR: u32 = 2;
/// The minifying filter numbers that sample between texels, the last of them with the smaller
/// levels of the texture.
const MINIFY_LINEAR: [u32; 3] = [FILTER_LINEAR, 5, 6];
/// The minifying filter number that reads the smaller levels (mipmapping).
const MINIFY_MIPMAPPED: u32 = 6;
/// The texture addressing number that clamps to the edge in place of repeating.
const ADDRESS_CLAMP: u32 = 3;

/// What a fan's draw reads of the render states.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DrawState {
    pub cull: Culling,
    pub depth_test: bool,
    /// The depth test's comparison as the state says (whether the test is on or not).
    pub depth_function: Comparison,
    pub depth_write: bool,
    pub alpha_test: bool,
    /// The alpha test's comparison as the state says (whether the test is on or not).
    pub alpha_function: Comparison,
    /// The alpha test's reference, 0 to 255.
    pub alpha_reference: u8,
    pub blend: bool,
    /// The blend's factors as the states say (whether the blend is on or not).
    pub source_blend: BlendFactor,
    pub target_blend: BlendFactor,
    pub fog: bool,
    /// The fog's colour, alpha in the top byte, then red, green, blue.
    pub fog_colour: u32,
    pub mixing: Mixing,
    /// Texels are sampled between, when either filter asks for it (which applies would be
    /// the pixel's footprint; the game sets both alike).
    pub linear: bool,
    /// The minifying filter reads the smaller levels of a texture that has them.
    pub mipmapped: bool,
    /// Texture coordinates past the edge read the edge texel in place of wrapping.
    pub clamped: bool,
    /// The place of the page the picture wraps in, instead of the whole page: the bits of the four
    /// floats (see `TEXTURE_WINDOW`, `window`). `None` for everything the game itself draws.
    pub window: Option<[u32; 4]>,
}

impl DrawState {
    /// The record the state words `words` make.
    pub fn of(words: &StateWords) -> DrawState {
        let word = |state: u32| words[state as usize];
        DrawState {
            cull: Culling::of(word(CULL_MODE)),
            depth_test: word(Z_ENABLE) != 0,
            depth_function: Comparison::of(word(Z_FUNC)),
            depth_write: word(Z_WRITE_ENABLE) != 0,
            alpha_test: word(ALPHA_TEST_ENABLE) != 0,
            alpha_function: Comparison::of(word(ALPHA_FUNC)),
            alpha_reference: (word(ALPHA_REFERENCE) & 0xFF) as u8,
            blend: word(ALPHA_BLEND_ENABLE) != 0,
            source_blend: BlendFactor::of(word(SRC_BLEND)),
            target_blend: BlendFactor::of(word(DEST_BLEND)),
            fog: word(FOG_ENABLE) != 0,
            fog_colour: word(FOG_COLOUR),
            mixing: Mixing::of(word(TEXTURE_MAP_BLEND)),
            linear: word(TEXTURE_MAG) == FILTER_LINEAR
                || MINIFY_LINEAR.contains(&word(TEXTURE_MIN)),
            mipmapped: word(TEXTURE_MIN) == MINIFY_MIPMAPPED,
            clamped: word(TEXTURE_ADDRESS) == ADDRESS_CLAMP,
            window: Some(TEXTURE_WINDOW.map(word)).filter(|&words| {
                super::texture_window::is_set(super::texture_window::floats(words))
            }),
        }
    }

    /// The place of the page the picture repeats in, when the face has one of its own.
    pub fn window(&self) -> Option<super::texture_window::Window> {
        self.window.map(super::texture_window::floats)
    }

    /// The depth test's comparison as a draw applies it: always when the test is off (writing
    /// goes on regardless, which a GPU's switched-off test would stop).
    pub fn applied_depth_function(&self) -> Comparison {
        if self.depth_test {
            self.depth_function
        } else {
            Comparison::Always
        }
    }

    /// The blend's source and target factors; `None` when the blend is off.
    pub fn blend_factors(&self) -> Option<(BlendFactor, BlendFactor)> {
        self.blend.then_some((self.source_blend, self.target_blend))
    }
}

impl Default for DrawState {
    /// The record of states none of which was ever set.
    fn default() -> Self {
        DrawState::of(&[0; STATES])
    }
}

/// A fan's render states: the words, and what they decode to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RenderState {
    words: StateWords,
    draw: DrawState,
}

impl RenderState {
    pub fn new(words: StateWords) -> RenderState {
        RenderState {
            draw: DrawState::of(&words),
            words,
        }
    }

    /// The state words, each state at its own number.
    pub fn words(&self) -> &StateWords {
        &self.words
    }

    /// What the draw reads.
    pub fn draw(&self) -> &DrawState {
        &self.draw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(settings: &[(u32, u32)]) -> StateWords {
        let mut words = [0; STATES];
        for &(state, value) in settings {
            words[state as usize] = value;
        }
        words
    }

    #[test]
    fn states_never_set_decode_to_the_defaults() {
        let state = DrawState::default();
        assert_eq!(state.cull, Culling::CounterClockwise);
        assert!(!state.depth_test && !state.depth_write && !state.alpha_test);
        assert!(!state.blend && !state.fog && !state.linear && !state.mipmapped && !state.clamped);
        assert_eq!(state.depth_function, Comparison::Always);
        assert_eq!(state.alpha_function, Comparison::Always);
        assert_eq!(state.mixing, Mixing::Modulate);
        assert_eq!(state.blend_factors(), None);
    }

    #[test]
    fn each_state_decodes_to_its_field() {
        let state = DrawState::of(&with(&[
            (Z_ENABLE, 1),
            (Z_FUNC, 4),
            (Z_WRITE_ENABLE, 1),
            (ALPHA_TEST_ENABLE, 1),
            (ALPHA_FUNC, 7),
            (ALPHA_REFERENCE, 0x1234_5680),
            (ALPHA_BLEND_ENABLE, 1),
            (SRC_BLEND, 5),
            (DEST_BLEND, 6),
            (FOG_ENABLE, 1),
            (FOG_COLOUR, 0xFF80_4020),
            (TEXTURE_MAP_BLEND, 4),
            (CULL_MODE, 2),
            (TEXTURE_ADDRESS, 3),
        ]));
        assert_eq!(state.cull, Culling::Clockwise);
        assert_eq!(state.applied_depth_function(), Comparison::LessOrEqual);
        assert!(state.depth_write && state.alpha_test && state.fog && state.clamped);
        assert_eq!(state.alpha_function, Comparison::GreaterOrEqual);
        assert_eq!(state.alpha_reference, 0x80);
        assert_eq!(
            state.blend_factors(),
            Some((BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha))
        );
        assert_eq!(state.fog_colour, 0xFF80_4020);
        assert_eq!(state.mixing, Mixing::Product);
    }

    #[test]
    fn a_texture_window_is_the_four_states_and_never_set_is_none() {
        assert_eq!(DrawState::default().window(), None);
        let [a, b, c, d] = TEXTURE_WINDOW;
        let bits = |x: f32| x.to_bits();
        let set = DrawState::of(&with(&[
            (a, bits(0.25)),
            (b, bits(0.5)),
            (c, bits(0.5)),
            (d, bits(0.75)),
        ]));
        assert_eq!(set.window(), Some([0.25, 0.5, 0.5, 0.75]));
        // A window that holds no place is none.
        let flat = with(&[
            (a, bits(0.5)),
            (b, bits(0.5)),
            (c, bits(0.5)),
            (d, bits(0.75)),
        ]);
        assert_eq!(DrawState::of(&flat).window(), None);
    }

    #[test]
    fn a_depth_test_that_is_off_applies_always() {
        let off = DrawState::of(&with(&[(Z_FUNC, 4)]));
        assert_eq!(off.depth_function, Comparison::LessOrEqual);
        assert_eq!(off.applied_depth_function(), Comparison::Always);
    }

    #[test]
    fn the_filters_say_linear_and_mipmapped() {
        let filters = |mag, min| DrawState::of(&with(&[(TEXTURE_MAG, mag), (TEXTURE_MIN, min)]));
        assert!(!filters(1, 1).linear);
        assert!(filters(2, 1).linear);
        for min in [2, 5, 6] {
            assert!(filters(1, min).linear, "{min}");
        }
        assert!(!filters(1, 3).linear);
        assert!(filters(2, 6).mipmapped && !filters(2, 2).mipmapped);
    }

    #[test]
    fn a_render_state_keeps_its_words() {
        let words = with(&[(Z_ENABLE, 1), (FOG_COLOUR, 7)]);
        let state = RenderState::new(words);
        assert_eq!(state.words(), &words);
        assert_eq!(state.draw(), &DrawState::of(&words));
    }
}
