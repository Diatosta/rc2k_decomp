//! Where the box of the chosen road point stands: beside the point, across the road from the
//! line's own direction (so it does not lie on the road ahead), inside the free part of the view.

/// The free part of the view: left, top, right, bottom, in pixels.
pub type Area = [f32; 4];

/// The top-left corner of a box of `size` (width, height) for the point at `at`, on the line whose
/// direction in the view is `heading` (not needed to be a unit vector; `[0, 0]` when unknown),
/// `gap` pixels from the point. A line that runs more across the view than up it has the box
/// below the point (above when there is no room); one that runs up the view has it to the right
/// (left when there is no room). The box is kept inside `area`.
pub fn place(at: [f32; 2], heading: [f32; 2], size: [f32; 2], gap: f32, area: Area) -> [f32; 2] {
    let [left, top, right, bottom] = area;
    let across = heading[0].abs() >= heading[1].abs();
    let candidates: [[f32; 2]; 2] = if across {
        [
            [at[0] - size[0] / 2.0, at[1] + gap],
            [at[0] - size[0] / 2.0, at[1] - gap - size[1]],
        ]
    } else {
        [
            [at[0] + gap, at[1] - size[1] / 2.0],
            [at[0] - gap - size[0], at[1] - size[1] / 2.0],
        ]
    };
    // How far a candidate leaves the area, along the way the box is moved off the point.
    let overflow = |p: [f32; 2]| {
        let beyond = |low: f32, high: f32, at: f32, len: f32| {
            (low - at).max(0.0) + (at + len - high).max(0.0)
        };
        if across {
            beyond(top, bottom, p[1], size[1])
        } else {
            beyond(left, right, p[0], size[0])
        }
    };
    let chosen = if overflow(candidates[0]) <= overflow(candidates[1]) {
        candidates[0]
    } else {
        candidates[1]
    };
    [
        chosen[0].min(right - size[0]).max(left),
        chosen[1].min(bottom - size[1]).max(top),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = [0.0, 0.0, 1000.0, 600.0];
    const BOX: [f32; 2] = [200.0, 300.0];

    #[test]
    fn a_road_across_the_view_has_the_box_below_the_point() {
        let at = [500.0, 100.0];
        let p = place(at, [1.0, 0.1], BOX, 20.0, AREA);
        assert_eq!(p, [400.0, 120.0]);
    }

    #[test]
    fn it_goes_above_when_there_is_no_room_below() {
        let at = [500.0, 500.0];
        let p = place(at, [1.0, 0.0], BOX, 20.0, AREA);
        assert_eq!(p, [400.0, 180.0]);
    }

    #[test]
    fn a_road_up_the_view_has_the_box_beside_it_and_never_on_the_road() {
        let at = [300.0, 300.0];
        let p = place(at, [0.0, 1.0], BOX, 20.0, AREA);
        assert_eq!(p, [320.0, 150.0]);
        // The road's direction up the view: the box is not above or below the point.
        assert!(p[1] <= at[1] && p[1] + BOX[1] >= at[1]);
    }

    #[test]
    fn it_goes_left_at_the_right_edge_and_stays_inside() {
        let p = place([950.0, 300.0], [0.0, 1.0], BOX, 20.0, AREA);
        assert_eq!(p, [730.0, 150.0]);
        let corner = place([5.0, 590.0], [1.0, 0.0], BOX, 20.0, AREA);
        assert!(corner[0] >= 0.0 && corner[1] >= 0.0 && corner[1] + BOX[1] <= 600.0);
    }
}
