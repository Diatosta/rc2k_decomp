//! A picture that repeats in a place of its own. Most of the game's pictures are a part (a "place")
//! of a 256 x 256 texture page, and every renderer repeats the whole page past its edge; the
//! faces of a stage that lay such a picture over more than its place (the editor's "Lay from above",
//! "Repeat x2" and "Shift the picture") set a window, and the pixel's coordinate is then wrapped in
//! the window instead. What the game itself draws never has one: the window is all zero and the page
//! repeats, as it always did. The shaders and the rasteriser do this same arithmetic (the shaders'
//! is `wrapped_in_window` of `pixel_rules.glsl`).

/// A window as the renderers take it: the least u and v, then the first u and v past the place, in
/// the texture's own coordinates (the whole page is 0 to 1). The sign bit of the third (which is
/// above the least u, so never negative) marks a mirrored repeat: each copy of the place is flipped
/// against its neighbour, so the picture's edges always meet. The sign rides there because no
/// other state word is free and a zero least u could not tell its sign apart in a comparison.
pub type Window = [f32; 4];

/// The sign bit of the window's third word as the draw states hold it: the mirrored repeat.
pub const MIRROR_BIT: u32 = 0x8000_0000;

/// The window the draw's four state words hold (the bits of its floats).
pub fn floats(states: [u32; 4]) -> Window {
    states.map(f32::from_bits)
}

/// Whether the window asks for the mirrored repeat.
pub fn is_mirrored(window: Window) -> bool {
    window[2].is_sign_negative()
}

/// Whether a window holds a place.
pub fn is_set(window: Window) -> bool {
    window[2].abs() > window[0] && window[3] > window[1]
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

/// The coordinate `at` wrapped into the place of `window` (mirrored when it says so), and held
/// half a texel (`texels`: the texture's width and height) inside it so that a smooth filter never
/// reads the picture next to the place. A window without a place leaves the coordinate as it is.
pub fn wrapped(at: [f32; 2], window: Window, texels: [f32; 2]) -> [f32; 2] {
    if !is_set(window) {
        return at;
    }
    let mirrored = is_mirrored(window);
    std::array::from_fn(|axis| {
        let least = window[axis];
        let past = window[axis + 2].abs();
        let size = past - least;
        let inside = least + repeated(at[axis] - least, size, mirrored);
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

    fn mirrored(window: Window) -> Window {
        [window[0], window[1], -window[2], window[3]]
    }

    #[test]
    fn a_mirrored_repeat_turns_round_at_each_edge_on_both_axes() {
        let texels = [1.0e6, 1.0e6]; // no margin to speak of
        let window = mirrored(PLACE);
        assert!(is_mirrored(window) && is_set(window) && !is_mirrored(PLACE));
        let at = |u: f32, v: f32| wrapped([u, v], window, texels);
        let close =
            |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5;
        // Inside: as it is. Past the end, the picture runs backwards; past that, forwards again.
        assert!(close(at(0.3, 0.6), [0.3, 0.6]));
        assert!(close(at(0.55, 0.85), [0.45, 0.65]));
        assert!(close(at(0.8, 1.1), [0.3, 0.6]));
        // Before the start it is the neighbouring copy, flipped.
        assert!(close(at(0.2, 0.4), [0.3, 0.6]));
        assert!(close(at(-0.05, 0.15), [0.45, 0.65]));
        assert!(close(at(0.1, 0.3), [0.4, 0.7]));
    }

    #[test]
    fn mirrored_copies_meet_in_the_same_texel_at_their_edges() {
        let texels = [256.0, 256.0];
        let window = mirrored(PLACE);
        let eps = 1e-4;
        // Either side of an edge reads (very nearly) the same coordinate: no seam.
        for edge in [0.25, 0.5, 0.75, 1.0, 0.0, -0.25] {
            let before = wrapped([edge - eps, 0.6], window, texels);
            let after = wrapped([edge + eps, 0.6], window, texels);
            assert!(
                (before[0] - after[0]).abs() < 3.0 * eps,
                "{edge} {before:?} {after:?}"
            );
        }
        // Whatever the coordinate, it stays inside the place.
        for k in -80..80 {
            let at = k as f32 * 0.031;
            let w = wrapped([at, at], window, texels);
            assert!(
                w[0] >= 0.25 && w[0] <= 0.5 && w[1] >= 0.5 && w[1] <= 0.75,
                "{at} {w:?}"
            );
        }
    }

    #[test]
    fn a_plain_window_keeps_its_jump_at_the_edge() {
        let texels = [1.0e6, 1.0e6];
        let before = wrapped([0.4999, 0.6], PLACE, texels);
        let after = wrapped([0.5001, 0.6], PLACE, texels);
        assert!(before[0] > 0.49 && after[0] < 0.26);
    }
}
