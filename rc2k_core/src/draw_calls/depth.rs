//! The depth a renderer compares: the game's depth made to vary evenly across the screen.
//!
//! The game gives each vertex its view depth over the farthest depth. A renderer interpolates
//! the depth of a triangle's vertices evenly across the screen, but the depth of a flat face is
//! not even across the screen: its reciprocal is. On a face spanning much of a wide window the
//! interpolated depth is too far in the middle by as much as several hand-widths of the scene,
//! so two faces a hand apart (a banner hung on a fence, a shadow on the ground) swapped places
//! depending on how each face was cut into triangles. The reciprocal's form below is even across
//! the screen, so the comparison is right at every pixel, and keeps the order of depths.

/// The depth (as the game gives it: 0 near, 1 farthest) under which nothing is drawn: the
/// nearest the game's near plane lets a vertex be is about 0.004 of it.
pub const NEAREST: f32 = 0.002;

/// The depth the renderers compare for the game's `depth`: 0 at and under `NEAREST`, rising to
/// 1 at infinity, in steps even across a flat face's screen.
pub fn compared(depth: f32) -> f32 {
    if depth > NEAREST {
        1.0 - NEAREST / depth
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_the_order_of_depths() {
        let mut last = compared(NEAREST);
        for step in 1..2000 {
            let now = compared(NEAREST + step as f32 * 0.0005);
            assert!(now > last, "{step}");
            last = now;
        }
    }

    #[test]
    fn nothing_nearer_than_the_nearest_goes_below_zero_or_beyond_the_far_clear() {
        assert_eq!(compared(0.0), 0.0);
        assert_eq!(compared(-1.0), 0.0);
        assert_eq!(compared(f32::NAN), 0.0);
        assert!(compared(1.0) < 1.0);
    }

    #[test]
    fn it_is_even_across_a_flat_face_on_the_screen() {
        // A flat face seen from the side: the point at screen place t between depths a and b has
        // the depth 1 / ((1 - t) / a + t / b). The compared depth is then a straight line of t.
        let (a, b) = (0.02f32, 0.004f32);
        let at = |t: f32| compared(1.0 / ((1.0 - t) / a + t / b));
        let middle = (at(0.0) + at(1.0)) / 2.0;
        assert!((at(0.5) - middle).abs() < 1e-5);
        // The game's own depth is not: its middle is far from the mean.
        let own = 1.0 / (0.5 / a + 0.5 / b);
        assert!((own - (a + b) / 2.0).abs() > 0.003);
    }
}
