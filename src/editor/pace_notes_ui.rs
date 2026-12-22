//! The stage editor's "Pace notes" window and the notes' marks in the view (the notes are
//! `pace_notes`'s, each change one step of the editor's timeline through `pace_notes::change`).
//!
//! The window lists a direction's notes (a tab each), with what the co-driver will say of each as
//! the game's load makes it (`rc2k_core::race::pace_said`): the distance word or "into", an `auto`
//! corner's grade, the HUD sign and where the call is heard. A note is added, moved, given a length,
//! changed (its words chosen only among the game's recordings) or taken away; "Play" says its call
//! with the game's recordings. In the view each note of the window's direction has a mark at its
//! start and at its end along the route: a click selects the note, a drag moves its start (its end
//! with it) or its end along the route.

use super::panel::Screen;
use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{
    MouseButton, TabItemFlags, TableColumnFlags, TableFlags, TreeNodeFlags, Ui,
};
use rc2k_core::race::pace_file::CourseRoute;
use rc2k_core::race::pace_file::{Corner, Direction, Note, PaceFile, Phrase, PlaceError, phrases};
use rc2k_core::race::pace_said::{self, Said};
use rc2k_core::stage_edit::image::{CourseImage, Point, UNIT, dword};
use rc2k_core::stage_edit::pace_doc::{MainRoad, anchor_at};
use std::time::{Duration, Instant};

/// A note's marks: the start's, the end's and a selected note's stretch, in the window's pixels.
const START_RADIUS: f32 = 6.0;
const END_RADIUS: f32 = 4.0;
const STRETCH: f32 = 6.0;
/// How high above the road the marks stand, in metres.
const MARK_HEIGHT: f64 = 2.5;
/// How near the mouse must be to a mark (or to the route, when a place is picked) to take it, in
/// pixels.
const PICK_RADIUS: f32 = 14.0;
/// The colours: a note, the selected one, a note that is wrong, the place its call is heard at.
const NOTE: [f32; 4] = [1.0, 0.82, 0.3, 1.0];
const CHOSEN: [f32; 4] = [0.45, 1.0, 1.0, 1.0];
const WRONG: [f32; 4] = [1.0, 0.35, 0.3, 1.0];
const HEARD: [f32; 4] = [0.7, 1.0, 0.5, 1.0];
/// A suggested call's mark (a ticked one is filled).
const SUGGESTED: [f32; 4] = [0.85, 0.55, 1.0, 1.0];
/// The words of a row that are wrong.
const RED: [f32; 4] = [1.0, 0.45, 0.4, 1.0];
/// Notes farther from the camera than this have only their number, and farther than `MARK_REACH`
/// no mark (the selected note always has both), in metres.
const LABEL_REACH: f64 = 400.0;
const MARK_REACH: f64 = 1000.0;
/// Metres are typed and dragged to a tenth.
const STEP: f64 = 0.1;
/// The camera put behind a note: how far behind its start and how high, in metres.
const BEHIND: f64 = 14.0;
const ABOVE: f64 = 4.0;
/// The pause between two recordings of a call, as the race's co-driver makes it.
const SPEECH_GAP: Duration = Duration::from_millis(25);
/// A row of the lists, as many text lines.
const ROW_LINES: f32 = 1.25;
/// The rows (with the header's) a list keeps when the window is too small for more: the window
/// scrolls instead.
const LEAST_ROWS: f32 = 4.0;
/// What a cell too narrow for its text ends with (the whole text in its tooltip).
const CUT: &str = "...";

/// What a click on the route is to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    /// The place of the note to add.
    New,
    /// The selected note's start (its end moved with it).
    Start,
    /// The selected note's end.
    End,
}

/// A mark held by the mouse.
#[derive(Clone, Copy, Debug)]
struct Drag {
    direction: Direction,
    id: u32,
    /// The end's mark (`to`), not the start's.
    end: bool,
    /// Where it is now, in metres from the start line.
    metres: f64,
    /// The mouse has moved since the press (a press let go where it was is a click: it selects).
    moved: bool,
    from: [f32; 2],
}

/// The route of a direction, as the window draws and measures it.
#[derive(Default)]
struct RouteView {
    /// Each checkpoint's place.
    places: Vec<Point>,
    /// Each checkpoint's metres from the start line (empty when the route has none).
    metres: Vec<f64>,
    /// What the co-driver says of each note, or the note the course cannot take (`None`: the
    /// direction is not listed).
    said: Option<Result<Vec<Said>, PlaceError>>,
    /// Why the route cannot take each note on its own, by note (`pace_file::alone_problems`): a
    /// note a moved start or finish left outside the route.
    alone: Vec<Option<String>>,
}

impl RouteView {
    fn of(image: &CourseImage, file: &PaceFile, direction: Direction) -> RouteView {
        let route = rc2k_core::race::pace_file::Route::of_course(image, direction);
        let places = rc2k_core::stage_edit::check::route(image, direction.marker_kind())
            .into_iter()
            .map(|face| {
                image
                    .points
                    .get(dword(&image.faces[face as usize], 4) as usize)
                    .copied()
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>();
        let metres = (0..places.len())
            .map(|k| route.metres_at(k))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default();
        let said = file
            .notes(direction)
            .map(|notes| pace_said::said(image, direction, notes, heading));
        let alone = file.notes(direction).map_or_else(Vec::new, |notes| {
            rc2k_core::race::pace_file::alone_problems(notes, &route)
        });
        RouteView {
            places,
            metres,
            said,
            alone,
        }
    }

    /// The place `metres` from the start line, between the checkpoints either side, in metres.
    fn place_at(&self, metres: f64) -> Option<[f64; 3]> {
        if self.metres.is_empty() {
            return None;
        }
        let k = self.metres.partition_point(|&m| m <= metres);
        let unit = f64::from(UNIT);
        let p = |k: usize| self.places[k].map(|v| f64::from(v) / unit);
        let (a, b) = match k {
            0 => return Some(p(0)),
            k if k == self.metres.len() => return Some(p(k - 1)),
            k => (k - 1, k),
        };
        let span = self.metres[b] - self.metres[a];
        let t = if span > 0.0 {
            (metres - self.metres[a]) / span
        } else {
            0.0
        };
        let (pa, pb) = (p(a), p(b));
        Some(std::array::from_fn(|i| pa[i] + (pb[i] - pa[i]) * t))
    }

    /// The route's length from the start line, in metres (for the test driver's description).
    #[cfg(feature = "remote")]
    fn length(&self) -> f64 {
        self.metres.last().copied().unwrap_or(0.0)
    }

    /// The metres of the checkpoint nearest to `at` (metres, across the ground).
    fn metres_near(&self, at: [f64; 3]) -> Option<f64> {
        let unit = f64::from(UNIT);
        let far = |p: &Point| {
            let (dx, dz) = (
                f64::from(p[0]) / unit - at[0],
                f64::from(p[2]) / unit - at[2],
            );
            dx * dx + dz * dz
        };
        let k = (0..self.metres.len())
            .min_by(|&a, &b| far(&self.places[a]).total_cmp(&far(&self.places[b])))?;
        Some(self.metres[k])
    }

    /// The metres of the place of the route under `mouse` (within `reach` pixels; any distance
    /// when `None`).
    fn metres_under(&self, screen: &Screen, mouse: [f32; 2], reach: Option<f32>) -> Option<f64> {
        let mut best: Option<(f32, f64)> = None;
        for k in 0..self.metres.len().saturating_sub(1) {
            let Some((a, b)) =
                screen.segment(lift(self.places[k], 0.0), lift(self.places[k + 1], 0.0))
            else {
                continue;
            };
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx * dx + dy * dy;
            let t = if length > 0.0 {
                (((mouse[0] - a[0]) * dx + (mouse[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (x, y) = (a[0] + dx * t, a[1] + dy * t);
            let d = ((mouse[0] - x).powi(2) + (mouse[1] - y).powi(2)).sqrt();
            if reach.is_some_and(|r| d > r) || best.is_some_and(|(e, _)| e <= d) {
                continue;
            }
            let m = self.metres[k] + (self.metres[k + 1] - self.metres[k]) * f64::from(t);
            best = Some((d, m));
        }
        best.map(|(_, m)| m)
    }
}

/// The game's heading of a link across the ground, as its load tables the checkpoints' angles.
fn heading(dx: i32, dz: i32) -> u32 {
    crate::math::x87::angle_scaled3_to_int(dx, dz, 0.5f32, 65536.0f32, 65536.0f32) as u32
}

/// A place lifted `metres` above a checkpoint.
fn lift(p: Point, metres: f64) -> Point {
    [p[0], p[1] + (metres * f64::from(UNIT)) as i32, p[2]]
}

/// A place in metres as the course's units.
fn units(p: [f64; 3]) -> Point {
    p.map(|v| (v * f64::from(UNIT)).round() as i32)
}

/// The window's view of the course and the notes, made again when either changes.
struct View {
    revision: u32,
    file: PaceFile,
    routes: [RouteView; 2],
    /// How many calls the course's own slots hold (both directions): a copy of a game's stage has
    /// them to import.
    own_calls: usize,
}

impl View {
    fn route(&self, direction: Direction) -> &RouteView {
        &self.routes[usize::from(direction == Direction::Backward)]
    }
}

/// The co-driver's call being played: the recordings still to come and when the next is due.
#[derive(Default)]
struct Speech {
    /// The codes of a call asked for, turned into recordings at the next frame.
    asked: Option<Vec<u8>>,
    sounds: std::collections::VecDeque<u32>,
    due: Option<Instant>,
}

/// The window's state.
pub struct Window {
    pub open: bool,
    /// The direction whose notes are listed and marked.
    direction: Direction,
    /// The direction whose tab the window showed last.
    tab: Option<Direction>,
    /// The selected note, by its number in the document.
    selected: Option<u32>,
    /// The notes' marks are drawn in the view.
    marks: bool,
    picking: Option<Pick>,
    drag: Option<Drag>,
    /// The note to add: its place and its first phrase (in `phrases()`).
    new_at: f64,
    new_call: usize,
    /// The phrase chosen to put after the selected note's (in the phrases that are not corners).
    new_word: usize,
    view: Option<View>,
    speech: Speech,
    /// The window is to be folded (true) or unfolded at the next frame (the test driver's).
    pub(super) fold: Option<bool>,
    /// The list of suggested calls is open: their marks are drawn.
    review: bool,
    /// The list is to be opened (true) or closed at the next frame (the test driver's).
    review_wanted: Option<bool>,
    /// Each suggestion's tick, in the order of `State::suggested` (all ticked when suggested).
    pub(super) ticked: Vec<bool>,
    /// The height of what the window drew from the lists' top down, less the lists, at the last
    /// frame: the room the lists leave for the rest (pixels).
    below_lists: f32,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            open: false,
            direction: Direction::Forward,
            tab: None,
            selected: None,
            marks: true,
            picking: None,
            drag: None,
            new_at: 0.0,
            new_call: 0,
            new_word: 0,
            view: None,
            speech: Speech::default(),
            fold: None,
            review: false,
            review_wanted: None,
            ticked: Vec::new(),
            below_lists: 0.0,
        }
    }
}

/// The window shown or hidden (the shelf's button, the palette).
pub(super) fn toggle(editor: &mut Editor) {
    let w = &mut editor.pace.window;
    w.open = !w.open;
    if !w.open {
        w.picking = None;
        w.drag = None;
    }
}

/// Why the stage has no pace notes to edit, if it has none: they are a mod stage's file.
pub(super) fn why_not(editor: &Editor) -> Option<&'static str> {
    match editor.target {
        Target::Stage(_) => None,
        Target::Edits => Some(
            "pace notes are a mod stage's file (stages/<id>/pacenotes.toml): a stage of the game keeps the calls of its course",
        ),
        Target::Program => Some(
            "this course is built by a mod's program: its calls are those of the stages it joins",
        ),
    }
}

/// The view made again when the course or the notes changed.
fn refresh(editor: &mut Editor) {
    let file = editor.pace.doc.file();
    let revision = editor.course_revision;
    if editor
        .pace
        .window
        .view
        .as_ref()
        .is_some_and(|v| v.revision == revision && v.file == file)
    {
        return;
    }
    let image = &editor.image;
    let own_calls = match &editor.pace.window.view {
        Some(v) if v.revision == revision => v.own_calls,
        _ => {
            let imported = rc2k_core::race::pace_import::import(image);
            Direction::ALL
                .into_iter()
                .map(|d| imported.file.notes(d).map_or(0, <[_]>::len))
                .sum()
        }
    };
    let routes = Direction::ALL.map(|d| RouteView::of(image, &file, d));
    editor.pace.window.view = Some(View {
        revision,
        file,
        routes,
        own_calls,
    });
}

/// The selected note's number in the window's direction's list.
fn selected_index(editor: &Editor) -> Option<usize> {
    let w = &editor.pace.window;
    let id = w.selected?;
    editor
        .pace
        .doc
        .notes(w.direction)?
        .iter()
        .position(|n| n.id == id)
}

/// The note `id` of `direction`: its number and the note.
fn note_by_id(editor: &Editor, direction: Direction, id: u32) -> Option<(usize, Note)> {
    let list = editor.pace.doc.notes(direction)?;
    let n = list.iter().position(|n| n.id == id)?;
    Some((n, list[n].note.clone()))
}

/// Note `n` of `direction` made `note`, kept in order and anchored where it now is (one step): the
/// line said.
fn put(editor: &mut Editor, direction: Direction, n: usize, mut note: Note, what: &str) {
    let old_at = editor
        .pace
        .doc
        .notes(direction)
        .and_then(|l| l.get(n))
        .map(|held| held.note.at);
    if old_at != Some(note.at) {
        note.anchor = anchored(editor, direction, note.at);
    }
    super::pace_notes::change(editor, what, |doc| {
        doc.put_note(direction, n, note).map(drop)
    });
}

/// The anchor of a place on the main road as the course was made from it (none with no road).
fn anchored(
    editor: &Editor,
    direction: Direction,
    at: f64,
) -> Option<rc2k_core::race::pace_file::Anchor> {
    let road = MainRoad::built_of(editor.session.lines())?;
    match anchor_at(&road, &editor.image, direction, at) {
        Ok(anchor) => anchor,
        Err(why) => {
            crate::program_log::log(&format!(
                "editor: a pace note is not anchored to the main road: {why}"
            ));
            None
        }
    }
}

/// Metres rounded to the step they are typed and dragged to.
fn rounded(metres: f64) -> f64 {
    (metres / STEP).round() * STEP
}

/// A note at `at` of the window's direction, its first phrase `call` (one step): it is selected.
fn add(editor: &mut Editor, at: f64, call: Phrase) {
    let direction = editor.pace.window.direction;
    let note = Note {
        at: rounded(at),
        to: None,
        call,
        then: Vec::new(),
        apart: false,
        anchor: anchored(editor, direction, rounded(at)),
    };
    let mut added = None;
    super::pace_notes::change(
        editor,
        &format!("a note added at {:.1} m", note.at),
        |doc| {
            added = Some(doc.add(direction, note)?);
            Ok(())
        },
    );
    if let Some(n) = added {
        editor.pace.window.selected = editor
            .pace
            .doc
            .notes(direction)
            .and_then(|l| l.get(n))
            .map(|held| held.id);
    }
}

/// The command "Add a pace note here": a note at the checkpoint of the window's direction nearest
/// to the camera, an `auto` corner, selected and the window opened.
pub(super) fn add_here(editor: &mut Editor) {
    refresh(editor);
    let direction = editor.pace.window.direction;
    let near = editor
        .pace
        .window
        .view
        .as_ref()
        .and_then(|v| v.route(direction).metres_near(editor.camera.place));
    match near {
        Some(at) => {
            editor.pace.window.open = true;
            add(editor, at, Phrase::Corner(Corner::Auto));
        }
        None => editor.refuse(format!(
            "pace notes: the {} route has no start line to measure from",
            direction.key()
        )),
    }
}

/// The camera put behind the selected note's start, looking along the route.
fn show(editor: &mut Editor, direction: Direction, at: f64) {
    refresh(editor);
    let Some(view) = editor.pace.window.view.as_ref() else {
        return;
    };
    let route = view.route(direction);
    let (Some(here), Some(ahead)) = (route.place_at(at), route.place_at(at + 8.0)) else {
        editor.refuse("pace notes: the route has no start line to measure from");
        return;
    };
    let (dx, dz) = (ahead[0] - here[0], ahead[2] - here[2]);
    let length = (dx * dx + dz * dz).sqrt().max(f64::EPSILON);
    editor.views.leave();
    editor.camera.place = [
        here[0] - dx / length * BEHIND,
        here[1] + ABOVE,
        here[2] - dz / length * BEHIND,
    ];
    editor.camera.yaw = rc2k_core::math::portable::atan2(dx, dz);
    editor.camera.pitch = (-10.0f64).to_radians();
    editor.map = None;
}

/// The call the selected note is said in (its own, or the one it is joined to), played.
pub(super) fn play_selected(editor: &mut Editor) {
    refresh(editor);
    let direction = editor.pace.window.direction;
    let Some(n) = selected_index(editor) else {
        editor.refuse("pace notes: no note is selected");
        return;
    };
    let said = editor
        .pace
        .window
        .view
        .as_ref()
        .and_then(|v| v.route(direction).said.as_ref());
    match said {
        Some(Ok(said)) => {
            let first = (0..=n).rev().find(|&k| said[k].opens_call).unwrap_or(0);
            let last = (n + 1..said.len())
                .find(|&k| said[k].opens_call)
                .unwrap_or(said.len());
            let call = pace_said::calls(&said[first..last]).concat();
            let words = said[first..last]
                .iter()
                .map(Said::words)
                .collect::<Vec<_>>()
                .join(" ");
            editor.pace.window.speech.asked = Some(call);
            editor.message = format!("pace notes: playing \"{words}\"");
        }
        Some(Err(why)) => editor.refuse(format!(
            "pace notes: the {} notes cannot be said as they are: {why}",
            direction.key()
        )),
        None => editor.refuse("pace notes: the direction is not listed"),
    }
}

/// Why "Play" cannot be used now, if it cannot.
pub(super) fn play_why(editor: &Editor) -> Option<String> {
    if let Some(why) = why_not(editor) {
        return Some(why.to_owned());
    }
    selected_index(editor)
        .is_none()
        .then(|| "select a note in the Pace notes window first".to_owned())
}

/// Each frame: the window's view kept up to date, and the call being played goes on, a recording at
/// a time as the race's co-driver says them (the length of each, then 25 ms).
pub(super) fn tick(o: &crate::owners::Owners<'static>, editor: &mut Editor) {
    use rc2k_core::sound::cars::OWN;
    // The marks follow the notes and the course even while the window is folded.
    if editor.pace.window.open && why_not(editor).is_none() {
        refresh(editor);
    }
    let speech = &mut editor.pace.window.speech;
    if let Some(codes) = speech.asked.take() {
        speech.sounds.clear();
        speech.due = None;
        let lists = o.sound.race.cue_lists.get();
        for code in codes {
            let Ok(list) = lists.list(u32::from(code)) else {
                continue;
            };
            let (sounds, count) = rc2k_core::physics::sound_queue::sounds(
                |k| list.get(k as usize).unwrap_or(u32::MAX),
                0,
            );
            speech.sounds.extend(
                sounds[..count as usize]
                    .iter()
                    .filter(|&&s| (s as i32) >= 0),
            );
        }
        crate::remote::editor_speech(&format!(
            "recordings {:?}",
            speech.sounds.iter().collect::<Vec<_>>()
        ));
    }
    if speech.due.is_some_and(|due| Instant::now() < due) {
        return;
    }
    let Some(sound) = speech.sounds.pop_front() else {
        speech.due = None;
        return;
    };
    match crate::sound::sample_duration::sample_duration(o.audio, sound, OWN) {
        Ok(ms) => {
            crate::sound::play_sound::play_sound_in(o.audio, sound, OWN, OWN, 0);
            crate::remote::editor_speech(&format!(
                "recording {sound} played ({ms} ms){}",
                if o.audio.state.settings.sounds_held_back.is_set() {
                    ", but the sounds are held back"
                } else {
                    ""
                }
            ));
            speech.due = Some(Instant::now() + Duration::from_millis(u64::from(ms)) + SPEECH_GAP);
        }
        Err(why) => {
            speech.sounds.clear();
            speech.due = None;
            editor.refuse(format!(
                "pace notes: the co-driver's recording {sound} cannot be played: {}",
                why.0
            ));
        }
    }
}

/// The window's contents.
pub(super) fn body(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    if let Some(why) = why_not(editor) {
        ui.text_wrapped(format!("No pace notes here: {why}."));
        return;
    }
    refresh(editor);
    ui.text_wrapped(
        "The co-driver's calls of this stage, saved with the stage (Ctrl+S) in its pacenotes.toml. Each change is a step of undo (Ctrl+Z).",
    );
    if let Some(why) = editor.pace.unread.clone() {
        ui.text_colored(
            RED,
            format!("The stage's pacenotes.toml cannot be read, so it is left as it is: {why}"),
        );
        return;
    }
    ui.checkbox("Marks in the view", &mut editor.pace.window.marks);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Draws the notes' places on the route in the 3D view, where you can drag them.",
        );
    }
    ui.same_line();
    let own = editor.pace.window.view.as_ref().map_or(0, |v| v.own_calls);
    {
        let _off = ui.begin_disabled_with_cond(own == 0);
        if ui.button("Import the course's calls") {
            let line = super::pace_notes::import(editor);
            editor.message = line;
        }
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(if own == 0 {
            "The course has no calls of its own: a stage built from a road line has none.".to_owned()
        } else {
            format!("Replaces the notes of both directions by the {own} calls the course's own slots hold.")
        });
    }
    direction_tabs(ui, editor);
    let direction = editor.pace.window.direction;
    if editor.pace.doc.notes(direction).is_none() {
        ui.text_wrapped(format!(
            "The file does not list the {} direction: the race keeps the course's own calls for it.",
            direction.key()
        ));
        if ui.button(format!(
            "Give the {} direction calls of its own",
            direction.key()
        )) {
            super::pace_notes::change(editor, &format!("{} listed", direction.key()), |doc| {
                doc.set_listed(direction, true)
            });
        }
        let [_, offered] = list_heights(ui, editor, false);
        let top = ui.cursor_pos()[1];
        let used = suggestions(ui, editor, offered);
        editor.pace.window.below_lists = ui.cursor_pos()[1] - top - used;
        return;
    }
    problems(ui, editor);
    before_start(ui, editor);
    let [notes, offered] = list_heights(ui, editor, true);
    let top = ui.cursor_pos()[1];
    let used = list(ui, editor, notes) + suggestions(ui, editor, offered);
    selected_note(ui, editor);
    add_form(ui, editor);
    ui.separator();
    if ui.button(format!("Silence the {} direction's file", direction.key())) {
        super::pace_notes::change(editor, &format!("{} not listed", direction.key()), |doc| {
            doc.set_listed(direction, false)
        });
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "The direction is taken out of the file with its notes: the race keeps the course's own calls for it (Ctrl+Z puts them back)",
        );
    }
    ui.text_disabled(
        "Grades are the game's: 1 is the gentlest (a radius of about 190 m or more), 5 the sharpest (under about 48 m).",
    );
    editor.pace.window.below_lists = ui.cursor_pos()[1] - top - used;
}

/// The height of a list's row (pixels).
fn row_height(ui: &Ui) -> f32 {
    ui.text_line_height_with_spacing() * ROW_LINES
}

/// The heights of the notes' list (none when `notes` is false or there are no notes) and of the
/// suggestions' (none while they are folded or there are none): the window's room under the lists'
/// top, less what it showed under them at the last frame, shared between the two
/// (`list_heights::share`), so that the lists grow with the window and the buttons under them stay
/// in sight.
fn list_heights(ui: &Ui, editor: &Editor, notes: bool) -> [f32; 2] {
    let row = row_height(ui);
    let direction = editor.pace.window.direction;
    let rows = |n: usize| if n == 0 { 0.0 } else { (n as f32 + 1.0) * row };
    let listed = if notes {
        editor.pace.doc.notes(direction).map_or(0, <[_]>::len)
    } else {
        0
    };
    let offered = if editor.pace.window.review {
        offered(editor, direction).len()
    } else {
        0
    };
    let room = ui.content_region_avail()[1] - editor.pace.window.below_lists;
    let heights = rc2k_core::stage_edit::list_heights::share(
        room,
        &[rows(listed), rows(offered)],
        LEAST_ROWS * row,
    );
    [heights[0], heights[1]]
}

/// A tab for each direction: the window lists and marks the chosen one's notes.
fn direction_tabs(ui: &Ui, editor: &mut Editor) {
    let Some(_bar) = ui.tab_bar("##pace_directions") else {
        return;
    };
    // A direction chosen elsewhere (a command, the test driver) is put up until the bar shows it.
    let wanted = editor.pace.window.direction;
    let putting_up = editor.pace.window.tab != Some(wanted);
    let mut shown = None;
    for direction in Direction::ALL {
        let count = editor.pace.doc.notes(direction).map(<[_]>::len);
        let label = match count {
            Some(n) => format!("{} ({n})###pace_{}", title(direction), direction.key()),
            None => format!(
                "{} (the course's)###pace_{}",
                title(direction),
                direction.key()
            ),
        };
        let flags = if putting_up && direction == wanted {
            TabItemFlags::SET_SELECTED
        } else {
            TabItemFlags::NONE
        };
        if ui.tab_item_with_flags(label, None, flags).is_some() {
            shown = Some(direction);
        }
    }
    let w = &mut editor.pace.window;
    w.tab = shown;
    if let Some(shown) = shown
        && !putting_up
        && shown != w.direction
    {
        w.direction = shown;
        w.selected = None;
        w.picking = None;
    }
}

fn title(direction: Direction) -> &'static str {
    match direction {
        Direction::Forward => "Forward",
        Direction::Backward => "Backward",
    }
}

/// What is wrong with the direction's notes, as the game's load would refuse them.
fn problems(ui: &Ui, editor: &Editor) {
    let direction = editor.pace.window.direction;
    let problem = editor.pace.doc.problem(direction).or_else(|| {
        let view = editor.pace.window.view.as_ref()?;
        view.route(direction).said.as_ref()?.as_ref().err().cloned()
    });
    if let Some(why) = problem {
        ui.text_colored(
            RED,
            format!("The game would refuse the stage: {why}. Saving waits until it is put right."),
        );
    }
}

/// The notes a moved start line left before it, deleted together: the save waits for them.
fn before_start(ui: &Ui, editor: &mut Editor) {
    let count = editor.pace.doc.before_start();
    if count == 0 {
        return;
    }
    ui.text_colored(
        RED,
        format!(
            "{} before the start line (the start was moved along the road).",
            super::words::count(count, "note")
        ),
    );
    if ui.button("Delete the notes before the start##pace_before_start") {
        delete_before_start(editor);
    }
}

/// Every note before the start line deleted, as one step of undo.
pub(super) fn delete_before_start(editor: &mut Editor) -> String {
    let count = editor.pace.doc.before_start();
    let what = format!(
        "{} before the start deleted (Ctrl+Z takes it back)",
        super::words::count(count, "note")
    );
    let line = super::pace_notes::change(editor, &what, |doc| doc.remove_before_start().map(drop));
    editor.pace.window.selected = None;
    line
}

/// The note's red: lost (its road point is gone), outside the route on its own, or the one the load
/// would refuse.
fn wrong_note(editor: &Editor, direction: Direction, n: usize) -> Option<String> {
    let held = editor.pace.doc.notes(direction)?.get(n)?;
    if held.lost {
        return Some(
            "its road point was deleted: it stays at its metres until it is moved".to_owned(),
        );
    }
    let view = editor.pace.window.view.as_ref();
    if let Some(why) = view.and_then(|v| v.route(direction).alone.get(n).cloned().flatten()) {
        return Some(why);
    }
    let problem = editor.pace.doc.problem(direction).or_else(|| {
        view?
            .route(direction)
            .said
            .as_ref()?
            .as_ref()
            .err()
            .cloned()
    })?;
    (problem.note == Some(n)).then_some(problem.why)
}

/// What a note says in the file's words (when the course cannot say it yet).
fn file_words(note: &Note) -> String {
    let first = match note.call {
        Phrase::Corner(Corner::Graded { long: true, .. }) => format!("long {}", note.call.name()),
        call => call.name(),
    };
    std::iter::once(first)
        .chain(note.then.iter().map(|p| p.name()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The notes in a table `height` high: place, end, what is said, the sign, an auto corner's grade
/// and where the call is heard. A click selects a note. Returns the table's height (0: none drawn).
fn list(ui: &Ui, editor: &mut Editor, height: f32) -> f32 {
    let direction = editor.pace.window.direction;
    let notes: Vec<(u32, Note)> = editor
        .pace
        .doc
        .notes(direction)
        .unwrap_or_default()
        .iter()
        .map(|n| (n.id, n.note.clone()))
        .collect();
    if notes.is_empty() {
        ui.text_wrapped(format!(
            "The {} direction has no notes: the co-driver is silent on it. Add one below, or with Ctrl+Space \"Add a pace note here\".",
            direction.key()
        ));
        return 0.0;
    }
    let said = editor
        .pace
        .window
        .view
        .as_ref()
        .and_then(|v| v.route(direction).said.clone())
        .and_then(Result::ok);
    let metres: Vec<f64> = editor
        .pace
        .window
        .view
        .as_ref()
        .map(|v| v.route(direction).metres.clone())
        .unwrap_or_default();
    let flags =
        TableFlags::BORDERS | TableFlags::ROW_BG | TableFlags::SCROLL_Y | TableFlags::RESIZABLE;
    // A table out of sight is not begun, but its room is kept all the same.
    let Some(_table) = ui.begin_table_with_sizing("##pace_list", 7, flags, [0.0, height], 0.0)
    else {
        return height;
    };
    ui.table_setup_scroll_freeze(0, 1);
    ui.table_setup_column_stretch_weight("#", TableColumnFlags::NONE, 0.35);
    ui.table_setup_column_stretch_weight("At (m)", TableColumnFlags::NONE, 0.7);
    ui.table_setup_column_stretch_weight("Long", TableColumnFlags::NONE, 0.5);
    ui.table_setup_column_stretch_weight("Says", TableColumnFlags::NONE, 2.6);
    ui.table_setup_column_stretch_weight("Sign", TableColumnFlags::NONE, 0.4);
    ui.table_setup_column_stretch_weight("Auto grade", TableColumnFlags::NONE, 1.7);
    ui.table_setup_column_stretch_weight("Heard at", TableColumnFlags::NONE, 0.7);
    ui.table_headers_row();
    let mut clicked = None;
    for (n, (id, note)) in notes.iter().enumerate() {
        let wrong = wrong_note(editor, direction, n);
        let colour = if wrong.is_some() {
            RED
        } else {
            ui.style_color(crate::platform::ffi::imgui::ui::StyleColor::Text)
        };
        let row = said.as_ref().and_then(|s| s.get(n));
        ui.table_next_row();
        ui.table_next_column();
        if ui
            .selectable_config(format!("{}##pace_row{id}", n + 1))
            .selected(editor.pace.window.selected == Some(*id))
            .span_all_columns(true)
            .build()
        {
            clicked = Some(*id);
        }
        if let Some(why) = &wrong
            && ui.is_item_hovered()
        {
            ui.tooltip_text(why);
        }
        ui.table_next_column();
        ui.text_colored(colour, format!("{:.1}", note.at));
        ui.table_next_column();
        if let Some(to) = note.to {
            ui.text_colored(colour, format!("{:.0}", to - note.at));
        }
        ui.table_next_column();
        let words = row.map_or_else(|| file_words(note), Said::words);
        cell_text(
            ui,
            colour,
            &if note.apart {
                format!("{words} (apart)")
            } else {
                words
            },
        );
        ui.table_next_column();
        if let Some(sign) = row.and_then(|r| r.sign) {
            sign_picture(ui, sign, ui.text_line_height());
            if ui.is_item_hovered() {
                ui.tooltip_text(format!(
                    "The HUD shows the sign of {}",
                    pace_said::sign_name(sign)
                ));
            }
        }
        ui.table_next_column();
        if let Some(auto) = row.and_then(|r| r.auto) {
            cell_text(
                ui,
                colour,
                &format!(
                    "{}, {:.0} deg",
                    pace_said::code_words(auto.code),
                    auto.degrees.abs()
                ),
            );
        }
        ui.table_next_column();
        match row {
            Some(r) if r.opens_call => {
                let at = metres.get(r.heard_at).copied().unwrap_or_default();
                cell_text(ui, colour, &format!("{at:.0} m"));
            }
            Some(_) => ui.text_disabled("joined"),
            None => {}
        }
    }
    if let Some(id) = clicked {
        let w = &mut editor.pace.window;
        w.selected = (w.selected != Some(id)).then_some(id);
        w.picking = None;
    }
    height
}

/// `text` in a table's cell, cut to the cell's width with "..." when it is wider (the whole text in
/// the cell's tooltip), so that no text runs into the next column.
fn cell_text(ui: &Ui, colour: [f32; 4], text: &str) {
    let room = ui.content_region_avail()[0];
    if ui.calc_text_size(text)[0] <= room {
        ui.text_colored(colour, text);
        return;
    }
    // The longest start of the text that fits with the cut's mark, found by halving.
    let ends: Vec<usize> = text.char_indices().map(|(k, _)| k).collect();
    let cut = |n: usize| format!("{}{CUT}", text[..ends[n]].trim_end());
    let (mut fits, mut over) = (0, ends.len());
    while over - fits > 1 {
        let mid = (fits + over) / 2;
        if ui.calc_text_size(cut(mid))[0] <= room {
            fits = mid;
        } else {
            over = mid;
        }
    }
    ui.text_colored(colour, cut(fits));
    if ui.is_item_hovered() {
        ui.tooltip_text(text);
    }
}

/// The suggestions of `direction`: their places in `State::suggested`.
fn offered(editor: &Editor, direction: Direction) -> Vec<usize> {
    editor
        .pace
        .suggested
        .iter()
        .enumerate()
        .filter(|(_, (d, _))| *d == direction)
        .map(|(k, _)| k)
        .collect()
}

/// The calls suggested from the road (`pace_notes::suggest`), for review, in a table `height` high:
/// each with a tick and its reason; the ticked ones, or all, taken among the notes or in their place
/// (one step). Returns the table's height (0: none drawn).
fn suggestions(ui: &Ui, editor: &mut Editor, height: f32) -> f32 {
    if let Some(open) = editor.pace.window.review_wanted.take() {
        ui.set_next_item_open(open);
    }
    let open = ui.collapsing_header("Suggested from the road", TreeNodeFlags::empty());
    editor.pace.window.review = open;
    if !open {
        return 0.0;
    }
    if ui.button("Suggest") {
        super::pace_notes::suggest(editor);
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "Reads the route both ways and suggests notes for bends, hairpins, crests, junctions, fords, bridges and the finish. Nothing changes until you take them.",
        );
    }
    let w = &mut editor.pace.window;
    w.ticked.resize(editor.pace.suggested.len(), true);
    let direction = w.direction;
    let shown = offered(editor, direction);
    if editor.pace.suggested.is_empty() {
        ui.same_line();
        ui.text_disabled("No suggestions yet.");
        return 0.0;
    }
    ui.same_line();
    if ui.button("Tick all") {
        for &k in &shown {
            editor.pace.window.ticked[k] = true;
        }
    }
    ui.same_line();
    if ui.button("Tick none") {
        for &k in &shown {
            editor.pace.window.ticked[k] = false;
        }
    }
    if shown.is_empty() {
        ui.text_wrapped(format!(
            "Nothing is suggested for the {} direction.",
            direction.key()
        ));
        return 0.0;
    }
    let flags =
        TableFlags::BORDERS | TableFlags::ROW_BG | TableFlags::SCROLL_Y | TableFlags::RESIZABLE;
    if let Some(_table) =
        ui.begin_table_with_sizing("##pace_suggested", 6, flags, [0.0, height], 0.0)
    {
        ui.table_setup_scroll_freeze(0, 1);
        ui.table_setup_column_stretch_weight("Take", TableColumnFlags::NONE, 0.45);
        ui.table_setup_column_stretch_weight("At (m)", TableColumnFlags::NONE, 0.7);
        ui.table_setup_column_stretch_weight("Long", TableColumnFlags::NONE, 0.5);
        ui.table_setup_column_stretch_weight("Says", TableColumnFlags::NONE, 1.8);
        ui.table_setup_column_stretch_weight("What", TableColumnFlags::NONE, 0.9);
        ui.table_setup_column_stretch_weight("Why", TableColumnFlags::NONE, 3.0);
        ui.table_headers_row();
        let text = ui.style_color(crate::platform::ffi::imgui::ui::StyleColor::Text);
        for (n, &k) in shown.iter().enumerate() {
            let (_, s) = &editor.pace.suggested[k];
            let (note, kind, reason, says) =
                (s.note.clone(), s.kind, s.reason.clone(), s.says.clone());
            ui.table_next_row();
            ui.table_next_column();
            let mut tick = editor.pace.window.ticked[k];
            if ui.checkbox(format!("{}##pace_tick{k}", n + 1), &mut tick) {
                editor.pace.window.ticked[k] = tick;
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "Tick the suggestions to take; Take ticked puts them in the notes.",
                );
            }
            ui.table_next_column();
            cell_text(ui, text, &format!("{:.1}", note.at));
            ui.table_next_column();
            if let Some(to) = note.to {
                cell_text(ui, text, &format!("{:.0}", to - note.at));
            }
            ui.table_next_column();
            cell_text(ui, SUGGESTED, &says);
            ui.table_next_column();
            cell_text(ui, text, kind.name());
            ui.table_next_column();
            cell_text(ui, text, &reason);
        }
    }
    let ticked: Vec<usize> = shown
        .iter()
        .enumerate()
        .filter(|(_, k)| editor.pace.window.ticked[**k])
        .map(|(n, _)| n)
        .collect();
    {
        let _off = ui.begin_disabled_with_cond(ticked.is_empty());
        if ui.button(format!("Take ticked ({})", ticked.len())) {
            super::pace_notes::take(editor, direction, Some(&ticked), false);
        }
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "Puts the ticked suggestions among the notes (one step of undo); one that overlaps a note there is left out",
        );
    }
    ui.same_line();
    if ui.button("Take all") {
        super::pace_notes::take(editor, direction, None, false);
    }
    ui.same_line();
    if ui.button("In place of the notes") {
        super::pace_notes::take(editor, direction, None, true);
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(format!(
            "Every suggestion of the {} direction in place of its notes (one step of undo: Ctrl+Z puts the notes back)",
            direction.key()
        ));
    }
    height
}

/// A drawing of the HUD's sign `sign` in a square of side `side`, as an item of the window: an
/// arrow up the square that turns to its side as the sign does (more for a sharper grade, square
/// for a square corner, back on itself for a hairpin).
fn sign_picture(ui: &Ui, sign: u8, side: f32) {
    ui.dummy([side, side]);
    let [x, y] = ui.item_rect_min();
    let list = ui.get_window_draw_list();
    let to_side = if pace_said::sign_is_left(sign) {
        -1.0
    } else {
        1.0
    };
    let kind = pace_said::sign_kind(sign);
    // The turn in degrees, and the radius of its bend as a share of the square.
    let (turn, radius) = match kind {
        0..=4 => (25.0 + 20.0 * f32::from(kind), 0.4),
        5 => (90.0, 0.0),
        6 => (180.0, 0.22),
        _ => (180.0, 0.13),
    };
    let s = side;
    let mut at = [
        x + s * (0.5 - 0.22 * to_side * f32::from(u8::from(kind >= 6))),
        y + s * 0.95,
    ];
    let mut points = vec![at];
    at[1] -= s * 0.4;
    points.push(at);
    let mut heading = 0.0f32;
    if radius == 0.0 {
        at[0] += to_side * s * 0.38;
        points.push(at);
        heading = 90.0;
    } else {
        let steps = 10;
        let step_turn = turn / steps as f32;
        let step_length = (radius * s) * step_turn.to_radians();
        for _ in 0..steps {
            heading += step_turn;
            let h = heading.to_radians();
            at = [
                at[0] + to_side * rc2k_core::math::portable::sinf(h) * step_length,
                at[1] - rc2k_core::math::portable::cosf(h) * step_length,
            ];
            points.push(at);
        }
        if kind < 5 {
            let h = heading.to_radians();
            let length = s * 0.15;
            at = [
                at[0] + to_side * rc2k_core::math::portable::sinf(h) * length,
                at[1] - rc2k_core::math::portable::cosf(h) * length,
            ];
            points.push(at);
        }
    }
    let colour = NOTE;
    list.add_polyline(points, colour).thickness(2.0).build();
    let h = heading.to_radians();
    let (fx, fy) = (
        to_side * rc2k_core::math::portable::sinf(h),
        -rc2k_core::math::portable::cosf(h),
    );
    let (px, py) = (-fy, fx);
    let head = s * 0.28;
    list.add_triangle(
        [at[0] + fx * head, at[1] + fy * head],
        [at[0] + px * head * 0.6, at[1] + py * head * 0.6],
        [at[0] - px * head * 0.6, at[1] - py * head * 0.6],
        colour,
    )
    .filled(true)
    .build();
}

/// A field of metres, set when the typing ends: the value typed if it changed.
fn metres_field(ui: &Ui, label: &str, shown: f64) -> Option<f64> {
    let mut typed = shown;
    ui.set_next_item_width(ui.current_font_size() * 6.0);
    if let Ok(input) = ui.input_double_config(label).try_display_format("%.1f") {
        input.build(&mut typed);
    }
    (ui.is_item_deactivated_after_edit() && (typed - shown).abs() >= STEP / 2.0)
        .then_some(rounded(typed))
}

/// The button that has the next click on the route set a place: `Pick` while it waits.
fn pick_button(ui: &Ui, editor: &mut Editor, pick: Pick, id: &str) {
    let w = &mut editor.pace.window;
    let label = if w.picking == Some(pick) {
        format!("Click the route...##{id}")
    } else {
        format!("Pick on the route##{id}")
    };
    if ui.button(label) {
        w.picking = if w.picking == Some(pick) {
            None
        } else {
            Some(pick)
        };
        w.marks = true;
    }
}

/// The selected note: its place, its length, its words, and Play, Show and Delete.
fn selected_note(ui: &Ui, editor: &mut Editor) {
    let direction = editor.pace.window.direction;
    let Some(id) = editor.pace.window.selected else {
        return;
    };
    let Some((n, note)) = note_by_id(editor, direction, id) else {
        editor.pace.window.selected = None;
        return;
    };
    ui.separator_with_text(format!("Note {}", n + 1));
    if let Some(why) = wrong_note(editor, direction, n) {
        ui.text_colored(RED, format!("Wrong: {why}."));
    }
    // Its place: the start (the end moves with it) and the end.
    if let Some(at) = metres_field(ui, "Starts at (m)##pace_at", note.at) {
        let mut moved = note.clone();
        moved.to = note.to.map(|to| rounded(to + at - note.at));
        moved.at = at;
        put(
            editor,
            direction,
            n,
            moved,
            &format!("note {} moved", n + 1),
        );
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Where along the route the note's words begin, in metres from the start.",
        );
    }
    ui.same_line();
    pick_button(ui, editor, Pick::Start, "pace_pick_start");
    let mut ends = note.to.is_some();
    if ui.checkbox("Ends at a place of its own##pace_ends", &mut ends) {
        let mut changed = note.clone();
        changed.to = ends.then(|| rounded(note.at + 40.0));
        put(
            editor,
            direction,
            n,
            changed,
            &format!("note {} end set", n + 1),
        );
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "Off: the note ends just after its words. An auto corner is graded over its length, from its start to its end",
        );
    }
    if let Some(to) = note.to {
        if let Some(to) = metres_field(ui, "Ends at (m)##pace_to", to) {
            let mut changed = note.clone();
            changed.to = Some(to);
            put(
                editor,
                direction,
                n,
                changed,
                &format!("note {} end moved", n + 1),
            );
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Where along the route the note ends, in metres from the start.",
            );
        }
        ui.same_line();
        if let Some(length) = metres_field(ui, "Length (m)##pace_length", to - note.at) {
            let mut changed = note.clone();
            changed.to = Some(rounded(note.at + length));
            put(
                editor,
                direction,
                n,
                changed,
                &format!("note {} length set", n + 1),
            );
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "How long the note lasts along the route; it sets where the note ends.",
            );
        }
        ui.same_line();
        pick_button(ui, editor, Pick::End, "pace_pick_end");
    }
    words_editor(ui, editor, direction, n, &note);
    // What the co-driver makes of it.
    let said = editor.pace.window.view.as_ref().and_then(|v| {
        let route = v.route(direction);
        let said = route.said.as_ref()?.as_ref().ok()?.get(n)?.clone();
        Some((said, route.metres.clone()))
    });
    if let Some((said, metres)) = said {
        let heard = metres.get(said.heard_at).copied().unwrap_or_default();
        ui.text_wrapped(format!(
            "Said: \"{}\"{}. Heard as the car nears {heard:.0} m (the end of the note before its call), about a second before it gets there.",
            said.words(),
            if said.opens_call { "" } else { ", in the call of the note before" }
        ));
        if let Some(auto) = said.auto {
            ui.text_wrapped(format!(
                "The game grades this auto corner {}: the route turns {:.0} degrees over {:.0} m.",
                pace_said::code_words(auto.code),
                auto.degrees.abs(),
                auto.metres
            ));
        }
    }
    if ui.button("Play##pace_play") {
        play_selected(editor);
    }
    ui.same_line();
    if ui.button("Show##pace_show") {
        show(editor, direction, note.at);
    }
    ui.same_line();
    if ui.button("Delete##pace_delete") {
        super::pace_notes::change(editor, &format!("note {} deleted", n + 1), |doc| {
            doc.remove(direction, n)
        });
        editor.pace.window.selected = None;
    }
}

/// The note's words: its first phrase (and "long"), the phrases after it, and whether it is said
/// apart from the note after it. Only the game's recordings are offered.
fn words_editor(ui: &Ui, editor: &mut Editor, direction: Direction, n: usize, note: &Note) {
    let all = phrases();
    let names: Vec<String> = all.iter().map(|p| p.name()).collect();
    let plain = |p: Phrase| match p {
        Phrase::Corner(Corner::Graded { side, grade, .. }) => Phrase::Corner(Corner::Graded {
            side,
            grade,
            long: false,
        }),
        p => p,
    };
    let mut chosen = all.iter().position(|&p| p == plain(note.call)).unwrap_or(0);
    ui.set_next_item_width(ui.current_font_size() * 10.0);
    if ui.combo_simple_string("Call##pace_call", &mut chosen, &names) {
        let mut changed = note.clone();
        changed.call = all[chosen];
        put(
            editor,
            direction,
            n,
            changed,
            &format!("note {} call changed", n + 1),
        );
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "What the co-driver says, from the game's recordings.");
    }
    if let Phrase::Corner(Corner::Graded { side, grade, long }) = note.call {
        ui.same_line();
        let mut is_long = long;
        if ui.checkbox("Long##pace_long", &mut is_long) {
            let mut changed = note.clone();
            changed.call = Phrase::Corner(Corner::Graded {
                side,
                grade,
                long: is_long,
            });
            put(
                editor,
                direction,
                n,
                changed,
                &format!("note {} long or not", n + 1),
            );
        }
        if ui.is_item_hovered() {
            super::hint::tip(ui, "Makes the graded corner a long one.");
        }
    }
    let mut taken = None;
    let mut raised = None;
    if note.then.is_empty() {
        ui.text_disabled("No words after it.");
    } else {
        ui.text("Then:");
    }
    for (k, phrase) in note.then.iter().enumerate() {
        let _id = ui.push_id(&format!("pace_then{k}"));
        ui.bullet_text(phrase.name());
        ui.same_line();
        if k > 0 && ui.small_button("Up") {
            raised = Some(k);
        }
        ui.same_line();
        if ui.small_button("Delete") {
            taken = Some(k);
        }
    }
    if let Some(k) = raised {
        let mut changed = note.clone();
        changed.then.swap(k - 1, k);
        put(
            editor,
            direction,
            n,
            changed,
            &format!("note {} words reordered", n + 1),
        );
    }
    if let Some(k) = taken {
        let mut changed = note.clone();
        changed.then.remove(k);
        put(
            editor,
            direction,
            n,
            changed,
            &format!("note {} word deleted", n + 1),
        );
    }
    let after: Vec<Phrase> = all
        .iter()
        .copied()
        .filter(|p| !matches!(p, Phrase::Corner(_)))
        .collect();
    let after_names: Vec<String> = after.iter().map(|p| p.name()).collect();
    let w = &mut editor.pace.window;
    w.new_word = w.new_word.min(after.len().saturating_sub(1));
    ui.set_next_item_width(ui.current_font_size() * 10.0);
    ui.combo_simple_string("##pace_new_word", &mut w.new_word, &after_names);
    if ui.is_item_hovered() {
        ui.tooltip_text("A word to put after the note's words: Add the word puts it last");
    }
    let word = after[w.new_word];
    ui.same_line();
    if ui.button("Add the word##pace_add_word") {
        let mut changed = note.clone();
        changed.then.push(word);
        put(
            editor,
            direction,
            n,
            changed,
            &format!("note {} word added", n + 1),
        );
    }
    let mut apart = note.apart;
    if ui.checkbox("Said apart from the next note##pace_apart", &mut apart) {
        let mut changed = note.clone();
        changed.apart = apart;
        put(
            editor,
            direction,
            n,
            changed,
            &format!("note {} apart or not", n + 1),
        );
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "On: the next note is never joined to this one with \"into\"; it is called on its own",
        );
    }
}

/// The form that adds a note: its place (typed, the camera's or picked on the route) and its
/// first phrase.
fn add_form(ui: &Ui, editor: &mut Editor) {
    ui.separator_with_text("Add a note");
    let direction = editor.pace.window.direction;
    let shown = editor.pace.window.new_at;
    if let Some(at) = metres_field(ui, "At (m)##pace_new_at", shown) {
        editor.pace.window.new_at = at;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Where along the route the new note goes, in metres from the start.",
        );
    }
    ui.same_line();
    if ui.button("Here##pace_new_here") {
        let near = editor
            .pace
            .window
            .view
            .as_ref()
            .and_then(|v| v.route(direction).metres_near(editor.camera.place));
        if let Some(at) = near {
            editor.pace.window.new_at = rounded(at);
        }
    }
    if ui.is_item_hovered() {
        ui.tooltip_text("The checkpoint of the route nearest to the camera");
    }
    ui.same_line();
    pick_button(ui, editor, Pick::New, "pace_pick_new");
    let all = phrases();
    let names: Vec<String> = all.iter().map(|p| p.name()).collect();
    let w = &mut editor.pace.window;
    w.new_call = w.new_call.min(all.len() - 1);
    ui.set_next_item_width(ui.current_font_size() * 10.0);
    ui.combo_simple_string("Call##pace_new_call", &mut w.new_call, &names);
    if ui.is_item_hovered() {
        super::hint::tip(ui, "What the co-driver says, from the game's recordings.");
    }
    let (at, call) = (w.new_at, all[w.new_call]);
    ui.same_line();
    if ui.button("Add the note##pace_add") {
        add(editor, at, call);
    }
}

/// Whether a mark of the view is held by the mouse.
pub(super) fn dragging(editor: &Editor) -> bool {
    editor.pace.window.drag.is_some()
}

/// A held mark follows the mouse along the route; let go, the note is moved (one step); the right
/// button gives it back.
pub(super) fn follow(ui: &Ui, screen: &Screen, editor: &mut Editor) {
    let Some(mut drag) = editor.pace.window.drag else {
        return;
    };
    if ui.is_mouse_clicked(MouseButton::Right) {
        editor.pace.window.drag = None;
        editor.message = "pace notes: the move given back".to_owned();
        return;
    }
    let mouse = ui.mouse_pos();
    if ui.is_mouse_down(MouseButton::Left) {
        let far = (mouse[0] - drag.from[0])
            .abs()
            .max((mouse[1] - drag.from[1]).abs());
        drag.moved |= far > 3.0;
        if drag.moved
            && let Some(m) = editor
                .pace
                .window
                .view
                .as_ref()
                .and_then(|v| v.route(drag.direction).metres_under(screen, mouse, None))
        {
            drag.metres = rounded(m);
        }
        editor.pace.window.drag = Some(drag);
        return;
    }
    editor.pace.window.drag = None;
    editor.pace.window.selected = Some(drag.id);
    if !drag.moved {
        return;
    }
    let Some((n, note)) = note_by_id(editor, drag.direction, drag.id) else {
        return;
    };
    let mut moved = note.clone();
    if drag.end {
        moved.to = Some(drag.metres);
    } else {
        moved.to = note.to.map(|to| rounded(to + drag.metres - note.at));
        moved.at = drag.metres;
    }
    let what = if drag.end { "end moved" } else { "moved" };
    put(
        editor,
        drag.direction,
        n,
        moved,
        &format!("note {} {what}", n + 1),
    );
}

/// A click in the view while the window is open: a place picked on the route, or a note's mark
/// taken (selected, and held to be dragged). True: the click was the window's.
pub(super) fn click(ui: &Ui, screen: &Screen, editor: &mut Editor) -> bool {
    let w = &editor.pace.window;
    if !w.open || why_not(editor).is_some() {
        return false;
    }
    let (direction, selected) = (w.direction, w.selected);
    if let Some(pick) = w.picking {
        if ui.is_mouse_clicked(MouseButton::Right) {
            editor.pace.window.picking = None;
            editor.message = "pace notes: picking given up".to_owned();
            return true;
        }
        if !ui.is_mouse_clicked(MouseButton::Left) {
            return false;
        }
        let at = w.view.as_ref().and_then(|v| {
            v.route(direction)
                .metres_under(screen, ui.mouse_pos(), Some(PICK_RADIUS))
        });
        let Some(at) = at.map(rounded) else {
            editor.message = "pace notes: no part of the route near the click".to_owned();
            return true;
        };
        editor.pace.window.picking = None;
        match pick {
            Pick::New => {
                editor.pace.window.new_at = at;
                editor.message = format!("pace notes: the new note's place is {at:.1} m");
            }
            Pick::Start | Pick::End => {
                let Some((n, note)) = selected.and_then(|id| note_by_id(editor, direction, id))
                else {
                    return true;
                };
                let mut moved = note.clone();
                if pick == Pick::End {
                    moved.to = Some(at);
                } else {
                    moved.to = note.to.map(|to| rounded(to + at - note.at));
                    moved.at = at;
                }
                put(
                    editor,
                    direction,
                    n,
                    moved,
                    &format!("note {} moved", n + 1),
                );
            }
        }
        return true;
    }
    if !w.marks || !ui.is_mouse_clicked(MouseButton::Left) {
        return false;
    }
    let mouse = ui.mouse_pos();
    let Some((id, end, metres)) = mark_under(screen, editor, mouse) else {
        return false;
    };
    editor.pace.window.selected = Some(id);
    editor.pace.window.drag = Some(Drag {
        direction,
        id,
        end,
        metres,
        moved: false,
        from: mouse,
    });
    true
}

/// The mark of a note under the mouse: the note, whether it is its end's, and its metres.
fn mark_under(screen: &Screen, editor: &Editor, mouse: [f32; 2]) -> Option<(u32, bool, f64)> {
    let w = &editor.pace.window;
    let route = w.view.as_ref()?.route(w.direction);
    let said = route.said.as_ref().and_then(|s| s.as_ref().ok());
    let mut best: Option<(f32, (u32, bool, f64))> = None;
    for (n, held) in editor.pace.doc.notes(w.direction)?.iter().enumerate() {
        let end = end_metres(route, said.and_then(|s| s.get(n)), &held.note);
        for (is_end, m) in [(false, Some(held.note.at)), (true, end)] {
            let Some(at) = m
                .and_then(|m| route.place_at(m))
                .and_then(|p| screen.on_window(lift(units(p), MARK_HEIGHT)))
            else {
                continue;
            };
            let d = ((at[0] - mouse[0]).powi(2) + (at[1] - mouse[1]).powi(2)).sqrt();
            if d <= PICK_RADIUS && best.is_none_or(|(e, _)| d < e) {
                best = Some((d, (held.id, is_end, m.unwrap_or_default())));
            }
        }
    }
    best.map(|(_, found)| found)
}

/// Where a note ends along the route: its `to`, else where the game ends it (just after its
/// words).
fn end_metres(route: &RouteView, said: Option<&Said>, note: &Note) -> Option<f64> {
    note.to
        .or_else(|| said.and_then(|s| route.metres.get(s.end).copied()))
}

/// The notes' marks in the view: each note of the window's direction has a pole at its start with
/// its number (and its words when near), a smaller mark at its end; the selected note's stretch is
/// drawn along the route, with the place its call is heard at; a wrong note is red.
pub(super) fn overlay(ui: &Ui, screen: &Screen, editor: &Editor) {
    let w = &editor.pace.window;
    if !w.open || !w.marks || why_not(editor).is_some() {
        return;
    }
    let Some(view) = w.view.as_ref() else {
        return;
    };
    let route = view.route(w.direction);
    if w.review {
        suggestion_marks(ui, screen, editor, route);
    }
    let Some(notes) = editor.pace.doc.notes(w.direction) else {
        return;
    };
    let said = route.said.as_ref().and_then(|s| s.as_ref().ok());
    let list = ui.get_background_draw_list();
    let eye = editor.camera.place;
    let mut labelled: Vec<[f32; 2]> = Vec::new();
    for (n, held) in notes.iter().enumerate() {
        let note = match w.drag {
            Some(d) if d.id == held.id => {
                let mut moved = held.note.clone();
                if d.end {
                    moved.to = Some(d.metres);
                } else {
                    moved.to = moved.to.map(|to| to + d.metres - moved.at);
                    moved.at = d.metres;
                }
                moved
            }
            _ => held.note.clone(),
        };
        let row = said.and_then(|s| s.get(n));
        let chosen = w.selected == Some(held.id);
        let colour = if wrong_note(editor, w.direction, n).is_some() {
            WRONG
        } else if chosen {
            CHOSEN
        } else {
            NOTE
        };
        let end = end_metres(route, row, &note);
        if chosen {
            stretch(
                &list,
                screen,
                route,
                note.at,
                end.unwrap_or(note.at),
                colour,
            );
            if let Some(heard) = row
                .and_then(|r| route.metres.get(r.heard_at).copied())
                .and_then(|m| route.place_at(m))
                .and_then(|p| screen.on_window(lift(units(p), MARK_HEIGHT)))
            {
                let r = END_RADIUS + 1.0;
                list.add_rect(
                    [heard[0] - r, heard[1] - r],
                    [heard[0] + r, heard[1] + r],
                    HEARD,
                )
                .thickness(2.0)
                .build();
                list.add_text([heard[0] + r + 3.0, heard[1] - r], HEARD, "heard here");
            }
        }
        let Some(start) = route.place_at(note.at) else {
            continue;
        };
        let far = (0..3)
            .map(|k| (start[k] - eye[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        if far > MARK_REACH && !chosen {
            continue;
        }
        if let Some((foot, top)) = screen
            .on_window(units(start))
            .zip(screen.on_window(lift(units(start), MARK_HEIGHT)))
        {
            list.add_line(foot, top, colour).thickness(2.0).build();
            list.add_circle(top, START_RADIUS, colour)
                .filled(chosen)
                .thickness(2.0)
                .build();
            let label = if far < LABEL_REACH || chosen {
                let words = row.map_or_else(|| file_words(&note), Said::words);
                format!("{} {words}", n + 1)
            } else {
                format!("{}", n + 1)
            };
            let at = [top[0] + START_RADIUS + 3.0, top[1] - START_RADIUS - 2.0];
            // A label over another's is left out (far notes crowd the horizon), unless selected.
            let line = ui.text_line_height();
            let crowded = labelled.iter().any(|p: &[f32; 2]| {
                (p[1] - at[1]).abs() < line && (p[0] - at[0]).abs() < line * 2.0
            });
            if chosen || !crowded {
                list.add_text(at, colour, label);
                labelled.push(at);
            }
        }
        if let Some(at) = end
            .and_then(|m| route.place_at(m))
            .and_then(|p| screen.on_window(lift(units(p), MARK_HEIGHT)))
        {
            list.add_circle(at, END_RADIUS, colour)
                .thickness(2.0)
                .build();
        }
    }
}

/// The marks of the direction's suggestions (while their list is open): a post with a ring at each
/// one's start (filled when it is ticked), its stretch thin, its number and words near.
fn suggestion_marks(ui: &Ui, screen: &Screen, editor: &Editor, route: &RouteView) {
    let w = &editor.pace.window;
    let list = ui.get_background_draw_list();
    let eye = editor.camera.place;
    for (n, k) in offered(editor, w.direction).into_iter().enumerate() {
        let suggested = &editor.pace.suggested[k].1;
        let note = &suggested.note;
        let ticked = w.ticked.get(k).copied().unwrap_or(true);
        let Some(start) = route.place_at(note.at) else {
            continue;
        };
        let far = (0..3)
            .map(|c| (start[c] - eye[c]).powi(2))
            .sum::<f64>()
            .sqrt();
        if far > MARK_REACH {
            continue;
        }
        if let Some(to) = note.to {
            let faint = [SUGGESTED[0], SUGGESTED[1], SUGGESTED[2], 0.5];
            let inside: Vec<[f64; 3]> = std::iter::once(note.at)
                .chain(
                    route
                        .metres
                        .iter()
                        .copied()
                        .filter(|&m| m > note.at && m < to),
                )
                .chain(std::iter::once(to))
                .filter_map(|m| route.place_at(m))
                .collect();
            for pair in inside.windows(2) {
                if let Some((a, b)) =
                    screen.segment(lift(units(pair[0]), 0.5), lift(units(pair[1]), 0.5))
                {
                    list.add_line(a, b, faint).thickness(2.0).build();
                }
            }
        }
        if let Some((foot, top)) = screen
            .on_window(units(start))
            .zip(screen.on_window(lift(units(start), MARK_HEIGHT * 1.6)))
        {
            list.add_line(foot, top, SUGGESTED).thickness(2.0).build();
            list.add_circle(top, END_RADIUS + 1.0, SUGGESTED)
                .filled(ticked)
                .thickness(2.0)
                .build();
            let label = if far < LABEL_REACH {
                format!("S{} {}", n + 1, suggested.says)
            } else {
                format!("S{}", n + 1)
            };
            list.add_text(
                [top[0] + END_RADIUS + 4.0, top[1] - END_RADIUS - 2.0],
                SUGGESTED,
                label,
            );
        }
    }
}

/// A note's stretch of the route, from `from` to `to` metres, drawn thick.
fn stretch(
    list: &crate::platform::ffi::imgui::ui::DrawListMut<'_>,
    screen: &Screen,
    route: &RouteView,
    from: f64,
    to: f64,
    colour: [f32; 4],
) {
    let inside: Vec<[f64; 3]> = std::iter::once(from)
        .chain(route.metres.iter().copied().filter(|&m| m > from && m < to))
        .chain(std::iter::once(to))
        .filter_map(|m| route.place_at(m))
        .collect();
    for pair in inside.windows(2) {
        if let Some((a, b)) = screen.segment(lift(units(pair[0]), 0.3), lift(units(pair[1]), 0.3)) {
            list.add_line(a, b, [colour[0], colour[1], colour[2], 0.6])
                .thickness(STRETCH)
                .build();
        }
    }
}

#[cfg(feature = "remote")]
/// The notes as the window shows them, for the test driver: each note's words as said, its sign,
/// grade and where it is heard, and the window pixels of its marks.
pub(super) fn describe(
    editor: &mut Editor,
    direction: Direction,
    screen: Option<&Screen>,
) -> String {
    refresh(editor);
    let Some(view) = editor.pace.window.view.as_ref() else {
        return "no view".to_owned();
    };
    let route = view.route(direction);
    let notes = editor.pace.doc.notes(direction).unwrap_or_default();
    let said = match &route.said {
        None => return format!("{}: not listed", direction.key()),
        Some(Err(why)) => return format!("{}: refused: {why}", direction.key()),
        Some(Ok(said)) => said,
    };
    let pixels = |m: f64| {
        route
            .place_at(m)
            .and_then(|p| screen?.on_window(lift(units(p), MARK_HEIGHT)))
            .map_or_else(|| "off".to_owned(), |p| format!("{:.0},{:.0}", p[0], p[1]))
    };
    let lines: Vec<String> = said
        .iter()
        .zip(notes)
        .enumerate()
        .map(|(n, (s, held))| {
            format!(
                "{}: \"{}\"{}{} heard {:.1} m; start {} end {}",
                n + 1,
                s.words(),
                s.sign.map_or(String::new(), |g| format!(
                    " sign {}",
                    pace_said::sign_name(g)
                )),
                s.auto.map_or(String::new(), |a| format!(
                    " auto {} ({:.1} deg over {:.1} m)",
                    pace_said::code_words(a.code),
                    a.degrees,
                    a.metres
                )),
                route.metres.get(s.heard_at).copied().unwrap_or_default(),
                pixels(held.note.at),
                pixels(end_metres(route, Some(s), &held.note).unwrap_or(held.note.at)),
            )
        })
        .collect();
    format!(
        "{} ({:.1} m): {}",
        direction.key(),
        route.length(),
        lines.join(" ; ")
    )
}

#[cfg(feature = "remote")]
/// The test driver's window commands (`None`: the words are not one of them): `window
/// on|off|folded`, `select DIR N`, `show DIR N`, `play DIR N`,
/// `said DIR`, `here` (a note added at the camera).
pub(super) fn remote(
    editor: &mut Editor,
    screen: Option<&Screen>,
    words: &[&str],
) -> Option<Result<String, String>> {
    let direction = || match words.get(1).copied() {
        Some("forward") => Ok(Direction::Forward),
        Some("backward") => Ok(Direction::Backward),
        _ => Err("forward or backward expected".to_owned()),
    };
    let note = |editor: &Editor, d: Direction| -> Result<(u32, f64), String> {
        let n = words
            .get(2)
            .and_then(|w| w.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
            .ok_or("a note's number (from 1) expected")?;
        editor
            .pace
            .doc
            .notes(d)
            .and_then(|l| l.get(n))
            .map(|held| (held.id, held.note.at))
            .ok_or_else(|| format!("{} has no note {}", d.key(), n + 1))
    };
    const COMMANDS: [&str; 7] = ["window", "select", "show", "play", "said", "here", "review"];
    if !words.first().is_some_and(|w| COMMANDS.contains(w)) {
        return None;
    }
    Some((|| -> Result<String, String> {
        Ok(match words.first().copied() {
            Some("window") => {
                editor.pace.window.open = words.get(1) != Some(&"off");
                editor.pace.window.fold = match words.get(1).copied() {
                    Some("folded") => Some(true),
                    Some("on") => Some(false),
                    _ => None,
                };
                format!(
                    "window {}",
                    if editor.pace.window.open {
                        "open"
                    } else {
                        "closed"
                    }
                )
            }
            Some("select") => {
                let d = direction()?;
                let (id, _) = note(editor, d)?;
                editor.pace.window.direction = d;
                editor.pace.window.selected = Some(id);
                "selected".to_owned()
            }
            Some("show") => {
                let d = direction()?;
                let (id, at) = note(editor, d)?;
                editor.pace.window.direction = d;
                editor.pace.window.selected = Some(id);
                show(editor, d, at);
                format!("camera behind the note at {at:.1} m")
            }
            Some("play") => {
                let d = direction()?;
                let (id, _) = note(editor, d)?;
                editor.pace.window.direction = d;
                editor.pace.window.selected = Some(id);
                play_selected(editor);
                editor.message.clone()
            }
            Some("said") => describe(editor, direction()?, screen),
            Some("here") => {
                add_here(editor);
                editor.message.clone()
            }
            Some("review") => {
                // `review on|off`, or `review tick N,N..` (the direction shown's suggestions,
                // from 1; the others unticked).
                match words.get(1).copied() {
                    Some("tick") => {
                        let picked: Vec<usize> = words
                            .get(2)
                            .unwrap_or(&"")
                            .split(',')
                            .filter_map(|w| w.trim().parse::<usize>().ok()?.checked_sub(1))
                            .collect();
                        let shown = offered(editor, editor.pace.window.direction);
                        let w = &mut editor.pace.window;
                        w.ticked.resize(editor.pace.suggested.len(), true);
                        for (n, &k) in shown.iter().enumerate() {
                            w.ticked[k] = picked.contains(&n);
                        }
                        format!("{} of {} ticked", picked.len(), shown.len())
                    }
                    other => {
                        let on = other != Some("off");
                        editor.pace.window.review_wanted = Some(on);
                        format!("review list {}", if on { "open" } else { "closed" })
                    }
                }
            }
            Some(other) => return Err(format!("{other}: not a command of the window")),
            None => return Err("a command expected".to_owned()),
        })
    })())
}
