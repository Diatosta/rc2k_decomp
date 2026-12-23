//! Where a floating window of the editor may stand: inside the display, so that a window dragged
//! past an edge stops there (a window larger than the display keeps its title bar and the start of
//! its body on it).

use super::inset::Rect;

/// A window's top-left corner brought inside the display: `size` is the window's, `display` the
/// display's, `bottom` the height at the bottom the window keeps clear of (a status bar). A window
/// too large for the display stands at its top-left.
pub fn fitted(at: [f32; 2], size: [f32; 2], display: [f32; 2], bottom: f32) -> [f32; 2] {
    let room = [display[0] - size[0], display[1] - bottom - size[1]];
    [
        at[0].clamp(0.0, room[0].max(0.0)),
        at[1].clamp(0.0, room[1].max(0.0)),
    ]
}

/// Where a window of `size` first stands in the part of the display the scene shows through, `free`:
/// across the middle, from the top, and, when a window `kept` stands at the left of the view (the
/// outliner's column) and the window fits in the room beside it, centred in that room instead, so that
/// the two do not cover each other. A window wider than the view starts at its left edge.
pub fn first_place(free: Rect, size: [f32; 2], kept: Option<Rect>, gap: f32) -> [f32; 2] {
    let (left, right) = match kept {
        Some(kept) if free.right() - kept.right() - gap >= size[0] => {
            (kept.right() + gap, free.right())
        }
        _ => (free.x, free.right()),
    };
    [(left + (right - left - size[0]) / 2.0).max(free.x), free.y]
}

/// The span across a display `width` wide between the side panels, each given by its left and right
/// edges: from the right edge of those whose middle is in the left half (and `gap` more) to the
/// left edge of those in the right half (`gap` less); the display's edges where there are none. A
/// span the panels leave no room for is the width between their middles' sides, never negative.
pub fn between(width: f32, panels: &[(f32, f32)], gap: f32) -> (f32, f32) {
    let middle = width / 2.0;
    let left = panels
        .iter()
        .filter(|(l, r)| (l + r) / 2.0 <= middle)
        .map(|&(_, r)| r + gap)
        .fold(gap, f32::max);
    let right = panels
        .iter()
        .filter(|(l, r)| (l + r) / 2.0 > middle)
        .map(|&(l, _)| l - gap)
        .fold(width - gap, f32::min);
    (left, right.max(left))
}

/// Whether `at` is inside the window whose top-left corner is `corner` and whose size is `size`.
pub fn contains(corner: [f32; 2], size: [f32; 2], at: [f32; 2]) -> bool {
    (0..2).all(|k| at[k] >= corner[k] && at[k] < corner[k] + size[k])
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: [f32; 2] = [1000.0, 600.0];

    #[test]
    fn a_window_inside_stays_where_it_is() {
        assert_eq!(
            fitted([10.0, 20.0], [300.0, 200.0], DISPLAY, 40.0),
            [10.0, 20.0]
        );
    }

    #[test]
    fn a_window_dragged_past_an_edge_stops_at_it() {
        let size = [300.0, 200.0];
        assert_eq!(fitted([-50.0, -9.0], size, DISPLAY, 40.0), [0.0, 0.0]);
        assert_eq!(fitted([900.0, 700.0], size, DISPLAY, 40.0), [700.0, 360.0]);
    }

    #[test]
    fn a_window_larger_than_the_display_stands_at_its_corner() {
        assert_eq!(
            fitted([50.0, 50.0], [1200.0, 900.0], DISPLAY, 40.0),
            [0.0, 0.0]
        );
    }

    #[test]
    fn a_point_is_in_a_window_by_its_corner_and_size() {
        assert!(contains([10.0, 10.0], [20.0, 5.0], [10.0, 14.9]));
        assert!(!contains([10.0, 10.0], [20.0, 5.0], [30.0, 12.0]));
    }

    #[test]
    fn a_window_is_centred_in_the_view_from_its_top() {
        let free = Rect::new(200.0, 30.0, 600.0, 400.0);
        assert_eq!(first_place(free, [300.0, 100.0], None, 8.0), [350.0, 30.0]);
    }

    #[test]
    fn a_window_keeps_clear_of_the_one_kept_at_the_left_when_it_fits_beside_it() {
        let free = Rect::new(200.0, 30.0, 700.0, 400.0);
        let kept = Rect::new(200.0, 30.0, 250.0, 300.0);
        // The room beside the kept window is 458 to 900: 442 wide, the window 300.
        assert_eq!(
            first_place(free, [300.0, 100.0], Some(kept), 8.0),
            [458.0 + 71.0, 30.0]
        );
    }

    #[test]
    fn a_window_that_does_not_fit_beside_the_kept_one_is_centred_in_the_view() {
        let free = Rect::new(200.0, 30.0, 500.0, 400.0);
        let kept = Rect::new(200.0, 30.0, 250.0, 300.0);
        assert_eq!(
            first_place(free, [400.0, 100.0], Some(kept), 8.0),
            [250.0, 30.0]
        );
        // Wider than the view: at its left edge.
        assert_eq!(first_place(free, [900.0, 100.0], None, 8.0), [200.0, 30.0]);
    }

    #[test]
    fn the_span_between_the_panels_is_where_they_stand() {
        // The shelf at the left, the Item panel at the right.
        assert_eq!(
            between(1920.0, &[(5.0, 300.0), (1500.0, 1915.0)], 5.0),
            (305.0, 1495.0)
        );
        // A panel dragged to the other side counts for that side.
        assert_eq!(
            between(1920.0, &[(5.0, 300.0), (310.0, 700.0)], 5.0),
            (705.0, 1915.0)
        );
        // No panels: the display less the gap.
        assert_eq!(between(800.0, &[], 4.0), (4.0, 796.0));
        // Panels that overlap leave an empty span, not a negative one.
        assert_eq!(
            between(800.0, &[(0.0, 500.0), (300.0, 800.0)], 0.0),
            (500.0, 500.0)
        );
    }
}
