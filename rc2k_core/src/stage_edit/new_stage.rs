//! A stage made from nothing: flat ground with a straight road, a route along it (start line,
//! splits and finish, both ways) and a few replay cameras. The textures are the look of a game
//! stage's road and ground (`looks_of`), since a texture number only means something through the
//! stage's `localdat`, which a new stage takes from its base stage.
//!
//! The ground is tiles of `TILE` units, small enough that a face is never wider than the cell
//! the game looks for ground in; the road is the middle strip, running along x from the start.

use super::check::{CHECK, FIRST, NEXT, TIMED};
use super::image::{
    CAMERA_FIRST, CAMERA_SECOND, CHAIN, CHAIN_BACK, CourseImage, FACE, FaceBytes, HEADER, MARKER,
    Point, UNIT, dword, is_drawn,
};
use super::look::{AddedFace, Look, WALL_A, WALL_B};

/// The side of a ground tile and the road's width, in units.
pub const TILE: i32 = 8;
/// How many tiles of ground lie on each side of the road.
pub const VERGE_TILES: i32 = 6;
/// The ground's and the route's height, in units.
pub const HEIGHT: i32 = 10;
/// The checkpoints before the start line, which the car starts among (the game's stages have
/// seven).
pub const RUN_UP: usize = 7;
/// The checkpoints after the finish line.
pub const RUN_OUT: usize = 7;
/// The most timed places a stage has (the start, the splits and the finish).
pub const MOST_TIMED: usize = 16;
/// The fewest checkpoints between the start line and the finish line.
pub const LEAST_SPAN: usize = 8;
/// The most checkpoints between the start line and the finish line: the route of the game's
/// stages is far longer, but the checkpoint lists of the game hold about five thousand.
pub const MOST_SPAN: usize = 4000;
/// Checkpoints between two timed places, about: how many splits a stage of a length has.
const SPLIT_EVERY: usize = 30;
/// Checkpoints between two replay cameras.
pub(super) const CAMERA_EVERY: usize = 24;
/// How far the replay cameras stand from the road's middle and above it, in units.
pub(super) const CAMERA_SIDE: i32 = 14;
pub(super) const CAMERA_HEIGHT: i32 = 3;
/// The route marker's two figures for the computer drivers about the bend (8 is none), and the
/// two bytes the game's own markers all have.
pub(super) const STRAIGHT: u8 = 8;
pub(super) const MARK_18: u8 = 16;
pub(super) const MARK_24: u8 = 1;
/// The ground face a marker names.
pub(super) const NAMED: usize = 0x3C;
/// The route marker's figures (offsets).
pub(super) const BEND: usize = 0x0A;

/// What a flat stage is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatSpec {
    /// The look of the road's faces and of the ground's.
    pub road: Look,
    pub ground: Look,
    /// The checkpoints between the start line and the finish line (about eight units each).
    pub span: usize,
}

/// The faces a route runs on, in order (each once), with the way the road runs there (a place in x
/// and z: from the face's middle to the next face's, the last face's from the one before).
fn route_faces(image: &CourseImage) -> Vec<(usize, [f64; 2])> {
    let route = super::check::route(image, CHAIN);
    let mut faces: Vec<usize> = Vec::new();
    for &marker in &route {
        let named = dword(&image.faces[marker as usize], NAMED) as usize;
        if image.faces.get(named).is_some_and(is_drawn) && faces.last() != Some(&named) {
            faces.push(named);
        }
    }
    let middle = |n: usize| -> [f64; 2] {
        let corners = image.corners(&image.faces[n]);
        let count = corners.len().max(1) as f64;
        corners.iter().fold([0.0; 2], |sum, c| {
            [
                sum[0] + f64::from(c[0]) / count,
                sum[1] + f64::from(c[2]) / count,
            ]
        })
    };
    (0..faces.len())
        .map(|k| {
            let (from, to) = if k + 1 < faces.len() {
                (faces[k], faces[k + 1])
            } else if k > 0 {
                (faces[k - 1], faces[k])
            } else {
                (faces[k], faces[k])
            };
            let (a, b) = (middle(from), middle(to));
            (faces[k], [b[0] - a[0], b[1] - a[1]])
        })
        .collect()
}

/// The look of face `n` for a road line, which lays its faces with the picture along the road:
/// the face's own look without the wall bits, its order turned to run the picture along the road
/// where the road runs along `tangent` (a triangle's, or a face with no tangent, as it is).
fn road_look(image: &CourseImage, face: &FaceBytes, tangent: Option<[f64; 2]>) -> Look {
    let look = plain(Look::of(face));
    let corners = image.corners(face);
    let (Some(tangent), Ok(corners)) = (tangent, <[Point; 4]>::try_from(corners)) else {
        return look;
    };
    match super::look_along::order_along(corners, look.kind, tangent) {
        Some(order) => Look {
            kind: (look.kind & !7) | order,
            ..look
        },
        None => look,
    }
}

/// `look` as ground or verge is laid: with no picture over its own. A game stage's ground faces
/// mostly carry one (dirt streaks, patches meant for a spot), which laid on every tile of a new
/// ground shows as regular stripes; the road's look is kept as it is.
fn open_ground(look: Look, road: bool) -> Look {
    if road { look } else { look.without_second() }
}

/// The looks of a stage's road and ground, found by what the stage has: the road's is the look of
/// the faces its route runs on (the order of their corners turned to the road line's, so that the
/// picture runs along the road), the ground's the commonest look among the other faces a car drives
/// on that do not touch the route's faces (ground only: not a wall, not an upright face such as a
/// fence's planks, which are not driven on). The faces beside the road carry the pictures that
/// make its edge, which laid on all the ground would show as a stripe on every tile; a stage whose
/// every ground face touches the road has its commonest ground face's look. `None` for a stage
/// with no route or no other ground.
pub fn looks_of(image: &CourseImage) -> Option<(Look, Look)> {
    let on_route: std::collections::HashMap<usize, [f64; 2]> =
        route_faces(image).into_iter().collect();
    let road_points: std::collections::HashSet<u32> = on_route
        .keys()
        .flat_map(|&n| super::look::corner_points(&image.faces[n]))
        .collect();
    let apart = |face: &FaceBytes| {
        !super::look::corner_points(face)
            .iter()
            .any(|p| road_points.contains(p))
    };
    let commonest = |from_route: bool, apart_only: bool| -> Option<Look> {
        let mut counts: std::collections::BTreeMap<Look, usize> = std::collections::BTreeMap::new();
        for (n, face) in image.faces.iter().enumerate() {
            if driven_ground(image, face)
                && on_route.contains_key(&n) == from_route
                && (!apart_only || apart(face))
            {
                let look = road_look(image, face, on_route.get(&n).copied());
                *counts.entry(open_ground(look, from_route)).or_default() += 1;
            }
        }
        if from_route {
            counts
                .into_iter()
                .max_by_key(|&(_, n)| n)
                .map(|(look, _)| look)
        } else {
            commonest_ground(&counts)
        }
    };
    let ground = commonest(false, true).or_else(|| commonest(false, false))?;
    Some((commonest(true, false)?, ground))
}

/// The ground look among `counts` (faces by look): the look of the commonest texture, the
/// commonest of that texture's looks. A game stage lays one grass picture on faces turned in every
/// way (the turn is part of a look), so counting looks would split the grass into many small
/// groups and let a tidy paved look that has one turn win.
fn commonest_ground(counts: &std::collections::BTreeMap<Look, usize>) -> Option<Look> {
    let mut by_texture: std::collections::BTreeMap<u16, usize> = std::collections::BTreeMap::new();
    for (look, n) in counts {
        *by_texture.entry(look.texture).or_default() += n;
    }
    let (texture, _) = by_texture.into_iter().max_by_key(|&(_, n)| n)?;
    counts
        .iter()
        .filter(|(look, _)| look.texture == texture)
        .max_by_key(|&(_, n)| n)
        .map(|(look, _)| *look)
}

/// The looks of a stage's road, of its verge (the commonest look among the driven ground faces that
/// touch a road face of the route, turned to run along the road as the road's) and of its ground,
/// found by what the stage has. The verge is the ground's when no face touches the road. `None` as
/// for `looks_of`.
pub fn looks_of_three(image: &CourseImage) -> Option<(Look, Look, Look)> {
    let (road, ground) = looks_of(image)?;
    let mut on_route = std::collections::HashSet::new();
    let mut road_points: std::collections::HashMap<u32, [f64; 2]> =
        std::collections::HashMap::new();
    for (n, tangent) in route_faces(image) {
        on_route.insert(n);
        for p in super::look::corner_points(&image.faces[n]) {
            road_points.entry(p).or_insert(tangent);
        }
    }
    let mut counts: std::collections::BTreeMap<Look, usize> = std::collections::BTreeMap::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !driven_ground(image, face) || on_route.contains(&n) {
            continue;
        }
        let touching = super::look::corner_points(face)
            .iter()
            .find_map(|p| road_points.get(p).copied());
        if touching.is_some() {
            let look = road_look(image, face, touching).without_second();
            *counts.entry(look).or_default() += 1;
        }
    }
    let verge = counts
        .into_iter()
        .max_by_key(|&(_, n)| n)
        .map_or(ground, |(look, _)| look);
    Some((road, verge, ground))
}

/// The picture a stage lays over the verge beside its road, and its fade, as the faces of the
/// verge `verge` (the look `looks_of_three` found, without its picture over) that touch the road
/// have it: the commonest picture over with the opacity at the corners on the road (`inner`) and at
/// the corners away from it (`outer`). `None` when no such face has a picture over it shown.
pub fn verge_over_of(image: &CourseImage, verge: Look) -> Option<(u16, super::road_over::Fade)> {
    let mut on_route = std::collections::HashSet::new();
    let mut road_points: std::collections::HashMap<u32, [f64; 2]> =
        std::collections::HashMap::new();
    for (n, tangent) in route_faces(image) {
        on_route.insert(n);
        for p in super::look::corner_points(&image.faces[n]) {
            road_points.entry(p).or_insert(tangent);
        }
    }
    let mut counts: std::collections::BTreeMap<(u16, u8, u8), usize> =
        std::collections::BTreeMap::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !driven_ground(image, face) || on_route.contains(&n) {
            continue;
        }
        let corners = super::look::corner_points(face);
        let Some(tangent) = corners.iter().find_map(|p| road_points.get(p).copied()) else {
            continue;
        };
        let look = road_look(image, face, Some(tangent));
        if look.second_texture == 0 || look.without_second() != verge.without_second() {
            continue;
        }
        let opacity = super::over::opacity_of(face);
        let at = |near: bool| {
            (0..4)
                .filter(|&k| road_points.contains_key(&corners[k]) == near)
                .map(|k| opacity[k])
                .max()
        };
        if let (Some(inner), Some(outer)) = (at(true), at(false)) {
            *counts
                .entry((look.second_texture, inner, outer))
                .or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|&(_, n)| n)
        .map(|((texture, inner, outer), _)| (texture, super::road_over::Fade { inner, outer }))
}

/// Whether `face` is ground a car drives on: drawn, with a texture, not a wall or a face the car
/// does not drive on, and lying about flat (a fence's planks stand upright, and so do the faces a
/// fence or pole line makes), so that the looks taken from a stage are never a wall's picture.
fn driven_ground(image: &CourseImage, face: &FaceBytes) -> bool {
    let switches = Look::of(face).switches;
    face[1] != 0
        && switches & (super::look::NOT_DRIVEN_ON | WALL_A | WALL_B) == 0
        && super::lines_snap::is_ground(image, face)
}

/// `look` without the bits that make a face a wall, which a road or a field is not.
pub(super) fn plain(look: Look) -> Look {
    look.with_switches(0, WALL_A | WALL_B)
}

/// The face number a marker or a ground face will have is its place in the image's list: ground
/// first (row by row), then the forward route, the backward route, the cameras.
struct Maker {
    image: CourseImage,
    spec: FlatSpec,
    /// Where a ground tile's four corners are, by (column, row).
    columns: usize,
    rows: usize,
    /// The x of the first column's line.
    x0: i32,
}

/// The x of the checkpoint `k` of the route, in units: the start line is `RUN_UP` checkpoints
/// from the first.
fn checkpoint_x(k: usize) -> i32 {
    (k as i32) * TILE
}

pub(super) fn marker(kind: u8, point: u32, ground: u32) -> FaceBytes {
    let mut face = [0u8; FACE];
    face[0] = MARKER;
    face[1] = kind;
    face[4..8].copy_from_slice(&point.to_le_bytes());
    face[NAMED..NAMED + 4].copy_from_slice(&ground.to_le_bytes());
    face
}

impl Maker {
    fn new(spec: FlatSpec) -> Self {
        let checkpoints = RUN_UP + spec.span + RUN_OUT + 1;
        // Ground from a verge before the first checkpoint to a verge after the last.
        let x0 = checkpoint_x(0) - VERGE_TILES * TILE;
        let x1 = checkpoint_x(checkpoints - 1) + VERGE_TILES * TILE;
        Self {
            image: CourseImage {
                pictures: Default::default(),
                header: header(),
                points: Vec::new(),
                faces: Vec::new(),
            },
            spec,
            columns: ((x1 - x0) / TILE) as usize,
            rows: (2 * VERGE_TILES + 1) as usize,
            x0,
        }
    }

    fn point(&mut self, x: i32, z: i32, up: i32) -> u32 {
        self.image
            .points
            .push([x * UNIT, (HEIGHT + up) * UNIT, z * UNIT]);
        (self.image.points.len() - 1) as u32
    }

    /// The ground: a grid of points, a tile between each four, the middle row the road.
    fn ground(&mut self) {
        let lines = self.rows + 1;
        let first_z = -(self.rows as i32) * TILE / 2;
        let mut grid = Vec::with_capacity((self.columns + 1) * lines);
        for c in 0..=self.columns {
            for r in 0..lines {
                let (x, z) = (self.x0 + c as i32 * TILE, first_z + r as i32 * TILE);
                grid.push(self.point(x, z, 0));
            }
        }
        let at = |c: usize, r: usize| grid[c * lines + r];
        let middle = self.rows / 2;
        for r in 0..self.rows {
            for c in 0..self.columns {
                let look = if r == middle {
                    self.spec.road
                } else {
                    self.spec.ground
                };
                // The game's order of a quad's corners is 0, 1, 2, 3 with the triangles 0 1 2 and
                // 3 2 1, and its ground faces up when corner 1 is on along x and corner 2 on
                // towards smaller z.
                let corners = [at(c, r + 1), at(c + 1, r + 1), at(c, r), at(c + 1, r)];
                self.image
                    .faces
                    .push(AddedFace::new(plain(look), corners, None).to_bytes());
            }
        }
    }

    /// The road tile under the x of checkpoint `k`.
    fn road_under(&self, k: usize) -> u32 {
        let column = ((checkpoint_x(k) - self.x0) / TILE) as usize;
        (self.rows / 2 * self.columns + column.min(self.columns - 1)) as u32
    }

    /// The timed places of a route of `count` checkpoints: the start line, the splits and the
    /// finish line, as checkpoint numbers in route order.
    fn timed(&self, count: usize) -> Vec<usize> {
        let start = RUN_UP;
        let finish = count - 1 - RUN_OUT;
        let splits = (self.spec.span / SPLIT_EVERY)
            .saturating_sub(1)
            .min(MOST_TIMED - 2);
        let mut places = vec![start];
        for s in 1..=splits {
            places.push(start + (finish - start) * s / (splits + 1));
        }
        places.push(finish);
        places
    }

    /// One route: `order` is the checkpoints' numbers (positions along the road) in the order the
    /// route runs them.
    fn route(&mut self, kind: u8, order: &[usize]) {
        let timed = self.timed(order.len());
        let base = self.image.faces.len();
        for (k, &position) in order.iter().enumerate() {
            let point = self.point(checkpoint_x(position), 0, 0);
            let mut face = marker(kind, point, self.road_under(position));
            face[BEND] = STRAIGHT;
            face[BEND + 1] = STRAIGHT;
            face[0x18] = MARK_18;
            face[0x24] = MARK_24;
            let next = if k + 1 < order.len() {
                base + k + 1
            } else {
                base + k
            };
            face[NEXT..NEXT + 4].copy_from_slice(&(next as u32).to_le_bytes());
            face[CHECK] = match k {
                0 => FIRST,
                _ if timed.contains(&k) => TIMED,
                _ => 0,
            };
            self.image.faces.push(face);
        }
    }

    /// Replay cameras beside the road: both sets, every `CAMERA_EVERY` checkpoints.
    fn cameras(&mut self, count: usize) {
        for position in (0..count).step_by(CAMERA_EVERY) {
            for (n, kind) in [CAMERA_FIRST, CAMERA_SECOND].into_iter().enumerate() {
                let side = if n == 0 { CAMERA_SIDE } else { -CAMERA_SIDE };
                let point = self.point(checkpoint_x(position), side, CAMERA_HEIGHT);
                let face = marker(kind, point, self.road_under(position));
                self.image.faces.push(face);
            }
        }
    }
}

/// Where the header says the editor made the course (the game reads nothing there), and what it says.
const MADE_AT: usize = 0xF0;
const MADE_TAG: &[u8; 16] = b"rc2k new stage\0\0";

/// The header of a made course: the game's files' marker word, the unset face numbers and the
/// tag that says the editor made the course.
pub(super) fn header() -> [u8; HEADER] {
    let mut h = [0u8; HEADER];
    h[..4].copy_from_slice(b"sout");
    h[0x14..0x2C].fill(0xFF);
    h[MADE_AT..MADE_AT + MADE_TAG.len()].copy_from_slice(MADE_TAG);
    h
}

/// Whether the course is one the editor made from nothing (a flat stage or a road line's): a stage
/// of the game, or a copy of one, has no such tag.
pub fn made_here(image: &CourseImage) -> bool {
    image.header[MADE_AT..MADE_AT + MADE_TAG.len()] == MADE_TAG[..]
}

/// A flat stage as `spec` says: faces, points and both routes; `pack` makes the file.
pub fn flat(spec: FlatSpec) -> Result<CourseImage, super::EditError> {
    if !(LEAST_SPAN..=MOST_SPAN).contains(&spec.span) {
        return Err(super::EditError::new(format!(
            "a road of {} checkpoints is out of the {LEAST_SPAN} to {MOST_SPAN} a stage has",
            spec.span
        )));
    }
    for (name, look) in [("road", spec.road), ("ground", spec.ground)] {
        if look.texture == 0 {
            return Err(super::EditError::new(format!(
                "the {name} has no texture: texture 0 is none"
            )));
        }
    }
    let mut maker = Maker::new(spec);
    maker.ground();
    let count = RUN_UP + spec.span + RUN_OUT + 1;
    let forward: Vec<usize> = (0..count).collect();
    let backward: Vec<usize> = (0..count).rev().collect();
    maker.route(CHAIN, &forward);
    maker.route(CHAIN_BACK, &backward);
    maker.cameras(count);
    Ok(maker.image)
}

/// A place in the made stage, for the car's start (the first checkpoint) in units.
pub fn start_place() -> Point {
    [checkpoint_x(0) * UNIT, HEIGHT * UNIT, 0]
}

/// The folder name a new stage's name gives it until the player types one: lower-case letters and
/// digits, the other characters (in runs) a hyphen, no longer than a content name may be. A name
/// with no letter or digit gives `new-stage`.
pub fn folder_name_of(name: &str) -> String {
    let mut folder = String::new();
    for c in name.trim().chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            folder.push(c);
        } else if !folder.is_empty() && !folder.ends_with('-') {
            folder.push('-');
        }
    }
    folder.truncate(crate::mods::id::MOST_NAME_LEN);
    let folder = folder.trim_end_matches('-');
    if folder.is_empty() {
        "new-stage".to_owned()
    } else {
        folder.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::super::check::{course_problem, route};
    use super::*;

    fn spec(span: usize) -> FlatSpec {
        FlatSpec {
            road: Look {
                kind: 4,
                texture: 0x44,
                ..Look::default()
            },
            ground: Look {
                kind: 4,
                texture: 0x57,
                ..Look::default()
            },
            span,
        }
    }

    #[test]
    fn a_flat_stage_is_a_course_the_game_can_run() {
        let image = flat(spec(120)).unwrap();
        let file = image.pack();
        assert_eq!(course_problem(&file), None);
        let again = CourseImage::parse(&file).unwrap();
        let count = RUN_UP + 120 + RUN_OUT + 1;
        for kind in [CHAIN, CHAIN_BACK] {
            assert_eq!(route(&again, kind).len(), count, "kind {kind:#x}");
        }
        // The cameras are of both sets.
        for kind in [CAMERA_FIRST, CAMERA_SECOND] {
            assert!(again.faces.iter().any(|f| f[0] == MARKER && f[1] == kind));
        }
    }

    #[test]
    fn a_course_of_markers_only_is_refused_as_having_no_ground() {
        let mut image = flat(spec(120)).unwrap();
        image.faces.retain(|f| !super::super::image::is_drawn(f));
        assert!(!image.faces.is_empty());
        let why = course_problem(&image.pack()).unwrap();
        assert!(why.contains("only markers"), "{why}");
    }

    #[test]
    fn the_route_has_a_start_splits_and_a_finish_both_ways() {
        let image = flat(spec(120)).unwrap();
        let again = CourseImage::parse(&image.pack()).unwrap();
        for kind in [CHAIN, CHAIN_BACK] {
            let chain = route(&again, kind);
            let timed: Vec<usize> = chain
                .iter()
                .enumerate()
                .filter(|&(_, &n)| again.faces[n as usize][CHECK] == TIMED)
                .map(|(k, _)| k)
                .collect();
            let count = chain.len();
            assert_eq!(timed.first(), Some(&RUN_UP));
            assert_eq!(timed.last(), Some(&(count - 1 - RUN_OUT)));
            assert_eq!(timed.len(), 120 / SPLIT_EVERY - 1 + 2);
            assert!(timed.windows(2).all(|w| w[0] < w[1]));
        }
    }

    #[test]
    fn every_route_marker_names_a_road_face_under_it() {
        let image = flat(spec(40)).unwrap();
        let again = CourseImage::parse(&image.pack()).unwrap();
        for kind in [CHAIN, CHAIN_BACK] {
            for n in route(&again, kind) {
                let marker = &again.faces[n as usize];
                let at = again.corner(marker, 0).unwrap();
                let road = &again.faces[dword(marker, NAMED) as usize];
                assert!(is_drawn(road));
                assert_eq!(road[1], 0x44, "the road's texture");
                let corners = again.corners(road);
                let (low, high) = (
                    corners.iter().map(|c| c[0]).min(),
                    corners.iter().map(|c| c[0]).max(),
                );
                assert!(low.unwrap() <= at[0] && at[0] <= high.unwrap(), "x of {n}");
                let (zlow, zhigh) = (
                    corners.iter().map(|c| c[2]).min(),
                    corners.iter().map(|c| c[2]).max(),
                );
                assert!(
                    zlow.unwrap() <= at[2] && at[2] <= zhigh.unwrap(),
                    "z of {n}"
                );
            }
        }
    }

    #[test]
    fn a_face_is_smaller_than_a_cell() {
        let image = flat(spec(40)).unwrap();
        for face in image.faces.iter().filter(|f| is_drawn(f)) {
            let corners = image.corners(face);
            for axis in [0, 2] {
                let low = corners.iter().map(|c| c[axis]).min().unwrap();
                let high = corners.iter().map(|c| c[axis]).max().unwrap();
                assert!(high - low <= TILE * UNIT);
            }
        }
    }

    #[test]
    fn a_road_the_game_cannot_use_is_refused() {
        assert!(flat(spec(LEAST_SPAN - 1)).is_err());
        assert!(flat(spec(MOST_SPAN + 1)).is_err());
        let mut bad = spec(40);
        bad.road.texture = 0;
        assert!(flat(bad).unwrap_err().0.contains("road"));
        assert!(
            flat(FlatSpec {
                span: MOST_SPAN,
                ..spec(40)
            })
            .is_ok()
        );
    }

    #[test]
    fn the_looks_of_a_stage_are_its_road_and_its_commonest_ground() {
        let made = flat(spec(40)).unwrap();
        let (road, ground) = looks_of(&made).unwrap();
        assert_eq!(road.texture, 0x44);
        assert_eq!(ground.texture, 0x57);
    }

    #[test]
    fn the_ground_is_the_commonest_picture_whatever_way_it_is_turned() {
        let mut made = flat(spec(40)).unwrap();
        let route_n: std::collections::HashSet<usize> =
            route_faces(&made).iter().map(|&(n, _)| n).collect();
        // Two ground faces in five keep the ground's picture in one turn; three in five take
        // another picture turned three ways, so no single look of it is as common as the first.
        let mut k = 0;
        for n in 0..made.faces.len() {
            let face = made.faces[n];
            if !is_drawn(&face) || route_n.contains(&n) || Look::of(&face).texture != 0x57 {
                continue;
            }
            if k % 5 >= 2 {
                let kind = [0, 3, 7][k % 5 - 2];
                let look = Look {
                    kind,
                    texture: 0x60,
                    ..Look::default()
                };
                look.put(&mut made.faces[n]);
            }
            k += 1;
        }
        let (_, _, ground) = looks_of_three(&made).unwrap();
        assert_eq!(ground.texture, 0x60);
    }

    #[test]
    fn the_ground_takes_no_picture_over_its_own() {
        let mut made = flat(spec(40)).unwrap();
        // Every ground face of the stage carries a picture over its own, as a game stage's do.
        for face in made.faces.iter_mut().filter(|f| is_drawn(f)) {
            Look::of(face).with_second(99).put(face);
        }
        let (road, verge, ground) = looks_of_three(&made).unwrap();
        assert_eq!(ground.texture, 0x57);
        assert_eq!((ground.second_texture, ground.second_kind), (0, 0));
        assert_eq!((verge.second_texture, verge.second_kind), (0, 0));
        assert_eq!(road.texture, 0x44);
    }

    #[test]
    fn the_ground_is_not_the_pictures_that_edge_the_road() {
        let mut made = flat(spec(40)).unwrap();
        let route_points: std::collections::HashSet<u32> = route_faces(&made)
            .iter()
            .flat_map(|&(n, _)| super::super::look::corner_points(&made.faces[n]))
            .collect();
        // The faces beside the road, more of them than any other ground look has, take an edge picture.
        let mut beside = 0;
        for n in 0..made.faces.len() {
            let face = made.faces[n];
            let touches = super::super::look::corner_points(&face)
                .iter()
                .any(|p| route_points.contains(p));
            if is_drawn(&face)
                && Look::of(&face).texture == 0x57
                && touches
                && !route_faces(&made).iter().any(|&(r, _)| r == n)
            {
                Look::of(&face).with_texture(0x60).put(&mut made.faces[n]);
                beside += 1;
            }
        }
        assert!(beside > 0);
        let (_, verge, ground) = looks_of_three(&made).unwrap();
        assert_eq!(ground.texture, 0x57);
        assert_eq!(verge.texture, 0x60);
    }

    #[test]
    fn the_game_can_make_pace_notes_for_a_flat_stage() {
        for span in [LEAST_SPAN, 40, MOST_SPAN] {
            let image = flat(spec(span)).unwrap();
            assert_eq!(
                super::super::check::pace_notes_work(&image),
                Ok(()),
                "{span}"
            );
        }
    }

    #[test]
    fn a_fence_does_not_give_its_look_to_the_ground() {
        use crate::stage_edit::look::NOT_DRIVEN_ON;
        let mut made = flat(spec(40)).unwrap();
        let (road, ground) = looks_of_three(&made).map(|(r, _, g)| (r, g)).unwrap();
        // A long fence: upright faces (half of them not driven on) standing on the stage, more of them than
        // any ground look has, with a texture of their own.
        let first = made.faces.iter().position(is_drawn).unwrap();
        let corners = made.corner_numbers(&made.faces[first]);
        let (a, b) = (corners[0], corners[1]);
        let mut top = made.points.len() as u32;
        for k in 0..4000 {
            let (pa, pb) = (made.points[a as usize], made.points[b as usize]);
            made.points.push([pa[0], pa[1] + 64, pa[2]]);
            made.points.push([pb[0], pb[1] + 64, pb[2]]);
            let look = Look::of(&made.faces[first])
                .with_texture(81)
                .with_switches(if k % 2 == 0 { NOT_DRIVEN_ON } else { 0 }, 0);
            let face = AddedFace::new(look, [a, b, top + 1, top], Some(&made.faces[first]));
            made.faces.push(face.to_bytes());
            top += 2;
        }
        let (r, v, g) = looks_of_three(&made).unwrap();
        assert_eq!((r, g), (road, ground));
        assert_ne!(v.texture, 81);
        assert_ne!(g.texture, 81);
    }

    #[test]
    fn a_stage_folder_follows_its_name() {
        assert_eq!(folder_name_of("Glen Ford"), "glen-ford");
        assert_eq!(folder_name_of("  Isle -- of  Man! "), "isle-of-man");
        assert_eq!(folder_name_of("Stage 7"), "stage-7");
        assert_eq!(folder_name_of("???"), "new-stage");
        assert_eq!(folder_name_of(""), "new-stage");
        let long = folder_name_of(&"ab ".repeat(100));
        assert!(long.len() <= crate::mods::id::MOST_NAME_LEN);
        assert!(!long.ends_with('-'));
        assert!(crate::mods::id::check_name(&long).is_ok());
    }
}
