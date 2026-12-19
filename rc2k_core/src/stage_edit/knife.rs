//! The knife in a stage: faces cut in two along the plane of a line drawn over the view
//! (`rc2k_program::knife` works out the pieces: the simplest where the face's look stays, else, or
//! with its exact look asked for, each of its triangles cut on its own), laid again as faces added
//! to the stage. The faces
//! cut and those beside them that share an edge the cut crosses are taken away; their pieces copy
//! their records, with each new corner's light and opacity mixed along its edge and, where the
//! face's picture is laid by its corners, picture corners of their own that show the piece's part
//! of it.

use super::EditError;
use super::face_pictures::CORNER_BYTES;
use super::image::{CourseImage, Point, dword, is_drawn, set_dword};
use super::look::AddedFace;
use rc2k_program::knife::{self, Laying, Plane};
use std::collections::HashSet;

/// What a cut makes of a stage.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// The faces taken away: those cut and those beside them laid again.
    pub away: Vec<u32>,
    /// The new corners' places, to be added after the course's points.
    pub points: Vec<Point>,
    /// The faces added, their new corners numbered after the course's points; the pieces of the
    /// faces cut first.
    pub faces: Vec<AddedFace>,
    /// How many of `faces` are pieces of the faces cut (the rest are the faces beside them).
    pub pieces: usize,
}

/// The faces `faces` of `image` cut along `plane` (course units). `taken_away` says which faces are
/// out of the course (neither cut nor laid again); `pictures` gives how a face's own picture and the
/// one over it are laid (`knife::Laying`), or why it cannot be cut. `exact_look`: each face cut as
/// its two triangles (its look kept exactly), else into the simplest pieces where
/// `knife::evenly_laid` says its look stays. Refused: a line that crosses none of the faces, a face
/// the knife cannot cut, or what `pictures` refuses.
pub fn cut(
    image: &CourseImage,
    faces: &[u32],
    plane: Plane,
    exact_look: bool,
    taken_away: &dyn Fn(u32) -> bool,
    pictures: &dyn Fn(u32) -> Result<(Laying, Laying), String>,
) -> Result<Cut, EditError> {
    let shape = |n: u32| -> Option<knife::Face> {
        let face = image.faces.get(n as usize).filter(|f| is_drawn(f))?;
        Some(knife::Face {
            number: n,
            corners: image.corners(face),
            simplest: false,
        })
    };
    // A face whose pictures cannot be told is cut as its triangles (refused below if it is cut).
    let simplest = |face: &knife::Face| {
        !exact_look
            && pictures(face.number)
                .is_ok_and(|(first, over)| knife::evenly_laid(&face.corners, &[first, over]))
    };
    let wanted: Vec<knife::Face> = faces
        .iter()
        .filter(|&&n| !taken_away(n))
        .filter_map(|&n| shape(n))
        .map(|face| knife::Face {
            simplest: simplest(&face),
            ..face
        })
        .collect();
    // The faces with a corner where a face to cut has one: those that may share an edge it crosses.
    let reach = knife::SAME_PLACE.max(1);
    let key = |p: Point| p.map(|v| i64::from(v).div_euclid(reach));
    let mut places: HashSet<[i64; 3]> = HashSet::new();
    for face in &wanted {
        for &p in &face.corners {
            let c = key(p);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        places.insert([c[0] + dx, c[1] + dy, c[2] + dz]);
                    }
                }
            }
        }
    }
    let beside: Vec<knife::Face> = (0..image.faces.len() as u32)
        .filter(|&n| !taken_away(n))
        .filter_map(shape)
        .filter(|f| f.corners.iter().any(|&p| places.contains(&key(p))))
        .collect();
    let plan = knife::plan(&wanted, &beside, plane).map_err(EditError::new)?;
    if !plan.faces.iter().any(|f| f.cut) {
        return Err(EditError::new(
            "not cut: the line crosses none of the faces",
        ));
    }
    let first_point = image.points.len() as u32;
    let mut out = Cut {
        away: Vec::new(),
        points: plan.points.clone(),
        faces: Vec::new(),
        pieces: 0,
    };
    // The pieces of the faces cut first, then those of the faces beside.
    for cut_first in [true, false] {
        for laid in plan.faces.iter().filter(|f| f.cut == cut_first) {
            let n = laid.face;
            let old = image.faces[n as usize];
            let (first, over) =
                pictures(n).map_err(|why| EditError::new(format!("face {n}: {why}")))?;
            out.away.push(n);
            for piece in &laid.pieces {
                let count = piece.corners.len();
                let corner = |k: usize| &piece.corners[k.min(count - 1)];
                let mut record = old;
                for k in 0..4 {
                    let point = match *corner(k) {
                        knife::PieceCorner::Own(c) => dword(&old, 4 + 4 * c),
                        knife::PieceCorner::Edge { point, .. } => first_point + point as u32,
                    };
                    set_dword(&mut record, 4 + 4 * k, point);
                    for at in CORNER_BYTES {
                        let values = [old[at], old[at + 1], old[at + 2], old[at + 3]];
                        record[at + k] = knife::mixed(values, corner(k));
                    }
                }
                let places: Vec<Point> = piece
                    .corners
                    .iter()
                    .map(|c| match *c {
                        knife::PieceCorner::Own(k) => image.points[dword(&old, 4 + 4 * k) as usize],
                        knife::PieceCorner::Edge { point, .. } => plan.points[point],
                    })
                    .collect();
                let (picture, over_picture) =
                    knife::piece_pictures(&first, &over, &piece.corners, &places);
                out.faces.push(AddedFace {
                    picture,
                    over_picture,
                    ..AddedFace::of(&record)
                });
                if cut_first {
                    out.pieces += 1;
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;
    use crate::race::extended_course::PAGE;

    /// The plane across x at `x` units.
    fn across_x(x: f64) -> Plane {
        Plane {
            at: [x, 0.0, 0.0],
            across: [1.0, 0.0, 0.0],
        }
    }

    #[test]
    fn a_quad_cut_across_is_two_quads_that_keep_its_picture_and_its_neighbours_watertight() {
        let image = straight(3, 0, 0);
        let face = 1u32;
        let whole = [[0, 0], [PAGE, 0], [0, PAGE], [PAGE, PAGE]];
        // Across z, a unit off the row's middle: the edges from corner 0 to 2 and 1 to 3 crossed
        // five eighths of the way.
        let plane = Plane {
            at: [0.0, 0.0, f64::from(super::super::image::UNIT)],
            across: [0.0, 0.0, 1.0],
        };
        let made = cut(&image, &[face], plane, false, &|_| false, &|_| {
            Ok((Laying::Corners(whole), Laying::None))
        })
        .unwrap();
        assert_eq!(made.pieces, 2);
        assert_eq!(made.points.len(), 2);
        let first = image.points.len() as u32;
        let new = [first, first + 1];
        for piece in &made.faces[..made.pieces] {
            assert_eq!(piece.corners(), 4);
            // Each new corner shows the picture five eighths of the page down its edge.
            for k in 0..4 {
                if new.contains(&piece.points[k]) {
                    assert_eq!(piece.picture.unwrap()[k][1], PAGE / 8 * 5);
                }
            }
        }
        // The faces beside along the row, sharing the edges crossed, are laid again with the new
        // corner on their edge: no crack.
        let mut away = made.away.clone();
        away.sort_unstable();
        assert_eq!(away, vec![0, 1, 2]);
        let beside = &made.faces[made.pieces..];
        assert_eq!(beside.len(), 4);
        for &p in &new {
            assert_eq!(
                beside.iter().filter(|f| f.points.contains(&p)).count(),
                2,
                "each new corner is on both pieces of the face beside it"
            );
        }
        // Asked for its exact look, the face is cut as its triangles: four pieces.
        let exact = cut(&image, &[face], plane, true, &|_| false, &|_| {
            Ok((Laying::Corners(whole), Laying::None))
        })
        .unwrap();
        assert_eq!(exact.pieces, 4);
        // A picture laid unevenly (corner 3's half a page off) keeps the exact pieces.
        let skewed = [[0, 0], [PAGE, 0], [0, PAGE], [PAGE / 2, PAGE]];
        let uneven = cut(&image, &[face], plane, false, &|_| false, &|_| {
            Ok((Laying::Corners(skewed), Laying::None))
        })
        .unwrap();
        assert_eq!(uneven.pieces, 4);
    }

    #[test]
    fn a_face_is_cut_into_pieces_that_mix_its_light_and_show_their_part_of_its_picture() {
        let mut image = straight(3, 0, 0);
        let face = 1usize;
        // Lights 0 at corner 0 and 200 at corner 1.
        image.faces[face][0x14] = 0;
        image.faces[face][0x15] = 200;
        let corners = image.corners(&image.faces[face]);
        let (x0, x1) = (f64::from(corners[0][0]), f64::from(corners[1][0]));
        let quarter = x0 + (x1 - x0) / 4.0;
        let whole = [[0, 0], [PAGE, 0], [0, PAGE], [PAGE, PAGE]];
        let made = cut(
            &image,
            &[face as u32],
            across_x(quarter),
            true,
            &|_| false,
            &|_| Ok((Laying::Corners(whole), Laying::None)),
        )
        .unwrap();
        assert_eq!(made.away, vec![face as u32]);
        // Each of the face's two triangles in two: four pieces, three new corners (the two edges
        // crossed and the diagonal).
        assert_eq!(made.pieces, 4);
        assert_eq!(made.points.len(), 3);
        // The pieces with the new corner on the edge from corner 0 to 1 have the light a quarter of
        // the way there and the picture a quarter of the page along.
        let first = image.points.len() as u32;
        let on_edge: Vec<&AddedFace> = made.faces[..made.pieces]
            .iter()
            .filter(|f| f.points.contains(&first))
            .collect();
        assert!(!on_edge.is_empty());
        for piece in on_edge {
            let k = (0..4).find(|&k| piece.points[k] == first).unwrap();
            assert_eq!(piece.lights[k], 50);
            assert_eq!(piece.picture.unwrap()[k], [PAGE / 4, 0]);
        }
        // Taken away, the face is not cut; a line beside every face cuts nothing.
        assert!(
            cut(
                &image,
                &[face as u32],
                across_x(quarter),
                true,
                &|_| true,
                &|_| Ok((Laying::None, Laying::None))
            )
            .is_err()
        );
        assert!(
            cut(
                &image,
                &[face as u32],
                across_x(-1.0e9),
                true,
                &|_| false,
                &|_| Ok((Laying::None, Laying::None))
            )
            .is_err()
        );
        // A face whose picture cannot be shown in parts refuses the cut with its reason.
        let refused = cut(
            &image,
            &[face as u32],
            across_x(quarter),
            false,
            &|_| false,
            &|_| Err("its picture is odd".to_owned()),
        );
        assert!(refused.unwrap_err().0.contains("its picture is odd"));
    }
}
