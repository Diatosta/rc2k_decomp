//! Which way a picture runs along a road. A face's type byte (low three bits) says how its four
//! corners take their places in the texture; a road line lays every face with its corner 0 to 1
//! along the road and corner 0 to 2 across it, so a look taken from a game stage's road faces
//! (which lie in whatever order that stage's makers had) must be turned to that order, or the
//! picture lies across the road instead of along it.

use super::image::Point;
use super::lines_cut::{PICTURE_CORNER, picture_place};

type V2 = [f64; 2];

/// The picture's place of the face's corner `slot` for the eight orders.
fn picture_at(kind: usize, slot: usize) -> V2 {
    picture_place(PICTURE_CORNER[kind * 4 + slot])
}

fn minus(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn flat(p: Point) -> V2 {
    [f64::from(p[0]), f64::from(p[2])]
}

/// The type byte's order (0 .. 7) that, with the corners laid as a road line lays them, puts the
/// picture along the road and across it as `kind` does on the face with `corners` (a quad's
/// four, in the game's order: corner 1 beside 0, corner 2 below 0, 3 opposite) where the road
/// runs along `tangent` (a place in x and z). `None` for a face with no length or width, or
/// when `tangent` is no direction.
pub(super) fn order_along(corners: [Point; 4], kind: u8, tangent: V2) -> Option<u8> {
    let p = corners.map(flat);
    let sum = |a: V2, b: V2| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    // The face's two axes: corner 0 to 1 (and 2 to 3), corner 0 to 2 (and 1 to 3).
    let side = sum(minus(p[1], p[0]), minus(p[3], p[2]));
    let down = sum(minus(p[2], p[0]), minus(p[3], p[1]));
    let length = |v: V2| (v[0] * v[0] + v[1] * v[1]).sqrt();
    let toward = |v: V2| (v[0] * tangent[0] + v[1] * tangent[1]) / length(v);
    if length(tangent) == 0.0 || length(side) == 0.0 || length(down) == 0.0 {
        return None;
    }
    // The axis nearer the road's direction runs along it; the other across.
    let (along_axis, across_axis, pairs): (V2, V2, [[(usize, usize); 2]; 2]) =
        if toward(side).abs() >= toward(down).abs() {
            (side, down, [[(0, 1), (2, 3)], [(0, 2), (1, 3)]])
        } else {
            (down, side, [[(0, 2), (1, 3)], [(0, 1), (2, 3)]])
        };
    let reversed = |pair: (usize, usize)| (pair.1, pair.0);
    let along = if along_axis[0] * tangent[0] + along_axis[1] * tangent[1] >= 0.0 {
        pairs[0][0]
    } else {
        reversed(pairs[0][0])
    };
    // A face that faces up has its across edge turned from the road's way the same side (the
    // sign of the turn from the way along to the way across is the same for every such face).
    let way = |from_to: (usize, usize), axis: V2| {
        // The sense of the axis of `pairs[1]` that `from_to` follows.
        let forward = pairs[1][0] == from_to || pairs[1][1] == from_to;
        if forward { axis } else { [-axis[0], -axis[1]] }
    };
    let across_forward = pairs[1][0];
    let across_vector = way(across_forward, across_axis);
    let turn = tangent[0] * across_vector[1] - tangent[1] * across_vector[0];
    let across = if turn < 0.0 {
        across_forward
    } else {
        reversed(across_forward)
    };
    let own = usize::from(kind & 7);
    let along_picture = minus(picture_at(own, along.1), picture_at(own, along.0));
    let across_picture = minus(picture_at(own, across.1), picture_at(own, across.0));
    (0..8usize)
        .find(|&k| {
            minus(picture_at(k, 1), picture_at(k, 0)) == along_picture
                && minus(picture_at(k, 2), picture_at(k, 0)) == across_picture
        })
        .map(|k| k as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of faces along x, corners laid as a road line lays them.
    fn road(at: [[i32; 2]; 4]) -> [Point; 4] {
        at.map(|[x, z]| [x * 256, 0, z * 256])
    }

    #[test]
    fn a_face_laid_as_a_road_line_lays_it_keeps_its_order() {
        // Corner 1 along +x, corner 2 towards smaller z: the road's own layout.
        let face = road([[0, 8], [8, 8], [0, 0], [8, 0]]);
        for kind in 0..8 {
            assert_eq!(order_along(face, kind, [1.0, 0.0]), Some(kind));
        }
    }

    #[test]
    fn a_face_laid_the_other_way_gets_the_order_that_runs_the_picture_the_same_way() {
        // The same road face with its corners turned a quarter (0 to 1 across the road).
        let face = road([[0, 0], [0, 8], [8, 0], [8, 8]]);
        let order = order_along(face, 0, [1.0, 0.0]).unwrap();
        // The picture's way along the road is the picture's way from the face's corner 0 to 2
        // (the face lies with 0 to 2 along x), in both.
        let along_before = minus(picture_at(0, 2), picture_at(0, 0));
        let along_now = minus(
            picture_at(usize::from(order), 1),
            picture_at(usize::from(order), 0),
        );
        assert_eq!(along_before, along_now);
    }

    #[test]
    fn the_road_run_the_other_way_turns_the_picture_along_it_the_other_way() {
        let face = road([[0, 8], [8, 8], [0, 0], [8, 0]]);
        let forward = order_along(face, 0, [1.0, 0.0]).unwrap();
        let back = order_along(face, 0, [-1.0, 0.0]).unwrap();
        assert_ne!(forward, back);
    }
}
