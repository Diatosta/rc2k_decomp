//! The answers to an editor handler's `query` calls about the open course: faces, points, what is
//! near a place, the selection, the camera, what a line of sight meets, the gaps, a document's
//! entries and the route's checkpoints.
//!
//! The editor makes a snapshot of its state for each editor call (`EditorSnapshot`) and every query
//! of the call is answered from it, so a handler never sees the course change under it. Nothing is
//! invented: a thing the editor has none of now (no frame drawn yet, no such document) is refused,
//! not answered empty; an answer that would be more than a query may take is refused with the
//! way to ask less. Queries and the bytes of their answers are counted per call.
//!
//! A query of a run, a circle or an origin answers a bounded number of items. The list queries
//! (faces and points by their numbers, the faces near any of many places) answer all that was
//! asked for in one, held only to the bytes a call's answers may be: a command over the whole
//! selection asks a handful of questions however many faces it is about.

use super::super::host::{Queries, QueryFailure};
use super::super::interface::query::decode_editor_query_args;
use crate::stage_edit::check;
use crate::stage_edit::document::{Document, Entry};
use crate::stage_edit::gaps::{self, Rules};
use crate::stage_edit::image::{CHAIN, CHAIN_BACK, CourseImage, FaceBytes, UNIT, is_drawn};
use crate::stage_edit::pick::{self, Ray};
use crate::stage_edit::view::Projection;
use rc2k_program::api::HostError;
use rc2k_program::block::{BlockError, BlockWriter};
use rc2k_program::editor::query::{
    CameraRecord, CheckpointRecord, EditorQuery, EditorTopic, EntryRecord, FaceRecord, GapRecord,
    Header, HitRecord, Info, NO_CORNER, PointRecord, SelectionRecord,
};
use rc2k_program::limits::*;
use rc2k_program::wire::Out;
use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex};

/// How far past the circle a gap query looks for the neighbours of the faces in it, in metres.
const GAP_NEIGHBOURS: f64 = 8.0;

/// How many times each part of the editor's state changed since it was opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Revisions {
    pub course: u32,
    pub document: u32,
    pub selection: u32,
}

/// What the editor shows for a frame, for the camera and the picking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub projection: Projection,
    /// The game screen's size in pixels.
    pub screen: [u32; 2],
    pub place: [i32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub speed: f32,
}

/// The entries of one document of the mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentEntries {
    pub name: String,
    pub entries: Vec<EntryRecord>,
}

/// The entries of every document of `document`, as a snapshot holds them; those whose ids `waiting`
/// lists wait for the course's build.
pub fn entries_of(document: &Document, waiting: &[u32]) -> Vec<DocumentEntries> {
    document
        .schema()
        .documents()
        .iter()
        .map(|info| DocumentEntries {
            name: info.name.clone(),
            entries: document
                .entries_of(&info.name)
                .map(|Entry { id, kind, payload }| EntryRecord {
                    id: *id,
                    kind: *kind,
                    payload: payload.clone(),
                    waiting: waiting.contains(id),
                })
                .collect(),
        })
        .collect()
}

/// The editor as one call sees it.
#[derive(Clone, Debug)]
pub struct EditorSnapshot {
    pub image: Arc<CourseImage>,
    /// Where faces come from (at least one label).
    pub sources: Vec<String>,
    /// Each face's origin (source, number in it); none for a course whose faces are all its own
    /// source's, with the numbers they have.
    pub origins: Vec<(u16, u32)>,
    /// The faces hidden in the editor's view.
    pub hidden: BTreeSet<u32>,
    pub revisions: Revisions,
    pub selection: SelectionRecord,
    /// The last frame's view; none before the first frame is drawn.
    pub frame: Option<Frame>,
    pub documents: Vec<DocumentEntries>,
}

impl EditorSnapshot {
    fn origin_of(&self, face: u32) -> (u16, u32) {
        self.origins
            .get(face as usize)
            .copied()
            .unwrap_or((0, face))
    }

    fn header(&self, total: usize) -> Header {
        Header {
            course_revision: self.revisions.course,
            document_revision: self.revisions.document,
            selection_revision: self.revisions.selection,
            total: u32::try_from(total).unwrap_or(u32::MAX),
        }
    }

    fn face_record(&self, number: u32) -> Option<FaceRecord> {
        let image = &self.image;
        let face: &FaceBytes = image.faces.get(number as usize)?;
        let mut corners = [NO_CORNER; 4];
        let named = if is_drawn(face) {
            image.corner_numbers(face)
        } else {
            image.face_points(face)
        };
        for (slot, point) in corners.iter_mut().zip(named) {
            *slot = point;
        }
        let drawn = is_drawn(face);
        let (origin_source, origin_number) = self.origin_of(number);
        Some(FaceRecord {
            number,
            kind: face[0],
            texture: if drawn {
                crate::race::faces::texture_of(face)
            } else {
                u16::from(face[1])
            },
            second_texture: if drawn {
                crate::race::faces::second_texture_of(face)
            } else {
                0
            },
            switches: u16::from_le_bytes([face[2], face[3]]),
            corners,
            lights: [face[0x22], face[0x23], face[0x24], face[0x25]],
            origin_source,
            origin_number,
            hidden: self.hidden.contains(&number),
        })
    }
}

/// Why a query is not answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorAnswerError {
    /// The call has made all the queries it may.
    TooManyQueries { most: u32 },
    /// The answers would be more bytes than the call may take.
    TooManyBytes { most: usize },
    /// Arguments the topic does not take.
    BadArguments(EditorTopic, String),
    /// An answer of more items than one query may have: the way to ask less.
    TooMany(EditorTopic, String),
    /// No such document in the mode.
    UnknownDocument(String),
    /// The editor has none of this now.
    NotKept(EditorTopic, &'static str),
    /// The query was asked outside an editor call.
    NoCall,
    /// A record that does not fit its fields.
    Encoding(BlockError),
}

impl fmt::Display for EditorAnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditorAnswerError::TooManyQueries { most } => {
                write!(f, "makes more than the {most} queries a call may")
            }
            EditorAnswerError::TooManyBytes { most } => write!(
                f,
                "asks for more than the {most} bytes of answers a call may"
            ),
            EditorAnswerError::BadArguments(topic, why) => {
                write!(f, "asks {topic:?} with arguments that {why}")
            }
            EditorAnswerError::TooMany(topic, why) => write!(f, "asks {topic:?} for {why}"),
            EditorAnswerError::UnknownDocument(name) => {
                write!(
                    f,
                    "asks for the document {name}, which the mode has none of"
                )
            }
            EditorAnswerError::NotKept(topic, why) => {
                write!(f, "asks {topic:?}, which the editor has none of: {why}")
            }
            EditorAnswerError::NoCall => f.write_str("asks an editor topic outside an editor call"),
            EditorAnswerError::Encoding(e) => write!(f, "has an answer that does not fit: {e}"),
        }
    }
}

impl EditorAnswerError {
    fn code(&self) -> HostError {
        match self {
            EditorAnswerError::TooManyQueries { .. } | EditorAnswerError::TooManyBytes { .. } => {
                HostError::QuotaUsed
            }
            EditorAnswerError::BadArguments(..) => HostError::BadArgument,
            EditorAnswerError::TooMany(..) | EditorAnswerError::Encoding(_) => HostError::TooBig,
            EditorAnswerError::UnknownDocument(_) => HostError::NotFound,
            EditorAnswerError::NotKept(..) => HostError::NotKept,
            EditorAnswerError::NoCall => HostError::NotAllowed,
        }
    }
}

/// What the queries of one editor call have used. Only the call is held to an allowance: it starts
/// again with every call, so a long session of normal calls never runs out, while one call that
/// floods queries is refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Budget {
    call_queries: u32,
    call_bytes: usize,
}

impl Budget {
    /// A new call: its counts start again.
    pub fn begin_call(&mut self) {
        *self = Budget::default();
    }

    fn start(&mut self) -> Result<(), EditorAnswerError> {
        if self.call_queries >= MAX_EDITOR_QUERIES_PER_CALL {
            return Err(EditorAnswerError::TooManyQueries {
                most: MAX_EDITOR_QUERIES_PER_CALL,
            });
        }
        self.call_queries += 1;
        Ok(())
    }

    fn take(&mut self, bytes: usize) -> Result<(), EditorAnswerError> {
        if self.call_bytes + bytes > MAX_EDITOR_QUERY_BYTES_PER_CALL {
            return Err(EditorAnswerError::TooManyBytes {
                most: MAX_EDITOR_QUERY_BYTES_PER_CALL,
            });
        }
        self.call_bytes += bytes;
        Ok(())
    }
}

fn mm_to_m(mm: i64) -> f64 {
    mm as f64 / 1000.0
}

/// A place in metres as course units, rounded.
fn units_of(m: [f64; 3]) -> [i32; 3] {
    m.map(|v| {
        (v * f64::from(UNIT))
            .round()
            .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
    })
}

fn block(
    topic: EditorTopic,
    header: Header,
    items: usize,
    mut write: impl FnMut(usize, &mut Out),
) -> Result<Vec<u8>, EditorAnswerError> {
    let mut writer = BlockWriter::new();
    let mut out = Out::new(1);
    header.write(&mut out);
    writer
        .record_out(Header::TAG, out)
        .map_err(EditorAnswerError::Encoding)?;
    for n in 0..items {
        let mut out = Out::new(topic.latest_version());
        write(n, &mut out);
        writer
            .record_out(topic.item_tag(), out)
            .map_err(EditorAnswerError::Encoding)?;
    }
    Ok(writer.finish())
}

fn run_of(
    topic: EditorTopic,
    start: u32,
    count: u32,
    most: usize,
    total: usize,
) -> Result<std::ops::Range<u32>, EditorAnswerError> {
    if count as usize > most {
        return Err(EditorAnswerError::BadArguments(
            topic,
            format!("ask for {count} at once, more than the {most} one query may"),
        ));
    }
    let end = (u64::from(start) + u64::from(count)).min(total as u64) as u32;
    Ok(start.min(end)..end)
}

fn circle_of(
    topic: EditorTopic,
    x_mm: i64,
    z_mm: i64,
    radius_mm: i64,
    most_mm: i64,
) -> Result<((f64, f64), f64), EditorAnswerError> {
    if !(0..=most_mm).contains(&radius_mm) {
        return Err(EditorAnswerError::BadArguments(
            topic,
            format!("have a radius of {radius_mm} mm, not 0 to {most_mm}"),
        ));
    }
    let far = i64::from(i32::MAX); // millimetres: far past the course's own range
    if x_mm.abs() > far || z_mm.abs() > far {
        return Err(EditorAnswerError::BadArguments(
            topic,
            "name a place outside the course".to_owned(),
        ));
    }
    Ok(((mm_to_m(x_mm), mm_to_m(z_mm)), mm_to_m(radius_mm)))
}

/// Answers `query` from `snapshot`, charging `budget`: the block of its records (a `Header`, then
/// the items).
pub fn answer(
    query: &EditorQuery,
    snapshot: &EditorSnapshot,
    budget: &mut Budget,
) -> Result<Vec<u8>, EditorAnswerError> {
    budget.start()?;
    let topic = query.topic();
    let image = &snapshot.image;
    let bytes = match query {
        EditorQuery::Info => {
            let (mut min, mut max) = ([i32::MAX; 3], [i32::MIN; 3]);
            for p in &image.points {
                for k in 0..3 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
            }
            if image.points.is_empty() {
                (min, max) = ([0; 3], [0; 3]);
            }
            let info = Info {
                faces: image.faces.len() as u32,
                points: image.points.len() as u32,
                units_per_metre: UNIT as u32,
                min,
                max,
                sources: snapshot.sources.clone(),
            };
            block(topic, snapshot.header(1), 1, |_, out| info.write(out))?
        }
        EditorQuery::Faces { start, count } => {
            let run = run_of(
                topic,
                *start,
                *count,
                MAX_EDITOR_QUERY_FACES,
                image.faces.len(),
            )?;
            let faces: Vec<FaceRecord> = run.filter_map(|n| snapshot.face_record(n)).collect();
            block(
                topic,
                snapshot.header(image.faces.len()),
                faces.len(),
                |n, out| {
                    faces[n].write(out);
                },
            )?
        }
        EditorQuery::Points { start, count } => {
            let run = run_of(
                topic,
                *start,
                *count,
                MAX_EDITOR_QUERY_POINTS,
                image.points.len(),
            )?;
            let points: Vec<PointRecord> = run
                .map(|number| PointRecord {
                    number,
                    place: image.points[number as usize],
                })
                .collect();
            block(
                topic,
                snapshot.header(image.points.len()),
                points.len(),
                |n, out| {
                    points[n].write(out);
                },
            )?
        }
        EditorQuery::FacesNear {
            x_mm,
            z_mm,
            radius_mm,
        } => {
            let (centre, radius) =
                circle_of(topic, *x_mm, *z_mm, *radius_mm, MAX_EDITOR_NEAR_RADIUS_MM)?;
            let found = gaps::faces_near(image, centre, radius, |_| true);
            if found.len() > MAX_EDITOR_QUERY_FACES {
                return Err(EditorAnswerError::TooMany(
                    topic,
                    format!(
                        "{} faces, more than the {MAX_EDITOR_QUERY_FACES} one query may have: ask for a smaller circle",
                        found.len()
                    ),
                ));
            }
            let faces: Vec<FaceRecord> = found
                .iter()
                .filter_map(|&n| snapshot.face_record(n))
                .collect();
            block(
                topic,
                snapshot.header(faces.len()),
                faces.len(),
                |n, out| {
                    faces[n].write(out);
                },
            )?
        }
        EditorQuery::FacesOfOrigin { source, number } => {
            let found: Vec<FaceRecord> = (0..image.faces.len() as u32)
                .filter(|&n| snapshot.origin_of(n) == (*source, *number))
                .filter_map(|n| snapshot.face_record(n))
                .collect();
            if found.len() > MAX_EDITOR_QUERY_FACES {
                return Err(EditorAnswerError::TooMany(
                    topic,
                    format!("{} faces, more than one query may have", found.len()),
                ));
            }
            block(
                topic,
                snapshot.header(found.len()),
                found.len(),
                |n, out| {
                    found[n].write(out);
                },
            )?
        }
        EditorQuery::Selection => {
            let s = &snapshot.selection;
            if s.faces.len() > MAX_EDITOR_SELECTION || s.places.len() > MAX_EDITOR_SELECTION {
                return Err(EditorAnswerError::TooMany(
                    topic,
                    format!(
                        "{} faces and {} places selected, more than the {MAX_EDITOR_SELECTION} one answer may have",
                        s.faces.len(),
                        s.places.len()
                    ),
                ));
            }
            block(topic, snapshot.header(1), 1, |_, out| s.write(out))?
        }
        EditorQuery::Camera => {
            let frame = snapshot.frame.as_ref().ok_or(EditorAnswerError::NotKept(
                topic,
                "no frame has been drawn yet",
            ))?;
            let (matrix, scale, centre) = frame.projection.parts();
            let record = CameraRecord {
                place: frame.place,
                yaw: frame.yaw,
                pitch: frame.pitch,
                speed: frame.speed,
                matrix,
                scale,
                centre,
                screen: frame.screen,
            };
            block(topic, snapshot.header(1), 1, |_, out| record.write(out))?
        }
        EditorQuery::Pick { x, y } => {
            let frame = snapshot.frame.as_ref().ok_or(EditorAnswerError::NotKept(
                topic,
                "no frame has been drawn yet",
            ))?;
            let [w, h] = frame.screen.map(i64::from);
            if !(0..w).contains(x) || !(0..h).contains(y) {
                return Err(EditorAnswerError::BadArguments(
                    topic,
                    format!("name the screen place {x}, {y}, outside the {w} x {h} screen"),
                ));
            }
            let ray =
                frame
                    .projection
                    .ray([*x as f64, *y as f64])
                    .ok_or(EditorAnswerError::NotKept(
                        topic,
                        "the view cannot be turned back into a ray",
                    ))?;
            let hits = hits_of(snapshot, &ray);
            let shown = hits.len().min(MAX_EDITOR_PICK_HITS);
            block(topic, snapshot.header(hits.len()), shown, |n, out| {
                hits[n].write(out);
            })?
        }
        EditorQuery::Gaps {
            x_mm,
            z_mm,
            radius_mm,
            rules_mm,
        } => {
            let (centre, radius) =
                circle_of(topic, *x_mm, *z_mm, *radius_mm, MAX_EDITOR_GAP_RADIUS_MM)?;
            let rules = match rules_mm {
                None => Rules::default(),
                Some([wall_drop, tolerance, sample_step]) => Rules {
                    wall_drop: mm_to_m(*wall_drop),
                    tolerance: mm_to_m(*tolerance),
                    sample_step: mm_to_m(*sample_step),
                    ..Rules::default()
                }
                .checked()
                .map_err(|why| {
                    EditorAnswerError::BadArguments(topic, format!("are refused: {why}"))
                })?,
            };
            let faces = gaps::faces_near(image, centre, radius + GAP_NEIGHBOURS, |_| true);
            let found = gaps::gaps_with(image, centre, radius, &faces, rules);
            if found.len() > MAX_EDITOR_QUERY_GAPS {
                return Err(EditorAnswerError::TooMany(
                    topic,
                    format!(
                        "{} gaps, more than the {MAX_EDITOR_QUERY_GAPS} one query may have: ask for a smaller circle",
                        found.len()
                    ),
                ));
            }
            let records: Vec<GapRecord> = found
                .iter()
                .map(|g| GapRecord {
                    face: g.face,
                    from: units_of(g.from),
                    to: units_of(g.to),
                })
                .collect();
            block(
                topic,
                snapshot.header(records.len()),
                records.len(),
                |n, out| {
                    records[n].write(out);
                },
            )?
        }
        EditorQuery::Document { name, start, count } => {
            let document = snapshot
                .documents
                .iter()
                .find(|d| d.name == *name)
                .ok_or_else(|| EditorAnswerError::UnknownDocument(name.clone()))?;
            let run = run_of(
                topic,
                *start,
                *count,
                MAX_EDITOR_QUERY_ENTRIES,
                document.entries.len(),
            )?;
            let entries = &document.entries[run.start as usize..run.end as usize];
            block(
                topic,
                snapshot.header(document.entries.len()),
                entries.len(),
                |n, out| {
                    entries[n].write(out);
                },
            )?
        }
        EditorQuery::FacesByNumber { numbers } => {
            let faces = numbers
                .iter()
                .map(|&n| {
                    snapshot.face_record(n).ok_or_else(|| {
                        EditorAnswerError::BadArguments(
                            topic,
                            format!(
                                "name the face {n}, and the course has {} faces",
                                image.faces.len()
                            ),
                        )
                    })
                })
                .collect::<Result<Vec<FaceRecord>, _>>()?;
            block(
                topic,
                snapshot.header(image.faces.len()),
                faces.len(),
                |n, out| {
                    faces[n].write(out);
                },
            )?
        }
        EditorQuery::PointsByNumber { numbers } => {
            let points = numbers
                .iter()
                .map(|&number| {
                    image
                        .points
                        .get(number as usize)
                        .map(|&place| PointRecord { number, place })
                        .ok_or_else(|| {
                            EditorAnswerError::BadArguments(
                                topic,
                                format!(
                                    "name the point {number}, and the course has {} points",
                                    image.points.len()
                                ),
                            )
                        })
                })
                .collect::<Result<Vec<PointRecord>, _>>()?;
            block(
                topic,
                snapshot.header(image.points.len()),
                points.len(),
                |n, out| {
                    points[n].write(out);
                },
            )?
        }
        EditorQuery::FacesNearPlaces {
            radius_mm,
            places_mm,
        } => {
            let mut radius = 0.0;
            let mut centres = Vec::with_capacity(places_mm.len());
            for &[x_mm, z_mm] in places_mm {
                let (centre, r) =
                    circle_of(topic, x_mm, z_mm, *radius_mm, MAX_EDITOR_NEAR_RADIUS_MM)?;
                radius = r;
                centres.push(centre);
            }
            if centres.is_empty() {
                // No place: the radius is checked all the same.
                circle_of(topic, 0, 0, *radius_mm, MAX_EDITOR_NEAR_RADIUS_MM)?;
            }
            let faces: Vec<FaceRecord> = gaps::faces_near_any(image, &centres, radius)
                .into_iter()
                .filter_map(|n| snapshot.face_record(n))
                .collect();
            block(
                topic,
                snapshot.header(faces.len()),
                faces.len(),
                |n, out| {
                    faces[n].write(out);
                },
            )?
        }
        EditorQuery::Route {
            backward,
            start,
            count,
        } => {
            let kind = if *backward { CHAIN_BACK } else { CHAIN };
            let route = check::route(image, kind);
            let run = run_of(
                topic,
                *start,
                *count,
                MAX_EDITOR_QUERY_CHECKPOINTS,
                route.len(),
            )?;
            let checkpoints: Vec<CheckpointRecord> = run
                .filter_map(|number| {
                    let face = route[number as usize];
                    // A marker stands on one point.
                    let point = image
                        .face_points(&image.faces[face as usize])
                        .first()
                        .copied()?;
                    Some(CheckpointRecord {
                        number,
                        face,
                        place: image.points[point as usize],
                    })
                })
                .collect();
            block(
                topic,
                snapshot.header(route.len()),
                checkpoints.len(),
                |n, out| {
                    checkpoints[n].write(out);
                },
            )?
        }
    };
    budget.take(bytes.len())?;
    Ok(bytes)
}

/// The faces a line of sight meets (not the hidden ones), nearest first, as records.
fn hits_of(snapshot: &EditorSnapshot, ray: &Ray) -> Vec<HitRecord> {
    let length = (ray.direction.iter().map(|v| v * v).sum::<f64>()).sqrt();
    pick::pick(&snapshot.image, ray, |n| !snapshot.hidden.contains(&n))
        .into_iter()
        .map(|hit| {
            let place = units_of(std::array::from_fn(|k| {
                ray.origin[k] + ray.direction[k] * hit.distance
            }));
            HitRecord {
                face: hit.face,
                distance: (hit.distance * length) as f32,
                place,
                normal: normal_of(&snapshot.image, hit.face),
            }
        })
        .collect()
}

/// The unit normal of a drawn face from its first three corners; zeros for a marker or a line.
fn normal_of(image: &CourseImage, face: u32) -> [f32; 3] {
    let Some(bytes) = image.faces.get(face as usize).filter(|f| is_drawn(f)) else {
        return [0.0; 3];
    };
    let c = image.corners(bytes);
    if c.len() < 3 {
        return [0.0; 3];
    }
    let v = |a: usize, b: usize| -> [f64; 3] {
        std::array::from_fn(|k| f64::from(c[b][k]) - f64::from(c[a][k]))
    };
    let (u, w) = (v(0, 1), v(0, 2));
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l == 0.0 {
        return [0.0; 3];
    }
    n.map(|v| (v / l) as f32)
}

/// What an editor call's queries are answered from, shared by the calls of one open editor: the
/// snapshot of the call that is running (none between calls) and the budget.
#[derive(Debug, Default)]
pub struct EditorQueryState {
    snapshot: Option<Arc<EditorSnapshot>>,
    budget: Budget,
}

/// The editor's side of the shared state.
#[derive(Clone, Debug, Default)]
pub struct EditorQueryHandle(Arc<Mutex<EditorQueryState>>);

impl EditorQueryHandle {
    fn lock(&self) -> std::sync::MutexGuard<'_, EditorQueryState> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// An editor call starts: its queries are answered from `snapshot`.
    pub fn begin_call(&self, snapshot: Arc<EditorSnapshot>) {
        let mut state = self.lock();
        state.budget.begin_call();
        state.snapshot = Some(snapshot);
    }

    /// The call ended: queries outside a call are refused.
    pub fn end_call(&self) {
        self.lock().snapshot = None;
    }
}

/// The `query` import's answerer for a program that has editor events: the editor's topics (32 and
/// up) from the editor's snapshot, everything else from `inner` (the ordinary topics, with their own
/// budget). Only for programs of the presentation class.
pub struct EditorQueries {
    inner: Box<dyn Queries>,
    state: EditorQueryHandle,
}

impl EditorQueries {
    pub fn new(inner: Box<dyn Queries>, state: EditorQueryHandle) -> Self {
        Self { inner, state }
    }

    fn editor_query(
        &self,
        topic: EditorTopic,
        version: u32,
        args: &[u8],
    ) -> Result<Vec<u8>, EditorAnswerError> {
        if version == 0 {
            return Err(EditorAnswerError::BadArguments(
                topic,
                "ask for version 0 of the records, which there is none of".to_owned(),
            ));
        }
        let args = decode_editor_query_args(args)
            .map_err(|why| EditorAnswerError::BadArguments(topic, why.to_string()))?;
        let query = EditorQuery::from_args(topic, &args)
            .map_err(|why| EditorAnswerError::BadArguments(topic, why.to_owned()))?;
        let mut state = self.state.lock();
        let Some(snapshot) = state.snapshot.clone() else {
            return Err(EditorAnswerError::NoCall);
        };
        answer(&query, &snapshot, &mut state.budget)
    }
}

impl Queries for EditorQueries {
    fn begin_call(&mut self, setup: bool) {
        self.inner.begin_call(setup);
    }

    fn query(&mut self, topic: u32, version: u32, args: &[u8]) -> Result<Vec<u8>, QueryFailure> {
        let Some(editor_topic) = EditorTopic::from_code(topic) else {
            return self.inner.query(topic, version, args);
        };
        self.editor_query(editor_topic, version, args)
            .map_err(|e| QueryFailure {
                error: e.code(),
                why: format!("a query that {e}"),
            })
    }
}

/// The corner of a face's point numbers for a record read back: `NO_CORNER` entries dropped.
pub fn corners_of(face: &FaceRecord) -> Vec<u32> {
    face.corners
        .iter()
        .copied()
        .filter(|&c| c != NO_CORNER)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::image::set_dword_for_tests as set_dword;
    use crate::stage_edit::image::tests::straight;
    use rc2k_program::block::Block;
    use rc2k_program::editor::query::read_answer;
    use rc2k_program::wire::Rec;

    fn snapshot(image: CourseImage) -> EditorSnapshot {
        EditorSnapshot {
            image: Arc::new(image),
            sources: vec!["stage 41".to_owned(), "road 3".to_owned()],
            origins: Vec::new(),
            hidden: BTreeSet::new(),
            revisions: Revisions {
                course: 3,
                document: 4,
                selection: 5,
            },
            selection: SelectionRecord {
                faces: vec![1],
                places: Vec::new(),
                hover: Some(1),
                tool: "faces".to_owned(),
            },
            frame: None,
            documents: vec![DocumentEntries {
                name: "joins".to_owned(),
                entries: (0..5)
                    .map(|id| EntryRecord {
                        id,
                        kind: 1,
                        payload: vec![id as u8],
                        waiting: id == 2,
                    })
                    .collect(),
            }],
        }
    }

    #[test]
    fn the_route_is_answered_in_runs_of_its_checkpoints() {
        use crate::stage_edit::check::{CHECK, FIRST};
        let mut image = straight(6, 0, 0);
        let first = image
            .faces
            .iter()
            .position(|f| f[0] == crate::stage_edit::image::MARKER && f[1] == CHAIN)
            .unwrap();
        image.faces[first][CHECK] = FIRST;
        let s = snapshot(image.clone());
        let run = |backward, start, count| {
            ask(
                &s,
                &EditorQuery::Route {
                    backward,
                    start,
                    count,
                },
            )
            .map(|(header, items)| {
                let read: Vec<CheckpointRecord> = items
                    .iter()
                    .map(|item| {
                        let mut rec = Rec::open(item).unwrap();
                        CheckpointRecord::read(&mut rec.fields).unwrap()
                    })
                    .collect();
                (header.total, read)
            })
        };
        let (total, all) = run(false, 0, 100).unwrap();
        assert_eq!((total, all.len()), (6, 6));
        for (n, checkpoint) in all.iter().enumerate() {
            assert_eq!(checkpoint.number, n as u32);
            assert_eq!(checkpoint.face, (first + n) as u32);
            let marker = &image.faces[first + n];
            assert_eq!(
                checkpoint.place,
                image.points[image.face_points(marker)[0] as usize]
            );
        }
        // A run in the middle, one past the end, the way the course has no route of, and too many.
        let (_, part) = run(false, 4, 100).unwrap();
        assert_eq!(part.iter().map(|c| c.number).collect::<Vec<_>>(), [4, 5]);
        assert!(run(false, 9, 2).unwrap().1.is_empty());
        assert_eq!(run(true, 0, 10).unwrap(), (0, Vec::new()));
        assert!(run(false, 0, MAX_EDITOR_QUERY_CHECKPOINTS as u32 + 1).is_err());
    }

    fn ask(
        s: &EditorSnapshot,
        query: &EditorQuery,
    ) -> Result<(Header, Vec<Vec<u8>>), EditorAnswerError> {
        let bytes = answer(query, s, &mut Budget::default())?;
        let block = Block::parse(&bytes).unwrap();
        let mut records = block.records();
        let head = records.next().unwrap();
        assert_eq!(head.tag, Header::TAG);
        let mut rec = Rec::open(head.data).unwrap();
        let header = Header::read(&mut rec.fields).unwrap();
        assert!(rec.ends(1));
        let items = records
            .inspect(|r| assert_eq!(r.tag, query.topic().item_tag()))
            .map(|r| r.data.to_vec())
            .collect();
        Ok((header, items))
    }

    fn faces_of(items: &[Vec<u8>]) -> Vec<FaceRecord> {
        items
            .iter()
            .map(|d| {
                let mut rec = Rec::open(d).unwrap();
                let face = FaceRecord::read(&mut rec.fields).unwrap();
                assert!(rec.ends(1));
                face
            })
            .collect()
    }

    #[test]
    fn faces_and_points_answer_what_the_image_has_with_the_revisions() {
        let s = snapshot(straight(3, 0, 0));
        let (header, items) = ask(&s, &EditorQuery::Faces { start: 1, count: 2 }).unwrap();
        assert_eq!(
            header,
            Header {
                course_revision: 3,
                document_revision: 4,
                selection_revision: 5,
                total: s.image.faces.len() as u32
            }
        );
        let faces = faces_of(&items);
        assert_eq!(faces.iter().map(|f| f.number).collect::<Vec<_>>(), [1, 2]);
        let image = &s.image;
        for f in &faces {
            let raw = &image.faces[f.number as usize];
            assert_eq!(f.kind, raw[0]);
            assert_eq!(f.switches, crate::stage_edit::image::switches(raw));
            assert_eq!(corners_of(f), image.corner_numbers(raw));
            assert_eq!((f.origin_source, f.origin_number), (0, f.number));
            assert_eq!(f.lights, [raw[0x22], raw[0x23], raw[0x24], raw[0x25]]);
        }
        // A run past the end is empty, not refused; one that is too long is refused.
        assert!(
            ask(
                &s,
                &EditorQuery::Faces {
                    start: 1000,
                    count: 5
                }
            )
            .unwrap()
            .1
            .is_empty()
        );
        assert!(
            ask(
                &s,
                &EditorQuery::Faces {
                    start: 0,
                    count: 2049
                }
            )
            .is_err()
        );
        let (_, items) = ask(&s, &EditorQuery::Points { start: 0, count: 3 }).unwrap();
        let first = {
            let mut rec = Rec::open(&items[0]).unwrap();
            PointRecord::read(&mut rec.fields).unwrap()
        };
        assert_eq!(first.place, image.points[0]);
        assert!(
            ask(
                &s,
                &EditorQuery::Points {
                    start: 0,
                    count: 4097
                }
            )
            .is_err()
        );
    }

    #[test]
    fn info_gives_counts_the_box_and_the_sources() {
        let s = snapshot(straight(2, 0, 0));
        let (_, items) = ask(&s, &EditorQuery::Info).unwrap();
        let mut rec = Rec::open(&items[0]).unwrap();
        let info = Info::read(&mut rec.fields).unwrap();
        assert_eq!(info.faces as usize, s.image.faces.len());
        assert_eq!(info.points as usize, s.image.points.len());
        assert_eq!(info.units_per_metre, 65_536);
        assert_eq!(info.sources, s.sources);
        for p in &s.image.points {
            for k in 0..3 {
                assert!(info.min[k] <= p[k] && p[k] <= info.max[k]);
            }
        }
    }

    #[test]
    fn faces_near_a_place_are_those_with_a_corner_in_the_circle_and_too_many_are_refused() {
        let s = snapshot(straight(2, 0, 0));
        let near = |x_mm, radius_mm| EditorQuery::FacesNear {
            x_mm,
            z_mm: 0,
            radius_mm,
        };
        let (header, items) = ask(&s, &near(4000, 8000)).unwrap();
        assert_eq!(
            faces_of(&items)
                .iter()
                .map(|f| f.number)
                .collect::<Vec<_>>(),
            [0, 1]
        );
        assert_eq!(header.total, 2);
        assert!(ask(&s, &near(400_000_000, 8000)).unwrap().1.is_empty());
        assert!(ask(&s, &near(0, -1)).is_err());
        assert!(ask(&s, &near(0, MAX_EDITOR_NEAR_RADIUS_MM + 1)).is_err());
        // More faces than one answer may have: refused with the way to ask less.
        let mut many = straight(1, 0, 0);
        let face = many.faces[0];
        many.faces.resize(MAX_EDITOR_QUERY_FACES + 50, face);
        let err = ask(&snapshot(many), &near(4000, 8000)).unwrap_err();
        assert!(err.to_string().contains("smaller circle"), "{err}");
    }

    #[test]
    fn origins_come_from_the_table_and_are_found_back() {
        let mut s = snapshot(straight(2, 0, 0));
        let n = s.image.faces.len();
        s.origins = (0..n as u32)
            .map(|f| (u16::from(f >= 2), 100 + f))
            .collect();
        let (_, items) = ask(
            &s,
            &EditorQuery::FacesOfOrigin {
                source: 1,
                number: 102,
            },
        )
        .unwrap();
        let faces = faces_of(&items);
        assert_eq!(faces.len(), 1);
        assert_eq!(
            (
                faces[0].number,
                faces[0].origin_source,
                faces[0].origin_number
            ),
            (2, 1, 102)
        );
        assert!(
            ask(
                &s,
                &EditorQuery::FacesOfOrigin {
                    source: 1,
                    number: 5
                }
            )
            .unwrap()
            .1
            .is_empty()
        );
    }

    #[test]
    fn the_selection_the_camera_and_the_pick_need_what_the_editor_has() {
        let mut s = snapshot(straight(2, 0, 0));
        let (_, items) = ask(&s, &EditorQuery::Selection).unwrap();
        let mut rec = Rec::open(&items[0]).unwrap();
        assert_eq!(SelectionRecord::read(&mut rec.fields).unwrap(), s.selection);
        // No frame yet: the camera and the pick are refused, not answered empty.
        for q in [EditorQuery::Camera, EditorQuery::Pick { x: 10, y: 10 }] {
            let err = ask(&s, &q).unwrap_err();
            assert_eq!(err.code(), HostError::NotKept, "{err}");
        }
        // A view looking straight down the z axis from above the first quads.
        let mut m = [0f32; 16];
        (m[0], m[5], m[10]) = (1.0, 1.0, 1.0);
        // Eye at (4, 80, 0) m looking along +z: put the course in front of the eye by moving it.
        m[12] = -(4.0 * 65536.0);
        m[13] = -(60.0 * 65536.0);
        m[14] = 0.0;
        let projection = Projection::new(m, 400.0, [400.0, 300.0]);
        s.frame = Some(Frame {
            projection,
            screen: [800, 600],
            place: [4 * 65536, 60 * 65536, 0],
            yaw: 0.0,
            pitch: 0.0,
            speed: 30.0,
        });
        let (_, items) = ask(&s, &EditorQuery::Camera).unwrap();
        let mut rec = Rec::open(&items[0]).unwrap();
        let camera = CameraRecord::read(&mut rec.fields).unwrap();
        assert_eq!(camera.screen, [800, 600]);
        assert_eq!(camera.matrix[12], m[12]);
        assert_eq!(camera.centre, [400.0, 300.0]);
        // The pick answers hits that agree with the ray the view makes.
        let (header, items) = ask(&s, &EditorQuery::Pick { x: 400, y: 300 }).unwrap();
        assert_eq!(
            items.len() as u32,
            header.total.min(MAX_EDITOR_PICK_HITS as u32)
        );
        for d in &items {
            let mut rec = Rec::open(d).unwrap();
            let hit = HitRecord::read(&mut rec.fields).unwrap();
            assert!((hit.face as usize) < s.image.faces.len());
            assert!(hit.distance >= 0.0);
        }
        assert!(ask(&s, &EditorQuery::Pick { x: 800, y: 0 }).is_err());
        assert!(ask(&s, &EditorQuery::Pick { x: -1, y: 0 }).is_err());
    }

    #[test]
    fn a_hidden_face_is_not_picked_and_is_marked_in_the_faces() {
        let mut s = snapshot(straight(1, 0, 0));
        let mut m = [0f32; 16];
        // Looking down: eye above the quad (at 4, 100, 0); y of the course is up, so turn it into z.
        (m[0], m[6], m[9]) = (1.0, 1.0, -1.0);
        m[12] = -(4.0 * 65536.0);
        m[13] = 0.0;
        m[14] = 100.0 * 65536.0;
        m[13] = 0.0;
        s.frame = Some(Frame {
            projection: Projection::new(m, 400.0, [400.0, 300.0]),
            screen: [800, 600],
            place: [0; 3],
            yaw: 0.0,
            pitch: 0.0,
            speed: 1.0,
        });
        let pick = EditorQuery::Pick { x: 400, y: 300 };
        let visible = ask(&s, &pick).unwrap().0.total;
        s.hidden.insert(0);
        let after = ask(&s, &pick).unwrap().0.total;
        assert!(after <= visible);
        let (_, items) = ask(&s, &EditorQuery::Faces { start: 0, count: 1 }).unwrap();
        assert!(faces_of(&items)[0].hidden);
    }

    #[test]
    fn gaps_are_the_gap_finders_with_the_defaults_or_the_rules_given() {
        let s = snapshot(straight(2, 0, 0));
        let reference = gaps::gaps(&s.image, (8.0, 0.0), 40.0, &(0..2).collect::<Vec<_>>());
        let (header, items) = ask(
            &s,
            &EditorQuery::Gaps {
                x_mm: 8000,
                z_mm: 0,
                radius_mm: 40_000,
                rules_mm: None,
            },
        )
        .unwrap();
        assert!(!reference.is_empty());
        assert_eq!(header.total as usize, reference.len());
        let read: Vec<GapRecord> = items
            .iter()
            .map(|d| GapRecord::read(&mut Rec::open(d).unwrap().fields).unwrap())
            .collect();
        for (r, g) in read.iter().zip(&reference) {
            assert_eq!(r.face, g.face);
            assert_eq!(r.from, units_of(g.from));
            assert_eq!(r.to, units_of(g.to));
        }
        // Rules outside their range are refused; ones in range are taken.
        let with = |rules_mm| EditorQuery::Gaps {
            x_mm: 8000,
            z_mm: 0,
            radius_mm: 40_000,
            rules_mm: Some(rules_mm),
        };
        assert!(ask(&s, &with([0, 250, 500])).is_err());
        assert!(ask(&s, &with([300, 250, 500])).is_ok());
        assert!(
            ask(
                &s,
                &EditorQuery::Gaps {
                    x_mm: 0,
                    z_mm: 0,
                    radius_mm: MAX_EDITOR_GAP_RADIUS_MM + 1,
                    rules_mm: None
                }
            )
            .is_err()
        );
    }

    #[test]
    fn a_document_is_read_in_runs_by_its_name() {
        let s = snapshot(straight(1, 0, 0));
        let doc = |name: &str, start, count| EditorQuery::Document {
            name: name.to_owned(),
            start,
            count,
        };
        let (header, items) = ask(&s, &doc("joins", 3, 10)).unwrap();
        assert_eq!((header.total, items.len()), (5, 2));
        let entry = EntryRecord::read(&mut Rec::open(&items[0]).unwrap().fields).unwrap();
        assert_eq!(entry.id, 3);
        let err = ask(&s, &doc("nope", 0, 1)).unwrap_err();
        assert_eq!(err.code(), HostError::NotFound);
        assert!(ask(&s, &doc("joins", 0, MAX_EDITOR_QUERY_ENTRIES as u32 + 1)).is_err());
    }

    #[test]
    fn the_budget_is_per_call_and_a_long_session_of_normal_calls_never_trips() {
        let s = snapshot(straight(1, 0, 0));
        let mut budget = Budget::default();
        for _ in 0..MAX_EDITOR_QUERIES_PER_CALL {
            answer(&EditorQuery::Info, &s, &mut budget).unwrap();
        }
        let err = answer(&EditorQuery::Info, &s, &mut budget).unwrap_err();
        assert_eq!(
            err,
            EditorAnswerError::TooManyQueries {
                most: MAX_EDITOR_QUERIES_PER_CALL
            }
        );
        assert_eq!(err.code(), HostError::QuotaUsed);
        budget.begin_call();
        assert!(answer(&EditorQuery::Info, &s, &mut budget).is_ok());
        // Many thousands of calls, each well within its allowance, are all answered.
        let mut budget = Budget::default();
        for _ in 0..10_000 {
            budget.begin_call();
            for _ in 0..MAX_EDITOR_QUERIES_PER_CALL {
                answer(&EditorQuery::Info, &s, &mut budget).unwrap();
            }
        }
    }

    fn points_of(items: &[Vec<u8>]) -> Vec<PointRecord> {
        items
            .iter()
            .map(|d| {
                let mut rec = Rec::open(d).unwrap();
                let point = PointRecord::read(&mut rec.fields).unwrap();
                assert!(rec.ends(1));
                point
            })
            .collect()
    }

    /// `rows` rows of `columns` ground quads, 8 m each, side by side: a field of land, its faces
    /// numbered row after row.
    fn field(rows: usize, columns: usize) -> CourseImage {
        let mut image = straight(0, 0, 0);
        image.faces.clear();
        image.points.clear();
        for row in 0..rows {
            let part = straight(columns, 0, 8 * row as i32);
            let base = image.points.len() as u32;
            image.points.extend_from_slice(&part.points[..4 * columns]);
            for face in &part.faces[..columns] {
                let mut face = *face;
                for (k, point) in part.corner_numbers(&face).into_iter().enumerate() {
                    set_dword(&mut face, 4 + 4 * k, base + point);
                }
                image.faces.push(face);
            }
        }
        image
    }

    #[test]
    fn faces_and_points_by_number_answer_the_list_in_its_order_in_one_question() {
        let s = snapshot(straight(40, 0, 0));
        let numbers = vec![39, 0, 17, 17, 3];
        let (header, items) = ask(
            &s,
            &EditorQuery::FacesByNumber {
                numbers: numbers.clone(),
            },
        )
        .unwrap();
        // The quads, a marker over each and a tree.
        assert_eq!(header.total, 81);
        assert_eq!(header.course_revision, 3);
        let faces = faces_of(&items);
        assert_eq!(faces.iter().map(|f| f.number).collect::<Vec<_>>(), numbers);
        // Each is the record a run gives for the face.
        let (_, run) = ask(
            &s,
            &EditorQuery::Faces {
                start: 0,
                count: 40,
            },
        )
        .unwrap();
        let run = faces_of(&run);
        for face in &faces {
            assert_eq!(*face, run[face.number as usize]);
        }
        let corners: Vec<u32> = faces.iter().flat_map(corners_of).collect();
        let (header, items) = ask(
            &s,
            &EditorQuery::PointsByNumber {
                numbers: corners.clone(),
            },
        )
        .unwrap();
        assert_eq!(header.total as usize, s.image.points.len());
        let points = points_of(&items);
        assert_eq!(points.len(), corners.len());
        for (point, number) in points.iter().zip(&corners) {
            assert_eq!(point.number, *number);
            assert_eq!(point.place, s.image.points[*number as usize]);
        }
        // An empty list is answered with no item.
        let (_, none) = ask(
            &s,
            &EditorQuery::FacesByNumber {
                numbers: Vec::new(),
            },
        )
        .unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn a_number_the_course_has_none_of_refuses_the_whole_list_by_name() {
        let s = snapshot(straight(4, 0, 0));
        let faces = s.image.faces.len() as u32;
        let err = ask(
            &s,
            &EditorQuery::FacesByNumber {
                numbers: vec![1, faces],
            },
        )
        .unwrap_err();
        assert_eq!(err.code(), HostError::BadArgument);
        assert!(
            err.to_string().contains(&format!("the face {faces}")),
            "{err}"
        );
        let points = s.image.points.len() as u32;
        let err = ask(
            &s,
            &EditorQuery::PointsByNumber {
                numbers: vec![0, points, NO_CORNER],
            },
        )
        .unwrap_err();
        assert_eq!(err.code(), HostError::BadArgument);
        assert!(err.to_string().contains(&format!("the point {points}")));
    }

    #[test]
    fn the_faces_near_places_are_found_for_all_the_places_at_once_each_face_once() {
        // Quads of 8 m in a row, 4 m to either side of z = 0: the corners at x = 16 m are of
        // faces 1 and 2, those at 80 m of faces 9 and 10; a place named twice changes nothing.
        let s = snapshot(straight(40, 0, 0));
        let near = |radius_mm: i64, places_mm: &[[i64; 2]]| {
            ask(
                &s,
                &EditorQuery::FacesNearPlaces {
                    radius_mm,
                    places_mm: places_mm.to_vec(),
                },
            )
        };
        let (header, items) =
            near(40, &[[80_000, 4000], [16_000, -4000], [16_000, -4000]]).unwrap();
        let found: Vec<u32> = faces_of(&items).iter().map(|f| f.number).collect();
        assert_eq!(found, [1, 2, 9, 10]);
        assert_eq!(header.total, 4);
        // What one circle finds, for each place.
        for (x_mm, z_mm) in [(16_000, -4000), (80_000, 4000)] {
            let (_, one) = ask(
                &s,
                &EditorQuery::FacesNear {
                    x_mm,
                    z_mm,
                    radius_mm: 40,
                },
            )
            .unwrap();
            let one = faces_of(&one);
            assert_eq!(one.len(), 2);
            for face in one {
                assert!(found.contains(&face.number));
            }
        }
        let (header, none) = near(40, &[]).unwrap();
        assert!(none.is_empty());
        assert_eq!(header.total, 0);
        assert!(near(-1, &[[0, 0]]).is_err());
        assert!(near(MAX_EDITOR_NEAR_RADIUS_MM + 1, &[]).is_err());
        assert!(near(40, &[[0, 0], [i64::MAX, 0]]).is_err());
    }

    #[test]
    fn the_faces_where_a_dozen_walls_meet_fit_the_room_the_api_gives() {
        // Faces 1 and 2 of a straight have a corner at x = 16 m, z = -4 m; twelve walls added by
        // an entry (its face 119 in the document's source), one hidden, share it: fourteen faces
        // at one place, more than a dozen a place.
        use rc2k_program::editor::query::{ANSWER_FACE_BYTES, ANSWER_HEAD_BYTES};
        let mut image = straight(40, 0, 0);
        let first_added = image.faces.len() as u32;
        let wall = image.faces[1];
        image.faces.extend(std::iter::repeat_n(wall, 12));
        let mut s = snapshot(image);
        s.origins = (0..first_added)
            .map(|n| (0, n))
            .chain(std::iter::repeat_n((1, 119), 12))
            .collect();
        s.hidden.insert(first_added + 11);
        let query = EditorQuery::FacesNearPlaces {
            radius_mm: 40,
            places_mm: vec![[16_000, -4000]],
        };
        let bytes = answer(&query, &s, &mut Budget::default()).unwrap();
        let (header, faces) = read_answer(&bytes, EditorTopic::FacesNearPlaces, FaceRecord::read)
            .expect("the faces read");
        assert_eq!(header.total, 14);
        assert_eq!(faces.len(), 14);
        let added: Vec<&FaceRecord> = faces.iter().filter(|f| f.number >= first_added).collect();
        assert_eq!(added.len(), 12);
        assert!(
            added
                .iter()
                .all(|f| (f.origin_source, f.origin_number) == (1, 119))
        );
        assert!(added.iter().any(|f| f.hidden));
        // Each record takes what the API says, and the room it gives holds the answer, where a
        // dozen faces a place did not.
        assert_eq!(bytes.len(), ANSWER_HEAD_BYTES + 14 * ANSWER_FACE_BYTES);
        assert!(bytes.len() > ANSWER_HEAD_BYTES + 12 * ANSWER_FACE_BYTES);
        assert!(bytes.len() <= query.answer_room());
    }

    #[test]
    fn a_whole_selection_its_points_and_the_faces_round_it_fit_one_call() {
        // The largest selection: every face of it, the four points of each, and the faces at
        // their corners, asked in three questions. A record takes what the API says it does.
        let s = snapshot(field(64, MAX_EDITOR_SELECTION / 64));
        let numbers: Vec<u32> = (0..MAX_EDITOR_SELECTION as u32).collect();
        let mut budget = Budget::default();
        let faces = EditorQuery::FacesByNumber {
            numbers: numbers.clone(),
        };
        let bytes = answer(&faces, &s, &mut budget).unwrap();
        assert!(bytes.len() <= faces.answer_room(), "{}", bytes.len());
        let (_, records) = read_answer(&bytes, EditorTopic::FacesByNumber, FaceRecord::read)
            .expect("the faces read");
        let corners: Vec<u32> = records.iter().flat_map(corners_of).collect();
        assert_eq!(corners.len(), MAX_EDITOR_QUERY_NUMBERS);
        let points = EditorQuery::PointsByNumber { numbers: corners };
        let bytes = answer(&points, &s, &mut budget).unwrap();
        assert!(bytes.len() <= points.answer_room(), "{}", bytes.len());
        let (_, places) = read_answer(&bytes, EditorTopic::PointsByNumber, PointRecord::read)
            .expect("the points read");
        let mm = |units: i32| i64::from(units) * 1000 / i64::from(UNIT);
        let mut places_mm: Vec<[i64; 2]> = places
            .iter()
            .map(|p| [mm(p.place[0]), mm(p.place[2])])
            .collect();
        places_mm.sort_unstable();
        places_mm.dedup();
        assert!(places_mm.len() <= MAX_EDITOR_QUERY_PLACES);
        let near = EditorQuery::FacesNearPlaces {
            radius_mm: 40,
            places_mm,
        };
        let bytes = answer(&near, &s, &mut budget).unwrap();
        let (header, _) = read_answer(&bytes, EditorTopic::FacesNearPlaces, FaceRecord::read)
            .expect("the faces round them read");
        assert_eq!(header.total as usize, MAX_EDITOR_SELECTION);
        // All of it is a quarter of what a call may take, at most.
        assert!(
            budget.call_bytes <= MAX_EDITOR_QUERY_BYTES_PER_CALL / 4,
            "{}",
            budget.call_bytes
        );
        assert_eq!(budget.call_queries, 3);
    }

    #[test]
    fn a_list_is_held_to_the_calls_bytes_and_not_to_a_count_of_faces() {
        // One list of more faces than any run or circle answers is answered whole; lists are
        // refused once the call's answers would be more than its bytes.
        let s = snapshot(field(64, MAX_EDITOR_QUERY_FACES * 4 / 64));
        let list = EditorQuery::FacesByNumber {
            numbers: (0..MAX_EDITOR_QUERY_FACES as u32 * 4).collect(),
        };
        let mut budget = Budget::default();
        let mut taken = 0;
        let mut answered = 0;
        let err = loop {
            match answer(&list, &s, &mut budget) {
                Ok(bytes) => {
                    taken += bytes.len();
                    answered += 1;
                }
                Err(e) => break e,
            }
        };
        assert!(answered >= 2, "{answered}");
        assert!(taken <= MAX_EDITOR_QUERY_BYTES_PER_CALL, "{taken}");
        assert_eq!(
            err,
            EditorAnswerError::TooManyBytes {
                most: MAX_EDITOR_QUERY_BYTES_PER_CALL
            }
        );
        assert_eq!(err.code(), HostError::QuotaUsed);
    }

    struct Ordinary;

    impl Queries for Ordinary {
        fn begin_call(&mut self, _: bool) {}

        fn query(&mut self, topic: u32, _: u32, _: &[u8]) -> Result<Vec<u8>, QueryFailure> {
            Ok(vec![topic as u8])
        }
    }

    fn args_of(q: &EditorQuery) -> Vec<u8> {
        let mut out = Out::new(1);
        q.args().write(&mut out);
        out.finish().unwrap()
    }

    #[test]
    fn the_service_answers_editor_topics_in_a_call_only_and_hands_the_rest_on() {
        let handle = EditorQueryHandle::default();
        let mut service = EditorQueries::new(Box::new(Ordinary), handle.clone());
        let info = EditorQuery::Info;
        // Ordinary topics go to the inner answerer, in a call or not.
        assert_eq!(service.query(2, 1, &[]).unwrap(), vec![2]);
        // An editor topic outside a call is refused.
        let err = service
            .query(info.topic().code(), 1, &args_of(&info))
            .unwrap_err();
        assert_eq!(err.error, HostError::NotAllowed);
        handle.begin_call(Arc::new(snapshot(straight(1, 0, 0))));
        service.begin_call(false);
        let bytes = service
            .query(info.topic().code(), 1, &args_of(&info))
            .unwrap();
        assert!(Block::parse(&bytes).is_ok());
        // Arguments that are not the topic's are refused as bad arguments.
        let bad = service
            .query(EditorTopic::Faces.code(), 1, &args_of(&info))
            .unwrap_err();
        assert_eq!(bad.error, HostError::BadArgument);
        let none = service
            .query(EditorTopic::Info.code(), 0, &args_of(&info))
            .unwrap_err();
        assert_eq!(none.error, HostError::BadArgument);
        handle.end_call();
        let err = service
            .query(info.topic().code(), 1, &args_of(&info))
            .unwrap_err();
        assert_eq!(err.error, HostError::NotAllowed);
        // Topic numbers that are neither the ordinary ones' nor the editor's go to the inner one,
        // which is what refuses them.
        assert_eq!(service.query(99, 1, &[]).unwrap(), vec![99]);
    }
}
