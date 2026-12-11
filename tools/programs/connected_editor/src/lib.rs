//! The connected rally's join editor, as a mode of the stage editor. The player picks faces and
//! corner places with the editor's own tools; this program turns what is picked into entries of the
//! rally's document (`rc2k_joined::doc_entries`: hide a face, move a corner, lay a face, take a
//! picture, merge corners, and the four kinds that shape the road's land), and draws where entries
//! are. The course builder next to it applies the entries; the game keeps the document, its undo and
//! redo, and saves it.
//!
//! The program never holds the document. It is called with an event, asks the game what it needs
//! (queries) and answers with ops, which the game checks and applies.
#![deny(unsafe_code)]

mod cheap_hash;
mod merge;
mod ranges;
mod route;

use cheap_hash::CheapMap;
use merge::{CornerAt, merge_places};
use ranges::{runs, runs_near};
use rc2k_joined::Direction;
use rc2k_joined::course_joins;
use rc2k_joined::doc_entries::{self, DocEntry, JoinTo, MODE};
use rc2k_joined::editor_mode;
use rc2k_joined::join_doc;
use rc2k_joined::join_doc::Entry;
use rc2k_joined::join_edit::{
    ANY_KIND, CornerLightText, CornerRefText, CornerText, FaceRef, FacesOverText,
    FacesSwitchesText, FacesTextureText, LayText, LightBy, MOST_FACES as MOST_ENTRY_FACES, MergeAt,
    MergeText, OBJECT_KIND, SculptText,
};
use rc2k_joined::joins::ObjectText;
use rc2k_joined::sculpt_edit::{self, SculptMove};
use rc2k_joined::stage_names::StageNames;
use rc2k_program::action::Action;
use rc2k_program::block::BlockWriter;
use rc2k_program::editor::calls::{
    DocParseIn, EditorCallIn, HostEditIn, OpenIn, SculptedPlace, TranslateIn,
};
use rc2k_program::editor::circle::round;
use rc2k_program::editor::fade;
use rc2k_program::editor::ops::{Op, ParsedEntry, entries_reply, ops_reply};
use rc2k_program::editor::overlay3::{MarkerShape, Overlay3Cmd, overlay_reply};
use rc2k_program::editor::query::{
    EditorQuery, EditorTopic, EntryRecord, FaceRecord, Info, NO_CORNER, PointRecord,
    SelectionRecord, read_answer,
};
use rc2k_program::event::Event;
use rc2k_program::guest::{Failure, Level, editor_query, log};
use rc2k_program::limits::MAX_EDITOR_QUERIES_PER_CALL;
use rc2k_program::menu::{
    EntriesIn, EntriesOut, Entry as MenuEntry, Order, PickIn, Place, Visibility,
};
use rc2k_program::page::{Page, Widget};
use rc2k_program::pairing;
use rc2k_program::registration::{InitOut, Param, Registration};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The handlers of the menu's entries and picks (the mode's own are `editor_mode`'s).
const ENTRIES: u32 = 2;
const PICK: u32 = 3;
/// The handlers of the rolling progress bar's HUD piece and of the debug window's section.
const ROUTE_BAR: u32 = 6;
const DEBUG: u32 = 7;
/// The piece's id in the mod's manifest.
const ROUTE_BAR_PIECE: &str = "route_bar";

/// Room for an answer that is a document's entries.
const ROOM: usize = 192 << 10;
/// Room for the answer to the questions that give a few records (counts, the selection).
const SMALL_ROOM: usize = 16 << 10;
/// Room for each record of a run of faces or points an answer may have (with its header besides).
const FACE_ROOM: usize = 64;
const POINT_ROOM: usize = 24;
/// The most faces one command works on.
const MOST_FACES: usize = 12;
/// The most faces of a strip one collapse works on (its places are asked for in as many
/// questions as the call allows).
const MOST_STRIP_FACES: usize = 48;
/// The most faces one of the editor's own edits (a texture from the list, the switches) is made
/// entries of: the faces are asked for in a few questions, and each entry names a dozen of them.
const MOST_TRANSLATED: usize = 96;
/// How near, in thousandths of a metre, a face's corner is to a place that it is at it.
const NEAR_MM: i64 = 40;
/// The widest circle (its radius, in thousandths of a metre) of faces one question asks for.
const MOST_ROUND_MM: i64 = 200_000;
/// The most points one question asks for (the game's limit of one answer is 4096).
const POINT_SPAN: u32 = 2048;
/// The most faces one question asks for.
const FACE_SPAN: u32 = 64;
/// The questions kept for the corners of the faces whose centres a drawing asks (a range for the
/// corners of each face, which are close together).
const MOST_POINT_QUESTIONS: usize = 3 * 4;
/// The most points between two a question asks for that it also asks for.
const POINT_GAP: u32 = 8;
/// The most places one command works on: each takes a question of the call's few (a merge entry
/// holds a corner of each).
const MOST_PLACES: usize = doc_entries::MOST_MERGED;
/// The questions a merge of places leaves for the rest of its call: the course's counts, the
/// points of the faces round the places, and the selection.
const RUNG_RESERVE: usize = 5;
/// Course units in a metre.
const UNITS: f64 = 65536.0;

thread_local! {
    /// How many questions the call being answered has asked the game.
    static ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A call begins: it has asked nothing yet.
fn begin_call() {
    ASKED.with(|a| a.set(0));
}

/// How many more questions the call may ask the game (the game allows a few to one call).
fn questions_left() -> usize {
    (MAX_EDITOR_QUERIES_PER_CALL - ASKED.with(std::cell::Cell::get)) as usize
}

/// Asks the game `query`, counted against the call's questions; refused, in words, once they are
/// used.
fn ask(query: &EditorQuery) -> Result<Vec<u8>, String> {
    if questions_left() == 0 {
        return Err("the command needs more questions than the game allows a call".into());
    }
    ASKED.with(|a| a.set(a.get() + 1));
    let room = match query {
        EditorQuery::Document { .. } => ROOM,
        EditorQuery::Faces { count, .. } => SMALL_ROOM + *count as usize * FACE_ROOM,
        EditorQuery::Points { count, .. } => SMALL_ROOM + *count as usize * POINT_ROOM,
        // These give the faces within a few millimetres of a place: a handful.
        _ => SMALL_ROOM * 4,
    };
    editor_query(query, room).map_err(|e| e.to_string())
}

/// A picked place and the corners of the faces that have one there.
type PlaceCorners = (Vec<(FaceRecord, usize)>, [i32; 3]);

thread_local! {
    /// The target the mode is open on.
    static TARGET: RefCell<String> = const { RefCell::new(String::new()) };
    /// What the overlay has found out about stage faces' centres, for the stages in `SOURCES`.
    static CENTRES: RefCell<Centres> = RefCell::new(CheapMap::default());
    /// The sources (the stages) of the course the centres are of.
    static SOURCES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The marks the entries' texts give, by the entries' kind and payload.
    static READ: RefCell<HashMap<u16, CheapMap<Vec<u8>, Rc<RefCell<Read>>>>> = RefCell::new(HashMap::new());
    /// How many times the centres were dropped (the entries' records are made again after).
    static EPOCH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn status(text: impl Into<String>, refused: bool) -> Op {
    Op::Status {
        text: text.into(),
        refused,
    }
}

fn init() -> Result<InitOut, Failure> {
    Ok(InitOut {
        registrations: vec![
            Registration {
                event: Event::MenuEntries,
                handler: ENTRIES,
                param: Param::Place(Place::ModsPages),
            },
            Registration {
                event: Event::MenuPick,
                handler: PICK,
                param: Param::None,
            },
            Registration {
                event: Event::HudFrame,
                handler: ROUTE_BAR,
                param: Param::Piece(ROUTE_BAR_PIECE.into()),
            },
            Registration {
                event: Event::DebugSection,
                handler: DEBUG,
                param: Param::None,
            },
        ],
        modes: vec![editor_mode::mode()],
        ..Default::default()
    })
}

/// The mod's page lists the documents of the drives whose course the mod builds (the game gives
/// them: the rally files decide, not this program).
fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let input = EntriesIn::parse(input)
        .ok_or_else(|| Failure("the entries' input does not read".into()))?;
    EntriesOut {
        add: input
            .drive_documents
            .into_iter()
            .map(|document| MenuEntry {
                label: format!("Joins: {}", document.title),
                key: document.target,
                order: Order::Last,
                enabled: true,
                visibility: Visibility::Shown,
            })
            .collect(),
        ..Default::default()
    }
    .block()
    .map_err(|e| Failure(format!("the entries do not fit a block: {e:?}")))
}

/// A pick of the mod's page: only the documents the page lists are in it, and the game says which
/// of them is a drive it can open.
fn pick(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let pick =
        PickIn::parse(input).ok_or_else(|| Failure("the pick's input does not read".into()))?;
    Action::OpenEditor {
        mode: MODE.into(),
        target: pick.pick.key,
    }
    .block()
    .map_err(|e| Failure(format!("the action does not fit a block: {e:?}")))
}

// ---- what the game says about the course -----------------------------------------------------

fn info() -> Result<Info, String> {
    let bytes = ask(&EditorQuery::Info).map_err(|e| format!("the course: {e}"))?;
    let (_, mut items) = read_answer(&bytes, EditorTopic::Info, Info::read)
        .ok_or("the course's counts do not read")?;
    let info = items
        .pop()
        .ok_or_else(|| "the course has no counts".to_owned())?;
    // The document names a mod's stages by their ids: the course says which numbers they have now.
    StageNames::of_labels(info.sources.iter().map(String::as_str))?.put_in_force();
    Ok(info)
}

fn selection() -> Result<SelectionRecord, String> {
    let bytes = ask(&EditorQuery::Selection).map_err(|e| format!("the selection: {e}"))?;
    let (_, mut items) = read_answer(&bytes, EditorTopic::Selection, SelectionRecord::read)
        .ok_or("the selection does not read")?;
    items.pop().ok_or_else(|| "no selection".to_owned())
}

/// The faces numbered `numbers`, in that order: each question asks for a run of faces close
/// together in the course.
fn faces(numbers: &[u32]) -> Result<Vec<FaceRecord>, String> {
    let ranges = runs(numbers, FACE_SPAN);
    if ranges.len() > questions_left() {
        return Err("the faces are spread over too much of the course to look at".into());
    }
    let mut found: HashMap<u32, FaceRecord> = HashMap::new();
    for (first, last) in ranges {
        let bytes = ask(&EditorQuery::Faces {
            start: first,
            count: last - first + 1,
        })
        .map_err(|e| format!("faces {first} to {last}: {e}"))?;
        let (_, items) = read_answer(&bytes, EditorTopic::Faces, FaceRecord::read)
            .ok_or("a face does not read")?;
        found.extend(items.into_iter().map(|f| (f.number, f)));
    }
    numbers
        .iter()
        .map(|n| {
            found
                .get(n)
                .copied()
                .ok_or_else(|| format!("face {n} is not there"))
        })
        .collect()
}

/// The corner points of a drawn face, in the engine's order (a triangle has three).
fn corners_of(f: &FaceRecord) -> Vec<u32> {
    if f.kind >= 0x10 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(4);
    for (k, &c) in f.corners.iter().enumerate() {
        if c != NO_CORNER && !(k == 3 && f.corners[..3].contains(&c)) {
            out.push(c);
        }
    }
    out
}

/// The faces with a corner near `place`.
fn faces_near(place: [i32; 3]) -> Result<Vec<FaceRecord>, String> {
    let mm = |u: i32| (i64::from(u) * 1000 + 32768).div_euclid(65536);
    let bytes = ask(&EditorQuery::FacesNear {
        x_mm: mm(place[0]),
        z_mm: mm(place[2]),
        radius_mm: NEAR_MM,
    })
    .map_err(|e| format!("the faces near a place: {e} (pick a place with fewer faces round it)"))?;
    let (_, faces) = read_answer(&bytes, EditorTopic::FacesNear, FaceRecord::read)
        .ok_or("the faces near a place do not read")?;
    Ok(faces)
}

/// Of `faces` (near `place`), their corners at it, as the game numbers them (a face whose corners
/// were brought together has two or more at one place); the points of the corners are in `points`.
fn corners_at(
    place: [i32; 3],
    faces: Vec<FaceRecord>,
    points: &Points,
) -> Vec<(FaceRecord, usize)> {
    let mut found = Vec::new();
    for f in faces {
        for (k, c) in corners_of(&f).iter().enumerate() {
            if points.get(*c) == Some(place) {
                found.push((f, k));
            }
        }
    }
    found
}

/// `here` (a place's corners) with one corner of each face: what a merge joins.
fn one_of_each_face(here: &[(FaceRecord, usize)]) -> Vec<(FaceRecord, usize)> {
    let mut out: Vec<(FaceRecord, usize)> = Vec::new();
    for (f, k) in here {
        if !out.iter().any(|(g, _)| g.number == f.number) {
            out.push((*f, *k));
        }
    }
    out
}

/// Points of the course the command has asked for.
#[derive(Default)]
struct Points {
    places: HashMap<u32, [i32; 3]>,
}

impl Points {
    fn get(&self, n: u32) -> Option<[i32; 3]> {
        self.places.get(&n).copied()
    }

    /// Asks for the points `numbers` name, in as few questions as can be (the calls' few are
    /// shared with the other questions): refused when the points are too spread to ask for.
    fn fetch(&mut self, numbers: &[u32]) -> Result<(), String> {
        self.fetch_ranges(numbers, |wanted| runs(wanted, POINT_SPAN))
    }

    /// The same, in ranges that hold few points not asked for (each question's answer costs the
    /// program what it reads): for the few corners of a drawing, which are close in small groups.
    fn fetch_near(&mut self, numbers: &[u32]) -> Result<(), String> {
        self.fetch_ranges(numbers, |wanted| runs_near(wanted, POINT_SPAN, POINT_GAP))
    }

    fn fetch_ranges(
        &mut self,
        numbers: &[u32],
        ranges_of: impl FnOnce(&[u32]) -> Vec<(u32, u32)>,
    ) -> Result<(), String> {
        let wanted: Vec<u32> = numbers
            .iter()
            .copied()
            .filter(|n| !self.places.contains_key(n))
            .collect();
        let ranges = ranges_of(&wanted);
        if ranges.len() > questions_left() {
            return Err("the faces there are spread over too much of the course to look at".into());
        }
        for (first, last) in ranges {
            let bytes = ask(&EditorQuery::Points {
                start: first,
                count: last - first + 1,
            })
            .map_err(|e| format!("points {first} to {last}: {e}"))?;
            let (_, items) = read_answer(&bytes, EditorTopic::Points, PointRecord::read)
                .ok_or("the points do not read")?;
            for p in items {
                self.places.insert(p.number, p.place);
            }
        }
        Ok(())
    }
}

/// A face's centre in metres, rounded to hundredths (how the builder finds a face it made again),
/// from the places of its corners.
fn centre_from(corners: &[[i32; 3]]) -> [f64; 3] {
    let mut sum = [0.0f64; 3];
    for p in corners {
        for k in 0..3 {
            sum[k] += f64::from(p[k]) / UNITS;
        }
    }
    let n = corners.len().max(1) as f64;
    sum.map(|s| (s / n * 100.0).round() / 100.0)
}

/// A face's centre in metres, rounded to hundredths, from the points the command has asked for.
fn centre_of(f: &FaceRecord, points: &Points) -> Result<[f64; 3], String> {
    let corners = corners_of(f)
        .iter()
        .map(|c| points.get(*c).ok_or("a corner's point is not known"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(centre_from(&corners))
}

/// How a face is named in the document: a stage's face by its stage and number, a face the builder
/// made by where its centre is (as its corners are now, `corners`) and its picture.
fn name_at(f: &FaceRecord, sources: &[String], corners: &[[i32; 3]]) -> FaceRef {
    match stage_of(f, sources) {
        Some(stage) => FaceRef {
            stage: Some(stage),
            face: Some(f.origin_number),
            kind: ANY_KIND,
            ..FaceRef::default()
        },
        None => FaceRef {
            centre: Some(centre_from(corners)),
            kind: f.texture,
            ..FaceRef::default()
        },
    }
}

/// The stage a face is of, when it is one of a stage's own.
fn stage_of(f: &FaceRecord, sources: &[String]) -> Option<u32> {
    (f.origin_source != 0)
        .then(|| sources.get(usize::from(f.origin_source)))
        .flatten()
        .and_then(|s| course_joins::parse_label(s))
        .map(|(tag, _)| tag)
}

/// How a face is named in the document as the course is now.
fn name_of(f: &FaceRecord, sources: &[String], points: &Points) -> Result<FaceRef, String> {
    let corners = corners_of(f)
        .iter()
        .map(|c| points.get(*c).ok_or("a corner's point is not known"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(name_at(f, sources, &corners))
}

/// The stages of the course in the order driven: the builder lists them first among the sources
/// (`stage 41`), whether a face of theirs is left or not.
fn course_places(sources: &[String]) -> Vec<(u32, Direction)> {
    sources
        .iter()
        .skip(1)
        .map_while(|s| course_joins::course_place(s))
        .collect()
}

/// The join an entry about faces named `names` is filed under: the join after the place of the
/// first stage face named (the one before it for the last stage; the course's first join when no
/// face is a stage's). A course that takes each stage once and goes one way names it by its first
/// stage alone; any other names both stages and the ends it joins, so that the entry holds
/// wherever the course has that join.
fn join_of(names: &[&FaceRef]) -> Result<(u32, Option<JoinTo>), String> {
    let places = course_places(&info()?.sources);
    if places.len() < 2 {
        return Err("the course names no stage of its own".into());
    }
    let tags: Vec<u32> = places.iter().map(|p| p.0).collect();
    let ids: Vec<u32> = tags.iter().map(|&t| course_joins::identity_of(t)).collect();
    let ways: Vec<Direction> = places.iter().map(|p| p.1).collect();
    let stage = names.iter().find_map(|n| n.stage);
    let at = stage.and_then(|s| tags.iter().position(|&t| t == s));
    let first = match at {
        Some(p) if p + 1 == tags.len() => p - 1,
        Some(p) => p,
        None => 0,
    };
    if !course_joins::is_extended(&ids, &ways) {
        return Ok((ids[first], None));
    }
    Ok((
        ids[first],
        Some(JoinTo {
            stage: ids[first + 1],
            ends: course_joins::ends_of(ways[first], ways[first + 1]),
        }),
    ))
}

fn entry_op(entry: Entry, names: &[&FaceRef]) -> Result<Op, String> {
    let (join, to) = join_of(names)?;
    let doc = DocEntry { join, to, entry };
    let (kind, payload) = doc_entries::encode(&doc)?;
    Ok(Op::Add { kind, payload })
}

// ---- the commands ----------------------------------------------------------------------------------

/// The faces picked, with their names.
fn picked_faces(points: &mut Points) -> Result<Vec<(u32, FaceRecord, FaceRef)>, String> {
    let picked = selection()?;
    if picked.faces.is_empty() {
        return Err("pick a face first".into());
    }
    if picked.faces.len() > MOST_FACES {
        return Err(format!("pick {MOST_FACES} faces at most"));
    }
    let sources = info()?.sources;
    let records = faces(&picked.faces)?;
    let numbers: Vec<u32> = records.iter().flat_map(corners_of).collect();
    points.fetch(&numbers)?;
    let mut out = Vec::new();
    for (n, f) in picked.faces.iter().zip(records) {
        if f.kind >= 0x10 {
            return Err(format!(
                "face {n} is a marker: only drawn faces take entries"
            ));
        }
        let name = name_of(&f, &sources, points)?;
        out.push((*n, f, name));
    }
    Ok(out)
}

/// The faces numbered `numbers`, drawn ones, with their names (the places of a stage's face's
/// corners are not asked for: its name has none).
fn named_faces(numbers: &[u32]) -> Result<Vec<FaceRef>, String> {
    named_records(numbers).map(|(names, _)| names)
}

/// The faces numbered `numbers` as `named_faces` has them, with their records.
fn named_records(numbers: &[u32]) -> Result<(Vec<FaceRef>, Vec<FaceRecord>), String> {
    if numbers.is_empty() {
        return Err("pick a face first".into());
    }
    if numbers.len() > MOST_TRANSLATED {
        return Err(format!("pick {MOST_TRANSLATED} faces at most"));
    }
    let sources = info()?.sources;
    let records = faces(numbers)?;
    let mut points = Points::default();
    let corners: Vec<u32> = records
        .iter()
        .filter(|f| stage_of(f, &sources).is_none())
        .flat_map(corners_of)
        .collect();
    points.fetch(&corners)?;
    let names = numbers
        .iter()
        .zip(&records)
        .map(|(n, f)| {
            if f.kind >= 0x10 {
                return Err(format!(
                    "face {n} is a marker: only drawn faces take entries"
                ));
            }
            name_of_known(f, &sources, &points)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((names, records))
}

/// A face's name, the places of its corners being known when it needs them.
fn name_of_known(f: &FaceRecord, sources: &[String], points: &Points) -> Result<FaceRef, String> {
    if stage_of(f, sources).is_some() {
        return Ok(name_at(f, sources, &[]));
    }
    name_of(f, sources, points)
}

/// One of the editor's own edits made entries of the document: a texture of the course's
/// table (named by its kind), switch bits put on and taken off, or the corners' light set or stepped. A dozen faces to an entry; one
/// undo step for all.
fn translate(call: &TranslateIn) -> Vec<Op> {
    let made = match &call.edit {
        HostEditIn::Texture { kind, faces, .. } => faces_entries(
            faces,
            |names| {
                Entry::FacesTexture(FacesTextureText {
                    faces: names,
                    texture: *kind,
                    // The editor's own texture list sets the face's own picture; a picture over
                    // it is set apart.
                    first_only: true,
                    order: None,
                    second_order: None,
                    record: None,
                })
            },
            format!("faces given the texture of kind {kind}"),
        ),
        HostEditIn::Placed {
            kind,
            record,
            faces,
        } => placed(*kind, record.as_deref(), faces),
        HostEditIn::TextureAdd { kind, record } => texture_add(*kind, record.as_deref()),
        HostEditIn::Switches { set, clear, faces } => faces_entries(
            faces,
            |names| {
                Entry::FacesSwitches(FacesSwitchesText {
                    faces: names,
                    set: *set,
                    clear: *clear,
                })
            },
            format!(
                "switches of faces ({})",
                match (*set, *clear) {
                    (set, 0) => format!("{set:#x} put on"),
                    (0, clear) => format!("{clear:#x} taken off"),
                    (set, clear) => format!("{set:#x} put on, {clear:#x} taken off"),
                }
            ),
        ),
        HostEditIn::OverTexture { kind, faces, .. } => faces_entries(
            faces,
            |names| {
                Entry::FacesOver(FacesOverText {
                    faces: names,
                    texture: Some(*kind),
                })
            },
            format!("faces given the picture over of kind {kind}"),
        ),
        HostEditIn::OverRemove { faces } => faces_entries(
            faces,
            |names| {
                Entry::FacesOver(FacesOverText {
                    faces: names,
                    texture: None,
                })
            },
            "picture over taken off faces".to_owned(),
        ),
        HostEditIn::OverOpacity(value) => opacity_places(Opacity::To(*value)),
        HostEditIn::OverFade => opacity_places(Opacity::Fade),
        HostEditIn::Hide { faces } => hide(faces),
        HostEditIn::Merge { place } => merge(u32::from(*place)),
        HostEditIn::MergePairs { place } => merge_pairs(u32::from(*place)),
        HostEditIn::Collapse { place, faces } => collapse(u32::from(*place), faces),
        HostEditIn::Move { by } => move_places(*by),
        HostEditIn::Laid {
            faces,
            switches,
            hides,
            objects,
        } => laid(faces, switches, hides, objects),
        HostEditIn::PutObject(object) => put_object(object),
        HostEditIn::ObjectsAway { at } => objects_away(at),
        HostEditIn::ObjectsMoved { at, by, turn } => objects_moved(at, *by, *turn),
        HostEditIn::Sculpted { moves } => sculpted(moves),
        HostEditIn::LightTo(value) => light_places(LightBy::To(*value)),
        HostEditIn::LightStep(by) => light_places(LightBy::Step(*by)),
        HostEditIn::LightCorners { lights, faces } => light_corners(*lights, faces),
    };
    made.unwrap_or_else(|why| vec![status(why, true)])
}

/// Faces given a texture of the course's table with its picture laid another way: one entry for
/// each dozen faces that are laid with the same corner orders, all one step.
fn placed(
    kind: u32,
    record: Option<&str>,
    faces: &[rc2k_program::editor::calls::PlacedFace],
) -> Result<Vec<Op>, String> {
    use rc2k_program::editor::calls::NO_ORDER;
    let given = |o: u8| (o != NO_ORDER).then_some(o);
    let mut groups: Vec<((Option<u8>, Option<u8>), Vec<u32>)> = Vec::new();
    for f in faces {
        let key = (given(f.order), given(f.second_order));
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, list)) => list.push(f.face),
            None => groups.push((key, vec![f.face])),
        }
    }
    let mut ops = Vec::new();
    for ((order, second_order), numbers) in &groups {
        let names = named_faces(numbers)?;
        for chunk in names.chunks(MOST_ENTRY_FACES) {
            let refs: Vec<&FaceRef> = chunk.iter().collect();
            ops.push(entry_op(
                Entry::FacesTexture(FacesTextureText {
                    faces: chunk.to_vec(),
                    texture: kind,
                    first_only: true,
                    order: *order,
                    second_order: *second_order,
                    record: record.map(str::to_owned),
                }),
                &refs,
            )?);
        }
    }
    let label = format!(
        "{} face(s) with their picture laid another way",
        faces.len()
    );
    Ok(vec![
        Op::Group {
            label: label.clone(),
            ops,
        },
        status(label, false),
    ])
}

/// A texture of the game's table added to the course's.
fn texture_add(kind: u32, record: Option<&str>) -> Result<Vec<Op>, String> {
    let label = format!("texture of kind {kind} added to the course's table");
    Ok(vec![
        Op::Group {
            label: label.clone(),
            ops: vec![entry_op(
                Entry::TextureAdd(rc2k_joined::join_edit::TextureAddText {
                    texture: kind,
                    record: record.map(str::to_owned),
                }),
                &[],
            )?],
        },
        status(label, false),
    ])
}

/// The entries `make` gives for the faces `numbers`, a dozen to an entry, as one step.
fn faces_entries(
    numbers: &[u32],
    make: impl Fn(Vec<FaceRef>) -> Entry,
    label: String,
) -> Result<Vec<Op>, String> {
    let names = named_faces(numbers)?;
    let mut ops = Vec::new();
    for chunk in names.chunks(MOST_ENTRY_FACES) {
        let refs: Vec<&FaceRef> = chunk.iter().collect();
        ops.push(entry_op(make(chunk.to_vec()), &refs)?);
    }
    let n = names.len();
    Ok(vec![
        Op::Group {
            label: label.clone(),
            ops,
        },
        status(format!("{n} face(s): {label}"), false),
    ])
}

/// How an object is named in the document: by where it stands (to the millimetre, as the document
/// keeps places), whoever made it: a stage, the builder or an entry.
fn object_name(at: [i32; 3]) -> FaceRef {
    object_name_at(at.map(|v| (f64::from(v) / UNITS * 1000.0).round() / 1000.0))
}

/// The name of the object standing at `at` metres.
fn object_name_at(at: [f64; 3]) -> FaceRef {
    FaceRef {
        centre: Some(at),
        kind: OBJECT_KIND,
        ..FaceRef::default()
    }
}

/// The entry of an object put on the course: its record, its pictures and where it stands.
fn object_entry(object: &rc2k_program::editor::calls::PutObject) -> Entry {
    let record: String = object.record.iter().map(|b| format!("{b:02x}")).collect();
    Entry::Object(ObjectText {
        kind: object.kind,
        at: object
            .at
            .map(|v| (f64::from(v) / UNITS * 1000.0).round() / 1000.0),
        turn: f64::from(object.turn),
        record: Some(record),
        skins: object.skins.clone(),
        pictures: object.pictures.clone(),
    })
}

/// An object put on the course.
fn put_object(object: &rc2k_program::editor::calls::PutObject) -> Result<Vec<Op>, String> {
    Ok(vec![
        Op::Group {
            label: "put an object".into(),
            ops: vec![entry_op(object_entry(object), &[])?],
        },
        status(format!("object {} put", object.kind), false),
    ])
}

/// The objects standing at `at` taken away.
fn objects_away(at: &[[i32; 3]]) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    for &place in at {
        ops.push(entry_op(Entry::Hide(object_name(place)), &[])?);
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "delete objects".into(),
            ops,
        },
        status(format!("{n} object(s) deleted from the joins"), false),
    ])
}

/// The objects standing at `at` moved by `by` (course units) and turned to `turn` degrees.
fn objects_moved(at: &[[i32; 3]], by: [i32; 3], turn: Option<i32>) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    for &place in at {
        ops.push(entry_op(
            Entry::Corner(CornerText {
                face: object_name(place),
                corner: 0,
                by: by.map(|v| f64::from(v) / UNITS),
                turn: turn.map(f64::from),
            }),
            &[],
        )?);
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "move objects".into(),
            ops,
        },
        status(format!("{n} object(s) moved"), false),
    ])
}

/// The ground a Sculpt stroke moved: entries of the places moved and how far, as many as the text
/// of each holds, told as one step.
fn sculpted(moves: &[SculptedPlace]) -> Result<Vec<Op>, String> {
    let mut seen = std::collections::HashSet::new();
    let mut list: Vec<SculptMove> = moves
        .iter()
        .map(|m| SculptMove {
            key: sculpt_edit::key_of(m.at),
            dy: m.dy,
        })
        // Two points within a hundredth of a metre of each other are one place.
        .filter(|m| m.dy != 0 && seen.insert(m.key))
        .collect();
    if list.is_empty() {
        return Err("the stroke moved nothing".into());
    }
    // Near places together: the distances in the text are short.
    list.sort_by_key(|m| (m.key[0], m.key[2], m.key[1]));
    let mut ops = Vec::new();
    for run in sculpt_edit::split(&list, sculpt_edit::MOST_CHARS) {
        ops.push(entry_op(
            Entry::Sculpt(SculptText {
                data: sculpt_edit::encode(&run),
            }),
            &[],
        )?);
    }
    let n = list.len();
    Ok(vec![
        Op::Group {
            label: "sculpt ground".into(),
            ops,
        },
        status(format!("{n} place(s) of ground sculpted"), false),
    ])
}

/// What a tool made: its faces laid by entries (each with its record and corners), the faces of the
/// course it took away, the objects it put, and the switches it changed on the faces beside them.
fn laid(
    faces: &[rc2k_program::editor::calls::LaidFace],
    switches: &[rc2k_program::editor::calls::SwitchChange],
    hides: &[u32],
    objects: &[rc2k_program::editor::calls::PutObject],
) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    for face in faces {
        let record: String = face.record.iter().map(|b| format!("{b:02x}")).collect();
        let entry = Entry::Lay(LayText {
            corner: face
                .corners
                .iter()
                .map(|c| c.map(|v| f64::from(v) / UNITS))
                .collect(),
            record,
            texture: face.texture,
            over: face.over,
        });
        ops.push(entry_op(entry, &[])?);
    }
    for object in objects {
        ops.push(entry_op(object_entry(object), &[])?);
    }
    let mut changed = 0;
    for change in switches {
        let made = faces_entries(
            &change.faces,
            |names| {
                Entry::FacesSwitches(FacesSwitchesText {
                    faces: names,
                    set: change.set,
                    clear: change.clear,
                })
            },
            "switches of faces".to_owned(),
        )?;
        // The group's own ops join this one's.
        for op in made {
            if let Op::Group { ops: inner, .. } = op {
                changed += inner.len();
                ops.extend(inner);
            }
        }
    }
    if !hides.is_empty()
        && let Op::Group { ops: inner, .. } = hide(hides)?.remove(0)
    {
        changed += inner.len();
        ops.extend(inner);
    }
    let n = faces.len();
    let objects = objects.len();
    Ok(vec![
        Op::Group {
            label: "lay faces".into(),
            ops,
        },
        status(
            format!(
                "{n} face(s) and {objects} object(s) laid{}",
                if changed > 0 {
                    " and the faces beside them changed"
                } else {
                    ""
                }
            ),
            false,
        ),
    ])
}

/// The faces `numbers` left out of the build.
fn hide(numbers: &[u32]) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    for name in &named_faces(numbers)? {
        ops.push(entry_op(Entry::Hide(name.clone()), &[name])?);
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "delete faces".into(),
            ops,
        },
        status(format!("{n} face(s) deleted from the joins"), false),
    ])
}

/// Every picked place with the corners of the faces that have one there.
fn picked_places(points: &mut Points) -> Result<Vec<PlaceCorners>, String> {
    let picked = selection()?;
    if picked.places.is_empty() {
        return Err("pick a corner place first".into());
    }
    if picked.places.len() > MOST_PLACES {
        return Err(format!("pick {MOST_PLACES} places at most"));
    }
    let mut near = Vec::new();
    for &place in &picked.places {
        near.push(faces_near(place)?);
    }
    let numbers: Vec<u32> = near.iter().flatten().flat_map(corners_of).collect();
    points.fetch(&numbers)?;
    let mut out = Vec::new();
    for (&place, faces) in picked.places.iter().zip(near) {
        let here = corners_at(place, faces, points);
        if here.is_empty() {
            return Err("no face has a corner at a picked place".into());
        }
        out.push((here, place));
    }
    Ok(out)
}

/// The place `token` names (0 at the first, 1 at the last, 2 at the middle).
fn merge_at(token: u32) -> Result<MergeAt, String> {
    match token {
        0 => Ok(MergeAt::First),
        1 => Ok(MergeAt::Last),
        2 => Ok(MergeAt::Middle),
        _ => Err("no such choice".into()),
    }
}

/// What merging places made of the entries: some, or why it made none.
enum Merged {
    Entries(Vec<Op>),
    OneFaceOnly,
    AlreadyThere,
}

/// The faces' corners as they are while the entries are applied one after the other: an entry
/// moves corners, so the faces a later entry names (by their centres) are named as they will
/// then be, not as they are now.
fn geometry_of(
    places: &[PlaceCorners],
    points: &Points,
) -> Result<HashMap<usize, Vec<[i32; 3]>>, String> {
    let mut geometry: HashMap<usize, Vec<[i32; 3]>> = HashMap::new();
    for (here, _) in places {
        for (f, _) in here {
            if let std::collections::hash_map::Entry::Vacant(slot) =
                geometry.entry(f.number as usize)
            {
                let corners = corners_of(f)
                    .iter()
                    .map(|c| points.get(*c).ok_or("a corner's point is not known"))
                    .collect::<Result<Vec<_>, _>>()?;
                slot.insert(corners);
            }
        }
    }
    Ok(geometry)
}

/// The merge entries of `places` (each the corners of the faces that have one there) meeting at
/// `place`; `geometry` is kept up to date for the entries that follow.
fn merge_entries(
    places: &[PlaceCorners],
    place: MergeAt,
    sources: &[String],
    geometry: &mut HashMap<usize, Vec<[i32; 3]>>,
) -> Result<Merged, String> {
    let numbered: Vec<Vec<CornerAt>> = places
        .iter()
        .map(|(here, _)| {
            one_of_each_face(here)
                .iter()
                .map(|(f, k)| (f.number as usize, *k))
                .collect()
        })
        .collect();
    let groups = merge_places(&numbered);
    if groups.is_empty() {
        return Ok(Merged::OneFaceOnly);
    }
    let find = |number: usize| {
        places
            .iter()
            .flat_map(|(here, _)| here.iter())
            .map(|(f, _)| f)
            .find(|f| f.number as usize == number)
    };
    let mut ops = Vec::new();
    for group in &groups {
        let mut corners = Vec::new();
        let mut names = Vec::new();
        let mut at = Vec::new();
        for &(number, corner) in group {
            let f = find(number).ok_or("a face of a group is not known")?;
            let current = geometry
                .get(&number)
                .ok_or("a face of a group has no corners")?;
            let place = *current
                .get(corner)
                .ok_or("a corner of a group is not there")?;
            at.push(place);
            let name = name_at(f, sources, current);
            corners.push(CornerRefText {
                face: name.clone(),
                corner,
            });
            names.push(name);
        }
        // Where the builder will bring them, as it works it out (in metres, back to whole units).
        let to = merged_units(place, &at);
        if at.iter().all(|p| *p == to) {
            // Corners already one place: the entry would change nothing.
            continue;
        }
        for &(number, corner) in group {
            if let Some(slot) = geometry.get_mut(&number).and_then(|c| c.get_mut(corner)) {
                *slot = to;
            }
        }
        let refs: Vec<&FaceRef> = names.iter().collect();
        ops.push(entry_op(Entry::Merge(MergeText { corners, place }), &refs)?);
    }
    Ok(if ops.is_empty() {
        Merged::AlreadyThere
    } else {
        Merged::Entries(ops)
    })
}

/// Where the builder brings corners at `at` (course units) that are merged as `place` says.
fn merged_units(place: MergeAt, at: &[[i32; 3]]) -> [i32; 3] {
    let metres: Vec<[f64; 3]> = at.iter().map(|p| p.map(|v| f64::from(v) / UNITS)).collect();
    place.place(&metres).map(|m| (m * UNITS).round() as i32)
}

/// The picked places merged at `token`'s place (0 at the first, 1 at the last, 2 at the middle).
fn merge(token: u32) -> Result<Vec<Op>, String> {
    let place = merge_at(token)?;
    let mut points = Points::default();
    let sources = info()?.sources;
    let places = picked_places(&mut points)?;
    if places.len() < 2 {
        return Err("pick two places first".into());
    }
    let mut geometry = geometry_of(&places, &points)?;
    let ops = match merge_entries(&places, place, &sources, &mut geometry)? {
        Merged::Entries(ops) => ops,
        Merged::OneFaceOnly => {
            return Err(
                "the places hold corners of one face only: a face's own corners cannot be merged"
                    .into(),
            );
        }
        Merged::AlreadyThere => {
            return Err(
                "the picked corners are already at one place: merging them would change nothing"
                    .into(),
            );
        }
    };
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "merge corners".into(),
            ops,
        },
        status(format!("{n} merge(s) of the picked places"), false),
    ])
}

/// The picked places (two rows of them) merged in pairs along the rows.
fn merge_pairs(token: u32) -> Result<Vec<Op>, String> {
    let places = selection()?.places;
    let pairs = pairing::pair_rows(&places)?;
    let rungs: Vec<[[i32; 3]; 2]> = pairs
        .into_iter()
        .map(|(a, b)| [places[a], places[b]])
        .collect();
    merge_rungs(token, &rungs, "merge in pairs")
}

/// The strip of faces `numbers` collapsed along its shorter edges.
fn collapse(token: u32, numbers: &[u32]) -> Result<Vec<Op>, String> {
    if numbers.is_empty() {
        return Err("pick a face first".into());
    }
    if numbers.len() > MOST_STRIP_FACES {
        return Err(format!("pick {MOST_STRIP_FACES} faces at most"));
    }
    let records = faces(numbers)?;
    let mut points = Points::default();
    points.fetch(&records.iter().flat_map(corners_of).collect::<Vec<_>>())?;
    let mut corners = Vec::new();
    for (n, f) in numbers.iter().zip(&records) {
        if f.kind >= 0x10 {
            return Err(format!(
                "face {n} is a marker: only drawn faces take entries"
            ));
        }
        corners.push(
            corners_of(f)
                .iter()
                .map(|c| points.get(*c).ok_or("a corner's point is not known"))
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    let rungs = pairing::strip_rungs(&corners)?;
    merge_rungs(token, &rungs, "collapse the faces")
}

/// Each pair of places of `rungs` merged at `token`'s place, the faces that have no area after
/// it deleted from the build first (so that the merge entries name the faces beyond only). One
/// step.
fn merge_rungs(token: u32, rungs: &[[[i32; 3]; 2]], label: &str) -> Result<Vec<Op>, String> {
    let place = merge_at(token)?;
    // Each place takes a question of the few a call has, besides the course's counts and the
    // points of the faces there.
    let room = (questions_left().saturating_sub(RUNG_RESERVE)) / 2;
    if rungs.len() > room {
        return Err(format!(
            "{} places are too many for one step: {room} pairs at most",
            rungs.len() * 2
        ));
    }
    let sources = info()?.sources;
    let mut points = Points::default();
    let mut near = Vec::new();
    for rung in rungs {
        for place in rung {
            near.push(faces_near(*place)?);
        }
    }
    let numbers: Vec<u32> = near.iter().flatten().flat_map(corners_of).collect();
    points.fetch(&numbers)?;
    let mut here = near.into_iter();
    let mut found: Vec<PlaceCorners> = Vec::new();
    for rung in rungs {
        for place in rung {
            let faces = here.next().unwrap_or_default();
            found.push((corners_at(*place, faces, &points), *place));
        }
    }
    // The faces that have no area once the places meet.
    let moves: Vec<([i32; 3], [i32; 3])> = rungs
        .iter()
        .flat_map(|rung| {
            let to = merged_units(place, rung);
            [(rung[0], to), (rung[1], to)]
        })
        .collect();
    let mut flat: HashMap<usize, FaceRef> = HashMap::new();
    for (corners, _) in &found {
        for (f, _) in corners {
            let current: Vec<[i32; 3]> = corners_of(f)
                .iter()
                .map(|c| points.get(*c).ok_or("a corner's point is not known"))
                .collect::<Result<_, _>>()?;
            let number = f.number as usize;
            if !flat.contains_key(&number)
                && !pairing::flat(&current)
                && pairing::flat(&pairing::moved(&current, &moves))
            {
                flat.insert(number, name_at(f, &sources, &current));
            }
        }
    }
    let mut ops = Vec::new();
    let mut away: Vec<(usize, FaceRef)> = flat.iter().map(|(n, name)| (*n, name.clone())).collect();
    away.sort_by_key(|(n, _)| *n);
    for (_, name) in &away {
        ops.push(entry_op(Entry::Hide(name.clone()), &[name])?);
    }
    // The faces beyond the strip, each place's corners without those that went.
    let kept: Vec<PlaceCorners> = found
        .into_iter()
        .map(|(corners, at)| {
            let corners = corners
                .into_iter()
                .filter(|(f, _)| !flat.contains_key(&(f.number as usize)))
                .collect();
            (corners, at)
        })
        .collect();
    let mut geometry = geometry_of(&kept, &points)?;
    let mut merged = 0;
    for rung in kept.chunks(2) {
        if rung.iter().any(|(corners, _)| corners.is_empty()) {
            return Err("a place has no face beyond the faces that go: nothing joins there".into());
        }
        if let Merged::Entries(more) = merge_entries(rung, place, &sources, &mut geometry)? {
            merged += more.len();
            ops.extend(more);
        }
    }
    if ops.is_empty() {
        return Err("the places are at one place already: nothing changes".into());
    }
    let (pairs, gone) = (rungs.len(), away.len());
    Ok(vec![
        Op::Group {
            label: label.to_owned(),
            ops,
        },
        status(
            format!("{pairs} place(s) merged ({merged} merge(s)), {gone} face(s) deleted"),
            false,
        ),
    ])
}

/// The picked places' corners moved by `units` (the course's units); with no place picked, the
/// corners of the picked faces (the face moves as a whole, and the faces that meet it at its
/// corners keep their corners joined to it).
fn move_places(units: [i32; 3]) -> Result<Vec<Op>, String> {
    let by = units.map(|v| f64::from(v) / UNITS);
    if by == [0.0; 3] {
        return Err("the move is nothing".into());
    }
    let mut points = Points::default();
    let sources = info()?.sources;
    let places = if selection()?.places.is_empty() {
        places_of_picked_faces(&mut points)?
    } else {
        picked_places(&mut points)?
    };
    // The faces' corners as they are while the entries are applied one after the other: an entry
    // moves a corner, so the face a later entry names (by its centre) is named as it will then be.
    let mut geometry: HashMap<usize, Vec<[i32; 3]>> = HashMap::new();
    for (here, _) in &places {
        for (f, _) in here {
            if let std::collections::hash_map::Entry::Vacant(slot) =
                geometry.entry(f.number as usize)
            {
                slot.insert(
                    corners_of(f)
                        .iter()
                        .map(|c| points.get(*c).ok_or("a corner's point is not known"))
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
        }
    }
    let mut ops = Vec::new();
    for (here, _) in &places {
        for (f, corner) in here {
            let current = geometry
                .get_mut(&(f.number as usize))
                .ok_or("a face of a place is not known")?;
            let name = name_at(f, &sources, current);
            ops.push(entry_op(
                Entry::Corner(CornerText {
                    face: name.clone(),
                    corner: *corner,
                    by,
                    turn: None,
                }),
                &[&name],
            )?);
            if let Some(slot) = current.get_mut(*corner) {
                for k in 0..3 {
                    slot[k] = slot[k].saturating_add(units[k]);
                }
            }
        }
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "move corners".into(),
            ops,
        },
        status(
            format!("{n} corner(s) moved by ({}, {}, {}) m", by[0], by[1], by[2]),
            false,
        ),
    ])
}

/// The places of the picked faces' corners, each with the corners of the faces that have one there
/// (one question finds the faces round all the places).
fn places_of_picked_faces(points: &mut Points) -> Result<Vec<PlaceCorners>, String> {
    let picked = picked_faces(points)
        .map_err(|_| "pick a corner place (Tab for corners) or faces first".to_owned())?;
    let mut places: Vec<[i32; 3]> = Vec::new();
    for (_, f, _) in &picked {
        for c in corners_of(f) {
            let place = points.get(c).ok_or("a corner's point is not known")?;
            if !places.contains(&place) {
                places.push(place);
            }
        }
    }
    let near = faces_round(&places)?;
    let numbers: Vec<u32> = near.iter().flat_map(corners_of).collect();
    points.fetch(&numbers)?;
    let mut out = Vec::new();
    for place in places {
        let here = corners_at(place, near.clone(), points);
        if !here.is_empty() {
            out.push((here, place));
        }
    }
    Ok(out)
}

/// The faces with a corner near any of `places`, in one question: a circle round them all.
fn faces_round(places: &[[i32; 3]]) -> Result<Vec<FaceRecord>, String> {
    let circle = round(places, NEAR_MM, MOST_ROUND_MM)
        .ok_or("the picked faces are too far apart to move together")?;
    let bytes = ask(&EditorQuery::FacesNear {
        x_mm: circle.x_mm,
        z_mm: circle.z_mm,
        radius_mm: circle.radius_mm,
    })
    .map_err(|e| format!("the faces round the picked faces: {e} (pick fewer faces)"))?;
    let (_, faces) = read_answer(&bytes, EditorTopic::FacesNear, FaceRecord::read)
        .ok_or("the faces round the picked faces do not read")?;
    Ok(faces)
}

/// The picked places' corners lit: one entry for each place, of the corners of the faces that have
/// one there (a place has more than a merge's twelve only where the road is cut up very fine).
fn light_places(light: LightBy) -> Result<Vec<Op>, String> {
    let mut points = Points::default();
    let sources = info()?.sources;
    // The corners at the picked places; with no place picked, every corner of the picked faces.
    let places: Vec<Vec<(FaceRecord, usize)>> = if selection()?.places.is_empty() {
        let mut groups = Vec::new();
        for (_, f, _) in picked_faces(&mut points)
            .map_err(|_| "pick a corner place (Tab for corners) or faces first".to_owned())?
        {
            let here: Vec<(FaceRecord, usize)> = f
                .corners
                .iter()
                .enumerate()
                .filter(|&(k, &c)| c != NO_CORNER && !(k == 3 && f.corners[..3].contains(&c)))
                .map(|(k, _)| (f.clone(), k))
                .collect();
            groups.push(here);
        }
        groups
    } else {
        picked_places(&mut points)?
            .into_iter()
            .map(|(here, _)| here)
            .collect()
    };
    let mut ops = Vec::new();
    let mut corners_lit = 0;
    for here in &places {
        for chunk in here.chunks(doc_entries::MOST_MERGED) {
            let mut corners = Vec::new();
            let mut names = Vec::new();
            for (f, corner) in chunk {
                let name = name_of(f, &sources, &points)?;
                corners.push(CornerRefText {
                    face: name.clone(),
                    corner: *corner,
                });
                names.push(name);
            }
            corners_lit += corners.len();
            let refs: Vec<&FaceRef> = names.iter().collect();
            let (to, step) = match light {
                LightBy::To(v) => (Some(v), None),
                LightBy::Step(v) => (None, Some(v)),
            };
            ops.push(entry_op(
                Entry::CornerLight(CornerLightText { corners, to, step }),
                &refs,
            )?);
        }
    }
    let words = match light {
        LightBy::To(v) => format!("set to {v}"),
        LightBy::Step(v) if v < 0 => format!("darkened by {}", -v),
        LightBy::Step(v) => format!("lightened by {v}"),
    };
    Ok(vec![
        Op::Group {
            label: "light corners".into(),
            ops,
        },
        status(
            format!("the light of {corners_lit} corner(s) {words}"),
            false,
        ),
    ])
}

/// The corners of the faces numbered `numbers` given the light each has in `lights` (a taken look's):
/// the entries each give one light to up to a dozen corners.
fn light_corners(lights: [u8; 4], numbers: &[u32]) -> Result<Vec<Op>, String> {
    let (names, records) = named_records(numbers)?;
    let mut wanted = Vec::new();
    for (n, f) in records.iter().enumerate() {
        for (k, &c) in f.corners.iter().enumerate() {
            // A triangle's fourth corner is its third.
            if c != NO_CORNER && !(k == 3 && f.corners[..3].contains(&c)) {
                wanted.push((n, k, lights[k]));
            }
        }
    }
    let mut ops = Vec::new();
    for (light, group) in doc_entries::corner_light_groups(&wanted) {
        let mut corners = Vec::new();
        let mut refs: Vec<&FaceRef> = Vec::new();
        for (n, corner) in group {
            corners.push(CornerRefText {
                face: names[n].clone(),
                corner,
            });
            refs.push(&names[n]);
        }
        ops.push(entry_op(
            Entry::CornerLight(CornerLightText {
                corners,
                to: Some(light),
                step: None,
            }),
            &refs,
        )?);
    }
    Ok(vec![
        Op::Group {
            label: "light corners".into(),
            ops,
        },
        status(
            format!("the light of {} corner(s) set as taken", wanted.len()),
            false,
        ),
    ])
}

/// What the picture over the faces' own is given at the picked corners.
#[derive(Clone, Copy)]
enum Opacity {
    /// This opacity at every picked corner.
    To(u8),
    /// An opacity along the picked places: clear at the first, full at the last.
    Fade,
}

/// The picked places' corners given the opacity of the picture over their faces' own: entries
/// (twelve corners to an entry) for the corners that are to have one value, each value its own.
fn opacity_places(opacity: Opacity) -> Result<Vec<Op>, String> {
    let mut points = Points::default();
    let sources = info()?.sources;
    let places = picked_places(&mut points)
        .map_err(|_| "pick corner places first (Tab for corners)".to_owned())?;
    let values: Vec<u8> = match opacity {
        Opacity::To(v) => vec![v; places.len()],
        Opacity::Fade => {
            let at: Vec<[i32; 3]> = places.iter().map(|(_, place)| *place).collect();
            fade::along(&at).ok_or("pick two places at least, apart, to fade between")?
        }
    };
    // The corners of the places that get one value go together.
    let mut by_value: Vec<(u8, Vec<(FaceRecord, usize)>)> = Vec::new();
    for ((here, _), value) in places.into_iter().zip(values) {
        match by_value.iter_mut().find(|(v, _)| *v == value) {
            Some((_, corners)) => corners.extend(here),
            None => by_value.push((value, here)),
        }
    }
    let mut ops = Vec::new();
    let mut corners_set = 0;
    for (value, corners) in &by_value {
        for chunk in corners.chunks(doc_entries::MOST_MERGED) {
            let mut refs = Vec::new();
            let mut names = Vec::new();
            for (f, corner) in chunk {
                let name = name_of(f, &sources, &points)?;
                refs.push(CornerRefText {
                    face: name.clone(),
                    corner: *corner,
                });
                names.push(name);
            }
            corners_set += refs.len();
            let names: Vec<&FaceRef> = names.iter().collect();
            ops.push(entry_op(
                Entry::CornerOpacity(CornerLightText {
                    corners: refs,
                    to: Some(*value),
                    step: None,
                }),
                &names,
            )?);
        }
    }
    let words = match opacity {
        Opacity::To(v) => format!("set to {v}"),
        Opacity::Fade => "faded along the picked places".to_owned(),
    };
    Ok(vec![
        Op::Group {
            label: "opacity of the picture over".into(),
            ops,
        },
        status(
            format!("the picture over {corners_set} corner(s): opacity {words}"),
            false,
        ),
    ])
}

/// The page of the Item panel: what the document holds. The editing is the editor's own panels' and
/// keys' (the face and corner edits become entries).
fn panel() -> Result<Page, String> {
    let total = {
        let bytes = ask(&EditorQuery::Document {
            name: doc_entries::DOCUMENT.into(),
            start: 0,
            count: 1,
        })
        .map_err(|e| format!("the document: {e}"))?;
        read_answer(&bytes, EditorTopic::Document, EntryRecord::read)
            .ok_or("the document does not read")?
            .0
            .total
    };
    let target = TARGET.with(|t| t.borrow().clone());
    Ok(Page {
        title: "Joins".into(),
        widgets: vec![
            Widget::Fact {
                label: "Document".into(),
                value: target,
            },
            Widget::Fact {
                label: "Entries".into(),
                value: total.to_string(),
            },
            Widget::Text(
                "Pick faces and places (Tab for corners) and use the editor's own keys and panels: Del deletes faces of the build, Ctrl+J merges places, Ctrl+T gives faces the picked face's picture, the coordinates, arrows, G and the handle move places or faces whole, the Light section lights them."
                    .into(),
            ),
        ],
    })
}

// ---- the overlay ----------------------------------------------------------------------------------

/// The names an entry holds, for the overlay: the faces it changes.
fn names_of(entry: &Entry) -> Vec<(&'static str, FaceRef, [u8; 4])> {
    const RED: [u8; 4] = [255, 70, 60, 255];
    const YELLOW: [u8; 4] = [255, 220, 40, 255];
    const BLUE: [u8; 4] = [90, 160, 255, 255];
    match entry {
        Entry::Hide(f) => vec![("deleted", f.clone(), RED)],
        Entry::Corner(c) => vec![("moved", c.face.clone(), YELLOW)],
        Entry::Texture(t) => vec![("picture", t.face.clone(), BLUE)],
        Entry::CornerLight(c) => c
            .corners
            .iter()
            .map(|k| ("lit", k.face.clone(), YELLOW))
            .collect(),
        Entry::CornerOpacity(c) => c
            .corners
            .iter()
            .map(|k| ("faded", k.face.clone(), YELLOW))
            .collect(),
        Entry::FacesOver(o) => o
            .faces
            .iter()
            .map(|f| ("picture over", f.clone(), BLUE))
            .collect(),
        Entry::Merge(m) => m
            .corners
            .iter()
            .map(|c| ("merged", c.face.clone(), YELLOW))
            .collect(),
        Entry::Quad(q) => q
            .corner
            .iter()
            .map(|c| ("laid on", c.face.clone(), BLUE))
            .collect(),
        Entry::Object(o) => vec![("object", object_name_at(o.at), BLUE)],
        Entry::Lay(l) => {
            let n = l.corner.len().max(1) as f64;
            let middle: [f64; 3] =
                std::array::from_fn(|k| l.corner.iter().map(|c| c[k]).sum::<f64>() / n);
            vec![(
                "laid",
                FaceRef {
                    centre: Some(middle),
                    kind: 0,
                    ..FaceRef::default()
                },
                BLUE,
            )]
        }
        _ => Vec::new(),
    }
}

/// Where a stage face's centre is, in metres, once asked of the game: a face the course does not
/// have is kept as nothing, so it is not asked again.
type Centres = CheapMap<(u32, u32), Option<[f32; 3]>>;

/// What the overlay says of the faces an entry names, as it was worked out from the entry's text.
type Marks = Vec<(&'static str, FaceRef, [u8; 4])>;

/// The entries' texts the overlay keeps the reading of (the document's own limit is far below it;
/// a bigger memory is dropped and read again).
const MOST_READ: usize = 2048;
/// The most entries one drawing reads from their texts, and the most stage faces it asks the game
/// for: an entry or a face not reached is dealt with by a later drawing. A call may run only so many
/// instructions, and these are what costs them (reading an entry about 90 000, finding a face about
/// 500 000); the entries made last come first.
const MOST_NEW_READS: usize = 6;
const MOST_NEW_FACES: usize = 3;
/// The most entries of the document a drawing marks, the newest of them.
const MOST_ENTRIES_MARKED: usize = 64;

/// What the overlay keeps of an entry: the marks its text gives, and the records that draw them
/// (made again when more centres are known).
struct Read {
    marks: Marks,
    drawn: Option<Drawn>,
}

/// The records that draw an entry's marks, and what they were made from.
struct Drawn {
    /// The centres' epoch they were made in.
    epoch: u32,
    /// The faces whose centres were not asked yet when they were made: their marks are not in them.
    waiting: Vec<(u32, u32)>,
    block: Vec<u8>,
}

impl Read {
    /// Whether the records are to be made again: none yet, made of other stages' centres, or a face
    /// they waited for has its centre now.
    fn is_stale(&self, epoch: u32) -> bool {
        match &self.drawn {
            None => true,
            Some(d) => {
                d.epoch != epoch
                    || CENTRES.with(|c| {
                        let c = c.borrow();
                        d.waiting
                            .iter()
                            .any(|k| c.get(k).is_some_and(Option::is_some))
                    })
            }
        }
    }
}

/// The most entries a drawing makes the records of: they cost the call's instructions, and the
/// entries not reached keep the records they have (the next change of the document goes on).
const MOST_NEW_DRAWS: usize = 24;

/// The entry of `kind` whose payload is `payload`, if it has been read; read now when the call has
/// not read `reads` of them yet.
fn read_of(kind: u16, payload: &[u8], reads: &mut usize) -> Option<Rc<RefCell<Read>>> {
    if let Some(found) = READ.with(|r| r.borrow().get(&kind).and_then(|m| m.get(payload)).cloned())
    {
        return Some(found);
    }
    if *reads == MOST_NEW_READS {
        return None;
    }
    *reads += 1;
    let marks = match doc_entries::decode(kind, payload) {
        Ok(doc) => names_of(&doc.entry),
        Err(_) => Vec::new(),
    };
    let read = Rc::new(RefCell::new(Read { marks, drawn: None }));
    READ.with(|r| {
        let mut r = r.borrow_mut();
        if r.values().map(CheapMap::len).sum::<usize>() >= MOST_READ {
            r.clear();
        }
        r.entry(kind)
            .or_default()
            .insert(payload.to_vec(), Rc::clone(&read));
    });
    Some(read)
}

/// The stage and number of the face a mark names, when its place is to be asked of the game.
fn to_ask(name: &FaceRef) -> Option<(u32, u32)> {
    match (name.centre, name.stage, name.face) {
        (None, Some(stage), Some(number)) => Some((stage, number)),
        _ => None,
    }
}

/// Finds the centres of the stage faces `wanted` (as many as the game's questions allow), keeping
/// what is found for the next drawings.
fn find_centres(wanted: &[(u32, u32)], course: &Info) {
    // Each face takes a question, and the corners of all of them a few more together.
    let faces_at_most = questions_left().saturating_sub(MOST_POINT_QUESTIONS);
    let mut asked: Vec<((u32, u32), Option<FaceRecord>)> = Vec::new();
    for &(stage, number) in wanted.iter().take(faces_at_most) {
        let source = course
            .sources
            .iter()
            .position(|s| course_joins::parse_label(s).map(|(t, _)| t) == Some(stage))
            .and_then(|k| u16::try_from(k).ok());
        let face = source.and_then(|source| {
            let bytes = ask(&EditorQuery::FacesOfOrigin { source, number }).ok()?;
            let (_, faces) = read_answer(&bytes, EditorTopic::FacesOfOrigin, FaceRecord::read)?;
            faces.first().copied()
        });
        asked.push(((stage, number), face));
    }
    let mut points = Points::default();
    let corners: Vec<u32> = asked
        .iter()
        .filter_map(|(_, f)| f.as_ref())
        .flat_map(corners_of)
        .collect();
    // Corners too far apart to ask for leave the faces unfound for now: they are asked again.
    if points.fetch_near(&corners).is_err() {
        return;
    }
    CENTRES.with(|c| {
        let mut c = c.borrow_mut();
        for (key, face) in asked {
            let centre = face
                .and_then(|f| centre_of(&f, &points).ok())
                .map(|c| c.map(|v| v as f32));
            c.insert(key, centre);
        }
    });
}

/// Where the face a mark names is, in metres, when it is known.
fn place_of(name: &FaceRef) -> Option<[f32; 3]> {
    match name.centre {
        Some(c) => Some(c.map(|v| v as f32)),
        None => {
            to_ask(name).and_then(|key| CENTRES.with(|c| c.borrow().get(&key).copied().flatten()))
        }
    }
}

/// The block of records that mark the faces of `marks`, those whose place is known.
fn marks_block(marks: &Marks) -> Result<Vec<u8>, String> {
    let mut commands = Vec::new();
    for (word, name, rgba) in marks {
        let Some(at) = place_of(name) else { continue };
        let top = [at[0], at[1] + 1.5, at[2]];
        commands.push(Overlay3Cmd::Line {
            a: at,
            b: top,
            width: 2,
            rgba: *rgba,
        });
        commands.push(Overlay3Cmd::Marker {
            at: top,
            shape: MarkerShape::Diamond,
            size: 10,
            rgba: *rgba,
        });
        commands.push(Overlay3Cmd::Label {
            at: top,
            text: (*word).into(),
            rgba: [255, 255, 255, 255],
        });
    }
    overlay_reply(&commands).map_err(|e| format!("the drawing does not fit: {e:?}"))
}

/// A marker and a word over each face an entry names: the reply of an overlay call.
fn drawing() -> Result<Vec<u8>, String> {
    // With no document to name faces from (the mode is not open) there is nothing to draw: the
    // overlay is empty, not an error that stops the program.
    let document = |start: u32, count: u32| {
        ask(&EditorQuery::Document {
            name: doc_entries::DOCUMENT.into(),
            start,
            count,
        })
    };
    let Ok(bytes) = document(0, 1) else {
        return overlay_reply(&[]).map_err(|e| format!("the drawing does not fit: {e:?}"));
    };
    let (header, _) = read_answer(&bytes, EditorTopic::Document, EntryRecord::read)
        .ok_or("the document does not read")?;
    // Only the newest entries are read and marked (the call may run only so many instructions: a
    // handler that runs past them too often is switched off, the editor's own keys with it).
    let first = header.total.saturating_sub(MOST_ENTRIES_MARKED as u32);
    let bytes =
        document(first, MOST_ENTRIES_MARKED as u32).map_err(|e| format!("the document: {e}"))?;
    let (_, records) = read_answer(&bytes, EditorTopic::Document, EntryRecord::read)
        .ok_or("the document does not read")?;
    let first = first as usize;
    let course = info()?;
    // The centres are of the stages the course has now: a face is the same one however the
    // document changes the course (its entries move a corner by a few metres at most), but other
    // stages have other faces.
    let stages: Vec<String> = course
        .sources
        .iter()
        .filter(|s| s.starts_with("stage "))
        .cloned()
        .collect();
    SOURCES.with(|s| {
        if *s.borrow() != stages {
            *s.borrow_mut() = stages;
            // What an entry names may be another stage now (the numbers follow the course).
            READ.with(|r| r.borrow_mut().clear());
            CENTRES.with(|c| c.borrow_mut().clear());
            EPOCH.with(|g| g.set(g.get() + 1));
        }
    });
    // The newest entries first: they are what the player has just made.
    let mut reads = 0;
    let mut read: Vec<Option<Rc<RefCell<Read>>>> = records
        .iter()
        .rev()
        .map(|r| read_of(r.kind, &r.payload, &mut reads))
        .collect();
    let mut wanted: Vec<(u32, u32)> = Vec::new();
    for entry in read.iter().flatten() {
        let marks = entry.borrow().marks.clone();
        for (_, name, _) in &marks {
            if let Some(key) = to_ask(name)
                && !wanted.contains(&key)
                && CENTRES.with(|c| !c.borrow().contains_key(&key))
            {
                wanted.push(key);
            }
        }
    }
    wanted.truncate(MOST_NEW_FACES);
    if !wanted.is_empty() {
        find_centres(&wanted, &course);
    }
    read.reverse();
    let epoch = EPOCH.with(std::cell::Cell::get);
    let mut block = BlockWriter::new();
    let mut unmarked = first;
    let mut draws_left = MOST_NEW_DRAWS;
    for entry in &read {
        let Some(entry) = entry else {
            unmarked += 1;
            continue;
        };
        // No borrow is held while the records are made: a call that runs out of instructions there
        // is ended where it is, and a borrow held then would be held for good (the program lives on
        // for the next call, which would find the entry borrowed).
        let stale = entry.borrow().is_stale(epoch);
        if stale && draws_left > 0 {
            draws_left -= 1;
            let marks = entry.borrow().marks.clone();
            let marked = marks_block(&marks)?;
            let waiting = marks
                .iter()
                .filter_map(|(_, name, _)| to_ask(name))
                .filter(|key| CENTRES.with(|c| !c.borrow().contains_key(key)))
                .collect();
            entry.borrow_mut().drawn = Some(Drawn {
                epoch,
                waiting,
                block: marked,
            });
        } else if stale {
            unmarked += 1;
        }
        // Records made of other stages' centres would mark the wrong places: they wait instead.
        if let Some(drawn) = entry.borrow().drawn.as_ref().filter(|d| d.epoch == epoch) {
            block
                .append_block(&drawn.block)
                .map_err(|e| format!("the drawing does not fit: {e:?}"))?;
        }
    }
    // What was not marked is said where the newest mark is, so that it is not taken for nothing to
    // mark: the next change of the document (or of the course) marks more.
    if unmarked > 0 {
        let anchor = read
            .iter()
            .rev()
            .flatten()
            .find_map(|e| e.borrow().marks.iter().find_map(|(_, n, _)| place_of(n)))
            .unwrap_or_default();
        let note = overlay_reply(&[Overlay3Cmd::Label {
            at: [anchor[0], anchor[1] + 3.0, anchor[2]],
            text: editor_mode::unmarked_note(u32::try_from(unmarked).unwrap_or(u32::MAX)),
            rgba: [255, 160, 60, 255],
        }])
        .map_err(|e| format!("the drawing does not fit: {e:?}"))?;
        block
            .append_block(&note)
            .map_err(|e| format!("the drawing does not fit: {e:?}"))?;
    }
    Ok(block.finish())
}

// ---- the old joins file ---------------------------------------------------------------------------------

/// The entries the old joins file's text holds for the target of `call` (`legacy_import`): what
/// its editor block says of the target's joins.
fn import(call: &DocParseIn) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(&call.text)
        .map_err(|_| "the old joins file is not UTF-8 text".to_owned())?;
    let document = join_doc::Document::new(text).map_err(|e| e.0)?;
    let entries = doc_entries::from_joins(document.joins(), &call.target)?;
    let parsed = entries
        .iter()
        .map(|e| doc_entries::encode(e).map(|(kind, payload)| ParsedEntry { kind, payload }))
        .collect::<Result<Vec<_>, _>>()?;
    entries_reply(&parsed).map_err(|e| format!("the entries do not fit: {e:?}"))
}

// ---- the events -----------------------------------------------------------------------------------

fn opened(open: &OpenIn) -> Vec<Op> {
    TARGET.with(|t| *t.borrow_mut() = open.target.clone());
    vec![status(
        format!(
            "{}: Ctrl+J merges places, Del deletes faces, Ctrl+T gives a picture",
            open.target
        ),
        false,
    )]
}

fn answer(input: &[u8]) -> Result<Vec<u8>, String> {
    let call = EditorCallIn::parse(input).ok_or("an input that is not an editor event")?;
    let ops = match call {
        EditorCallIn::DocParse(call) => return import(&call),
        EditorCallIn::Open(open) => opened(&open),
        // The mode has no commands, menus or panel buttons of its own: the editor's own do the work.
        EditorCallIn::Command(c) => vec![status(format!("no command {}", c.command), true)],
        EditorCallIn::MenuPick(_) => vec![status("the mode asks for no menu", true)],
        EditorCallIn::PanelEvent(_) => vec![status("the panel has no controls", true)],
        EditorCallIn::Translate(t) => translate(&t),
        EditorCallIn::Tool(_) => Vec::new(),
        EditorCallIn::Panel(_) => {
            let page = panel()?;
            let mut block = rc2k_program::block::BlockWriter::new();
            page.write(&mut block)
                .map_err(|e| format!("the panel does not fit: {e:?}"))?;
            return Ok(block.finish());
        }
        EditorCallIn::Overlay(_) => return drawing(),
    };
    ops_reply(&ops).map_err(|e| format!("the ops do not fit: {e:?}"))
}

fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    begin_call();
    match handler {
        editor_mode::EDITOR => answer(input).map_err(Failure),
        ENTRIES => entries(input),
        PICK => pick(input),
        ROUTE_BAR => route::hud_piece(input),
        DEBUG => route::debug_section(input),
        other => {
            log(Level::Warn, &format!("no handler {other}"));
            Err(Failure(format!("no handler {other}")))
        }
    }
}

rc2k_program::interface_program!(init, call);
