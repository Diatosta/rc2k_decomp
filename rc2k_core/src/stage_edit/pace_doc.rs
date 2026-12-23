//! The pace notes of a mod's stage in the editor: its `pacenotes.toml` (`race::pace_file`) as a
//! document with undo and redo, written back over the file it was read from so that the file's
//! comments stay (`race::pace_text`).
//!
//! Each note may be anchored to the main road (`anchor = { point, from }`: a point of the road as
//! it was last built, and millimetres along the road from it), which keeps it on the same piece of
//! road when the road is built again (`follow_road`, at the road line's Apply):
//!
//! - its anchor point is found in the road as it is now (`map_points`): a point put in or taken
//!   away before it renumbers it, a point moved carries the note with it;
//! - its `at` becomes the metres along the new route of the place the anchor gives, and its `to`
//!   keeps its length;
//! - a note whose anchor point is gone keeps its metres and is *lost* (shown red, no anchor) until
//!   it is placed again: it is never moved or dropped silently;
//! - when the road was turned round (the race reversed), the notes of each direction become the
//!   other direction's, at the same places, anchored again to the nearest point;
//! - a note with no anchor (a file written by hand) is anchored to the nearest point where it is.
//!
//! Every change is one step of undo (`steps` tells the editor's timeline how many there are).

use super::image::{CourseImage, UNIT, dword};
use super::lines::{Line, LinePoint, Spec};
use super::road_line::{self, Road};
use crate::race::pace_file::CourseRoute;
use crate::race::pace_file::{
    Anchor, Direction, FILE, Note, PaceFile, PlaceError, Route, alone_problems, note_problem,
    notes_problem, place,
};
use crate::race::pace_text::{Origin, Written, write_over};
use std::collections::{BTreeMap, HashSet};

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// How near along the road (metres) a note's place may be to a point to be anchored on it exactly.
const SNAP: f64 = super::road_attach::SNAP;
/// The most steps of undo kept.
const MOST_STEPS: usize = 512;

/// A note as the editor holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct DocNote {
    /// The note's own number in the document, kept through every change (the file's comments
    /// follow it).
    pub id: u32,
    pub note: Note,
    /// Its anchor point was taken away from the road: it keeps its metres, with no anchor, until it
    /// is placed again.
    pub lost: bool,
}

/// Each direction's notes (`None`: the file does not list it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lists {
    pub forward: Option<Vec<DocNote>>,
    pub backward: Option<Vec<DocNote>>,
}

impl Lists {
    pub fn get(&self, direction: Direction) -> Option<&[DocNote]> {
        match direction {
            Direction::Forward => self.forward.as_deref(),
            Direction::Backward => self.backward.as_deref(),
        }
    }

    fn get_mut(&mut self, direction: Direction) -> &mut Option<Vec<DocNote>> {
        match direction {
            Direction::Forward => &mut self.forward,
            Direction::Backward => &mut self.backward,
        }
    }

    fn file(&self) -> PaceFile {
        let notes = |d: Direction| {
            self.get(d)
                .map(|list| list.iter().map(|n| n.note.clone()).collect())
        };
        PaceFile {
            forward: notes(Direction::Forward),
            backward: notes(Direction::Backward),
        }
    }

    fn notes_mut(&mut self) -> impl Iterator<Item = (Direction, &mut DocNote)> {
        let (f, b) = (&mut self.forward, &mut self.backward);
        f.iter_mut()
            .flatten()
            .map(|n| (Direction::Forward, n))
            .chain(b.iter_mut().flatten().map(|n| (Direction::Backward, n)))
    }
}

/// A stage's pace notes being edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaceDoc {
    lists: Lists,
    next_id: u32,
    /// The file's text as it was read or last saved (`None`: the stage has no file).
    held: Option<String>,
    /// Where each note of `held` is in it, by the note's id.
    blocks: BTreeMap<u32, Origin>,
    /// The notes as they were read or last saved.
    saved: Lists,
    undo: Vec<Lists>,
    redo: Vec<Lists>,
}

/// What `follow_road` did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Followed {
    /// Notes whose `at` changed.
    pub moved: usize,
    /// Notes lost now (their anchor point is gone).
    pub lost: usize,
    /// The road was turned round: the directions' notes were swapped.
    pub swapped: bool,
    /// Notes whose end was brought back to the next note's start: each keeps its length as it
    /// follows, and the route's metres between two places change a little when the road is made
    /// again, so a note could run a few millimetres into the next.
    pub shortened: usize,
}

/// The notes of one direction's list (in order) that run into the next one ended at the next one's
/// start, but for those in `kept` (overlaps that were there before): how many were.
fn end_at_next(list: &mut [DocNote], kept: &HashSet<u32>) -> usize {
    let mut shortened = 0;
    for k in 1..list.len() {
        let next = list[k].note.at;
        let held = &mut list[k - 1];
        if let Some(to) = held.note.to
            && next < to
            && !kept.contains(&held.id)
        {
            held.note.to = Some(next.max(held.note.at));
            shortened += 1;
        }
    }
    shortened
}

impl PaceDoc {
    /// A stage with no pace notes file.
    pub fn new() -> Self {
        Self::default()
    }

    /// The notes of the stage `stage`'s file `text`; refused (the reason) as the game refuses it.
    pub fn read(stage: &str, text: &str) -> Result<Self, String> {
        let file = PaceFile::parse(stage, text)?;
        let mut doc = PaceDoc::new();
        for direction in Direction::ALL {
            if let Some(notes) = file.notes(direction) {
                let list = notes.iter().map(|n| doc.made(n.clone())).collect();
                *doc.lists.get_mut(direction) = Some(list);
            }
        }
        doc.mark_saved(text.to_owned());
        Ok(doc)
    }

    /// A note given the next id.
    fn made(&mut self, note: Note) -> DocNote {
        self.next_id += 1;
        DocNote {
            id: self.next_id,
            note,
            lost: false,
        }
    }

    /// The notes of a direction, when the file lists it.
    pub fn notes(&self, direction: Direction) -> Option<&[DocNote]> {
        self.lists.get(direction)
    }

    /// The pace file the notes make.
    pub fn file(&self) -> PaceFile {
        self.lists.file()
    }

    /// Whether there is a file to save: one was read, or a direction is listed now.
    pub fn has_file(&self) -> bool {
        self.held.is_some() || self.lists.forward.is_some() || self.lists.backward.is_some()
    }

    /// Whether the stage had the file when read or last saved.
    pub fn had_file(&self) -> bool {
        self.held.is_some()
    }

    /// Whether the notes differ from those read or last saved.
    pub fn is_changed(&self) -> bool {
        self.lists != self.saved
    }

    /// How many steps can be undone.
    pub fn steps(&self) -> usize {
        self.undo.len()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The last step taken back. False: there was none.
    pub fn undo(&mut self) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.lists, before));
        true
    }

    /// The step taken back last done again. False: there was none.
    pub fn redo(&mut self) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.lists, after));
        true
    }

    /// `change` made to the notes as one step (none when it changes nothing); refused (the reason,
    /// nothing changed) when it refuses.
    fn change(
        &mut self,
        change: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = self.lists.clone();
        if let Err(why) = change(self) {
            self.lists = before;
            return Err(why);
        }
        if self.lists != before {
            self.undo.push(before);
            if self.undo.len() > MOST_STEPS {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        Ok(())
    }

    /// The note `n` of `direction`, for the refusals.
    fn note_at(&mut self, direction: Direction, n: usize) -> Result<&mut DocNote, String> {
        self.lists
            .get_mut(direction)
            .as_mut()
            .and_then(|list| list.get_mut(n))
            .ok_or_else(|| format!("{} has no note {}", direction.key(), n + 1))
    }

    /// Note `n` of `direction` made `note` (one step). A note given an anchor is no longer lost.
    pub fn set_note(&mut self, direction: Direction, n: usize, note: Note) -> Result<(), String> {
        if let Some(why) = note_problem(&note) {
            return Err(format!("{} note {}: {why}", direction.key(), n + 1));
        }
        self.change(|doc| {
            let held = doc.note_at(direction, n)?;
            held.lost &= note.anchor.is_none();
            held.note = note;
            Ok(())
        })
    }

    /// Note `n` of `direction` made `note` and put among the others by its `at` (one step): a note
    /// moved past another keeps the list in order. Its number in the list now.
    pub fn put_note(
        &mut self,
        direction: Direction,
        n: usize,
        note: Note,
    ) -> Result<usize, String> {
        if let Some(why) = note_problem(&note) {
            return Err(format!("{} note {}: {why}", direction.key(), n + 1));
        }
        let mut at = n;
        self.change(|doc| {
            let mut held = doc.note_at(direction, n)?.clone();
            held.lost &= note.anchor.is_none();
            held.note = note;
            let list = doc.lists.get_mut(direction).get_or_insert_with(Vec::new);
            list.remove(n);
            at = list.partition_point(|other| other.note.at <= held.note.at);
            list.insert(at, held);
            Ok(())
        })?;
        Ok(at)
    }

    /// A new note in `direction` (listed now if it was not), put among the others by its `at`
    /// (one step); its number in the list.
    pub fn add(&mut self, direction: Direction, note: Note) -> Result<usize, String> {
        if let Some(why) = note_problem(&note) {
            return Err(format!("{} new note: {why}", direction.key()));
        }
        let mut at = 0;
        self.change(|doc| {
            let made = doc.made(note);
            let list = doc.lists.get_mut(direction).get_or_insert_with(Vec::new);
            at = list.partition_point(|n| n.note.at <= made.note.at);
            list.insert(at, made);
            Ok(())
        })?;
        Ok(at)
    }

    /// Note `n` of `direction` taken away (one step).
    pub fn remove(&mut self, direction: Direction, n: usize) -> Result<(), String> {
        self.change(|doc| {
            doc.note_at(direction, n)?;
            if let Some(list) = doc.lists.get_mut(direction) {
                list.remove(n);
            }
            Ok(())
        })
    }

    /// How many notes, of both directions, are before the start line (metres below 0): what a
    /// start line moved along the road leaves behind it, which no route can take.
    pub fn before_start(&self) -> usize {
        Direction::ALL
            .into_iter()
            .filter_map(|direction| self.lists.get(direction))
            .flatten()
            .filter(|n| n.note.at < 0.0)
            .count()
    }

    /// Every note before the start line deleted, in both directions (one step); how many.
    pub fn remove_before_start(&mut self) -> Result<usize, String> {
        let count = self.before_start();
        self.change(|doc| {
            for direction in Direction::ALL {
                if let Some(list) = doc.lists.get_mut(direction) {
                    list.retain(|n| n.note.at >= 0.0);
                }
            }
            Ok(())
        })?;
        Ok(count)
    }

    /// `direction` listed (its notes replace the course's own; none: it is silent) or not (the
    /// course's own calls, its notes gone), one step.
    pub fn set_listed(&mut self, direction: Direction, listed: bool) -> Result<(), String> {
        self.change(|doc| {
            let list = doc.lists.get_mut(direction);
            match (listed, list.is_some()) {
                (true, false) => *list = Some(Vec::new()),
                (false, true) => *list = None,
                _ => {}
            }
            Ok(())
        })
    }

    /// The directions' notes swapped (one step): the race reversed by hand.
    pub fn swap_directions(&mut self) -> Result<(), String> {
        self.change(|doc| {
            let lists = &mut doc.lists;
            std::mem::swap(&mut lists.forward, &mut lists.backward);
            Ok(())
        })
    }

    /// Every note replaced by those of `file` (one step): the calls imported from the course.
    pub fn replace(&mut self, file: &PaceFile) -> Result<(), String> {
        for direction in Direction::ALL {
            if let Some(problem) = file.notes(direction).and_then(notes_problem) {
                return Err(format!("{} {problem}", direction.key()));
            }
        }
        self.change(|doc| {
            for direction in Direction::ALL {
                let list = file
                    .notes(direction)
                    .map(|notes| notes.iter().map(|n| doc.made(n.clone())).collect());
                *doc.lists.get_mut(direction) = list;
            }
            Ok(())
        })
    }

    /// `notes` taken into `direction` (one step; listed now if it was not): put among its notes by
    /// their `at`, or in place of them all when `replace`. Refused (nothing changed) when the list
    /// they make is not one the file can hold (`pace_file::notes_problem`).
    pub fn take(
        &mut self,
        direction: Direction,
        notes: &[Note],
        replace: bool,
    ) -> Result<(), String> {
        if let Some((n, why)) = notes
            .iter()
            .enumerate()
            .find_map(|(n, note)| Some((n, note_problem(note)?)))
        {
            return Err(format!("{} new note {}: {why}", direction.key(), n + 1));
        }
        self.change(|doc| {
            let made: Vec<DocNote> = notes.iter().map(|n| doc.made(n.clone())).collect();
            let list = doc.lists.get_mut(direction).get_or_insert_with(Vec::new);
            if replace {
                list.clear();
            }
            for note in made {
                let at = list.partition_point(|n| n.note.at <= note.note.at);
                list.insert(at, note);
            }
            let file: Vec<Note> = list.iter().map(|n| n.note.clone()).collect();
            match notes_problem(&file) {
                Some(problem) => Err(format!("{} {problem}", direction.key())),
                None => Ok(()),
            }
        })
    }

    /// The first thing wrong with a direction's notes as a file (`pace_file::notes_problem`), the
    /// note's number with it.
    pub fn problem(&self, direction: Direction) -> Option<PlaceError> {
        notes_problem(self.lists.file().notes(direction)?)
    }

    /// Each listed direction's first note that the course `image` cannot take, as the game's load
    /// would refuse it (the file alone, then the placing on its route).
    pub fn misfits(&self, image: &CourseImage) -> Vec<(Direction, PlaceError)> {
        let file = self.file();
        Direction::ALL
            .into_iter()
            .filter_map(|direction| {
                let notes = file.notes(direction)?;
                let problem = notes_problem(notes)
                    .or_else(|| place(notes, &Route::of_course(image, direction)).err())?;
                Some((direction, problem))
            })
            .collect()
    }

    /// Each note the course `image`'s route cannot take on its own (before the first place a note
    /// can start, past the route's end, or wrong in itself): its direction, its number and why.
    /// What an Apply that moved the start or the finish leaves to be put right by hand.
    pub fn outside(&self, image: &CourseImage) -> Vec<(Direction, usize, String)> {
        let file = self.file();
        Direction::ALL
            .into_iter()
            .flat_map(|direction| {
                let problems = file.notes(direction).map_or_else(Vec::new, |notes| {
                    alone_problems(notes, &Route::of_course(image, direction))
                });
                problems
                    .into_iter()
                    .enumerate()
                    .filter_map(move |(n, why)| why.map(|why| (direction, n, why)))
            })
            .collect()
    }

    /// `misfits` in a line, naming the file; `Ok` when there is none.
    pub fn fits(&self, stage: &str, image: &CourseImage) -> Result<(), String> {
        let told: Vec<String> = self
            .misfits(image)
            .into_iter()
            .map(|(d, why)| format!("{} {why}", d.key()))
            .collect();
        if told.is_empty() {
            Ok(())
        } else {
            Err(format!("stages/{stage}/{FILE}: {}", told.join("; ")))
        }
    }

    /// The file's text to save, written over the text it was read from (its comments kept, unless
    /// `Written::kept` says otherwise).
    pub fn text(&self) -> Written {
        let file = self.file();
        match &self.held {
            Some(old) => write_over(old, &file, |direction, n| {
                let id = self.lists.get(direction)?.get(n)?.id;
                self.blocks.get(&id).copied()
            }),
            None => Written {
                text: file.to_text(),
                kept: true,
            },
        }
    }

    /// The notes were saved as `text` (`text` gives it): it is what the next save is written over.
    pub fn mark_saved(&mut self, text: String) {
        self.blocks = Direction::ALL
            .into_iter()
            .flat_map(|d| {
                self.lists
                    .get(d)
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .map(move |(n, note)| (note.id, (d, n)))
            })
            .collect();
        self.held = Some(text);
        self.saved = self.lists.clone();
    }

    /// Whether the notes are those of `other` (a copy taken earlier): no change was made since, or
    /// every one was taken back.
    pub fn same_notes(&self, other: &Self) -> bool {
        self.lists == other.lists
    }

    /// What is saved is what `written` holds as saved (a copy of these notes taken when a save
    /// began, marked saved or removed when it was written): the changes made since stay unsaved,
    /// and the next save is written over the file that save left.
    pub fn saved_as_in(&mut self, written: &Self) {
        self.held = written.held.clone();
        self.blocks = written.blocks.clone();
        self.saved = written.saved.clone();
    }

    /// The file was taken away (the notes list no direction).
    pub fn mark_removed(&mut self) {
        self.blocks.clear();
        self.held = None;
        self.saved = self.lists.clone();
    }

    /// The notes with no anchor (and not lost) anchored to the nearest point of the main road
    /// `road`, at the places of the course `image` where they are (no step: what the stage opens
    /// with). How many were anchored; refused (the reason) when the road cannot be worked out.
    pub fn anchor_loose(&mut self, road: &MainRoad, image: &CourseImage) -> Result<usize, String> {
        let paths = Paths::of(image);
        let mut wanted = Vec::new();
        for (direction, n) in self.lists.notes_mut() {
            if n.note.anchor.is_none()
                && !n.lost
                && let Some(place) = paths.get(direction).place_at(n.note.at)
            {
                wanted.push((n.id, place));
            }
        }
        if wanted.is_empty() {
            return Ok(0);
        }
        let places: Vec<[f64; 2]> = wanted.iter().map(|w| w.1).collect();
        let anchors = road.anchors(&places)?;
        let unsaved = self.is_changed();
        for (direction_note, anchor) in wanted.iter().zip(anchors) {
            if let Some((_, n)) = self
                .lists
                .notes_mut()
                .find(|(_, n)| n.id == direction_note.0)
            {
                n.note.anchor = Some(anchor);
            }
        }
        // Anchoring is no change of the player's: the notes are as saved if they were.
        if !unsaved {
            self.saved = self.lists.clone();
        }
        Ok(wanted.len())
    }

    /// The notes kept on their road after the stage was made again from its lines (one step): the
    /// main road was `before` when the course `old` was made, and is `after` for the course `new`
    /// (see the module's words).
    pub fn follow_road(
        &mut self,
        before: Option<&MainRoad>,
        after: &MainRoad,
        old: &CourseImage,
        new: &CourseImage,
    ) -> Result<Followed, String> {
        // The same road made again: the notes stay as they are (worked out again, a place could
        // fall a millimetre into the next checkpoint).
        if before.is_some_and(|b| b.line.points == after.line.points && b.road == after.road) {
            return Ok(Followed::default());
        }
        let map = before.map(|b| map_points(&b.line.points, &after.line.points));
        let swapped = map.as_ref().is_some_and(|m| m.reversed);
        let (old_paths, new_paths) = (Paths::of(old), Paths::of(new));
        // Each note's place on the ground before, and the anchor it keeps when it follows its point.
        struct Plan {
            id: u32,
            direction: Direction,
            place: Option<[f64; 2]>,
            kept: Option<Anchor>,
            lost: bool,
        }
        let mut plans = Vec::new();
        let mut anchored = Vec::new();
        for (direction, n) in self.lists.notes_mut() {
            if n.lost {
                continue;
            }
            let mut plan = Plan {
                id: n.id,
                direction: if swapped {
                    direction.other()
                } else {
                    direction
                },
                place: None,
                kept: None,
                lost: false,
            };
            match (n.note.anchor, before, &map) {
                (Some(a), Some(_), Some(map)) => {
                    match map.to.get(a.point as usize).copied().flatten() {
                        None => plan.lost = true,
                        Some(point) if !map.reversed => {
                            plan.kept = Some(Anchor {
                                point: point as u32,
                                from: a.from,
                            });
                        }
                        Some(_) => anchored.push((plans.len(), a)),
                    }
                }
                _ => plan.place = old_paths.get(direction).place_at(n.note.at),
            }
            plans.push(plan);
        }
        if let Some(before) = before {
            let wanted: Vec<(usize, f64)> = anchored
                .iter()
                .map(|(_, a)| (a.point as usize, f64::from(a.from) / MM))
                .collect();
            for ((k, _), found) in anchored.iter().zip(before.places(&wanted)?) {
                plans[*k].place = found.map(|p| p.place);
            }
        }
        // The anchors kept, where they are on the new road; the others anchored again where the
        // notes were.
        let kept: Vec<(usize, f64)> = plans
            .iter()
            .filter_map(|p| p.kept)
            .map(|a| (a.point as usize, f64::from(a.from) / MM))
            .collect();
        let mut kept_places = after.places(&kept)?.into_iter();
        let loose: Vec<[f64; 2]> = plans
            .iter()
            .filter(|p| p.kept.is_none() && !p.lost)
            .filter_map(|p| p.place)
            .collect();
        let mut loose_anchors = after.anchors(&loose)?.into_iter();
        let mut resolved: BTreeMap<u32, Outcome> = BTreeMap::new();
        for plan in &plans {
            let outcome = if plan.lost {
                None
            } else if let Some(a) = plan.kept {
                // A way past the road's ends has no place on it: the note is lost.
                kept_places
                    .next()
                    .flatten()
                    .filter(|p| p.way >= -1.0e-6 && p.way <= p.length + 1.0e-6)
                    .map(|p| (a, p.place))
            } else if let Some(place) = plan.place {
                loose_anchors.next().map(|a| (a, place))
            } else {
                // Nowhere on the old route (no start line): left as it is.
                resolved.insert(plan.id, (plan.direction, None, false));
                continue;
            };
            let lost = outcome.is_none();
            resolved.insert(plan.id, (plan.direction, outcome, lost));
        }
        // The notes that ran into the next one before (the player's own, told by `problem`): only
        // an overlap the following made is mended.
        let overlapping: HashSet<u32> = Direction::ALL
            .into_iter()
            .filter_map(|d| self.lists.get(d))
            .flat_map(|list| {
                list.windows(2)
                    .filter(|w| w[0].note.to.is_some_and(|to| w[1].note.at < to))
                    .map(|w| w[0].id)
            })
            .collect();
        let mut followed = Followed {
            swapped,
            ..Followed::default()
        };
        self.change(|doc| {
            if swapped {
                let lists = &mut doc.lists;
                std::mem::swap(&mut lists.forward, &mut lists.backward);
            }
            for (_, n) in doc.lists.notes_mut() {
                let Some(&(direction, outcome, lost)) = resolved.get(&n.id) else {
                    continue;
                };
                if lost {
                    n.lost = true;
                    n.note.anchor = None;
                    followed.lost += 1;
                    continue;
                }
                let Some((anchor, place)) = outcome else {
                    continue;
                };
                n.note.anchor = Some(anchor);
                if let Some(at) = new_paths.get(direction).metres_of(place) {
                    let at = round_mm(at);
                    if at != n.note.at {
                        followed.moved += 1;
                    }
                    n.note.to = n.note.to.map(|to| round_mm(at + (to - n.note.at)));
                    n.note.at = at;
                }
            }
            for direction in Direction::ALL {
                if let Some(list) = doc.lists.get_mut(direction) {
                    list.sort_by(|a, b| a.note.at.total_cmp(&b.note.at));
                    followed.shortened += end_at_next(list, &overlapping);
                }
            }
            Ok(())
        })?;
        Ok(followed)
    }
}

/// Metres from the start line along the route `direction` of `image` of the places `at` (metres on
/// the ground), each where the route passes nearest to it (none: the route has no start line).
pub fn route_metres(
    image: &CourseImage,
    direction: Direction,
    at: &[[f64; 2]],
) -> Vec<Option<f64>> {
    let path = Path::of(image, direction);
    at.iter().map(|&p| path.metres_of(p)).collect()
}

/// Where a note is after its road was made again: its direction, its anchor and place on the
/// ground (none: left as it is), and whether it is lost.
type Outcome = (Direction, Option<(Anchor, [f64; 2])>, bool);

/// Metres to the nearest millimetre.
fn round_mm(metres: f64) -> f64 {
    (metres * MM).round() / MM
}

/// The stage's main road as a course was made from it: its points and settings.
#[derive(Clone, Debug, PartialEq)]
pub struct MainRoad {
    pub line: Line,
    pub road: Road,
}

impl MainRoad {
    /// The main road among `lines` as it was last built (its `built_from`), if it was.
    pub fn built_of(lines: &[Line]) -> Option<MainRoad> {
        let line = lines
            .iter()
            .find(|l| matches!(l.spec, Spec::Road(r) if r.main))?;
        let made = line.built_from.as_ref()?;
        Some(MainRoad {
            line: Line {
                points: made.points.clone(),
                spec: Spec::Road(made.road),
                ..line.clone()
            },
            road: made.road,
        })
    }

    /// The main road among `lines` as it is now (what an Apply builds), if there is one.
    pub fn now_of(lines: &[Line]) -> Option<MainRoad> {
        lines.iter().find_map(|l| match l.spec {
            Spec::Road(road) if road.main && l.points.len() >= 2 => Some(MainRoad {
                line: l.clone(),
                road,
            }),
            _ => None,
        })
    }

    /// The anchors of places near the road (metres).
    fn anchors(&self, places: &[[f64; 2]]) -> Result<Vec<Anchor>, String> {
        let found =
            road_line::anchors_near(&self.line, self.road, places, SNAP).map_err(|e| e.0)?;
        Ok(found
            .into_iter()
            .map(|a| Anchor {
                point: a.point as u32,
                from: (a.from.max(0.0) * MM).round() as u32,
            })
            .collect())
    }

    /// The places of points and ways from them (metres) on the road.
    fn places(
        &self,
        anchors: &[(usize, f64)],
    ) -> Result<Vec<Option<road_line::PointPlace>>, String> {
        road_line::places_from_points(&self.line, self.road, anchors).map_err(|e| e.0)
    }
}

/// The anchor on the main road `road` of the place `at` metres along `direction`'s route of the
/// course `image` (made from that road): where a note put there is kept. `None` when the route has
/// no start line to measure from.
pub fn anchor_at(
    road: &MainRoad,
    image: &CourseImage,
    direction: Direction,
    at: f64,
) -> Result<Option<Anchor>, String> {
    let Some(place) = Path::of(image, direction).place_at(at) else {
        return Ok(None);
    };
    Ok(road.anchors(&[place])?.into_iter().next())
}

/// How the points of a road line were changed: for each point it had, the point it is now (`None`:
/// taken away), and whether the line was turned round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointMap {
    pub reversed: bool,
    pub to: Vec<Option<usize>>,
}

/// The points `old` found among `new`: those at the same place match, in order (the most of them
/// that can); a run of points between two matched ones with as many points now as before is the
/// same points moved, any other is taken away. The line was turned round when more points match
/// in the other order.
pub fn map_points(old: &[LinePoint], new: &[LinePoint]) -> PointMap {
    let ahead = matched(old, new, false);
    let back = matched(old, new, true);
    let count = |m: &[Option<usize>]| m.iter().flatten().count();
    let reversed = count(&back) > count(&ahead);
    PointMap {
        reversed,
        to: if reversed { back } else { ahead },
    }
}

/// `map_points` one way: the longest run in order of points at the same place, and the runs moved
/// between them.
fn matched(old: &[LinePoint], new: &[LinePoint], reversed: bool) -> Vec<Option<usize>> {
    let (n, m) = (old.len(), new.len());
    let new_at = |j: usize| if reversed { m - 1 - j } else { j };
    let same = |i: usize, j: usize| {
        let (a, b) = (&old[i], &new[new_at(j)]);
        (a.x, a.z) == (b.x, b.z)
    };
    // The longest common run, by the usual table.
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if same(i, j) {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let mut to = vec![None; n];
    let (mut i, mut j) = (0, 0);
    let mut pairs = Vec::new();
    while i < n && j < m {
        if same(i, j) {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    // Between two matched points (and before the first, after the last): as many points as before
    // are the same ones moved.
    let mut from = (0usize, 0usize);
    for &(pi, pj) in pairs.iter().chain(std::iter::once(&(n, m))) {
        if pi - from.0 == pj - from.1 {
            for k in 0..pi - from.0 {
                to[from.0 + k] = Some(new_at(from.1 + k));
            }
        }
        if pi < n {
            to[pi] = Some(new_at(pj));
        }
        from = (pi + 1, pj + 1);
    }
    to
}

/// A route's checkpoints on the ground, with the game's measure along it.
struct Path {
    places: Vec<[f64; 2]>,
    route: Route,
}

/// Both routes of a course.
struct Paths([Path; 2]);

impl Paths {
    fn of(image: &CourseImage) -> Paths {
        Paths(Direction::ALL.map(|d| Path::of(image, d)))
    }

    fn get(&self, direction: Direction) -> &Path {
        &self.0[usize::from(direction == Direction::Backward)]
    }
}

impl Path {
    fn of(image: &CourseImage, direction: Direction) -> Path {
        let unit = f64::from(UNIT);
        let places = super::check::route(image, direction.marker_kind())
            .into_iter()
            .map(|face| {
                let p = image
                    .points
                    .get(dword(&image.faces[face as usize], 4) as usize)
                    .copied()
                    .unwrap_or_default();
                [f64::from(p[0]) / unit, f64::from(p[2]) / unit]
            })
            .collect();
        Path {
            places,
            route: Route::of_course(image, direction),
        }
    }

    /// The metres from the start line of each checkpoint.
    fn metres(&self) -> Option<Vec<f64>> {
        (0..self.places.len())
            .map(|k| self.route.metres_at(k))
            .collect()
    }

    /// The place on the ground `metres` from the start line, between the checkpoints either side.
    fn place_at(&self, metres: f64) -> Option<[f64; 2]> {
        let along = self.metres()?;
        let k = along.partition_point(|&m| m <= metres);
        let (a, b) = match k {
            0 => return self.places.first().copied(),
            k if k == along.len() => return self.places.last().copied(),
            k => (k - 1, k),
        };
        let span = along[b] - along[a];
        let t = if span > 0.0 {
            (metres - along[a]) / span
        } else {
            0.0
        };
        let (p, q) = (self.places[a], self.places[b]);
        Some([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t])
    }

    /// The metres from the start line of the place of the route nearest to `at`.
    fn metres_of(&self, at: [f64; 2]) -> Option<f64> {
        let along = self.metres()?;
        let mut best: Option<(f64, f64)> = None;
        for k in 0..self.places.len().saturating_sub(1) {
            let (p, q) = (self.places[k], self.places[k + 1]);
            let d = [q[0] - p[0], q[1] - p[1]];
            let length2 = d[0] * d[0] + d[1] * d[1];
            let t = if length2 > 0.0 {
                (((at[0] - p[0]) * d[0] + (at[1] - p[1]) * d[1]) / length2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let on = [p[0] + d[0] * t, p[1] + d[1] * t];
            // Squared: only compared.
            let (dx, dz) = (on[0] - at[0], on[1] - at[1]);
            let away = dx * dx + dz * dz;
            if best.is_none_or(|b| away < b.0) {
                best = Some((away, along[k] + (along[k + 1] - along[k]) * t));
            }
        }
        best.map(|b| b.1)
    }
}

#[cfg(test)]
mod tests;
