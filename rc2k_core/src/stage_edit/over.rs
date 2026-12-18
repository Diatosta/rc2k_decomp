//! The picture over a face's own: a drawn face may carry a second picture, laid over the first as
//! the first is, that shows through by an opacity at each of the face's four corners (0 clear
//! .. 255 full; a face whose four are 0 shows none). The opacities are the bytes at 0x22 .. 0x25;
//! the last of them is also the face's flags byte, whose way bits stay the face's own (so the
//! opacity there is within a few of what is asked).

use super::image::{CourseImage, FaceBytes, PointUsers, is_drawn};
use super::look::corner_points;
use crate::race::faces::second_texture_of;

/// Where the four corners' opacities are.
const AT: usize = 0x22;
/// The bits of the flags byte (the fourth opacity's byte) that name the one direction a face is for.
pub const WAY_BITS: u8 = 0x06;
/// The opacity of a corner that shows the picture whole.
pub const OPAQUE: u8 = 0xFF;

/// The opacity of a face's four corners as the face keeps it (the fourth without the way bits).
pub fn opacity_of(face: &FaceBytes) -> [u8; 4] {
    let mut o: [u8; 4] = std::array::from_fn(|k| face[AT + k]);
    o[3] &= !WAY_BITS;
    o
}

/// Puts the opacity of a face's four corners; the face's way bits stay.
pub fn put_opacity(face: &mut FaceBytes, opacity: [u8; 4]) {
    let way = face[AT + 3] & WAY_BITS;
    face[AT..AT + 4].copy_from_slice(&opacity);
    face[AT + 3] = (face[AT + 3] & !WAY_BITS) | way;
}

/// The corners of the drawn faces `live` accepts that are at one of `points`: each face with its
/// four opacities as `value` makes them (`value` gives a point's opacity, or none to leave its
/// corners as they are). A face none of whose corners change is left out.
pub fn corner_opacities(
    image: &CourseImage,
    users: &PointUsers,
    points: &[u32],
    live: impl Fn(u32) -> bool,
    value: impl Fn(u32) -> Option<u8>,
) -> Vec<(u32, [u8; 4])> {
    let mut faces: Vec<u32> = points
        .iter()
        .flat_map(|&p| users.of(p).iter().copied())
        .filter(|&f| live(f))
        .collect();
    faces.sort_unstable();
    faces.dedup();
    faces
        .into_iter()
        .filter_map(|face| {
            let bytes = image.faces.get(face as usize).filter(|b| is_drawn(b))?;
            let corners = corner_points(bytes);
            let before = opacity_of(bytes);
            let after = std::array::from_fn(|k| {
                if points.contains(&corners[k]) {
                    value(corners[k]).map_or(before[k], |v| if k == 3 { v & !WAY_BITS } else { v })
                } else {
                    before[k]
                }
            });
            (after != before).then_some((face, after))
        })
        .collect()
}

/// The lowest and the highest opacity of the picture over at `points`: the corners there of the
/// drawn faces `live` accepts that carry a picture over their own. None when no such face has a
/// corner at any of the points.
pub fn opacity_at(
    image: &CourseImage,
    users: &PointUsers,
    points: &[u32],
    live: impl Fn(u32) -> bool,
) -> Option<(u8, u8)> {
    let mut range: Option<(u8, u8)> = None;
    for &point in points {
        for &face in users.of(point) {
            let Some(bytes) = image.faces.get(face as usize) else {
                continue;
            };
            if !live(face) || !is_drawn(bytes) || second_texture_of(bytes) == 0 {
                continue;
            }
            let corners = corner_points(bytes);
            let opacity = opacity_of(bytes);
            for k in (0..4).filter(|&k| corners[k] == point) {
                let o = opacity[k];
                range = Some(range.map_or((o, o), |(lo, hi)| (lo.min(o), hi.max(o))));
            }
        }
    }
    range
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;

    #[test]
    fn the_flags_of_the_fourth_byte_stay() {
        let mut face = [0u8; 0x40];
        face[0x25] = 0x04;
        put_opacity(&mut face, [1, 2, 3, 0xFF]);
        assert_eq!(&face[0x22..0x26], &[1, 2, 3, 0xF9 | 0x04]);
        assert_eq!(opacity_of(&face), [1, 2, 3, 0xF9]);
    }

    #[test]
    fn only_the_corners_at_the_points_change() {
        let image = straight(4, 10, 10);
        let users = image.point_users();
        let face = 1;
        let corners = corner_points(&image.faces[face as usize]);
        let made = corner_opacities(&image, &users, &[corners[1]], |_| true, |_| Some(100));
        let (_, o) = made.iter().find(|(f, _)| *f == face).expect("the face");
        assert_eq!(o[1], 100);
        assert_eq!([o[0], o[2], o[3]], [0, 0, 0]);
        // Nothing changes when the corners have it already.
        let again = corner_opacities(&image, &users, &[corners[1]], |_| true, |_| Some(0));
        assert!(again.is_empty());
    }

    #[test]
    fn the_opacity_at_the_points_counts_only_faces_with_a_picture_over() {
        let mut image = straight(4, 10, 10);
        let users = image.point_users();
        let face = 1usize;
        let corners = corner_points(&image.faces[face]);
        // No face has a picture over its own yet: nothing to show.
        assert_eq!(opacity_at(&image, &users, &corners, |_| true), None);
        let first = crate::race::faces::texture_of(&image.faces[face]);
        crate::race::faces::store_textures(&mut image.faces[face], first, 7);
        put_opacity(&mut image.faces[face], [40, 200, 200, 0x80]);
        assert_eq!(
            opacity_at(&image, &users, &[corners[1]], |_| true),
            Some((200, 200))
        );
        assert_eq!(
            opacity_at(&image, &users, &corners, |_| true),
            Some((40, 200))
        );
        // A face the edit took away is not counted.
        assert_eq!(
            opacity_at(&image, &users, &corners, |f| f != face as u32),
            None
        );
    }
}
