//! A stage's course file (the header, the 32-byte cell records, the 64-byte faces and the 12-byte
//! points) taken into plain lists and packed again with its cell records.
//!
//! A face belongs to the cell of its first corner and a point to its own cell; a cell's faces are
//! consecutive numbers. Packing groups them so, and numbers the faces and points anew; the route's
//! markers (the next link of a chain marker, the ground face each marker names) follow.

use super::EditError;
use crate::race::extended_course::{self, Extras, FacePicture, PictureCorners};
use crate::race::faces::{BYTE_TEXTURES, HIGH_TEXTURES_AT, second_texture_of, texture_of};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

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
/// The bits a point's coordinate is shifted down by to find its cell.
const CELL_SHIFT: u32 = 21;
/// A cell record's number that has none of a kind of thing.
const NONE: u32 = u32::MAX;

/// A marker's first byte.
pub const MARKER: u8 = 0xFF;
/// The object markers' second bytes are `FIRST_OBJECT ..= LAST_OBJECT`.
pub const FIRST_OBJECT: u8 = 2;
pub const LAST_OBJECT: u8 = 0x37;
/// The second replay camera set's marker.
pub const CAMERA_SECOND: u8 = 0x38;
/// A lamp's marker.
pub const LAMP: u8 = 0x3B;
/// The first replay camera set's marker.
pub const CAMERA_FIRST: u8 = 0x3C;
/// A route marker running against the stage.
pub const CHAIN_BACK: u8 = 0x3D;
/// A route marker running with the stage.
pub const CHAIN: u8 = 0x3E;
/// A sound spot's marker.
pub const SOUND: u8 = 0x3F;
/// The first byte of a face below which it is a drawn face.
pub const DRAWN_BELOW: u8 = 0x10;

/// A face's bytes.
pub type FaceBytes = [u8; FACE];

/// A scene point: x, y and z in 16.16.
pub type Point = [i32; 3];

/// How far apart two places are, squared. (Two places at opposite ends of the course are so far
/// apart that the square is past an `i64`.)
pub fn distance_squared(a: Point, b: Point) -> i128 {
    (0..3)
        .map(|k| {
            let d = i128::from(a[k]) - i128::from(b[k]);
            d * d
        })
        .sum()
}

/// The dword at `at`.
pub fn dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

pub(super) fn set_dword(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// The cell key of a place: the cell row (z) in the high eleven bits and the column (x) in the low.
pub fn cell_key(x: i32, z: i32) -> u32 {
    (((z >> CELL_SHIFT) as u32 & 0x7FF) << 11) | ((x >> CELL_SHIFT) as u32 & 0x7FF)
}

/// Whether a face of this kind (its first byte) is drawn, a triangle or a quad, not a marker: only
/// such a face has corners, edges and ground.
pub fn is_drawn_kind(kind: u8) -> bool {
    kind < DRAWN_BELOW
}

/// Whether a face is drawn (a triangle or quad), not a marker.
pub fn is_drawn(face: &FaceBytes) -> bool {
    is_drawn_kind(face[0])
}

/// A face's switches word.
pub fn switches(face: &FaceBytes) -> u16 {
    u16::from_le_bytes([face[2], face[3]])
}

/// Whether a face is a marker of `kind`.
pub fn is_marker(face: &FaceBytes, kind: u8) -> bool {
    face[0] == MARKER && face[1] == kind
}

/// `set_dword` for the tests of other modules.
#[cfg(test)]
pub(crate) fn set_dword_for_tests(bytes: &mut [u8], at: usize, value: u32) {
    set_dword(bytes, at, value);
}

/// A course file in lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseImage {
    /// The header's bytes.
    pub header: [u8; HEADER],
    pub points: Vec<Point>,
    pub faces: Vec<FaceBytes>,
    /// The faces (by their place in `faces`) that carry picture corners of their own (see
    /// `extended_course::FacePicture`; a key with `extended_course::OVER_PICTURE` holds the corners
    /// of the face's picture over its own). They go with their faces through `retain_faces` and every
    /// packing, and a course with any is saved in the extended format.
    pub pictures: BTreeMap<u32, PictureCorners>,
}

impl CourseImage {
    /// The bytes the image holds: its header, faces, points and the faces' own picture corners
    /// (each kept with its key).
    pub fn bytes(&self) -> usize {
        HEADER
            + self.faces.len() * FACE
            + self.points.len() * std::mem::size_of::<Point>()
            + self.pictures.len() * (4 + std::mem::size_of::<PictureCorners>())
    }

    /// Where a course file's faces and points begin and where its points end (the counts in its
    /// header say how many of each). Refused: a file shorter than its header or its counts.
    fn lists_at(file: &[u8]) -> Result<(usize, usize, usize), EditError> {
        if file.len() < HEADER {
            return Err(EditError::new("a course file shorter than its header"));
        }
        let (records, faces, points) = (
            dword(file, 4) as usize,
            dword(file, 8) as usize,
            dword(file, 12) as usize,
        );
        let faces_at = records
            .checked_mul(RECORD)
            .and_then(|n| n.checked_add(HEADER));
        let points_at = faces_at.and_then(|at| faces.checked_mul(FACE)?.checked_add(at));
        let end = points_at.and_then(|at| points.checked_mul(POINT)?.checked_add(at));
        let (Some(faces_at), Some(points_at), Some(end)) = (faces_at, points_at, end) else {
            return Err(EditError::new("a course file's counts are too large"));
        };
        if file.len() < end {
            return Err(EditError::new(format!(
                "a course file of {} bytes holds fewer than its counts ({end} bytes)",
                file.len()
            )));
        }
        Ok((faces_at, points_at, end))
    }

    /// The face records of a course file of either format, as the file has them: what the records
    /// themselves say is read, not whether the points they name are there (`parse` checks that).
    /// Refused: a file shorter than its counts, and a container that is not one.
    pub fn face_records(file: &[u8]) -> Result<Vec<FaceBytes>, EditError> {
        let parts = extended_course::split(file).map_err(|e| EditError::new(e.0))?;
        let (faces_at, points_at, _) = Self::lists_at(parts.course)?;
        Ok(parts.course[faces_at..points_at]
            .as_chunks::<FACE>()
            .0
            .to_vec())
    }

    /// The face records in the bytes of a plain course file, to be changed in their place.
    pub fn faces_in(file: &mut [u8]) -> Result<&mut [FaceBytes], EditError> {
        let (faces_at, points_at, _) = Self::lists_at(file)?;
        Ok(file[faces_at..points_at].as_chunks_mut::<FACE>().0)
    }

    /// The lists of a course file (the counts in its header say how many of each). Refused: a file
    /// shorter than its counts, or a face naming a point that is not there.
    pub fn parse(file: &[u8]) -> Result<Self, EditError> {
        let (faces_at, points_at, end) = Self::lists_at(file)?;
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
            // A drawn face names four corners, any other face its place.
            let corners = if is_drawn(face) { 4 } else { 1 };
            let names_missing = (0..corners).any(|k| {
                let p = dword(face, 4 + 4 * k) as usize;
                // A triangle's fourth corner repeats the third or is a stray number.
                p >= points_list.len() && !(k == 3 && is_drawn(face))
            });
            if names_missing {
                return Err(EditError::new(format!(
                    "face {n} names a point that is not there"
                )));
            }
        }
        Ok(Self {
            header,
            points: points_list,
            faces: faces_list,
            pictures: BTreeMap::new(),
        })
    }

    /// The lists of a course file of either format: the plain one (its drawn faces' high texture
    /// bits, which it does not have, cleared) or the extended container, with what it adds (the textures
    /// past the first 256 and their pictures; nothing in a plain file). The faces' own picture corners
    /// are in the image (`pictures`), not in the extras. Refused as `parse`, and a container that is not
    /// one.
    pub fn parse_file(file: &[u8]) -> Result<(Self, Extras), EditError> {
        let mut parts = extended_course::split(file).map_err(|e| EditError::new(e.0))?;
        let mut image = Self::parse(parts.course)?;
        image.pictures = std::mem::take(&mut parts.extras.face_pictures)
            .into_iter()
            .map(|p| (p.face, p.corners))
            .collect();
        if !parts.extended {
            for face in &mut image.faces {
                if is_drawn(face) {
                    face[HIGH_TEXTURES_AT] = 0;
                }
            }
        }
        Ok((image, parts.extras))
    }

    /// How many textures the drawn faces name: one more than the highest number.
    pub fn textures_used(&self) -> usize {
        self.faces
            .iter()
            .filter(|face| is_drawn(face))
            .map(|face| usize::from(texture_of(face).max(second_texture_of(face))) + 1)
            .max()
            .unwrap_or(0)
    }

    /// The file that holds the course: the plain format when the textures fit a byte, else the
    /// extended container with `extras` cut to the textures the faces use (and the frames of their
    /// animations; `extras` must reach them).
    pub fn to_file(&self, extras: &Extras) -> Result<Vec<u8>, EditError> {
        let packed = self.pack_mapped();
        let extras = self.carrying_pictures(extras, |face| Some(packed.faces[face as usize]));
        Self::wrapped(packed.file, self.textures_used(), &extras, false)
    }

    /// Gives a face its own picture corners, or takes them away (`None`). Refused: a face that is
    /// not there or not drawn.
    pub fn set_picture(
        &mut self,
        face: usize,
        corners: Option<PictureCorners>,
    ) -> Result<(), EditError> {
        if !self.faces.get(face).is_some_and(is_drawn) {
            return Err(EditError::new(format!(
                "face {face} is not a drawn face: it cannot have picture corners"
            )));
        }
        match corners {
            Some(corners) => self.pictures.insert(face as u32, corners),
            None => self.pictures.remove(&(face as u32)),
        };
        Ok(())
    }

    /// `extras` with the faces' own picture corners put in, each face numbered as `number` says
    /// (a face it gives none, a face gone, has its corners left out): what a file is written with.
    /// The image's are the only ones written: picture corners `extras` held (of the course they were
    /// read with, whose faces are not these) are dropped.
    pub(super) fn carrying_pictures<'a>(
        &self,
        extras: &'a Extras,
        number: impl Fn(u32) -> Option<u32>,
    ) -> Cow<'a, Extras> {
        if self.pictures.is_empty() && extras.face_pictures.is_empty() {
            return Cow::Borrowed(extras);
        }
        let mut with = extras.clone();
        with.face_pictures = self
            .pictures
            .iter()
            .filter_map(|(&key, &corners)| {
                Some(FacePicture {
                    face: number(extended_course::picture_face(key))?
                        | (key & extended_course::OVER_PICTURE),
                    corners,
                })
            })
            .collect();
        with.face_pictures.sort_unstable_by_key(|p| p.face);
        Cow::Owned(with)
    }

    /// The plain course file `plain`, whose faces name `used` textures, in the format they need:
    /// the extended container with `extras` (all of them with `carry_table`, else those up to the
    /// highest used) when they do not fit a byte or the table is to be carried.
    pub(super) fn wrapped(
        plain: Vec<u8>,
        used: usize,
        extras: &Extras,
        carry_table: bool,
    ) -> Result<Vec<u8>, EditError> {
        let needed = used.saturating_sub(BYTE_TEXTURES);
        if !super::format_reasons::needs_extended(used, extras)
            && (!carry_table || extras.textures.is_empty())
        {
            return Ok(plain);
        }
        if extras.textures.len() < needed {
            return Err(EditError::new(format!(
                "the faces or the lines use texture {}, but the stage lists the kinds of only {} texture(s) past the first {BYTE_TEXTURES}",
                used - 1,
                extras.textures.len()
            )));
        }
        let kept;
        let carried = if carry_table {
            extras
        } else {
            kept = extras.first(extras.reach(used));
            &kept
        };
        extended_course::join(&plain, carried).map_err(|e| EditError::new(e.0))
    }

    /// A face's point `k`, if the face names one that is there.
    pub fn corner(&self, face: &FaceBytes, k: usize) -> Option<Point> {
        self.points.get(dword(face, 4 + 4 * k) as usize).copied()
    }

    /// The numbers of a drawn face's corner points: three for a triangle (its fourth names the third
    /// or nothing), four for a quad, in the corners' order.
    pub fn corner_numbers(&self, face: &FaceBytes) -> Vec<u32> {
        self.corner_numbers_iter(face).collect()
    }

    /// `corner_numbers` without making a list: the course's faces are many, and a question that
    /// looks at all of them is not to make one list for each.
    pub fn corner_numbers_iter(&self, face: &FaceBytes) -> impl Iterator<Item = u32> + '_ {
        let named = |k: usize| dword(face, 4 + 4 * k);
        let count = if named(3) == named(2) || named(3) as usize >= self.points.len() {
            3
        } else {
            4
        };
        let words: [u32; 4] = std::array::from_fn(named);
        words
            .into_iter()
            .take(count)
            .filter(|&p| (p as usize) < self.points.len())
    }

    /// Whether a drawn face names, among the corners it has (three for a triangle, four for a
    /// quad), a point the course does not have: `corner_numbers` then gives fewer than the face
    /// has.
    pub fn has_missing_corner(&self, face: &FaceBytes) -> bool {
        let named = |k: usize| dword(face, 4 + 4 * k) as usize;
        let count = if named(3) == named(2) || named(3) >= self.points.len() {
            3
        } else {
            4
        };
        (0..count).any(|k| named(k) >= self.points.len())
    }

    /// Whether a drawn face names a fourth corner point the course does not have (and not the
    /// third again, which is how a triangle is written): the game draws it as a triangle.
    pub fn has_missing_fourth_corner(&self, face: &FaceBytes) -> bool {
        let named = |k: usize| dword(face, 4 + 4 * k) as usize;
        named(3) != named(2) && named(3) >= self.points.len()
    }

    /// A drawn face's corners: three for a triangle, four for a quad.
    pub fn corners(&self, face: &FaceBytes) -> Vec<Point> {
        self.corner_numbers(face)
            .into_iter()
            .map(|p| self.points[p as usize])
            .collect()
    }

    /// The numbers of the points a face uses, each once, in the order of its corners: the four of a
    /// quad, three of a triangle, the one a marker stands at.
    pub fn face_points(&self, face: &FaceBytes) -> Vec<u32> {
        let count = if is_drawn(face) { 4 } else { 1 };
        let mut points: Vec<u32> = Vec::with_capacity(count);
        for k in 0..count {
            let p = dword(face, 4 + 4 * k);
            if (p as usize) < self.points.len() && !points.contains(&p) {
                points.push(p);
            }
        }
        points
    }

    /// Which faces use each point.
    pub fn point_users(&self) -> PointUsers {
        // Counted, then placed: no list is made for each point (a course has hundreds of
        // thousands of them).
        let mut starts = vec![0u32; self.points.len() + 1];
        for face in &self.faces {
            let (named, count) = self.points_of(face);
            for &p in &named[..count] {
                starts[p as usize + 1] += 1;
            }
        }
        for n in 1..starts.len() {
            starts[n] += starts[n - 1];
        }
        let mut next = starts.clone();
        let mut faces = vec![0u32; starts.last().copied().unwrap_or(0) as usize];
        for (n, face) in self.faces.iter().enumerate() {
            let (named, count) = self.points_of(face);
            for &p in &named[..count] {
                faces[next[p as usize] as usize] = n as u32;
                next[p as usize] += 1;
            }
        }
        PointUsers { starts, faces }
    }

    /// `face_points`, with no list made: the points (the first `count` of the array), each once.
    fn points_of(&self, face: &FaceBytes) -> ([u32; 4], usize) {
        let limit = if is_drawn(face) { 4 } else { 1 };
        let mut named = [0u32; 4];
        let mut count = 0;
        for k in 0..limit {
            let p = dword(face, 4 + 4 * k);
            if (p as usize) < self.points.len() && !named[..count].contains(&p) {
                named[count] = p;
                count += 1;
            }
        }
        (named, count)
    }

    /// Keeps the faces `keep` is true of, in order, and numbers the rest anew: the chain links and
    /// the named ground faces follow. Gives each old face's new number (`None` for a face gone).
    pub fn retain_faces(&mut self, keep: impl Fn(usize, &FaceBytes) -> bool) -> Vec<Option<u32>> {
        let mut map = vec![None; self.faces.len()];
        let mut kept = Vec::with_capacity(self.faces.len());
        for (n, face) in self.faces.iter().enumerate() {
            if keep(n, face) {
                map[n] = Some(kept.len() as u32);
                kept.push(*face);
            }
        }
        remap_links(&mut kept, &map);
        self.faces = kept;
        self.pictures = std::mem::take(&mut self.pictures)
            .into_iter()
            .filter_map(|(key, corners)| {
                let face = map[extended_course::picture_face(key) as usize]?;
                Some((face | (key & extended_course::OVER_PICTURE), corners))
            })
            .collect();
        map
    }

    /// What a course file's cell records say of its faces: how many it has, how many no record
    /// covers and how many a record of another cell than their first corner's covers (a face the
    /// game draws only where its record's cell is shown). A check of the tests' own files: no
    /// program reads a record's run of faces from a file this way.
    #[cfg(test)]
    pub fn cell_report(file: &[u8]) -> Option<(usize, usize, usize)> {
        let parts = extended_course::split(file).ok()?;
        let file = parts.course;
        let image = CourseImage::parse(file).ok()?;
        let count = dword(file, 4) as usize;
        let mut met = vec![false; image.faces.len()];
        let mut wrong = 0;
        for r in file
            .get(HEADER..)?
            .as_chunks::<RECORD>()
            .0
            .iter()
            .take(count)
        {
            let r: [u32; 8] = std::array::from_fn(|k| dword(r, 4 * k));
            if r[0] == NONE || r[2] == NONE {
                continue;
            }
            for n in r[2]..=r[3] {
                let Some(face) = image.faces.get(n as usize) else {
                    wrong += 1;
                    continue;
                };
                met[n as usize] = true;
                match image.corner(face, 0) {
                    Some(p) if cell_key(p[0], p[2]) == r[0] => {}
                    _ => wrong += 1,
                }
            }
        }
        Some((
            image.faces.len(),
            met.iter().filter(|&&m| !m).count(),
            wrong,
        ))
    }

    /// The lists as a course file: faces grouped by the cell of their first corner, points by their
    /// own cell, each cell's runs in a record.
    pub fn pack(&self) -> Vec<u8> {
        self.pack_mapped().file
    }

    /// The course file of the faces `keep` is true of, with where each face and point of the lists
    /// went in it.
    pub fn pack_keeping(&self, keep: impl Fn(usize, &FaceBytes) -> bool) -> Packed {
        self.pack_keeping_spared(keep, 0)
    }

    /// `pack_keeping`, with `spare_points` points left over after the others: room for the points
    /// that are added while the scene shows the course.
    pub fn pack_keeping_spared(
        &self,
        keep: impl Fn(usize, &FaceBytes) -> bool,
        spare_points: usize,
    ) -> Packed {
        let mut kept = self.clone();
        let by_keep = kept.retain_faces(keep);
        let packed = kept.pack_mapped_spared(spare_points);
        let faces = by_keep
            .iter()
            .map(|n| n.map(|n| packed.faces[n as usize]))
            .collect();
        Packed {
            file: packed.file,
            faces,
            points: packed.points,
            spare_points: packed.spare_points,
        }
    }

    /// `pack_keeping` with the file in the format the kept faces' textures need (`to_file`); with
    /// `carry_table` the extended container carries all of `extras` even when no face uses
    /// them yet (what the game is given to show the stage as it is being edited).
    pub fn pack_keeping_file(
        &self,
        keep: impl Fn(usize, &FaceBytes) -> bool,
        extras: &Extras,
        carry_table: bool,
    ) -> Result<Packed, EditError> {
        self.pack_keeping_file_spared(keep, extras, carry_table, 0)
    }

    /// `pack_keeping_file`, with `spare_points` points left over after the others.
    pub fn pack_keeping_file_spared(
        &self,
        keep: impl Fn(usize, &FaceBytes) -> bool,
        extras: &Extras,
        carry_table: bool,
        spare_points: usize,
    ) -> Result<Packed, EditError> {
        self.pack_keeping_file_named(keep, extras, carry_table, spare_points, 0)
    }

    /// `pack_keeping_file_spared`, with the textures past a byte kept up to `named` textures (one
    /// more than the highest number) when the faces use fewer: what the stage's lines name.
    pub fn pack_keeping_file_named(
        &self,
        keep: impl Fn(usize, &FaceBytes) -> bool,
        extras: &Extras,
        carry_table: bool,
        spare_points: usize,
        named: usize,
    ) -> Result<Packed, EditError> {
        let mut packed = self.pack_keeping_spared(&keep, spare_points);
        let mut kept = self.clone();
        kept.retain_faces(keep);
        let file = std::mem::take(&mut packed.file);
        let used = kept.textures_used().max(named);
        let extras = self.carrying_pictures(extras, |face| {
            packed.faces.get(face as usize).copied().flatten()
        });
        packed.file = Self::wrapped(file, used, &extras, carry_table)?;
        Ok(packed)
    }

    /// The course file as `pack` makes it, with where each face and point went.
    pub fn pack_mapped(&self) -> Packed<u32> {
        self.pack_mapped_spared(0)
    }

    /// `pack_mapped`, with `spare_points` points (all at the origin, no face using them) after the
    /// others.
    pub fn pack_mapped_spared(&self, spare_points: usize) -> Packed<u32> {
        let face_keys: Vec<u32> = self.faces.iter().map(|f| face_cell(self, f)).collect();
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
            let corners: &[usize] = if is_drawn(face) {
                &[4, 8, 12, 16]
            } else {
                &[4]
            };
            for &at in corners {
                let p = dword(face, at) as usize;
                // A triangle's fourth corner repeats the third or is a stray number: kept when
                // it names no point.
                if p < point_map.len() {
                    set_dword(face, at, point_map[p]);
                }
            }
        }
        remap_links(&mut faces, &face_map);
        // The cells, in the order their first face or point was met.
        let mut keys: Vec<u32> = Vec::new();
        let mut seen = HashMap::new();
        for k in face_runs.iter().chain(point_runs.iter()).map(|(k, _)| *k) {
            seen.entry(k).or_insert_with(|| keys.push(k));
        }
        let ends = |runs: &[Run]| -> HashMap<u32, (u32, u32)> {
            runs.iter()
                .map(|&(k, (first, len))| (k, (first as u32, (first + len - 1) as u32)))
                .collect()
        };
        let (face_at, point_at) = (ends(&face_runs), ends(&point_runs));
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
        set_dword(&mut header, 12, (self.points.len() + spare_points) as u32);
        let mut file = Vec::with_capacity(
            HEADER
                + records.len()
                + faces.len() * FACE
                + (self.points.len() + spare_points) * POINT,
        );
        file.extend_from_slice(&header);
        file.extend_from_slice(&records);
        file.extend(faces.iter().flatten());
        for &old in &point_order {
            file.extend(self.points[old].iter().flat_map(|v| v.to_le_bytes()));
        }
        file.resize(file.len() + spare_points * POINT, 0);
        let first_spare = self.points.len() as u32;
        Packed {
            file,
            faces: face_map.iter().map(|n| n.unwrap_or(NONE)).collect(),
            points: point_map,
            spare_points: first_spare..first_spare + spare_points as u32,
        }
    }
}

/// The points a scene of a course a mod's program built has room for besides the course's own: the
/// points the program's second phase adds (each corner moved apart from the faces that shared it is
/// one).
pub const SPARE_POINTS: usize = 2048;

/// The course file `file` (a plain one or a container) with `spare` points after its own, at the
/// origin and used by no face: room for the points that are added while a scene shows the course.
pub fn with_spare_points(file: &[u8], spare: usize) -> Result<Vec<u8>, EditError> {
    let parts = extended_course::split(file).map_err(|e| EditError::new(e.0))?;
    let mut plain = parts.course.to_vec();
    if plain.len() < HEADER {
        return Err(EditError::new("a course file shorter than its header"));
    }
    let (records, faces, points) = (
        dword(&plain, 4) as usize,
        dword(&plain, 8) as usize,
        dword(&plain, 12) as usize,
    );
    let end = records
        .checked_mul(RECORD)
        .and_then(|n| n.checked_add(faces.checked_mul(FACE)?))
        .and_then(|n| n.checked_add(points.checked_mul(POINT)?))
        .and_then(|n| n.checked_add(HEADER))
        .filter(|&end| end <= plain.len())
        .ok_or_else(|| EditError::new("a course file shorter than its counts"))?;
    plain.splice(end..end, std::iter::repeat_n(0, spare * POINT));
    set_dword(&mut plain, 12, (points + spare) as u32);
    // A plain course stays one: only a container has its textures' extras to carry.
    if parts.extended {
        extended_course::join(&plain, &parts.extras).map_err(|e| EditError::new(e.0))
    } else {
        Ok(plain)
    }
}

/// How many faces and points of a course file (a plain one or a container) no cell record's run
/// holds. The race finds what to draw and what a car stands on by the cells, so such a face is never
/// drawn nor driven on: a program's second phase adds its faces and points after the last ones.
pub fn outside_cells(file: &[u8]) -> Result<(usize, usize), EditError> {
    let parts = extended_course::split(file).map_err(|e| EditError::new(e.0))?;
    let plain = parts.course;
    if plain.len() < HEADER {
        return Err(EditError::new("a course file shorter than its header"));
    }
    let (records, faces, points) = (
        dword(plain, 4) as usize,
        dword(plain, 8) as usize,
        dword(plain, 12) as usize,
    );
    let table = records
        .checked_mul(RECORD)
        .and_then(|n| plain.get(HEADER..HEADER.checked_add(n)?))
        .ok_or_else(|| EditError::new("a course file shorter than its cell records"))?;
    let (mut face_in, mut point_in) = (vec![false; faces], vec![false; points]);
    for record in table.as_chunks::<RECORD>().0 {
        for (first_at, held) in [(8, &mut face_in), (16, &mut point_in)] {
            let (first, last) = (dword(record, first_at), dword(record, first_at + 4));
            if first == NONE || first > last {
                continue;
            }
            for n in first..=last {
                if let Some(cell) = held.get_mut(n as usize) {
                    *cell = true;
                }
            }
        }
    }
    let outside = |held: &[bool]| held.iter().filter(|&&held| !held).count();
    Ok((outside(&face_in), outside(&point_in)))
}

/// The course file `file` (a plain one or a container) packed again: every face in the run of its
/// first corner's cell and every point in its own, numbered anew (`pack`), with the container's
/// parts kept. What the race loads of a course whose faces or points some lie outside every cell
/// (`outside_cells`).
pub fn filed_into_cells(file: &[u8]) -> Result<Vec<u8>, EditError> {
    let (image, extras) = CourseImage::parse_file(file)?;
    Ok(image.pack_keeping_file(|_, _| true, &extras, true)?.file)
}

/// A course file packed from lists, with the numbers its faces and points have in it: for each face
/// and point of the lists, where it went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed<F = Option<u32>> {
    pub file: Vec<u8>,
    pub faces: Vec<F>,
    pub points: Vec<u32>,
    /// The scene's numbers of the points left over after the others (empty: none).
    pub spare_points: std::ops::Range<u32>,
}

/// The cell key of a face (the cell of its first corner).
pub fn face_cell(image: &CourseImage, face: &FaceBytes) -> u32 {
    let p = image.corner(face, 0).unwrap_or([0; 3]);
    cell_key(p[0], p[2])
}

/// The faces that use each point (the course's points are shared: a point moved moves them all).
#[derive(Clone, Debug, Default)]
pub struct PointUsers {
    /// Where each point's users begin in `faces`, and the end of the last's (one more than the
    /// points).
    starts: Vec<u32>,
    /// The users of point 0, then those of point 1, and so on, each in face order.
    faces: Vec<u32>,
}

impl PointUsers {
    /// The faces that use `point`, in face order.
    pub fn of(&self, point: u32) -> &[u32] {
        let at = point as usize;
        match (self.starts.get(at), self.starts.get(at + 1)) {
            (Some(&from), Some(&to)) => &self.faces[from as usize..to as usize],
            _ => &[],
        }
    }
}

/// The new numbers of the faces a chain marker links to and the ground face a marker names.
fn remap_links(faces: &mut [FaceBytes], map: &[Option<u32>]) {
    let count = map.len();
    for face in faces {
        if face[0] != MARKER {
            continue;
        }
        if face[1] == CHAIN || face[1] == CHAIN_BACK {
            let next = dword(face, 0x0C) as usize;
            if next < count {
                // A link to a face that is gone leaves the chain: a number no face has.
                set_dword(face, 0x0C, map[next].unwrap_or(NONE));
            }
        }
        let named = dword(face, 0x3C) as usize;
        if named < count {
            set_dword(face, 0x3C, map[named].unwrap_or(0));
        }
    }
}

/// A key's run of items: the key, the run's first position and its length.
type Run = (u32, (usize, usize));

/// The items numbered 0.. grouped by key: their order (each key's items together, the keys in the
/// order first met) and each key's run (first position, length).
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A course of `n` ground quads in a row along x (8 units each, from x0, z0, at height 50),
    /// then a chain marker over each, linked in order, naming its quad, then one tree.
    pub(crate) fn straight(n: usize, x0: i32, z0: i32) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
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
            image.faces.push(marker);
        }
        let mut tree = [0u8; FACE];
        tree[0] = MARKER;
        tree[1] = 5;
        let at = image.points.len() as u32;
        image.points.push([3 * UNIT, 50 * UNIT, 2 * UNIT]);
        set_dword(&mut tree, 4, at);
        image.faces.push(tree);
        image
    }

    #[test]
    fn the_face_records_are_read_whatever_points_they_name() {
        let image = straight(2, 0, 0);
        let mut file = image.pack_mapped().file;
        let faces = CourseImage::parse(&file).unwrap().faces;
        assert_eq!(CourseImage::face_records(&file).unwrap(), faces);
        // A face naming a point past the course's: the course is refused, its records are read.
        let first_face = HEADER + dword(&file, 4) as usize * RECORD;
        set_dword(&mut file, first_face + 4, image.points.len() as u32 + 9);
        assert!(CourseImage::parse(&file).is_err());
        assert_eq!(CourseImage::face_records(&file).unwrap().len(), faces.len());
        // A file shorter than its counts is refused all the same.
        assert!(CourseImage::face_records(&file[..file.len() - 1]).is_err());
    }

    #[test]
    fn faces_added_after_the_last_cell_are_filed_into_their_cells() {
        let image = straight(3, 0, 0);
        let packed = image.pack();
        assert_eq!(outside_cells(&packed).unwrap(), (0, 0));
        // A quad and its four points added after the last ones, as a second phase adds them: in no
        // cell's run.
        let mut grown = CourseImage::parse(&packed).unwrap();
        let base = grown.points.len() as u32;
        grown.points.extend([
            [4 * UNIT, 51 * UNIT, -2 * UNIT],
            [6 * UNIT, 51 * UNIT, -2 * UNIT],
            [4 * UNIT, 51 * UNIT, 2 * UNIT],
            [6 * UNIT, 51 * UNIT, 2 * UNIT],
        ]);
        let mut quad = grown.faces[0];
        for (k, p) in [base, base + 1, base + 2, base + 3].into_iter().enumerate() {
            set_dword(&mut quad, 4 + 4 * k, p);
        }
        let records = dword(&packed, 4) as usize;
        let mut file = packed[..HEADER + records * RECORD].to_vec();
        for face in grown.faces.iter().chain(std::iter::once(&quad)) {
            file.extend_from_slice(face);
        }
        for point in &grown.points {
            file.extend(point.iter().flat_map(|v| v.to_le_bytes()));
        }
        set_dword(&mut file, 8, grown.faces.len() as u32 + 1);
        set_dword(&mut file, 12, grown.points.len() as u32);
        assert_eq!(outside_cells(&file).unwrap(), (1, 4));
        // Filed: every face and point in a cell, the route's links still from marker to marker
        // (the course's three markers make two links).
        let filed = filed_into_cells(&file).unwrap();
        assert_eq!(outside_cells(&filed).unwrap(), (0, 0));
        assert_eq!(
            CourseImage::cell_report(&filed),
            Some((grown.faces.len() + 1, 0, 0))
        );
        let refiled = CourseImage::parse(&filed).unwrap();
        let links = refiled
            .faces
            .iter()
            .filter(|f| f[0] == MARKER && f[1] == CHAIN)
            .filter(|f| {
                refiled
                    .faces
                    .get(dword(&f[..], 0x0C) as usize)
                    .is_some_and(|next| next[0] == MARKER && next[1] == CHAIN)
            })
            .count();
        assert_eq!(links, 2);
    }

    #[test]
    fn faces_name_their_points_once_and_points_know_their_faces() {
        let image = straight(3, 0, 0);
        let quad = image.faces[1];
        assert_eq!(image.face_points(&quad).len(), 4);
        let marker = image.faces.iter().find(|f| f[0] == MARKER).unwrap();
        assert_eq!(image.face_points(marker).len(), 1);
        // A triangle: the fourth corner names the third.
        let mut triangle = quad;
        let third = dword(&triangle, 12);
        set_dword(&mut triangle, 16, third);
        assert_eq!(image.face_points(&triangle).len(), 3);
        let users = image.point_users();
        let corner = dword(&quad, 4);
        assert_eq!(users.of(corner), &[1]);
        assert!(users.of(u32::MAX).is_empty());
    }

    #[test]
    fn a_course_packed_with_spare_points_has_them_after_the_others_and_none_uses_them() {
        let image = straight(40, -200, 100);
        let plain = image.pack_mapped();
        let spared = image.pack_mapped_spared(5);
        assert!(plain.spare_points.is_empty());
        assert_eq!(
            spared.spare_points,
            image.points.len() as u32..image.points.len() as u32 + 5
        );
        // The numbers the faces and points went to are the same, and the file has five points more.
        assert_eq!(spared.faces, plain.faces);
        assert_eq!(spared.points, plain.points);
        assert_eq!(spared.file.len(), plain.file.len() + 5 * POINT);
        let again = CourseImage::parse(&spared.file).unwrap();
        assert_eq!(again.points.len(), image.points.len() + 5);
        assert_eq!(
            &again.points[..image.points.len()],
            &CourseImage::parse(&plain.file).unwrap().points[..]
        );
        assert!(
            again.points[image.points.len()..]
                .iter()
                .all(|p| *p == [0; 3])
        );
        assert_eq!(again.faces, CourseImage::parse(&plain.file).unwrap().faces);
    }

    #[test]
    fn spare_points_are_put_after_those_of_a_file_whether_plain_or_a_container() {
        // The file's own numbering is the one kept (packing may number the points otherwise).
        let plain = straight(8, 0, 0).pack();
        let image = CourseImage::parse(&plain).unwrap();
        let more = with_spare_points(&plain, 7).unwrap();
        let (again, _) = CourseImage::parse_file(&more).unwrap();
        assert_eq!(again.faces, image.faces);
        assert_eq!(&again.points[..image.points.len()], &image.points[..]);
        assert_eq!(again.points.len(), image.points.len() + 7);
        // The same in a container.
        let extras = Extras::default();
        let packed = extended_course::join(&plain, &extras).unwrap();
        let more = with_spare_points(&packed, 7).unwrap();
        assert!(extended_course::is_extended(&more));
        let (again, got) = CourseImage::parse_file(&more).unwrap();
        assert_eq!(again.points.len(), image.points.len() + 7);
        assert_eq!(got, extras);
        assert!(with_spare_points(&plain[..plain.len() - 1], 1).is_err());
    }

    /// A texture past a byte that only the lines name (no face uses it yet) is kept by the save
    /// that is told so, and lost by one that is not (the faces alone decide the cut).
    #[test]
    fn a_texture_only_the_lines_name_is_kept_when_the_save_is_told_so() {
        use crate::race::extended_course::{ExtraTexture, Traits};
        let image = straight(4, 0, 0);
        let extras = Extras {
            textures: vec![ExtraTexture {
                kind: 7,
                record: None,
                traits: Traits::default(),
            }],
            ..Extras::default()
        };
        let kept = |named: usize| {
            let packed = image
                .pack_keeping_file_named(|_, _| true, &extras, false, 0, named)
                .unwrap();
            CourseImage::parse_file(&packed.file)
                .unwrap()
                .1
                .textures
                .len()
        };
        assert_eq!(kept(0), 0);
        assert_eq!(kept(BYTE_TEXTURES), 0);
        assert_eq!(kept(BYTE_TEXTURES + 1), 1);
        // More named than listed is refused, not cut.
        let refused = image
            .pack_keeping_file_named(|_, _| true, &extras, false, 0, BYTE_TEXTURES + 2)
            .unwrap_err();
        assert!(refused.0.contains("lines"), "{}", refused.0);
    }

    #[test]
    fn a_course_packed_for_the_game_keeps_its_spare_points_through_the_kept_faces() {
        let image = straight(10, 0, 0);
        let kept = image.pack_keeping_spared(|n, _| n != 0, 3);
        assert_eq!(kept.faces[0], None);
        assert_eq!(
            kept.spare_points,
            image.points.len() as u32..image.points.len() as u32 + 3
        );
        assert_eq!(
            CourseImage::parse(&kept.file).unwrap().points.len(),
            image.points.len() + 3
        );
    }

    #[test]
    fn a_course_packs_and_parses_back() {
        let image = straight(40, -200, 100);
        let file = image.pack();
        let again = CourseImage::parse(&file).unwrap();
        assert_eq!(again.faces.len(), image.faces.len());
        assert_eq!(again.points.len(), image.points.len());
        // Packed twice: the same file.
        assert_eq!(again.pack(), file);
        // Each marker still names its own ground quad, whose first corner is at its x.
        for face in again.faces.iter().filter(|f| is_marker(f, CHAIN)) {
            let named = dword(face, 0x3C) as usize;
            let quad = &again.faces[named];
            assert!(is_drawn(quad));
            let (p, q) = (
                again.corner(face, 0).unwrap(),
                again.corner(quad, 0).unwrap(),
            );
            assert_eq!(q[0], p[0]);
        }
    }

    #[test]
    fn every_face_is_in_the_cell_of_its_first_corner() {
        let file = straight(200, -500, -300).pack();
        let records: Vec<[u32; 8]> = file[HEADER..]
            .as_chunks::<RECORD>()
            .0
            .iter()
            .take(dword(&file, 4) as usize)
            .map(|r| std::array::from_fn(|k| dword(r, 4 * k)))
            .collect();
        let image = CourseImage::parse(&file).unwrap();
        let mut met = vec![false; image.faces.len()];
        for r in records.iter().filter(|r| r[0] != NONE) {
            if r[2] == NONE {
                continue;
            }
            for n in r[2]..=r[3] {
                let p = image.corner(&image.faces[n as usize], 0).unwrap();
                assert_eq!(cell_key(p[0], p[2]), r[0], "face {n}");
                met[n as usize] = true;
            }
        }
        assert!(met.iter().all(|&m| m), "every face is in a record");
    }

    #[test]
    fn taking_a_face_away_keeps_the_links() {
        let mut image = straight(10, 0, 0);
        // Quad 3 goes: the markers after it name quads one number lower, the markers' own links
        // follow the renumbering.
        image.retain_faces(|n, _| n != 3);
        assert_eq!(image.faces.len(), 20);
        let first = 9;
        let marker = &image.faces[first];
        assert!(is_marker(marker, CHAIN));
        // The marker over old quad 4 (old face 14, now 13) names quad 3.
        let over_four = &image.faces[13];
        assert_eq!(dword(over_four, 0x3C), 3);
        // The marker over old quad 2 links to old face 13 (now 12).
        assert_eq!(dword(&image.faces[11], 0x0C), 12);
        // The marker that named the quad taken away names face 0.
        assert_eq!(dword(&image.faces[12], 0x3C), 0);
    }

    #[test]
    fn a_file_that_does_not_hold_its_counts_is_refused() {
        let file = straight(4, 0, 0).pack();
        assert!(CourseImage::parse(&file[..file.len() - 1]).is_err());
        assert!(CourseImage::parse(&file[..HEADER - 1]).is_err());
    }

    #[test]
    fn packing_says_where_each_face_and_point_went() {
        let image = straight(40, -200, 100);
        let packed = image.pack_mapped();
        let again = CourseImage::parse(&packed.file).unwrap();
        for (old, face) in image.faces.iter().enumerate() {
            let new = &again.faces[packed.faces[old] as usize];
            // The face is the same one: its type and its first corner's place.
            assert_eq!(new[..4], face[..4]);
            if is_drawn(face) {
                assert_eq!(
                    again.corner(new, 0).unwrap(),
                    image.corner(face, 0).unwrap()
                );
            }
        }
        for (old, place) in image.points.iter().enumerate() {
            assert_eq!(&again.points[packed.points[old] as usize], place);
        }
    }

    #[test]
    fn packing_keeping_some_faces_maps_the_ones_gone_to_nothing() {
        let image = straight(10, 0, 0);
        let tree = image
            .faces
            .iter()
            .position(|f| f[0] == MARKER && f[1] == 5)
            .unwrap();
        let packed = image.pack_keeping(|n, _| n != tree && n != 2);
        assert_eq!(packed.faces[tree], None);
        assert_eq!(packed.faces[2], None);
        assert_eq!(packed.faces.iter().flatten().count(), image.faces.len() - 2);
        let again = CourseImage::parse(&packed.file).unwrap();
        assert_eq!(again.faces.len(), image.faces.len() - 2);
        assert!(!again.faces.iter().any(|f| f[0] == MARKER && f[1] == 5));
        // The kept faces are where the map says, and the markers still name their ground faces.
        let at = packed.faces[11].unwrap() as usize;
        assert!(is_marker(&again.faces[at], CHAIN));
        let named = dword(&again.faces[at], 0x3C) as usize;
        assert!(is_drawn(&again.faces[named]));
        assert_eq!(
            again.corner(&again.faces[named], 0),
            image.corner(&image.faces[1], 0),
            "the marker over old quad 1 names its quad"
        );
    }

    #[test]
    fn a_face_is_in_the_cell_of_its_first_corner() {
        let image = straight(2, 0, 0);
        let face = &image.faces[0];
        let p = image.corner(face, 0).unwrap();
        assert_eq!(face_cell(&image, face), cell_key(p[0], p[2]));
    }

    #[test]
    fn a_face_appended_after_the_packing_is_in_no_run_until_it_is_packed_again() {
        let file = straight(4, 0, 0).pack();
        let image = CourseImage::parse(&file).unwrap();
        let faces = image.faces.len();
        assert_eq!(CourseImage::cell_report(&file), Some((faces, 0, 0)));
        // A face put after the others, as a second phase that keeps the numbers does.
        let at = HEADER + dword(&file, 4) as usize * RECORD + faces * FACE;
        let mut kept = file[..at].to_vec();
        kept.extend_from_slice(&image.faces[0]);
        kept.extend_from_slice(&file[at..]);
        set_dword(&mut kept, 8, faces as u32 + 1);
        assert_eq!(CourseImage::cell_report(&kept), Some((faces + 1, 1, 0)));
        let again = CourseImage::parse(&kept).unwrap().pack();
        assert_eq!(CourseImage::cell_report(&again), Some((faces + 1, 0, 0)));
    }
}
