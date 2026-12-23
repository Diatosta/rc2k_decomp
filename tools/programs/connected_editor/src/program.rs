use crate::cheap_hash::{CheapMap, CheapSet};
use crate::merge::{CornerAt, Meet, merge_steps};
use crate::route;
use rc2k_joined::Direction;
use rc2k_joined::build_preview::{Look, Reach, join_places_of, preview};
use rc2k_joined::course_joins;
use rc2k_joined::doc_entries::{self, DocEntry, JoinTo, MODE, corner_lists, face_lists};
use rc2k_joined::editor_mode;
use rc2k_joined::ground_under::ground_under;
use rc2k_joined::join_doc::Entry;
use rc2k_joined::join_edit::join_ends;
use rc2k_joined::join_edit::{
    ANY_KIND, CornerLightText, CornerRefText, CornerText, CutText, FaceLook, FaceRef,
    FacesLookText, FacesOverText, FacesSwitchesText, FacesTextureText, HideFacesText, LayText,
    LightBy, MOST_FACES as MOST_ENTRY_FACES, MergeAt, MergeText, MoveCornersText, OBJECT_KIND,
    SculptText, SplitText, StanceText,
};
use rc2k_joined::join_frame::{RouteFrame, spans_of_checkpoints};
use rc2k_joined::joins::{
    GroundText, LightText, ObjectText, PictureText, RunText, SideText, TreeWallText,
};
use rc2k_joined::sculpt_edit::{self, SculptMove};
use rc2k_joined::stage_names::StageNames;
use rc2k_program::action::Action;
use rc2k_program::block::BlockWriter;
use rc2k_program::editor::calls::{
    CUT_ACROSS, EditorCallIn, HostEditIn, LookedFace, OpenIn, PlaceMove, PosedObject,
    SculptedPlace, TranslateIn,
};
use rc2k_program::editor::fade;
use rc2k_program::editor::ops::{Op, ops_reply};
use rc2k_program::editor::overlay3::{MarkerShape, Overlay3Cmd, overlay_reply};
use rc2k_program::editor::places::{ModePlace, places_reply};
use rc2k_program::editor::query::{
    CameraRecord, CheckpointRecord, EditorAnswer, EditorItem, EditorQuery, EntryRecord, FaceRecord,
    Info, NO_CORNER, PointRecord, SelectionRecord,
};
use rc2k_program::error::Error;
use rc2k_program::guest::{Failure, editor_query};
use rc2k_program::handlers::Handlers;
use rc2k_program::hud::HudInput;
use rc2k_program::limits::{
    MAX_EDITOR_QUERIES_PER_CALL, MAX_EDITOR_QUERY_CHECKPOINTS, MAX_EDITOR_QUERY_ENTRIES,
    MAX_EDITOR_QUERY_NUMBERS, MAX_EDITOR_QUERY_PLACES, MAX_EDITOR_SELECTION,
    MAX_OVERLAY_LABEL_CHARS,
};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry as MenuEntry, PickIn, Place};
use rc2k_program::page::{Page, Widget};
use rc2k_program::pairing;
use rc2k_program::registration::InitIn;
use std::cell::RefCell;
use std::rc::Rc;

/// The piece's id in the mod's manifest, mods/connected/mod.toml (`id = "route_bar"` under
/// `[[hud_pieces]]`, shown to the player as "Route bar").
const ROUTE_BAR_PIECE: &str = "route_bar";

/// How near, in thousandths of a metre, a face's corner is to a place that it is at it.
const NEAR_MM: i64 = 40;
/// The questions a drawing keeps for the corners of the faces whose centres it asks: one, of
/// all the corners.
const POINT_QUESTIONS: usize = 1;
/// The most places one merge brings together: a merge entry holds a corner of a face at each.
const MOST_MERGE_PLACES: usize = doc_entries::MOST_MERGED;
/// Course units in a metre.
const UNITS: f64 = 65536.0;

thread_local! {
    /// How many questions the call being answered has asked the game.
    static ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// The course as the call being answered was told it is: asked for once a call.
    static COURSE: RefCell<Option<Rc<Course>>> = const { RefCell::new(None) };
}

/// A call begins: it has asked nothing yet.
fn begin_call() {
    ASKED.with(|a| a.set(0));
    COURSE.with(|c| *c.borrow_mut() = None);
}

/// How many more questions the call may ask the game (the game allows a few to one call; a
/// command asks about all its faces in one, so only a drawing's many small ones count them).
fn questions_left() -> usize {
    (MAX_EDITOR_QUERIES_PER_CALL - ASKED.with(std::cell::Cell::get)) as usize
}

/// Asks the game `query`, counted against the call's questions; refused, in words, once they are
/// used.
fn ask<T: EditorItem>(query: &EditorQuery) -> Result<EditorAnswer<T>, String> {
    ask_why(query).map_err(|why| match why {
        Some(e) => e.to_string(),
        None => "the command needs more questions than the game allows a call".into(),
    })
}

/// `ask`, the game's refusal kept as it is (`None`: the call's questions are used).
fn ask_why<T: EditorItem>(query: &EditorQuery) -> Result<EditorAnswer<T>, Option<Error>> {
    if questions_left() == 0 {
        return Err(None);
    }
    ASKED.with(|a| a.set(a.get() + 1));
    // The room that holds any answer the game may give: how many faces meet at a corner, or
    // how long the entries are, is the course's and the document's to say.
    editor_query(query, query.answer_room()).map_err(Some)
}

/// The marks read from the entries of one kind, by the entries' payload.
type ReadByPayload = CheapMap<Vec<u8>, Rc<RefCell<Read>>>;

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
    static READ: RefCell<CheapMap<u16, ReadByPayload>> = RefCell::new(CheapMap::default());
    /// How many times the centres were dropped (the entries' records are made again after).
    static EPOCH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn status(text: impl Into<String>, refused: bool) -> Op {
    Op::Status {
        text: text.into(),
        refused,
    }
}

/// Called once, when the game starts the program. The answer is the list of what the program
/// handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the mods page shows this mod, call `mods_page_entries`: I add entries to it."
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // "When the player picks one of my entries, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "While a race is on the screen, call `route::draw_route_bar` to draw the piece route_bar
    // (as mods/connected/mod.toml lists it), and tell it the course's timed places and each
    // car's way along it."
    // The handler is in the raw form (the game's block in, the drawing's block out) so that it
    // puts in the parts of the bar it keeps from call to call as they were written.
    handlers.hud_frame_raw(ROUTE_BAR_PIECE, &[HudInput::Course], route::draw_route_bar);
    // "When the debug window opens in a race, call `route::debug_section` for my section of it."
    handlers.debug_section(route::debug_section);
    // The join editor, a mode of the stage editor. It is the one part in the raw form: one
    // function, `join_editor`, is given every editor event of the mode as the game's own block
    // and answers the block the game reads. The typed form (`EditorMode`, with a function for
    // each event) writes an overlay's whole drawing anew on every call; this overlay keeps each
    // entry's marks as written bytes from one call to the next and puts the kept pieces
    // together (`drawing`), so that a document of hundreds of entries stays within what a call
    // may run.
    handlers.editor_mode_raw(editor_mode::mode(), join_editor);
    Ok(handlers)
}

/// The handler of `Event::MenuEntries` for the mods page: one entry for each joins document of
/// the rallies whose course this mod builds. The game lists them in `menu.drive_documents` (the
/// rally files decide which they are: mods/connected/rallies/connected.toml has six drives, each
/// with its `document`); an entry's key is its document's target, the name of its file in
/// mods/connected/programs/joins/ (`wales_fwd` is programs/joins/wales_fwd.toml).
fn mods_page_entries(menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    for document in menu.drive_documents {
        let label = format!("Joins: {}", document.title);
        entries.add.push(MenuEntry::new(document.target, label));
    }
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked the entry of a document. The game opens
/// the stage editor in the join editor's mode, on that document's target.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenEditor {
        mode: MODE.into(),
        target: picked.pick.key,
    })
}

/// Every editor event of the join editor's mode, in the raw form: the game's block in, the
/// answer's block out (`answer` reads the one and writes the other).
fn join_editor(input: &[u8]) -> Result<Vec<u8>, Failure> {
    // A call may ask the game only so many questions: the count starts again.
    begin_call();
    answer(input).map_err(Failure)
}

// ---- what the game says about the course -----------------------------------------------------

/// The course of a call: the game's counts and sources, and the joins its stages make.
struct Course {
    info: Info,
    /// The stages in the order driven: their tags, their own numbers and their ways.
    tags: Vec<u32>,
    ids: Vec<u32>,
    ways: Vec<Direction>,
    /// The course takes a stage more than once or turns round: an entry names its join in full.
    extended: bool,
}

/// The course, asked of the game the first time a call needs it.
fn course() -> Result<Rc<Course>, String> {
    if let Some(known) = COURSE.with(|c| c.borrow().clone()) {
        return Ok(known);
    }
    let answer: EditorAnswer<Info> =
        ask(&EditorQuery::Info).map_err(|e| format!("the course: {e}"))?;
    let mut items = answer.items;
    let info = items
        .pop()
        .ok_or_else(|| "the course has no counts".to_owned())?;
    // The document names a mod's stages by their ids: the course says which numbers they have now.
    StageNames::of_labels(info.sources.iter().map(String::as_str))?.put_in_force();
    let places = course_places(&info.sources);
    let tags: Vec<u32> = places.iter().map(|p| p.0).collect();
    let ids: Vec<u32> = tags.iter().map(|&t| course_joins::identity_of(t)).collect();
    let ways: Vec<Direction> = places.iter().map(|p| p.1).collect();
    let extended = course_joins::is_extended(&ids, &ways);
    let course = Rc::new(Course {
        info,
        tags,
        ids,
        ways,
        extended,
    });
    COURSE.with(|c| *c.borrow_mut() = Some(Rc::clone(&course)));
    Ok(course)
}

fn info() -> Result<Info, String> {
    Ok(course()?.info.clone())
}

fn selection() -> Result<SelectionRecord, String> {
    let answer: EditorAnswer<SelectionRecord> =
        ask_why(&EditorQuery::Selection).map_err(|why| match why {
            // The game tells a mode no more of a selection than this.
            Some(Error::TooBig) => format!(
                "the selection is more than the {MAX_EDITOR_SELECTION} faces a command of the mode takes: select fewer"
            ),
            Some(e) => format!("the selection: {e}"),
            None => {
                "the selection: the command needs more questions than the game allows a call".into()
            }
        })?;
    let mut items = answer.items;
    items.pop().ok_or_else(|| "no selection".to_owned())
}

/// The faces numbered `numbers`, in that order, however many they are and wherever they lie: one
/// question (one for each of the game's longest lists).
fn faces(numbers: &[u32]) -> Result<Vec<FaceRecord>, String> {
    let mut found = Vec::with_capacity(numbers.len());
    for part in numbers.chunks(MAX_EDITOR_QUERY_NUMBERS) {
        let answer: EditorAnswer<FaceRecord> = ask(&EditorQuery::FacesByNumber {
            numbers: part.to_vec(),
        })
        .map_err(|e| format!("the faces: {e}"))?;
        found.extend(answer.items);
    }
    if found.len() != numbers.len() {
        return Err("the game answered other faces than were asked for".into());
    }
    Ok(found)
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

/// The faces with a corner at any of `places`, each once: one question for all the places (one
/// for each of the game's longest lists).
fn faces_at(places: &[[i32; 3]]) -> Result<Vec<FaceRecord>, String> {
    let mm = |u: i32| (i64::from(u) * 1000 + 32768).div_euclid(65536);
    let mut asked: Vec<[i64; 2]> = places.iter().map(|p| [mm(p[0]), mm(p[2])]).collect();
    asked.sort_unstable();
    asked.dedup();
    let mut found: Vec<FaceRecord> = Vec::new();
    let mut seen = CheapSet::default();
    for part in asked.chunks(MAX_EDITOR_QUERY_PLACES) {
        let answer: EditorAnswer<FaceRecord> = ask(&EditorQuery::FacesNearPlaces {
            radius_mm: NEAR_MM,
            places_mm: part.to_vec(),
        })
        .map_err(|e| format!("the faces at the picked places: {e}"))?;
        found.extend(answer.items.into_iter().filter(|f| seen.insert(f.number)));
    }
    Ok(found)
}

/// The corners of `faces` by the place each is at (the points of the corners are in `points`), as
/// the game numbers them (a face whose corners were brought together has two or more at one
/// place).
struct CornersByPlace {
    faces: Vec<FaceRecord>,
    at: CheapMap<[i32; 3], Vec<(usize, usize)>>,
}

impl CornersByPlace {
    fn new(faces: Vec<FaceRecord>, points: &Points) -> Self {
        let mut at: CheapMap<[i32; 3], Vec<(usize, usize)>> = CheapMap::default();
        for (n, f) in faces.iter().enumerate() {
            for (k, c) in corners_of(f).iter().enumerate() {
                if let Some(place) = points.get(*c) {
                    at.entry(place).or_default().push((n, k));
                }
            }
        }
        Self { faces, at }
    }

    /// The corners at `place`: each with its face.
    fn at(&self, place: [i32; 3]) -> Vec<(FaceRecord, usize)> {
        self.at
            .get(&place)
            .map(|here| here.iter().map(|&(n, k)| (self.faces[n], k)).collect())
            .unwrap_or_default()
    }
}

/// Every one of `places` with the corners of the faces that have one there: two questions for
/// all of them (the faces, then the points of their corners).
fn corners_at_places(
    places: &[[i32; 3]],
    points: &mut Points,
) -> Result<Vec<PlaceCorners>, String> {
    let near = faces_at(places)?;
    let numbers: Vec<u32> = near.iter().flat_map(corners_of).collect();
    points.fetch(&numbers)?;
    let by_place = CornersByPlace::new(near, points);
    Ok(places
        .iter()
        .map(|&place| (by_place.at(place), place))
        .collect())
}

/// Points of the course the command has asked for.
#[derive(Default)]
struct Points {
    places: CheapMap<u32, [i32; 3]>,
}

impl Points {
    fn get(&self, n: u32) -> Option<[i32; 3]> {
        self.places.get(&n).copied()
    }

    /// Asks for the points `numbers` name that are not known yet: one question (one for each of
    /// the game's longest lists).
    fn fetch(&mut self, numbers: &[u32]) -> Result<(), String> {
        let mut wanted: Vec<u32> = numbers
            .iter()
            .copied()
            .filter(|n| !self.places.contains_key(n))
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        for part in wanted.chunks(MAX_EDITOR_QUERY_NUMBERS) {
            let answer: EditorAnswer<PointRecord> = ask(&EditorQuery::PointsByNumber {
                numbers: part.to_vec(),
            })
            .map_err(|e| format!("the points: {e}"))?;
            for p in answer.items {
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

/// The names of faces as the course is now, each worked out once however many of its corners a
/// command is about.
#[derive(Default)]
struct Names(CheapMap<u32, FaceRef>);

impl Names {
    fn of(
        &mut self,
        f: &FaceRecord,
        sources: &[String],
        points: &Points,
    ) -> Result<FaceRef, String> {
        if let Some(known) = self.0.get(&f.number) {
            return Ok(known.clone());
        }
        let name = name_of(f, sources, points)?;
        self.0.insert(f.number, name.clone());
        Ok(name)
    }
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
fn join_of(names: &[&FaceRef]) -> Result<Filed, String> {
    let course = course()?;
    let tags = &course.tags;
    if tags.len() < 2 {
        return Err("the course names no stage of its own".into());
    }
    let stage = names.iter().find_map(|n| n.stage);
    let at = stage.and_then(|s| tags.iter().position(|&t| t == s));
    let first = match at {
        Some(p) if p + 1 == tags.len() => p - 1,
        Some(p) => p,
        None => 0,
    };
    filed_at(&course, first)
}

/// How the entries of the course's join `join` (counted from 0, its first stage's place in the
/// course) are filed.
fn filed_at(course: &Course, join: usize) -> Result<Filed, String> {
    let (ids, ways) = (&course.ids, &course.ways);
    let (Some(&first), Some(&second)) = (ids.get(join), ids.get(join + 1)) else {
        return Err("the course has no such join".into());
    };
    if !course.extended {
        return Ok((first, None));
    }
    Ok((
        first,
        Some(JoinTo {
            stage: second,
            ends: course_joins::ends_of(ways[join], ways[join + 1]),
        }),
    ))
}

/// The join an entry is filed under: its first stage and, for a course that names its joins in
/// full, the second with the ends.
type Filed = (u32, Option<JoinTo>);

fn filed_op(entry: Entry, (join, to): Filed) -> Result<Op, String> {
    let doc = DocEntry { join, to, entry };
    let (kind, payload) = doc_entries::encode(&doc)?;
    Ok(Op::Add { kind, payload })
}

fn entry_op(entry: Entry, names: &[&FaceRef]) -> Result<Op, String> {
    filed_op(entry, join_of(names)?)
}

/// `items` (each about the face `name` gives) by the join their entries are filed under, the
/// joins in the order they first come: a stage's face under the join its stage says, a face the
/// builder made with the first stage's face of them all (`join_of`). A command over a selection
/// that reaches across joins makes entries for each.
fn by_join<T>(
    items: Vec<T>,
    name: impl Fn(&T) -> &FaceRef,
) -> Result<Vec<(Filed, Vec<T>)>, String> {
    let made = {
        let first: Vec<&FaceRef> = items
            .iter()
            .map(&name)
            .filter(|n| n.stage.is_some())
            .take(1)
            .collect();
        join_of(&first)?
    };
    let mut of_stage: CheapMap<u32, Filed> = CheapMap::default();
    let mut groups: Vec<(Filed, Vec<T>)> = Vec::new();
    for item in items {
        let face = name(&item);
        let filed = match face.stage {
            None => made,
            Some(stage) => match of_stage.get(&stage) {
                Some(filed) => *filed,
                None => {
                    let filed = join_of(&[face])?;
                    of_stage.insert(stage, filed);
                    filed
                }
            },
        };
        match groups.iter_mut().find(|(f, _)| *f == filed) {
            Some((_, group)) => group.push(item),
            None => groups.push((filed, vec![item])),
        }
    }
    Ok(groups)
}

/// The entries `make` gives of `faces`: those of each join in as few entries as hold them (a few
/// faces each named on its own, a selection in runs).
fn face_ops(
    faces: Vec<FaceRef>,
    make: impl Fn(Vec<FaceRef>, Vec<String>) -> Entry,
) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    for (filed, faces) in by_join(faces, |f| f)? {
        for (named, runs) in face_lists(faces)? {
            ops.push(filed_op(make(named, runs), filed)?);
        }
    }
    Ok(ops)
}

/// The entries `make` gives of `corners` (a face and its corner), as `face_ops` does faces.
fn corner_ops(
    corners: Vec<(FaceRef, usize)>,
    make: impl Fn(Vec<CornerRefText>, Vec<String>) -> Entry,
) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    for (filed, corners) in by_join(corners, |c| &c.0)? {
        for (named, runs) in corner_lists(corners)? {
            ops.push(filed_op(make(named, runs), filed)?);
        }
    }
    Ok(ops)
}

// ---- the commands ----------------------------------------------------------------------------------

/// The drawn faces picked (the markers among them left out), the points of their corners asked
/// for.
fn picked_faces(points: &mut Points) -> Result<Vec<FaceRecord>, String> {
    let picked = selection()?;
    if picked.faces.is_empty() {
        return Err("pick a face first".into());
    }
    let records = drawn_only(faces(&picked.faces)?)?;
    let numbers: Vec<u32> = records.iter().flat_map(corners_of).collect();
    points.fetch(&numbers)?;
    Ok(records)
}

/// The faces numbered `numbers`, drawn ones, with their names (the places of a stage's face's
/// corners are not asked for: its name has none).
fn named_faces(numbers: &[u32]) -> Result<Vec<FaceRef>, String> {
    named_records(numbers).map(|(names, _)| names)
}

/// The faces numbered `numbers` as `named_faces` has them, with their records (the markers among
/// them left out).
fn named_records(numbers: &[u32]) -> Result<(Vec<FaceRef>, Vec<FaceRecord>), String> {
    if numbers.is_empty() {
        return Err("pick a face first".into());
    }
    let sources = info()?.sources;
    let records = drawn_only(faces(numbers)?)?;
    let mut points = Points::default();
    let corners: Vec<u32> = records
        .iter()
        .filter(|f| stage_of(f, &sources).is_none())
        .flat_map(corners_of)
        .collect();
    points.fetch(&corners)?;
    let names = records
        .iter()
        .map(|f| name_of_known(f, &sources, &points))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((names, records))
}

/// `records` without the markers: a box over a stretch of the course takes the markers in it
/// too (the route's, the lights'), and entries are of drawn faces. Refused: markers alone.
fn drawn_only(records: Vec<FaceRecord>) -> Result<Vec<FaceRecord>, String> {
    let drawn: Vec<FaceRecord> = records.into_iter().filter(|f| f.kind < 0x10).collect();
    if drawn.is_empty() {
        return Err("only markers are picked: only drawn faces take entries".into());
    }
    Ok(drawn)
}

/// A face's name, the places of its corners being known when it needs them.
fn name_of_known(f: &FaceRecord, sources: &[String], points: &Points) -> Result<FaceRef, String> {
    if stage_of(f, sources).is_some() {
        return Ok(name_at(f, sources, &[]));
    }
    name_of(f, sources, points)
}

/// One of the editor's own edits made entries of the document: a texture of the course's
/// table (named by its kind), switch bits put on and taken off, the corners' light set or
/// stepped, and the rest. An edit is of the whole selection, however many faces that is: up to a
/// dozen faces are named each on its own, more are packed in runs, a few entries for thousands;
/// one undo step for all.
fn translate(call: &TranslateIn) -> Vec<Op> {
    let made = match &call.edit {
        HostEditIn::Texture { kind, faces, .. } => faces_entries(
            faces,
            |names, runs| {
                Entry::FacesTexture(FacesTextureText {
                    faces: names,
                    texture: *kind,
                    // The editor's own texture list sets the face's own picture; a picture over
                    // it is set apart.
                    first_only: true,
                    order: None,
                    second_order: None,
                    record: None,
                    runs,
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
            |names, runs| {
                Entry::FacesSwitches(FacesSwitchesText {
                    faces: names,
                    set: *set,
                    clear: *clear,
                    runs,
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
            |names, runs| {
                Entry::FacesOver(FacesOverText {
                    faces: names,
                    texture: Some(*kind),
                    runs,
                })
            },
            format!("faces given the picture over of kind {kind}"),
        ),
        HostEditIn::OverRemove { faces } => faces_entries(
            faces,
            |names, runs| {
                Entry::FacesOver(FacesOverText {
                    faces: names,
                    texture: None,
                    runs,
                })
            },
            "picture over taken off faces".to_owned(),
        ),
        HostEditIn::Looks { faces } => looks(faces),
        HostEditIn::OverOpacity(value) => opacity_places(Opacity::To(*value)),
        HostEditIn::OverFade => opacity_places(Opacity::Fade),
        HostEditIn::Hide { faces } => hide(faces),
        HostEditIn::Cut {
            at,
            across,
            faces,
            exact_look,
        } => cut(*at, *across, faces, *exact_look),
        HostEditIn::Split { faces } => split(faces),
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
        HostEditIn::ObjectsPosed { objects } => objects_posed(objects),
        HostEditIn::Sculpted { moves } => sculpted(moves),
        HostEditIn::MovedEach { places, objects } => moved_each(places, objects),
        HostEditIn::LightTo(value) => light_places(LightBy::To(*value), Lit::Light),
        HostEditIn::LightStep(by) => light_places(LightBy::Step(*by), Lit::Light),
        HostEditIn::LampTo(value) => light_places(LightBy::To(*value), Lit::Lamp),
        HostEditIn::LightCorners { lights, faces } => {
            corners_as_taken(TakenCorners::Light, *lights, faces)
        }
        HostEditIn::OverCorners { opacity, faces } => {
            corners_as_taken(TakenCorners::Opacity, *opacity, faces)
        }
        // An edit a later game adds: this mode makes no entry of it, and says so.
        _ => Err("the mode has no entry for this edit".to_owned()),
    };
    made.unwrap_or_else(|why| vec![status(why, true)])
}

/// Faces given a texture of the course's table with its picture laid another way: entries for
/// the faces that are laid with the same corner orders, all one step.
fn placed(
    kind: u32,
    record: Option<&str>,
    faces: &[rc2k_program::editor::calls::PlacedFace],
) -> Result<Vec<Op>, String> {
    use rc2k_program::editor::calls::NO_ORDER;
    let given = |o: u8| (o != NO_ORDER).then_some(o);
    // The faces by their two orders (each may be none): the order pair, then the faces' numbers.
    type Orders = (Option<u8>, Option<u8>);
    let mut groups: Vec<(Orders, Vec<u32>)> = Vec::new();
    for f in faces {
        let key = (given(f.order), given(f.second_order));
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, list)) => list.push(f.face),
            None => groups.push((key, vec![f.face])),
        }
    }
    let mut ops = Vec::new();
    for ((order, second_order), numbers) in &groups {
        ops.extend(face_ops(named_faces(numbers)?, |faces, runs| {
            Entry::FacesTexture(FacesTextureText {
                faces,
                texture: kind,
                first_only: true,
                order: *order,
                second_order: *second_order,
                record: record.map(str::to_owned),
                runs,
            })
        })?);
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

/// Faces each given a whole look (the editor's light shaft), as one step: the faces of one look in
/// as few entries as hold them.
fn looks(faces: &[LookedFace]) -> Result<Vec<Op>, String> {
    let mut groups: Vec<(FaceLook, Vec<u32>)> = Vec::new();
    for f in faces {
        let look = FaceLook {
            type_byte: f.type_byte,
            texture: f.texture,
            over_type_byte: f.over_type_byte,
            over_texture: f.over_texture,
            switches: f.switches,
            opacity: f.opacity,
        };
        match groups.iter_mut().find(|(l, _)| *l == look) {
            Some((_, list)) => list.push(f.face),
            None => groups.push((look, vec![f.face])),
        }
    }
    let mut ops = Vec::new();
    for (look, numbers) in &groups {
        ops.extend(face_ops(named_faces(numbers)?, |faces, runs| {
            Entry::FacesLook(FacesLookText {
                faces,
                runs,
                look: *look,
            })
        })?);
    }
    let label = format!("{} face(s) given a whole look", faces.len());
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

/// The entries `make` gives for the faces `numbers` (`face_ops`), as one step.
fn faces_entries(
    numbers: &[u32],
    make: impl Fn(Vec<FaceRef>, Vec<String>) -> Entry,
    label: String,
) -> Result<Vec<Op>, String> {
    let names = named_faces(numbers)?;
    let n = names.len();
    let ops = face_ops(names, make)?;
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

/// A turn or a scale of a selection: the corners of the drawn faces at each of `places` moved by
/// that place's distance (a corner entry each, the faces named as the entries before them leave
/// them), and the objects standing at `objects` moved by theirs, told as one step.
fn moved_each(places: &[PlaceMove], objects: &[PlaceMove]) -> Result<Vec<Op>, String> {
    let places: Vec<&PlaceMove> = places.iter().filter(|m| m.by != [0; 3]).collect();
    let mut ops = Vec::new();
    let mut corners = 0;
    if !places.is_empty() {
        let mut points = Points::default();
        let sources = info()?.sources;
        let at: Vec<[i32; 3]> = places.iter().map(|m| m.at).collect();
        let mut found = corners_at_places(&at, &mut points)?;
        // The drawn faces' corners: an object standing at a corner's place is not moved with it.
        for (here, _) in &mut found {
            here.retain(|(f, _)| f.kind < 0x10);
        }
        if found.iter().any(|(here, _)| here.is_empty()) {
            return Err("no face has a corner at a place moved".into());
        }
        let moves: Vec<(&PlaceCorners, [i32; 3])> =
            found.iter().zip(&places).map(|(f, m)| (f, m.by)).collect();
        corners = moves.iter().map(|((here, _), _)| here.len()).sum();
        ops.extend(corner_entries(&moves, &sources, &points)?);
    }
    let mut moved_objects = 0;
    for o in objects.iter().filter(|o| o.by != [0; 3]) {
        ops.push(entry_op(
            Entry::Corner(CornerText {
                face: object_name(o.at),
                corner: 0,
                by: o.by.map(|v| f64::from(v) / UNITS),
                turn: None,
            }),
            &[],
        )?);
        moved_objects += 1;
    }
    if ops.is_empty() {
        return Err("nothing moved".into());
    }
    // The group and the status line come with them.
    if ops.len() + 2 > rc2k_program::limits::MAX_EDITOR_OPS {
        return Err(format!(
            "{} corners and objects are more than one step holds ({} at most): turn or scale fewer",
            ops.len(),
            rc2k_program::limits::MAX_EDITOR_OPS - 2
        ));
    }
    Ok(vec![
        Op::Group {
            label: "turn or scale".into(),
            ops,
        },
        status(
            format!("{corners} corner(s) and {moved_objects} object(s) moved"),
            false,
        ),
    ])
}

/// The objects given stances (the editor's lean and size): an entry of each one's stance, by
/// where it stands, told as one step.
fn objects_posed(objects: &[PosedObject]) -> Result<Vec<Op>, String> {
    let mut ops = Vec::new();
    for o in objects {
        ops.push(entry_op(
            Entry::Stance(StanceText {
                face: object_name(o.at),
                turn: f64::from(o.turn),
                lean: f64::from(o.lean),
                heading: f64::from(o.lean_heading),
                size: o.size,
            }),
            &[],
        )?);
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: "object stances".into(),
            ops,
        },
        status(format!("{n} object(s) leant or sized"), false),
    ])
}

/// The ground a Sculpt stroke moved: entries of the places moved and how far, as many as the text
/// of each holds, told as one step.
fn sculpted(moves: &[SculptedPlace]) -> Result<Vec<Op>, String> {
    let mut seen = CheapSet::default();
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
            |names, runs| {
                Entry::FacesSwitches(FacesSwitchesText {
                    faces: names,
                    set: change.set,
                    clear: change.clear,
                    runs,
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

/// The faces `numbers` left out of the build: a few each by an entry of its own (one of them
/// can be taken back), a selection by entries of many faces.
fn hide(numbers: &[u32]) -> Result<Vec<Op>, String> {
    let names = named_faces(numbers)?;
    let n = names.len();
    let ops = hide_ops(names)?;
    Ok(vec![
        Op::Group {
            label: "delete faces".into(),
            ops,
        },
        status(format!("{n} face(s) deleted from the joins"), false),
    ])
}

/// The faces `numbers` cut along the plane through `at` square to `across` (the knife's line), their
/// exact look kept or not (`exact_look`): one entry for each join the faces are of, one step.
fn cut(
    at: [i32; 3],
    across: [i32; 3],
    numbers: &[u32],
    exact_look: bool,
) -> Result<Vec<Op>, String> {
    let names = named_faces(numbers)?;
    let n = names.len();
    let at = at.map(|v| f64::from(v) / UNITS);
    let across = across.map(|v| f64::from(v) / f64::from(CUT_ACROSS));
    let ops = face_ops(names, |faces, runs| {
        Entry::Cut(CutText {
            faces,
            runs,
            at,
            across,
            exact_look,
        })
    })?;
    Ok(vec![
        Op::Group {
            label: "cut faces".into(),
            ops,
        },
        status(format!("{n} face(s) cut in the joins"), false),
    ])
}

/// The faces `numbers` split off the faces they share corners with: one entry for each join the
/// faces are of, one step.
fn split(numbers: &[u32]) -> Result<Vec<Op>, String> {
    let names = named_faces(numbers)?;
    let n = names.len();
    let ops = face_ops(names, |faces, runs| Entry::Split(SplitText { faces, runs }))?;
    Ok(vec![
        Op::Group {
            label: "split faces off".into(),
            ops,
        },
        status(format!("{n} face(s) split off in the joins"), false),
    ])
}

/// The entries that leave the faces `names` out of the build.
fn hide_ops(names: Vec<FaceRef>) -> Result<Vec<Op>, String> {
    if names.len() <= MOST_ENTRY_FACES {
        return names
            .iter()
            .map(|name| entry_op(Entry::Hide(name.clone()), &[name]))
            .collect();
    }
    face_ops(names, |faces, runs| {
        Entry::HideFaces(HideFacesText { faces, runs })
    })
}

/// Every picked place with the corners of the faces that have one there.
fn picked_places(points: &mut Points) -> Result<Vec<PlaceCorners>, String> {
    let picked = selection()?;
    if picked.places.is_empty() {
        return Err("pick a corner place first".into());
    }
    let found = corners_at_places(&picked.places, points)?;
    if found.iter().any(|(here, _)| here.is_empty()) {
        return Err("no face has a corner at a picked place".into());
    }
    Ok(found)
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
) -> Result<CheapMap<usize, Vec<[i32; 3]>>, String> {
    let mut geometry: CheapMap<usize, Vec<[i32; 3]>> = CheapMap::default();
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
    geometry: &mut CheapMap<usize, Vec<[i32; 3]>>,
) -> Result<Merged, String> {
    let numbered: Vec<Vec<CornerAt>> = places
        .iter()
        .map(|(here, _)| here.iter().map(|(f, k)| (f.number as usize, *k)).collect())
        .collect();
    let meet = match place {
        MergeAt::First => Meet::Place(0),
        MergeAt::Last => Meet::Place(places.len().saturating_sub(1)),
        MergeAt::Middle => Meet::Middle,
    };
    let steps = merge_steps(&numbered, meet, doc_entries::MOST_MERGED);
    if steps.is_empty() {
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
    for step in &steps {
        // An entry brings its corners to the first of them (which is where they all meet by then)
        // or, the one entry that works the meeting point out, to their middle.
        let place = if step.middle {
            MergeAt::Middle
        } else {
            MergeAt::First
        };
        let mut corners = Vec::new();
        let mut names = Vec::new();
        let mut at = Vec::new();
        for &(number, corner) in &step.corners {
            let f = find(number).ok_or("a face of a merge is not known")?;
            let current = geometry
                .get(&number)
                .ok_or("a face of a merge has no corners")?;
            let place = *current
                .get(corner)
                .ok_or("a corner of a merge is not there")?;
            at.push(place);
            let name = name_at(f, sources, current);
            // A face the builder made is named by its centre, which faces lying on one another
            // share: the corner's place tells the builder which of them is meant.
            let corner_place = name
                .stage
                .is_none()
                .then(|| place.map(|v| (f64::from(v) / UNITS * PLACE_MM).round() / PLACE_MM));
            corners.push(CornerRefText {
                face: name.clone(),
                corner,
                place: corner_place,
            });
            names.push(name);
        }
        // Where the builder will bring them, as it works it out (in metres, back to whole units).
        let to = merged_units(place, &at);
        if at.iter().all(|p| *p == to) {
            // Corners already one place: the entry would change nothing.
            continue;
        }
        for &(number, corner) in &step.corners {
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

/// Millimetres in a metre: a merge's corner place is written to the millimetre.
const PLACE_MM: f64 = 1000.0;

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
    // The places all meet at one, and a merge entry brings a corner of a face from each.
    if places.len() > MOST_MERGE_PLACES {
        return Err(format!(
            "{} places cannot meet at one: {MOST_MERGE_PLACES} at most (rows of places merge in pairs)",
            places.len()
        ));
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
    let sources = info()?.sources;
    let mut points = Points::default();
    let ends: Vec<[i32; 3]> = rungs.iter().flatten().copied().collect();
    let found: Vec<PlaceCorners> = corners_at_places(&ends, &mut points)?;
    // The faces that have no area once the places meet.
    let moves: Vec<([i32; 3], [i32; 3])> = rungs
        .iter()
        .flat_map(|rung| {
            let to = merged_units(place, rung);
            [(rung[0], to), (rung[1], to)]
        })
        .collect();
    let mut flat: CheapMap<usize, FaceRef> = CheapMap::default();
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
    ops.extend(hide_ops(
        away.iter().map(|(_, name)| name.clone()).collect(),
    )?);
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

/// A corner entry for every corner of `moves`' places, each place moved by its own units.
fn corner_entries(
    moves: &[(&PlaceCorners, [i32; 3])],
    sources: &[String],
    points: &Points,
) -> Result<Vec<Op>, String> {
    // The faces' corners as they are while the entries are applied one after the other: an entry
    // moves a corner, so the face a later entry names (by its centre) is named as it will then be.
    let mut geometry: CheapMap<usize, Vec<[i32; 3]>> = CheapMap::default();
    for ((here, _), _) in moves {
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
    for ((here, _), units) in moves {
        let by = units.map(|v| f64::from(v) / UNITS);
        for (f, corner) in here {
            let current = geometry
                .get_mut(&(f.number as usize))
                .ok_or("a face of a place is not known")?;
            let name = name_at(f, sources, current);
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
    Ok(ops)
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
    let moved: usize = places.iter().map(|(here, _)| here.len()).sum();
    let ops = if moved > doc_entries::MOST_MERGED {
        // A selection: every corner named as the course is now (the builder finds them all
        // before it moves any), in entries of many corners.
        let mut corners = Vec::with_capacity(moved);
        let mut names = Names::default();
        for (here, _) in &places {
            for (f, corner) in here {
                corners.push((names.of(f, &sources, &points)?, *corner));
            }
        }
        corner_ops(corners, |corners, runs| {
            Entry::MoveCorners(MoveCornersText { corners, runs, by })
        })?
    } else {
        let moves: Vec<(&PlaceCorners, [i32; 3])> =
            places.iter().map(|place| (place, units)).collect();
        corner_entries(&moves, &sources, &points)?
    };
    Ok(vec![
        Op::Group {
            label: "move corners".into(),
            ops,
        },
        status(
            format!(
                "{moved} corner(s) moved by ({}, {}, {}) m",
                by[0], by[1], by[2]
            ),
            false,
        ),
    ])
}

/// The places of the picked faces' corners, each with the corners of the faces that have one there
/// (one question finds the faces at all the places).
fn places_of_picked_faces(points: &mut Points) -> Result<Vec<PlaceCorners>, String> {
    let picked = picked_faces(points)
        .map_err(|why| format!("pick a corner place (Tab for corners) or faces first ({why})"))?;
    let mut places: Vec<[i32; 3]> = Vec::new();
    let mut seen = CheapSet::default();
    for f in &picked {
        for c in corners_of(f) {
            let place = points.get(c).ok_or("a corner's point is not known")?;
            if seen.insert(place) {
                places.push(place);
            }
        }
    }
    let mut found = corners_at_places(&places, points)?;
    found.retain(|(here, _)| !here.is_empty());
    Ok(found)
}

/// Which light of corners an edit changes.
#[derive(Clone, Copy, PartialEq)]
enum Lit {
    /// Their own light.
    Light,
    /// Their lamp light: how much of the stage's lamps' light is added to it at night.
    Lamp,
}

/// The picked places' corners lit (or given lamp light); with no place picked, every corner of the
/// picked faces. A few places or faces make an entry each (of the corners there), a selection
/// entries of many corners.
fn light_places(light: LightBy, lit: Lit) -> Result<Vec<Op>, String> {
    let mut points = Points::default();
    let sources = info()?.sources;
    // The corners at the picked places; with no place picked, every corner of the picked faces.
    let places: Vec<Vec<(FaceRecord, usize)>> = if selection()?.places.is_empty() {
        let mut groups = Vec::new();
        for f in picked_faces(&mut points).map_err(|why| {
            format!("pick a corner place (Tab for corners) or faces first ({why})")
        })? {
            let here: Vec<(FaceRecord, usize)> = f
                .corners
                .iter()
                .enumerate()
                .filter(|&(k, &c)| c != NO_CORNER && !(k == 3 && f.corners[..3].contains(&c)))
                .map(|(k, _)| (f, k))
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
    let (to, step) = match light {
        LightBy::To(v) => (Some(v), None),
        LightBy::Step(v) => (None, Some(v)),
    };
    let make = |corners, runs| {
        let text = CornerLightText {
            corners,
            to,
            step,
            runs,
        };
        match lit {
            Lit::Light => Entry::CornerLight(text),
            Lit::Lamp => Entry::CornerLamp(text),
        }
    };
    let mut names = Names::default();
    let mut named = |here: &[(FaceRecord, usize)]| {
        here.iter()
            .map(|(f, corner)| Ok((names.of(f, &sources, &points)?, *corner)))
            .collect::<Result<Vec<_>, String>>()
    };
    let corners_lit: usize = places.iter().map(Vec::len).sum();
    let mut ops = Vec::new();
    if places.len() <= MOST_ENTRY_FACES {
        for here in &places {
            ops.extend(corner_ops(named(here)?, make)?);
        }
    } else {
        let all: Vec<(FaceRecord, usize)> = places.into_iter().flatten().collect();
        ops = corner_ops(named(&all)?, make)?;
    }
    let words = match (light, lit) {
        (LightBy::To(0), Lit::Lamp) => "taken off".to_owned(),
        (LightBy::To(v), _) => format!("set to {v}"),
        (LightBy::Step(v), _) if v < 0 => format!("darkened by {}", -v),
        (LightBy::Step(v), _) => format!("lightened by {v}"),
    };
    let (label, what) = match lit {
        Lit::Light => ("light corners", "light"),
        Lit::Lamp => ("lamp light of corners", "lamp light"),
    };
    Ok(vec![
        Op::Group {
            label: label.into(),
            ops,
        },
        status(
            format!("the {what} of {corners_lit} corner(s) {words}"),
            false,
        ),
    ])
}

/// What a taken look gives the corners of faces, one value for each of a face's four corners.
#[derive(Clone, Copy)]
enum TakenCorners {
    /// The corner lights.
    Light,
    /// The opacity of the picture over the faces' own.
    Opacity,
}

/// The corners of the faces numbered `numbers` given the value each has in `values` (a taken
/// look's lights or opacities, corner k of every face the taken face's corner k): the corners
/// that get one value go together, each value its own entries, all one step.
fn corners_as_taken(
    what: TakenCorners,
    values: [u8; 4],
    numbers: &[u32],
) -> Result<Vec<Op>, String> {
    let (names, records) = named_records(numbers)?;
    // The corners by the value they get, the values in the order they first come.
    let mut by_value: Vec<(u8, Vec<(FaceRef, usize)>)> = Vec::new();
    let mut set = 0;
    for (name, f) in names.iter().zip(&records) {
        for (k, &c) in f.corners.iter().enumerate() {
            // A triangle's fourth corner is its third.
            if c == NO_CORNER || (k == 3 && f.corners[..3].contains(&c)) {
                continue;
            }
            set += 1;
            match by_value.iter_mut().find(|(value, _)| *value == values[k]) {
                Some((_, corners)) => corners.push((name.clone(), k)),
                None => by_value.push((values[k], vec![(name.clone(), k)])),
            }
        }
    }
    let mut ops = Vec::new();
    for (value, corners) in by_value {
        ops.extend(corner_ops(corners, |corners, runs| {
            let text = CornerLightText {
                corners,
                to: Some(value),
                step: None,
                runs,
            };
            match what {
                TakenCorners::Light => Entry::CornerLight(text),
                TakenCorners::Opacity => Entry::CornerOpacity(text),
            }
        })?);
    }
    let (label, words) = match what {
        TakenCorners::Light => ("light corners", "the light"),
        TakenCorners::Opacity => (
            "opacity of the picture over",
            "the opacity of the picture over",
        ),
    };
    Ok(vec![
        Op::Group {
            label: label.into(),
            ops,
        },
        status(format!("{words} of {set} corner(s) set as taken"), false),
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
/// for the corners that are to have one value, each value its own.
fn opacity_places(opacity: Opacity) -> Result<Vec<Op>, String> {
    let mut points = Points::default();
    let sources = info()?.sources;
    let places = picked_places(&mut points)
        .map_err(|why| format!("pick corner places first (Tab for corners) ({why})"))?;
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
    let mut names = Names::default();
    for (value, corners) in by_value {
        corners_set += corners.len();
        let named = corners
            .iter()
            .map(|(f, corner)| Ok((names.of(f, &sources, &points)?, *corner)))
            .collect::<Result<Vec<_>, String>>()?;
        ops.extend(corner_ops(named, |corners, runs| {
            Entry::CornerOpacity(CornerLightText {
                corners,
                to: Some(value),
                step: None,
                runs,
            })
        })?);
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

// ---- the mode's own commands ------------------------------------------------------------------

/// How far round the picked face the ground under its foot is looked for, in metres.
const GROUND_REACH_MM: i64 = 14_000;
/// The least a foot is taken down, in metres: one nearer to the ground than this stands on it.
const FOOT_LEAST: f64 = 0.02;
/// How much a `ground` entry made at a place widens the road's land, in metres, and the light a
/// `light` entry made there gives it: values to begin from, changed in the entry's fields.
const WIDEN_TO_BEGIN: f64 = 4.0;
const LIGHT_TO_BEGIN: u8 = 200;

fn metres_of(place: [i32; 3]) -> [f64; 3] {
    place.map(|v| f64::from(v) / UNITS)
}

fn millimetres(units: i32) -> i64 {
    (i64::from(units) * 1000 + 32768).div_euclid(65536)
}

/// The corners' places of a drawn face, in its order.
fn places_of(f: &FaceRecord, points: &Points) -> Result<Vec<[i32; 3]>, String> {
    corners_of(f)
        .iter()
        .map(|c| {
            points
                .get(*c)
                .ok_or_else(|| "a corner's point is not known".to_owned())
        })
        .collect()
}

/// The two lowest corners of the picked face taken down to the ground under them, with the
/// corners of the faces that meet it there. The ground under a corner is looked for among the
/// faces that have no corner at its place: those go down with it.
fn foot_to_ground() -> Result<Vec<Op>, String> {
    let mut points = Points::default();
    let picked = picked_faces(&mut points)?;
    let [face] = picked.as_slice() else {
        return Err("foot to the ground: pick one face (a wall or a fence)".into());
    };
    let corners = places_of(face, &points)?;
    let middle: [i64; 3] = std::array::from_fn(|k| {
        corners.iter().map(|c| i64::from(c[k])).sum::<i64>() / corners.len().max(1) as i64
    });
    let near: EditorAnswer<FaceRecord> = ask_why(&EditorQuery::FacesNear {
        x_mm: millimetres(middle[0] as i32),
        z_mm: millimetres(middle[2] as i32),
        radius_mm: GROUND_REACH_MM,
    })
    .map_err(|why| match why {
        Some(Error::TooBig) => "foot to the ground: too many faces lie round the face".to_owned(),
        Some(e) => format!("the faces round the face: {e}"),
        None => "the command needs more questions than the game allows a call".into(),
    })?;
    let lying: Vec<FaceRecord> = drawn(near.items)
        .into_iter()
        .filter(|f| f.number != face.number && !f.hidden)
        .collect();
    let numbers: Vec<u32> = lying.iter().flat_map(corners_of).collect();
    points.fetch(&numbers)?;
    let around: Vec<Vec<[i32; 3]>> = lying
        .iter()
        .map(|f| places_of(f, &points))
        .collect::<Result<_, String>>()?;
    let mut lowest: Vec<[i32; 3]> = corners.clone();
    lowest.sort_by_key(|c| c[1]);
    lowest.dedup();
    let mut feet: Vec<([i32; 3], [i32; 3])> = Vec::new();
    for place in lowest.into_iter().take(2) {
        let at = metres_of(place);
        let ground: Vec<Vec<[f64; 3]>> = around
            .iter()
            .filter(|corners| !corners.contains(&place))
            .map(|corners| corners.iter().copied().map(metres_of).collect())
            .collect();
        if let Some(y) = ground_under(ground.iter().map(Vec::as_slice), at)
            && y < at[1] - FOOT_LEAST
        {
            feet.push((place, [0, ((y - at[1]) * UNITS).round() as i32, 0]));
        }
    }
    if feet.is_empty() {
        return Err(
            "foot to the ground: no ground under the lowest corners, or they stand on it".into(),
        );
    }
    let at: Vec<[i32; 3]> = feet.iter().map(|(place, _)| *place).collect();
    let places = corners_at_places(&at, &mut points)?;
    let moves: Vec<(&PlaceCorners, [i32; 3])> = places
        .iter()
        .zip(&feet)
        .map(|(place, (_, by))| (place, *by))
        .collect();
    let sources = info()?.sources;
    let ops = corner_entries(&moves, &sources, &points)?;
    let n = feet.len();
    Ok(vec![
        Op::Group {
            label: "foot to the ground".into(),
            ops,
        },
        status(
            format!("{n} corner place(s) taken down to the ground"),
            false,
        ),
    ])
}

/// The drawn faces of `records` (the markers left out).
fn drawn(records: Vec<FaceRecord>) -> Vec<FaceRecord> {
    records.into_iter().filter(|f| f.kind < 0x10).collect()
}

/// The two picked upright faces (fences, walls) joined end to end: the tops of their nearest ends
/// merge at the middle between them, and so do the feet.
fn join_picked_ends() -> Result<Vec<Op>, String> {
    let mut points = Points::default();
    let picked = picked_faces(&mut points)?;
    let [first, second] = picked.as_slice() else {
        return Err("join the ends: pick the two fences or walls to join".into());
    };
    let (a, b) = (places_of(first, &points)?, places_of(second, &points)?);
    let in_metres = |c: &[[i32; 3]]| c.iter().copied().map(metres_of).collect::<Vec<_>>();
    let pairs =
        join_ends(&in_metres(&a), &in_metres(&b)).map_err(|why| format!("join the ends: {why}"))?;
    let rungs: Vec<[[i32; 3]; 2]> = pairs.iter().map(|&(ca, cb)| [a[ca], b[cb]]).collect();
    merge_rungs(MERGE_AT_MIDDLE, &rungs, "join the ends")
}

/// The token of `merge_at` for the middle.
const MERGE_AT_MIDDLE: u32 = 2;

/// The route of the course as a frame to measure places against: its checkpoints, and the
/// stretch of them each stage has (a stage's checkpoints are its own faces; those of the roads
/// between are the builder's).
fn route_frame(course: &Course) -> Result<RouteFrame, String> {
    let mut checkpoints: Vec<CheckpointRecord> = Vec::new();
    loop {
        let answer: EditorAnswer<CheckpointRecord> = ask(&EditorQuery::Route {
            backward: false,
            start: checkpoints.len() as u32,
            count: MAX_EDITOR_QUERY_CHECKPOINTS as u32,
        })
        .map_err(|e| format!("the route: {e}"))?;
        let total = answer.header.total as usize;
        let none = answer.items.is_empty();
        checkpoints.extend(answer.items);
        if none || checkpoints.len() >= total {
            break;
        }
    }
    let numbers: Vec<u32> = checkpoints.iter().map(|c| c.face).collect();
    let of: Vec<Option<u32>> = faces(&numbers)?
        .iter()
        .map(|f| stage_of(f, &course.info.sources))
        .collect();
    let spans = spans_of_checkpoints(&of, &course.tags)?;
    let places: Vec<[f64; 3]> = checkpoints.iter().map(|c| metres_of(c.place)).collect();
    let route = places.iter().map(|at| (at[0], at[2])).collect();
    RouteFrame::new(route, spans)?.with_heights(places.iter().map(|at| at[1]).collect())
}

/// An entry the course is built from, made at a place.
#[derive(Clone, Copy)]
enum Here {
    Run,
    TreeWall,
    Ground,
    Light,
}

impl Here {
    const ALL: [Here; 4] = [Here::Run, Here::TreeWall, Here::Ground, Here::Light];

    fn command(self) -> &'static str {
        match self {
            Here::Run => editor_mode::RUN_HERE,
            Here::TreeWall => editor_mode::TREE_WALL_HERE,
            Here::Ground => editor_mode::GROUND_HERE,
            Here::Light => editor_mode::LIGHT_HERE,
        }
    }

    fn of_command(id: &str) -> Option<Here> {
        Here::ALL.into_iter().find(|here| here.command() == id)
    }
}

/// The place an entry is made at, and whether it is a picked face's: the middle of the face
/// picked first, or where the camera is.
fn place_here() -> Result<([f64; 3], bool), String> {
    let picked = selection()?;
    if let Some(&number) = picked.faces.first() {
        let records = drawn(faces(&[number])?);
        if let Some(face) = records.first() {
            let mut points = Points::default();
            points.fetch(&corners_of(face))?;
            return Ok((centre_of(face, &points)?, true));
        }
    }
    let answer: EditorAnswer<CameraRecord> =
        ask(&EditorQuery::Camera).map_err(|e| format!("the camera: {e}"))?;
    let camera = answer.items.first().ok_or("the game told no camera")?;
    Ok((metres_of(camera.place), false))
}

/// What is told of an entry just made: what it is, where it went (the stage whose end it is at,
/// the side, the metres from that end, and whether that is about the picked face or the camera),
/// what to do next and how to take it back.
fn entry_said(what: &str, stage: u32, side: &str, metres: (f64, f64), picked: bool) -> String {
    format!(
        "{what} at stage {stage}'s end, {side}, {:.0} to {:.0} m ({}): set it in the Entries list, then build the course again; Ctrl+Z takes it back",
        metres.0,
        metres.1,
        if picked {
            "about the picked face"
        } else {
            "nothing picked: where the camera is"
        }
    )
}

/// An entry of the kind `kind` made for the stretch of road about the picked face (or the camera):
/// at the end of the stage that is nearer, on the side the place is on. Its numbers are values to
/// begin from, changed in the entry's fields; the course shows it once it is built again.
fn entry_here(kind: Here) -> Result<Vec<Op>, String> {
    let course = course()?;
    let (at, picked) = place_here()?;
    let place = route_frame(&course)?
        .locate((at[0], at[2]))
        .ok_or("no join of the course is near")?;
    let stretch = place.stretch();
    let (stage, from, to) = (stretch.stage, stretch.from, stretch.to);
    let side = if stretch.left {
        SideText::Left
    } else {
        SideText::Right
    };
    let side_name = if stretch.left { "left" } else { "right" };
    let (entry, what) = match kind {
        Here::Run => (
            Entry::Run(RunText {
                stage,
                side,
                from,
                to,
                height: None,
                distance: None,
                picture: Some(PictureText::Named("barrier".to_owned())),
            }),
            "a barrier run",
        ),
        Here::TreeWall => (
            Entry::TreeWall(TreeWallText {
                stage,
                side,
                from,
                to,
                action: "drop".to_owned(),
                part: None,
                distance: None,
            }),
            "the wall of trees dropped",
        ),
        Here::Ground => (
            Entry::Ground(GroundText {
                stage,
                side,
                from,
                to,
                widen: WIDEN_TO_BEGIN,
                lower: 0.0,
            }),
            "the road's land widened",
        ),
        Here::Light => (
            Entry::Light(LightText {
                stage,
                side,
                from,
                to,
                value: LIGHT_TO_BEGIN,
            }),
            "the land's light",
        ),
    };
    Ok(vec![
        Op::Group {
            label: what.to_owned(),
            ops: vec![filed_op(entry, filed_at(&course, stretch.join)?)?],
        },
        status(
            entry_said(what, stage, side_name, (from, to), picked),
            false,
        ),
    ])
}

/// One of the mode's commands run (a key, the menu, or its button of the panel).
fn command(id: &str) -> Vec<Op> {
    let made = match id {
        editor_mode::FOOT => foot_to_ground(),
        editor_mode::JOIN_ENDS => join_picked_ends(),
        _ => match Here::of_command(id) {
            Some(kind) => entry_here(kind),
            None => Err(format!("no command {id}")),
        },
    };
    made.unwrap_or_else(|why| vec![status(why, true)])
}

/// The panel's buttons: each runs the command at its place in the mode's list.
fn panel_event(token: u32) -> Vec<Op> {
    match token
        .checked_sub(BUTTON_TOKEN_BASE)
        .and_then(|place| editor_mode::COMMANDS.get(place as usize))
    {
        Some((id, ..)) => command(id),
        None => vec![status("the panel has no such control", true)],
    }
}

/// The page of the Item panel: what the document holds, and the buttons of the mode's commands.
/// Most of the editing is the editor's own panels' and keys' (the face and corner edits become
/// entries).
fn panel() -> Result<Page, String> {
    let total = {
        let answer: EditorAnswer<EntryRecord> = ask(&EditorQuery::Document {
            name: doc_entries::DOCUMENT.into(),
            start: 0,
            count: 1,
        })
        .map_err(|e| format!("the document: {e}"))?;
        answer.header.total
    };
    let target = TARGET.with(|t| t.borrow().clone());
    Ok(Page::new("Joins", vec![
            Widget::Fact {
                label: "Document".into(),
                value: target,
            },
            Widget::Fact {
                label: "Entries".into(),
                value: total.to_string(),
            },
            Widget::Text(
                "Pick faces and places (Tab for corners) and use the editor's own keys and panels: Del deletes faces of the build, Ctrl+J merges places, Ctrl+T gives faces the picked face's picture, the coordinates, G and the handle move places or faces whole, the Light section lights them (and sets or clears their lamp light, the light of a night stage's street lamps). R turns and scales, Shift+K cuts, Y splits; objects, sculpting, new faces, light shafts and lines are entries too."
                    .into(),
            ),
            Widget::Heading("A picked wall or fence".into()),
        ]
        .into_iter()
        .chain(buttons(0..editor_mode::FIRST_HERE))
        .chain([
            Widget::Heading("An entry the course is built from".into()),
            Widget::Text(
                "Made for the 20 m of road about the picked face (or the camera), at the nearer stage's end. Set its numbers in the Entries list; \"Build the course again\" there shows it."
                    .into(),
            ),
        ])
        .chain(buttons(editor_mode::FIRST_HERE..editor_mode::COMMANDS.len()))
        .collect()))
}

/// A button's token is its command's place in the mode's list plus this: a page's token is never 0
/// (a `State`, which carries the tooltip, cannot name 0).
const BUTTON_TOKEN_BASE: u32 = 1;

/// The buttons of the commands at `range` of the mode's list, each with its tooltip.
fn buttons(range: std::ops::Range<usize>) -> impl Iterator<Item = Widget> {
    range.flat_map(|n| {
        let (_, label, tip) = editor_mode::COMMANDS[n];
        [
            Widget::Button {
                token: n as u32 + BUTTON_TOKEN_BASE,
                label: label.to_owned(),
            },
            Widget::State {
                token: n as u32 + BUTTON_TOKEN_BASE,
                enabled: true,
                highlight: false,
                tick: false,
                help: String::new(),
                tip: tip.to_owned(),
            },
        ]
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
        Entry::CornerLamp(c) => c
            .corners
            .iter()
            .map(|k| ("lamp", k.face.clone(), YELLOW))
            .collect(),
        Entry::FacesOver(o) => o
            .faces
            .iter()
            .map(|f| ("picture over", f.clone(), BLUE))
            .collect(),
        Entry::FacesLook(l) => l.faces.iter().map(|f| ("look", f.clone(), BLUE)).collect(),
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
    // Each face takes a question, and the corners of all of them one more together.
    let faces_at_most = questions_left().saturating_sub(POINT_QUESTIONS);
    let mut asked: Vec<((u32, u32), Option<FaceRecord>)> = Vec::new();
    for &(stage, number) in wanted.iter().take(faces_at_most) {
        let source = course
            .sources
            .iter()
            .position(|s| course_joins::parse_label(s).map(|(t, _)| t) == Some(stage))
            .and_then(|k| u16::try_from(k).ok());
        let face = source.and_then(|source| {
            let answer: EditorAnswer<FaceRecord> =
                ask(&EditorQuery::FacesOfOrigin { source, number }).ok()?;
            answer.items.first().copied()
        });
        asked.push(((stage, number), face));
    }
    let mut points = Points::default();
    let corners: Vec<u32> = asked
        .iter()
        .filter_map(|(_, f)| f.as_ref())
        .flat_map(corners_of)
        .collect();
    // Corners the game does not answer leave the faces unfound for now: they are asked again.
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
        ask::<EntryRecord>(&EditorQuery::Document {
            name: doc_entries::DOCUMENT.into(),
            start,
            count,
        })
    };
    let Ok(EditorAnswer { header, .. }) = document(0, 1) else {
        return overlay_reply(&[]).map_err(|e| format!("the drawing does not fit: {e:?}"));
    };
    // Only the newest entries are read and marked (the call may run only so many instructions: a
    // handler that runs past them too often is switched off, the editor's own keys with it).
    let first = header.total.saturating_sub(MOST_ENTRIES_MARKED as u32);
    let records = document(first, MOST_ENTRIES_MARKED as u32)
        .map_err(|e| format!("the document: {e}"))?
        .items;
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

// ---- the drawing of the changes not built yet ---------------------------------------------------

/// How far from the route the previews take the road's edge to be, in metres, where an entry names
/// no distance (about half a stage road's width: the road the builder lays is not known before the
/// build).
const ROAD_EDGE: f64 = 4.0;
/// The most entries one drawing previews (each is some hundred lines): the newest that wait.
const MOST_PREVIEWED: usize = 12;
/// The entries read in one question of the document: as many as the game answers.
const ENTRIES_A_QUESTION: u32 = MAX_EDITOR_QUERY_ENTRIES as u32;

thread_local! {
    /// The route as a frame, and the course's revision it was asked at.
    static ROUTE: RefCell<Option<(u32, Rc<RouteFrame>)>> = const { RefCell::new(None) };
}

/// The colour a preview's shape is drawn in.
fn preview_colour(look: Look) -> [u8; 4] {
    match look {
        Look::Route => [255, 255, 255, 140],
        Look::Run => [255, 150, 40, 255],
        Look::Trees => [70, 220, 90, 255],
        Look::Dropped => [255, 70, 60, 255],
        Look::Land => [255, 220, 40, 255],
        Look::Light(v) => [v, v, v, 255],
    }
}

/// The route as a frame at the course's revision `revision`, asked of the game when it is not known.
fn route_at(revision: u32) -> Result<Rc<RouteFrame>, String> {
    if let Some(frame) = ROUTE.with(|r| {
        r.borrow()
            .as_ref()
            .filter(|(at, _)| *at == revision)
            .map(|(_, f)| Rc::clone(f))
    }) {
        return Ok(frame);
    }
    let frame = Rc::new(route_frame(&*course()?)?);
    ROUTE.with(|r| *r.borrow_mut() = Some((revision, Rc::clone(&frame))));
    Ok(frame)
}

/// Every entry of the document, in its order.
fn document_entries() -> Result<Vec<EntryRecord>, String> {
    let mut entries = Vec::new();
    let mut start = 0;
    loop {
        let answer = ask::<EntryRecord>(&EditorQuery::Document {
            name: doc_entries::DOCUMENT.into(),
            start,
            count: ENTRIES_A_QUESTION,
        })
        .map_err(|e| format!("the document: {e}"))?;
        let read = answer.items.len() as u32;
        entries.extend(answer.items);
        start += read;
        if read == 0 || start >= answer.header.total {
            break;
        }
    }
    Ok(entries)
}

/// The document's entries that wait for the course's build (the game marks them), the newest first.
fn waiting_entries() -> Result<Vec<EntryRecord>, String> {
    let mut waiting: Vec<EntryRecord> = document_entries()?
        .into_iter()
        .filter(|e| e.waiting)
        .collect();
    waiting.reverse();
    Ok(waiting)
}

/// The course's joins as the editor's places (the reply of `editor.places`; `revision`: the
/// course's revision the call is for): in the order driven, each seen from its first stage's
/// finish along the road, with the count of the document's entries filed under it.
fn join_places(revision: u32) -> Result<Vec<u8>, String> {
    let course = course()?;
    let frame = route_at(revision)?;
    let joins = course.tags.len().saturating_sub(1);
    let mut counts = vec![0u32; joins];
    for record in document_entries()? {
        // An entry that does not decode is not under any join (as in the waiting overlay).
        let Ok(doc) = doc_entries::decode(record.kind, &record.payload) else {
            continue;
        };
        for place in join_places_of(&doc, &course.ids, &course.ways) {
            if let Some(count) = counts.get_mut(place) {
                *count += 1;
            }
        }
    }
    let units = |p: [f64; 3]| p.map(|m| (m * UNITS).round() as i32);
    let mut places: Vec<ModePlace> = Vec::with_capacity(joins);
    for (join, &count) in counts.iter().enumerate() {
        let (Some([first, second]), Some((at, toward))) =
            (frame.stages_of(join), frame.join_view(join))
        else {
            return Err(format!("the route has no join {}", join + 1));
        };
        let mut place = ModePlace::new(join_name(first, second, &places), units(at), units(toward));
        place.note = match count {
            1 => "1 entry".to_owned(),
            n => format!("{n} entries"),
        };
        places.push(place);
    }
    places_reply(&places).map_err(|e| format!("the places do not fit: {e:?}"))
}

/// The name of the join from stage `first` to `second`: "Join 41-42", with the time it comes in
/// the course after it when the course has that join already ("Join 41-42 (2)").
fn join_name(first: u32, second: u32, before: &[ModePlace]) -> String {
    let name = format!("Join {first}-{second}");
    let taken = |n: &str| before.iter().any(|p| p.name == n);
    let mut again = name.clone();
    let mut time = 1;
    while taken(&again) {
        time += 1;
        again = format!("{name} ({time})");
    }
    again
}

/// What each entry that waits for the course's build will do, drawn where it will be: the reply of
/// the overlay "waiting" (`revision`: the course's revision the call is for).
fn waiting_drawing(revision: u32) -> Result<Vec<u8>, String> {
    let fits = |e| format!("the drawing does not fit: {e:?}");
    // With no document (the mode is not open) or no entry waiting there is nothing to draw.
    let Ok(waiting) = waiting_entries() else {
        return overlay_reply(&[]).map_err(fits);
    };
    if waiting.is_empty() {
        return overlay_reply(&[]).map_err(fits);
    }
    let course = course()?;
    let frame = route_at(revision)?;
    let reach = Reach { edge: ROAD_EDGE };
    let mut commands = Vec::new();
    for record in waiting.iter().take(MOST_PREVIEWED) {
        let Ok(doc) = doc_entries::decode(record.kind, &record.payload) else {
            continue;
        };
        for place in join_places_of(&doc, &course.ids, &course.ways) {
            let Some(shapes) = preview(&frame, place, &doc.entry, reach) else {
                continue;
            };
            let at = |p: [f64; 3]| p.map(|v| v as f32);
            commands.extend(shapes.lines.iter().map(|l| Overlay3Cmd::Line {
                a: at(l.a),
                b: at(l.b),
                width: PREVIEW_LINE_PX,
                rgba: preview_colour(l.look),
            }));
            commands.extend(shapes.fills.iter().map(|f| {
                let [r, g, b, _] = preview_colour(f.look);
                Overlay3Cmd::Poly {
                    points: f.corners.iter().map(|&c| at(c)).collect(),
                    rgba: [r, g, b, PREVIEW_FILL_ALPHA],
                    filled: true,
                }
            }));
            let (place, word) = &shapes.label;
            commands.push(Overlay3Cmd::Label {
                at: at(*place),
                text: label_text(&format!("not built: {word}")),
                rgba: [255, 200, 80, 255],
            });
        }
    }
    if waiting.len() > MOST_PREVIEWED
        && let Some(Overlay3Cmd::Label { at, .. }) = commands.last()
    {
        let at = [at[0], at[1] + 2.0, at[2]];
        commands.push(Overlay3Cmd::Label {
            at,
            text: label_text(&format!(
                "and {} more not built (not drawn)",
                waiting.len() - MOST_PREVIEWED
            )),
            rgba: [255, 160, 60, 255],
        });
    }
    overlay_reply(&commands).map_err(fits)
}

/// How wide a preview's lines are, in pixels.
const PREVIEW_LINE_PX: u8 = 3;
/// How opaque a preview's filled land is (0 to 255): the course shows through.
const PREVIEW_FILL_ALPHA: u8 = 110;

/// `text` cut to what a label holds.
fn label_text(text: &str) -> String {
    text.chars().take(MAX_OVERLAY_LABEL_CHARS).collect()
}

// ---- the events -----------------------------------------------------------------------------------

fn opened(open: &OpenIn) -> Vec<Op> {
    TARGET.with(|t| *t.borrow_mut() = open.target.clone());
    vec![status(
        format!(
            "{}: Ctrl+J merges places, Del deletes faces, Ctrl+G foot to the ground, Ctrl+U joins ends",
            open.target
        ),
        false,
    )]
}

fn answer(input: &[u8]) -> Result<Vec<u8>, String> {
    let call = EditorCallIn::parse(input).ok_or("an input that is not an editor event")?;
    let ops = match call {
        EditorCallIn::Open(open) => opened(&open),
        EditorCallIn::Command(c) => command(&c.command),
        EditorCallIn::MenuPick(_) => vec![status("the mode asks for no menu", true)],
        EditorCallIn::PanelEvent(event) => panel_event(event.token),
        EditorCallIn::Translate(t) => translate(&t),
        EditorCallIn::Tool(_) => Vec::new(),
        EditorCallIn::Panel(_) => {
            let page = panel()?;
            let mut block = rc2k_program::block::BlockWriter::new();
            page.write(&mut block)
                .map_err(|e| format!("the panel does not fit: {e:?}"))?;
            return Ok(block.finish());
        }
        EditorCallIn::Overlay(o) if o.id == editor_mode::WAITING_OVERLAY => {
            return waiting_drawing(o.course_revision);
        }
        EditorCallIn::Overlay(_) => return drawing(),
        EditorCallIn::Places(asked) => return join_places(asked.course_revision),
        // A call a later game adds: the mode does nothing for it.
        _ => Vec::new(),
    };
    ops_reply(&ops).map_err(|e| format!("the ops do not fit: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_made_says_where_it_went_and_how_to_take_it_back() {
        assert_eq!(
            entry_said("the wall of trees dropped", 3, "left", (0.0, 20.0), false),
            "the wall of trees dropped at stage 3's end, left, 0 to 20 m (nothing picked: where the camera is): set it in the Entries list, then build the course again; Ctrl+Z takes it back"
        );
        assert!(
            entry_said("a barrier run", 1, "right", (40.0, 60.0), true)
                .contains("right, 40 to 60 m (about the picked face)")
        );
    }

    /// The longest a stage's number and the metres of a stretch are written.
    #[test]
    fn what_is_told_of_an_entry_and_of_rows_that_do_not_pair_fits_a_status_line() {
        let most = rc2k_program::limits::MAX_EDITOR_STATUS_CHARS;
        let far = (100_000.0, 100_020.0);
        let said = entry_said("the wall of trees dropped", u32::MAX, "right", far, false);
        assert!(said.chars().count() <= most, "{said}");
        // Each second place stands nearer another's partner than its own.
        let crossed = [[0; 3], [65_536, 0, 0], [0, 0, 9], [0, 0, 7]];
        let why = pairing::pair_rows(&crossed).unwrap_err();
        assert!(why.chars().count() <= most, "{why}");
    }

    #[test]
    fn a_join_the_course_takes_again_is_named_with_its_time() {
        let mut places = Vec::new();
        for (a, b) in [(41, 42), (42, 41), (41, 42), (41, 42)] {
            let name = join_name(a, b, &places);
            places.push(ModePlace::new(name, [0; 3], [0; 3]));
        }
        let names: Vec<&str> = places.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Join 41-42",
                "Join 42-41",
                "Join 41-42 (2)",
                "Join 41-42 (3)"
            ]
        );
    }

    #[test]
    fn every_button_has_a_token_that_is_not_zero_and_a_tooltip_state_of_its_own() {
        let widgets: Vec<Widget> = buttons(0..editor_mode::COMMANDS.len()).collect();
        let mut buttons_seen = Vec::new();
        for widget in &widgets {
            if let Widget::Button { token, .. } = widget {
                assert_ne!(*token, 0);
                buttons_seen.push(*token);
            }
        }
        assert_eq!(buttons_seen.len(), editor_mode::COMMANDS.len());
        for (n, token) in buttons_seen.iter().enumerate() {
            let states: Vec<&str> = widgets
                .iter()
                .filter_map(|w| match w {
                    Widget::State { token: t, tip, .. } if t == token => Some(tip.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(states, [editor_mode::COMMANDS[n].2], "button {n}");
        }
    }

    #[test]
    fn a_panel_button_runs_the_command_of_its_place() {
        // The token past the last command, and the token 0 no button has, run nothing.
        for token in [0, editor_mode::COMMANDS.len() as u32 + BUTTON_TOKEN_BASE] {
            let ops = panel_event(token);
            assert!(matches!(&ops[..], [Op::Status { refused: true, .. }]));
        }
    }
}

rc2k_program::interface_program!(init);
