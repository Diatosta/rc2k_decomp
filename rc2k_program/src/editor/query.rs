//! The `query` topics of the stage editor (32 and up): what the open course, the selection, the
//! camera and the document are, asked from an editor handler. Read-only snapshots, bounded in the
//! size of what they answer (`limits`), answered by the game from its own state
//! (`rc2k_core::programs::editor::queries`).
//!
//! Every answer is a block that starts with one `Header` record (the revisions the answer is of and
//! how many items there are in all), then a record per item. Places are course units (16.16)
//! unless a field says otherwise; lengths in arguments are whole millimetres, so nothing on the
//! wire is a float but what the camera and the picking are.
//!
//! # Asking about many faces at once
//!
//! A command of a mode works on what the player selected, and a selection may be thousands of
//! faces ([`MAX_EDITOR_SELECTION`] at most). Three questions take a list and answer all of it at
//! once, so that such a command needs a handful of questions however many faces it is about:
//!
//! - [`EditorQuery::FacesByNumber`]: the records of the faces with the numbers listed;
//! - [`EditorQuery::PointsByNumber`]: the places of the points with the numbers listed (the faces'
//!   corners);
//! - [`EditorQuery::FacesNearPlaces`]: the faces with a corner at (or near) any of the places
//!   listed, which is how a command finds the faces that share the corners it moves.
//!
//! What bounds them is the size of their answers, not a count of faces: the answers of one call
//! may be [`MAX_EDITOR_QUERY_BYTES_PER_CALL`] bytes together (8 MiB; a face's record takes 46
//! bytes of an answer, a point's 24), and one list holds at most [`MAX_EDITOR_QUERY_NUMBERS`]
//! numbers or [`MAX_EDITOR_QUERY_PLACES`] places (a longer list is asked in parts). The largest
//! selection, its points and the faces round it fit in one call several times over.
//!
//! ```no_run
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::editor::query::{
//!     EditorQuery, EditorTopic, FaceRecord, NO_CORNER, PointRecord, SelectionRecord, read_answer,
//! };
//! use rc2k_program::guest::editor_query;
//!
//! /// In an editor handler: every selected face and the places of its corners, in three
//! /// questions.
//! fn selected() -> Option<(Vec<FaceRecord>, Vec<PointRecord>)> {
//!     let bytes = editor_query(&EditorQuery::Selection, 64 << 10).ok()?;
//!     let (_, picked) = read_answer(&bytes, EditorTopic::Selection, SelectionRecord::read)?;
//!     let numbers = picked.first()?.faces.clone();
//!
//!     let query = EditorQuery::FacesByNumber { numbers };
//!     let bytes = editor_query(&query, query.answer_room()).ok()?;
//!     let (_, faces) = read_answer(&bytes, EditorTopic::FacesByNumber, FaceRecord::read)?;
//!
//!     let corners: Vec<u32> = faces
//!         .iter()
//!         .flat_map(|face| face.corners)
//!         .filter(|&corner| corner != NO_CORNER)
//!         .collect();
//!     let query = EditorQuery::PointsByNumber { numbers: corners };
//!     let bytes = editor_query(&query, query.answer_room()).ok()?;
//!     let (_, points) = read_answer(&bytes, EditorTopic::PointsByNumber, PointRecord::read)?;
//!     Some((faces, points))
//! }
//! # }
//! ```

use crate::block::Fields;
use crate::limits::*;
use crate::query::QueryArgs;
use crate::tags::query as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// An editor topic. The codes are part of the API and never change or come back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum EditorTopic {
    /// How many faces and points, the box they lie in, where faces come from.
    Info = 32,
    /// A run of faces by number.
    Faces = 33,
    /// A run of points by number.
    Points = 34,
    /// The faces with a corner near a place on the plan.
    FacesNear = 35,
    /// The faces that came from one source's face.
    FacesOfOrigin = 36,
    /// The faces and corner places selected, the face under the cursor, the active tool.
    Selection = 37,
    /// The editor's camera and view.
    Camera = 38,
    /// The faces a line of sight through a place of the screen meets.
    Pick = 39,
    /// The edges near a place that no other face covers.
    Gaps = 40,
    /// A run of the entries of a document.
    Document = 41,
    /// The faces with the numbers listed: [`EditorQuery::FacesByNumber`].
    FacesByNumber = 42,
    /// The points with the numbers listed: [`EditorQuery::PointsByNumber`].
    PointsByNumber = 43,
    /// The faces with a corner near any of the places listed:
    /// [`EditorQuery::FacesNearPlaces`].
    FacesNearPlaces = 44,
}

impl EditorTopic {
    pub const ALL: [EditorTopic; 13] = [
        EditorTopic::Info,
        EditorTopic::Faces,
        EditorTopic::Points,
        EditorTopic::FacesNear,
        EditorTopic::FacesOfOrigin,
        EditorTopic::Selection,
        EditorTopic::Camera,
        EditorTopic::Pick,
        EditorTopic::Gaps,
        EditorTopic::Document,
        EditorTopic::FacesByNumber,
        EditorTopic::PointsByNumber,
        EditorTopic::FacesNearPlaces,
    ];

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<EditorTopic> {
        Self::ALL.into_iter().find(|t| t.code() == code)
    }

    /// The newest version of the topic's records.
    pub const fn latest_version(self) -> u16 {
        1
    }

    /// The tag of the topic's item records.
    #[doc(hidden)]
    pub const fn item_tag(self) -> u16 {
        match self {
            EditorTopic::Info => tag::ANSWER_EDITOR_INFO,
            EditorTopic::Faces
            | EditorTopic::FacesNear
            | EditorTopic::FacesOfOrigin
            | EditorTopic::FacesByNumber
            | EditorTopic::FacesNearPlaces => tag::ANSWER_EDITOR_FACE,
            EditorTopic::Points | EditorTopic::PointsByNumber => tag::ANSWER_EDITOR_POINT,
            EditorTopic::Selection => tag::ANSWER_EDITOR_SELECTION,
            EditorTopic::Camera => tag::ANSWER_EDITOR_CAMERA,
            EditorTopic::Pick => tag::ANSWER_EDITOR_HIT,
            EditorTopic::Gaps => tag::ANSWER_EDITOR_GAP,
            EditorTopic::Document => tag::ANSWER_EDITOR_ENTRY,
        }
    }
}

/// An editor query with its arguments, as the program asks it and the game reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum EditorQuery {
    Info,
    Faces {
        start: u32,
        count: u32,
    },
    Points {
        start: u32,
        count: u32,
    },
    /// The faces with a corner within `radius_mm` of the place (`x_mm`, `z_mm`) on the plan.
    FacesNear {
        x_mm: i64,
        z_mm: i64,
        radius_mm: i64,
    },
    FacesOfOrigin {
        source: u16,
        number: u32,
    },
    Selection,
    Camera,
    /// A place of the game's screen, in pixels.
    Pick {
        x: i64,
        y: i64,
    },
    /// The gaps within `radius_mm` of the place; the distances (flat reach, wall drop, tolerance,
    /// sample step, in millimetres) are the game's own unless given.
    Gaps {
        x_mm: i64,
        z_mm: i64,
        radius_mm: i64,
        rules_mm: Option<[i64; 4]>,
    },
    /// Entries `start ..` of the document `name`, at most `count`.
    Document {
        name: String,
        start: u32,
        count: u32,
    },
    /// The faces with these numbers: what a command asks first about the faces the player
    /// selected ([`SelectionRecord::faces`] are such numbers), however many they are and wherever
    /// in the course they lie.
    ///
    /// - **Who asks:** an editor handler of a mode, as every editor query (outside an editor call
    ///   the game answers [`Error::NotAllowed`](crate::error::Error::NotAllowed)).
    /// - **The answer** ([`read_answer`] with [`EditorTopic::FacesByNumber`] and
    ///   [`FaceRecord::read`]): one [`FaceRecord`] for each number, in the order of the list (a
    ///   number listed twice is answered twice). [`Header::total`] is how many faces the course
    ///   has.
    /// - **Limits:** at most [`MAX_EDITOR_QUERY_NUMBERS`] numbers in one question (a longer list
    ///   is asked in parts); the answer is 12 bytes and 46 for each face
    ///   ([`EditorQuery::answer_room`] is the room to give it), counted in the call's
    ///   [`MAX_EDITOR_QUERY_BYTES_PER_CALL`]. No number of faces is too many but by those two.
    /// - **Failures:** a number the course has no face of, or a list that is too long, is
    ///   [`Error::BadArgument`](crate::error::Error::BadArgument) (nothing is answered for the
    ///   others); answers past the call's bytes are
    ///   [`Error::QuotaUsed`](crate::error::Error::QuotaUsed). The game's log says which and why.
    FacesByNumber {
        numbers: Vec<u32>,
    },
    /// The points with these numbers: the places of faces' corners
    /// ([`FaceRecord::corners`] are such numbers).
    ///
    /// - **Who asks:** an editor handler of a mode.
    /// - **The answer** ([`read_answer`] with [`EditorTopic::PointsByNumber`] and
    ///   [`PointRecord::read`]): one [`PointRecord`] for each number, in the order of the list.
    ///   [`Header::total`] is how many points the course has.
    /// - **Limits:** at most [`MAX_EDITOR_QUERY_NUMBERS`] numbers in one question; the answer is
    ///   12 bytes and 24 for each point, counted in the call's
    ///   [`MAX_EDITOR_QUERY_BYTES_PER_CALL`].
    /// - **Failures:** as [`EditorQuery::FacesByNumber`]'s; [`NO_CORNER`] is not a point's number
    ///   (leave it out of the list).
    PointsByNumber {
        numbers: Vec<u32>,
    },
    /// The drawn faces with a corner within `radius_mm` of any of the places, on the plan (the
    /// height is not looked at): the faces that meet at the corners a command works on, found for
    /// all the corners at once.
    ///
    /// `places_mm` are places' x and z in millimetres (a course unit is 1/65 536 of a metre: a
    /// place `p` of a [`PointRecord`] is `p * 1000 / 65 536` millimetres). `radius_mm` is 0 to
    /// 400 000 (400 m); a few millimetres finds the faces with a corner at the place itself.
    ///
    /// - **Who asks:** an editor handler of a mode.
    /// - **The answer** ([`read_answer`] with [`EditorTopic::FacesNearPlaces`] and
    ///   [`FaceRecord::read`]): each face found once, in the order of the faces' numbers, whatever
    ///   number of the places it is near; which place a face's corner is at is for the program to
    ///   tell from the corners' points. [`Header::total`] is how many faces were found.
    /// - **Limits:** at most [`MAX_EDITOR_QUERY_PLACES`] places in one question; the answer is
    ///   12 bytes and 46 for each face found, counted in the call's
    ///   [`MAX_EDITOR_QUERY_BYTES_PER_CALL`]. How many faces lie round the places is the
    ///   course's to say, so the program cannot work the answer's size out: give it room
    ///   generously (a dozen faces a place is more than a course of quads has). An answer that
    ///   does not fit the room given is [`Error::TooBig`](crate::error::Error::TooBig).
    /// - **Failures:** a radius out of its range, a place outside the course or a list that is
    ///   too long is [`Error::BadArgument`](crate::error::Error::BadArgument); answers past the
    ///   call's bytes are [`Error::QuotaUsed`](crate::error::Error::QuotaUsed).
    FacesNearPlaces {
        radius_mm: i64,
        places_mm: Vec<[i64; 2]>,
    },
}

/// The bytes of an answer besides its items: the block's and the [`Header`] record's.
pub const ANSWER_HEAD_BYTES: usize = 64;
/// The bytes one [`FaceRecord`] and one [`PointRecord`] take in an answer.
pub const ANSWER_FACE_BYTES: usize = 46;
pub const ANSWER_POINT_BYTES: usize = 24;

impl EditorQuery {
    pub fn topic(&self) -> EditorTopic {
        match self {
            EditorQuery::Info => EditorTopic::Info,
            EditorQuery::Faces { .. } => EditorTopic::Faces,
            EditorQuery::Points { .. } => EditorTopic::Points,
            EditorQuery::FacesNear { .. } => EditorTopic::FacesNear,
            EditorQuery::FacesOfOrigin { .. } => EditorTopic::FacesOfOrigin,
            EditorQuery::Selection => EditorTopic::Selection,
            EditorQuery::Camera => EditorTopic::Camera,
            EditorQuery::Pick { .. } => EditorTopic::Pick,
            EditorQuery::Gaps { .. } => EditorTopic::Gaps,
            EditorQuery::Document { .. } => EditorTopic::Document,
            EditorQuery::FacesByNumber { .. } => EditorTopic::FacesByNumber,
            EditorQuery::PointsByNumber { .. } => EditorTopic::PointsByNumber,
            EditorQuery::FacesNearPlaces { .. } => EditorTopic::FacesNearPlaces,
        }
    }

    /// The room, in bytes, that holds the whole answer of a query whose answer's size its
    /// arguments say: the two by-number lists and the runs of faces and points (what
    /// `guest::editor_query` takes as `room`). For every other query it is the room of the
    /// answer's head alone: how much such an answer holds is the course's to say, and the
    /// program chooses the room.
    pub fn answer_room(&self) -> usize {
        let items = match self {
            EditorQuery::FacesByNumber { numbers } => numbers.len() * ANSWER_FACE_BYTES,
            EditorQuery::PointsByNumber { numbers } => numbers.len() * ANSWER_POINT_BYTES,
            EditorQuery::Faces { count, .. } => *count as usize * ANSWER_FACE_BYTES,
            EditorQuery::Points { count, .. } => *count as usize * ANSWER_POINT_BYTES,
            _ => 0,
        };
        ANSWER_HEAD_BYTES + items
    }

    /// The arguments as the `query` import takes them.
    pub fn args(&self) -> QueryArgs {
        let ints = |v: &[i64]| QueryArgs {
            ids: Vec::new(),
            ints: v.to_vec(),
        };
        match self {
            EditorQuery::Info | EditorQuery::Selection | EditorQuery::Camera => {
                QueryArgs::default()
            }
            EditorQuery::Faces { start, count } | EditorQuery::Points { start, count } => {
                ints(&[i64::from(*start), i64::from(*count)])
            }
            EditorQuery::FacesNear {
                x_mm,
                z_mm,
                radius_mm,
            } => ints(&[*x_mm, *z_mm, *radius_mm]),
            EditorQuery::FacesOfOrigin { source, number } => {
                ints(&[i64::from(*source), i64::from(*number)])
            }
            EditorQuery::Pick { x, y } => ints(&[*x, *y]),
            EditorQuery::Gaps {
                x_mm,
                z_mm,
                radius_mm,
                rules_mm,
            } => {
                let mut v = vec![*x_mm, *z_mm, *radius_mm];
                if let Some(rules) = rules_mm {
                    v.extend_from_slice(rules);
                }
                ints(&v)
            }
            EditorQuery::Document { name, start, count } => QueryArgs {
                ids: vec![name.clone()],
                ints: vec![i64::from(*start), i64::from(*count)],
            },
            EditorQuery::FacesByNumber { numbers } | EditorQuery::PointsByNumber { numbers } => {
                QueryArgs {
                    ids: Vec::new(),
                    ints: numbers.iter().map(|&n| i64::from(n)).collect(),
                }
            }
            EditorQuery::FacesNearPlaces {
                radius_mm,
                places_mm,
            } => {
                let mut v = Vec::with_capacity(1 + 2 * places_mm.len());
                v.push(*radius_mm);
                v.extend(places_mm.iter().flatten());
                ints(&v)
            }
        }
    }

    /// The query a topic's arguments make; why not, if they are not what the topic takes (the
    /// reason fits "asks ... with arguments that ...").
    #[doc(hidden)]
    pub fn from_args(topic: EditorTopic, args: &QueryArgs) -> Result<EditorQuery, &'static str> {
        let number = |n: i64| u32::try_from(n).map_err(|_| "are a number that is not 0 or more");
        let none_of_ids = || {
            if args.ids.is_empty() {
                Ok(())
            } else {
                Err("name ids; this topic takes numbers")
            }
        };
        let ints = args.ints.as_slice();
        match topic {
            EditorTopic::Info | EditorTopic::Selection | EditorTopic::Camera => {
                if ints.is_empty() && args.ids.is_empty() {
                    Ok(match topic {
                        EditorTopic::Info => EditorQuery::Info,
                        EditorTopic::Selection => EditorQuery::Selection,
                        _ => EditorQuery::Camera,
                    })
                } else {
                    Err("name something; this topic takes none")
                }
            }
            EditorTopic::Faces | EditorTopic::Points => {
                none_of_ids()?;
                let &[start, count] = ints else {
                    return Err("are not two numbers: where to start and how many");
                };
                let (start, count) = (number(start)?, number(count)?);
                Ok(if topic == EditorTopic::Faces {
                    EditorQuery::Faces { start, count }
                } else {
                    EditorQuery::Points { start, count }
                })
            }
            EditorTopic::FacesNear => {
                none_of_ids()?;
                let &[x_mm, z_mm, radius_mm] = ints else {
                    return Err(
                        "are not three numbers: the place's x and z and the radius, in millimetres",
                    );
                };
                Ok(EditorQuery::FacesNear {
                    x_mm,
                    z_mm,
                    radius_mm,
                })
            }
            EditorTopic::FacesOfOrigin => {
                none_of_ids()?;
                let &[source, n] = ints else {
                    return Err("are not two numbers: the source and the face's number in it");
                };
                Ok(EditorQuery::FacesOfOrigin {
                    source: u16::try_from(source).map_err(|_| "name a source that is none")?,
                    number: number(n)?,
                })
            }
            EditorTopic::Pick => {
                none_of_ids()?;
                let &[x, y] = ints else {
                    return Err("are not two numbers: the screen place's x and y");
                };
                Ok(EditorQuery::Pick { x, y })
            }
            EditorTopic::Gaps => {
                none_of_ids()?;
                match *ints {
                    [x_mm, z_mm, radius_mm] => Ok(EditorQuery::Gaps {
                        x_mm,
                        z_mm,
                        radius_mm,
                        rules_mm: None,
                    }),
                    [x_mm, z_mm, radius_mm, a, b, c, d] => Ok(EditorQuery::Gaps {
                        x_mm,
                        z_mm,
                        radius_mm,
                        rules_mm: Some([a, b, c, d]),
                    }),
                    _ => Err(
                        "are not three numbers (a place and a radius) or seven (and the four distances)",
                    ),
                }
            }
            EditorTopic::Document => {
                let [name] = args.ids.as_slice() else {
                    return Err("do not name one document");
                };
                let &[start, count] = ints else {
                    return Err("are not two numbers: where to start and how many");
                };
                Ok(EditorQuery::Document {
                    name: name.clone(),
                    start: number(start)?,
                    count: number(count)?,
                })
            }
            EditorTopic::FacesByNumber | EditorTopic::PointsByNumber => {
                none_of_ids()?;
                if ints.len() > MAX_EDITOR_QUERY_NUMBERS {
                    return Err("list more numbers than one question may (ask in parts)");
                }
                let numbers = ints
                    .iter()
                    .map(|&n| number(n))
                    .collect::<Result<Vec<u32>, _>>()?;
                Ok(if topic == EditorTopic::FacesByNumber {
                    EditorQuery::FacesByNumber { numbers }
                } else {
                    EditorQuery::PointsByNumber { numbers }
                })
            }
            EditorTopic::FacesNearPlaces => {
                none_of_ids()?;
                let Some((&radius_mm, rest)) = ints.split_first() else {
                    return Err("are not a radius and then the places' x and z, in millimetres");
                };
                if rest.len() % 2 != 0 {
                    return Err("end with half a place: each place is its x and its z");
                }
                if rest.len() / 2 > MAX_EDITOR_QUERY_PLACES {
                    return Err("list more places than one question may (ask in parts)");
                }
                Ok(EditorQuery::FacesNearPlaces {
                    radius_mm,
                    places_mm: rest.as_chunks::<2>().0.to_vec(),
                })
            }
        }
    }
}

/// The first record of every answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Header {
    /// How many times the course, the document and the selection changed since the editor opened:
    /// an answer is of these.
    pub course_revision: u32,
    pub document_revision: u32,
    pub selection_revision: u32,
    /// How many items the asked-for thing has in all (the answer may hold a part of them).
    pub total: u32,
}

impl Header {
    #[doc(hidden)]
    pub const TAG: u16 = tag::ANSWER_EDITOR_HEADER;

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.course_revision)
            .u32(self.document_revision)
            .u32(self.selection_revision)
            .u32(self.total);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Header> {
        Some(Header {
            course_revision: f.u32()?,
            document_revision: f.u32()?,
            selection_revision: f.u32()?,
            total: f.u32()?,
        })
    }
}

/// Reads the answer of an editor topic: its header and its items, each read with `read`. `None`:
/// not an answer of the topic (a record that is cut, or not the topic's).
pub fn read_answer<T>(
    bytes: &[u8],
    topic: EditorTopic,
    read: impl Fn(&mut Fields<'_>) -> Option<T>,
) -> Option<(Header, Vec<T>)> {
    let block = crate::block::Block::parse(bytes).ok()?;
    let mut header = None;
    let mut items = Vec::new();
    for record in block.records() {
        let mut rec = Rec::open(record.data)?;
        if record.tag == Header::TAG {
            header = Some(Header::read(&mut rec.fields)?);
        } else if record.tag == topic.item_tag() {
            items.push(read(&mut rec.fields)?);
        } else {
            return None;
        }
    }
    Some((header?, items))
}

fn write_place(out: &mut Out, p: &[i32; 3]) {
    out.i32(p[0]).i32(p[1]).i32(p[2]);
}

fn read_place(f: &mut Fields<'_>) -> Option<[i32; 3]> {
    Some([f.i32()?, f.i32()?, f.i32()?])
}

/// A count of items read from `f`, each at least `least` bytes: a count that cannot fit in what is
/// left is refused, so a lying count reserves nothing.
fn count(f: &mut Fields<'_>, least: usize) -> Option<usize> {
    let n = usize::from(f.u16()?);
    (n * least <= f.left()).then_some(n)
}

/// `Info`'s item.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Info {
    pub faces: u32,
    pub points: u32,
    /// Course units in a metre (65 536).
    pub units_per_metre: u32,
    /// The box the points lie in; zeros for a course with none.
    pub min: [i32; 3],
    pub max: [i32; 3],
    /// Where faces come from: the labels a face's origin's source indexes.
    pub sources: Vec<String>,
}

impl Info {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.faces)
            .u32(self.points)
            .u32(self.units_per_metre);
        write_place(out, &self.min);
        write_place(out, &self.max);
        out.count(self.sources.len());
        for s in &self.sources {
            out.text(s);
        }
    }

    pub fn read(f: &mut Fields<'_>) -> Option<Info> {
        let faces = f.u32()?;
        let points = f.u32()?;
        let units_per_metre = f.u32()?;
        let min = read_place(f)?;
        let max = read_place(f)?;
        let n = count(f, 2)?;
        let mut sources = Vec::with_capacity(n);
        for _ in 0..n {
            sources.push(String::from(f.text()?));
        }
        Some(Info {
            faces,
            points,
            units_per_metre,
            min,
            max,
            sources,
        })
    }
}

/// The corner number of a face that has no such corner (a triangle's fourth).
pub const NO_CORNER: u32 = u32::MAX;

/// A face: its record's fields as the course file has them, and where it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct FaceRecord {
    pub number: u32,
    /// The record's first byte: below 16 a drawn face, 0xFF a marker.
    pub kind: u8,
    /// The first and second textures' numbers (a marker's second byte, and 0).
    pub texture: u16,
    pub second_texture: u16,
    pub switches: u16,
    /// The corner points' numbers, `NO_CORNER` for the corners a triangle or a marker lacks.
    pub corners: [u32; 4],
    pub lights: [u8; 4],
    /// Where the face came from: an index of `Info::sources` and the face's number there.
    pub origin_source: u16,
    pub origin_number: u32,
    /// The face is hidden in the editor's view now.
    pub hidden: bool,
}

impl FaceRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.number)
            .u8(self.kind)
            .u16(self.texture)
            .u16(self.second_texture)
            .u16(self.switches);
        for c in self.corners {
            out.u32(c);
        }
        for l in self.lights {
            out.u8(l);
        }
        out.u16(self.origin_source)
            .u32(self.origin_number)
            .bool(self.hidden);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<FaceRecord> {
        Some(FaceRecord {
            number: f.u32()?,
            kind: f.u8()?,
            texture: f.u16()?,
            second_texture: f.u16()?,
            switches: f.u16()?,
            corners: [f.u32()?, f.u32()?, f.u32()?, f.u32()?],
            lights: [f.u8()?, f.u8()?, f.u8()?, f.u8()?],
            origin_source: f.u16()?,
            origin_number: f.u32()?,
            hidden: f.bool()?,
        })
    }
}

/// A point: its number and place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PointRecord {
    pub number: u32,
    pub place: [i32; 3],
}

impl PointRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.number);
        write_place(out, &self.place);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<PointRecord> {
        Some(PointRecord {
            number: f.u32()?,
            place: read_place(f)?,
        })
    }
}

/// `Selection`'s item.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SelectionRecord {
    pub faces: Vec<u32>,
    pub places: Vec<[i32; 3]>,
    /// The face under the cursor, if the cursor is over one.
    pub hover: Option<u32>,
    /// The tool that is active (a mod's tool's id, or the editor's own name for its tool).
    pub tool: String,
}

impl SelectionRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.faces.len() as u32);
        for face in &self.faces {
            out.u32(*face);
        }
        out.u32(self.places.len() as u32);
        for p in &self.places {
            write_place(out, p);
        }
        out.bool(self.hover.is_some()).u32(self.hover.unwrap_or(0));
        out.text(&self.tool);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<SelectionRecord> {
        let n = f.u32()? as usize;
        if n > MAX_EDITOR_SELECTION || n * 4 > f.left() {
            return None;
        }
        let mut faces = Vec::with_capacity(n);
        for _ in 0..n {
            faces.push(f.u32()?);
        }
        let n = f.u32()? as usize;
        if n > MAX_EDITOR_SELECTION || n * 12 > f.left() {
            return None;
        }
        let mut places = Vec::with_capacity(n);
        for _ in 0..n {
            places.push(read_place(f)?);
        }
        let has = f.bool()?;
        let hover = f.u32()?;
        Some(SelectionRecord {
            faces,
            places,
            hover: has.then_some(hover),
            tool: String::from(f.text()?),
        })
    }
}

/// `Camera`'s item: where the editor looks from and how the course is turned into the screen.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CameraRecord {
    pub place: [i32; 3],
    /// Radians.
    pub yaw: f32,
    pub pitch: f32,
    /// The fly speed in metres a second.
    pub speed: f32,
    /// The view of the last frame: the matrix as the frame has it, its scale and its centre.
    pub matrix: [f32; 16],
    pub scale: f32,
    pub centre: [f32; 2],
    /// The game screen's size in pixels.
    pub screen: [u32; 2],
}

impl CameraRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        write_place(out, &self.place);
        out.f32(self.yaw).f32(self.pitch).f32(self.speed);
        for v in self.matrix {
            out.f32(v);
        }
        out.f32(self.scale).f32(self.centre[0]).f32(self.centre[1]);
        out.u32(self.screen[0]).u32(self.screen[1]);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<CameraRecord> {
        let place = read_place(f)?;
        let (yaw, pitch, speed) = (f.f32()?, f.f32()?, f.f32()?);
        let mut matrix = [0.0f32; 16];
        for v in &mut matrix {
            *v = f.f32()?;
        }
        Some(CameraRecord {
            place,
            yaw,
            pitch,
            speed,
            matrix,
            scale: f.f32()?,
            centre: [f.f32()?, f.f32()?],
            screen: [f.u32()?, f.u32()?],
        })
    }
}

/// A face a line of sight meets.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct HitRecord {
    pub face: u32,
    /// From the eye, in metres.
    pub distance: f32,
    /// Where the line meets the face.
    pub place: [i32; 3],
    /// The face's unit normal (zeros for a marker).
    pub normal: [f32; 3],
}

impl HitRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.face).f32(self.distance);
        write_place(out, &self.place);
        out.f32(self.normal[0])
            .f32(self.normal[1])
            .f32(self.normal[2]);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<HitRecord> {
        Some(HitRecord {
            face: f.u32()?,
            distance: f.f32()?,
            place: read_place(f)?,
            normal: [f.f32()?, f.f32()?, f.f32()?],
        })
    }
}

/// A stretch of a face's edge that no other face covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct GapRecord {
    pub face: u32,
    pub from: [i32; 3],
    pub to: [i32; 3],
}

impl GapRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.face);
        write_place(out, &self.from);
        write_place(out, &self.to);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<GapRecord> {
        Some(GapRecord {
            face: f.u32()?,
            from: read_place(f)?,
            to: read_place(f)?,
        })
    }
}

/// An entry of a document, as the game keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntryRecord {
    pub id: u32,
    pub kind: u16,
    pub payload: Vec<u8>,
}

impl EntryRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.id).u16(self.kind).blob(&self.payload);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<EntryRecord> {
        Some(EntryRecord {
            id: f.u32()?,
            kind: f.u16()?,
            payload: f.blob()?.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round<T: PartialEq + core::fmt::Debug>(
        value: &T,
        write: impl Fn(&T, &mut Out),
        read: impl Fn(&mut Fields<'_>) -> Option<T>,
    ) {
        let mut out = Out::new(1);
        write(value, &mut out);
        let bytes = out.finish().unwrap();
        let mut f = Fields::new(&bytes[2..]);
        assert_eq!(read(&mut f).as_ref(), Some(value));
        assert!(f.is_done());
        // Every shorter prefix reads as nothing, never as something else.
        for cut in 0..bytes.len() - 2 {
            let mut f = Fields::new(&bytes[2..2 + cut]);
            assert!(read(&mut f).is_none(), "cut at {cut}");
        }
    }

    #[test]
    fn topics_have_unique_codes_past_the_old_ones_and_their_own_tags() {
        for (n, t) in EditorTopic::ALL.into_iter().enumerate() {
            assert_eq!(EditorTopic::from_code(t.code()), Some(t));
            assert!(crate::query::Topic::from_code(t.code()).is_none());
            assert_eq!(t.code(), 32 + n as u32);
            assert_eq!(t.item_tag() >> 8, 3);
        }
        assert_eq!(EditorTopic::from_code(31), None);
        assert_eq!(EditorTopic::from_code(45), None);
    }

    #[test]
    fn every_query_makes_its_arguments_and_reads_them_back() {
        let all = [
            EditorQuery::Info,
            EditorQuery::Faces { start: 5, count: 9 },
            EditorQuery::Points {
                start: 0,
                count: 4096,
            },
            EditorQuery::FacesNear {
                x_mm: -4000,
                z_mm: 12_500,
                radius_mm: 30_000,
            },
            EditorQuery::FacesOfOrigin {
                source: 2,
                number: 77,
            },
            EditorQuery::Selection,
            EditorQuery::Camera,
            EditorQuery::Pick { x: 400, y: 300 },
            EditorQuery::Gaps {
                x_mm: 0,
                z_mm: 0,
                radius_mm: 40_000,
                rules_mm: None,
            },
            EditorQuery::Gaps {
                x_mm: 1,
                z_mm: 2,
                radius_mm: 3000,
                rules_mm: Some([300, 300, 250, 500]),
            },
            EditorQuery::Document {
                name: String::from("joins"),
                start: 0,
                count: 100,
            },
            EditorQuery::FacesByNumber {
                numbers: vec![9, 3, 3, 70_000],
            },
            EditorQuery::FacesByNumber {
                numbers: Vec::new(),
            },
            EditorQuery::PointsByNumber {
                numbers: (0..MAX_EDITOR_QUERY_NUMBERS as u32).collect(),
            },
            EditorQuery::FacesNearPlaces {
                radius_mm: 40,
                places_mm: vec![[-4000, 12_500], [1, 2]],
            },
            EditorQuery::FacesNearPlaces {
                radius_mm: 0,
                places_mm: vec![[7, 8]; MAX_EDITOR_QUERY_PLACES],
            },
        ];
        for q in all {
            assert_eq!(
                EditorQuery::from_args(q.topic(), &q.args()),
                Ok(q.clone()),
                "{q:?}"
            );
        }
    }

    #[test]
    fn arguments_that_are_not_the_topics_are_refused_with_a_reason() {
        let ints = |v: &[i64]| QueryArgs {
            ids: Vec::new(),
            ints: v.to_vec(),
        };
        assert!(EditorQuery::from_args(EditorTopic::Info, &ints(&[1])).is_err());
        assert!(EditorQuery::from_args(EditorTopic::Faces, &ints(&[1])).is_err());
        assert!(EditorQuery::from_args(EditorTopic::Faces, &ints(&[-1, 5])).is_err());
        assert!(EditorQuery::from_args(EditorTopic::Gaps, &ints(&[1, 2, 3, 4])).is_err());
        assert!(EditorQuery::from_args(EditorTopic::FacesOfOrigin, &ints(&[70_000, 1])).is_err());
        assert!(EditorQuery::from_args(EditorTopic::Document, &ints(&[0, 1])).is_err());
        let named = QueryArgs {
            ids: vec![String::from("a")],
            ints: vec![1, 2],
        };
        assert!(EditorQuery::from_args(EditorTopic::Faces, &named).is_err());
        assert!(EditorQuery::from_args(EditorTopic::FacesByNumber, &named).is_err());
        assert!(EditorQuery::from_args(EditorTopic::PointsByNumber, &ints(&[3, -1])).is_err());
        // No radius, and half a place.
        assert!(EditorQuery::from_args(EditorTopic::FacesNearPlaces, &ints(&[])).is_err());
        assert!(EditorQuery::from_args(EditorTopic::FacesNearPlaces, &ints(&[40, 1])).is_err());
    }

    #[test]
    fn a_list_longer_than_one_question_may_have_is_refused() {
        let numbers = QueryArgs {
            ids: Vec::new(),
            ints: vec![0; MAX_EDITOR_QUERY_NUMBERS + 1],
        };
        for topic in [EditorTopic::FacesByNumber, EditorTopic::PointsByNumber] {
            assert!(EditorQuery::from_args(topic, &numbers).is_err());
        }
        let places = QueryArgs {
            ids: Vec::new(),
            ints: vec![0; 1 + 2 * (MAX_EDITOR_QUERY_PLACES + 1)],
        };
        assert!(EditorQuery::from_args(EditorTopic::FacesNearPlaces, &places).is_err());
        // The longest lists are the most numbers an editor query's arguments hold.
        const {
            assert!(1 + 2 * MAX_EDITOR_QUERY_PLACES == MAX_EDITOR_QUERY_ARGS);
            assert!(MAX_EDITOR_QUERY_NUMBERS < MAX_EDITOR_QUERY_ARGS);
        }
    }

    #[test]
    fn every_record_round_trips_and_a_cut_one_reads_as_nothing() {
        round(
            &Header {
                course_revision: 1,
                document_revision: 2,
                selection_revision: 3,
                total: 4,
            },
            Header::write,
            Header::read,
        );
        round(
            &Info {
                faces: 10,
                points: 12,
                units_per_metre: 65_536,
                min: [-1, -2, -3],
                max: [4, 5, 6],
                sources: vec![String::from("stage 41 (Finland)"), String::from("road 3")],
            },
            Info::write,
            Info::read,
        );
        round(
            &FaceRecord {
                number: 9,
                kind: 3,
                texture: 0x123,
                second_texture: 0x45,
                switches: 0x0C00,
                corners: [1, 2, 3, NO_CORNER],
                lights: [1, 2, 3, 4],
                origin_source: 1,
                origin_number: 8,
                hidden: true,
            },
            FaceRecord::write,
            FaceRecord::read,
        );
        round(
            &PointRecord {
                number: 5,
                place: [1, -2, 3],
            },
            PointRecord::write,
            PointRecord::read,
        );
        round(
            &SelectionRecord {
                faces: vec![1, 2, 3],
                places: vec![[1, 2, 3]],
                hover: Some(2),
                tool: String::from("quad"),
            },
            SelectionRecord::write,
            SelectionRecord::read,
        );
        round(
            &CameraRecord {
                place: [1, 2, 3],
                yaw: 0.5,
                pitch: -0.25,
                speed: 30.0,
                matrix: [0.5; 16],
                scale: 400.0,
                centre: [400.0, 300.0],
                screen: [800, 600],
            },
            CameraRecord::write,
            CameraRecord::read,
        );
        round(
            &HitRecord {
                face: 7,
                distance: 12.5,
                place: [1, 2, 3],
                normal: [0.0, 1.0, 0.0],
            },
            HitRecord::write,
            HitRecord::read,
        );
        round(
            &GapRecord {
                face: 7,
                from: [1, 2, 3],
                to: [4, 5, 6],
            },
            GapRecord::write,
            GapRecord::read,
        );
        round(
            &EntryRecord {
                id: 3,
                kind: 2,
                payload: vec![1, 2, 3],
            },
            EntryRecord::write,
            EntryRecord::read,
        );
    }

    #[test]
    fn a_selection_that_lies_about_its_size_reads_as_nothing() {
        // 8193 faces over no bytes, and a count that is far more than what is left.
        for n in [MAX_EDITOR_SELECTION as u32 + 1, 100] {
            let bytes = n.to_le_bytes();
            assert!(SelectionRecord::read(&mut Fields::new(&bytes)).is_none());
        }
    }
}
