//! A face's own picture corners: the builder's way to show a part of a picture on a face that is
//! not a whole tile.
//!
//! A face is laid by its texture's record: the four corners of the picture, taken in the order the
//! face's type byte says. A face cut out of a tile would then show the whole picture squeezed
//! into the piece. Instead the piece carries the corners of *its part* of the tile's picture
//! (`CourseImage::pictures`; the file keeps them in its `FPIC` section, see
//! `race::extended_course`), so that the pieces of a tile show the tile's picture as one with no
//! seam between them and nothing in the stage's table of textures for the cut.
//!
//! The corners are in the polygon drawer's own unit (`extended_course::PAGE` is a whole page of the
//! texture); `tile_corners` reads a tile's whole corners from a texture's record, `part_of` works
//! out the corners of a part of them, and `cut_in_two` cuts a drawn face in two and gives each
//! piece its part.

use super::EditError;
use super::image::{CourseImage, FACE, FaceBytes, Point, dword, is_drawn, set_dword};
use super::placement::FaceAxis;
use crate::race::extended_course::PictureCorners;

/// The per-corner bytes of a face: the lights, the second texture's blends, and the back's two.
pub const CORNER_BYTES: [usize; 4] = [0x14, 0x22, 0x28, 0x2C];

/// The corners of a whole tile's picture: what a face of the type byte's order `order` laid by
/// the texture record `record` (the picture's four corners as u16 pairs first) of a texture of kind
/// `kind` shows at each of its four corners.
pub fn tile_corners(record: &[u8], order: u8, kind: u32) -> Result<PictureCorners, EditError> {
    rc2k_program::knife::tile_corners(record, order, kind)
        .ok_or_else(|| EditError::new("a texture record cut short"))
}

/// The picture corners of a part of a tile: `part` gives where each of the part's four corners lies
/// in the tile, as (s, t) with (0, 0) the tile's corner 0, (1, 0) its corner 1, (0, 1) its corner
/// 2 and (1, 1) its corner 3 (a tile is a four-cornered face whose picture runs across it as the
/// corners say; a part outside the tile, or a repeat beyond it, has s or t past 0 .. 1). `whole` is
/// the tile's own corners. The picture is mixed across the tile bilinearly and each coordinate is
/// rounded to the nearest whole unit. Refused: a part whose corner lies where the picture would
/// have a negative coordinate or one past the 255th page, and a part that is not a number.
pub fn part_of(whole: PictureCorners, part: [[f64; 2]; 4]) -> Result<PictureCorners, EditError> {
    let mut out = [[0u32; 2]; 4];
    for (k, &[s, t]) in part.iter().enumerate() {
        if !(s.is_finite() && t.is_finite()) {
            return Err(EditError::new(
                "a part of a tile at a place that is no number",
            ));
        }
        for (axis, put) in out[k].iter_mut().enumerate() {
            let at = |c: usize| f64::from(whole[c][axis]);
            let value = (1.0 - s) * (1.0 - t) * at(0)
                + s * (1.0 - t) * at(1)
                + (1.0 - s) * t * at(2)
                + s * t * at(3);
            let value = value.round();
            if !(0.0..=f64::from(u32::MAX)).contains(&value) {
                return Err(EditError::new(
                    "a part of a tile whose picture runs outside the 255 pages the coordinates hold",
                ));
            }
            *put = value as u32;
        }
    }
    Ok(out)
}

/// A piece of a cut face: its four corners' point numbers and, for each, the old corner its
/// per-corner bytes are taken from.
type Piece = ([u32; 4], [usize; 4]);

/// The point `at` of the way from `a` to `b`, each axis rounded to the nearest whole unit.
fn between(a: Point, b: Point, at: f64) -> Point {
    std::array::from_fn(|i| a[i] + (f64::from(b[i] - a[i]) * at).round() as i32)
}

/// Cuts the drawn face `face` of `image` in two across `axis` at the fraction `at` of the way
/// (0 to 1, exclusive) along it, and gives each piece its part of the tile's picture `whole` (the
/// face's own corners when it has them: pass them; else `tile_corners`). The face keeps its number
/// as the piece that holds its corner 0; the other piece is a new face at the end of the image, its
/// number given back. Both pieces are copies of the face but for their corners: the new corners'
/// per-corner bytes (light, blend) are those of the nearer old corner (the first when halfway), and
/// the two new points are made on the edges the cut crosses. A triangle is refused (it has no
/// side to cut across).
///
/// `FaceAxis::Down` cuts across the face's down (corner 0 to 2): the pieces are the one at corners 0
/// and 1, and the one at corners 2 and 3. `FaceAxis::Side` cuts across its side (corner 0 to 1).
pub fn cut_in_two(
    image: &mut CourseImage,
    face: usize,
    axis: FaceAxis,
    at: f64,
    whole: PictureCorners,
) -> Result<usize, EditError> {
    if !(at > 0.0 && at < 1.0) {
        return Err(EditError::new(
            "a face cut at a place that is not inside it",
        ));
    }
    let old: FaceBytes = *image
        .faces
        .get(face)
        .filter(|f| is_drawn(f))
        .ok_or_else(|| EditError::new(format!("face {face} is not a drawn face")))?;
    if image.corner_numbers(&old).len() < 4 {
        return Err(EditError::new(format!(
            "face {face} is a triangle: it has no side to cut across"
        )));
    }
    let numbers: [u32; 4] = std::array::from_fn(|k| dword(&old, 4 + 4 * k));
    let corner = |k: usize| image.points[numbers[k] as usize];
    // The ends of the two edges the cut crosses, and the pieces' corners as (old corner, or a new
    // point 0 / 1) and where they lie in the tile.
    let ((e0, e1), (f0, f1)) = match axis {
        FaceAxis::Down => ((0, 2), (1, 3)),
        FaceAxis::Side => ((0, 1), (2, 3)),
    };
    let new_points = [
        between(corner(e0), corner(e1), at),
        between(corner(f0), corner(f1), at),
    ];
    let first_new = image.points.len() as u32;
    image.points.extend(new_points);
    let (a, b) = (first_new, first_new + 1);
    // Each piece: its four corners (point numbers, and for the per-corner bytes the old corner each
    // takes them from) and where they lie in the tile.
    let near = |from: usize, to: usize| if at <= 0.5 { from } else { to };
    let (pieces, parts): ([Piece; 2], [[[f64; 2]; 4]; 2]) = match axis {
        FaceAxis::Down => (
            [
                (
                    [numbers[0], numbers[1], a, b],
                    [0, 1, near(0, 2), near(1, 3)],
                ),
                (
                    [a, b, numbers[2], numbers[3]],
                    [near(0, 2), near(1, 3), 2, 3],
                ),
            ],
            [
                [[0.0, 0.0], [1.0, 0.0], [0.0, at], [1.0, at]],
                [[0.0, at], [1.0, at], [0.0, 1.0], [1.0, 1.0]],
            ],
        ),
        FaceAxis::Side => (
            [
                (
                    [numbers[0], a, numbers[2], b],
                    [0, near(0, 1), 2, near(2, 3)],
                ),
                (
                    [a, numbers[1], b, numbers[3]],
                    [near(0, 1), 1, near(2, 3), 3],
                ),
            ],
            [
                [[0.0, 0.0], [at, 0.0], [0.0, 1.0], [at, 1.0]],
                [[at, 0.0], [1.0, 0.0], [at, 1.0], [1.0, 1.0]],
            ],
        ),
    };
    let mut records = [old; 2];
    for ((record, (points, from)), _) in records.iter_mut().zip(pieces).zip(&parts) {
        for k in 0..4 {
            set_dword(record, 4 + 4 * k, points[k]);
            for base in CORNER_BYTES {
                record[base + k] = old[base + from[k]];
            }
        }
    }
    let corners = [part_of(whole, parts[0])?, part_of(whole, parts[1])?];
    let new_face = image.faces.len();
    debug_assert_eq!(records[0].len(), FACE);
    image.faces[face] = records[0];
    image.faces.push(records[1]);
    image.pictures.insert(face as u32, corners[0]);
    image.pictures.insert(new_face as u32, corners[1]);
    Ok(new_face)
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;
    use crate::race::extended_course::{self, Extras, FacePicture};

    /// A record of a picture on the page's first quarter: corner c at (0x3F00 * (c & 1),
    /// 0x3F00 * (c >> 1)) as u16 pairs (8.8 pixels).
    fn quarter_record() -> Vec<u8> {
        let mut record = vec![0u8; 0x80];
        for c in 0..4usize {
            let (u, v) = (0x3F00 * (c as u16 & 1), 0x3F00 * (c as u16 >> 1));
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        record
    }

    #[test]
    fn a_tiles_corners_follow_the_record_and_the_order() {
        let record = quarter_record();
        let first = tile_corners(&record, 0, 0x10).unwrap();
        assert_eq!(first[0], [0, 0]);
        assert_eq!(first[1], [0x3F00 << 8, 0]);
        assert_eq!(first[2], [0, 0x3F00 << 8]);
        assert_eq!(first[3], [0x3F00 << 8, 0x3F00 << 8]);
        // Order 1 takes picture corners 1, 0, 3, 2: the picture mirrored across.
        let mirrored = tile_corners(&record, 1, 0x10).unwrap();
        assert_eq!(mirrored, [first[1], first[0], first[3], first[2]]);
        // A size from 0x190 up runs twice as far.
        let twice = tile_corners(&quarter_record(), 0, 0x26F0).unwrap();
        assert_eq!(twice[3], [first[3][0] * 2, first[3][1] * 2]);
        assert!(tile_corners(&record[..8], 0, 0x10).is_err());
    }

    #[test]
    fn the_whole_tile_is_the_whole_part_and_halves_meet_exactly() {
        let whole = tile_corners(&quarter_record(), 0, 0x10).unwrap();
        let all = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
        assert_eq!(part_of(whole, all).unwrap(), whole);
        let low = part_of(whole, [[0.0, 0.0], [1.0, 0.0], [0.0, 0.5], [1.0, 0.5]]).unwrap();
        let high = part_of(whole, [[0.0, 0.5], [1.0, 0.5], [0.0, 1.0], [1.0, 1.0]]).unwrap();
        assert_eq!((low[2], low[3]), (high[0], high[1]));
        assert_eq!(low[0], whole[0]);
        assert_eq!(high[3], whole[3]);
        // A repeat: two tiles across the face.
        let twice = part_of(whole, [[0.0, 0.0], [2.0, 0.0], [0.0, 1.0], [2.0, 1.0]]).unwrap();
        assert_eq!(twice[1][0], 2 * whole[1][0]);
        // Out of what the coordinates hold, and not numbers.
        assert!(part_of(whole, [[-1.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]).is_err());
        assert!(part_of(whole, [[0.0, 0.0], [3000.0, 0.0], [0.0, 1.0], [1.0, 1.0]]).is_err());
        assert!(part_of(whole, [[f64::NAN, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]).is_err());
        // A coordinate holds a sub-texel window: a sixty-fourth of a texel along a tile.
        let texel = part_of(
            whole,
            [[0.0; 2], [1.0 / 64.0, 0.0], [0.0, 1.0], [1.0 / 64.0, 1.0]],
        );
        assert_ne!(texel.unwrap()[1][0], 0);
    }

    #[test]
    fn a_face_cut_in_two_gives_each_piece_its_part_across_both_axes() {
        let whole = tile_corners(&quarter_record(), 0, 0x10).unwrap();
        for axis in [FaceAxis::Down, FaceAxis::Side] {
            let mut image = straight(2, 0, 0);
            let before = image.points.len();
            let new = cut_in_two(&mut image, 1, axis, 0.25, whole).unwrap();
            assert_eq!(new, image.faces.len() - 1);
            assert_eq!(image.points.len(), before + 2);
            assert_eq!(image.faces[1][..4], image.faces[new][..4]);
            let (a, b) = (image.pictures[&1], image.pictures[&(new as u32)]);
            let shared: Vec<u32> = (0..4)
                .map(|k| dword(&image.faces[1], 4 + 4 * k))
                .filter(|p| (0..4).any(|j| dword(&image.faces[new], 4 + 4 * j) == *p))
                .collect();
            assert_eq!(shared.len(), 2, "the pieces share the cut");
            // The shared corners show the same picture place on both pieces.
            for p in shared {
                let place = |face: usize, c: PictureCorners| {
                    let k = (0..4)
                        .find(|&k| dword(&image.faces[face], 4 + 4 * k) == p)
                        .unwrap();
                    c[k]
                };
                assert_eq!(place(1, a), place(new, b));
            }
            // The faces that were not cut have none, and a triangle or a marker is refused.
            assert_eq!(image.pictures.len(), 2);
            let marker = image.faces.iter().position(|f| !is_drawn(f)).unwrap();
            assert!(cut_in_two(&mut image, marker, axis, 0.5, whole).is_err());
            assert!(cut_in_two(&mut image, 0, axis, 1.0, whole).is_err());
        }
        let mut image = straight(1, 0, 0);
        let third = dword(&image.faces[0], 12);
        super::set_dword(&mut image.faces[0], 16, third);
        assert!(cut_in_two(&mut image, 0, FaceAxis::Down, 0.5, whole).is_err());
    }

    #[test]
    fn the_cut_faces_are_saved_in_the_extended_format_and_read_back_the_same() {
        let whole = tile_corners(&quarter_record(), 0, 0x10).unwrap();
        let mut image = straight(3, 0, 0);
        let plain = image.to_file(&Extras::default()).unwrap();
        assert!(!extended_course::is_extended(&plain));
        let new = cut_in_two(&mut image, 1, FaceAxis::Down, 0.5, whole).unwrap();
        // The picture over a face's own may have corners of its own (a key with the bit).
        let over_key = new as u32 | extended_course::OVER_PICTURE;
        image.pictures.insert(over_key, [[9, 9]; 4]);
        let file = image.to_file(&Extras::default()).unwrap();
        assert!(extended_course::is_extended(&file));
        // The same image gives the same bytes, and reading it back gives the same pictures on the
        // same faces (the file's numbers are the packed ones: the pictures follow their faces).
        assert_eq!(file, image.to_file(&Extras::default()).unwrap());
        let (back, extras) = CourseImage::parse_file(&file).unwrap();
        assert!(extras.face_pictures.is_empty());
        let packed = image.pack_mapped();
        for old in [1u32, new as u32] {
            assert_eq!(
                back.pictures[&packed.faces[old as usize]],
                image.pictures[&old]
            );
        }
        assert_eq!(
            back.pictures[&(packed.faces[new] | extended_course::OVER_PICTURE)],
            [[9, 9]; 4]
        );
        assert_eq!(back.pictures.len(), 3);
        image.pictures.remove(&over_key);
        // Written again, the bytes are those that were read.
        assert_eq!(back.to_file(&extras).unwrap(), file);
        // A face taken away takes its corners away, and the format with them.
        let kept = image
            .pack_keeping_file(|n, _| n != 1 && n != new, &Extras::default(), false)
            .unwrap();
        assert!(!extended_course::is_extended(&kept.file));
        // Extras read from a file that had picture corners do not bring them back: the image's own
        // (none here) are the course's.
        let stale = Extras {
            face_pictures: vec![FacePicture {
                face: 1,
                corners: [[5, 5]; 4],
            }],
            ..Extras::default()
        };
        let plain = straight(3, 0, 0);
        let file = plain.to_file(&stale).unwrap();
        assert!(!extended_course::is_extended(&file));
        let one = image
            .pack_keeping_file(|n, _| n != 1, &Extras::default(), false)
            .unwrap();
        let (just, _) = CourseImage::parse_file(&one.file).unwrap();
        assert_eq!(just.pictures.len(), 1);
        assert_eq!(
            just.pictures.values().next(),
            image.pictures.get(&(new as u32))
        );
        // Taking the corners off a face brings the game's format back.
        image.set_picture(1, None).unwrap();
        image.set_picture(new, None).unwrap();
        assert_eq!(image.to_file(&Extras::default()).unwrap(), image.pack());
    }

    #[test]
    fn picture_corners_the_extras_were_read_with_are_not_written_with_another_course() {
        // A course with cut faces is read (its extras hold its faces' corners, as a race's do);
        // another course with none of its own, written with those extras (a stage laid again by a
        // builder that cuts nothing), has none: they would name faces it does not have.
        let whole = tile_corners(&quarter_record(), 0, 0x10).unwrap();
        let mut cut = straight(3, 0, 0);
        cut_in_two(&mut cut, 1, FaceAxis::Down, 0.5, whole).unwrap();
        let file = cut.to_file(&Extras::default()).unwrap();
        let read = extended_course::split(&file).unwrap().extras;
        assert_eq!(read.face_pictures.len(), 2);
        let other = straight(1, 0, 0);
        let written = other.to_file(&read).unwrap();
        assert!(!extended_course::is_extended(&written));
        let kept = other.pack_keeping_file(|_, _| true, &read, false).unwrap();
        assert_eq!(kept.file, written);
        CourseImage::parse_file(&written).unwrap();
    }

    #[test]
    fn a_marker_or_a_face_that_is_not_there_cannot_carry_corners() {
        let mut image = straight(1, 0, 0);
        let corners = [[1, 2]; 4];
        assert!(image.set_picture(0, Some(corners)).is_ok());
        assert!(image.set_picture(1, Some(corners)).is_err());
        assert!(image.set_picture(99, Some(corners)).is_err());
    }

    #[test]
    fn a_container_with_bad_face_pictures_is_refused() {
        let image = straight(3, 0, 0);
        let course = image.pack();
        let corners = [[1, 2], [3, 4], [5, 6], [7, 8]];
        let with = |faces: &[u32]| Extras {
            face_pictures: faces
                .iter()
                .map(|&face| FacePicture { face, corners })
                .collect(),
            ..Extras::default()
        };
        let file = extended_course::join(&course, &with(&[0, 2])).unwrap();
        assert_eq!(
            extended_course::split(&file)
                .unwrap()
                .extras
                .face_pictures
                .len(),
            2
        );
        // Out of range (3 drawn faces, then markers), a marker, not rising, twice.
        for bad in [&[3][..], &[4], &[2, 0], &[1, 1]] {
            assert!(
                extended_course::join(&course, &with(bad)).is_err(),
                "{bad:?}"
            );
        }
        // Cut short anywhere inside the section, and bytes that do not fill it.
        for len in 8..file.len() {
            assert!(
                extended_course::split(&file[..len]).is_err(),
                "cut at {len}"
            );
        }
        let at = file.windows(4).position(|w| w == b"FPIC").unwrap();
        let mut bad = file.clone();
        bad[at + 8..at + 12].copy_from_slice(&3u32.to_le_bytes());
        assert!(extended_course::split(&bad).is_err());
        // A face number in the file that is no drawn face.
        let mut bad = file.clone();
        bad[at + 12..at + 16].copy_from_slice(&200u32.to_le_bytes());
        assert!(extended_course::split(&bad).is_err());
        // The section twice.
        let mut twice = file.clone();
        let section = file[at..].to_vec();
        twice.extend_from_slice(&section);
        twice[4] += 1;
        assert!(extended_course::split(&twice).is_err());
    }
}
