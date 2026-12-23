//! A board standing on a wall block's top, like the game's Road Closed barriers: one board of its
//! own size (never stretched), on the block's far edge (the side away from where the wall is read),
//! in the middle of the line or where the wall says. The game's barriers have one board each: of its
//! 538 Road Closed boards, 530 stand alone, whatever the road's width.

use serde::{Deserialize, Serialize};

/// The board of a wall: its two pictures (textures of the stage's table), how the pictures are laid
/// on the faces (`wall_pattern` orders), the height and the length of the board, and where along the
/// line its middle stands, in millimetres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallBoard {
    /// The picture read from the wall's front.
    pub front: u16,
    /// The picture seen from behind.
    pub back: u16,
    /// How both pictures are laid on their faces.
    #[serde(default)]
    pub order: u8,
    pub height: i32,
    pub length: i32,
    /// How far along the line from its first point the board's middle stands; none: the middle of
    /// the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i32>,
}

/// The ends of the board on the path `far` (places in metres, x, height, z: the block's far top
/// edge, one place per post): a straight board `length` metres long whose middle is `at` metres along
/// the path (none: the path's middle), along the path's way there. Each end stands at the path's
/// height where it is across from; an end beyond the path's ends takes the height of the end. `None`
/// for a path of no length.
pub fn ends(far: &[[f64; 3]], length: f64, at: Option<f64>) -> Option<([f64; 3], [f64; 3])> {
    let mut along = vec![0.0];
    for pair in far.windows(2) {
        let d = ((pair[1][0] - pair[0][0]).powi(2) + (pair[1][2] - pair[0][2]).powi(2)).sqrt();
        along.push(along.last().copied().unwrap_or(0.0) + d);
    }
    let total = along.last().copied().unwrap_or(0.0);
    if far.len() < 2 || total <= 0.0 {
        return None;
    }
    // The piece of the path `s` metres along it falls on (the first or the last beyond its ends;
    // pieces of no length are passed over) and the share of the way along that piece.
    let piece = |s: f64| -> (usize, f64) {
        let k = (0..far.len() - 1)
            .filter(|&k| along[k + 1] > along[k])
            .find(|&k| s <= along[k + 1])
            .or_else(|| (0..far.len() - 1).rev().find(|&k| along[k + 1] > along[k]))
            .unwrap_or(0);
        let span = along[k + 1] - along[k];
        (k, ((s - along[k]) / span).clamp(0.0, 1.0))
    };
    let height = |s: f64| {
        let (k, t) = piece(s);
        far[k][1] + (far[k + 1][1] - far[k][1]) * t
    };
    let middle = at.unwrap_or(total / 2.0).clamp(0.0, total);
    let (k, t) = piece(middle);
    let (a, b) = (far[k], far[k + 1]);
    let span = along[k + 1] - along[k];
    let way = [(b[0] - a[0]) / span, (b[2] - a[2]) / span];
    let centre = [a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t];
    let half = length / 2.0;
    let end = |sign: f64| {
        [
            centre[0] + way[0] * half * sign,
            height(middle + half * sign),
            centre[1] + way[1] * half * sign,
        ]
    };
    Some((end(-1.0), end(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1.0e-9
    }

    #[test]
    fn one_board_of_its_own_length_stands_in_the_middle_or_where_it_is_put() {
        let far = [[0.0, 1.0, 0.0], [10.0, 2.0, 0.0]];
        let (a, b) = ends(&far, 4.0, None).unwrap();
        assert!(close(a[0], 3.0) && close(b[0], 7.0));
        assert!(close(a[1], 1.3) && close(b[1], 1.7));
        let (a, b) = ends(&far, 4.0, Some(2.0)).unwrap();
        assert!(close(a[0], 0.0) && close(b[0], 4.0));
        // Never stretched or squeezed: on a path shorter than the board it stands out past both
        // ends, at the ends' heights.
        let (a, b) = ends(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], 4.0, None).unwrap();
        assert!(close(a[0], -1.5) && close(b[0], 2.5));
        assert!(ends(&[[1.0, 0.0, 1.0]], 4.0, None).is_none());
    }
}
