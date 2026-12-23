//! A stage of a refused mod open in the editor to be put right: the Repair window, which names each
//! thing that is wrong and goes to where it is changed, and stays until nothing is. The game's own
//! checks say what is wrong (`mods::repair`): the mod is read again after everything the editor
//! writes, on a thread, so what the window says is of the files as they are on the disk.
//!
//! Opening the stage changes no file. What cannot be read is left as it is until the player says
//! here that the stage is to go on without it.

use super::layout::REFUSED;
use super::save_job::Work;
use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::mods::repair::{Fault, Place, Told};
use rc2k_core::stage_edit::check::texture_problem_of;
use rc2k_core::stage_edit::image::{FaceBytes, Point, UNIT, is_drawn};
use rc2k_core::stage_edit::trouble::Where;
use std::sync::Arc;

/// The colour of the line that says nothing is wrong any more.
const RIGHT: [f32; 4] = [0.5, 1.0, 0.55, 1.0];

/// The answer of a reading of the mod: what is wrong with it (none: nothing), or why it could not
/// be read.
type Read = Result<Option<Told>, String>;

/// The repair the editor is open for.
pub struct State {
    mod_id: String,
    /// The stage's folder name.
    stage: String,
    /// What was wrong when the mod was last read.
    told: Arc<Told>,
    /// The stage's manifest as it was opened, which a save may replace although the game cannot
    /// take it (`save::StageFiles::mending`): any other text there is not the one put right.
    manifest: Option<String>,
    /// The stage's name as it is on the disk.
    saved_name: String,
    /// The writes the editor had made (`save::writes`) when the mod was last read.
    seen: u64,
    reading: Option<Work<Read>>,
    /// Why the mod could not be read again, when it could not.
    unread: Option<String>,
    /// The picture files typed, by the picture's number.
    paths: std::collections::BTreeMap<u32, String>,
    /// The file the player was asked about going on without.
    asked: Option<Without>,
    /// The split taken off the course the editor holds, until a save writes it: the number of its
    /// marker, and the marker as it was left.
    split_off: Option<(u32, FaceBytes)>,
    /// A window to bring to the front, and in how many frames: a window that opens takes the front
    /// in its first frame, so it is done after it.
    front: Option<(&'static str, u8)>,
}

/// The windows brought to the front, by the names they are drawn with.
pub(super) const WINDOW: &str = "Repair##edit_repair";
pub(super) const DETAILS_WINDOW: &str = "Stage details##edit_details";
pub(super) const SECTIONS_WINDOW: &str = "Sections##edit_sections";
pub(super) const RALLIES_WINDOW: &str = "Rallies##edit_rallies";

/// The frames until a window is brought to the front.
const FRONT_AFTER: u8 = 2;

/// A file of the stage that cannot be read, which the stage may go on without.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Without {
    Sections,
    PaceNotes,
}

impl Without {
    fn name(self) -> &'static str {
        match self {
            Without::Sections => "sections",
            Without::PaceNotes => "pace notes",
        }
    }
}

/// What the player pressed.
enum Pressed {
    Details,
    Faces,
    Splits(Option<Point>),
    SplitOff,
    Picture(u32),
    Sections,
    Rally,
    Ask(Without),
    Without(Without),
}

impl State {
    /// The repair of the stage `stage` of the mod `mod_id`, opened with `told`; `name` as the
    /// manifest has it.
    pub fn new(mod_id: String, stage: String, told: Arc<Told>, name: String) -> Self {
        Self {
            manifest: super::save::manifest_text(&mod_id, &stage),
            mod_id,
            stage,
            told,
            saved_name: name,
            seen: super::save::writes(),
            reading: None,
            unread: None,
            paths: Default::default(),
            asked: None,
            split_off: None,
            // The reason is seen at once, whatever windows were left open.
            front: Some((WINDOW, FRONT_AFTER)),
        }
    }

    /// The window to bring to the front in this frame, if one is.
    pub(super) fn front_now(&mut self) -> Option<&'static str> {
        let (window, frames) = self.front.take()?;
        if frames == 0 {
            return Some(window);
        }
        self.front = Some((window, frames - 1));
        None
    }

    /// The manifest a save may replace.
    pub fn manifest(&self) -> Option<&str> {
        self.manifest.as_deref()
    }

    /// Whether the stage's name was changed since it was read or saved.
    pub fn name_unsaved(&self, name: &str) -> bool {
        self.saved_name != name
    }

    /// The stage was saved under `name`.
    pub fn name_saved(&mut self, name: &str) {
        name.clone_into(&mut self.saved_name);
    }

    /// The split taken off and not saved yet.
    pub fn split_off(&self) -> Option<u32> {
        self.split_off.map(|(split, _)| split)
    }

    /// The course was saved with the split `saved` taken off.
    pub fn split_saved(&mut self, saved: Option<u32>) {
        if saved.is_some() && self.split_off() == saved {
            self.split_off = None;
        }
    }

    /// What is wrong, as the mod was last read.
    pub fn faults(&self) -> &[Fault] {
        &self.told.faults
    }

    /// The first of it that is not in this stage's own files, when nothing of its own is wrong.
    fn stage_is_right(&self) -> bool {
        !self
            .faults()
            .iter()
            .any(|f| f.stage.as_deref() == Some(&self.stage))
    }
}

/// Why the stage cannot be raced yet: the mod is still refused.
pub(super) fn why_refused(editor: &Editor) -> Option<String> {
    let repair = editor.repair.as_ref()?;
    let first = repair.faults().first()?;
    Some(format!("the mod is still refused: {}", first.why))
}

/// The drawn faces of the course the editor holds with a texture the stage has no entry for.
fn faces_without_texture(editor: &Editor) -> Vec<u32> {
    let table = editor.texture_table();
    editor
        .image
        .faces
        .iter()
        .enumerate()
        .filter(|(_, face)| {
            is_drawn(face)
                && [
                    rc2k_core::race::faces::texture_of(face),
                    rc2k_core::race::faces::second_texture_of(face),
                ]
                .into_iter()
                .any(|t| texture_problem_of(&table, t).is_some())
        })
        .map(|(n, _)| n as u32)
        .collect()
}

/// Each frame: the mod read again when the editor wrote a file since it was, and what it says now
/// taken.
pub(super) fn tick(editor: &mut Editor) {
    let writing = editor.save_job.writing();
    let Some(repair) = editor.repair.as_mut() else {
        return;
    };
    if let Some(ended) = repair.reading.as_ref().and_then(Work::poll) {
        repair.reading = None;
        let line = repair
            .take(ended.unwrap_or_else(|| Err("the reading ended without an answer".to_owned())));
        crate::program_log::log(&format!("editor: repair of {}: {line}", repair.mod_id));
        // Beside what the save said, which stays.
        editor.message = if editor.message.is_empty() {
            line
        } else {
            format!("{}; {line}", editor.message)
        };
        editor.keep_message = true;
        return;
    }
    let written = super::save::writes();
    if writing || repair.reading.is_some() || repair.seen == written {
        return;
    }
    repair.seen = written;
    let id = repair.mod_id.clone();
    match Work::start("repair check", move || crate::mods::repair::read(&id)) {
        Ok(work) => repair.reading = Some(work),
        Err(why) => repair.unread = Some(format!("the check could not be started: {why}")),
    }
}

impl State {
    /// The mod read again: the line to tell the player.
    fn take(&mut self, read: Read) -> String {
        self.unread = None;
        match read {
            Ok(None) => {
                self.told = Arc::default();
                format!(
                    "nothing is wrong with the mod {} any more: the game takes it when the editor closes",
                    self.mod_id
                )
            }
            Ok(Some(told)) => {
                self.told = Arc::new(told);
                format!(
                    "the mod {} is still refused: {}",
                    self.mod_id,
                    crate::mods::repair::in_a_line(self.faults())
                )
            }
            Err(why) => {
                let line = format!("the mod {} could not be read again: {why}", self.mod_id);
                self.unread = Some(why);
                line
            }
        }
    }
}

/// The window's body.
pub(super) fn body(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    let Some(repair) = editor.repair.as_mut() else {
        return;
    };
    let mut pressed = None;
    if let Some(why) = &repair.unread {
        ui.text_colored(REFUSED, format!("The mod could not be read again: {why}"));
    }
    if repair.told.faults.is_empty() {
        ui.text_colored(RIGHT, "Nothing is wrong any more.");
        ui.text_wrapped(format!(
            "The game takes the mod {} when the editor closes. If it is switched off, switch it on in the mods page.",
            repair.mod_id
        ));
    } else {
        ui.text_wrapped(format!(
            "The game refuses the mod {}: no race has it until this is put right and saved. Opening it here changed no file.",
            repair.mod_id
        ));
        let told = repair.told.clone();
        for (n, fault) in told.faults.iter().enumerate() {
            let _id = ui.push_id(n as i32);
            ui.separator();
            ui.text_colored(REFUSED, &fault.why);
            if let Some(press) = remedy(ui, repair, fault) {
                pressed = Some(press);
            }
        }
        if repair.stage_is_right() {
            ui.separator();
            ui.text_wrapped("Nothing in this stage's own files is wrong.");
        }
    }
    if repair.reading.is_some() {
        ui.text_disabled("Reading the mod again...");
    }
    if let Some(pressed) = pressed {
        press(editor, pressed);
    }
}

/// What to do about `fault`, with the button that does it or goes there.
fn remedy(ui: &Ui, repair: &mut State, fault: &Fault) -> Option<Pressed> {
    if let Some(stage) = &fault.stage
        && *stage != repair.stage
    {
        ui.text_wrapped(format!(
            "It is in the stage {stage}: close this one and open that one from the mods page or the stage list."
        ));
        return None;
    }
    let button = |label: &str, press: Pressed| ui.button(label).then_some(press);
    match &fault.place {
        Place::Name => {
            ui.text_wrapped("Type a name in Stage details, then press Save the details.");
            button("Open Stage details", Pressed::Details)
        }
        Place::Details => {
            ui.text_wrapped("Correct it in Stage details, then press Save the details.");
            button("Open Stage details", Pressed::Details)
        }
        Place::Faces(faces) => {
            ui.text_wrapped(format!(
                "{} face(s) have it and are shown without it. Pick them, give them another texture and save.",
                faces.len()
            ));
            button("Pick the faces and go there", Pressed::Faces)
        }
        Place::Splits(point) => {
            let off = repair.split_off.is_some();
            ui.text_wrapped(if off {
                "The split there is an ordinary checkpoint now: save the stage."
            } else {
                "Take the split there off (it becomes an ordinary checkpoint) and save, or lay the main road again."
            });
            let go = button("Go there", Pressed::Splits(*point));
            ui.same_line();
            go.or(button(
                if off {
                    "Put the split back"
                } else {
                    "Take the split off"
                },
                Pressed::SplitOff,
            ))
        }
        Place::Picture(number) => {
            ui.text_wrapped("Name a PNG or PCX to be that picture:");
            ui.set_next_item_width(-1.0);
            ui.input_text("##repair_picture", repair.paths.entry(*number).or_default())
                .hint("a file, or a path in the mod's folder")
                .build();
            button("Put the picture back", Pressed::Picture(*number))
        }
        Place::Sections { readable: true } => {
            ui.text_wrapped("Correct them in the Sections window and save.");
            button("Open Sections", Pressed::Sections)
        }
        Place::Sections { readable: false } => {
            ui.text_wrapped(
                "Correct that line in a text editor, or let the stage go on without its sections.",
            );
            without(ui, repair.asked, Without::Sections)
        }
        Place::PaceNotes => {
            ui.text_wrapped(
                "Correct that line in a text editor, or let the stage go on without its pace notes.",
            );
            without(ui, repair.asked, Without::PaceNotes)
        }
        Place::Rally(rally) => {
            ui.text_wrapped(format!(
                "Open the rally {rally} in the Rallies window, take the stage out or put another in its place, and save the rally."
            ));
            button("Open Rallies", Pressed::Rally)
        }
        Place::Elsewhere => {
            ui.text_wrapped(
                "The stage editor does not change this: put it right in the mod's folder. The file is left as it is.",
            );
            None
        }
    }
}

/// The button that lets the stage go on without `what`, which asks first.
fn without(ui: &Ui, asked: Option<Without>, what: Without) -> Option<Pressed> {
    if asked != Some(what) {
        return ui
            .button(format!("Start again without the {}...", what.name()))
            .then_some(Pressed::Ask(what));
    }
    ui.text_colored(
        REFUSED,
        format!(
            "The next save deletes the file with the {}. Copy it first if you want to keep it.",
            what.name()
        ),
    );
    ui.button("Delete them at the next save")
        .then_some(Pressed::Without(what))
}

fn press(editor: &mut Editor, pressed: Pressed) {
    let window = match &pressed {
        Pressed::Details => Some(DETAILS_WINDOW),
        Pressed::Sections => Some(SECTIONS_WINDOW),
        Pressed::Rally => Some(RALLIES_WINDOW),
        _ => None,
    };
    if let (Some(window), Some(repair)) = (window, editor.repair.as_mut()) {
        repair.front = Some((window, FRONT_AFTER));
    }
    match pressed {
        Pressed::Details => editor.details.open = true,
        Pressed::Sections => editor.sections.open = true,
        Pressed::Rally => editor.rallies.open = true,
        Pressed::Faces => {
            let faces = faces_without_texture(editor);
            if faces.is_empty() {
                editor.message =
                    "no face has a texture that is not there any more: save the stage".to_owned();
            } else {
                super::format_ui::pick_faces(editor, &faces);
                editor.message = format!(
                    "{} face(s) with a texture that is not there are picked: choose another in the texture list",
                    faces.len()
                );
            }
        }
        Pressed::Splits(Some(point)) => {
            let metres = |v: i32| f64::from(v) / f64::from(UNIT);
            super::problem_spot::look_at(
                editor,
                Where::ground([metres(point[0]), metres(point[2])]),
            );
        }
        Pressed::Splits(None) => {
            editor.message = "the place is not known: look along the road line's splits".to_owned();
        }
        Pressed::SplitOff => take_split_off(editor),
        Pressed::Picture(number) => match put_picture(editor, number) {
            Ok(line) => editor.message = line,
            Err(why) => editor.refuse(format!("the picture is not put back: {why}")),
        },
        Pressed::Ask(what) => {
            if let Some(repair) = editor.repair.as_mut() {
                repair.asked = Some(what);
            }
        }
        Pressed::Without(what) => {
            match what {
                Without::Sections => editor.sections.start_again(),
                Without::PaceNotes => editor.pace.start_again(),
            }
            editor.message = format!(
                "the stage goes on without its {}: save it (Ctrl+S) to delete the file",
                what.name()
            );
        }
    }
}

/// The split at the point of another timed place made an ordinary checkpoint, or put back when it is
/// and was not saved.
fn take_split_off(editor: &mut Editor) {
    use rc2k_core::stage_edit::check::{CHECK, TIMED, split_to_take_off};
    let Some(repair) = editor.repair.as_mut() else {
        return;
    };
    if let Some((split, left)) = repair.split_off.take() {
        // A road line applied since then may have made the route again: the number is another face's.
        match editor.image.faces.get_mut(split as usize) {
            Some(marker) if *marker == left => {
                marker[CHECK] = TIMED;
                editor.message = "the split is put back".to_owned();
            }
            _ => editor.refuse(
                "the route was made again since the split was taken off: nothing is put back",
            ),
        }
        return;
    }
    let Some(split) = split_to_take_off(&editor.image) else {
        editor.refuse(
            "no split can be taken off: the start and the finish are at one point. Lay the main road again",
        );
        return;
    };
    let marker = &mut editor.image.faces[split as usize];
    marker[CHECK] = ORDINARY;
    repair.split_off = Some((split, *marker));
    editor.message = "the split is an ordinary checkpoint now: save the stage (Ctrl+S)".to_owned();
}

/// The kind of a route marker that is not timed.
const ORDINARY: u8 = 0;

/// The file typed for the stage's own picture `number` put in the stage's folder; the scene is made
/// again with it.
fn put_picture(editor: &mut Editor, number: u32) -> Result<String, String> {
    let Target::Stage(stage) = &editor.target else {
        return Err("only a stage of a mod has pictures of its own".to_owned());
    };
    let path = editor
        .repair
        .as_ref()
        .and_then(|r| r.paths.get(&number))
        .map(|path| path.trim().to_owned())
        .filter(|path| !path.is_empty())
        .ok_or("name the picture file (a PCX or PNG)")?;
    let bytes = super::save::read_picture_file(&editor.mod_id, &path)?;
    let pcx = rc2k_core::stage_edit::picture::to_pcx(&bytes).map_err(|e| e.0)?;
    super::save::save_stage_picture(&editor.mod_id, &stage.name, number, &pcx)?;
    editor.reload = true;
    Ok(format!(
        "{path} is the stage's picture {number} now ({})",
        rc2k_core::mods::stage::picture_file(number)
    ))
}

/// The remote probe's `repair`: what the window shows; `press N` presses the button of its fault
/// `N` (from 1), `go N` goes to its place, `picture NUMBER PATH` names a picture's file.
#[cfg(feature = "remote")]
pub(super) fn remote(editor: &mut Editor, words: &[&str]) -> String {
    let Some(repair) = editor.repair.as_mut() else {
        return "repair: the stage is not one of a refused mod".to_owned();
    };
    match words {
        [] => {}
        ["picture", number, path @ ..] => match number.parse() {
            Ok(number) => {
                repair.paths.insert(number, path.join(" "));
            }
            Err(_) => return format!("repair: {number} is not a picture's number"),
        },
        [what @ ("press" | "go"), n] => {
            let Some(fault) = n
                .parse::<usize>()
                .ok()
                .and_then(|n| repair.told.faults.get(n.checked_sub(1)?))
            else {
                return format!("repair: there is no fault {n}");
            };
            let ask = |what| {
                if repair.asked == Some(what) {
                    Pressed::Without(what)
                } else {
                    Pressed::Ask(what)
                }
            };
            let pressed = match &fault.place {
                Place::Name | Place::Details => Pressed::Details,
                Place::Faces(_) => Pressed::Faces,
                Place::Splits(point) if *what == "go" => Pressed::Splits(*point),
                Place::Splits(_) => Pressed::SplitOff,
                Place::Picture(number) => Pressed::Picture(*number),
                Place::Sections { readable: true } => Pressed::Sections,
                Place::Sections { readable: false } => ask(Without::Sections),
                Place::PaceNotes => ask(Without::PaceNotes),
                Place::Rally(_) => Pressed::Rally,
                Place::Elsewhere => return "repair: that fault has no button".to_owned(),
            };
            press(editor, pressed);
        }
        _ => {
            return "repair: nothing, `press N`, `go N` or `picture NUMBER PATH` expected"
                .to_owned();
        }
    }
    let Some(repair) = &editor.repair else {
        return String::new();
    };
    let faults: Vec<String> = repair
        .faults()
        .iter()
        .map(|f| format!("{:?}: {}", f.place, f.why))
        .collect();
    format!(
        "repair: {} fault(s){}: {}; message: {}",
        faults.len(),
        if repair.reading.is_some() {
            " (reading)"
        } else {
            ""
        },
        faults.join(" | "),
        editor.message
    )
}
