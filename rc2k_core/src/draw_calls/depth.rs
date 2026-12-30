//! The depth a renderer compares: the game's depth made to vary evenly across the screen.
//!
//! The game gives each vertex its view depth over the farthest depth. A renderer interpolates
//! the depth of a triangle's vertices evenly across the screen, but the depth of a flat face is
//! not even across the screen: its reciprocal is. On a face spanning much of a wide window the
//! interpolated depth is wrong between the corners by as much as several hand-widths of the scene,
//! so two faces a hand apart (a banner hung on a fence, a shadow on the ground) swapped places
//! depending on how each face was cut into triangles. The reciprocal's form below is even across
//! the screen, so the comparison is right at every pixel.
//!
//! The reciprocal is kept as it is (`nearness`: 1 at the nearest depth, toward 0 far away), not
//! taken from 1: a float buffer keeps its resolution relative to the value, so far faces, whose
//! values are small, are told apart as finely as near ones, and the buffer is cleared to 0
//! (`CLEAR`) and compared the other way round (`flipped`). A fixed-point buffer (the OpenGL
//! backend's on a driver without the float way) tells far faces apart less finely.

use crate::draw_calls::pixel::Comparison;

/// The depth (as the game gives it: 0 near, 1 farthest) at and under which a vertex has the
/// nearness 1. The game's near plane lets a vertex be no nearer than a little over 0.0001 of
/// the farthest depth (the nearest plane over the farthest of a view), so no drawn depth is
/// lost to it.
pub const NEAREST: f32 = 0.0001;

/// What a cleared depth buffer holds: nothing near, the far.
pub const CLEAR: f32 = 0.0;

/// The nearness the renderers compare for the game's `depth`: 1 at and under `NEAREST`, falling
/// toward 0 at infinity, in steps even across a flat face's screen.
pub fn nearness(depth: f32) -> f32 {
    if depth > NEAREST {
        NEAREST / depth
    } else {
        1.0
    }
}

/// A comparison of the game's depths as one of nearnesses: nearer is greater.
pub fn flipped(function: Comparison) -> Comparison {
    match function {
        Comparison::Less => Comparison::Greater,
        Comparison::LessOrEqual => Comparison::GreaterOrEqual,
        Comparison::Greater => Comparison::Less,
        Comparison::GreaterOrEqual => Comparison::LessOrEqual,
        same => same,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_the_order_of_depths_reversed() {
        let mut last = nearness(NEAREST);
        for step in 1..2000 {
            let now = nearness(NEAREST + step as f32 * 0.0005);
            assert!(now < last, "{step}");
            last = now;
        }
    }

    #[test]
    fn nothing_nearer_than_the_nearest_goes_past_one_and_far_is_above_the_clear() {
        assert_eq!(nearness(0.0), 1.0);
        assert_eq!(nearness(-1.0), 1.0);
        assert_eq!(nearness(f32::NAN), 1.0);
        assert!(nearness(1.0) > CLEAR);
    }

    #[test]
    fn a_comparison_of_depths_flips_to_one_of_nearnesses() {
        for function in Comparison::ALL {
            for (a, b) in [(0.1f32, 0.2f32), (0.2, 0.1), (0.3, 0.3)] {
                assert_eq!(
                    function.keeps(a, b),
                    flipped(function).keeps(nearness(a), nearness(b)),
                    "{function:?} {a} {b}"
                );
            }
        }
    }

    #[test]
    fn it_is_even_across_a_flat_face_on_the_screen() {
        // A flat face seen from the side: the point at screen place t between depths a and b has
        // the depth 1 / ((1 - t) / a + t / b). The nearness is then a straight line of t.
        let (a, b) = (0.02f32, 0.004f32);
        let at = |t: f32| nearness(1.0 / ((1.0 - t) / a + t / b));
        let middle = (at(0.0) + at(1.0)) / 2.0;
        assert!((at(0.5) - middle).abs() < 1e-4);
        // The game's own depth is not: its middle is far from the mean.
        let own = 1.0 / (0.5 / a + 0.5 / b);
        assert!((own - (a + b) / 2.0).abs() > 0.003);
    }

    #[test]
    fn a_far_float_keeps_a_fine_step() {
        // At the farthest depth the step a float of the nearness resolves is a millionth of the depth.
        let near = nearness(1.0);
        let next = f32::from_bits(near.to_bits() + 1);
        let step = NEAREST / next - 1.0;
        assert!(step.abs() < 2e-7, "{step}");
    }
}
