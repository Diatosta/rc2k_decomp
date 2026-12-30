//! What the GL has to be told when one batch's pipeline key follows another's, and the GL's
//! numbers for the key's states.

use super::*;
use rc2k_core::draw_calls::depth::flipped;
use rc2k_core::draw_calls::pixel::{Comparison, Culling};

/// Which of a pipeline's states a key sets differently from the key before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct PipelineChange {
    pub(super) cull: bool,
    pub(super) depth_function: bool,
    pub(super) depth_write: bool,
    pub(super) blend: bool,
    pub(super) colour: bool,
}

impl PipelineKey {
    /// The face a GL culling mode drops (`GL_FRONT` 0x0404 or `GL_BACK` 0x0405), `None` when
    /// culling is off.
    pub(super) fn cull_face(&self) -> Option<u32> {
        match self.cull {
            Culling::CounterClockwise => Some(0x0405),
            Culling::Clockwise => Some(0x0404),
            Culling::Off => None,
        }
    }

    /// The GL depth comparison (`GL_NEVER` .. `GL_ALWAYS`) of the key's, the other way round: the
    /// depth is a nearness (`rc2k_core::draw_calls::depth`).
    pub(super) fn depth_func(&self) -> u32 {
        const GL_NEVER: u32 = 0x0200;
        GL_NEVER + u32::from(flipped(self.depth_function).code() - Comparison::Never.code())
    }

    /// The states that must be set after `was` (all of them when nothing was set yet). A
    /// state whose GL value is the same stays out, even when the key's number differs.
    pub(super) fn changes_from(&self, was: Option<&PipelineKey>) -> PipelineChange {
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

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::draw_calls::pixel::BlendFactor;

    fn key() -> PipelineKey {
        PipelineKey {
            cull: Culling::Off,
            depth_function: Comparison::LessOrEqual,
            depth_write: true,
            blend: None,
            colour: true,
        }
    }

    #[test]
    fn first_key_sets_everything() {
        let c = key().changes_from(None);
        assert!(c.cull && c.depth_function && c.depth_write && c.blend && c.colour);
    }

    #[test]
    fn same_key_sets_nothing() {
        let c = key().changes_from(Some(&key()));
        assert!(!(c.cull || c.depth_function || c.depth_write || c.blend || c.colour));
    }

    #[test]
    fn only_the_differing_state_is_set() {
        let mut k = key();
        k.blend = Some((BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha));
        let c = k.changes_from(Some(&key()));
        assert_eq!(
            c,
            PipelineChange {
                cull: false,
                depth_function: false,
                depth_write: false,
                blend: true,
                colour: false
            }
        );
        k.depth_write = false;
        k.colour = false;
        let c = k.changes_from(Some(&key()));
        assert!(c.depth_write && c.colour && c.blend && !c.cull && !c.depth_function);
    }

    #[test]
    fn the_culling_and_the_comparison_set_their_gl_states() {
        let mut k = key();
        let mut was = key();
        was.depth_function = Comparison::Always;
        k.depth_function = Comparison::Always;
        let c = k.changes_from(Some(&was));
        assert!(!c.cull && !c.depth_function);
        k.cull = Culling::Clockwise;
        assert!(k.changes_from(Some(&was)).cull);
        assert_eq!(k.cull_face(), Some(0x0404));
        // Less or equal in the game's depth, greater or equal in the nearness.
        assert_eq!(key().depth_func(), 0x0206);
    }
}
