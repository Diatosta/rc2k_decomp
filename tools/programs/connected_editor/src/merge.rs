//! Merging places: what the editors (the join editor, the stage editor) do when two or more places
//! of a course are chosen and told to meet. A place holds the corners of every face that has one
//! there; a merge entry holds corners of different faces that go to one point, so the places'
//! corners are grouped into entries here and the editors write one entry for each group.

/// A corner of a face: the face and the corner's number in it.
pub type CornerAt = (usize, usize);

/// The groups of corners to merge when `places` (each the corners of every face that has one there,
/// in the order the places were chosen) are told to meet. Each group has corners of different
/// faces, at most one from each place and in the places' order; every corner of every place is in
/// a group where another place has a corner of another face, so that no face keeps its point
/// where the place was. A group with a single corner is never made, so places that hold corners of
/// one face only give no group.
pub fn merge_places(places: &[Vec<CornerAt>]) -> Vec<Vec<CornerAt>> {
    let mut groups: Vec<Vec<CornerAt>> = Vec::new();
    for (i, place) in places.iter().enumerate() {
        for &corner in place {
            let mut faces = vec![corner.0];
            let mut picked: Vec<Option<CornerAt>> = vec![None; places.len()];
            picked[i] = Some(corner);
            for (j, other) in places.iter().enumerate().filter(|(j, _)| *j != i) {
                if let Some(&c) = other.iter().find(|c| !faces.contains(&c.0)) {
                    faces.push(c.0);
                    picked[j] = Some(c);
                }
            }
            let group: Vec<CornerAt> = picked.into_iter().flatten().collect();
            if group.len() < 2 {
                continue;
            }
            let mut key = group.clone();
            key.sort_unstable();
            if !groups.iter().any(|g| {
                let mut other = g.clone();
                other.sort_unstable();
                other == key
            }) {
                groups.push(group);
            }
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_places_pair_every_corner_with_one_of_another_face() {
        // A: faces 1 and 2; B: faces 2 and 3.
        let a = vec![(1, 0), (2, 1)];
        let b = vec![(2, 3), (3, 2)];
        let groups = merge_places(&[a, b]);
        assert_eq!(
            groups,
            vec![
                vec![(1, 0), (2, 3)],
                vec![(2, 1), (3, 2)],
                vec![(1, 0), (3, 2)],
            ]
        );
    }

    #[test]
    fn single_corners_make_one_group_however_many_places() {
        let groups = merge_places(&[vec![(1, 0)], vec![(2, 1)], vec![(3, 2)], vec![(4, 3)]]);
        assert_eq!(groups, vec![vec![(1, 0), (2, 1), (3, 2), (4, 3)]]);
    }

    #[test]
    fn twelve_places_of_one_corner_each_make_one_group_of_twelve() {
        let places: Vec<Vec<CornerAt>> = (0..12).map(|i| vec![(i + 1, i % 4)]).collect();
        let groups = merge_places(&places);
        assert_eq!(
            groups,
            vec![places.into_iter().flatten().collect::<Vec<_>>()]
        );
    }

    #[test]
    fn a_group_is_made_once_and_keeps_the_places_order() {
        // Both places hold faces 1 and 2: starting from either face of the first place gives its
        // own group; the second place's corners then give the same two again.
        let groups = merge_places(&[vec![(1, 0), (2, 0)], vec![(1, 1), (2, 1)]]);
        assert_eq!(groups, vec![vec![(1, 0), (2, 1)], vec![(2, 0), (1, 1)]]);
    }

    #[test]
    fn a_place_with_no_other_face_to_meet_is_left_out() {
        // The middle place holds only face 1's corner, which the first place also holds: the
        // first place meets the third instead, and the middle one meets the third.
        let groups = merge_places(&[vec![(1, 0)], vec![(1, 2)], vec![(3, 1)]]);
        assert_eq!(groups, vec![vec![(1, 0), (3, 1)], vec![(1, 2), (3, 1)]]);
        // Corners of one face only: nothing to merge.
        assert!(merge_places(&[vec![(1, 0)], vec![(1, 1)]]).is_empty());
        assert!(merge_places(&[vec![(1, 0)]]).is_empty());
        assert!(merge_places(&[]).is_empty());
    }
}
