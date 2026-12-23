//! The pace notes of a mod's stage in the editor (`rc2k_core::stage_edit::pace_doc`): its
//! `pacenotes.toml` read with the stage, kept on its road when the road line is applied, imported
//! from the course's own calls, and written with the stage's Save, its comments kept. Each change
//! is a step of the editor's one undo timeline; the notes' following their road at an Apply is
//! tied to the Apply's step. Calls can be suggested from the road (`suggest`, a list with the
//! reason for each, kept until the road is applied again) and taken in whole or in part
//! (`take`, one step). The "Pace notes" window and the marks in the view are `pace_notes_ui`'s;
//! the test driver reaches the notes through `remote`.
//!
//! A save checks the notes against the course being saved, as the game's load will: notes the
//! course cannot take refuse the save (and so the test drive), naming the note, rather than make a
//! mod the game refuses.

use super::state::{Editor, Target};
use rc2k_core::race::pace_file::CourseRoute;
#[cfg(feature = "remote")]
use rc2k_core::race::pace_file::{Anchor, Corner, Phrase};
use rc2k_core::race::pace_file::{Direction, FILE, Note, Route};
use rc2k_core::race::pace_suggest::Suggested;
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::pace_doc::{MainRoad, PaceDoc};

/// The editor's pace notes.
#[derive(Default)]
pub struct State {
    pub doc: PaceDoc,
    /// The stage's file could not be read (the reason): it is left as it is, and nothing is saved
    /// over it.
    pub unread: Option<String>,
    /// The file that could not be read is to be deleted at the next save (`start_again`).
    discard: bool,
    /// The window that lists and edits them.
    pub window: super::pace_notes_ui::Window,
    /// The calls last suggested from the road, for review: each direction's, in the order driven.
    pub suggested: Vec<(Direction, Suggested)>,
}

impl State {
    /// Whether the notes have changes not saved.
    pub fn unsaved(&self) -> bool {
        self.doc.is_changed() || self.discard
    }

    /// Whether the next save takes the unreadable file away.
    pub(super) fn discards(&self) -> bool {
        self.discard
    }

    /// The stage goes on without the file that could not be read: the next save deletes it.
    pub fn start_again(&mut self) {
        self.discard |= self.unread.take().is_some();
    }
}

/// The pace notes of the stage the editor opens: a stage of a mod's file, when it has one.
/// `faulty`: it is a stage of a refused mod whose notes' file cannot be read, which is told.
pub(super) fn of_stage(target: &Target, faulty: bool) -> State {
    if !matches!(target, Target::Stage(_)) {
        return State::default();
    }
    let Some(stage) =
        crate::mods::stage_redirect::current().filter(|stage| faulty || stage.has_pace_notes())
    else {
        return State::default();
    };
    let id = stage.def.id.clone();
    let read = stage
        .read_file(FILE)
        .and_then(|bytes| String::from_utf8(bytes).map_err(|_| format!("{FILE} is not text")))
        .and_then(|text| PaceDoc::read(&id, &text));
    match read {
        Ok(doc) => State {
            doc,
            ..State::default()
        },
        Err(why) => {
            crate::program_log::log(&format!(
                "editor: the pace notes of {id} cannot be read, so they are left as they are: {why}"
            ));
            State {
                unread: Some(why),
                ..State::default()
            }
        }
    }
}

/// The notes with no anchor anchored to the main road as the course was built from it (the stage
/// just opened).
pub(super) fn anchor_on_open(editor: &mut Editor) {
    let Some(road) = MainRoad::built_of(editor.session.lines()) else {
        return;
    };
    match editor.pace.doc.anchor_loose(&road, &editor.image) {
        Ok(0) => {}
        Ok(n) => crate::program_log::log(&format!(
            "editor: {n} pace note(s) anchored to the main road where they are"
        )),
        Err(why) => crate::program_log::log(&format!(
            "editor: the pace notes are not anchored to the main road: {why}"
        )),
    }
}

/// The pace notes' newest step taken back (or done again). False: there was none.
pub(super) fn undo_step(editor: &mut Editor, redo: bool) -> bool {
    let did = if redo {
        editor.pace.doc.redo()
    } else {
        editor.pace.doc.undo()
    };
    if did {
        editor.message = if redo {
            "done again: a change of the pace notes".to_owned()
        } else {
            "undone: a change of the pace notes".to_owned()
        };
    }
    did
}

/// A change of the notes made by `change`, one step of the timeline; the line to tell (the
/// reason when it is refused, which the status line rings).
pub(super) fn change(
    editor: &mut Editor,
    what: &str,
    change: impl FnOnce(&mut PaceDoc) -> Result<(), String>,
) -> String {
    if let Some(why) = &editor.pace.unread {
        return format!(
            "pace notes: the stage's {FILE} could not be read, so it is not changed: {why}"
        );
    }
    let before = editor.pace.doc.steps();
    let line = match change(&mut editor.pace.doc) {
        Ok(()) if editor.pace.doc.steps() == before => format!("pace notes: {what}: no change"),
        Ok(()) => format!("pace notes: {what}"),
        Err(why) => {
            let line = format!("pace notes: not done: {why}");
            super::panel::sync_timeline(editor);
            editor.refuse(line.clone());
            return line;
        }
    };
    super::panel::sync_timeline(editor);
    editor.message = line.clone();
    line
}

/// The road line's Apply has made the course `new` (its file) from the main road `after`, which
/// was `before` when the course on the editor was made: the notes follow their road, a step tied
/// to the Apply's. What to add to the Apply's line, if anything.
pub(super) fn follow_apply(
    editor: &mut Editor,
    before: Option<&MainRoad>,
    after: Option<&MainRoad>,
    new: &[u8],
) -> Option<String> {
    // The suggestions were for the course before.
    editor.pace.suggested.clear();
    let after = after?;
    let doc = &editor.pace.doc;
    if Direction::ALL
        .into_iter()
        .all(|d| doc.notes(d).is_none_or(<[_]>::is_empty))
    {
        return None;
    }
    let new = match CourseImage::parse_file(new) {
        Ok((image, _)) => image,
        Err(why) => return Some(format!("; the pace notes are not moved: {}", why.0)),
    };
    let steps = editor.pace.doc.steps();
    let followed = editor
        .pace
        .doc
        .follow_road(before, after, &editor.image, &new);
    let followed = match followed {
        Ok(followed) => followed,
        Err(why) => return Some(format!("; the pace notes are not moved: {why}")),
    };
    if editor.pace.doc.steps() > steps {
        super::panel::sync_timeline(editor);
        editor.modes.timeline.tie_newest();
    }
    let mut told = Vec::new();
    if followed.swapped {
        told.push("swapped to the other direction (the race was reversed)".to_owned());
    }
    if followed.moved > 0 {
        told.push(format!("{} moved with their road", followed.moved));
    }
    if followed.lost > 0 {
        told.push(format!(
            "{} lost their road point (kept where they were, marked red)",
            followed.lost
        ));
    }
    if followed.shortened > 0 {
        told.push(format!(
            "{} ended at the next note's start (they ran into it after moving)",
            followed.shortened
        ));
    }
    // Notes the new route cannot take (a start or finish moved past them): kept where their road
    // took them, red in the Pace notes window, and the save refused until they are put right.
    let outside = editor.pace.doc.outside(&new);
    if let Some((direction, n, why)) = outside.first() {
        told.push(format!(
            "{} no longer fit the route (red in the Pace notes window; the stage is not saved until they are moved or deleted; the window deletes those before the start in one step): {} note {}: {why}",
            outside.len(),
            direction.key(),
            n + 1
        ));
    }
    (!told.is_empty()).then(|| format!("; pace notes: {}", told.join(", ")))
}

/// What saving the stage writes of its pace notes.
pub(super) enum Plan {
    /// Nothing: no file, or the file as it is.
    Nothing,
    /// The file's text, and whether its comments are kept in it.
    Write(String, bool),
    /// The file taken away (the notes list no direction).
    Remove,
}

/// What saving the stage `name` with the course `course` (its file) would write of the pace notes,
/// checked before anything is written: refused (the reason, naming the note) when the course cannot
/// take them.
pub(super) fn plan(editor: &Editor, name: &str, course: &[u8]) -> Result<Plan, String> {
    match saved_notes(editor) {
        Some(doc) => plan_of(doc, editor.pace.discard, editor.mod_id.trim(), name, course),
        None => Ok(Plan::Nothing),
    }
}

/// The notes a save of the stage writes, when it writes any: a stage of a mod's, read.
pub(super) fn saved_notes(editor: &Editor) -> Option<&PaceDoc> {
    (matches!(editor.target, Target::Stage(_)) && editor.pace.unread.is_none())
        .then_some(&editor.pace.doc)
}

/// `plan`, of the notes `doc` (the editor's, or a copy of them a save took) for the stage `name`
/// of the mod `mod_id`. `discard`: a file that could not be read is there, which the notes (none,
/// or new ones) take the place of.
pub(super) fn plan_of(
    doc: &PaceDoc,
    discard: bool,
    mod_id: &str,
    name: &str,
    course: &[u8],
) -> Result<Plan, String> {
    if !doc.has_file() {
        return Ok(if discard { Plan::Remove } else { Plan::Nothing });
    }
    let (image, _) = CourseImage::parse_file(course).map_err(|e| e.0)?;
    doc.fits(name, &image).map_err(|why| {
        format!("the pace notes do not fit the course (the game would refuse the stage): {why}")
    })?;
    let file = doc.file();
    if file.forward.is_none() && file.backward.is_none() {
        return Ok(if doc.had_file() || discard {
            Plan::Remove
        } else {
            Plan::Nothing
        });
    }
    let written = doc.text();
    if doc.had_file() && !doc.is_changed() && written.text == saved_text(mod_id, name) {
        return Ok(Plan::Nothing);
    }
    Ok(Plan::Write(written.text, written.kept))
}

/// The file as the stage's folder has it now (empty when it has none or cannot be read).
fn saved_text(mod_id: &str, name: &str) -> String {
    let Ok(root) = super::save::mods_root() else {
        return String::new();
    };
    let path = root.join(mod_id).join("stages").join(name).join(FILE);
    super::save::read_text_limited(&path, rc2k_core::mods::MOST_TEXT_BYTES as u64)
        .unwrap_or_default()
}

/// The pace notes written into the stage `name` as `plan` says (the stage is saved). The line to
/// add to the saved message.
pub(super) fn commit(
    editor: &mut Editor,
    name: &str,
    plan: Plan,
) -> Result<Option<String>, String> {
    write(editor.mod_id.trim(), name, &plan)?;
    let taken = editor.pace.doc.clone();
    mark_written(&mut editor.pace, &plan, taken);
    Ok(said(&plan))
}

/// The notes' file of the stage `name` of the mod `mod_id` written, or taken away, as `plan` says.
pub(super) fn write(mod_id: &str, name: &str, plan: &Plan) -> Result<(), String> {
    match plan {
        Plan::Nothing => Ok(()),
        Plan::Remove => super::save::put_stage_file(mod_id, name, FILE, None),
        Plan::Write(text, _) => {
            super::save::put_stage_file(mod_id, name, FILE, Some(text.as_bytes()))
        }
    }
}

/// The editor's notes told that their file was written as `plan` says from `taken`, the copy of them
/// the save was made of: notes changed since stay unsaved.
pub(super) fn mark_written(pace: &mut State, plan: &Plan, mut taken: PaceDoc) {
    if !matches!(plan, Plan::Nothing) {
        pace.discard = false;
    }
    let doc = &mut pace.doc;
    let mark = |doc: &mut PaceDoc| match plan {
        Plan::Nothing => {}
        Plan::Remove => doc.mark_removed(),
        Plan::Write(text, _) => doc.mark_saved(text.clone()),
    };
    if doc.same_notes(&taken) {
        mark(doc);
    } else {
        mark(&mut taken);
        doc.saved_as_in(&taken);
    }
}

/// The line a save adds to its message about the notes written as `plan` says.
pub(super) fn said(plan: &Plan) -> Option<String> {
    match plan {
        Plan::Nothing => None,
        Plan::Remove => Some(format!("the pace notes' {FILE} deleted")),
        Plan::Write(_, true) => Some("the pace notes saved".to_owned()),
        Plan::Write(_, false) => Some(format!(
            "the pace notes saved, written afresh: the layout of {FILE} was not one the editor keeps, so its comments are gone"
        )),
    }
}

/// The course's own calls (its route markers' codes) taken as the notes (one step): a copy of a
/// game's stage starts from its calls.
pub(super) fn import(editor: &mut Editor) -> String {
    let imported = rc2k_core::race::pace_import::import(&editor.image);
    let count: usize = Direction::ALL
        .into_iter()
        .map(|d| imported.file.notes(d).map_or(0, <[_]>::len))
        .sum();
    for line in &imported.left_out {
        crate::program_log::log(&format!("editor: pace notes import: {line}"));
    }
    if count == 0 {
        let line = "pace notes: the course has no calls of its own to import".to_owned();
        editor.message = line.clone();
        return line;
    }
    let what = format!(
        "{count} calls imported from the course{}",
        match imported.left_out.len() {
            0 => String::new(),
            n => format!(" ({n} it has that the file cannot say left out: see rc2k.log)"),
        }
    );
    let line = change(editor, &what, |doc| doc.replace(&imported.file));
    anchor_on_open(editor);
    line
}

/// Calls suggested from the course's road for both directions (`rc2k_core::race::pace_suggest`):
/// the bends, square corners, hairpins, crests, the finish, and the junctions, fords and bridges
/// the stage's lines know of. Kept for review (`State::suggested`); nothing is changed. The line
/// to tell.
pub(super) fn suggest(editor: &mut Editor) -> String {
    editor.pace.suggested.clear();
    let mut told = Vec::new();
    let mut counts = Vec::new();
    for direction in Direction::ALL {
        let features = match rc2k_core::stage_edit::pace_features::features(
            editor.session.lines(),
            editor.session.junctions(),
            &editor.image,
            direction,
        ) {
            Ok(features) => features,
            Err(why) => {
                told.push(format!(
                    "the road's junctions and fords are not known: {why}"
                ));
                Vec::new()
            }
        };
        let found = rc2k_core::race::pace_suggest::suggest(&editor.image, direction, &features);
        for line in &found.left_out {
            crate::program_log::log(&format!("editor: pace notes suggestion left out: {line}"));
        }
        counts.push(format!("{} {}", found.notes.len(), direction.key()));
        editor
            .pace
            .suggested
            .extend(found.notes.into_iter().map(|s| (direction, s)));
    }
    // Every suggestion starts ticked in the window's list.
    editor.pace.window.ticked = vec![true; editor.pace.suggested.len()];
    told.dedup();
    let line = if editor.pace.suggested.is_empty() {
        "pace notes: nothing to suggest (the course has no start line, or no bend, crest or finish after it)".to_owned()
    } else {
        format!(
            "pace notes: {} calls suggested ({}){}",
            editor.pace.suggested.len(),
            counts.join(", "),
            told.iter().map(|t| format!("; {t}")).collect::<String>()
        )
    };
    editor.message = line.clone();
    line
}

/// The suggestions of `direction` (by their number in its list, from 0; all of them when
/// `picked` is none) taken into its notes, one step: put among the notes there (a suggestion
/// overlapping one of them is left out) or in place of them all (`replace`). The line to tell.
pub(super) fn take(
    editor: &mut Editor,
    direction: Direction,
    picked: Option<&[usize]>,
    replace: bool,
) -> String {
    let offered: Vec<&Suggested> = editor
        .pace
        .suggested
        .iter()
        .filter(|(d, _)| *d == direction)
        .map(|(_, s)| s)
        .collect();
    let chosen: Vec<Note> = match picked {
        None => offered.iter().map(|s| s.note.clone()).collect(),
        Some(picked) => match picked
            .iter()
            .map(|&k| offered.get(k))
            .collect::<Option<Vec<_>>>()
        {
            Some(chosen) => chosen.into_iter().map(|s| s.note.clone()).collect(),
            None => {
                return format!(
                    "pace notes: not done: {} has {} suggestion(s)",
                    direction.key(),
                    offered.len()
                );
            }
        },
    };
    if chosen.is_empty() {
        let line = format!("pace notes: no {} suggestion to take", direction.key());
        editor.message = line.clone();
        return line;
    }
    let existing: Vec<Note> = if replace {
        Vec::new()
    } else {
        editor
            .pace
            .doc
            .notes(direction)
            .map(|list| list.iter().map(|n| n.note.clone()).collect())
            .unwrap_or_default()
    };
    let route = Route::of_course(&editor.image, direction);
    let (added, left_out) = rc2k_core::race::pace_suggest::joinable(&existing, &chosen, &route);
    for line in &left_out {
        crate::program_log::log(&format!("editor: pace notes suggestion not taken: {line}"));
    }
    if added.is_empty() {
        let line = format!(
            "pace notes: none of the {} suggestion(s) can be taken: they overlap the notes there or do not fit (see rc2k.log)",
            chosen.len()
        );
        editor.message = line.clone();
        return line;
    }
    let what = format!(
        "{} suggested {} call(s) taken{}{}",
        added.len(),
        direction.key(),
        if replace {
            " in place of its notes"
        } else {
            ""
        },
        match left_out.len() {
            0 => String::new(),
            n => format!(" ({n} left out: they overlap a note or do not fit, see rc2k.log)"),
        }
    );
    let line = change(editor, &what, |doc| doc.take(direction, &added, replace));
    anchor_on_open(editor);
    line
}

/// The suggestions in a line (the test driver's `editorpace suggest`).
#[cfg(feature = "remote")]
fn describe_suggested(editor: &Editor) -> String {
    let mut out = String::new();
    for direction in Direction::ALL {
        let list: Vec<&Suggested> = editor
            .pace
            .suggested
            .iter()
            .filter(|(d, _)| *d == direction)
            .map(|(_, s)| s)
            .collect();
        out.push_str(&format!(" | {}: {} suggested", direction.key(), list.len()));
        for (k, s) in list.iter().enumerate() {
            let note = &s.note;
            out.push_str(&format!(
                " ; {}: at {}{} {}{} ({})",
                k + 1,
                note.at,
                note.to.map_or(String::new(), |to| format!(" to {to}")),
                call_name(note.call),
                note.then
                    .iter()
                    .map(|p| format!(", {}", p.name()))
                    .collect::<String>(),
                s.reason
            ));
        }
    }
    out
}

#[cfg(feature = "remote")]
/// The notes in a line (the test driver's `editorpace`).
pub(super) fn describe(editor: &Editor) -> String {
    let doc = &editor.pace.doc;
    let mut out = format!(
        "pace notes: file {}, {} step(s), {}",
        if doc.had_file() { "read" } else { "none" },
        doc.steps(),
        if doc.is_changed() { "unsaved" } else { "saved" }
    );
    if let Some(why) = &editor.pace.unread {
        out.push_str(&format!("; unread: {why}"));
    }
    for direction in Direction::ALL {
        let Some(notes) = doc.notes(direction) else {
            out.push_str(&format!("\n{}: not listed", direction.key()));
            continue;
        };
        out.push_str(&format!("\n{}: {} note(s)", direction.key(), notes.len()));
        if let Some(problem) = doc.problem(direction) {
            out.push_str(&format!(" (wrong: {problem})"));
        }
        for (n, held) in notes.iter().enumerate() {
            let note = &held.note;
            out.push_str(&format!(
                "\n  {}: at {}{} {}{}{}{}{}",
                n + 1,
                note.at,
                note.to.map_or(String::new(), |to| format!(" to {to}")),
                call_name(note.call),
                note.then
                    .iter()
                    .map(|p| format!(", {}", p.name()))
                    .collect::<String>(),
                if note.apart { " (apart)" } else { "" },
                note.anchor.map_or(String::new(), |a| format!(
                    " [point {} + {} mm]",
                    a.point + 1,
                    a.from
                )),
                if held.lost { " LOST" } else { "" }
            ));
        }
    }
    for (direction, n, why) in doc.outside(&editor.image) {
        out.push_str(&format!(
            "\noutside the route: {} note {}: {why}",
            direction.key(),
            n + 1
        ));
    }
    for (direction, why) in doc.misfits(&editor.image) {
        out.push_str(&format!(
            "\ndoes not fit the course: {} {why}",
            direction.key()
        ));
    }
    // One line for the test driver: notes after " ; ", directions after " | ".
    out.replace("\n  ", " ; ").replace('\n', " | ")
}

#[cfg(feature = "remote")]
/// A note's first phrase as the co-driver says it ("long" before a long graded corner).
fn call_name(call: Phrase) -> String {
    match call {
        Phrase::Corner(Corner::Graded { long: true, .. }) => format!("long {}", call.name()),
        _ => call.name(),
    }
}

#[cfg(feature = "remote")]
fn direction_of(word: Option<&str>) -> Result<Direction, String> {
    match word {
        Some("forward") => Ok(Direction::Forward),
        Some("backward") => Ok(Direction::Backward),
        _ => Err("forward or backward expected".to_owned()),
    }
}

#[cfg(feature = "remote")]
fn number(word: Option<&str>) -> Result<usize, String> {
    word.and_then(|w| w.parse::<usize>().ok())
        .filter(|&n| n >= 1)
        .map(|n| n - 1)
        .ok_or_else(|| "a note's number (from 1) expected".to_owned())
}

#[cfg(feature = "remote")]
/// A key of note `n` set from words: `at M`, `to M|none`, `call PHRASE`, `then P, P|none`, `apart
/// true|false`, `anchor POINT FROM|none`.
fn set_key(note: &mut Note, key: &str, value: &str) -> Result<(), String> {
    let metres = |v: &str| v.parse::<f64>().map_err(|_| format!("{v} is not metres"));
    match key {
        "at" => note.at = metres(value)?,
        "to" => {
            note.to = if value == "none" {
                None
            } else {
                Some(metres(value)?)
            }
        }
        "call" => note.call = Phrase::parse(value)?,
        "then" => {
            note.then = if value == "none" {
                Vec::new()
            } else {
                value
                    .split(',')
                    .map(|p| Phrase::parse(p.trim()))
                    .collect::<Result<_, _>>()?
            }
        }
        "apart" => note.apart = value == "true",
        "anchor" => {
            note.anchor = match value.split_whitespace().collect::<Vec<_>>().as_slice() {
                ["none"] => None,
                [point, from] => Some(Anchor {
                    point: point
                        .parse::<u32>()
                        .ok()
                        .and_then(|p| p.checked_sub(1))
                        .ok_or("a point's number (from 1) expected")?,
                    from: from.parse().map_err(|_| "millimetres expected")?,
                }),
                _ => return Err("anchor POINT FROM, or none".to_owned()),
            }
        }
        _ => {
            return Err(format!(
                "{key}: at, to, call, then, apart or anchor expected"
            ));
        }
    }
    Ok(())
}

/// The test driver's `editorpace` command: the notes listed (no words), or changed as the editor's
/// window changes them, or undone and done again on the editor's timeline: `set DIR N KEY VALUE`,
/// `add DIR AT CALL`, `remove DIR N`, `list DIR on|off`, `swap`, `import`, `suggest` (the
/// suggestions listed), `take DIR all|N,N.. [replace]`, `undo`, `redo`; and the window's own
/// (`pace_notes_ui::remote`).
#[cfg(feature = "remote")]
pub(super) fn remote(
    editor: &mut Editor,
    screen: Option<&super::panel::Screen>,
    words: &[&str],
) -> String {
    if let Some(done) = super::pace_notes_ui::remote(editor, screen, words) {
        return done.unwrap_or_else(|why| format!("error: {why}"));
    }
    let result = (|| -> Result<String, String> {
        Ok(match words.first().copied() {
            None => return Ok(describe(editor)),
            Some("set") => {
                let direction = direction_of(words.get(1).copied())?;
                let n = number(words.get(2).copied())?;
                let key = words.get(3).copied().ok_or("a key expected")?;
                let value = words[4.min(words.len())..].join(" ");
                let mut note = editor
                    .pace
                    .doc
                    .notes(direction)
                    .and_then(|l| l.get(n))
                    .ok_or_else(|| format!("{} has no note {}", direction.key(), n + 1))?
                    .note
                    .clone();
                set_key(&mut note, key, &value)?;
                change(editor, &format!("note {} {key} changed", n + 1), |doc| {
                    doc.set_note(direction, n, note)
                })
            }
            Some("add") => {
                let direction = direction_of(words.get(1).copied())?;
                let at = words
                    .get(2)
                    .and_then(|w| w.parse::<f64>().ok())
                    .ok_or("metres expected")?;
                let call = Phrase::parse(&words[3.min(words.len())..].join(" "))?;
                let note = Note {
                    at,
                    to: None,
                    call,
                    then: Vec::new(),
                    apart: false,
                    anchor: None,
                };
                let line = change(editor, "note added", |doc| {
                    doc.add(direction, note).map(drop)
                });
                anchor_on_open(editor);
                line
            }
            Some("remove") => {
                let direction = direction_of(words.get(1).copied())?;
                let n = number(words.get(2).copied())?;
                change(editor, &format!("note {} deleted", n + 1), |doc| {
                    doc.remove(direction, n)
                })
            }
            Some("before-start") => super::pace_notes_ui::delete_before_start(editor),
            Some("list") => {
                let direction = direction_of(words.get(1).copied())?;
                let on = words.get(2) == Some(&"on");
                change(editor, "direction listed or not", |doc| {
                    doc.set_listed(direction, on)
                })
            }
            Some("swap") => change(editor, "directions swapped", PaceDoc::swap_directions),
            Some("import") => import(editor),
            Some("suggest") => {
                let line = suggest(editor);
                format!("{line}{}", describe_suggested(editor))
            }
            Some("take") => {
                let direction = direction_of(words.get(1).copied())?;
                let picked: Option<Vec<usize>> = match words.get(2).copied() {
                    Some("all") => None,
                    Some(list) => Some(
                        list.split(',')
                            .map(|w| number(Some(w.trim())))
                            .collect::<Result<_, _>>()?,
                    ),
                    None => return Err("all, or suggestions' numbers (1,2,..) expected".to_owned()),
                };
                let replace = words.get(3) == Some(&"replace");
                take(editor, direction, picked.as_deref(), replace)
            }
            Some("undo") => {
                super::panel::undo(editor);
                editor.message.clone()
            }
            Some("redo") => {
                super::panel::redo(editor);
                editor.message.clone()
            }
            Some(other) => {
                return Err(format!(
                    "{other}: set, add, remove, before-start, list, swap, import, suggest, take, undo, redo, window, select, show, play, said or here expected"
                ));
            }
        })
    })();
    result.unwrap_or_else(|why| format!("error: {why}"))
}
