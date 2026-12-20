//! The most faces one view of the race can hold at once on a course, worked out ahead of the race:
//! a view gathers the faces of the course's cells (`race::frame::grid_cell`) in a square round the
//! cell it is in, and its lists hold at most `faces::MOST_VIEW_ENTRIES` of them. A course with more
//! faces in one view's square than that ends the race where a view sees them, so the stage editor
//! tells the most and refuses a course past it.
//!
//! The count is conservative: every face a view of the square may gather is counted (the race
//! leaves out the cells behind the view and past its draw distance, and hidden faces), at every
//! reach the stage's draw distance levels give or a smaller one (the settings may hold the reach
//! lower: the squares of all reaches up to the most together), for a view anywhere within a cell
//! of a place along the roads (the camera behind the car, a road between its points).

use super::image::{FACE, HEADER, RECORD, UNIT, dword};
use super::lines::{Line, LinePoint, Spec};
use crate::Invalid;
use crate::race::faces::{Gathered, MOST_VIEW_ENTRIES, gathered};
use crate::race::frame::{GRID_SIDE, record_cell};
use crate::race::view::grid_reach;
use std::collections::HashMap;

/// The course's cells: 11-bit numbers on each axis, a cell 2^21 course units (32 m) across.
const CELL_SHIFT: u32 = 21;
const CELL_MASK: u32 = 0x7FF;
/// How far apart the places along a road are taken, in millimetres: well under a cell.
pub const PLACE_STEP: i32 = 8_000;
/// The cells round a place's own cell a view at the place may be in.
const MARGIN_CELLS: u32 = 1;
/// The most cells a square of the view's grid reaches past its view's cell on the far side (the
/// grid is `GRID_SIDE` cells across and starts the reach before the view's cell).
const MOST_AHEAD: u32 = GRID_SIDE / 2 - 1;
/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// A place along a road a view is looked at from.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The road line's name.
    pub road: String,
    /// How far along the road line, in metres.
    pub along: f64,
    /// The place, in millimetres.
    pub x: i32,
    pub z: i32,
}

/// The most faces in one view, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct MostInView {
    pub faces: u32,
    pub at: Place,
}

impl MostInView {
    /// Whether the race's view lists hold them.
    pub fn fits(&self) -> bool {
        self.faces <= MOST_VIEW_ENTRIES
    }

    /// The report's words: "most faces in one view: N of 65,536, at <road>, <d> m along it".
    pub fn told(&self) -> String {
        format!(
            "most faces in one view: {} of {MOST_VIEW_ENTRIES}, at {}, {:.0} m along it",
            self.faces, self.at.road, self.at.along
        )
    }
}

/// The cell a place in millimetres is in.
fn cell_of(x: i32, z: i32) -> (u32, u32) {
    let raw = |mm: i32| (i64::from(mm) * i64::from(UNIT) / 1000) as i32;
    let cell = |v: i32| ((v >> CELL_SHIFT) as u32) & CELL_MASK;
    (cell(raw(x)), cell(raw(z)))
}

/// The road lines of `lines`, each its name and its points.
pub fn roads_of(lines: &[Line]) -> Vec<(String, &[LinePoint])> {
    lines
        .iter()
        .filter(|l| matches!(l.spec, Spec::Road(_)))
        .map(|l| (l.label(), l.points.as_slice()))
        .collect()
}

/// Places every `PLACE_STEP` along each road (its name and points; straight from point to point),
/// the first met in each cell (a cell's places see the same square).
pub fn places_along<'a>(roads: impl IntoIterator<Item = (String, &'a [LinePoint])>) -> Vec<Place> {
    let mut seen = std::collections::HashSet::new();
    let mut places = Vec::new();
    for (road, points) in roads {
        let mut along = 0.0;
        let mut take = |x: f64, z: f64, along: f64| {
            let (x, z) = (x.round() as i32, z.round() as i32);
            if seen.insert(cell_of(x, z)) {
                places.push(Place {
                    road: road.clone(),
                    along: along / MM,
                    x,
                    z,
                });
            }
        };
        for pair in points.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let (dx, dz) = (f64::from(b.x - a.x), f64::from(b.z - a.z));
            let long = (dx * dx + dz * dz).sqrt();
            let steps = (long / f64::from(PLACE_STEP)).ceil().max(1.0) as usize;
            for k in 0..steps {
                let t = k as f64 / steps as f64;
                take(
                    f64::from(a.x) + dx * t,
                    f64::from(a.z) + dz * t,
                    along + long * t,
                );
            }
            along += long;
        }
        if let Some(last) = points.last() {
            take(f64::from(last.x), f64::from(last.z), along);
        }
    }
    places
}

/// A count for each cell.
type ByCell = HashMap<(u32, u32), u32>;

/// The faces a view gathers in each cell of the course (`course` in the game's own layout: the
/// course section of an extended file), and those of the last record, which every view gathers.
fn gathered_by_cell(course: &[u8]) -> Result<(ByCell, u32), Invalid> {
    if course.len() < HEADER {
        return Err(Invalid("a course shorter than its header"));
    }
    let (records, faces) = (dword(course, 4) as usize, dword(course, 8) as usize);
    let faces_at = records
        .checked_mul(RECORD)
        .and_then(|r| r.checked_add(HEADER))
        .ok_or(Invalid("a course's records past its room"))?;
    let faces_end = faces
        .checked_mul(FACE)
        .and_then(|f| f.checked_add(faces_at))
        .filter(|&end| end <= course.len())
        .ok_or(Invalid("a course shorter than its faces"))?;
    let kinds = &course[faces_at..faces_end];
    let count = |first: u32, last: u32| -> u32 {
        if first == u32::MAX || first > last || last as usize >= faces {
            return 0;
        }
        (first..=last)
            .filter(|&n| gathered(kinds[n as usize * FACE]) != Gathered::No)
            .count() as u32
    };
    let mut cells = ByCell::new();
    let mut last = 0;
    for n in 0..records {
        let at = HEADER + n * RECORD;
        let here = count(dword(course, at + 8), dword(course, at + 12));
        if n + 1 == records {
            last = here;
        }
        if let Some(cell) = record_cell(dword(course, at)) {
            *cells.entry(cell).or_default() += here;
        }
    }
    Ok((cells, last))
}

/// The reach of the view's grid: the most of the stage's draw distance levels' (`reach_by_level`
/// as its settings hold them).
pub fn most_reach(reach_by_level: &[u32]) -> u32 {
    reach_by_level
        .iter()
        .map(|&r| grid_reach(r))
        .max()
        .unwrap_or(1)
}

/// The most faces a view at any of `places` gathers on `course` (the game's own layout) with the
/// grid reaching up to `reach` cells: `None` with no places.
pub fn most_in_view(
    course: &[u8],
    reach: u32,
    places: &[Place],
) -> Result<Option<MostInView>, Invalid> {
    let (cells, last) = gathered_by_cell(course)?;
    // A view's square, for every reach up to `reach`, runs from `reach` cells before its cell to at
    // most `MOST_AHEAD` past it; the view anywhere within `MARGIN_CELLS` of the place's cell.
    let before = reach.min(CELL_MASK).saturating_add(MARGIN_CELLS);
    let after = reach.min(MOST_AHEAD).saturating_add(MARGIN_CELLS);
    let across = (before + after + 1).min(CELL_MASK + 1);
    let mut most: Option<MostInView> = None;
    for place in places {
        let (x, z) = cell_of(place.x, place.z);
        let (x0, z0) = (x.wrapping_sub(before), z.wrapping_sub(before));
        let mut faces = last;
        for dz in 0..across {
            for dx in 0..across {
                let cell = (
                    x0.wrapping_add(dx) & CELL_MASK,
                    z0.wrapping_add(dz) & CELL_MASK,
                );
                faces += cells.get(&cell).copied().unwrap_or(0);
            }
        }
        if most.as_ref().is_none_or(|m| faces > m.faces) {
            most = Some(MostInView {
                faces,
                at: place.clone(),
            });
        }
    }
    Ok(most)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::image::CourseImage;

    /// A course of `per_cell` drawn faces in each of the cells along x from 0 to `cells` (z 0).
    fn row_of_cells(cells: i32, per_cell: usize) -> Vec<u8> {
        let mut image = CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            pictures: Default::default(),
        };
        let cell = 32 * UNIT;
        for c in 0..cells {
            for _ in 0..per_cell {
                let p = image.points.len() as u32;
                for (dx, dz) in [(1, 1), (2, 1), (1, 2), (2, 2)] {
                    image.points.push([c * cell + dx * UNIT, 0, dz * UNIT]);
                }
                let mut face = [0u8; FACE];
                face[0] = 4;
                for k in 0..4u32 {
                    face[4 + 4 * k as usize..8 + 4 * k as usize]
                        .copy_from_slice(&(p + k).to_le_bytes());
                }
                image.faces.push(face);
            }
        }
        image.pack()
    }

    /// Places along a road through `points` (millimetres).
    fn along(points: &[(i32, i32)]) -> Vec<Place> {
        let points: Vec<LinePoint> = points.iter().map(|&(x, z)| LinePoint::new(x, z)).collect();
        places_along([("Road line 1".to_owned(), points.as_slice())])
    }

    #[test]
    fn a_view_counts_the_cells_of_its_square_and_no_further() {
        // 40 cells of 10 faces each, the road along them; a reach of 2 takes 2 cells before the
        // view's and 2 after, and one more each way for the view's margin: 7 cells, 70 faces.
        let course = row_of_cells(40, 10);
        let places = along(&[(0, 16_000), (40 * 32_000, 16_000)]);
        let most = most_in_view(&course, 2, &places).unwrap().unwrap();
        assert_eq!(most.faces, 70);
        assert!(most.fits());
        // At the road's start the square reaches back past the course: fewer.
        let first = most_in_view(&course, 2, &places[..1]).unwrap().unwrap();
        assert_eq!(first.faces, 40);
        // A reach past half the grid looks at most `MOST_AHEAD` cells ahead: from the road's start,
        // 15 cells and the margin's one: 170 faces.
        let wide = most_in_view(&course, 30, &places[..1]).unwrap().unwrap();
        assert_eq!(wide.faces, 170);
        let wider = most_in_view(&course, 30, &places).unwrap().unwrap();
        assert_eq!(wider.faces, 400);
    }

    #[test]
    fn places_are_taken_along_each_road_once_a_cell() {
        let places = along(&[(0, 0), (100_000, 0), (100_000, 50_000)]);
        // 0 .. 100 m along x: cells 0 .. 3; on to 50 m along z: one more.
        let cells: std::collections::HashSet<_> =
            places.iter().map(|p| cell_of(p.x, p.z)).collect();
        assert_eq!(cells.len(), places.len());
        assert_eq!(places.len(), 5);
        assert_eq!(places[0].along, 0.0);
        assert!(places.iter().all(|p| p.road == "Road line 1"));
        // The last cell is met by the first place past z 32 m: 132 m along the road, to a step.
        let last = places.last().unwrap();
        assert!(last.along >= 132.0 && last.along < 140.0, "{}", last.along);
    }

    #[test]
    fn the_reach_is_the_most_of_the_levels_and_at_least_one() {
        assert_eq!(most_reach(&[4, 6, 8, 5, 0]), 8);
        assert_eq!(most_reach(&[0; 5]), 1);
    }

    #[test]
    fn past_the_room_does_not_fit_and_is_told_with_its_place() {
        let most = MostInView {
            faces: MOST_VIEW_ENTRIES + 1,
            at: Place {
                road: "Road line 2".into(),
                along: 412.4,
                x: 0,
                z: 0,
            },
        };
        assert!(!most.fits());
        assert_eq!(
            most.told(),
            "most faces in one view: 65537 of 65536, at Road line 2, 412 m along it"
        );
    }
}
