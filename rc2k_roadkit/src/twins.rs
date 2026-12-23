//! Twin faces: two drawn faces with the same corner points. A face is named by its corners, so a
//! twin cannot be told from its other half, and the game draws both on the same pixels. A face that
//! has collapsed to a line or a point is drawn as nothing and is no twin.

use super::course::{CourseImage, MADE_STAGE, dword, is_geometry};
use crate::cheap::{Map as HashMap, Set as HashSet};

/// The most distinct corner places a face has that is not drawn: with two or fewer it has no area (a
/// merged corner can leave a face a line, which the game draws as nothing).
const UNDRAWN: usize = 2;

/// A face's corner places, sorted and without repeats: what two twins have in common.
pub fn corners_of(image: &CourseImage, face: &[u8; super::course::FACE]) -> Vec<[i32; 3]> {
    let mut corners: Vec<[i32; 3]> = (0..4)
        .map(|k| image.points[dword(face, 4 + 4 * k) as usize])
        .collect();
    corners.sort_unstable();
    corners.dedup();
    corners
}

/// The corner places of every drawn face of the image.
pub fn places(image: &CourseImage) -> HashSet<Vec<[i32; 3]>> {
    image
        .faces
        .iter()
        .filter(|f| is_geometry(f))
        .map(|f| corners_of(image, f))
        .filter(|c| c.len() > UNDRAWN)
        .collect()
}

/// The groups of drawn faces (face numbers, ascending) that have the same corner places, each group
/// of two or more, in order of their first face.
pub fn groups(image: &CourseImage) -> Vec<Vec<usize>> {
    let mut by_corners: HashMap<Vec<[i32; 3]>, Vec<usize>> = HashMap::default();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_geometry(face) {
            continue;
        }
        let corners = corners_of(image, face);
        if corners.len() > UNDRAWN {
            by_corners.entry(corners).or_default().push(n);
        }
    }
    let mut groups: Vec<Vec<usize>> = by_corners.into_values().filter(|g| g.len() > 1).collect();
    groups.sort();
    groups
}

/// Takes away the builder's faces (those no stage's file gave: `CourseImage::origin` has none, or
/// `MADE_STAGE`) whose corner places are those of a face that stands before them (a stage's, or an
/// earlier face of the builder's): of two twins the one that comes first stays. A stage's own twins
/// stay, as the stage has them. Returns how many were taken away.
pub fn drop_made(image: &mut CourseImage) -> usize {
    let mine = |n: usize| {
        image
            .origin
            .get(n)
            .copied()
            .flatten()
            .is_none_or(|o| o.stage == MADE_STAGE)
    };
    let mut seen: HashSet<Vec<[i32; 3]>> = image
        .faces
        .iter()
        .enumerate()
        .filter(|(n, f)| !mine(*n) && is_geometry(f))
        .map(|(_, f)| corners_of(image, f))
        .collect();
    let gone: Vec<bool> = image
        .faces
        .iter()
        .enumerate()
        .map(|(n, f)| {
            mine(n) && is_geometry(f) && {
                let corners = corners_of(image, f);
                corners.len() > UNDRAWN && !seen.insert(corners)
            }
        })
        .collect();
    let count = gone.iter().filter(|&&g| g).count();
    if count > 0 {
        image.retain_faces(|n, _| !gone[n]);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, set_dword};

    /// An image with a face on each list of corner places, sharing points where the places are equal.
    fn image_of(faces: &[[[i32; 3]; 3]]) -> CourseImage {
        let mut image = crate::course::tests::straight(1, 0, 0);
        image.faces.clear();
        image.points.clear();
        image.origin.clear();
        for corners in faces {
            let mut face = [0u8; FACE];
            for k in 0..4 {
                let place = corners[k.min(2)];
                let id = image
                    .points
                    .iter()
                    .position(|p| *p == place)
                    .unwrap_or_else(|| {
                        image.points.push(place);
                        image.points.len() - 1
                    });
                set_dword(&mut face, 4 + 4 * k, id as u32);
            }
            image.faces.push(face);
        }
        image
    }

    const A: [[i32; 3]; 3] = [[0, 0, 0], [65536, 0, 0], [0, 0, 65536]];
    const B: [[i32; 3]; 3] = [[0, 0, 0], [65536, 0, 0], [65536, 0, 65536]];

    #[test]
    fn faces_with_the_same_corners_in_any_order_are_twins() {
        let turned = [A[2], A[0], A[1]];
        let image = image_of(&[A, B, turned]);
        assert_eq!(groups(&image), vec![vec![0, 2]]);
    }

    #[test]
    fn of_two_made_twins_the_later_goes_and_a_stages_own_twins_stay() {
        // Faces 0 and 1 are the stage's twins; 2, 3 and 4 the builder's: 2 a twin of 0, 4 of 3.
        let mut image = image_of(&[A, A, A, B, B]);
        image.tag_origin(1);
        image.origin.truncate(2);
        image.tag_made();
        assert_eq!(drop_made(&mut image), 2);
        assert_eq!(image.faces.len(), 3);
        assert_eq!(groups(&image), vec![vec![0, 1]]);
    }
}
