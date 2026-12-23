//! Merging places: what the editors (the join editor, the stage editor) do when two or more places
//! of a course are chosen and told to meet. A place holds the corners of every face that has one
//! there; a merge entry holds corners of different faces that go to one point, so the places'
//! corners are grouped into entries here and the editors write one entry for each group.

/// A corner of a face: the face and the corner's number in it.
pub type CornerAt = (usize, usize);

/// Where picked places meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meet {
    /// Where place `n` of the list is.
    Place(usize),
    /// The middle of the places.
    Middle,
}

/// One merge entry to write: corners of different faces, two or more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub corners: Vec<CornerAt>,
    /// Whether the corners meet at their middle; otherwise they go to the first of them, which is
    /// at the meeting point already.
    pub middle: bool,
}

/// The corners of different faces, one from each place it can take one from, that begin at
/// `places[i]`'s corner `corner`.
fn one_from_each(places: &[Vec<CornerAt>], i: usize, corner: CornerAt) -> Vec<CornerAt> {
    let mut faces = vec![corner.0];
    let mut picked: Vec<Option<CornerAt>> = vec![None; places.len()];
    picked[i] = Some(corner);
    for (j, other) in places.iter().enumerate().filter(|(j, _)| *j != i) {
        if let Some(&c) = other.iter().find(|c| !faces.contains(&c.0)) {
            faces.push(c.0);
            picked[j] = Some(c);
        }
    }
    picked.into_iter().flatten().collect()
}

/// The entries to write, in their order, when `places` (each the corners of every face that has
/// one there, in the order the places were chosen) are told to meet at `meet`, an entry holding
/// `most` corners at most (two or more). Every corner ends at one point.
///
/// An entry moves corners of different faces to the first of them or to their middle, so only one
/// entry may work out a middle: the first, of one corner from each place (in the places' order, so
/// its middle is the places'). Every corner left is then brought, in entries of corners of
/// different faces, to a corner of another face that is at the meeting point already. A corner
/// that no corner of another face can lead there (the places hold corners of one face only) is
/// left where it is; no entry at all means nothing can meet. When no choice of corners takes one
/// from every place (a face alone has corners at two of them) the middle is that of the places the
/// first entry does take from.
pub fn merge_steps(places: &[Vec<CornerAt>], meet: Meet, most: usize) -> Vec<Step> {
    let most = most.max(2);
    let mut steps = Vec::new();
    // The corners at the meeting point, and those still to bring there.
    let mut there: Vec<CornerAt> = Vec::new();
    let mut pending: Vec<CornerAt> = Vec::new();
    let mut seen: Vec<CornerAt> = Vec::new();
    let mut note = |list: &mut Vec<CornerAt>, c: CornerAt| {
        if !seen.contains(&c) {
            seen.push(c);
            list.push(c);
        }
    };
    match meet {
        Meet::Place(at) => {
            for (i, place) in places.iter().enumerate() {
                for &c in place {
                    note(if i == at { &mut there } else { &mut pending }, c);
                }
            }
        }
        Meet::Middle => {
            // The corners whose middle is the meeting point: of as many places as can be.
            let mut first: Vec<CornerAt> = Vec::new();
            for (i, place) in places.iter().enumerate() {
                for &c in place {
                    let group = one_from_each(places, i, c);
                    if group.len() > first.len() {
                        first = group;
                    }
                }
            }
            first.truncate(most);
            if first.len() < 2 {
                return steps;
            }
            for &c in &first {
                note(&mut there, c);
            }
            for &c in places.iter().flatten() {
                note(&mut pending, c);
            }
            steps.push(Step {
                corners: first,
                middle: true,
            });
        }
    }
    // Each entry: a corner that is there already, then corners of other faces to bring to it.
    while let Some(lead) = pending
        .iter()
        .find_map(|c| there.iter().find(|t| t.0 != c.0).copied())
    {
        let mut corners = vec![lead];
        pending.retain(|&c| {
            let takes = corners.len() < most && corners.iter().all(|k| k.0 != c.0);
            if takes {
                corners.push(c);
            }
            !takes
        });
        there.extend(&corners[1..]);
        steps.push(Step {
            corners,
            middle: false,
        });
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The corners' places after `steps`, each corner of `places[i]` beginning at `at[i]`.
    fn done(places: &[Vec<CornerAt>], at: &[f64], steps: &[Step]) -> Vec<(CornerAt, f64)> {
        let mut now: Vec<(CornerAt, f64)> = Vec::new();
        for (place, &x) in places.iter().zip(at) {
            for &c in place {
                if !now.iter().any(|(k, _)| *k == c) {
                    now.push((c, x));
                }
            }
        }
        for step in steps {
            let mut faces: Vec<usize> = step.corners.iter().map(|c| c.0).collect();
            faces.sort_unstable();
            faces.dedup();
            assert_eq!(faces.len(), step.corners.len(), "one face twice: {step:?}");
            assert!(step.corners.len() >= 2, "{step:?}");
            let xs: Vec<f64> = step
                .corners
                .iter()
                .map(|c| now.iter().find(|(k, _)| k == c).unwrap().1)
                .collect();
            let to = if step.middle {
                xs.iter().sum::<f64>() / xs.len() as f64
            } else {
                xs[0]
            };
            for (k, x) in &mut now {
                if step.corners.contains(k) {
                    *x = to;
                }
            }
        }
        now
    }

    fn all_at(places: &[Vec<CornerAt>], at: &[f64], meet: Meet, want: f64) -> Vec<Step> {
        let steps = merge_steps(places, meet, 12);
        for (corner, x) in done(places, at, &steps) {
            assert!(
                (x - want).abs() < 1e-9,
                "{corner:?} at {x}, not {want}: {steps:?}"
            );
        }
        steps
    }

    #[test]
    fn places_of_many_faces_meet_at_one_point_whatever_the_choice() {
        // Seven places across a seam: the faces of one side have corners at two of them, a face
        // has two corners at one place, and the places hold from one to four faces.
        let places: Vec<Vec<CornerAt>> = vec![
            vec![(1, 0), (2, 1), (10, 0)],
            vec![(2, 0), (3, 1), (11, 0), (11, 3)],
            vec![(3, 0), (4, 1)],
            vec![(10, 1), (12, 0)],
            vec![(11, 1), (12, 1), (13, 0), (14, 2)],
            vec![(13, 1)],
            vec![(4, 0), (14, 1), (15, 2)],
        ];
        let at = [0.0, 3.0, 4.0, 10.0, 11.0, 20.0, 22.0];
        all_at(&places, &at, Meet::Middle, 10.0);
        all_at(&places, &at, Meet::Place(0), 0.0);
        all_at(&places, &at, Meet::Place(6), 22.0);
    }

    #[test]
    fn two_places_of_one_and_two_faces_meet_at_their_middle() {
        // The second entry brings face 3's corner to the middle the first made, not half way.
        let places = vec![vec![(1, 0)], vec![(2, 3), (3, 2)]];
        let steps = all_at(&places, &[0.0, 8.0], Meet::Middle, 4.0);
        assert_eq!(
            steps,
            vec![
                Step {
                    corners: vec![(1, 0), (2, 3)],
                    middle: true
                },
                Step {
                    corners: vec![(1, 0), (3, 2)],
                    middle: false
                },
            ]
        );
    }

    #[test]
    fn single_corners_make_one_entry_however_many_places() {
        let places: Vec<Vec<CornerAt>> = (0..12).map(|i| vec![(i + 1, i % 4)]).collect();
        let steps = merge_steps(&places, Meet::Middle, 12);
        assert_eq!(
            steps,
            vec![Step {
                corners: places.iter().flatten().copied().collect(),
                middle: true
            }]
        );
        // At the last: the last place's corner leads the others.
        let steps = merge_steps(&places[..3], Meet::Place(2), 12);
        assert_eq!(
            steps,
            vec![Step {
                corners: vec![(3, 2), (1, 0), (2, 1)],
                middle: false
            }]
        );
    }

    #[test]
    fn an_entry_holds_the_most_corners_and_the_rest_follow() {
        let places: Vec<Vec<CornerAt>> = (0..5).map(|i| vec![(i + 1, 0), (i + 10, 1)]).collect();
        let at = [0.0, 1.0, 2.0, 3.0, 4.0];
        for meet in [Meet::Middle, Meet::Place(0), Meet::Place(4)] {
            let steps = merge_steps(&places, meet, 3);
            assert!(steps.iter().all(|s| s.corners.len() <= 3), "{steps:?}");
            let xs = done(&places, &at, &steps);
            assert!(
                xs.iter().all(|(_, x)| (*x - xs[0].1).abs() < 1e-9),
                "{xs:?}"
            );
        }
    }

    #[test]
    fn corners_of_one_face_only_do_not_meet() {
        assert!(merge_steps(&[vec![(1, 0)], vec![(1, 1)]], Meet::Middle, 12).is_empty());
        assert!(merge_steps(&[vec![(1, 0)], vec![(1, 1)]], Meet::Place(0), 12).is_empty());
        assert!(merge_steps(&[vec![(1, 0)]], Meet::Middle, 12).is_empty());
        assert!(merge_steps(&[], Meet::Middle, 12).is_empty());
        // A face alone at two of three places: all three corners still end at one point (the
        // middle of the two places an entry can take from).
        let places = vec![vec![(1, 0)], vec![(1, 2)], vec![(3, 1)]];
        let steps = merge_steps(&places, Meet::Middle, 12);
        let xs = done(&places, &[0.0, 4.0, 10.0], &steps);
        assert!(xs.iter().all(|(_, x)| (*x - 5.0).abs() < 1e-9), "{xs:?}");
    }
}
