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
use rc2k_joined::editor_mode::{self, C_HIDE, C_MERGE, C_MOVE, C_PICTURE};
use rc2k_joined::join_doc::Entry;
use rc2k_joined::join_edit::{
    ANY_KIND, CornerRefText, CornerText, FaceRef, MergeAt, MergeText, TextureText,
};
use rc2k_joined::{Direction, join_doc};
use rc2k_program::action::Action;
use rc2k_program::editor::calls::{DocParseIn, EditorCallIn, OpenIn};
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

/// The handlers of the menu's entries and picks (the mode's own are `editor_mode`'s).
const ENTRIES: u32 = 2;
const PICK: u32 = 3;
/// The handlers of the rolling progress bar's HUD piece and of the debug window's section.
const ROUTE_BAR: u32 = 6;
const DEBUG: u32 = 7;
/// The piece's id in the mod's manifest.
const ROUTE_BAR_PIECE: &str = "route_bar";

/// Room for an answer to a query.
const ROOM: usize = 192 << 10;
/// The most faces one command works on.
const MOST_FACES: usize = 12;
/// How near, in thousandths of a metre, a face's corner is to a place that it is at it.
const NEAR_MM: i64 = 40;
/// The most points one question asks for (the game's limit of one answer is 4096).
const POINT_SPAN: u32 = 2048;
/// The most faces one question asks for.
const FACE_SPAN: u32 = 64;
/// The most places one command works on: each takes a question of the call's few.
const MOST_PLACES: usize = 8;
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
    editor_query(query, ROOM).map_err(|e| e.to_string())
}

/// The panel's tokens.
const T_DX: u32 = 1;
const T_DY: u32 = 2;
const T_DZ: u32 = 3;
const T_MOVE: u32 = 4;
const T_HIDE: u32 = 5;
const T_PICTURE: u32 = 6;
const T_MERGE: u32 = 7;

/// What the player set in the panel: the move a "move the picked corners" does, in hundredths of
/// a metre.
struct Taste {
    by: [i32; 3],
}

/// Where faces' centres found for the overlay are kept, by stage and face, with the revision of the
/// course they are of.
type CentreCache = (u32, HashMap<(u32, u32), Option<[f32; 3]>>);

/// A picked place and the corners of the faces that have one there.
type PlaceCorners = (Vec<(FaceRecord, usize)>, [i32; 3]);

thread_local! {
    static TASTE: RefCell<Taste> = const { RefCell::new(Taste { by: [0, 25, 0] }) };
    /// The target the mode is open on.
    static TARGET: RefCell<String> = const { RefCell::new(String::new()) };
    /// What the overlay has found out about faces' centres, for the course revision it is of.
    static CENTRES: RefCell<CentreCache> = RefCell::new((u32::MAX, HashMap::new()));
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

/// A face's centre in metres, rounded to hundredths (how the builder finds a face it made again).
fn centre_of(f: &FaceRecord, points: &Points) -> Result<[f64; 3], String> {
    let corners = corners_of(f);
    let mut sum = [0.0f64; 3];
    for c in &corners {
        let p = points.get(*c).ok_or("a corner's point is not known")?;
        for k in 0..3 {
            sum[k] += f64::from(p[k]) / UNITS;
        }
    }
    let n = corners.len().max(1) as f64;
    Ok(sum.map(|s| (s / n * 100.0).round() / 100.0))
}

/// How a face is named in the document: a stage's face by its stage and number, a face the builder
/// made by where its centre is and its picture.
fn name_of(f: &FaceRecord, sources: &[String], points: &Points) -> Result<FaceRef, String> {
    let stage = (f.origin_source != 0)
        .then(|| sources.get(usize::from(f.origin_source)))
        .flatten()
        .and_then(|s| s.strip_prefix("stage "))
        .and_then(|s| s.parse::<u32>().ok());
    Ok(match stage {
        Some(stage) => FaceRef {
            stage: Some(stage),
            face: Some(f.origin_number),
            kind: ANY_KIND,
            ..FaceRef::default()
        },
        None => FaceRef {
            centre: Some(centre_of(f, points)?),
            kind: f.texture,
            ..FaceRef::default()
        },
    })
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
    if selection()?.places.len() < 2 {
        return Err("pick two places first (click one, then Shift+click the other)".into());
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
    let mut ops = Vec::new();
    for group in &groups {
        let mut corners = Vec::new();
        let mut names = Vec::new();
        for &(number, corner) in group {
            let f = find(number).ok_or("a face of a group is not known")?;
            let name = name_of(f, &sources, &points)?;
            corners.push(CornerRefText {
                face: name.clone(),
                corner,
            });
            names.push(name);
        }
        let refs: Vec<&FaceRef> = names.iter().collect();
        ops.push(entry_op(Entry::Merge(MergeText { corners, place }), &refs)?);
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

fn run(command: &str) -> Vec<Op> {
    let made = match command {
        C_MERGE => merge_ask(),
        C_HIDE => hide(),
        C_PICTURE => picture(),
        C_MOVE => move_places(),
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
    let by = TASTE.with(|t| t.borrow().by);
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

/// Where a name's face is, in metres, if it can be told cheaply: a made face by its centre, a stage's
/// face by asking the game (up to `budget` such faces a drawing, and while the call has questions
/// left).
fn centre_at(name: &FaceRef, info: &Info, revision: u32, budget: &mut u32) -> Option<[f32; 3]> {
    if let Some(c) = name.centre {
        return Some(c.map(|v| v as f32));
    }
    let (stage, number) = (name.stage?, name.face?);
    if let Some(known) = CENTRES.with(|c| c.borrow().1.get(&(stage, number)).copied()) {
        return known;
    }
    // A face takes a question, and one more for its points (a few when they are far apart).
    if *budget == 0 || questions_left() < 2 {
        return None;
    }
    *budget -= 1;
    let source = info
        .sources
        .iter()
        .position(|s| *s == format!("stage {stage}"))? as u16;
    let found = (|| {
        let bytes = ask(&EditorQuery::FacesOfOrigin { source, number }).ok()?;
        let (_, faces) = read_answer(&bytes, EditorTopic::FacesOfOrigin, FaceRecord::read)?;
        let f = faces.first()?;
        let mut points = Points::default();
        points.fetch(&corners_of(f)).ok()?;
        centre_of(f, &points).ok().map(|c| c.map(|v| v as f32))
    })();
    // A face the call had no questions left for is asked again by the next drawing.
    if found.is_none() && questions_left() == 0 {
        return None;
    }
    CENTRES.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != revision {
            *c = (revision, HashMap::new());
        }
        c.1.insert((stage, number), found);
    });
    found
}

/// A marker and a word over each face an entry names.
fn drawing() -> Result<Vec<Overlay3Cmd>, String> {
    let bytes = ask(&EditorQuery::Document {
        name: doc_entries::DOCUMENT.into(),
        start: 0,
        count: 512,
    })
    .map_err(|e| format!("the document: {e}"))?;
    let (header, records) = read_answer(&bytes, EditorTopic::Document, EntryRecord::read)
        .ok_or("the document does not read")?;
    let course = info()?;
    CENTRES.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != header.course_revision {
            *c = (header.course_revision, HashMap::new());
        }
    });
    let mut budget = 6;
    let mut out = Vec::new();
    for record in records {
        let Ok(doc) = doc_entries::decode(record.kind, &record.payload) else {
            continue;
        };
        for (word, name, rgba) in names_of(&doc.entry) {
            let Some(at) = centre_at(&name, &course, header.course_revision, &mut budget) else {
                continue;
            };
            let top = [at[0], at[1] + 1.5, at[2]];
            out.push(Overlay3Cmd::Line {
                a: at,
                b: top,
                width: 2,
                rgba,
            });
            out.push(Overlay3Cmd::Marker {
                at: top,
                shape: MarkerShape::Diamond,
                size: 10,
                rgba,
            });
            out.push(Overlay3Cmd::Label {
                at: top,
                text: word.into(),
                rgba: [255, 255, 255, 255],
            });
        }
    }
    Ok(out)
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
        EditorCallIn::Tool(_) => Vec::new(),
        EditorCallIn::Panel(_) => {
            let page = panel()?;
            let mut block = rc2k_program::block::BlockWriter::new();
            page.write(&mut block)
                .map_err(|e| format!("the panel does not fit: {e:?}"))?;
            return Ok(block.finish());
        }
        EditorCallIn::Overlay(_) => {
            return overlay_reply(&drawing()?)
                .map_err(|e| format!("the drawing does not fit: {e:?}"));
        }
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
