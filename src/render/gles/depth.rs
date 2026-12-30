//! The depth buffers' form: how finely they hold the depth the renderers compare
//! (`rc2k_core::draw_calls::depth`), whose far values are close to 0.

use super::*;

const DEPTH_BIT: u32 = 0x0100;
const DEPTH_COMPONENT24: u32 = 0x81A6;
const DEPTH_COMPONENT32F: u32 = 0x8CAC;

/// How the targets' depth buffers hold their depths.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DepthForm {
    /// As floats, given from 0 to 1: far faces are told apart as finely as near ones.
    Float,
    /// In even steps, for a GL whose clip space only goes from -1 to 1 (the way from there to the
    /// buffer loses what a float would keep): coarser far away, a thousandth of the distance at
    /// the farthest.
    Fixed,
}

impl DepthForm {
    /// The form for `gl`, its clip space set for it; the log says which.
    pub(super) fn of(gl: &Gles) -> DepthForm {
        let form = if gl.clip_depth_from_zero() {
            DepthForm::Float
        } else {
            DepthForm::Fixed
        };
        log(match form {
            DepthForm::Float => "render: the depth is held as floats",
            DepthForm::Fixed => "render: the depth is held in even steps (no GL_*_clip_control)",
        });
        form
    }

    /// The renderbuffers' format.
    pub(super) fn format(self) -> u32 {
        match self {
            DepthForm::Float => DEPTH_COMPONENT32F,
            DepthForm::Fixed => DEPTH_COMPONENT24,
        }
    }

    /// What the scene's vertex shader is told of it, whole `#define` lines.
    pub(super) fn defines(self) -> &'static str {
        match self {
            DepthForm::Float => "#define DEPTH_FROM_ZERO\n",
            DepthForm::Fixed => "",
        }
    }
}

/// The bound target's depth buffer cleared to the farthest.
pub(super) fn clear(gl: &Gles) {
    gl.depth_mask(true);
    gl.clear_depth(rc2k_core::draw_calls::depth::CLEAR);
    gl.clear(DEPTH_BIT);
}
