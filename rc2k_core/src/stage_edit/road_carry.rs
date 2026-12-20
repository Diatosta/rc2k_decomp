//! What a stage's player did by hand, laid on the stage a road line makes again.
//!
//! A road line's Apply builds the whole stage anew, so what was done to the old one by hand has to be
//! found and laid on the new one. It is found by comparing the old stage with the stage the road line
//! made last time (the `reference`): a face of the old stage whose corners (looked at from above) are
//! those of a reference face is the road line's own; one with no such face is the player's; a
//! reference face with no old face was taken away (or its corner was moved: a moved corner is a face
//! taken away and faces put). The comparison is by place, not by number, so it holds for a stage that
//! was saved and opened again.
//!
//! Laid on the new stage, by the rule the wiki gives:
//!
//! - objects, and replay cameras put by hand, stand at the same place on the new ground, keeping
//!   their turn and their height above it (the cameras the road line lays are its own);
//! - faces and walls made by hand are kept, a corner that stood on the old ground standing on the new
//!   one, the others where they were;
//! - a face whose look (picture, picture over it, opacity, light) was changed has the same change on the
//!   new face with the same corners, else on the new faces of that look whose middle is inside it,
//!   else on the one under its middle;
//! - a face taken away is taken away from the new stage by the same finding.
//!
//! What cannot be placed (a look or a removal with no new face of that look there, a corner or an
//! object where the new road or the edge of the ground is) is listed, never dropped silently: an
//! object or a face is then kept where it was.

use super::image::{
    CAMERA_FIRST, CAMERA_SECOND, CourseImage, FaceBytes, MARKER, Point, UNIT, is_drawn, set_dword,
};
use super::lines::Ground;
use super::look::{Look, OBJECT_GROUND, OBJECT_YAW, is_object, lights_of, put_lights};
use super::over::{opacity_of, put_opacity};
use std::collections::{HashMap, HashSet};

/// How far under or over the ground a corner is and still stands on it, in metres.
const STANDS_WITHIN: f64 = 0.1;

/// The side of a cell of the index of faces, in metres.
const CELL: f64 = 16.0;

/// A face covering more cells than this is left out of the index (a sky face).
const MOST_CELLS: i32 = 4096;

/// How many places are listed one by one.
pub const MOST_LISTED: usize = 20;

/// The stage is taken not to fit its reference when more than this share of its faces (in a
/// hundred) have no face of the reference, and there are more than `LEAST_FACES` of them.
const MOST_UNKNOWN_PERCENT: usize = 50;
const LEAST_FACES: usize = 16;

/// A face's corners seen from above, the same for the same place whatever their heights.
type Key = Vec<[i32; 2]>;

/// An object by the place it stands at (seen from above), its kind and its turn.
type ObjectKey = (Key, u8, u8);

/// What was carried over, and what could not be placed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    /// Objects laid on the new ground.
    pub objects: usize,
    /// Replay cameras put by hand, laid on the new ground.
    pub cameras: usize,
    /// Faces made by hand put on the new stage.
    pub faces: usize,
    /// New faces given a look, picture over, opacity or light.
    pub looks: usize,
    /// Faces and objects taken away from the new stage.
    pub removed: usize,
    /// Edits with no place in the new stage (the first `MOST_LISTED`, then a note of more).
    pub unplaced: Vec<String>,
    /// How many edits had no place (all of them, listed or not).
    pub unplaced_count: usize,
    /// The faces and objects of the hand work kept where they were because the new road or the
    /// edge of the ground is there (`Carried::stuck_faces` finds them in the stage as it is later).
    pub stuck: Vec<Stuck>,
    /// The old stage is not one the reference is the road line's making of: nothing was carried.
    pub unfit: bool,
    /// What was carried, each with its place (the first `MOST_LISTED`, then a note of more): what
    /// laying the stage again from its lines alone would leave out.
    pub kept: Vec<String>,
}

impl Carried {
    /// Whether nothing was carried or listed.
    pub fn is_empty(&self) -> bool {
        self.objects + self.cameras + self.faces + self.looks + self.removed == 0
            && self.unplaced.is_empty()
            && !self.unfit
    }

    /// A short account for the message line.
    pub fn summary(&self) -> String {
        if self.unfit {
            return "the stage's hand work could not be told from what the road line made, so none was kept (Ctrl+Z takes the Apply back)".to_owned();
        }
        let mut parts = Vec::new();
        for (count, what) in [
            (self.objects, "object(s)"),
            (self.cameras, "replay camera(s)"),
            (self.faces, "face(s) made by hand"),
            (self.looks, "look change(s)"),
            (self.removed, "removal(s)"),
        ] {
            if count > 0 {
                parts.push(format!("{count} {what}"));
            }
        }
        let mut text = if parts.is_empty() {
            String::new()
        } else {
            format!("hand work kept: {}", parts.join(", "))
        };
        if !self.unplaced.is_empty() {
            if !text.is_empty() {
                text.push_str("; ");
            }
            text.push_str("some edits could not be placed (listed in the Lines panel)");
        }
        text
    }

    /// The faces of `image` that are the hand work kept where it was (`stuck`), except the ones
    /// `skip` names: the faces the player can forget.
    pub fn stuck_faces(&self, image: &CourseImage, skip: &dyn Fn(u32) -> bool) -> Vec<u32> {
        let wanted: HashSet<&Stuck> = self.stuck.iter().collect();
        (0..image.faces.len() as u32)
            .filter(|&n| !skip(n))
            .filter(|&n| {
                let record = &image.faces[n as usize];
                super::edits::can_remove(record)
                    && Stuck::of(image, record).is_some_and(|s| wanted.contains(&s))
            })
            .collect()
    }

    /// One piece of hand work carried, for `kept`.
    fn kept(&mut self, line: String) {
        if self.kept.last() == Some(&line) {
            return;
        }
        match self.kept.len().cmp(&MOST_LISTED) {
            std::cmp::Ordering::Less => self.kept.push(line),
            std::cmp::Ordering::Equal => self.kept.push("and more, not listed".to_owned()),
            std::cmp::Ordering::Greater => {}
        }
    }

    fn note(&mut self, line: String) {
        // A wall of several faces at one place is told once.
        if self.unplaced.last() == Some(&line) {
            return;
        }
        self.unplaced_count += 1;
        match self.unplaced.len().cmp(&MOST_LISTED) {
            std::cmp::Ordering::Less => self.unplaced.push(line),
            std::cmp::Ordering::Equal => self.unplaced.push("and more, not listed".to_owned()),
            std::cmp::Ordering::Greater => {}
        }
    }
}

/// A face or an object by its place, as the stage holds it: the corners seen from above (and, for
/// an object, its kind and turn).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stuck {
    corners: Key,
    object: Option<(u8, u8)>,
}

impl Stuck {
    fn of(image: &CourseImage, record: &FaceBytes) -> Option<Self> {
        if is_placed(record) {
            let (corners, kind, yaw) = object_key(image, record)?;
            return Some(Self {
                corners,
                object: Some((kind, yaw)),
            });
        }
        if image.has_missing_corner(record) {
            return None;
        }
        let mut corners: Key = image.corners(record).iter().map(|p| [p[0], p[2]]).collect();
        corners.sort_unstable();
        Some(Self {
            corners,
            object: None,
        })
    }
}

/// A drawn face seen from above.
struct Shape {
    face: u32,
    key: Key,
    /// The corners in the face's order, in metres (x, z).
    corners: Vec<[f64; 2]>,
    centre: [f64; 2],
}

fn metres(v: i32) -> f64 {
    f64::from(v) / f64::from(UNIT)
}

fn fixed(metres: f64) -> i32 {
    (metres * f64::from(UNIT))
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

fn shape(image: &CourseImage, n: u32) -> Option<Shape> {
    let face = image.faces.get(n as usize)?;
    if !is_drawn(face) {
        return None;
    }
    let corners = image.corners(face);
    if corners.len() < 3 {
        return None;
    }
    let mut key: Key = corners.iter().map(|p| [p[0], p[2]]).collect();
    key.sort_unstable();
    let corners: Vec<[f64; 2]> = corners
        .iter()
        .map(|p| [metres(p[0]), metres(p[2])])
        .collect();
    let count = corners.len() as f64;
    let centre = [
        corners.iter().map(|c| c[0]).sum::<f64>() / count,
        corners.iter().map(|c| c[1]).sum::<f64>() / count,
    ];
    Some(Shape {
        face: n,
        key,
        corners,
        centre,
    })
}

fn shapes(image: &CourseImage, wanted: impl Fn(u32) -> bool) -> Vec<Shape> {
    (0..image.faces.len() as u32)
        .filter(|&n| wanted(n))
        .filter_map(|n| shape(image, n))
        .collect()
}

fn in_triangle(t: [[f64; 2]; 3], p: [f64; 2]) -> bool {
    let side =
        |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let (d1, d2, d3) = (side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0]));
    let eps = 1e-9;
    let negative = d1 < -eps || d2 < -eps || d3 < -eps;
    let positive = d1 > eps || d2 > eps || d3 > eps;
    !(negative && positive)
}

/// Whether the place is inside the face (a quad is the two triangles the game draws).
fn inside(corners: &[[f64; 2]], p: [f64; 2]) -> bool {
    match corners {
        [a, b, c] => in_triangle([*a, *b, *c], p),
        [a, b, c, d] => in_triangle([*a, *b, *c], p) || in_triangle([*d, *c, *b], p),
        _ => false,
    }
}

fn cell_of(v: f64) -> i32 {
    (v / CELL).floor() as i32
}

fn bounds(corners: &[[f64; 2]]) -> (i32, i32, i32, i32) {
    let fold = |k: usize, f: fn(f64, f64) -> f64, init: f64| {
        cell_of(corners.iter().map(|c| c[k]).fold(init, f))
    };
    (
        fold(0, f64::min, f64::MAX),
        fold(0, f64::max, f64::MIN),
        fold(1, f64::min, f64::MAX),
        fold(1, f64::max, f64::MIN),
    )
}

/// The faces of a course by their corners and by the cells they cover.
struct Index {
    shapes: Vec<Shape>,
    by_key: HashMap<Key, Vec<usize>>,
    grid: HashMap<(i32, i32), Vec<usize>>,
}

impl Index {
    fn new(shapes: Vec<Shape>) -> Self {
        let mut by_key: HashMap<Key, Vec<usize>> = HashMap::new();
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (at, s) in shapes.iter().enumerate() {
            by_key.entry(s.key.clone()).or_default().push(at);
            let (x0, x1, z0, z1) = bounds(&s.corners);
            if (x1 - x0 + 1) * (z1 - z0 + 1) > MOST_CELLS {
                continue;
            }
            for x in x0..=x1 {
                for z in z0..=z1 {
                    grid.entry((x, z)).or_default().push(at);
                }
            }
        }
        Self {
            shapes,
            by_key,
            grid,
        }
    }

    /// The faces (of the index) that have the corners of `key`.
    fn with_key(&self, key: &Key) -> &[usize] {
        self.by_key.get(key).map_or(&[], Vec::as_slice)
    }

    /// The faces whose middle is inside `corners`.
    fn middles_inside(&self, corners: &[[f64; 2]]) -> Vec<usize> {
        let (x0, x1, z0, z1) = bounds(corners);
        if (x1 - x0 + 1) * (z1 - z0 + 1) > MOST_CELLS {
            return Vec::new();
        }
        let mut found = Vec::new();
        for x in x0..=x1 {
            for z in z0..=z1 {
                for &at in self.grid.get(&(x, z)).into_iter().flatten() {
                    if !found.contains(&at) && inside(corners, self.shapes[at].centre) {
                        found.push(at);
                    }
                }
            }
        }
        found
    }

    /// The faces that cover the place.
    fn under(&self, p: [f64; 2]) -> Vec<usize> {
        self.grid
            .get(&(cell_of(p[0]), cell_of(p[1])))
            .into_iter()
            .flatten()
            .copied()
            .filter(|&at| inside(&self.shapes[at].corners, p))
            .collect()
    }
}

/// The three things an edit changes of a face apart from its corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dress {
    look: Look,
    lights: [u8; 4],
    opacity: [u8; 4],
}

impl Dress {
    fn of(face: &FaceBytes) -> Self {
        Self {
            look: Look::of(face),
            lights: lights_of(face),
            opacity: opacity_of(face),
        }
    }

    fn put(&self, face: &mut FaceBytes) {
        self.look.put(face);
        put_lights(face, self.lights);
        put_opacity(face, self.opacity);
    }
}

/// Whether a marker is a replay camera's.
fn is_camera(record: &FaceBytes) -> bool {
    record[0] == MARKER && (record[1] == CAMERA_FIRST || record[1] == CAMERA_SECOND)
}

/// Whether a marker stands at a place of its own that hand work carries: an object, or a replay
/// camera (one the road line did not lay is the player's).
fn is_placed(record: &FaceBytes) -> bool {
    is_object(record) || is_camera(record)
}

/// What a carried marker of `kind` is called in the notes.
fn called_kind(kind: u8) -> &'static str {
    if kind == CAMERA_FIRST || kind == CAMERA_SECOND {
        "a replay camera"
    } else {
        "an object"
    }
}

fn object_key(image: &CourseImage, record: &FaceBytes) -> Option<ObjectKey> {
    let at = image.corner(record, 0)?;
    Some((vec![[at[0], at[2]]], record[1], record[OBJECT_YAW]))
}

fn name(p: [f64; 2]) -> String {
    format!("{:.0} m, {:.0} m", p[0], p[1])
}

/// Which faces of the old stage are the reference's, and which are the player's.
struct Matching {
    old_shapes: Vec<Shape>,
    reference_index: Index,
    /// Which faces of the reference an old face was found for.
    used: Vec<bool>,
    /// The old faces (by place in `old_shapes`) with the reference face (by place in the index) they are.
    pairs: Vec<(usize, usize)>,
    /// The old faces with none: the player's.
    made: Vec<usize>,
}

impl Matching {
    fn of(old: &CourseImage, skip: &dyn Fn(u32) -> bool, reference: &CourseImage) -> Self {
        let old_shapes = shapes(old, |n| !skip(n));
        let reference_index = Index::new(shapes(reference, |_| true));
        let look_of = |image: &CourseImage, s: &Shape| Look::of(&image.faces[s.face as usize]);
        let mut used = vec![false; reference_index.shapes.len()];
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        let mut made: Vec<usize> = Vec::new();
        for (at, s) in old_shapes.iter().enumerate() {
            let look = look_of(old, s);
            let pick = reference_index
                .with_key(&s.key)
                .iter()
                .copied()
                .filter(|&r| !used[r])
                .min_by_key(|&r| look_of(reference, &reference_index.shapes[r]) != look);
            match pick {
                Some(r) => {
                    used[r] = true;
                    pairs.push((at, r));
                }
                None => made.push(at),
            }
        }
        Self {
            old_shapes,
            reference_index,
            used,
            pairs,
            made,
        }
    }
}

/// The faces of the old stage that are the road line's own ground: those the reference has a face of
/// the look `ground` for, whatever look the player has given them since (a hill's ground stays the
/// ground when it is re-textured). Empty for a stage the reference does not fit.
pub fn ground_faces(
    old: &CourseImage,
    skip: &dyn Fn(u32) -> bool,
    reference: &CourseImage,
    ground: Look,
) -> HashSet<u32> {
    let matching = Matching::of(old, skip, reference);
    if matching.old_shapes.len() > LEAST_FACES
        && matching.made.len() * 100 > matching.old_shapes.len() * MOST_UNKNOWN_PERCENT
    {
        return HashSet::new();
    }
    matching
        .pairs
        .iter()
        .filter(|&&(_, r)| {
            let face = matching.reference_index.shapes[r].face;
            Look::of(&reference.faces[face as usize]) == ground
        })
        .map(|&(o, _)| matching.old_shapes[o].face)
        .collect()
}

/// What the old stage's player did by hand, laid on `new` (the stage the road line has just made
/// again, its ground already carrying the old ground's height).
///
/// `old` is the stage as the editor holds it; `skip` says which of its faces are not part of the
/// stage as the player left it (faces taken away, and faces a line made, which the line makes again);
/// `reference` is the stage as the road line made it last time; `grounds` are the look of the ground
/// the old stage has and the look of the ground the new one has (the road line may have been given
/// another).
pub fn carry_work(
    old: &CourseImage,
    skip: &dyn Fn(u32) -> bool,
    reference: &CourseImage,
    grounds: (Look, Look),
    new: &mut CourseImage,
) -> Carried {
    let mut carried = Carried::default();
    let Matching {
        old_shapes,
        reference_index,
        used,
        pairs,
        made,
    } = Matching::of(old, skip, reference);
    let look_of = |image: &CourseImage, s: &Shape| Look::of(&image.faces[s.face as usize]);
    if old_shapes.len() > LEAST_FACES && made.len() * 100 > old_shapes.len() * MOST_UNKNOWN_PERCENT
    {
        carried.unfit = true;
        return carried;
    }
    let taken: Vec<usize> = (0..used.len()).filter(|&r| !used[r]).collect();
    let (made_objects, taken_objects) = objects_of(old, skip, reference);

    // The ground the player's corners stood on: the faces the road line made.
    let matched: HashSet<u32> = pairs.iter().map(|&(o, _)| old_shapes[o].face).collect();
    let seat = Seat {
        old_surface: Ground::new(old, |f| matched.contains(&f)),
        new_surface: Ground::new(new, |_| true),
        old,
        new_image: new.clone(),
        grounds,
    };
    let new_index = Index::new(shapes(new, |_| true));

    // Looks changed by hand.
    let mut dressed: HashMap<usize, Dress> = HashMap::new();
    for &(o, r) in &pairs {
        let (s, rs) = (&old_shapes[o], &reference_index.shapes[r]);
        let now = Dress::of(&old.faces[s.face as usize]);
        let was = Dress::of(&reference.faces[rs.face as usize]);
        if now == was {
            continue;
        }
        let targets = targets_of(&new_index, new, rs, was.look);
        if targets.is_empty() {
            carried.note(format!(
                "a face you changed at {} has no face like it in the new stage",
                name(s.centre)
            ));
        } else {
            carried.kept(format!("a face's look changed at {}", name(s.centre)));
        }
        for t in targets {
            dressed.insert(t, now);
        }
    }

    // Faces taken away by hand.
    let mut dropped: HashSet<usize> = HashSet::new();
    for &r in &taken {
        let rs = &reference_index.shapes[r];
        let targets = targets_of(&new_index, new, rs, look_of(reference, rs));
        if targets.is_empty() {
            carried.note(format!(
                "a face you took away at {} has no face like it in the new stage",
                name(rs.centre)
            ));
        } else {
            carried.kept(format!("a face taken away at {}", name(rs.centre)));
        }
        dropped.extend(targets);
    }
    for (at, dress) in &dressed {
        if !dropped.contains(at) {
            dress.put(&mut new.faces[new_index.shapes[*at].face as usize]);
            carried.looks += 1;
        }
    }

    // Objects the road line made that the player took away or moved.
    let new_objects: Vec<(u32, ObjectKey)> = (0..new.faces.len() as u32)
        .filter_map(|n| {
            let record = &new.faces[n as usize];
            is_placed(record).then(|| Some((n, object_key(new, record)?)))?
        })
        .collect();
    let mut gone: HashSet<u32> = dropped
        .iter()
        .map(|&at| new_index.shapes[at].face)
        .collect();
    for key in &taken_objects {
        match new_objects
            .iter()
            .find(|(n, k)| k == key && !gone.contains(n))
        {
            Some((n, _)) => {
                gone.insert(*n);
                carried.kept(format!(
                    "{} taken away at {}",
                    called_kind(key.1),
                    name([metres(key.0[0][0]), metres(key.0[0][1])])
                ));
            }
            None => carried.note(format!(
                "{} you took away or moved at {} is not in the new stage",
                called_kind(key.1),
                name([metres(key.0[0][0]), metres(key.0[0][1])])
            )),
        }
    }
    carried.removed = gone.len();

    // What the player made, seated on the new ground.
    let first_point = new.points.len() as u32;
    let mut seated: HashMap<u32, (Point, bool)> = HashMap::new();
    let mut numbered: HashMap<u32, u32> = HashMap::new();
    let mut put_points: Vec<Point> = Vec::new();
    let mut put_faces: Vec<FaceBytes> = Vec::new();
    let mut stuck_records: Vec<FaceBytes> = Vec::new();
    for &at in &made {
        let s = &old_shapes[at];
        let mut record = old.faces[s.face as usize];
        // A face that names a point the stage does not have cannot be seated corner by corner:
        // it is left out and told, not laid with the corners that are left.
        if old.has_missing_corner(&record) {
            carried.note(format!(
                "a face you made at {} names a corner the stage does not have: it is not in the new stage",
                name(s.centre)
            ));
            continue;
        }
        // A fourth corner that is not there is read as the game reads it, a triangle; the player
        // is told which face.
        if old.has_missing_fourth_corner(&record) {
            carried.note(format!(
                "face {} (at {}) names a fourth corner the stage does not have: it is kept as a triangle",
                s.face,
                name(s.centre)
            ));
        }
        let numbers = old.corner_numbers(&record);
        let mut stuck = false;
        for (k, &p) in numbers.iter().enumerate() {
            let (place, corner_stuck) = *seated.entry(p).or_insert_with(|| {
                let (place, stuck, _) = seat.corner(old.points[p as usize], false);
                (place, stuck)
            });
            stuck |= corner_stuck;
            let number = *numbered.entry(p).or_insert_with(|| {
                put_points.push(place);
                first_point + put_points.len() as u32 - 1
            });
            set_dword(&mut record, 4 + 4 * k, number);
        }
        if numbers.len() == 3 {
            let third = u32::from_le_bytes([record[12], record[13], record[14], record[15]]);
            set_dword(&mut record, 16, third);
        }
        if stuck {
            stuck_records.push(record);
            carried.note(format!(
                "a face you made at {} is where the new road or the edge of the ground is: kept as it was",
                name(s.centre)
            ));
        }
        carried.kept(format!("a face made by hand at {}", name(s.centre)));
        put_faces.push(record);
    }
    carried.faces = put_faces.len();
    for &(mut record, at) in &made_objects {
        let (place, stuck, on) = seat.corner(at, true);
        let what = called_kind(record[1]);
        let Some(on) = on else {
            carried.note(format!(
                "{what} you put at {} has no ground near it in the new stage: it is not carried",
                name([metres(at[0]), metres(at[2])])
            ));
            continue;
        };
        if stuck {
            carried.note(format!(
                "{what} you put at {} is where the new road or the edge of the ground is: kept as it was",
                name([metres(at[0]), metres(at[2])])
            ));
        }
        let number = first_point + put_points.len() as u32;
        put_points.push(place);
        set_dword(&mut record, 4, number);
        set_dword(&mut record, OBJECT_GROUND, on);
        if stuck {
            stuck_records.push(record);
        }
        carried.kept(format!(
            "{what} put at {}",
            name([metres(at[0]), metres(at[2])])
        ));
        put_faces.push(record);
        if is_camera(&record) {
            carried.cameras += 1;
        } else {
            carried.objects += 1;
        }
    }
    new.points.extend(put_points);
    new.faces.extend(put_faces);
    carried.stuck = stuck_records
        .iter()
        .filter_map(|record| Stuck::of(new, record))
        .collect();

    // The faces and objects taken away go last, so that no number moves before then.
    if !gone.is_empty() {
        new.retain_faces(|n, _| !gone.contains(&(n as u32)));
    }
    carried
}

/// The new faces an old face's edit is laid on: the ones of `look` with the same corners, else the
/// ones of `look` whose middle is inside the face, else the one of `look` under its middle.
fn targets_of(index: &Index, new: &CourseImage, face: &Shape, look: Look) -> Vec<usize> {
    let is_look = |at: &usize| Look::of(&new.faces[index.shapes[*at].face as usize]) == look;
    let same: Vec<usize> = index
        .with_key(&face.key)
        .iter()
        .copied()
        .filter(is_look)
        .collect();
    if !same.is_empty() {
        return same;
    }
    let inner: Vec<usize> = index
        .middles_inside(&face.corners)
        .into_iter()
        .filter(is_look)
        .collect();
    if !inner.is_empty() {
        return inner;
    }
    index
        .under(face.centre)
        .into_iter()
        .filter(is_look)
        .take(1)
        .collect()
}

/// The old objects the player put (their record and place), and the keys of the reference's objects
/// the player took away or moved.
fn objects_of(
    old: &CourseImage,
    skip: &dyn Fn(u32) -> bool,
    reference: &CourseImage,
) -> (Vec<(FaceBytes, Point)>, Vec<ObjectKey>) {
    let mut taken: Vec<ObjectKey> = reference
        .faces
        .iter()
        .filter(|f| is_placed(f))
        .filter_map(|f| object_key(reference, f))
        .collect();
    let mut made = Vec::new();
    for (n, record) in old.faces.iter().enumerate() {
        if !is_placed(record) || skip(n as u32) {
            continue;
        }
        let (Some(key), Some(at)) = (object_key(old, record), old.corner(record, 0)) else {
            continue;
        };
        match taken.iter().position(|k| *k == key) {
            Some(position) => {
                taken.swap_remove(position);
            }
            None => made.push((*record, at)),
        }
    }
    (made, taken)
}

/// Where a place of the old stage stands in the new one.
struct Seat<'a> {
    old_surface: Ground,
    new_surface: Ground,
    old: &'a CourseImage,
    new_image: CourseImage,
    /// The look of the ground in the old stage and in the new.
    grounds: (Look, Look),
}

impl Seat<'_> {
    fn is_ground(image: &CourseImage, face: u32, ground: Look) -> bool {
        image
            .faces
            .get(face as usize)
            .is_some_and(|f| Look::of(f) == ground)
    }

    /// A point of the old stage as it stands in the new one: the place, whether it is where the new
    /// road or the edge of the ground is (it is then kept as it was), and the new ground face
    /// under it (none when the new stage has no ground near). A point standing on the old ground stands on the new; a point of an object (which
    /// keeps its height over the ground) is taken to stand wherever there is ground.
    fn corner(&self, p: Point, keeps_height: bool) -> (Point, bool, Option<u32>) {
        let (x, z) = (metres(p[0]), metres(p[2]));
        let height = metres(p[1]);
        let here = self.new_surface.at(x, z);
        let near = || {
            here.map(|(_, f)| f)
                .or_else(|| self.new_surface.near(x, z).first().copied())
        };
        let standing = self
            .old_surface
            .at(x, z)
            .filter(|&(h, _)| keeps_height || (height - h).abs() <= STANDS_WITHIN);
        let Some((was_height, was_face)) = standing else {
            return (p, false, near());
        };
        let was_ground = Self::is_ground(self.old, was_face, self.grounds.0);
        match here {
            Some((h, face))
                if !was_ground || Self::is_ground(&self.new_image, face, self.grounds.1) =>
            {
                let y = if keeps_height {
                    fixed(h) + (p[1] - fixed(was_height))
                } else {
                    fixed(h)
                };
                ([p[0], y, p[2]], false, Some(face))
            }
            _ => (p, true, near()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::image::{FACE, HEADER, MARKER};
    use super::super::look::{AddedFace, object_ground};
    use super::*;

    const GROUND: Look = Look {
        kind: 0,
        texture: 4,
        switches: 0,
        second_kind: 0,
        second_texture: 0,
    };
    const ROAD: Look = Look {
        kind: 0,
        texture: 9,
        switches: 0,
        second_kind: 0,
        second_texture: 0,
    };
    const GRAVEL: Look = Look {
        kind: 0,
        texture: 5,
        switches: 0,
        second_kind: 0,
        second_texture: 0,
    };
    const SIDE: i32 = 8;
    const TILES: i32 = 10;

    fn at(x: f64, y: f64, z: f64) -> Point {
        [fixed(x), fixed(y), fixed(z)]
    }

    /// Ground of `TILES` x `TILES` tiles of `SIDE` metres from the origin, level at `height`, the
    /// tiles of row `road` the road's.
    fn field(road: i32, height: f64) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        let lines = TILES + 1;
        for c in 0..=TILES {
            for r in 0..=TILES {
                image
                    .points
                    .push(at(f64::from(c * SIDE), height, f64::from(r * SIDE)));
            }
        }
        let n = |c: i32, r: i32| (c * lines + r) as u32;
        for r in 0..TILES {
            for c in 0..TILES {
                let look = if r == road { ROAD } else { GROUND };
                let corners = [n(c, r + 1), n(c + 1, r + 1), n(c, r), n(c + 1, r)];
                image
                    .faces
                    .push(AddedFace::new(look, corners, None).to_bytes());
            }
        }
        image
    }

    /// The face of a field at tile (`c`, `r`).
    fn tile(c: i32, r: i32) -> usize {
        (r * TILES + c) as usize
    }

    fn raise(image: &mut CourseImage, by: f64) {
        for p in &mut image.points {
            p[1] += fixed(by);
        }
    }

    fn tree(image: &mut CourseImage, x: f64, y: f64, z: f64, yaw: u8) {
        let mut record = [0u8; FACE];
        record[0] = MARKER;
        record[1] = 5;
        record[OBJECT_YAW] = yaw;
        let number = image.points.len() as u32;
        image.points.push(at(x, y, z));
        set_dword(&mut record, 4, number);
        image.faces.push(record);
    }

    fn nothing_skipped(_: u32) -> bool {
        false
    }

    #[test]
    fn a_stage_nobody_touched_carries_nothing() {
        let reference = field(7, 10.0);
        let old = reference.clone();
        let mut new = field(2, 10.0);
        let before = new.clone();
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert!(carried.is_empty(), "{carried:?}");
        assert_eq!(new, before);
    }

    #[test]
    fn objects_are_laid_on_the_new_ground_keeping_their_turn() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        tree(&mut old, 12.0, 10.0, 30.0, 64);
        let mut new = field(2, 10.0);
        raise(&mut new, 2.0);
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!(carried.objects, 1);
        assert!(carried.unplaced.is_empty(), "{:?}", carried.unplaced);
        let record = *new.faces.last().unwrap();
        assert!(is_object(&record));
        assert_eq!(record[OBJECT_YAW], 64);
        assert_eq!(new.corner(&record, 0).unwrap(), at(12.0, 12.0, 30.0));
        // It stands on the face under it.
        assert_eq!(object_ground(&record) as usize, tile(1, 3));
    }

    #[test]
    fn a_replay_camera_put_by_hand_is_kept_and_the_road_lines_own_are_not_doubled() {
        // The reference (what the road line laid) has a camera of the first set; the player put
        // one of the second set by hand. On the new ground the hand's camera stands as high over
        // it as it did, naming the ground under it; the road line's own is not carried.
        let camera = |image: &mut CourseImage, kind: u8, x: f64, y: f64, z: f64| {
            let mut record = [0u8; FACE];
            record[0] = MARKER;
            record[1] = kind;
            let number = image.points.len() as u32;
            image.points.push(at(x, y, z));
            set_dword(&mut record, 4, number);
            image.faces.push(record);
        };
        let mut reference = field(7, 10.0);
        camera(&mut reference, CAMERA_FIRST, 40.0, 13.0, 40.0);
        let mut old = reference.clone();
        camera(&mut old, CAMERA_SECOND, 12.0, 13.0, 30.0);
        let mut new = field(2, 10.0);
        raise(&mut new, 2.0);
        let faces = new.faces.len();
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!((carried.cameras, carried.objects), (1, 0), "{carried:?}");
        assert!(carried.summary().contains("1 replay camera(s)"));
        assert_eq!(new.faces.len(), faces + 1);
        let record = *new.faces.last().unwrap();
        assert_eq!(record[1], CAMERA_SECOND);
        assert_eq!(new.corner(&record, 0).unwrap(), at(12.0, 15.0, 30.0));
        assert_eq!(object_ground(&record) as usize, tile(1, 3));
    }

    #[test]
    fn an_object_keeps_its_height_over_the_ground() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        tree(&mut old, 12.0, 11.5, 30.0, 0);
        let mut new = field(2, 10.0);
        raise(&mut new, 2.0);
        carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        let place = new.corner(new.faces.last().unwrap(), 0).unwrap();
        assert_eq!(place[1], fixed(13.5));
    }

    #[test]
    fn a_wall_made_by_hand_stands_again_on_the_new_ground_with_its_top_where_it_was() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        let base = old.points.len() as u32;
        old.points.extend([
            at(8.0, 10.0, 28.0),
            at(24.0, 10.0, 28.0),
            at(8.0, 13.0, 28.0),
            at(24.0, 13.0, 28.0),
        ]);
        old.faces
            .push(AddedFace::new(GRAVEL, [base + 2, base + 3, base, base + 1], None).to_bytes());
        let mut new = field(2, 10.0);
        raise(&mut new, 2.0);
        let faces = new.faces.len();
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!(carried.faces, 1);
        assert!(carried.unplaced.is_empty(), "{:?}", carried.unplaced);
        assert_eq!(new.faces.len(), faces + 1);
        let wall = new.faces.last().unwrap();
        let ys: Vec<i32> = new.corners(wall).iter().map(|p| p[1]).collect();
        assert_eq!(ys, [fixed(13.0), fixed(13.0), fixed(12.0), fixed(12.0)]);
    }

    /// A quad made by hand that names a point the stage does not have is left out and told: it is
    /// not laid as a face of the three corners that are left.
    #[test]
    fn a_face_made_by_hand_with_a_corner_the_stage_does_not_have_is_left_out_and_told() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        let base = old.points.len() as u32;
        old.points.extend([
            at(8.0, 10.0, 28.0),
            at(24.0, 10.0, 28.0),
            at(8.0, 13.0, 28.0),
            at(24.0, 13.0, 28.0),
        ]);
        old.faces
            .push(AddedFace::new(GRAVEL, [base + 2, base + 900, base, base + 1], None).to_bytes());
        let mut new = field(2, 10.0);
        let faces = new.faces.len();
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!(carried.faces, 0);
        assert_eq!(new.faces.len(), faces);
        assert!(
            carried
                .unplaced
                .iter()
                .any(|line| line.contains("a corner the stage does not have")),
            "{:?}",
            carried.unplaced
        );
    }

    /// A quad whose fourth corner is not there is kept as the triangle the game reads, and the face
    /// is named in a note.
    #[test]
    fn a_face_with_no_fourth_corner_is_kept_as_a_triangle_and_told() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        let base = old.points.len() as u32;
        old.points.extend([
            at(8.0, 10.0, 28.0),
            at(24.0, 10.0, 28.0),
            at(8.0, 13.0, 28.0),
        ]);
        old.faces
            .push(AddedFace::new(GRAVEL, [base + 2, base, base + 1, base + 900], None).to_bytes());
        let face = old.faces.len() - 1;
        let mut new = field(2, 10.0);
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!(carried.faces, 1);
        assert!(
            carried
                .unplaced
                .iter()
                .any(|line| line.contains(&format!("face {face} (at"))
                    && line.contains("kept as a triangle")),
            "{:?}",
            carried.unplaced
        );
    }

    #[test]
    fn a_look_changed_by_hand_is_laid_on_the_face_with_the_same_corners() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        let mut dress = Dress::of(&old.faces[tile(1, 1)]);
        dress.look = GRAVEL;
        dress.lights = [10, 20, 30, 40];
        dress.opacity = [0, 0, 128, 128];
        dress.put(&mut old.faces[tile(1, 1)]);
        let mut new = field(2, 10.0);
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!(carried.looks, 1);
        assert!(carried.unplaced.is_empty(), "{:?}", carried.unplaced);
        assert_eq!(Dress::of(&new.faces[tile(1, 1)]), dress);
        assert_eq!(Look::of(&new.faces[tile(2, 1)]), GROUND);
    }

    #[test]
    fn a_look_changed_where_the_new_road_is_is_listed() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        let mut dress = Dress::of(&old.faces[tile(1, 2)]);
        dress.look = GRAVEL;
        dress.put(&mut old.faces[tile(1, 2)]);
        let mut new = field(2, 10.0);
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!(carried.looks, 0);
        assert_eq!(carried.unplaced.len(), 1, "{:?}", carried.unplaced);
        assert_eq!(Look::of(&new.faces[tile(1, 2)]), ROAD);
    }

    #[test]
    fn a_look_is_laid_on_the_new_faces_inside_when_the_tiles_differ() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        let mut dress = Dress::of(&old.faces[tile(1, 1)]);
        dress.look = GRAVEL;
        dress.put(&mut old.faces[tile(1, 1)]);
        // A new stage whose tiles are half the size.
        let mut new = field(2, 10.0);
        new.points.clear();
        new.faces.clear();
        let half = f64::from(SIDE) / 2.0;
        let lines = 2 * TILES + 1;
        for c in 0..=2 * TILES {
            for r in 0..=2 * TILES {
                new.points
                    .push(at(f64::from(c) * half, 10.0, f64::from(r) * half));
            }
        }
        let n = |c: i32, r: i32| (c * lines + r) as u32;
        for r in 0..2 * TILES {
            for c in 0..2 * TILES {
                let corners = [n(c, r + 1), n(c + 1, r + 1), n(c, r), n(c + 1, r)];
                new.faces
                    .push(AddedFace::new(GROUND, corners, None).to_bytes());
            }
        }
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!(carried.looks, 4, "{carried:?}");
        let gravel = new.faces.iter().filter(|f| Look::of(f) == GRAVEL).count();
        assert_eq!(gravel, 4);
    }

    #[test]
    fn a_face_taken_away_is_taken_away_from_the_new_stage() {
        let reference = field(7, 10.0);
        let old = reference.clone();
        let mut new = field(2, 10.0);
        let faces = new.faces.len();
        let away = tile(4, 4) as u32;
        let skip = move |n: u32| n == away;
        let carried = carry_work(&old, &skip, &reference, (GROUND, GROUND), &mut new);
        assert_eq!(carried.removed, 1);
        assert_eq!(new.faces.len(), faces - 1);
    }

    #[test]
    fn an_object_where_the_new_road_is_stays_and_is_listed() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        tree(&mut old, 12.0, 10.0, 20.0, 0);
        let mut new = field(2, 10.0);
        raise(&mut new, 2.0);
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert_eq!(carried.objects, 1);
        assert_eq!(carried.unplaced.len(), 1, "{:?}", carried.unplaced);
        let place = new.corner(new.faces.last().unwrap(), 0).unwrap();
        assert_eq!(place, at(12.0, 10.0, 20.0));
    }

    #[test]
    fn a_stage_the_reference_is_not_the_making_of_carries_nothing() {
        let reference = field(7, 10.0);
        let mut old = field(7, 10.0);
        for p in &mut old.points {
            p[0] += fixed(1.0);
        }
        let mut new = field(2, 10.0);
        let before = new.clone();
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert!(carried.unfit);
        assert_eq!(new, before);
    }

    #[test]
    fn a_sculpted_ground_is_not_hand_work() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        for p in old.points.iter_mut().filter(|p| p[0] == fixed(40.0)) {
            p[1] += fixed(5.0);
        }
        let mut new = field(2, 10.0);
        let before = new.clone();
        let carried = carry_work(
            &old,
            &nothing_skipped,
            &reference,
            (GROUND, GROUND),
            &mut new,
        );
        assert!(carried.is_empty(), "{carried:?}");
        assert_eq!(new, before);
    }

    #[test]
    fn the_listing_is_cut_short() {
        let mut carried = Carried::default();
        for n in 0..50 {
            carried.note(format!("{n}"));
        }
        assert_eq!(carried.unplaced.len(), MOST_LISTED + 1);
        assert_eq!(carried.unplaced_count, 50);
        assert!(carried.summary().contains("could not be placed"));
    }

    #[test]
    fn hand_work_kept_where_it_was_is_found_again_to_be_forgotten() {
        let field = field(7, 10.0);
        let tiles = [tile(1, 1), tile(2, 1)];
        let carried = Carried {
            stuck: tiles
                .iter()
                .map(|&t| Stuck::of(&field, &field.faces[t]).unwrap())
                .collect(),
            ..Carried::default()
        };
        let mut found = carried.stuck_faces(&field, &nothing_skipped);
        found.sort_unstable();
        assert_eq!(found, tiles.iter().map(|&t| t as u32).collect::<Vec<_>>());
        // A face the lines made or the player took away is not the one forgotten.
        let skip = |f: u32| f == tiles[0] as u32;
        assert_eq!(carried.stuck_faces(&field, &skip), vec![tiles[1] as u32]);
        assert!(
            Carried::default()
                .stuck_faces(&field, &nothing_skipped)
                .is_empty()
        );
    }

    #[test]
    fn a_retextured_ground_face_is_still_the_road_lines_ground() {
        let reference = field(7, 10.0);
        let mut old = reference.clone();
        Dress {
            look: GRAVEL,
            ..Dress::of(&old.faces[tile(1, 1)])
        }
        .put(&mut old.faces[tile(1, 1)]);
        // A face the player made over the ground, in the ground's look.
        let base = old.points.len() as u32;
        old.points.extend([
            at(0.0, 10.0, 0.0),
            at(8.0, 10.0, 0.0),
            at(0.0, 10.0, 1.0),
            at(8.0, 10.0, 1.0),
        ]);
        old.faces
            .push(AddedFace::new(GROUND, [base, base + 1, base + 2, base + 3], None).to_bytes());
        let faces = ground_faces(&old, &nothing_skipped, &reference, GROUND);
        assert!(faces.contains(&(tile(1, 1) as u32)));
        assert!(faces.contains(&(tile(2, 1) as u32)));
        assert!(!faces.contains(&(tile(1, 7) as u32)), "that is the road's");
        assert!(!faces.contains(&((old.faces.len() - 1) as u32)));
    }
}
