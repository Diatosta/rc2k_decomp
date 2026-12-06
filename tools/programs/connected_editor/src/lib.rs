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

mod merge;
mod ranges;
mod route;

use merge::{CornerAt, merge_places};
use ranges::runs;
use rc2k_joined::doc_entries::{self, DocEntry, MODE};
use rc2k_joined::editor_mode::{
    self, C_HIDE, C_LIGHT_DARKEN, C_LIGHT_LIGHTEN, C_LIGHT_SET, C_MERGE, C_MOVE, C_PICTURE,
};
use rc2k_joined::join_doc::Entry;
use rc2k_joined::join_edit::{
    ANY_KIND, CornerLightText, CornerRefText, CornerText, FaceRef, FacesOverText,
    FacesSwitchesText, FacesTextureText, LightBy, MOST_FACES as MOST_ENTRY_FACES, MergeAt,
    MergeText, TextureText,
};
use rc2k_joined::{Direction, join_doc};
use rc2k_program::action::Action;
use rc2k_program::block::BlockWriter;
use rc2k_program::editor::calls::{DocParseIn, EditorCallIn, HostEditIn, OpenIn, TranslateIn};
use rc2k_program::editor::fade;
use rc2k_program::editor::ops::{Op, ParsedEntry, PopupItem, entries_reply, ops_reply};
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
use rc2k_program::page::{Page, PageValue, Widget};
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
/// The most faces one of the editor's own edits (a texture from the list, the switches) is made
/// entries of: the faces are asked for in a few questions, and each entry names a dozen of them.
const MOST_TRANSLATED: usize = 96;
/// How near, in thousandths of a metre, a face's corner is to a place that it is at it.
const NEAR_MM: i64 = 40;
/// The most points one question asks for (the game's limit of one answer is 4096).
const POINT_SPAN: u32 = 2048;
/// The most faces one question asks for.
const FACE_SPAN: u32 = 64;
/// The questions kept for the corners of the faces whose centres a drawing asks.
const MOST_POINT_QUESTIONS: usize = 3;
/// The most places one command works on: each takes a question of the call's few (a merge entry
/// holds a corner of each).
const MOST_PLACES: usize = doc_entries::MOST_MERGED;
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

/// The panel's tokens.
const T_DX: u32 = 1;
const T_DY: u32 = 2;
const T_DZ: u32 = 3;
const T_MOVE: u32 = 4;
const T_HIDE: u32 = 5;
const T_PICTURE: u32 = 6;
const T_MERGE: u32 = 7;
const T_LIGHT: u32 = 8;
const T_STEP: u32 = 9;
const T_LIGHT_SET: u32 = 10;
const T_DARKEN: u32 = 11;
const T_LIGHTEN: u32 = 12;

/// The light the panel starts at, and the step of its darken and lighten buttons.
const START_LIGHT: i32 = 128;
const START_STEP: i32 = 16;

/// What the player set in the panel: the move a "move the picked corners" does, in hundredths of
/// a metre.
struct Taste {
    by: [i32; 3],
    /// The light a "set the light" gives (0 to 255) and the step a darken or lighten makes.
    light: i32,
    step: i32,
}

/// A picked place and the corners of the faces that have one there.
type PlaceCorners = (Vec<(FaceRecord, usize)>, [i32; 3]);

thread_local! {
    static TASTE: RefCell<Taste> = const { RefCell::new(Taste {
        by: [0, 25, 0],
        light: START_LIGHT,
        step: START_STEP,
    }) };
    /// The target the mode is open on.
    static TARGET: RefCell<String> = const { RefCell::new(String::new()) };
    /// What the overlay has found out about stage faces' centres, for the stages in `SOURCES`.
    static CENTRES: RefCell<Centres> = RefCell::new(HashMap::new());
    /// The sources (the stages) of the course the centres are of.
    static SOURCES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The marks the entries' texts give, by the entries' kind and payload.
    static READ: RefCell<HashMap<u16, HashMap<Vec<u8>, Rc<RefCell<Read>>>>> = RefCell::new(HashMap::new());
    /// How many times centres were found or dropped (the entries' records are made again after).
    static CENTRES_MADE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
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

/// A target as words for a menu: `wales_fwd` is "Wales, forwards".
fn title_of(target: &str) -> String {
    let (name, way) = target.rsplit_once('_').unwrap_or((target, ""));
    let name = match name {
        "jimclark" => "Jim Clark".to_owned(),
        other => {
            let mut c = other.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        }
    };
    format!(
        "{name}, {}",
        if way == "back" {
            "backwards"
        } else {
            "forwards"
        }
    )
}

/// The mod's page lists the rallies' joins.
fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    EntriesIn::parse(input).ok_or_else(|| Failure("the entries' input does not read".into()))?;
    EntriesOut {
        add: doc_entries::targets()
            .into_iter()
            .map(|target| MenuEntry {
                label: format!("Joins: {}", title_of(&target)),
                key: target,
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

fn pick(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let pick =
        PickIn::parse(input).ok_or_else(|| Failure("the pick's input does not read".into()))?;
    let action = if doc_entries::stages_of(&pick.pick.key).is_ok() {
        Action::OpenEditor {
            mode: MODE.into(),
            target: pick.pick.key,
        }
    } else {
        Action::Nothing
    };
    action
        .block()
        .map_err(|e| Failure(format!("the action does not fit a block: {e:?}")))
}

// ---- what the game says about the course -----------------------------------------------------

fn info() -> Result<Info, String> {
    let bytes = ask(&EditorQuery::Info).map_err(|e| format!("the course: {e}"))?;
    let (_, mut items) = read_answer(&bytes, EditorTopic::Info, Info::read)
        .ok_or("the course's counts do not read")?;
    items
        .pop()
        .ok_or_else(|| "the course has no counts".to_owned())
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

/// Of `faces` (near `place`), those with a corner at it and which corner it is of each, as the game
/// numbers them; the points of the corners are in `points`.
fn corners_at(
    place: [i32; 3],
    faces: Vec<FaceRecord>,
    points: &Points,
) -> Vec<(FaceRecord, usize)> {
    let mut found = Vec::new();
    for f in faces {
        let corners = corners_of(&f);
        if let Some(k) = corners.iter().position(|c| points.get(*c) == Some(place)) {
            found.push((f, k));
        }
    }
    found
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
        let wanted: Vec<u32> = numbers
            .iter()
            .copied()
            .filter(|n| !self.places.contains_key(n))
            .collect();
        let ranges = runs(&wanted, POINT_SPAN);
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
        .and_then(|s| s.strip_prefix("stage "))
        .and_then(|s| s.parse::<u32>().ok())
}

/// How a face is named in the document as the course is now.
fn name_of(f: &FaceRecord, sources: &[String], points: &Points) -> Result<FaceRef, String> {
    let corners = corners_of(f)
        .iter()
        .map(|c| points.get(*c).ok_or("a corner's point is not known"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(name_at(f, sources, &corners))
}

/// The join an entry about faces named `names` is filed under: the first stage of the pair of stages
/// of the first stage face named (the rally's first join when none is one).
fn join_of(names: &[&FaceRef]) -> Result<u32, String> {
    let target = TARGET.with(|t| t.borrow().clone());
    let (places, _) = doc_entries::stages_of(&target)?;
    let stage = names.iter().find_map(|n| n.stage);
    Ok(match stage {
        Some(s) if places.last() == Some(&s) && places.len() >= 2 => places[places.len() - 2],
        Some(s) if places.contains(&s) => s,
        _ => places[0],
    })
}

fn entry_op(entry: Entry, names: &[&FaceRef]) -> Result<Op, String> {
    let doc = DocEntry {
        join: join_of(names)?,
        entry,
    };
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
    numbers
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
        .collect()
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
                })
            },
            format!("faces given the texture of kind {kind}"),
        ),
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
        HostEditIn::LightTo(value) => light_places(LightBy::To(*value)),
        HostEditIn::LightStep(by) => light_places(LightBy::Step(*by)),
    };
    made.unwrap_or_else(|why| vec![status(why, true)])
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

fn hide() -> Result<Vec<Op>, String> {
    let mut points = Points::default();
    let faces = picked_faces(&mut points)?;
    let mut ops = Vec::new();
    for (_, _, name) in &faces {
        ops.push(entry_op(Entry::Hide(name.clone()), &[name])?);
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "hide faces".into(),
            ops,
        },
        status(format!("{n} face(s) hidden in the joins"), false),
    ])
}

fn picture() -> Result<Vec<Op>, String> {
    let mut points = Points::default();
    let faces = picked_faces(&mut points)?;
    let Some(((_, _, from), rest)) = faces.split_first() else {
        return Err("pick faces first".into());
    };
    if rest.is_empty() {
        return Err("pick the face whose picture it is, then the faces that take it".into());
    }
    let mut ops = Vec::new();
    for (_, _, name) in rest {
        ops.push(entry_op(
            Entry::Texture(TextureText {
                face: name.clone(),
                from: from.clone(),
            }),
            &[name, from],
        )?);
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "take a picture".into(),
            ops,
        },
        status(format!("{n} face(s) take the first one's picture"), false),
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

fn merge_ask() -> Result<Vec<Op>, String> {
    let picked = selection()?.places.len();
    if picked < 2 {
        return Err("pick two places first (click one, then Shift+click the other)".into());
    }
    if picked > MOST_PLACES {
        return Err(format!(
            "{picked} places are picked: a merge takes {MOST_PLACES} at most"
        ));
    }
    Ok(vec![Op::Popup {
        items: ["At first", "At last", "At middle"]
            .iter()
            .enumerate()
            .map(|(token, label)| PopupItem {
                label: (*label).into(),
                token: token as u32,
            })
            .collect(),
    }])
}

fn merge(token: u32) -> Result<Vec<Op>, String> {
    let place = match token {
        0 => MergeAt::First,
        1 => MergeAt::Last,
        2 => MergeAt::Middle,
        _ => return Err("no such choice".into()),
    };
    let mut points = Points::default();
    let sources = info()?.sources;
    let places = picked_places(&mut points)?;
    if places.len() < 2 {
        return Err("pick two places first".into());
    }
    let numbered: Vec<Vec<CornerAt>> = places
        .iter()
        .map(|(here, _)| here.iter().map(|(f, k)| (f.number as usize, *k)).collect())
        .collect();
    let groups = merge_places(&numbered);
    if groups.is_empty() {
        return Err(
            "the places hold corners of one face only: a face's own corners cannot be merged"
                .into(),
        );
    }
    let find = |number: usize| {
        places
            .iter()
            .flat_map(|(here, _)| here.iter())
            .map(|(f, _)| f)
            .find(|f| f.number as usize == number)
    };
    // The faces' corners as they are while the entries are applied one after the other: an entry
    // moves corners, so the faces a later entry names (by their centres) are named as they will
    // then be, not as they are now.
    let mut geometry: HashMap<usize, Vec<[i32; 3]>> = HashMap::new();
    for (here, _) in &places {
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
            let name = name_at(f, &sources, current);
            corners.push(CornerRefText {
                face: name.clone(),
                corner,
            });
            names.push(name);
        }
        // Where the builder will bring them, as it works it out (in metres, back to whole units).
        let metres: Vec<[f64; 3]> = at.iter().map(|p| p.map(|v| f64::from(v) / UNITS)).collect();
        let to = place.place(&metres).map(|m| (m * UNITS).round() as i32);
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
    if ops.is_empty() {
        return Err(
            "the picked corners are already at one place: merging them would change nothing".into(),
        );
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "merge corners".into(),
            ops,
        },
        status(format!("{n} merge(s) of the picked places"), false),
    ])
}

fn move_places() -> Result<Vec<Op>, String> {
    let by = TASTE.with(|t| t.borrow().by).map(|v| f64::from(v) / 100.0);
    if by == [0.0; 3] {
        return Err("set a move in the panel first".into());
    }
    let mut points = Points::default();
    let sources = info()?.sources;
    let places = picked_places(&mut points)?;
    let mut ops = Vec::new();
    for (here, _) in &places {
        for (f, corner) in here {
            let name = name_of(f, &sources, &points)?;
            ops.push(entry_op(
                Entry::Corner(CornerText {
                    face: name.clone(),
                    corner: *corner,
                    by,
                }),
                &[&name],
            )?);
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

/// The light the panel's numbers ask for: the value, or the step (up or down).
fn panel_light(command: &str) -> Result<LightBy, String> {
    let (light, step) = TASTE.with(|t| {
        let t = t.borrow();
        (t.light, t.step)
    });
    Ok(match command {
        C_LIGHT_SET => LightBy::To(u8::try_from(light).map_err(|_| "the light is 0 to 255")?),
        C_LIGHT_DARKEN => LightBy::Step(-i16::try_from(step).map_err(|_| "the step is 1 to 255")?),
        _ => LightBy::Step(i16::try_from(step).map_err(|_| "the step is 1 to 255")?),
    })
}

fn run(command: &str) -> Vec<Op> {
    let made = match command {
        C_MERGE => merge_ask(),
        C_HIDE => hide(),
        C_PICTURE => picture(),
        C_MOVE => move_places(),
        C_LIGHT_SET | C_LIGHT_DARKEN | C_LIGHT_LIGHTEN => {
            panel_light(command).and_then(light_places)
        }
        other => Err(format!("no command {other}")),
    };
    made.unwrap_or_else(|why| vec![status(why, true)])
}

// ---- the panel ------------------------------------------------------------------------------------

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
    let (by, light, step) = TASTE.with(|t| {
        let t = t.borrow();
        (t.by, t.light, t.step)
    });
    let number = |token, label: &str, value| Widget::Number {
        token,
        label: label.into(),
        min: -20_000,
        max: 20_000,
        step: 5,
        value,
        decimals: 2,
    };
    Ok(Page {
        title: "Joins".into(),
        widgets: vec![
            Widget::Fact {
                label: "Rally".into(),
                value: title_of(&target),
            },
            Widget::Fact {
                label: "Entries".into(),
                value: total.to_string(),
            },
            Widget::Text(
                "Pick places (Tab for corners) and set a move; or pick faces and hide them or give them a picture."
                    .into(),
            ),
            number(T_DX, "Move east (m)", by[0]),
            number(T_DY, "Move up (m)", by[1]),
            number(T_DZ, "Move north (m)", by[2]),
            Widget::Button {
                token: T_MOVE,
                label: "Move the picked places".into(),
            },
            Widget::Text("The light of the picked places' corners (0 dark, 255 full):".into()),
            Widget::Number {
                token: T_LIGHT,
                label: "Light".into(),
                min: 0,
                max: 255,
                step: 1,
                value: light,
                decimals: 0,
            },
            Widget::Button {
                token: T_LIGHT_SET,
                label: "Set the light of the picked places".into(),
            },
            Widget::Number {
                token: T_STEP,
                label: "Step for Darken / Lighten".into(),
                min: 1,
                max: 255,
                step: 1,
                value: step,
                decimals: 0,
            },
            Widget::Button {
                token: T_DARKEN,
                label: "Darken the picked places".into(),
            },
            Widget::Button {
                token: T_LIGHTEN,
                label: "Lighten the picked places".into(),
            },
            Widget::Button {
                token: T_MERGE,
                label: "Merge the picked places (Ctrl+J)".into(),
            },
            Widget::Button {
                token: T_HIDE,
                label: "Hide the picked faces (Ctrl+H)".into(),
            },
            Widget::Button {
                token: T_PICTURE,
                label: "Give the faces the first one's picture (Ctrl+T)".into(),
            },
        ],
    })
}

fn panel_event(token: u32, value: PageValue) -> Vec<Op> {
    match (token, value) {
        (T_DX | T_DY | T_DZ, PageValue::Int(v)) => {
            TASTE.with(|t| t.borrow_mut().by[(token - T_DX) as usize] = v);
            Vec::new()
        }
        (T_LIGHT, PageValue::Int(v)) => {
            TASTE.with(|t| t.borrow_mut().light = v);
            Vec::new()
        }
        (T_STEP, PageValue::Int(v)) => {
            TASTE.with(|t| t.borrow_mut().step = v);
            Vec::new()
        }
        (T_LIGHT_SET, _) => run(C_LIGHT_SET),
        (T_DARKEN, _) => run(C_LIGHT_DARKEN),
        (T_LIGHTEN, _) => run(C_LIGHT_LIGHTEN),
        (T_MOVE, _) => run(C_MOVE),
        (T_MERGE, _) => run(C_MERGE),
        (T_HIDE, _) => run(C_HIDE),
        (T_PICTURE, _) => run(C_PICTURE),
        _ => Vec::new(),
    }
}

// ---- the overlay ----------------------------------------------------------------------------------

/// The names an entry holds, for the overlay: the faces it changes.
fn names_of(entry: &Entry) -> Vec<(&'static str, FaceRef, [u8; 4])> {
    const RED: [u8; 4] = [255, 70, 60, 255];
    const YELLOW: [u8; 4] = [255, 220, 40, 255];
    const BLUE: [u8; 4] = [90, 160, 255, 255];
    match entry {
        Entry::Hide(f) => vec![("hidden", f.clone(), RED)],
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
        _ => Vec::new(),
    }
}

/// Where a stage face's centre is, in metres, once asked of the game: a face the course does not
/// have is kept as nothing, so it is not asked again.
type Centres = HashMap<(u32, u32), Option<[f32; 3]>>;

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
const MOST_ENTRIES_MARKED: usize = 160;

/// What the overlay keeps of an entry: the marks its text gives, and the records that draw them
/// (made again when more centres are known).
struct Read {
    marks: Marks,
    drawn: Option<(u32, Vec<u8>)>,
}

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
        if r.values().map(HashMap::len).sum::<usize>() >= MOST_READ {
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
        let name = format!("stage {stage}");
        let source = course
            .sources
            .iter()
            .position(|s| *s == name)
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
    if points.fetch(&corners).is_err() {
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
    CENTRES_MADE.with(|g| g.set(g.get() + 1));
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
    let Ok(bytes) = ask(&EditorQuery::Document {
        name: doc_entries::DOCUMENT.into(),
        start: 0,
        count: 512,
    }) else {
        return overlay_reply(&[]).map_err(|e| format!("the drawing does not fit: {e:?}"));
    };
    let (_, records) = read_answer(&bytes, EditorTopic::Document, EntryRecord::read)
        .ok_or("the document does not read")?;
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
            CENTRES.with(|c| c.borrow_mut().clear());
            CENTRES_MADE.with(|g| g.set(g.get() + 1));
        }
    });
    // The newest entries first: they are what the player has just made.
    let first = records.len().saturating_sub(MOST_ENTRIES_MARKED);
    let mut reads = 0;
    let mut read: Vec<Option<Rc<RefCell<Read>>>> = records
        .iter()
        .skip(first)
        .rev()
        .map(|r| read_of(r.kind, &r.payload, &mut reads))
        .collect();
    let mut wanted: Vec<(u32, u32)> = Vec::new();
    for entry in read.iter().flatten() {
        for (_, name, _) in &entry.borrow().marks {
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
    let generation = CENTRES_MADE.with(std::cell::Cell::get);
    let mut block = BlockWriter::new();
    let mut unmarked = first;
    for entry in &read {
        let Some(entry) = entry else {
            unmarked += 1;
            continue;
        };
        let mut entry = entry.borrow_mut();
        if entry.drawn.as_ref().is_none_or(|(g, _)| *g != generation) {
            let marked = marks_block(&entry.marks)?;
            entry.drawn = Some((generation, marked));
        }
        if let Some((_, marked)) = &entry.drawn {
            block
                .append_block(marked)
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
            text: format!(
                "{unmarked} older entries not marked yet (edit the document to mark more)"
            ),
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
    match doc_entries::stages_of(&open.target) {
        Ok((_, direction)) => vec![status(
            format!(
                "{}: Ctrl+J merges places, Ctrl+H hides faces, Ctrl+T gives a picture ({})",
                title_of(&open.target),
                if direction == Direction::Backward {
                    "backwards"
                } else {
                    "forwards"
                }
            ),
            false,
        )],
        Err(why) => vec![status(why, true)],
    }
}

fn answer(input: &[u8]) -> Result<Vec<u8>, String> {
    let call = EditorCallIn::parse(input).ok_or("an input that is not an editor event")?;
    let ops = match call {
        EditorCallIn::DocParse(call) => return import(&call),
        EditorCallIn::Open(open) => opened(&open),
        EditorCallIn::Command(c) => run(&c.command),
        // The only menu the mode asks for is the merge's (from its key or from the panel's button).
        EditorCallIn::MenuPick(m) => merge(m.token).unwrap_or_else(|why| vec![status(why, true)]),
        EditorCallIn::PanelEvent(e) => panel_event(e.token, e.value),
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
