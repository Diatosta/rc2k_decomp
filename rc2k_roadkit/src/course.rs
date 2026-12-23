//! A stage's course file (the header, the 32-byte cell records, the 64-byte faces and the 12-byte
//! points) taken into plain lists, moved and turned by whole cells, and packed again with its
//! cell records.
//!
//! A face belongs to the cell of its first corner and a point to its own cell; a cell's faces
//! are consecutive numbers. Packing groups them so, and numbers the faces anew, which the route's
//! markers (the next link of a chain marker, the ground face each marker names) follow.

use super::BuildError;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The header's size.
pub const HEADER: usize = 0x100;
/// A cell record's size.
pub const RECORD: usize = 0x20;
/// A face's size.
pub const FACE: usize = 0x40;
/// A scene point's size.
pub const POINT: usize = 12;
/// One unit of length in the points' fixed point (16.16).
pub const UNIT: i32 = 1 << 16;
/// A cell's side in units.
pub const CELL_UNITS: i32 = 32;
/// The bits a point's coordinate is shifted down by to find its cell.
const CELL_SHIFT: u32 = 21;
/// A cell record that has none of a kind of thing.
const NONE: u32 = u32::MAX;

/// The marker kinds (a face whose first byte is `MARKER` takes its kind from the second).
pub const MARKER: u8 = 0xFF;
/// An object's marker kinds are 2 ..= this.
pub const LAST_OBJECT: u8 = 0x37;
/// The object slots a connected course's markers may name beyond the stage files' own: the
/// engine loads a model for each of its 0x100 slots, and the stage table reaches only to
/// `LAST_OBJECT`. Those after the table's (0x40 is the kept kind's) up to the first car's (0x50),
/// and the whole-object slot (offset 0xB) of each car block from the fifth on: a car block is
/// 0x14 slots from 0x50, a block's first slot loads a whole car and its offsets 0 and 0xA those
/// of the car's parts, any other offset loads nothing, but offset 0xB loads a whole file as an
/// ordinary object does (the blocks of the first four cars, which a race may hold, are left
/// alone).
pub const EXTRA_SLOTS: [std::ops::RangeInclusive<u8>; 6] = [
    0x41..=0x4F,
    0xAB..=0xAB,
    0xBF..=0xBF,
    0xD3..=0xD3,
    0xE7..=0xE7,
    0xFB..=0xFB,
];

/// The most cars a connected race may hold: `EXTRA_SLOTS` borrows the whole-object slot of the car
/// blocks from this number on (blocks count from 0). Races with that many cars or fewer are the
/// single rally and the split screens of up to four players; more cars come only with a network
/// race's bots or players (up to eight) and replays of those, which a connected race is not.
pub const MOST_CARS: u32 = 4;

/// The first slot of the car blocks, and the slots a block has.
const CAR_BLOCK_FIRST: u8 = 0x50;
const CAR_BLOCK_SLOTS: u8 = 0x14;

/// The car block a slot of the car blocks is in, if it is in one.
pub fn car_block_of(slot: u8) -> Option<u32> {
    slot.checked_sub(CAR_BLOCK_FIRST)
        .map(|n| u32::from(n / CAR_BLOCK_SLOTS))
}

/// Refuses a race of more cars than a connected race may hold (see `MOST_CARS`).
pub fn check_cars(cars: u32) -> Result<(), super::BuildError> {
    if cars > MOST_CARS {
        return Err(super::BuildError::new(format!(
            "a connected race of {cars} cars: at most {MOST_CARS}"
        )));
    }
    Ok(())
}

/// Whether a marker's slot byte is one of `EXTRA_SLOTS`.
pub fn is_extra_slot(slot: u8) -> bool {
    EXTRA_SLOTS.iter().any(|range| range.contains(&slot))
}
/// The first object marker kind.
pub const FIRST_OBJECT: u8 = 2;
/// The second replay camera set's marker.
pub const CAMERA_SECOND: u8 = 0x38;
/// A lamp's marker.
pub const LAMP: u8 = 0x3B;
/// The first replay camera set's marker.
pub const CAMERA_FIRST: u8 = 0x3C;
/// A route marker running against the stage (the arcade's reversed stage).
pub const CHAIN_BACK: u8 = 0x3D;
/// A route marker running with the stage.
pub const CHAIN: u8 = 0x3E;
/// A sound spot's marker.
pub const SOUND: u8 = 0x3F;

/// A route marker's check byte (0x26) at the route's start mark, where the cars stand.
pub const START_MARK: u8 = 1;
/// A route marker's check byte at a timed line: the start line, a split, the finish line.
pub const TIMED_LINE: u8 = 2;

/// The bits of a face's flags byte (at 0x25) that name the one direction it is for: 1 the stage's
/// forwards, 2 its backwards, 0 both (3 neither).
pub const WAY_BITS: u8 = 0x06;

/// Sets the opacity of a face's second picture at its four corners (the game keeps them in the
/// bytes at 0x22 .. 0x25): the last of them is also the face's flags byte, whose `WAY_BITS` stay
/// the face's own (the opacity there is within a few of what is asked).
pub fn set_second_opacity(face: &mut [u8; FACE], opacity: [u8; 4]) {
    let way = face[0x25] & WAY_BITS;
    face[0x22..0x26].copy_from_slice(&opacity);
    face[0x25] = (face[0x25] & !WAY_BITS) | way;
}

/// The wall bits of a face's switches.
pub const WALL_BITS: u16 = 0xC00;

/// The switch bits that decide which faces the near views draw: the face under the car hides the
/// faces that have the other bit of a pair (2 and 8, 16 and 32) than it has itself. A face with
/// none of these bits is drawn whatever the car is on.
pub const HIDE_PAIR_BITS: u16 = 0x3A;

/// The switch bit that adds the stage's lamps' light to a face's corners, by the lamp bytes baked
/// into the face for the place it stands at (the bytes a two-sided face keeps its back's light in).
pub const LAMP_LIT_BIT: u16 = 0x04;

/// A face's bytes.
pub type FaceBytes = [u8; FACE];

/// A scene point: x, y and z in 16.16.
pub type Point = [i32; 3];

/// The dword at `at`.
pub fn dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Sets the dword at `at`.
pub fn set_dword(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// The cell key of a place: the cell row (z) in the high eleven bits and the column (x) in the low,
/// the grid wrapping at 2048 cells.
pub fn cell_key(x: i32, z: i32) -> u32 {
    (((z >> CELL_SHIFT) as u32 & 0x7FF) << 11) | ((x >> CELL_SHIFT) as u32 & 0x7FF)
}

/// The cell a place is in, as signed cell numbers (x, z).
pub fn cell_of(x: i32, z: i32) -> (i32, i32) {
    (x >> CELL_SHIFT, z >> CELL_SHIFT)
}

/// A face's switches word.
pub fn switches(face: &FaceBytes) -> u16 {
    u16::from_le_bytes([face[2], face[3]])
}

/// Whether a face is geometry (a drawn triangle or quad), not a marker.
pub fn is_geometry(face: &FaceBytes) -> bool {
    face[0] < 0x10
}

/// The most textures a course's table holds: a face's texture number is a byte and, in a drawn
/// face, four more high bits kept in `HIGH_TEXTURES_AT`.
pub const MOST_TEXTURES: usize = 1024;

/// Where a drawn face keeps the high four bits of its texture number (low nibble) and of its
/// second texture's (high nibble); none of the game's own drawn faces uses the byte.
pub const HIGH_TEXTURES_AT: usize = 0x26;

/// A face's texture number: its byte and, for a geometry face, the high bits.
pub fn texture_of(face: &FaceBytes) -> u16 {
    if is_geometry(face) {
        u16::from(face[1]) | u16::from(face[HIGH_TEXTURES_AT] & 0xF) << 8
    } else {
        u16::from(face[1])
    }
}

/// A face's second texture number (0 for none), as `texture_of`.
pub fn second_texture_of(face: &FaceBytes) -> u16 {
    if is_geometry(face) {
        u16::from(face[0x21]) | u16::from(face[HIGH_TEXTURES_AT] >> 4) << 8
    } else {
        u16::from(face[0x21])
    }
}

/// A face's two texture numbers (below `MOST_TEXTURES`) put in its bytes; a face that is no
/// geometry has the bytes alone.
pub fn set_textures(face: &mut FaceBytes, first: u16, second: u16) {
    debug_assert!(usize::from(first.max(second)) < MOST_TEXTURES);
    face[1] = first as u8;
    face[0x21] = second as u8;
    if is_geometry(face) {
        face[HIGH_TEXTURES_AT] = ((first >> 8) & 0xF) as u8 | (((second >> 8) & 0xF) as u8) << 4;
    }
}

/// Whether a face is ground for the car (geometry whose switch bit 7 is clear).
pub fn is_ground(face: &FaceBytes) -> bool {
    is_geometry(face) && switches(face) & 0x80 == 0
}

/// Whether a face is a marker of `kind`.
pub fn is_marker(face: &FaceBytes, kind: u8) -> bool {
    face[0] == MARKER && face[1] == kind
}

/// Whether a face is an object's marker.
pub fn is_object(face: &FaceBytes) -> bool {
    face[0] == MARKER && ((FIRST_OBJECT..=LAST_OBJECT).contains(&face[1]) || is_extra_slot(face[1]))
}

/// Whether a marker kind is one of the two route chains.
fn is_chain_kind(kind: u8) -> bool {
    kind == CHAIN || kind == CHAIN_BACK
}

/// A course file in lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseImage {
    /// The header's bytes.
    pub header: [u8; HEADER],
    /// The scene points.
    pub points: Vec<Point>,
    /// The faces.
    pub faces: Vec<FaceBytes>,
    /// Where each face came from, by face number: shorter than `faces` where the faces after it
    /// were made by the builder (`None` is a made face too).
    pub origin: Vec<Option<Origin>>,
    /// The faces (by number) that carry picture corners of their own: where each of their corners
    /// lies on the picture, (u, v) in 2^-24 of a page, corner by corner in the face's order (a
    /// piece of a face cut by the join editor's knife shows its part of the face's picture).
    pub pictures: BTreeMap<u32, PictureCorners>,
}

/// A face's own picture corners: (u, v) of each of its four corners, in 2^-24 of a page.
pub type PictureCorners = [[u32; 2]; 4];

/// The bit of a key of `CourseImage::pictures` that makes it the corners of the face's picture over
/// its own (the course file's and the program interface's own bit).
pub const OVER_PICTURE: u32 = 1 << 31;

/// The number with `OVER_PICTURE` taken off and the same bit of `key` put on `face`: a key moved to
/// face `face`.
fn moved_key(key: u32, face: u32) -> u32 {
    face | (key & OVER_PICTURE)
}

/// The stage number the faces the builder made are tagged with (`CourseImage::tag_made`): no
/// stage has it.
pub const MADE_STAGE: u32 = 0;

/// A face's place in a stage's own course file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Origin {
    /// The stage's number.
    pub stage: u32,
    /// The face's number in the stage's course file.
    pub face: u32,
    /// The face's own picture byte in that file (`face[1]`): the course names textures of its one
    /// table, so what a joins file names a face by is kept here.
    pub kind: u8,
}

/// A course packed for the loader: the parts a course file is taken apart into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    /// The header, with the counts set.
    pub header: [u8; HEADER],
    /// The cell records, the last one ending the list.
    pub records: Vec<u8>,
    /// The faces.
    pub faces: Vec<u8>,
    /// The points.
    pub points: Vec<u8>,
    /// Where each of the faces came from (`CourseImage::origin`), in the packed order.
    pub origins: Vec<Option<Origin>>,
    /// The faces' own picture corners (`CourseImage::pictures`), by their packed numbers, rising.
    pub pictures: Vec<(u32, PictureCorners)>,
}

impl Packed {
    /// The parts as one course file.
    pub fn file(&self) -> Vec<u8> {
        let mut file = Vec::with_capacity(
            self.header.len() + self.records.len() + self.faces.len() + self.points.len(),
        );
        file.extend_from_slice(&self.header);
        file.extend_from_slice(&self.records);
        file.extend_from_slice(&self.faces);
        file.extend_from_slice(&self.points);
        file
    }
}

impl CourseImage {
    /// The lists of a course file (the counts in its header say how many of each). Refused: a file
    /// shorter than its counts, or a face naming a point that is not there.
    pub fn parse(file: &[u8]) -> Result<Self, BuildError> {
        if file.len() < HEADER {
            return Err(BuildError::new("a course file shorter than its header"));
        }
        // The sizes are worked out in 64 bits: in a program (32-bit addresses) counts that are
        // too large would wrap and slice out of range instead of being refused.
        let (records, faces, points) = (
            u64::from(dword(file, 4)),
            u64::from(dword(file, 8)),
            u64::from(dword(file, 12)),
        );
        let faces_at = HEADER as u64 + records * RECORD as u64;
        let points_at = faces_at + faces * FACE as u64;
        let end = points_at + points * POINT as u64;
        if (file.len() as u64) < end {
            return Err(BuildError::new(format!(
                "a course file of {} bytes holds fewer than its counts ({end} bytes)",
                file.len()
            )));
        }
        // The file holds `end` bytes, so every place is an address of it.
        let (faces_at, points_at, end) = (faces_at as usize, points_at as usize, end as usize);
        let mut header = [0; HEADER];
        header.copy_from_slice(&file[..HEADER]);
        let faces_list: Vec<FaceBytes> = file[faces_at..points_at].as_chunks::<FACE>().0.to_vec();
        let points_list: Vec<Point> = file[points_at..end]
            .as_chunks::<POINT>()
            .0
            .iter()
            .map(|c| [dword(c, 0) as i32, dword(c, 4) as i32, dword(c, 8) as i32])
            .collect();
        for (n, face) in faces_list.iter().enumerate() {
            // A geometry face names four corners, any other face its place.
            let corners = if is_geometry(face) { 4 } else { 1 };
            if (0..corners).any(|k| dword(face, 4 + 4 * k) as usize >= points_list.len()) {
                return Err(BuildError::new(format!(
                    "face {n} names a point that is not there"
                )));
            }
        }
        Ok(Self {
            header,
            points: points_list,
            faces: faces_list,
            origin: Vec::new(),
            pictures: Default::default(),
        })
    }

    /// Notes that every face is the face of that number in the course file of stage `stage`.
    pub fn tag_origin(&mut self, stage: u32) {
        self.origin = (0..self.faces.len() as u32)
            .map(|face| {
                Some(Origin {
                    stage,
                    face,
                    kind: self.faces[face as usize][1],
                })
            })
            .collect();
    }

    /// Notes that every face that came from no stage's file was made by the builder, as face
    /// number `face` of "stage" `MADE_STAGE` (its number in the course as the builder left it,
    /// which the join editor reads back to find a face it names again).
    pub fn tag_made(&mut self) {
        self.origin.resize(self.faces.len(), None);
        for (n, o) in self.origin.iter_mut().enumerate() {
            if o.is_none() {
                *o = Some(Origin {
                    stage: MADE_STAGE,
                    face: n as u32,
                    kind: 0,
                });
            }
        }
    }

    /// The number of the face that came from face `face` of stage `stage`'s file, if it is still
    /// there.
    pub fn face_from(&self, stage: u32, face: u32) -> Option<usize> {
        self.origin
            .iter()
            .position(|o| o.is_some_and(|o| (o.stage, o.face) == (stage, face)))
    }

    /// A face's point `k`.
    pub fn corner(&self, face: &FaceBytes, k: usize) -> Point {
        self.points[dword(face, 4 + 4 * k) as usize]
    }

    /// The route of the markers of kind `kind` (`CHAIN`, `CHAIN_BACK`) as the game's load follows
    /// it: from the first of them with the start mark's check byte, each the next the last names,
    /// until a link names no marker of the kind or one already met. Empty when none has the mark.
    pub fn route_of(&self, kind: u8) -> Vec<usize> {
        let Some(first) = self
            .faces
            .iter()
            .position(|f| is_marker(f, kind) && f[0x26] == START_MARK)
        else {
            return Vec::new();
        };
        let mut out = vec![first];
        let mut seen = vec![false; self.faces.len()];
        seen[first] = true;
        loop {
            let next = dword(&self.faces[out[out.len() - 1]], 0x0C) as usize;
            if next >= self.faces.len() || !is_marker(&self.faces[next], kind) || seen[next] {
                return out;
            }
            seen[next] = true;
            out.push(next);
        }
    }

    /// The route chain's faces in order: from the route's first marker along the next links. The
    /// first marker is the one whose check byte is 1 (the start mark); a route cut at its start
    /// line (`cut_route`) has none before its first timed line, and begins at the one marker
    /// with a timed line's check byte (2) that no marker links to. The route ends at a link that
    /// leaves the chain, or that goes back to the marker just before (how some stages' last
    /// checkpoint is linked). Refused: no start, or a link that loops further back.
    pub fn chain(&self) -> Result<Vec<usize>, BuildError> {
        let start = match self.cut_start() {
            Some(start) => start,
            None => self
                .faces
                .iter()
                .position(|f| is_marker(f, CHAIN) && f[0x26] == START_MARK)
                .ok_or_else(|| BuildError::new("a course with no route start"))?,
        };
        let mut out = vec![start];
        let mut seen = vec![false; self.faces.len()];
        seen[start] = true;
        let mut at = start;
        loop {
            let next = dword(&self.faces[at], 0x0C) as usize;
            if next >= self.faces.len() || !is_marker(&self.faces[next], CHAIN) {
                break;
            }
            if seen[next] {
                if out.len() >= 2 && out[out.len() - 2] == next {
                    break;
                }
                return Err(BuildError::new("a route that loops"));
            }
            seen[next] = true;
            out.push(next);
            at = next;
        }
        Ok(out)
    }

    /// The first marker of a route that was cut at its start line: the one chain marker with a
    /// timed line's check byte that no chain marker links to, where the marker with the start
    /// mark's check byte (if any is left: a stage may flag its last checkpoint so too) is not
    /// the head of a chain itself.
    fn cut_start(&self) -> Option<usize> {
        let mut linked = vec![false; self.faces.len()];
        for face in self.faces.iter().filter(|f| is_marker(f, CHAIN)) {
            if let Some(to) = linked.get_mut(dword(face, 0x0C) as usize) {
                *to = true;
            }
        }
        let head = |check: u8| {
            let mut heads = (0..self.faces.len()).filter(|&n| {
                let face = &self.faces[n];
                is_marker(face, CHAIN) && face[0x26] == check && !linked[n]
            });
            (heads.next(), heads.next())
        };
        match (head(START_MARK), head(TIMED_LINE)) {
            ((None, _), (Some(line), None)) => Some(line),
            _ => None,
        }
    }

    /// Cuts the route `chain` (as `chain` gave it) down to its checkpoints `keep`: the markers
    /// before and after are taken out of the course, so the route begins and ends there for
    /// everything that reads it after. A route cut at its start must begin at a timed line
    /// (`chain` finds it by that). Returns the places of the markers taken out, in metres.
    pub fn cut_route(&mut self, chain: &[usize], keep: std::ops::Range<usize>) -> Vec<(f64, f64)> {
        let unit = f64::from(UNIT);
        let mut gone = vec![false; self.faces.len()];
        let mut places = Vec::new();
        for (k, &marker) in chain.iter().enumerate() {
            if !keep.contains(&k) {
                gone[marker] = true;
                let p = self.marker_place(marker);
                places.push((f64::from(p[0]) / unit, f64::from(p[2]) / unit));
            }
        }
        self.retain_faces(|n, _| !gone[n]);
        places
    }

    /// The place of a marker (its point).
    pub fn marker_place(&self, face: usize) -> Point {
        self.corner(&self.faces[face], 0)
    }

    /// Moves the course: turned by `quarter_turns` about the origin, then moved by whole cells
    /// (`cells_x`, `cells_z`) and by `up` units. The objects' yaw bytes and offsets turn with it.
    /// The header's saved view is not moved.
    pub fn transform(&mut self, quarter_turns: u32, cells_x: i32, cells_z: i32, up: i32) {
        let turns = quarter_turns % 4;
        let (dx, dz) = (cells_x * CELL_UNITS * UNIT, cells_z * CELL_UNITS * UNIT);
        for p in &mut self.points {
            let (x, z) = turn(p[0], p[2], turns);
            *p = [
                x.wrapping_add(dx),
                p[1].wrapping_add(up * UNIT),
                z.wrapping_add(dz),
            ];
        }
        if turns == 0 {
            return;
        }
        for face in &mut self.faces {
            if is_object(face) {
                face[8] = face[8].wrapping_add(64u8.wrapping_mul(turns as u8));
                let (x, z) = turn(dword(face, 0x30) as i32, dword(face, 0x38) as i32, turns);
                set_dword(face, 0x30, x as u32);
                set_dword(face, 0x38, z as u32);
            }
        }
    }

    /// Makes the walls of the course not solid (the wall bits of the faces' switches cleared);
    /// how many faces had them. A wall is met between two faces a probe moves between, and which
    /// of two overlapping faces the ground search finds first depends on the way it runs: a
    /// stage turned by a quarter turn or more finds the other, and its walls stop the car where
    /// there is none.
    pub fn clear_walls(&mut self) -> usize {
        let mut cleared = 0;
        for face in self.faces.iter_mut().filter(|f| is_geometry(f)) {
            let word = switches(face);
            if word & WALL_BITS != 0 {
                face[2..4].copy_from_slice(&(word & !WALL_BITS).to_le_bytes());
                cleared += 1;
            }
        }
        cleared
    }

    /// Turns the course to run the other way, as the stage's own backwards run does: the route
    /// markers' kinds swapped (the backwards route is the one the builder follows, the forwards
    /// one is kept as the other direction's) and the faces that belong to one direction only
    /// (`WAY_BITS` of their flags) given to the other.
    pub fn reverse_direction(&mut self) {
        for face in &mut self.faces {
            if is_marker(face, CHAIN) {
                face[1] = CHAIN_BACK;
            } else if is_marker(face, CHAIN_BACK) {
                face[1] = CHAIN;
            }
            let way = (face[0x25] & WAY_BITS) >> 1;
            if way == 1 || way == 2 {
                face[0x25] = (face[0x25] & !WAY_BITS) | ((way ^ 3) << 1);
            }
        }
    }

    /// Keeps the faces `keep` is true of, in order, and numbers the rest anew: the chain links and
    /// the named ground faces follow.
    pub fn retain_faces(&mut self, keep: impl Fn(usize, &FaceBytes) -> bool) {
        let mut map = vec![None; self.faces.len()];
        let mut kept = Vec::with_capacity(self.faces.len());
        let mut origin = Vec::with_capacity(self.faces.len());
        for (n, face) in self.faces.iter().enumerate() {
            if keep(n, face) {
                map[n] = Some(kept.len() as u32);
                kept.push(*face);
                origin.push(self.origin.get(n).copied().flatten());
            }
        }
        remap_links(&mut kept, &map);
        self.faces = kept;
        self.origin = origin;
        self.pictures = std::mem::take(&mut self.pictures)
            .into_iter()
            .filter_map(|(key, corners)| {
                let face = map.get((key & !OVER_PICTURE) as usize).copied().flatten()?;
                Some((moved_key(key, face), corners))
            })
            .collect();
    }

    /// The lists as a course file that keeps the cell records `records` as they are (the faces and
    /// points are written in their order, whatever it is): for a course whose numbers are kept, not
    /// one made for the loader (`pack`).
    pub fn file_keeping(&self, records: &[u8]) -> Vec<u8> {
        let mut header = self.header;
        set_dword(&mut header, 4, (records.len() / RECORD) as u32);
        set_dword(&mut header, 8, self.faces.len() as u32);
        set_dword(&mut header, 12, self.points.len() as u32);
        let mut file = Vec::with_capacity(
            HEADER + records.len() + self.faces.len() * FACE + self.points.len() * POINT,
        );
        file.extend_from_slice(&header);
        file.extend_from_slice(records);
        file.extend(self.faces.iter().flatten());
        for p in &self.points {
            for v in p {
                file.extend_from_slice(&v.to_le_bytes());
            }
        }
        file
    }

    /// Packs the lists: faces grouped by the cell of their first corner, points by their own
    /// cell, each cell's runs in a record. Refused: more cells than a record list holds (a face
    /// list past the loader's room is the caller's to check).
    pub fn pack(&self) -> Packed {
        let face_keys: Vec<u32> = self
            .faces
            .iter()
            .map(|f| {
                let p = self.corner(f, 0);
                cell_key(p[0], p[2])
            })
            .collect();
        let point_keys: Vec<u32> = self.points.iter().map(|p| cell_key(p[0], p[2])).collect();
        let (face_order, face_runs) = group(&face_keys);
        let (point_order, point_runs) = group(&point_keys);
        let mut face_map = vec![None; self.faces.len()];
        for (new, &old) in face_order.iter().enumerate() {
            face_map[old] = Some(new as u32);
        }
        let mut point_map = vec![0u32; self.points.len()];
        for (new, &old) in point_order.iter().enumerate() {
            point_map[old] = new as u32;
        }
        let mut faces: Vec<FaceBytes> = face_order.iter().map(|&old| self.faces[old]).collect();
        for face in &mut faces {
            if face[0] < 0x10 {
                for at in [4, 8, 12, 16] {
                    let p = dword(face, at) as usize;
                    // A triangle's fourth corner repeats the third or is a stray number: kept
                    // when it names no point.
                    if p < point_map.len() {
                        set_dword(face, at, point_map[p]);
                    }
                }
            } else {
                let p = dword(face, 4) as usize;
                set_dword(face, 4, point_map[p]);
            }
        }
        remap_links(&mut faces, &face_map);
        // The cells, in the order their first face or point was met.
        let mut keys: Vec<u32> = Vec::new();
        let mut seen = HashMap::new();
        for k in face_runs.iter().chain(point_runs.iter()).map(|(k, _)| *k) {
            seen.entry(k).or_insert_with(|| {
                keys.push(k);
            });
        }
        let face_at: HashMap<u32, (u32, u32)> = face_runs
            .iter()
            .map(|&(k, (first, len))| (k, (first as u32, (first + len - 1) as u32)))
            .collect();
        let point_at: HashMap<u32, (u32, u32)> = point_runs
            .iter()
            .map(|&(k, (first, len))| (k, (first as u32, (first + len - 1) as u32)))
            .collect();
        let mut records = Vec::with_capacity((keys.len() + 1) * RECORD);
        for k in &keys {
            let (f0, f1) = face_at.get(k).copied().unwrap_or((NONE, NONE));
            let (p0, p1) = point_at.get(k).copied().unwrap_or((NONE, NONE));
            for v in [*k, 0, f0, f1, p0, p1, 0, 0] {
                records.extend_from_slice(&v.to_le_bytes());
            }
        }
        for v in [NONE, 0, NONE, NONE, NONE, NONE, 0, 0] {
            records.extend_from_slice(&v.to_le_bytes());
        }
        let mut header = self.header;
        set_dword(&mut header, 4, (records.len() / RECORD) as u32);
        set_dword(&mut header, 8, faces.len() as u32);
        set_dword(&mut header, 12, self.points.len() as u32);
        Packed {
            header,
            records,
            faces: faces.iter().flatten().copied().collect(),
            points: point_order
                .iter()
                .flat_map(|&old| self.points[old].iter().flat_map(|v| v.to_le_bytes()))
                .collect(),
            origins: face_order
                .iter()
                .map(|&old| self.origin.get(old).copied().flatten())
                .collect(),
            pictures: {
                let mut pictures: Vec<(u32, PictureCorners)> = self
                    .pictures
                    .iter()
                    .filter_map(|(&key, &corners)| {
                        let at = face_map
                            .get((key & !OVER_PICTURE) as usize)
                            .copied()
                            .flatten()?;
                        Some((moved_key(key, at), corners))
                    })
                    .collect();
                pictures.sort_unstable_by_key(|p| p.0);
                pictures
            },
        }
    }
}

/// How many checkpoints along its chain a checkpoint whose ground face is gone looks for one
/// that still names its own.
const NAMED_REACH: usize = 16;

/// The new numbers of the faces a chain marker links to and the ground face a marker names. A
/// checkpoint whose ground face is gone (the last one of a route cut at its line: its face lay
/// across the line) names the ground face of the nearest checkpoint along its chain that still
/// has one (within `NAMED_REACH`), not a face somewhere else on the course.
fn remap_links(faces: &mut [FaceBytes], map: &[Option<u32>]) {
    let count = map.len();
    let mut lost: Vec<usize> = Vec::new();
    for (n, face) in faces.iter_mut().enumerate() {
        if face[0] != MARKER {
            continue;
        }
        let chained = is_chain_kind(face[1]);
        if chained {
            let next = dword(face, 0x0C) as usize;
            if next < count {
                // A link to a face that is gone leaves the chain: a number no face has.
                set_dword(face, 0x0C, map[next].unwrap_or(NONE));
            }
        }
        let named = dword(face, 0x3C) as usize;
        if named < count {
            set_dword(face, 0x3C, map[named].unwrap_or(0));
            if chained && map[named].is_none() {
                lost.push(n);
            }
        }
    }
    if lost.is_empty() {
        return;
    }
    let is_lost: HashSet<usize> = lost.iter().copied().collect();
    let next_of = |faces: &[FaceBytes], n: usize| {
        let next = dword(&faces[n], 0x0C) as usize;
        (next < faces.len() && faces[next][0] == MARKER && faces[next][1] == faces[n][1])
            .then_some(next)
    };
    let mut before: HashMap<usize, usize> = HashMap::default();
    for n in 0..faces.len() {
        if faces[n][0] == MARKER
            && is_chain_kind(faces[n][1])
            && let Some(next) = next_of(faces, n)
        {
            before.insert(next, n);
        }
    }
    for &n in &lost {
        let (mut ahead, mut behind) = (Some(n), Some(n));
        let mut found = None;
        for _ in 0..NAMED_REACH {
            ahead = ahead.and_then(|at| next_of(faces, at));
            behind = behind.and_then(|at| before.get(&at).copied());
            found = [behind, ahead]
                .into_iter()
                .flatten()
                .find(|at| !is_lost.contains(at));
            if found.is_some() || (ahead.is_none() && behind.is_none()) {
                break;
            }
        }
        if let Some(at) = found {
            let named = dword(&faces[at], 0x3C);
            set_dword(&mut faces[n], 0x3C, named);
        }
    }
}

/// The turn of a place about the origin by `turns` quarter turns.
fn turn(mut x: i32, mut z: i32, turns: u32) -> (i32, i32) {
    for _ in 0..turns {
        (x, z) = (z.wrapping_neg(), x);
    }
    (x, z)
}

/// Rotates a place by `turns` quarter turns about the origin (in units, floats).
pub fn turn_units(x: f64, z: f64, turns: u32) -> (f64, f64) {
    match turns % 4 {
        0 => (x, z),
        1 => (-z, x),
        2 => (-x, -z),
        _ => (z, -x),
    }
}

/// A key's run of items: the key, the run's first position and its length.
type Run = (u32, (usize, usize));

/// The items numbered 0.. grouped by key: their order (each key's items together, the keys in
/// the order first met) and each key's run (first position, length).
fn group(keys: &[u32]) -> (Vec<usize>, Vec<Run>) {
    let mut order_of: HashMap<u32, usize> = HashMap::new();
    let mut lists: Vec<(u32, Vec<usize>)> = Vec::new();
    for (n, &k) in keys.iter().enumerate() {
        let at = *order_of.entry(k).or_insert_with(|| {
            lists.push((k, Vec::new()));
            lists.len() - 1
        });
        lists[at].1.push(n);
    }
    let mut order = Vec::with_capacity(keys.len());
    let mut runs = Vec::with_capacity(lists.len());
    for (k, items) in lists {
        runs.push((k, (order.len(), items.len())));
        order.extend(items);
    }
    (order, runs)
}

/// A stage's course built by hand, for the tests (here and the road builders').
#[cfg(any(test, feature = "test-support"))]
pub mod tests {
    use super::*;

    /// Counts that no file could hold are refused, whatever the width of an address.
    #[test]
    fn counts_larger_than_the_file_are_refused() {
        let mut file = vec![0u8; HEADER];
        for at in [4, 8, 12] {
            set_dword(&mut file, at, u32::MAX);
        }
        assert!(CourseImage::parse(&file).is_err());
    }

    /// A course of a straight route of `n` checkpoints 8 units apart along x from (x0, z0), with a
    /// ground quad under each, and one object marker.
    pub fn straight(n: usize, x0: i32, z0: i32) -> CourseImage {
        let mut image = CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        for i in 0..n {
            let x = (x0 + 8 * i as i32) * UNIT;
            let z = z0 * UNIT;
            let base = image.points.len() as u32;
            image.points.extend([
                [x, 50 * UNIT, z - 4 * UNIT],
                [x + 8 * UNIT, 50 * UNIT, z - 4 * UNIT],
                [x, 50 * UNIT, z + 4 * UNIT],
                [x + 8 * UNIT, 50 * UNIT, z + 4 * UNIT],
            ]);
            let mut quad = [0u8; FACE];
            quad[1] = 3;
            for (k, p) in [base, base + 1, base + 2, base + 3].into_iter().enumerate() {
                set_dword(&mut quad, 4 + 4 * k, p);
            }
            image.faces.push(quad);
        }
        for i in 0..n {
            let mut marker = [0u8; FACE];
            marker[0] = MARKER;
            marker[1] = CHAIN;
            let at = image.points.len() as u32;
            image
                .points
                .push([(x0 + 8 * i as i32) * UNIT, 50 * UNIT, z0 * UNIT]);
            set_dword(&mut marker, 4, at);
            set_dword(&mut marker, 0x0C, (n + i + 1) as u32);
            set_dword(&mut marker, 0x3C, i as u32);
            if i == 0 {
                marker[0x26] = 1;
            }
            if i == 2 || i + 1 == n {
                marker[0x26] = 2;
            }
            image.faces.push(marker);
        }
        let mut tree = [0u8; FACE];
        tree[0] = MARKER;
        tree[1] = 5;
        tree[8] = 10;
        set_dword(&mut tree, 4, 0);
        set_dword(&mut tree, 0x30, (3 * UNIT) as u32);
        set_dword(&mut tree, 0x38, (2 * UNIT) as u32);
        image.faces.push(tree);
        image
    }

    #[test]
    fn a_course_packs_and_parses_back() {
        let image = straight(40, -200, 100);
        let packed = image.pack();
        assert_eq!(dword(&packed.header, 8), image.faces.len() as u32);
        assert_eq!(packed.records.len() % RECORD, 0);
        let again = CourseImage::parse(&packed.file()).unwrap();
        assert_eq!(again.faces.len(), image.faces.len());
        assert_eq!(again.points.len(), image.points.len());
        // The route still runs from its start to its last marker.
        let chain = again.chain().unwrap();
        assert_eq!(chain.len(), 40);
        for pair in chain.windows(2) {
            let (a, b) = (again.marker_place(pair[0]), again.marker_place(pair[1]));
            assert_eq!(b[0] - a[0], 8 * UNIT);
        }
        // Each marker still names its own ground quad: its place is inside the quad's x range.
        for &c in &chain {
            let named = dword(&again.faces[c], 0x3C) as usize;
            let p = again.marker_place(c);
            let q = again.corner(&again.faces[named], 0);
            assert_eq!(q[0], p[0]);
        }
    }

    #[test]
    fn every_face_is_in_the_cell_of_its_first_corner() {
        let packed = straight(200, -500, -300).pack();
        let records: Vec<[u32; 8]> = packed
            .records
            .as_chunks::<RECORD>()
            .0
            .iter()
            .map(|r| std::array::from_fn(|k| dword(r, 4 * k)))
            .collect();
        let mut keys = std::collections::HashSet::new();
        for r in &records[..records.len() - 1] {
            assert!(keys.insert(r[0]), "one record for a key");
            if r[2] == NONE {
                continue;
            }
            for n in r[2]..=r[3] {
                let at = n as usize * FACE;
                let p = dword(&packed.faces[at..at + FACE], 4) as usize * POINT;
                let (x, z) = (
                    dword(&packed.points, p) as i32,
                    dword(&packed.points, p + 8) as i32,
                );
                assert_eq!(cell_key(x, z), r[0]);
            }
        }
    }

    #[test]
    fn a_move_by_cells_and_a_turn_keep_the_shape() {
        let mut image = straight(10, 0, 0);
        let before = image.points.clone();
        image.transform(1, 5, -3, 7);
        for (a, b) in before.iter().zip(&image.points) {
            // One quarter turn: (x, z) becomes (-z, x), then the move.
            assert_eq!(b[0], -a[2] + 5 * 32 * UNIT);
            assert_eq!(b[2], a[0] - 3 * 32 * UNIT);
            assert_eq!(b[1], a[1] + 7 * UNIT);
        }
        let tree = image.faces.last().unwrap();
        assert_eq!(tree[8], 10 + 64);
        assert_eq!(dword(tree, 0x30) as i32, -2 * UNIT);
        assert_eq!(dword(tree, 0x38) as i32, 3 * UNIT);
        let mut four = straight(3, 0, 0);
        let kept = four.clone();
        four.transform(4, 0, 0, 0);
        assert_eq!(four, kept);
    }

    #[test]
    fn walls_are_made_not_solid() {
        let mut image = straight(4, 0, 0);
        let word = |image: &CourseImage, n: usize| switches(&image.faces[n]);
        image.faces[0][2] = 0xC2;
        image.faces[0][3] = 0x0C;
        image.faces[1][3] = 0x04;
        image.faces[2][2] = 0x80;
        assert_eq!(image.clear_walls(), 2);
        assert_eq!(word(&image, 0), 0x00C2);
        assert_eq!(word(&image, 1), 0);
        assert_eq!(word(&image, 2), 0x80);
        assert_eq!(image.clear_walls(), 0);
    }

    #[test]
    fn the_slots_borrowed_from_car_blocks_belong_to_blocks_no_connected_race_holds() {
        for slot in EXTRA_SLOTS.iter().cloned().flatten() {
            if let Some(block) = car_block_of(slot) {
                assert!(block >= MOST_CARS, "{slot:#x} is in block {block}");
                // Only the whole-object slot of a block loads an object of its own.
                assert_eq!((slot - CAR_BLOCK_FIRST) % CAR_BLOCK_SLOTS, 0xB);
            }
        }
        assert!(check_cars(MOST_CARS).is_ok());
        assert!(check_cars(MOST_CARS + 1).is_err());
    }

    #[test]
    fn dropped_faces_are_left_out_and_the_links_follow() {
        let mut image = straight(6, 0, 0);
        // Leaves out the quads of the first two checkpoints and the tree.
        let dropped: Vec<FaceBytes> = vec![image.faces[0], image.faces[1]];
        image.retain_faces(|_, f| !dropped.contains(f) && !is_object(f));
        assert_eq!(image.faces.len(), 6 - 2 + 6);
        let chain = image.chain().unwrap();
        assert_eq!(chain.len(), 6);
        // Checkpoint 3 named quad 3, now number 1.
        assert_eq!(dword(&image.faces[chain[3]], 0x3C), 1);
        // A checkpoint whose quad went names the quad of the nearest one that kept its own.
        assert_eq!(dword(&image.faces[chain[0]], 0x3C), 0);
        assert_eq!(dword(&image.faces[chain[1]], 0x3C), 0);
    }

    #[test]
    fn the_last_checkpoint_whose_quad_went_names_the_quad_of_the_one_before() {
        let mut image = straight(6, 0, 0);
        let last = image.faces[5];
        image.retain_faces(|_, f| *f != last);
        let chain = image.chain().unwrap();
        assert_eq!(dword(&image.faces[chain[5]], 0x3C), 4);
        assert_eq!(dword(&image.faces[chain[4]], 0x3C), 4);
    }

    #[test]
    fn a_last_checkpoint_linked_back_to_the_one_before_ends_the_route() {
        let mut image = straight(6, 0, 0);
        let chain = image.chain().unwrap();
        let (last, before) = (chain[5], chain[4]);
        set_dword(&mut image.faces[last], 0x0C, before as u32);
        assert_eq!(image.chain().unwrap(), chain);
        // A link further back is a loop.
        set_dword(&mut image.faces[last], 0x0C, chain[1] as u32);
        assert!(image.chain().is_err());
    }

    #[test]
    fn a_route_cut_at_its_timed_lines_begins_and_ends_there() {
        // Checkpoint 0 is the start mark, 2 and the last are timed lines; one more in between.
        let mut image = straight(12, 0, 0);
        let chain = image.chain().unwrap();
        image.faces[chain[9]][0x26] = TIMED_LINE;
        let place = |image: &CourseImage, marker: usize| image.marker_place(marker);
        let (line, split) = (place(&image, chain[2]), place(&image, chain[9]));
        let faces = image.faces.len();
        let left_out = image.cut_route(&chain, 2..10);
        assert_eq!(left_out.len(), 4);
        assert_eq!(image.faces.len(), faces - 4);
        let cut = image.chain().unwrap();
        assert_eq!(cut.len(), 8);
        assert_eq!(place(&image, cut[0]), line);
        assert_eq!(place(&image, cut[7]), split);
        assert_eq!(image.faces[cut[0]][0x26], TIMED_LINE);
        // Each marker still names the ground face under it.
        assert_eq!(dword(&image.faces[cut[0]], 0x3C), 2);
        // A route cut at its end alone still begins at its start mark.
        let mut image = straight(12, 0, 0);
        let chain = image.chain().unwrap();
        image.cut_route(&chain, 0..6);
        assert_eq!(image.chain().unwrap(), chain[..6]);
    }

    #[test]
    fn a_course_with_no_start_or_too_short_a_file_is_refused() {
        let mut image = straight(4, 0, 0);
        let start = image.chain().unwrap()[0];
        image.faces[start][0x26] = 0;
        assert!(image.chain().is_err());
        let packed = straight(4, 0, 0).pack();
        assert!(CourseImage::parse(&packed.file()[..0x200]).is_err());
        assert!(CourseImage::parse(&[0; 10]).is_err());
    }
}
