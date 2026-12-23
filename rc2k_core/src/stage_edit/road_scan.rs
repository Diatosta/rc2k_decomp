//! Finding the runs of pictures a game stage's road repeats along it (what the road presets'
//! ready-made looks are made from): the faces the route's markers stand on, in order, and the
//! stretches of them whose pictures go round in a pattern of a few pieces.

use super::check::route;
use super::image::{CHAIN, CourseImage, dword};
use super::road_sections::MOST_RUN;

/// Where a route marker keeps the number of the face it stands on.
const FACE_AT: usize = 0x3C;

/// The faces the route's markers stand on, in the order the route goes, a face the route stays on
/// for several markers once.
pub fn route_faces(image: &CourseImage) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for marker in route(image, CHAIN) {
        let face = dword(&image.faces[marker as usize], FACE_AT);
        if out.last() != Some(&face) {
            out.push(face);
        }
    }
    out
}

/// A drawn face of the route: the kind of its picture and the order (0 to 7) that lays the picture
/// along the road as a road line lays its own, when the face has a neighbour on the route to give the
/// way along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub kind: u32,
    pub order: Option<u8>,
}

/// The steps of the drawn faces the route stands on, in order (`table` gives the kinds of the stage's
/// textures).
pub fn route_steps(image: &CourseImage, table: &[u32]) -> Vec<Step> {
    let faces: Vec<u32> = route_faces(image)
        .into_iter()
        .filter(|&f| {
            image
                .faces
                .get(f as usize)
                .is_some_and(super::image::is_drawn)
        })
        .collect();
    let middle = |f: u32| -> Option<[f64; 2]> {
        let corners = image.corners(&image.faces[f as usize]);
        (corners.len() == 4).then(|| {
            [
                corners.iter().map(|p| f64::from(p[0])).sum::<f64>() / 4.0,
                corners.iter().map(|p| f64::from(p[2])).sum::<f64>() / 4.0,
            ]
        })
    };
    (0..faces.len())
        .map(|k| {
            let bytes = &image.faces[faces[k] as usize];
            let texture = crate::race::faces::texture_of(bytes);
            let kind = table.get(usize::from(texture)).copied().unwrap_or(0);
            let (from, to) = if k + 1 < faces.len() {
                (faces[k], faces[k + 1])
            } else if k > 0 {
                (faces[k - 1], faces[k])
            } else {
                return Step { kind, order: None };
            };
            let order = (|| {
                let (a, b) = (middle(from)?, middle(to)?);
                let corners: [super::image::Point; 4] = image.corners(bytes).try_into().ok()?;
                super::look_along::order_along(corners, bytes[0] & 7, [b[0] - a[0], b[1] - a[1]])
            })();
            Step { kind, order }
        })
        .collect()
}

/// A pattern that goes round along a stretch of faces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Where the stretch starts among the steps.
    pub at: usize,
    /// The pictures of one round, starting with the smallest kind (a road laid from its start
    /// looks the same whichever piece it starts at).
    pub kinds: Vec<u32>,
    /// How many faces the stretch is, as a whole number of rounds.
    pub faces: usize,
    /// The order every face of the stretch is laid with, when it is one.
    pub order: Option<u8>,
}

/// The stretches of `kinds` (the pictures of the faces along a road) that go round in a pattern
/// of 2 to `MOST_RUN` different-looking pieces at least `least_rounds` times over. A stretch is as
/// long as the pattern holds; a pattern is not a repeat of a shorter one.
pub fn find_runs(steps: &[Step], least_rounds: usize) -> Vec<Found> {
    let kinds: Vec<u32> = steps.iter().map(|s| s.kind).collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < kinds.len() {
        let mut best: Option<(usize, usize)> = None;
        for period in 2..=MOST_RUN.min(kinds.len() - at) {
            let mut end = at;
            while end + period < kinds.len() && kinds[end] == kinds[end + period] {
                end += 1;
            }
            let length = end + period - at;
            let rounds = length / period;
            let round = &kinds[at..at + period];
            // Not the repeat of a shorter pattern, and not one picture all round.
            let plain = !(1..period)
                .filter(|d| period % d == 0)
                .any(|d| (0..period).all(|i| round[i] == round[(i + d) % period]));
            if rounds >= least_rounds && plain && !round.contains(&0) {
                let whole = rounds * period;
                if best.is_none_or(|(_, w)| whole > w) {
                    best = Some((period, whole));
                }
            }
        }
        match best {
            Some((period, whole)) => {
                let round = &kinds[at..at + period];
                let start = (0..period)
                    .min_by_key(|&s| {
                        (0..period)
                            .map(|k| round[(s + k) % period])
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or(0);
                let first = steps[at].order;
                out.push(Found {
                    at,
                    kinds: (0..period).map(|k| round[(start + k) % period]).collect(),
                    faces: whole,
                    order: first.filter(|_| steps[at..at + whole].iter().all(|s| s.order == first)),
                });
                at += whole;
            }
            None => at += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(kinds: &[u32]) -> Vec<Step> {
        kinds
            .iter()
            .map(|&kind| Step {
                kind,
                order: Some(2),
            })
            .collect()
    }

    #[test]
    fn a_pattern_that_goes_round_is_found_with_its_pieces_from_the_smallest() {
        let mut road = vec![7, 7, 8];
        // A four-piece pattern met first at its third piece, five rounds, then plain road.
        road.extend([12, 13, 10, 11].repeat(5));
        road.extend([9, 9, 9]);
        let found = find_runs(&steps(&road), 3);
        assert_eq!(
            found,
            vec![Found {
                at: 3,
                kinds: vec![10, 11, 12, 13],
                faces: 20,
                order: Some(2)
            }]
        );
    }

    #[test]
    fn a_pattern_needs_its_rounds_and_is_not_a_repeat_of_a_shorter_one() {
        assert!(find_runs(&steps(&[1, 2, 3, 1, 2, 3]), 3).is_empty());
        // Two pieces over and over is a pattern of two, not of four.
        let found = find_runs(&steps(&[1, 2].repeat(6)), 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kinds, vec![1, 2]);
        // One picture all along is no pattern, and a pattern with no picture (0) is none.
        assert!(find_runs(&steps(&[5; 40]), 3).is_empty());
        assert!(find_runs(&steps(&[0, 1].repeat(9)), 3).is_empty());
        assert!(find_runs(&[], 3).is_empty());
    }

    #[test]
    fn a_pattern_longer_than_a_run_can_be_is_not_one() {
        let nine: Vec<u32> = (1..=9).collect();
        assert!(find_runs(&steps(&nine.repeat(4)), 3).is_empty());
    }

    #[test]
    fn two_stretches_of_one_pattern_are_found_each() {
        let mut road = [4, 5, 6].repeat(4);
        road.extend([1, 1]);
        road.extend([5, 6, 4].repeat(3));
        let found = find_runs(&steps(&road), 3);
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|f| f.kinds == vec![4, 5, 6]));
    }
}
