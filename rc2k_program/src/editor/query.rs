//! The questions an editor mode's handler may ask the game: what the course, the selection, the
//! camera and the mode's documents are now.
//!
//! A handler asks with [`guest::editor_query`](crate::guest::editor_query), naming an
//! [`EditorQuery`] and the record type of its answer ([`EditorItem`]). The answer is an
//! [`EditorAnswer`]: a [`Header`] (the revisions the answer is of, and how many items there are in
//! all) and the items asked for. A question that asks for a run of items (faces, points, a
//! document's entries) is answered with at most a part of them: ask again from where the answer
//! ended, up to [`Header::total`].
//!
//! Only a handler of a mode's event may ask, while the game calls it. One call may ask at most
//! [`MAX_EDITOR_QUERIES_PER_CALL`] questions, with at most [`MAX_EDITOR_QUERY_BYTES_PER_CALL`] of
//! answers in all; past them the game answers [`Error::QuotaUsed`](crate::error::Error::QuotaUsed).
//! An answer is of the editor as it was when the call began: what the call's own ops change is not
//! in it.
//!
//! Places in answers are in **course units** (x, y up, z; [`Info::units_per_metre`] to a metre).
//! Places and lengths in a question are whole **millimetres**.
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::editor::query::{EditorAnswer, EditorQuery, FaceRecord};
//! use rc2k_program::error::Error;
//! use rc2k_program::guest;
//!
//! /// Every face of the course, asked for in runs.
//! fn all_faces() -> Result<Vec<FaceRecord>, Error> {
//!     let mut faces = Vec::new();
//!     loop {
//!         let run = EditorQuery::Faces { start: faces.len() as u32, count: 1024 };
//!         let answer: EditorAnswer<FaceRecord> = guest::editor_query(&run, run.answer_room())?;
//!         let done = answer.items.is_empty() || faces.len() + answer.items.len() >= answer.header.total as usize;
//!         faces.extend(answer.items);
//!         if done {
//!             return Ok(faces);
//!         }
//!     }
//! }
//! # assert_eq!(all_faces(), Err(Error::NoGame));
//! # }
//! ```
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
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::editor::query::{
//!     EditorAnswer, EditorQuery, FaceRecord, NO_CORNER, PointRecord, SelectionRecord,
//! };
//! use rc2k_program::error::Error;
//! use rc2k_program::guest;
//!
//! /// In an editor handler: every selected face and the places of its corners, in three
//! /// questions.
//! fn selected() -> Result<(Vec<FaceRecord>, Vec<PointRecord>), Error> {
//!     let picked: EditorAnswer<SelectionRecord> =
//!         guest::editor_query(&EditorQuery::Selection, EditorQuery::Selection.answer_room())?;
//!     let numbers = picked.items.first().map(|s| s.faces.clone()).unwrap_or_default();
//!
//!     let query = EditorQuery::FacesByNumber { numbers };
//!     let faces: EditorAnswer<FaceRecord> = guest::editor_query(&query, query.answer_room())?;
//!
//!     let corners: Vec<u32> = faces
//!         .items
//!         .iter()
//!         .flat_map(|face| face.corners)
//!         .filter(|&corner| corner != NO_CORNER)
//!         .collect();
//!     let query = EditorQuery::PointsByNumber { numbers: corners };
//!     let points: EditorAnswer<PointRecord> = guest::editor_query(&query, query.answer_room())?;
//!     Ok((faces.items, points.items))
//! }
//! # assert_eq!(selected(), Err(Error::NoGame));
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

/// The topic of an editor query, as the game is asked it.
#[doc(hidden)]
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
    /// A run of the checkpoints of the course's route: [`EditorQuery::Route`].
    Route = 45,
}

impl EditorTopic {
    /// Every topic.
    pub const ALL: [EditorTopic; 14] = [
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
        EditorTopic::Route,
    ];

    /// The topic's code.
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The topic of a code.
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
            EditorTopic::Route => tag::ANSWER_EDITOR_CHECKPOINT,
        }
    }
}

/// A question an editor mode's handler asks the game, with its arguments. Each says the record type
/// its answer is read as.
///
/// A question the game cannot take (arguments out of their range) is answered
/// [`Error::BadArgument`](crate::error::Error::BadArgument); an answer of more items than one
/// answer may hold, [`Error::TooBig`](crate::error::Error::TooBig).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum EditorQuery {
    /// The course's counts of faces and points, the box its points lie in, and the sources its
    /// faces came from. One [`Info`].
    Info,
    /// A run of the course's faces by number: `start`, `start + 1`, ... ([`FaceRecord`]). The run
    /// ends at the course's last face. [`Header::total`] is the course's count of faces.
    Faces {
        /// The first face's number.
        start: u32,
        /// How many, at most [`MAX_EDITOR_QUERY_FACES`].
        count: u32,
    },
    /// A run of the course's points by number ([`PointRecord`]), as [`EditorQuery::Faces`].
    /// [`Header::total`] is the course's count of points.
    Points {
        /// The first point's number.
        start: u32,
        /// How many, at most [`MAX_EDITOR_QUERY_POINTS`].
        count: u32,
    },
    /// The faces with a corner within a circle on the plan (heights are not looked at)
    /// ([`FaceRecord`]). More than [`MAX_EDITOR_QUERY_FACES`] faces is
    /// [`Error::TooBig`](crate::error::Error::TooBig): ask for a smaller circle.
    FacesNear {
        /// The circle's middle, x, in millimetres.
        x_mm: i64,
        /// The circle's middle, z, in millimetres.
        z_mm: i64,
        /// Its radius in millimetres, 0 to [`MAX_EDITOR_NEAR_RADIUS_MM`].
        radius_mm: i64,
    },
    /// The faces that came from one face of a source ([`FaceRecord`]): the faces a course builder
    /// made of a stage's face, found again after the course was built again.
    FacesOfOrigin {
        /// The source, as its place in [`Info::sources`].
        source: u16,
        /// The face's number in the source.
        number: u32,
    },
    /// What the player has picked: faces, corner places, the face under the cursor and the tool in
    /// hand. One [`SelectionRecord`].
    Selection,
    /// The editor's camera and how it turns the course into the screen. One [`CameraRecord`].
    /// [`Error::NotKept`](crate::error::Error::NotKept) before the editor has drawn a frame.
    Camera,
    /// The faces met by the line of sight through a place of the screen, nearest first
    /// ([`HitRecord`]), at most [`MAX_EDITOR_PICK_HITS`]; [`Header::total`] counts them all.
    /// Faces hidden in the editor are not met.
    Pick {
        /// The place's x, in the game screen's pixels ([`CameraRecord::screen`]), from the left.
        x: i64,
        /// The place's y, from the top.
        y: i64,
    },
    /// The stretches of faces' edges within a circle on the plan that no other face covers: the
    /// holes and slits of the course ([`GapRecord`]). At most [`MAX_EDITOR_QUERY_GAPS`].
    Gaps {
        /// The circle's middle, x, in millimetres.
        x_mm: i64,
        /// The circle's middle, z, in millimetres.
        z_mm: i64,
        /// Its radius in millimetres, 0 to [`MAX_EDITOR_GAP_RADIUS_MM`].
        radius_mm: i64,
        /// The distances the gaps are found with, in millimetres, each
        /// [`MIN_EDITOR_GAP_RULE_MM`] to [`MAX_EDITOR_GAP_RULE_MM`]; `None` for the editor's own
        /// (300, 250 and 500). In order: how far a wall must go down from a flat face's edge to
        /// close it, how near a face must lie to a point of an edge to cover it, and how far apart
        /// the points of an edge that are looked at lie.
        rules_mm: Option<[i64; 3]>,
    },
    /// A run of the entries of one of the mode's documents, in the document's order
    /// ([`EntryRecord`]). [`Header::total`] is the document's count of entries. A document the
    /// mode does not have is [`Error::NotFound`](crate::error::Error::NotFound).
    Document {
        /// The document's name ([`DocumentSpec::name`](super::mode::DocumentSpec::name)).
        name: String,
        /// The first entry's place in the document, from 0.
        start: u32,
        /// How many, at most [`MAX_EDITOR_QUERY_ENTRIES`].
        count: u32,
    },
    /// The faces with these numbers: what a command asks first about the faces the player
    /// selected ([`SelectionRecord::faces`] are such numbers), however many they are and wherever
    /// in the course they lie.
    ///
    /// - **Who asks:** an editor handler of a mode, as every editor query (outside an editor call
    ///   the game answers [`Error::NotAllowed`](crate::error::Error::NotAllowed)).
    /// - **The answer** (an [`EditorAnswer`] of [`FaceRecord`]): one record for each number, in the order of the list (a
    ///   number listed twice is answered twice). [`Header::total`] is how many faces the course
    ///   has.
    /// - **Limits:** at most [`MAX_EDITOR_QUERY_NUMBERS`] numbers in one question (a longer list
    ///   is asked in parts); the answer is [`ANSWER_HEAD_BYTES`] and [`ANSWER_FACE_BYTES`] for
    ///   each face ([`EditorQuery::answer_room`] is the room to give it), counted in the call's
    ///   [`MAX_EDITOR_QUERY_BYTES_PER_CALL`]. No number of faces is too many but by those two.
    /// - **Failures:** a number the course has no face of, or a list that is too long, is
    ///   [`Error::BadArgument`](crate::error::Error::BadArgument) (nothing is answered for the
    ///   others); answers past the call's bytes are
    ///   [`Error::QuotaUsed`](crate::error::Error::QuotaUsed). The game's log says which and why.
    FacesByNumber {
        /// The faces' numbers, in the order the answer gives them.
        numbers: Vec<u32>,
    },
    /// The points with these numbers: the places of faces' corners
    /// ([`FaceRecord::corners`] are such numbers).
    ///
    /// - **Who asks:** an editor handler of a mode.
    /// - **The answer** (an [`EditorAnswer`] of [`PointRecord`]): one record for each number, in the order of the list.
    ///   [`Header::total`] is how many points the course has.
    /// - **Limits:** at most [`MAX_EDITOR_QUERY_NUMBERS`] numbers in one question; the answer is
    ///   [`ANSWER_HEAD_BYTES`] and [`ANSWER_POINT_BYTES`] for each point, counted in the call's
    ///   [`MAX_EDITOR_QUERY_BYTES_PER_CALL`].
    /// - **Failures:** as [`EditorQuery::FacesByNumber`]'s; [`NO_CORNER`] is not a point's number
    ///   (leave it out of the list).
    PointsByNumber {
        /// The points' numbers, in the order the answer gives them.
        numbers: Vec<u32>,
    },
    /// The drawn faces with a corner within `radius_mm` of any of the places, on the plan (the
    /// height is not looked at): the faces that meet at the corners a command works on, found for
    /// all the corners at once.
    ///
    /// `places_mm` are places' x and z in millimetres (a course unit is 1/65 536 of a metre: a
    /// place `p` of a [`PointRecord`] is `p * 1000 / 65 536` millimetres). A radius of a few
    /// millimetres finds the faces with a corner at the place itself.
    ///
    /// - **Who asks:** an editor handler of a mode.
    /// - **The answer** (an [`EditorAnswer`] of [`FaceRecord`]): each face found once, in the order of the faces' numbers, whatever
    ///   number of the places it is near; which place a face's corner is at is for the program to
    ///   tell from the corners' points. [`Header::total`] is how many faces were found.
    /// - **Limits:** at most [`MAX_EDITOR_QUERY_PLACES`] places in one question; the answer is
    ///   [`ANSWER_HEAD_BYTES`] and [`ANSWER_FACE_BYTES`] for each face found, counted in the
    ///   call's [`MAX_EDITOR_QUERY_BYTES_PER_CALL`]. How many faces lie round the places is the
    ///   course's to say (where walls and pieces added by entries meet, a dozen faces or more
    ///   share a corner), so the program cannot work the answer's size out:
    ///   [`EditorQuery::answer_room`] is a room that holds any answer. An answer that does not
    ///   fit the room given is [`Error::TooBig`](crate::error::Error::TooBig).
    /// - **Failures:** a radius out of its range, a place outside the course or a list that is
    ///   too long is [`Error::BadArgument`](crate::error::Error::BadArgument); answers past the
    ///   call's bytes are [`Error::QuotaUsed`](crate::error::Error::QuotaUsed).
    FacesNearPlaces {
        /// How far from a place a corner may be, in millimetres, 0 to
        /// [`MAX_EDITOR_NEAR_RADIUS_MM`].
        radius_mm: i64,
        /// The places' x and z, in millimetres.
        places_mm: Vec<[i64; 2]>,
    },
    /// A run of the checkpoints of the course's route, in the order a car passes them
    /// ([`CheckpointRecord`]): where the road goes. A mode measures a place against the road with
    /// them (how far along it, which side of it); the face of each is its marker, whose
    /// [`FaceRecord`] says where it came from.
    ///
    /// - **Who asks:** an editor handler of a mode.
    /// - **The answer** (an [`EditorAnswer`] of [`CheckpointRecord`]): the checkpoints `start`,
    ///   `start + 1`, ... of the route; the run ends at the route's last. [`Header::total`] is how
    ///   many checkpoints the route has (0 for a course with no route that way).
    /// - **Limits:** at most [`MAX_EDITOR_QUERY_CHECKPOINTS`] checkpoints in one question (a longer
    ///   route is asked in parts); each takes [`ANSWER_CHECKPOINT_BYTES`] bytes of the answer.
    Route {
        /// The route driven the other way (a stage of the game has one each way); `false` for the
        /// way a course is driven forwards.
        backward: bool,
        /// The first checkpoint's place in the route, from 0.
        start: u32,
        /// How many, at most [`MAX_EDITOR_QUERY_CHECKPOINTS`].
        count: u32,
    },
}

/// The bytes every record of an answer takes besides its fields: the record's tag and length,
/// and its contents' version.
const RECORD_BYTES: usize = crate::block::RECORD_HEADER_BYTES + 2;
/// The bytes of a place's three `i32`s.
const PLACE_BYTES: usize = 3 * 4;

/// The bytes of an answer besides its items: the block's and the [`Header`] record's (four
/// `u32`s).
pub const ANSWER_HEAD_BYTES: usize = crate::block::HEADER_BYTES + RECORD_BYTES + 4 * 4;
/// The bytes one [`FaceRecord`] takes in an answer: its number, kind, texture, second texture,
/// switches, four corners, four lights, origin's source and number, and whether it is hidden.
pub const ANSWER_FACE_BYTES: usize = RECORD_BYTES + 4 + 1 + 2 + 2 + 2 + 4 * 4 + 4 + 2 + 4 + 1;
/// The bytes one [`PointRecord`] takes in an answer: its number and place.
pub const ANSWER_POINT_BYTES: usize = RECORD_BYTES + 4 + PLACE_BYTES;
/// The bytes one [`HitRecord`] takes in an answer: its face, distance, place and normal.
pub const ANSWER_HIT_BYTES: usize = RECORD_BYTES + 4 + 4 + PLACE_BYTES + 3 * 4;
/// The bytes one [`GapRecord`] takes in an answer: its face and its two ends.
pub const ANSWER_GAP_BYTES: usize = RECORD_BYTES + 4 + 2 * PLACE_BYTES;
/// The bytes the [`CameraRecord`] takes in an answer: its place, yaw, pitch, speed, matrix,
/// scale, centre and screen.
pub const ANSWER_CAMERA_BYTES: usize = RECORD_BYTES + PLACE_BYTES + 3 * 4 + 16 * 4 + 3 * 4 + 2 * 4;
/// The bytes one [`CheckpointRecord`] takes in an answer: its number, face and place.
pub const ANSWER_CHECKPOINT_BYTES: usize = RECORD_BYTES + 4 + 4 + PLACE_BYTES;

impl EditorQuery {
    /// The topic the game is asked.
    #[doc(hidden)]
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
            EditorQuery::Route { .. } => EditorTopic::Route,
        }
    }

    /// The room, in bytes, that holds every answer the game may give to the query (what
    /// `guest::editor_query` takes as `room`): the size of the whole answer for the by-number
    /// lists, the runs (of faces, points and checkpoints) and the camera; the most records the game answers with for the circles,
    /// the picks and the gaps; and for the questions whose answers only the course or the
    /// documents bound (the course's facts, the selection, a document's entries, the faces near
    /// places) the bytes one call's answers may take, [`MAX_EDITOR_QUERY_BYTES_PER_CALL`], which
    /// no answer is more than. The room is never more than those bytes.
    pub fn answer_room(&self) -> usize {
        let items = |count: usize, bytes: usize| count.saturating_mul(bytes);
        let items = match self {
            EditorQuery::FacesByNumber { numbers } => items(numbers.len(), ANSWER_FACE_BYTES),
            EditorQuery::PointsByNumber { numbers } => items(numbers.len(), ANSWER_POINT_BYTES),
            EditorQuery::Faces { count, .. } => items(*count as usize, ANSWER_FACE_BYTES),
            EditorQuery::Points { count, .. } => items(*count as usize, ANSWER_POINT_BYTES),
            EditorQuery::Route { count, .. } => items(*count as usize, ANSWER_CHECKPOINT_BYTES),
            EditorQuery::FacesNear { .. } | EditorQuery::FacesOfOrigin { .. } => {
                items(MAX_EDITOR_QUERY_FACES, ANSWER_FACE_BYTES)
            }
            EditorQuery::Pick { .. } => items(MAX_EDITOR_PICK_HITS, ANSWER_HIT_BYTES),
            EditorQuery::Gaps { .. } => items(MAX_EDITOR_QUERY_GAPS, ANSWER_GAP_BYTES),
            EditorQuery::Camera => ANSWER_CAMERA_BYTES,
            EditorQuery::Info
            | EditorQuery::Selection
            | EditorQuery::Document { .. }
            | EditorQuery::FacesNearPlaces { .. } => MAX_EDITOR_QUERY_BYTES_PER_CALL,
        };
        ANSWER_HEAD_BYTES
            .saturating_add(items)
            .min(MAX_EDITOR_QUERY_BYTES_PER_CALL)
    }

    /// The arguments as the `query` import takes them.
    #[doc(hidden)]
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
            EditorQuery::Route {
                backward,
                start,
                count,
            } => ints(&[i64::from(*backward), i64::from(*start), i64::from(*count)]),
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
            EditorTopic::Route => {
                none_of_ids()?;
                let &[backward, start, count] = ints else {
                    return Err(
                        "are not three numbers: the way (0 or 1), where to start and how many",
                    );
                };
                if !(0..=1).contains(&backward) {
                    return Err("name a way that is not 0 (forwards) or 1 (backwards)");
                }
                Ok(EditorQuery::Route {
                    backward: backward == 1,
                    start: number(start)?,
                    count: number(count)?,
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
                    [x_mm, z_mm, radius_mm, a, b, c] => Ok(EditorQuery::Gaps {
                        x_mm,
                        z_mm,
                        radius_mm,
                        rules_mm: Some([a, b, c]),
                    }),
                    _ => Err(
                        "are not three numbers (a place and a radius) or six (and the three distances)",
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

/// What every answer starts with: the state it is of, and how many items there are in all.
///
/// The revisions are the same numbers [`OverlayIn`](super::overlay3::OverlayIn) and
/// [`PanelIn`](super::calls::PanelIn) carry: an answer and a drawing made of the same revisions
/// are of the same state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Header {
    /// The course's revision: a number that changes with each change of the course.
    pub course_revision: u32,
    /// The document's revision: a number that changes with each change of the mode's documents.
    pub document_revision: u32,
    /// The selection's revision: a number that changes with each change of what is picked.
    pub selection_revision: u32,
    /// How many items the question has in all; the answer may hold a part of them. 1 for the
    /// questions answered with one record.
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

/// The answer of an editor query: the state the answer is of, and the items asked for.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EditorAnswer<T> {
    /// The revisions the answer is of, and how many items there are in all.
    pub header: Header,
    /// The items, in the order the query names them.
    pub items: Vec<T>,
}

mod sealed {
    /// Only this crate's records answer editor queries.
    pub trait Sealed {}
}

/// A record an editor query answers with; [`guest::editor_query`](crate::guest::editor_query)
/// reads the answer as records of this type.
///
/// | Record | Answers |
/// | --- | --- |
/// | [`Info`] | [`EditorQuery::Info`] |
/// | [`FaceRecord`] | [`EditorQuery::Faces`], [`EditorQuery::FacesNear`], [`EditorQuery::FacesOfOrigin`] |
/// | [`PointRecord`] | [`EditorQuery::Points`] |
/// | [`SelectionRecord`] | [`EditorQuery::Selection`] |
/// | [`CameraRecord`] | [`EditorQuery::Camera`] |
/// | [`HitRecord`] | [`EditorQuery::Pick`] |
/// | [`GapRecord`] | [`EditorQuery::Gaps`] |
/// | [`EntryRecord`] | [`EditorQuery::Document`] |
/// | [`CheckpointRecord`] | [`EditorQuery::Route`] |
///
/// The list is the crate's: a program cannot add a record type of its own.
pub trait EditorItem: Sized + sealed::Sealed {
    /// The topics whose answers are made of these records.
    #[doc(hidden)]
    const TOPICS: &'static [EditorTopic];

    /// One record of an answer, from its fields.
    #[doc(hidden)]
    fn read_item(fields: &mut Fields<'_>) -> Option<Self>;
}

/// Makes a record type the answer of its topics.
macro_rules! item_of {
    ($record:ty, $($topic:expr),+) => {
        impl sealed::Sealed for $record {}

        impl EditorItem for $record {
            const TOPICS: &'static [EditorTopic] = &[$($topic),+];

            fn read_item(fields: &mut Fields<'_>) -> Option<Self> {
                <$record>::read(fields)
            }
        }
    };
}

item_of!(Info, EditorTopic::Info);
item_of!(
    FaceRecord,
    EditorTopic::Faces,
    EditorTopic::FacesNear,
    EditorTopic::FacesOfOrigin,
    EditorTopic::FacesByNumber,
    EditorTopic::FacesNearPlaces
);
item_of!(
    PointRecord,
    EditorTopic::Points,
    EditorTopic::PointsByNumber
);
item_of!(SelectionRecord, EditorTopic::Selection);
item_of!(CameraRecord, EditorTopic::Camera);
item_of!(HitRecord, EditorTopic::Pick);
item_of!(GapRecord, EditorTopic::Gaps);
item_of!(EntryRecord, EditorTopic::Document);
item_of!(CheckpointRecord, EditorTopic::Route);

/// The answer of `topic` in `bytes`, its items read as `T`. `None`: not an answer of the topic.
#[doc(hidden)]
pub fn read_answer_of<T: EditorItem>(bytes: &[u8], topic: EditorTopic) -> Option<EditorAnswer<T>> {
    let (header, items) = read_answer(bytes, topic, T::read_item)?;
    Some(EditorAnswer { header, items })
}

/// Reads the answer of an editor topic: its header and its items, each read with `read`. `None`:
/// not an answer of the topic (a record that is cut, or not the topic's).
#[doc(hidden)]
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

/// The answer of [`EditorQuery::Info`]: the course as a whole.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Info {
    /// How many faces the course has: they are numbered from 0.
    pub faces: u32,
    /// How many points the course has: they are numbered from 0.
    pub points: u32,
    /// Course units in a metre: 65 536.
    pub units_per_metre: u32,
    /// The least x, y and z of the course's points, in course units; zeros for a course with no
    /// point.
    pub min: [i32; 3],
    /// The greatest x, y and z of the course's points.
    pub max: [i32; 3],
    /// Where the course's faces came from, as the course builder named its sources
    /// ([`Origins`](crate::built::Origins)): [`FaceRecord::origin_source`] is a place in this list.
    /// Empty for a course with no such names.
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

    #[doc(hidden)]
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

/// The point number of a corner a face does not have (a triangle's fourth) in
/// [`FaceRecord::corners`].
pub const NO_CORNER: u32 = u32::MAX;

/// A face of the course: its record's fields as the course file has them, and where it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct FaceRecord {
    /// The face's number.
    pub number: u32,
    /// The record's first byte: below 16 a drawn face (the low three bits are its picture's
    /// corner order), 0xFF a marker (a checkpoint, an object's place).
    pub kind: u8,
    /// The face's texture, as its place in the course's table; for a marker, the marker's kind
    /// (its record's second byte).
    pub texture: u16,
    /// The texture of the picture over the face's own; 0 for none (and for a marker).
    pub second_texture: u16,
    /// The face's switch bits (solid wall, no driving, wet surface, ...).
    pub switches: u16,
    /// The point numbers of the face's corners in its order, [`NO_CORNER`] for a corner the face
    /// does not have.
    pub corners: [u32; 4],
    /// The light of each corner, 0 (dark) to 255 (full).
    pub lights: [u8; 4],
    /// Where the face came from: a place in [`Info::sources`]. With no sources, 0.
    pub origin_source: u16,
    /// The face's number in its source. With no sources, the face's own number.
    pub origin_number: u32,
    /// Whether the face is hidden in the editor's view now.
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

    #[doc(hidden)]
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

/// A point of the course ([`EditorQuery::Points`]): the corners of faces are points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PointRecord {
    /// The point's number.
    pub number: u32,
    /// Its place, in course units.
    pub place: [i32; 3],
}

impl PointRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.number);
        write_place(out, &self.place);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<PointRecord> {
        Some(PointRecord {
            number: f.u32()?,
            place: read_place(f)?,
        })
    }
}

/// A checkpoint of the course's route ([`EditorQuery::Route`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CheckpointRecord {
    /// The checkpoint's place in the route, from 0.
    pub number: u32,
    /// The number of the course's face that is its marker.
    pub face: u32,
    /// Where it is, in course units.
    pub place: [i32; 3],
}

impl CheckpointRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.number).u32(self.face);
        write_place(out, &self.place);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<CheckpointRecord> {
        Some(CheckpointRecord {
            number: f.u32()?,
            face: f.u32()?,
            place: read_place(f)?,
        })
    }
}

/// The answer of [`EditorQuery::Selection`]: what the player has picked.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SelectionRecord {
    /// The faces picked, by number, at most [`MAX_EDITOR_SELECTION`].
    pub faces: Vec<u32>,
    /// The corner places picked, in course units, in the order they were picked, at most
    /// [`MAX_EDITOR_SELECTION`].
    pub places: Vec<[i32; 3]>,
    /// The face under the cursor, if it is over one.
    pub hover: Option<u32>,
    /// The tool in hand: one of the mode's tools by its id, or the editor's own name for its tool.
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

    #[doc(hidden)]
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

/// The answer of [`EditorQuery::Camera`]: where the editor looks from, and how the last frame
/// turned the course into the screen.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CameraRecord {
    /// The camera's place, in course units.
    pub place: [i32; 3],
    /// Which way it looks across the ground, in radians.
    pub yaw: f32,
    /// How far it looks up or down, in radians.
    pub pitch: f32,
    /// How fast it flies, in metres a second.
    pub speed: f32,
    /// The last frame's view: its 4 x 4 matrix, as the frame has it.
    pub matrix: [f32; 16],
    /// The last frame's scale from the matrix's space to screen pixels.
    pub scale: f32,
    /// The last frame's centre on the screen, in pixels.
    pub centre: [f32; 2],
    /// The game screen's width and height, in pixels.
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

    #[doc(hidden)]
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

/// A face the line of sight of [`EditorQuery::Pick`] meets.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct HitRecord {
    /// The face's number.
    pub face: u32,
    /// How far from the camera, in metres.
    pub distance: f32,
    /// Where the line meets the face, in course units.
    pub place: [i32; 3],
    /// The face's normal, one unit long, from its first three corners; zeros for a marker.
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

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<HitRecord> {
        Some(HitRecord {
            face: f.u32()?,
            distance: f.f32()?,
            place: read_place(f)?,
            normal: [f.f32()?, f.f32()?, f.f32()?],
        })
    }
}

/// A stretch of a face's edge that no other face covers ([`EditorQuery::Gaps`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct GapRecord {
    /// The face whose edge it is.
    pub face: u32,
    /// Where the stretch begins, in course units.
    pub from: [i32; 3],
    /// Where it ends.
    pub to: [i32; 3],
}

impl GapRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.face);
        write_place(out, &self.from);
        write_place(out, &self.to);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<GapRecord> {
        Some(GapRecord {
            face: f.u32()?,
            from: read_place(f)?,
            to: read_place(f)?,
        })
    }
}

/// An entry of a document ([`EditorQuery::Document`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EntryRecord {
    /// The entry's id: what [`Op::Replace`](super::ops::Op::Replace),
    /// [`Op::Remove`](super::ops::Op::Remove) and [`Op::Move`](super::ops::Op::Move) name it by.
    pub id: u32,
    /// Its kind ([`EntryKind::id`](super::entry::EntryKind::id)).
    pub kind: u16,
    /// The values of its fields: [`decode_payload`](super::entry::decode_payload) reads them.
    pub payload: Vec<u8>,
    /// The entry waits for a build: it is of [`Phase::BeforeBuild`](super::entry::Phase::BeforeBuild)
    /// and the course shown was built before it was made or last changed (the player builds the
    /// course again when they choose). A mode's drawing may show what it will do meanwhile.
    pub waiting: bool,
}

impl EntryRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.id)
            .u16(self.kind)
            .blob(&self.payload)
            .u8(u8::from(self.waiting));
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<EntryRecord> {
        Some(EntryRecord {
            id: f.u32()?,
            kind: f.u16()?,
            payload: f.blob()?.to_vec(),
            waiting: f.u8()? != 0,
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
        assert_eq!(EditorTopic::from_code(46), None);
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
                rules_mm: Some([300, 250, 500]),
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
            EditorQuery::Route {
                backward: false,
                start: 0,
                count: 4096,
            },
            EditorQuery::Route {
                backward: true,
                start: 300,
                count: 2,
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
        // No way, and a way that is neither.
        assert!(EditorQuery::from_args(EditorTopic::Route, &ints(&[0, 5])).is_err());
        assert!(EditorQuery::from_args(EditorTopic::Route, &ints(&[2, 0, 5])).is_err());
    }

    #[test]
    fn a_checkpoint_takes_the_bytes_the_room_counts_for_it() {
        let checkpoint = CheckpointRecord {
            number: 3,
            face: 70_000,
            place: [-5, 6, 7],
        };
        let mut block = crate::block::BlockWriter::new();
        let empty = block.clone().finish().len();
        let mut out = Out::new(1);
        checkpoint.write(&mut out);
        block
            .record_out(EditorTopic::Route.item_tag(), out)
            .unwrap();
        let bytes = block.finish();
        assert_eq!(bytes.len() - empty, ANSWER_CHECKPOINT_BYTES);
        let query = EditorQuery::Route {
            backward: false,
            start: 0,
            count: 10,
        };
        assert_eq!(
            query.answer_room(),
            ANSWER_HEAD_BYTES + 10 * ANSWER_CHECKPOINT_BYTES
        );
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
                waiting: true,
            },
            EntryRecord::write,
            EntryRecord::read,
        );
    }

    #[test]
    fn an_answer_is_read_as_the_records_of_its_topic_and_no_other() {
        let header = Header {
            course_revision: 1,
            document_revision: 2,
            selection_revision: 3,
            total: 1,
        };
        let point = PointRecord {
            number: 7,
            place: [1, 2, 3],
        };
        let mut block = crate::block::BlockWriter::new();
        let mut out = Out::new(1);
        header.write(&mut out);
        block.record_out(Header::TAG, out).unwrap();
        let mut out = Out::new(1);
        point.write(&mut out);
        block
            .record_out(EditorTopic::Points.item_tag(), out)
            .unwrap();
        let bytes = block.finish();
        let answer = read_answer_of::<PointRecord>(&bytes, EditorTopic::Points).unwrap();
        assert_eq!((answer.header, answer.items), (header, vec![point]));
        assert_eq!(
            read_answer_of::<FaceRecord>(&bytes, EditorTopic::Faces),
            None
        );
        assert!(PointRecord::TOPICS.contains(&EditorQuery::Points { start: 0, count: 1 }.topic()));
        assert!(!FaceRecord::TOPICS.contains(&EditorTopic::Points));
    }

    #[test]
    fn a_selection_that_lies_about_its_size_reads_as_nothing() {
        // 8193 faces over no bytes, and a count that is far more than what is left.
        for n in [MAX_EDITOR_SELECTION as u32 + 1, 100] {
            let bytes = n.to_le_bytes();
            assert!(SelectionRecord::read(&mut Fields::new(&bytes)).is_none());
        }
    }

    /// The bytes `write` takes as one record of an answer, as the game writes it.
    fn record_bytes(write: impl Fn(&mut Out)) -> usize {
        let mut out = Out::new(1);
        write(&mut out);
        let mut block = crate::block::BlockWriter::new();
        block.record(1, &out.finish().unwrap()).unwrap();
        block.finish().len() - crate::block::HEADER_BYTES
    }

    #[test]
    fn the_answers_sizes_are_the_records_largest_encodings() {
        // Every field at its largest: a wall added by an entry (its source and number in it
        // set), hidden, with four corners. A field added to a record fails here until the
        // record's constant counts it.
        let face = FaceRecord {
            number: u32::MAX,
            kind: u8::MAX,
            texture: u16::MAX,
            second_texture: u16::MAX,
            switches: u16::MAX,
            corners: [u32::MAX - 1; 4],
            lights: [u8::MAX; 4],
            origin_source: u16::MAX,
            origin_number: u32::MAX,
            hidden: true,
        };
        assert_eq!(record_bytes(|o| face.write(o)), ANSWER_FACE_BYTES);
        let point = PointRecord {
            number: u32::MAX,
            place: [i32::MIN; 3],
        };
        assert_eq!(record_bytes(|o| point.write(o)), ANSWER_POINT_BYTES);
        let hit = HitRecord {
            face: u32::MAX,
            distance: f32::MAX,
            place: [i32::MAX; 3],
            normal: [1.0; 3],
        };
        assert_eq!(record_bytes(|o| hit.write(o)), ANSWER_HIT_BYTES);
        let gap = GapRecord {
            face: u32::MAX,
            from: [i32::MAX; 3],
            to: [i32::MIN; 3],
        };
        assert_eq!(record_bytes(|o| gap.write(o)), ANSWER_GAP_BYTES);
        let camera = CameraRecord {
            place: [i32::MAX; 3],
            yaw: 1.0,
            pitch: 1.0,
            speed: 1.0,
            matrix: [1.0; 16],
            scale: 1.0,
            centre: [1.0; 2],
            screen: [u32::MAX; 2],
        };
        assert_eq!(record_bytes(|o| camera.write(o)), ANSWER_CAMERA_BYTES);
        let checkpoint = CheckpointRecord {
            number: u32::MAX,
            face: u32::MAX,
            place: [i32::MIN; 3],
        };
        assert_eq!(
            record_bytes(|o| checkpoint.write(o)),
            ANSWER_CHECKPOINT_BYTES
        );
        let header = Header {
            course_revision: u32::MAX,
            document_revision: u32::MAX,
            selection_revision: u32::MAX,
            total: u32::MAX,
        };
        assert_eq!(
            crate::block::HEADER_BYTES + record_bytes(|o| header.write(o)),
            ANSWER_HEAD_BYTES
        );
    }

    #[test]
    fn the_room_holds_every_answer_and_never_more_than_a_call_takes() {
        // The faces near places (as many as the course has round them), the selection, the
        // documents and the course's facts are bounded only by a call's bytes.
        let unbounded = [
            EditorQuery::FacesNearPlaces {
                radius_mm: 40,
                places_mm: vec![[0, 0]],
            },
            EditorQuery::Selection,
            EditorQuery::Info,
            EditorQuery::Document {
                name: "joins".into(),
                start: 0,
                count: 1,
            },
        ];
        for query in unbounded {
            assert_eq!(query.answer_room(), MAX_EDITOR_QUERY_BYTES_PER_CALL);
        }
        let near = EditorQuery::FacesNear {
            x_mm: 0,
            z_mm: 0,
            radius_mm: 40,
        };
        assert_eq!(
            near.answer_room(),
            ANSWER_HEAD_BYTES + MAX_EDITOR_QUERY_FACES * ANSWER_FACE_BYTES
        );
        let thirteen = EditorQuery::FacesByNumber {
            numbers: vec![7; 13],
        };
        assert_eq!(
            thirteen.answer_room(),
            ANSWER_HEAD_BYTES + 13 * ANSWER_FACE_BYTES
        );
        let all = EditorQuery::Faces {
            start: 0,
            count: u32::MAX,
        };
        assert_eq!(all.answer_room(), MAX_EDITOR_QUERY_BYTES_PER_CALL);
        let route = EditorQuery::Route {
            backward: true,
            start: 0,
            count: MAX_EDITOR_QUERY_CHECKPOINTS as u32,
        };
        assert_eq!(
            route.answer_room(),
            ANSWER_HEAD_BYTES + MAX_EDITOR_QUERY_CHECKPOINTS * ANSWER_CHECKPOINT_BYTES
        );
    }
}
