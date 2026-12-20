//! The baked light of a course's corners: each drawn face holds a light byte (0 dark .. 255 full)
//! for each of its four corners, and the same point has one in every face that uses it. A corner
//! tool sets or steps the light at points, in every face that uses each of them.

use super::image::{CourseImage, PointUsers, is_drawn};
use super::look::{corner_points, lights_of};

/// What the tool does to the light of the corners picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightEdit {
    /// Every corner gets this light.
    Set(u8),
    /// Every corner's light goes up (positive) or down (negative) by this much, kept within 0..=255.
    Step(i16),
}

impl LightEdit {
    /// The light a corner of light `old` gets.
    pub fn apply(self, old: u8) -> u8 {
        match self {
            LightEdit::Set(value) => value,
            LightEdit::Step(by) => (i16::from(old) + by).clamp(0, 255) as u8,
        }
    }
}

/// The corners of the drawn faces `live` accepts that are at one of `points`: each face with its four
/// light bytes as the edit makes them. A face none of whose corners change is left out.
pub fn corner_lights(
    image: &CourseImage,
    users: &PointUsers,
    points: &[u32],
    live: impl Fn(u32) -> bool,
    edit: LightEdit,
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
            let before = lights_of(bytes);
            let after = std::array::from_fn(|k| {
                if points.contains(&corners[k]) {
                    edit.apply(before[k])
                } else {
                    before[k]
                }
            });
            (after != before).then_some((face, after))
        })
        .collect()
}

/// The lights the corners at `points` have now, in the faces `live` accepts: the least and the
/// greatest (equal where they all agree), `None` where there are none.
pub fn light_range(
    image: &CourseImage,
    users: &PointUsers,
    points: &[u32],
    live: impl Fn(u32) -> bool,
) -> Option<(u8, u8)> {
    let mut range: Option<(u8, u8)> = None;
    for &p in points {
        for &face in users.of(p).iter().filter(|&&f| live(f)) {
            let Some(bytes) = image.faces.get(face as usize).filter(|b| is_drawn(b)) else {
                continue;
            };
            let (corners, lights) = (corner_points(bytes), lights_of(bytes));
            for k in (0..4).filter(|&k| corners[k] == p) {
                let v = lights[k];
                range = Some(range.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))));
            }
        }
    }
    range
}

/// The switch bit of a face lit by the stage's street lamps at night (`race::lights::EXTRA_LIGHTS`).
const LAMP_LIT: u16 = crate::race::lights::EXTRA_LIGHTS;
/// Where a face keeps its corners' amounts of the stage's first lamp colour (a two-sided face its
/// back's light).
const LAMP_AMOUNTS: usize = 0x28;

/// The lamp light (the amount of the stage's first lamp colour, 0 none .. 255 full) the corners
/// at `points` have now, in the faces `live` accepts: the least and the greatest, `None` where
/// there are none. A face that is not lamp lit has none at its corners; a face drawn from both
/// sides has no lamp light of its own and is left out.
pub fn lamp_range(
    image: &CourseImage,
    users: &PointUsers,
    points: &[u32],
    live: impl Fn(u32) -> bool,
) -> Option<(u8, u8)> {
    let mut range: Option<(u8, u8)> = None;
    for &p in points {
        for &face in users.of(p).iter().filter(|&&f| live(f)) {
            let Some(bytes) = image
                .faces
                .get(face as usize)
                .filter(|b| is_drawn(b) && !crate::race::face_drawing::two_sided(b[0]))
            else {
                continue;
            };
            let lit = u16::from_le_bytes([bytes[2], bytes[3]]) & LAMP_LIT != 0;
            let corners = corner_points(bytes);
            for k in (0..4).filter(|&k| corners[k] == p) {
                let v = if lit { bytes[LAMP_AMOUNTS + k] } else { 0 };
                range = Some(range.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))));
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
    fn the_lamp_light_of_corners_is_none_where_the_face_is_not_lamp_lit() {
        let mut image = straight(6, 10, 10);
        let users = image.point_users();
        let point = image.face_points(&image.faces[1])[0];
        let faces: Vec<u32> = users.of(point).to_vec();
        // Bytes left in the place of the lamp amounts count for nothing without the switch bit.
        for &f in &faces {
            image.faces[f as usize][LAMP_AMOUNTS..LAMP_AMOUNTS + 4].fill(90);
        }
        assert_eq!(lamp_range(&image, &users, &[point], |_| true), Some((0, 0)));
        let lit = faces[0] as usize;
        let bits = u16::from_le_bytes([image.faces[lit][2], image.faces[lit][3]]) | LAMP_LIT;
        image.faces[lit][2..4].copy_from_slice(&bits.to_le_bytes());
        let want = if faces.len() > 1 { (0, 90) } else { (90, 90) };
        assert_eq!(lamp_range(&image, &users, &[point], |_| true), Some(want));
        // A face drawn from both sides keeps its back's light there.
        image.faces[lit][0] |= 8;
        assert_eq!(
            lamp_range(&image, &users, &[point], |f| f as usize == lit),
            None
        );
        assert_eq!(lamp_range(&image, &users, &[point], |_| false), None);
    }

    #[test]
    fn a_step_stays_within_the_byte() {
        assert_eq!(LightEdit::Step(-16).apply(10), 0);
        assert_eq!(LightEdit::Step(16).apply(250), 255);
        assert_eq!(LightEdit::Step(-16).apply(100), 84);
        assert_eq!(LightEdit::Set(7).apply(200), 7);
    }

    #[test]
    fn a_point_is_lit_in_every_face_that_uses_it_and_only_there() {
        let image = straight(6, 10, 10);
        let users = image.point_users();
        // The point faces 1 and 2 share (the road's strip: neighbouring quads share two points).
        let shared = users.of(image.face_points(&image.faces[1])[0]).to_vec();
        assert!(!shared.is_empty());
        let point = image.face_points(&image.faces[1])[0];
        let got = corner_lights(&image, &users, &[point], |_| true, LightEdit::Set(33));
        let faces: Vec<u32> = got.iter().map(|(f, _)| *f).collect();
        assert!(faces.iter().all(|f| shared.contains(f)));
        for (face, lights) in &got {
            let corners = corner_points(&image.faces[*face as usize]);
            for k in 0..4 {
                if corners[k] == point {
                    assert_eq!(lights[k], 33);
                } else {
                    assert_eq!(lights[k], lights_of(&image.faces[*face as usize])[k]);
                }
            }
        }
        // A face that is not live is left alone; setting the light it has changes nothing.
        let none = corner_lights(&image, &users, &[point], |_| false, LightEdit::Set(33));
        assert!(none.is_empty());
        let (lo, hi) = light_range(&image, &users, &[point], |_| true).unwrap();
        assert!(lo <= hi);
        let same = corner_lights(&image, &users, &[point], |_| true, LightEdit::Set(lo));
        assert!(same.len() <= got.len());
        if lo == hi {
            assert!(same.is_empty());
        }
    }
}
