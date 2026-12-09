//! A picture that repeats in a place of its own. Most of the game's pictures are a part (a "place")
//! of a 256 x 256 texture page, and every renderer repeats the whole page past its edge; the
//! faces of a stage that lay such a picture over more than its place (the editor's "Lay from above",
//! "Repeat x2" and "Shift the picture") set a window, and the pixel's coordinate is then wrapped in
//! the window instead. What the game itself draws never has one: the window is all zero and the page
//! repeats, as it always did. The shaders and the rasteriser do this same arithmetic (the shaders'
//! is `wrapped_in_window` of `pixel_rules.glsl`).

/// A window as the renderers take it: the least u and v, then the first u and v past the place, in
/// the texture's own coordinates (the whole page is 0 to 1). The sign bits of the third and fourth
/// words mark a mirrored repeat along u and along v: each copy of the place is flipped against its
/// neighbour on that axis, so the picture's edges meet there. The signs ride on those words because
/// no other state word is free, and because both are always above the least coordinate of their
/// axis (a window with a place needs it), so their sign is never meaningful as a number; a least u
/// or v of zero could not carry a sign (zero compares equal to its negative).
pub type Window = [f32; 4];

/// The sign bit of the window's third word as the draw states hold it: mirrored along u (across).
pub const MIRROR_U_BIT: u32 = 0x8000_0000;

/// The sign bit of the window's fourth word as the draw states hold it: mirrored along v (up and
/// down).
pub const MIRROR_V_BIT: u32 = 0x8000_0000;

/// The window the draw's four state words hold (the bits of its floats).
pub fn floats(states: [u32; 4]) -> Window {
    states.map(f32::from_bits)
}

/// Which axes (u, then v) the window asks to repeat mirrored.
pub fn mirrored_axes(window: Window) -> [bool; 2] {
    [window[2].is_sign_negative(), window[3].is_sign_negative()]
}

/// Whether a window holds a place.
pub fn is_set(window: Window) -> bool {
    window[2].abs() > window[0] && window[3].abs() > window[1]
}

/// Where `from` (a distance past the place's start) lands in a place `size` long: a plain repeat
/// comes back to the start at each end, a mirrored one turns round at it (a period of two places).
fn repeated(from: f32, size: f32, mirrored: bool) -> f32 {
    if mirrored {
        let along = from - 2.0 * size * (from / (2.0 * size)).floor();
        if along > size {
            2.0 * size - along
        } else {
            along
        }
    } else {
        from - size * (from / size).floor()
    }
}

/// The coordinate `at` wrapped into the place of `window` (mirrored on the axes it says so), and
/// held half a texel (`texels`: the texture's width and height) inside it so that a smooth filter
/// never reads the picture next to the place. A window without a place leaves the coordinate as it
/// is.
pub fn wrapped(at: [f32; 2], window: Window, texels: [f32; 2]) -> [f32; 2] {
    if !is_set(window) {
        return at;
    }
    let mirrored = mirrored_axes(window);
    std::array::from_fn(|axis| {
        let least = window[axis];
        let past = window[axis + 2].abs();
        let size = past - least;
        let inside = least + repeated(at[axis] - least, size, mirrored[axis]);
        let margin = (0.5 / texels[axis].max(1.0)).min(size * 0.5);
        inside.clamp(least + margin, past - margin)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: Window = [0.25, 0.5, 0.5, 0.75];

    #[test]
    fn a_coordinate_in_the_place_stays_and_one_past_it_comes_back_in() {
        let there = wrapped([0.3, 0.6], PLACE, [256.0, 256.0]);
        assert_eq!(there, [0.3, 0.6]);
        // One whole place further on, and one before: the same spot.
        let on = wrapped([0.55, 0.85], PLACE, [256.0, 256.0]);
        assert!(
            (on[0] - 0.3).abs() < 1e-6 && (on[1] - 0.6).abs() < 1e-6,
            "{on:?}"
        );
        let back = wrapped([0.05, 0.35], PLACE, [256.0, 256.0]);
        assert!(
            (back[0] - 0.3).abs() < 1e-6 && (back[1] - 0.6).abs() < 1e-6,
            "{back:?}"
        );
    }

    #[test]
    fn the_neighbours_are_never_read_the_edge_texel_is_the_last() {
        let texels = [256.0, 256.0];
        let low = wrapped([0.25, 0.5], PLACE, texels);
        let high = wrapped([0.5, 0.75], PLACE, texels);
        let half = 0.5 / 256.0;
        assert!((low[0] - (0.25 + half)).abs() < 1e-6 && (low[1] - (0.5 + half)).abs() < 1e-6);
        assert!(high[0] <= 0.5 - half + 1e-6 && high[1] <= 0.75 - half + 1e-6);
        // Whatever the coordinate, it ends inside the place.
        for k in -50..50 {
            let at = k as f32 * 0.037;
            let w = wrapped([at, at], PLACE, texels);
            assert!(
                w[0] >= 0.25 && w[0] <= 0.5 && w[1] >= 0.5 && w[1] <= 0.75,
                "{at} {w:?}"
            );
        }
    }

    #[test]
    fn no_window_leaves_the_coordinate_and_a_place_of_one_texel_is_kept() {
        assert_eq!(wrapped([3.2, -1.5], [0.0; 4], [128.0, 128.0]), [3.2, -1.5]);
        assert!(!is_set([0.0; 4]) && !is_set([0.5, 0.5, 0.5, 0.9]));
        let one = [0.5, 0.5, 0.5 + 1.0 / 256.0, 0.5 + 1.0 / 256.0];
        let w = wrapped([7.3, -2.2], one, [256.0, 256.0]);
        assert!(w[0] >= one[0] && w[0] <= one[2] && w[1] >= one[1] && w[1] <= one[3]);
    }

    /// The window with the sign bits of the axes asked for set.
    fn mirrored(window: Window, axes: [bool; 2]) -> Window {
        let mut bits = window.map(f32::to_bits);
        if axes[0] {
            bits[2] |= MIRROR_U_BIT;
        }
        if axes[1] {
            bits[3] |= MIRROR_V_BIT;
        }
        floats(bits)
    }

    const NO_MARGIN: [f32; 2] = [1.0e6, 1.0e6];

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5
    }

    #[test]
    fn the_axes_a_window_mirrors_are_read_from_its_signs() {
        assert_eq!(mirrored_axes(PLACE), [false, false]);
        for axes in [[true, false], [false, true], [true, true], [false, false]] {
            let window = mirrored(PLACE, axes);
            assert_eq!(mirrored_axes(window), axes);
            assert!(is_set(window));
        }
    }

    #[test]
    fn a_mirror_across_turns_round_in_u_only() {
        let window = mirrored(PLACE, [true, false]);
        let at = |u: f32, v: f32| wrapped([u, v], window, NO_MARGIN);
        assert!(close(at(0.3, 0.6), [0.3, 0.6]));
        // u runs backwards past the end; v still jumps back to its start.
        assert!(close(at(0.55, 0.85), [0.45, 0.60]));
        assert!(close(at(0.8, 1.1), [0.3, 0.6]));
        assert!(close(at(0.2, 0.4), [0.3, 0.65]));
    }

    #[test]
    fn a_mirror_up_down_turns_round_in_v_only() {
        let window = mirrored(PLACE, [false, true]);
        let at = |u: f32, v: f32| wrapped([u, v], window, NO_MARGIN);
        assert!(close(at(0.3, 0.6), [0.3, 0.6]));
        assert!(close(at(0.55, 0.85), [0.30, 0.65]));
        assert!(close(at(0.8, 1.1), [0.3, 0.6]));
        assert!(close(at(0.2, 0.4), [0.45, 0.6]));
    }

    #[test]
    fn both_mirrors_together_turn_round_on_both_axes() {
        let window = mirrored(PLACE, [true, true]);
        let at = |u: f32, v: f32| wrapped([u, v], window, NO_MARGIN);
        assert!(close(at(0.3, 0.6), [0.3, 0.6]));
        assert!(close(at(0.55, 0.85), [0.45, 0.65]));
        assert!(close(at(0.8, 1.1), [0.3, 0.6]));
        assert!(close(at(0.2, 0.4), [0.3, 0.6]));
        assert!(close(at(-0.05, 0.15), [0.45, 0.65]));
        assert!(close(at(0.1, 0.3), [0.4, 0.7]));
    }

    #[test]
    fn neither_mirror_is_the_plain_repeat() {
        let plain = mirrored(PLACE, [false, false]);
        for (u, v) in [(0.3, 0.6), (0.55, 0.85), (-0.2, 1.3), (7.1, -3.3)] {
            assert_eq!(
                wrapped([u, v], plain, NO_MARGIN),
                wrapped([u, v], PLACE, NO_MARGIN)
            );
        }
    }

    #[test]
    fn mirrored_copies_meet_in_the_same_texel_at_their_edges() {
        let texels = [256.0, 256.0];
        let eps = 1e-4;
        for axes in [[true, false], [false, true], [true, true]] {
            let window = mirrored(PLACE, axes);
            // Either side of an edge, along a mirrored axis, reads (very nearly) the same
            // coordinate: no seam; the other axis keeps its jump.
            for edge in [0.25, 0.5, 0.75, 1.0, 0.0, -0.25] {
                let before = wrapped([edge - eps, edge - eps], window, texels);
                let after = wrapped([edge + eps, edge + eps], window, texels);
                for axis in 0..2 {
                    if axes[axis] {
                        assert!(
                            (before[axis] - after[axis]).abs() < 3.0 * eps,
                            "{axes:?} {edge} {before:?} {after:?}"
                        );
                    }
                }
            }
            // Whatever the coordinate, it stays inside the place.
            for k in -80..80 {
                let at = k as f32 * 0.031;
                let w = wrapped([at, at], window, texels);
                assert!(
                    w[0] >= 0.25 && w[0] <= 0.5 && w[1] >= 0.5 && w[1] <= 0.75,
                    "{axes:?} {at} {w:?}"
                );
            }
        }
    }

    #[test]
    fn a_plain_window_keeps_its_jump_at_the_edge() {
        let before = wrapped([0.4999, 0.6], PLACE, NO_MARGIN);
        let after = wrapped([0.5001, 0.6], PLACE, NO_MARGIN);
        assert!(before[0] > 0.49 && after[0] < 0.26);
    }
}
