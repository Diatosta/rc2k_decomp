//! Objects set down on the roads' land. A stage's objects beyond a joined end stay where the
//! road's ground does not reach them (a tree, a stand of spectators beside the line), but the
//! land they stood on is taken away with the rest of the stage's ground there, and the road's
//! land lies at a height of its own: they would hang in the air over it, or stand sunk in it.
//! Each is noted before the cut with its height over the stage's land (`standing`), and once
//! the roads are laid it is moved straight up or down to stand as high over the land that lies
//! there now (`set_down`).

use super::course::{CourseImage, Origin, UNIT, dword, is_geometry, is_object};
use super::cut::CUT_WIDTH;
use super::land::Land;
use super::maths;
use super::profile::RoutePoint;

/// An object that stands over land further off than this (metres up or down) stands on none
/// (a banner over the road, a bird): it is left where it is.
const ON_LAND: f64 = 3.0;
/// An object moves when the land lies at least this far (metres) from where its own lay.
const LEAST: f64 = 0.05;
/// The most an object is moved, in metres: land further off is another level of land.
const MOST: f64 = 12.0;
/// The side of a square of the plan the land near the objects is gathered by, in metres.
const SQUARE: f64 = 32.0;

/// An object of a stage's beyond a joined end: its stage's number, its face's number in the
/// stage's file, and its height over the stage's land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub stage: u32,
    pub face: u32,
    pub over: f64,
}

fn metres(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn square(x: f64, z: f64) -> (i64, i64) {
    ((x / SQUARE).floor() as i64, (z / SQUARE).floor() as i64)
}

/// The level faces of `image` (those `wanted`) within a square of one of `places`, as land.
fn land_near(image: &CourseImage, places: &[[f64; 3]], wanted: impl Fn(usize) -> bool) -> Land {
    let mut near = std::collections::HashSet::new();
    for p in places {
        let (x, z) = square(p[0], p[2]);
        for dx in -1..=1 {
            for dz in -1..=1 {
                near.insert((x + dx, z + dz));
            }
        }
    }
    let mut land = Land::default();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_geometry(face) || !wanted(n) {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if corners.iter().any(|&c| {
            let p = metres(c);
            near.contains(&square(p[0], p[2]))
        }) {
            land.add_face(&corners);
        }
    }
    land
}

/// The stage's objects beyond its joined end `from` (looking away from `inward`), up to `to`
/// metres on and `CUT_WIDTH` to each side (where its ground is taken away), that stand on its
/// land: read before the cut.
pub fn standing(
    image: &CourseImage,
    from: &RoutePoint,
    inward: &RoutePoint,
    to: f64,
) -> Vec<Stood> {
    let (dx, dz) = (from.place.0 - inward.place.0, from.place.1 - inward.place.1);
    let length = maths::hypot(dx, dz).max(1e-9);
    let (ox, oz) = (dx / length, dz / length);
    let objects: Vec<(usize, [f64; 3])> = (0..image.faces.len())
        .filter(|&n| is_object(&image.faces[n]))
        .map(|n| (n, metres(image.marker_place(n))))
        .filter(|(_, p)| {
            let (rx, rz) = (p[0] - from.place.0, p[2] - from.place.1);
            let (ahead, side) = (rx * ox + rz * oz, -rx * oz + rz * ox);
            ahead > 0.0 && ahead < to && side.abs() < CUT_WIDTH
        })
        .collect();
    if objects.is_empty() {
        return Vec::new();
    }
    let places: Vec<[f64; 3]> = objects.iter().map(|(_, p)| *p).collect();
    let land = land_near(image, &places, |_| true);
    objects
        .into_iter()
        .filter_map(|(n, p)| {
            let Origin { stage, face, .. } = image.origin.get(n).copied().flatten()?;
            let over = p[1] - land.nearest(p[0], p[2], p[1])?;
            (over.abs() <= ON_LAND).then_some(Stood { stage, face, over })
        })
        .collect()
}

/// Moves each object of `stood` that the course still has straight up or down to stand as high
/// over the land now at its place as it stood over its stage's: the land nearest the height its
/// own lay at, where that is between `LEAST` and `MOST` metres from it. Returns how many moved.
pub fn set_down(image: &mut CourseImage, stood: &[Stood]) -> usize {
    if stood.is_empty() {
        return 0;
    }
    let over: std::collections::HashMap<(u32, u32), f64> =
        stood.iter().map(|s| ((s.stage, s.face), s.over)).collect();
    let objects: Vec<(usize, f64)> = (0..image.faces.len())
        .filter(|&n| is_object(&image.faces[n]))
        .filter_map(|n| {
            let Origin { stage, face, .. } = image.origin.get(n).copied().flatten()?;
            Some((n, *over.get(&(stage, face))?))
        })
        .collect();
    let places: Vec<[f64; 3]> = (objects.iter())
        .map(|&(n, _)| metres(image.marker_place(n)))
        .collect();
    let land = land_near(image, &places, |_| true);
    let mut moved = 0;
    for (&(n, over), p) in objects.iter().zip(&places) {
        let was = p[1] - over;
        let Some(now) = land.nearest(p[0], p[2], was) else {
            continue;
        };
        if (LEAST..=MOST).contains(&(now - was).abs()) {
            let point = dword(&image.faces[n], 4) as usize;
            image.points[point][1] = ((now + over) * f64::from(UNIT)).round() as i32;
            moved += 1;
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, FIRST_OBJECT, HEADER, MARKER, set_dword};

    fn units(p: [f64; 3]) -> [i32; 3] {
        p.map(|v| (v * f64::from(UNIT)).round() as i32)
    }

    /// Level land over x and z from 0 to 16 at `height`, as a face of `stage`'s (none: made).
    fn land(image: &mut CourseImage, height: f64, stage: Option<u32>) {
        let mut face = [0u8; FACE];
        for (k, c) in [[0.0, 0.0], [16.0, 0.0], [0.0, 16.0], [16.0, 16.0]]
            .iter()
            .enumerate()
        {
            image.points.push(units([c[0], height, c[1]]));
            set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        image.faces.push(face);
        image.origin.push(stage.map(|stage| Origin {
            stage,
            face: image.faces.len() as u32 - 1,
            kind: 0,
        }));
    }

    fn object(image: &mut CourseImage, at: [f64; 3], face_number: u32) {
        let mut marker = [0u8; FACE];
        marker[0] = MARKER;
        marker[1] = FIRST_OBJECT;
        image.points.push(units(at));
        set_dword(&mut marker, 4, (image.points.len() - 1) as u32);
        image.faces.push(marker);
        image.origin.push(Some(Origin {
            stage: 7,
            face: face_number,
            kind: FIRST_OBJECT,
        }));
    }

    fn empty() -> CourseImage {
        CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        }
    }

    fn line() -> (RoutePoint, RoutePoint) {
        let point = |x: f64| RoutePoint {
            place: (x, 8.0),
            height: 10.0,
            tangent: (1.0, 0.0),
        };
        // The stage lies towards -x: beyond the end is +x.
        (point(0.0), point(-8.0))
    }

    #[test]
    fn an_object_beyond_the_end_is_noted_with_its_height_over_the_land() {
        let mut image = empty();
        land(&mut image, 10.0, Some(7));
        object(&mut image, [4.0, 10.5, 8.0], 40);
        // One over no land, and one high over it, are not noted.
        object(&mut image, [40.0, 10.0, 8.0], 41);
        object(&mut image, [8.0, 20.0, 8.0], 42);
        let (from, inward) = line();
        let stood = standing(&image, &from, &inward, 100.0);
        assert_eq!(stood.len(), 1);
        assert_eq!((stood[0].stage, stood[0].face), (7, 40));
        assert!((stood[0].over - 0.5).abs() < 1e-3);
    }

    #[test]
    fn an_object_is_set_down_on_the_land_that_lies_there_now() {
        // The road's land 4 m lower than the stage's was; the object stood 0.5 m over it.
        let mut image = empty();
        land(&mut image, 6.0, None);
        object(&mut image, [4.0, 10.5, 8.0], 40);
        object(&mut image, [8.0, 10.5, 8.0], 41);
        let stood = [Stood {
            stage: 7,
            face: 40,
            over: 0.5,
        }];
        assert_eq!(set_down(&mut image, &stood), 1);
        assert!((metres(image.marker_place(1))[1] - 6.5).abs() < 1e-3);
        // One not noted stays.
        assert!((metres(image.marker_place(2))[1] - 10.5).abs() < 1e-3);
    }

    #[test]
    fn an_object_whose_land_is_still_there_stays() {
        let mut image = empty();
        land(&mut image, 10.0, Some(7));
        object(&mut image, [4.0, 10.5, 8.0], 40);
        let stood = [Stood {
            stage: 7,
            face: 40,
            over: 0.5,
        }];
        assert_eq!(set_down(&mut image, &stood), 0);
    }
}
