//! The sections of a stage in the editor (the shelf's "Sections" window): the stage cut at
//! checkpoints into stretches with a look of their own (light, fog, sun, lamps, weather) that
//! changes gradually between two checkpoints. The rules are `rc2k_core::stage_edit::sections`;
//! this is the window, the route overlay (each section's colour along the route, the blends
//! thicker), the preview (the race follows the sections the editor holds: the scene shows the
//! selected section's look, or the look at the camera's place, live as it is edited) and the
//! reading and writing of the stage's files.

use super::panel::Screen;
use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{MouseButton, TreeNodeFlags, Ui};
use rc2k_core::race::sections::{Blend, MOST_SECTIONS};
use rc2k_core::stage_edit::image::Point;
use rc2k_core::stage_edit::sections::{
    COLOURS, FIGURES, SectionsDoc, cars_lights, lamps, set_cars_lights, set_lamps, set_snow, snow,
};

/// The colours the sections are drawn in along the route, in turn.
const PALETTE: [[f32; 4]; 6] = [
    [0.35, 0.8, 1.0, 1.0],
    [1.0, 0.65, 0.2, 1.0],
    [0.6, 1.0, 0.4, 1.0],
    [1.0, 0.4, 0.7, 1.0],
    [0.8, 0.6, 1.0, 1.0],
    [1.0, 0.95, 0.4, 1.0],
];
/// The widths of a section's line along the route and of a blend's, in pixels.
const LINE: f32 = 3.0;
const BLEND_LINE: f32 = 8.0;
/// The mark of the checkpoint the camera is at, and the dots of the checkpoints while one is picked.
const HERE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const DOT: [f32; 4] = [1.0, 1.0, 1.0, 0.55];
/// How near the mouse must be to a dot to pick it, in pixels.
const PICK_RADIUS: f32 = 14.0;
/// The most checkpoints the route is drawn through (a course has no more).
const MOST_PLACES: usize = 0x6000;
/// The checkpoints a new section's blend covers when one is put in.
const FIRST_BLEND: u32 = 20;
/// The name of the section whose look is the stage's own, in the list of looks to take.
const OWN_LOOK: &str = "The stage's own look";

/// A change of the selected section's look, made once the frame has drawn every widget.
type Change = Box<dyn FnOnce(&mut [u8])>;

/// How to read the files of the sections `holder` keeps for the game's stage `stage`.
fn reader(
    holder: &crate::mods::SectionsHolder,
    stage: u32,
) -> impl FnMut(&str) -> Result<Vec<u8>, String> + '_ {
    move |file| {
        if holder.race_uses {
            crate::race::sections::read_edit_file(stage, file)
        } else {
            super::save::read_kept_sections_file(&holder.id, stage, file)
                .unwrap_or_else(|| Err(format!("{file} is not in mods/{}", holder.id)))
        }
    }
}

/// The mods that hold sections for the game's stage `stage`, with the number of sections each has.
pub(super) fn choices_for(stage: u32) -> Vec<Choice> {
    crate::mods::edit_sections_holders(stage)
        .into_iter()
        .map(|holder| {
            let count = reader(&holder, stage)(rc2k_core::mods::sections::FILE)
                .and_then(|bytes| {
                    String::from_utf8(bytes).map_err(|_| "sections.toml is not text".to_owned())
                })
                .and_then(|text| rc2k_core::mods::sections::SectionsDef::parse(&holder.id, &text))
                .map(|def| def.sections.len());
            Choice { holder, count }
        })
        .collect()
}

/// The sections of the mod `id` loaded for editing, and the mod the save goes into made that mod.
fn choose(editor: &mut Editor, id: &str) {
    if editor.mod_id == id {
        return;
    }
    if editor.sections.unsaved() {
        editor.refuse(
            "sections: save or undo the changes first: the other mod's sections replace these",
        );
        return;
    }
    let Some(holder) = editor
        .sections
        .choices
        .iter()
        .find(|c| c.holder.id == id)
        .map(|c| c.holder.clone())
    else {
        return;
    };
    if holder.archive {
        editor.refuse(format!(
            "sections: {} is an archive: its files cannot be changed, only a folder can be edited",
            holder.name
        ));
        return;
    }
    let stage = editor.stage;
    let own = editor.sections.own.clone();
    match super::run::read_sections(&format!("stage {stage}"), &own, reader(&holder, stage)) {
        Ok(doc) => {
            let s = &mut editor.sections;
            s.open = true;
            s.doc = doc;
            s.unread = None;
            s.selected = 0;
            s.stale = true;
            editor.mod_id = holder.id.clone();
            editor.message = format!(
                "sections: those of {} are loaded; Ctrl+S saves into it",
                holder.name
            );
        }
        Err(why) => editor.refuse(format!("sections: {}: {why}", holder.name)),
    }
}

/// The mod the sections are to be started in, `name` as typed: its id, refused (the reason) when
/// the name is not a mod's or a mod of that name is installed already.
fn new_mod_id(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("type the new mod's name first".to_owned());
    }
    let id = rc2k_core::mods::id::ModId::new(name)
        .map_err(|e| format!("the mod's name: {e}"))?
        .to_string();
    let root = super::save::mods_root()?;
    if root.join(&id).exists() || root.join(format!("{id}.zip")).exists() {
        return Err(format!(
            "a mod named {id} is installed already: pick it in the list to edit it, or type another name"
        ));
    }
    Ok(id)
}

/// The sections window made to edit a mod `id` that is not there yet, with `doc`: Ctrl+S makes the
/// mod and saves the sections into it.
fn begin_new_mod(editor: &mut Editor, id: String, doc: SectionsDoc, said: &str) {
    let s = &mut editor.sections;
    s.open = true;
    s.doc = doc;
    s.unread = None;
    s.selected = 0;
    s.stale = true;
    s.started = Some(id.clone());
    editor.message = format!("sections: {said}; Ctrl+S makes the mod {id} and saves them into it");
    editor.mod_id = id;
}

/// Starts new sections in a new mod, from the stage's own look: one plain section to add to.
fn start_new(editor: &mut Editor) {
    if editor.sections.unsaved() {
        editor.refuse("sections: save or undo the changes first: a new start replaces these");
        return;
    }
    match new_mod_id(&editor.sections.new_mod_name) {
        Ok(id) => begin_new_mod(
            editor,
            id,
            SectionsDoc::new(),
            "started from the stage's own look",
        ),
        Err(why) => editor.refuse(format!("sections: {why}")),
    }
}

/// Puts the sections being edited into a new mod, which then holds them (the mod they came from
/// is not changed).
fn copy_into_new(editor: &mut Editor) {
    let id = match new_mod_id(&editor.sections.new_mod_name) {
        Ok(id) => id,
        Err(why) => return editor.refuse(format!("sections: {why}")),
    };
    if editor.sections.doc.is_plain() {
        editor
            .refuse("sections: there is nothing to copy: the stage's own look is the only section");
        return;
    }
    let doc = editor.sections.doc.copied();
    begin_new_mod(editor, id, doc, "copied");
}

/// The list of mods that hold sections for the stage: which one is edited and which one the race
/// uses; and the way to start new sections in a mod of their own.
fn chooser(ui: &Ui, editor: &mut Editor) {
    if !matches!(editor.target, Target::Edits) {
        return;
    }
    ui.separator_with_text("Mods with sections for this stage");
    let mut picked = None;
    if editor.sections.choices.is_empty() {
        ui.text_disabled("No mod has sections for this stage yet.");
    }
    for c in &editor.sections.choices {
        let count = match &c.count {
            Ok(1) => "1 section".to_owned(),
            Ok(n) => format!("{n} sections"),
            Err(_) => "unreadable".to_owned(),
        };
        let edited = editor.mod_id == c.holder.id;
        let line = format!(
            "{} ({}): {count}{}##holder{}",
            c.holder.name,
            c.holder.id,
            if c.holder.race_uses {
                ", used by the race"
            } else {
                ""
            },
            c.holder.id
        );
        let off = if edited {
            None
        } else if c.holder.archive {
            Some(format!(
                "{} is an archive: its files cannot be changed, only a folder can be edited",
                c.holder.name
            ))
        } else if editor.sections.unsaved() {
            Some(
                "save or undo the changes first: the other mod's sections replace these".to_owned(),
            )
        } else {
            None
        };
        if super::greyed::unless(ui, off.as_deref(), || {
            ui.selectable_config(line).selected(edited).build()
        }) {
            picked = Some(c.holder.id.clone());
        }
        if off.is_none() && ui.is_item_hovered() {
            super::hint::tip(
                ui,
                match &c.count {
                    Err(why) => format!("{}; its file: {why}", c.holder.why),
                    Ok(_) => c.holder.why.clone(),
                },
            );
        }
    }
    super::hint::note(
        ui,
        "Click a mod to load its sections for editing.",
        "Click a mod to load its sections for editing; Ctrl+S saves into it. The race reads the first mod in force that has sections (the Mods page says which is left out).",
    );
    if let Some(started) = editor.sections.started.clone()
        && editor.mod_id == started
        && !editor
            .sections
            .choices
            .iter()
            .any(|c| c.holder.id == started)
    {
        ui.text_wrapped(format!(
            "Editing the new mod {started}: it is made when you save (Ctrl+S)."
        ));
    }
    ui.separator_with_text("A new mod");
    ui.set_next_item_width(-1.0);
    ui.input_text("##new_mod_name", &mut editor.sections.new_mod_name)
        .hint("name of the new mod")
        .build();
    let name_problem = new_mod_id(&editor.sections.new_mod_name).err();
    let start_off = if editor.sections.unsaved() {
        Some("save or undo the changes first: a new start replaces these".to_owned())
    } else {
        name_problem.clone()
    };
    if super::greyed::unless(ui, start_off.as_deref(), || {
        ui.button("Start from the stage's own (a new mod)")
    }) {
        start_new(editor);
    }
    if start_off.is_none() && ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Drops the sections shown and opens one plain section in the stage's own look; Ctrl+S saves what you add into the new mod.",
        );
    }
    let copy_off = if editor.sections.doc.is_plain() {
        Some("there is nothing to copy: the stage's own look is the only section".to_owned())
    } else {
        name_problem
    };
    if super::greyed::unless(ui, copy_off.as_deref(), || ui.button("Copy into a new mod")) {
        copy_into_new(editor);
    }
    if copy_off.is_none() && ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The sections being edited, put into the new mod as they are; the mod they came from keeps its own.",
        );
    }
    if let Some(id) = picked {
        choose(editor, &id);
    }
}

/// The look the editor's view is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// The selected section's, wherever the camera is (while the window is open): what is edited
    /// is seen at once.
    Selected,
    /// The look at the camera's place, as the race has it there (the blends between sections).
    AtCamera,
    /// The stage's own, as if it had no sections.
    Own,
}

impl Shown {
    const ALL: [Shown; 3] = [Shown::Selected, Shown::AtCamera, Shown::Own];

    fn label(self) -> &'static str {
        match self {
            Shown::Selected => "The selected section's look",
            Shown::AtCamera => "The look at the camera (as in the race)",
            Shown::Own => "The stage's own look",
        }
    }

    /// The test driver's word.
    #[cfg(feature = "remote")]
    fn word(self) -> &'static str {
        match self {
            Shown::Selected => "selected",
            Shown::AtCamera => "camera",
            Shown::Own => "own",
        }
    }
}

/// A look the player may take for a section: a label and a stage's preferences.
struct Source {
    label: String,
    prefs: Vec<u8>,
}

/// A mod that holds sections for the stage, with how many.
pub struct Choice {
    pub holder: crate::mods::SectionsHolder,
    /// How many sections the mod's file has, or why it cannot be read.
    pub count: Result<usize, String>,
}

/// The sections window's state.
pub struct State {
    /// The mods that hold sections for the game's stage the edits are of (a stage of the game only).
    pub choices: Vec<Choice>,
    pub doc: SectionsDoc,
    /// The stage's own preferences: a section with no look of its own has these.
    own: Vec<u8>,
    /// The checkpoint the course finishes at.
    finish: u32,
    /// Where each checkpoint is, when the course was last read for it.
    pub(super) places: Vec<Point>,
    places_for: Option<u32>,
    /// The checkpoint nearest to the camera, which the preview follows.
    pub here: Option<u32>,
    /// The window is open.
    pub open: bool,
    /// The look the view is drawn in.
    shown: Shown,
    /// The race's table is to be made again from the sections (something changed).
    stale: bool,
    /// What the table the race has was made for: the look shown and the section selected.
    pushed: Option<(Shown, usize)>,
    /// A click on the route picks a checkpoint for the new section.
    picking: bool,
    pub(super) selected: usize,
    new_start: i32,
    new_name: String,
    /// The look a new section takes, and the one the selected section is given, by index into the
    /// list of looks (0: the stage's own).
    new_source: usize,
    pub(super) section_source: usize,
    blend_over: i32,
    sources: Vec<Source>,
    /// What the stage had when it was opened could not be read (the reason).
    pub unread: Option<String>,
    /// The file that could not be read is to be deleted at the next save (`start_again`).
    discard: bool,
    /// The name typed for a new mod.
    new_mod_name: String,
    /// The new mod the window started (not on disk until the first save).
    started: Option<String>,
}

impl State {
    /// The state of an editor whose stage has the stage's own preferences `own` and the sections
    /// `read` made (none: the stage has no sections' file). A file that could not be read leaves
    /// the stage plain, with the reason shown.
    pub fn new(own: Vec<u8>, read: Option<Result<SectionsDoc, String>>) -> Self {
        let mut unread = None;
        let doc = match read {
            None => SectionsDoc::new(),
            Some(Ok(doc)) => doc,
            Some(Err(why)) => {
                crate::program_log::log(&format!("editor: the stage's sections: {why}"));
                unread = Some(why);
                SectionsDoc::new()
            }
        };
        Self {
            choices: Vec::new(),
            open: !doc.is_plain(),
            doc,
            own,
            finish: 0,
            places: Vec::new(),
            places_for: None,
            here: None,
            shown: Shown::Selected,
            stale: true,
            pushed: None,
            picking: false,
            selected: 0,
            new_start: 0,
            new_name: String::new(),
            new_source: 0,
            section_source: 0,
            blend_over: FIRST_BLEND as i32,
            sources: Vec::new(),
            unread,
            discard: false,
            new_mod_name: String::new(),
            started: None,
        }
    }

    /// Whether the sections differ from the file's.
    pub fn unsaved(&self) -> bool {
        self.doc.is_changed() || self.discard
    }

    /// The stage goes on without the file that could not be read: the next save deletes it.
    pub fn start_again(&mut self) {
        if self.unread.take().is_some() {
            self.doc = SectionsDoc::new();
            self.discard = true;
            self.stale = true;
        }
    }

    /// A click on the route no longer picks a checkpoint.
    pub fn cancel_picking(&mut self) {
        self.picking = false;
    }

    /// The sections' step taken back (or done again). True: there was one.
    pub fn undo(&mut self, redo: bool) -> bool {
        let did = if redo {
            self.doc.redo()
        } else {
            self.doc.undo()
        };
        if did {
            self.stale = true;
            self.selected = self.selected.min(self.doc.items().len() - 1);
        }
        did
    }
}

/// Undo or redo of the sections: the step made (or taken back) last. False: there was none.
pub(super) fn undo_sections(editor: &mut Editor, redo: bool) -> bool {
    let did = editor.sections.undo(redo);
    if did {
        editor.message = if redo {
            "done again: a change of the sections".to_owned()
        } else {
            "undone: a change of the sections".to_owned()
        };
    }
    did
}

/// The looks of the stages that can be taken: the stage's own, the game's stages that have
/// settings and the stages of the mods.
fn looks_to_take(own: &[u8]) -> Vec<Source> {
    let mut sources = vec![Source {
        label: OWN_LOOK.to_owned(),
        prefs: own.to_vec(),
    }];
    for stage in rc2k_core::mods::rally::COURSES {
        if let Ok(prefs) = super::load::stage_prefs_file(stage) {
            sources.push(Source {
                label: format!("The game's stage {}", super::words::stage(stage)),
                prefs: prefs.bytes().to_vec(),
            });
        }
    }
    for stage in crate::mods::stages() {
        let Ok(base) = super::load::stage_prefs_file(stage.def.base_course) else {
            continue;
        };
        let mut prefs = base;
        if stage.has_prefs
            && let Ok(file) = crate::mods::stage_redirect::Selected::of(&stage)
                .read_file(rc2k_core::mods::stage::PREFS)
        {
            prefs.overlay(&file);
        }
        sources.push(Source {
            label: format!("{} ({})", stage.def.name, stage.content_id),
            prefs: prefs.bytes().to_vec(),
        });
    }
    sources
}

/// The checkpoints' places from the race: where each checkpoint is on the course.
fn read_places(
    editor: &mut Editor,
    race: &crate::race::owner::Race,
) -> Result<(), crate::errors::Refused> {
    if editor.sections.places_for == Some(editor.course_revision) {
        return Ok(());
    }
    editor.sections.places = crate::race::sections::checkpoint_places(race, MOST_PLACES)?;
    editor.sections.places_for = Some(editor.course_revision);
    Ok(())
}

/// Each frame the race is on: the checkpoints' places, the course's end and the table the race
/// follows kept as the sections and the look shown say: the sections whole (the look at the
/// camera, always while the window is closed), a table of the selected section alone, or none (the
/// stage's own look).
pub(super) fn sync(
    race: &crate::race::owner::Race,
    scene: &crate::scene::owner::Scene,
    editor: &mut Editor,
) -> Result<(), crate::errors::Refused> {
    if matches!(editor.target, Target::Program) {
        return Ok(());
    }
    read_places(editor, race)?;
    editor.sections.finish = race.shared.vars().last_checkpoint;
    if let Some(own) = crate::race::sections::own_prefs_other_than(&editor.sections.own) {
        // The stage was loaded again: its own look is what the race set up.
        editor.sections.own = own;
        editor.sections.stale = true;
    }
    let s = &mut editor.sections;
    // With the window closed the view is the race's: the look at the camera.
    let shown = if s.open { s.shown } else { Shown::AtCamera };
    let want = (shown, s.selected);
    if s.stale || s.pushed != Some(want) {
        s.stale = false;
        s.pushed = Some(want);
        let table = match shown {
            // Sections still to be put right are no table the race can follow.
            _ if s.doc.is_plain() || s.doc.still_wrong().is_some() => None,
            Shown::Selected => s.doc.to_race_only(s.selected, &s.own),
            Shown::AtCamera => Some(s.doc.to_race(&s.own)),
            Shown::Own => None,
        };
        crate::race::sections::edit(race, scene, table)?;
        // The camera's place is looked at again for the look in force.
        editor.route_at = None;
    }
    Ok(())
}

/// The editor is closing: the race follows the course's own sections again.
pub(super) fn finish() {
    crate::race::sections::stop_editing();
}

/// What saving the stage writes of its sections.
pub(super) enum Plan {
    /// The stage has none and had none.
    Nothing,
    /// The stage has none now: its sections' file and looks are taken away.
    Remove,
    Write(rc2k_core::stage_edit::sections::Saved),
}

/// What saving would write of the sections, checked (before the stage's course is written).
/// Refused: the sections are not a table, or (a stage of the game) another mod in force already
/// gives the stage sections, which a second mod's would clash with.
pub(super) fn plan(editor: &Editor) -> Result<Plan, String> {
    let s = &editor.sections;
    let plan = if s.doc.is_plain() {
        if s.doc.files_held().is_empty() && !s.unsaved() {
            Plan::Nothing
        } else {
            Plan::Remove
        }
    } else {
        Plan::Write(s.doc.to_files(s.finish, &s.own)?)
    };
    if matches!(editor.target, Target::Edits)
        && !matches!(plan, Plan::Nothing)
        && let Some(holder) = crate::mods::edit_sections_holder(editor.stage)
            .filter(|holder| *holder != editor.mod_id)
        // A mod that has sections for the stage already is edited in place, which clashes with nothing;
        // nor does one the window started (the race leaves out whichever comes later).
        && editor.sections.started.as_deref() != Some(editor.mod_id.as_str())
        && !editor
            .sections
            .choices
            .iter()
            .any(|c| c.holder.id == editor.mod_id)
    {
        return Err(format!(
            "the mod {holder} gives stage {} its sections: a stage has one set of sections, so save into {holder}",
            super::words::stage(editor.stage)
        ));
    }
    Ok(plan)
}

/// The place the stage's sections are kept in the mod the editor saves into.
pub(super) fn place<'a>(
    editor: &'a Editor,
    name: Option<&'a str>,
) -> super::save::SectionsPlace<'a> {
    match name {
        Some(name) => super::save::SectionsPlace::Stage(name),
        None => super::save::SectionsPlace::Game(editor.stage),
    }
}

/// The sections written into the stage `name` of the mod (`None`: the game's stage the edits are
/// of), as `plan` says. The line to add to the saved message.
pub(super) fn commit(
    editor: &mut Editor,
    name: Option<&str>,
    plan: Plan,
) -> Result<Option<String>, String> {
    let held = editor.sections.doc.files_held().to_vec();
    let done = write(&editor.mod_id, place(editor, name), &plan, &held)?;
    let taken = editor.sections.doc.clone();
    mark_written(editor, &plan, taken);
    Ok(done)
}

/// The sections' files written at `at` in the mod `mod_id` as `plan` says (`held`: the look files
/// the folder had). The line to add to the saved message.
pub(super) fn write(
    mod_id: &str,
    at: super::save::SectionsPlace<'_>,
    plan: &Plan,
    held: &[String],
) -> Result<Option<String>, String> {
    match plan {
        Plan::Nothing => Ok(None),
        Plan::Remove => super::save::save_sections(mod_id, at, None, held).map(Some),
        Plan::Write(files) => super::save::save_sections(mod_id, at, Some(files), held).map(Some),
    }
}

/// The editor's sections told that their files were written as `plan` says from `taken`, the
/// copy of them the save was made of: sections changed since stay unsaved.
pub(super) fn mark_written(editor: &mut Editor, plan: &Plan, mut taken: SectionsDoc) {
    let mark = |doc: &mut SectionsDoc| match plan {
        Plan::Nothing => {}
        Plan::Write(files) => doc.mark_saved(files),
        Plan::Remove => *doc = SectionsDoc::new(),
    };
    if matches!(plan, Plan::Nothing) {
        return;
    }
    editor.sections.discard = false;
    if editor.sections.doc.same_sections(&taken) {
        mark(&mut editor.sections.doc);
    } else {
        mark(&mut taken);
        editor.sections.doc.saved_as_in(&taken);
    }
    if matches!(plan, Plan::Write(_)) {
        list_saved_mod(editor);
    }
    editor.sections.stale = true;
}

/// The mod the sections were just saved into is in the list of mods that hold them, with their
/// number (a mod made now is not known to the game before the editor closes).
fn list_saved_mod(editor: &mut Editor) {
    let count = Ok(editor.sections.doc.items().len());
    let id = editor.mod_id.clone();
    let s = &mut editor.sections;
    match s.choices.iter_mut().find(|c| c.holder.id == id) {
        Some(c) => c.count = count,
        None => s.choices.push(Choice {
            holder: crate::mods::SectionsHolder {
                name: id.clone(),
                id,
                archive: false,
                race_uses: false,
                why: "the race does not read it yet: switch the mod on in the options menu's mods page (the game sees it when the editor is closed)".to_owned(),
            },
            count,
        }),
    }
}

/// The click that picks a checkpoint from the route, while the window asks for one. True: it was
/// taken.
pub(super) fn pick_click(ui: &Ui, screen: &Screen, editor: &mut Editor) -> bool {
    if !editor.sections.picking {
        return false;
    }
    if ui.is_mouse_clicked(MouseButton::Right) {
        editor.sections.picking = false;
        editor.message = "sections: picking given up".to_owned();
        return true;
    }
    if !ui.is_mouse_clicked(MouseButton::Left) {
        return false;
    }
    let mouse = ui.mouse_pos();
    let nearest = nearest_dot(screen, &editor.sections.places, mouse);
    match nearest {
        Some(checkpoint) => {
            editor.sections.new_start = checkpoint as i32;
            editor.sections.picking = false;
            editor.message =
                format!("sections: checkpoint {checkpoint} picked for the new section");
        }
        None => editor.message = "sections: no checkpoint of the route near the click".to_owned(),
    }
    true
}

/// The checkpoint whose dot is the nearest to `mouse` within the picking radius.
fn nearest_dot(screen: &Screen, places: &[Point], mouse: [f32; 2]) -> Option<usize> {
    places
        .iter()
        .enumerate()
        .filter_map(|(c, &p)| {
            let at = screen.on_window(p)?;
            let d = ((at[0] - mouse[0]).powi(2) + (at[1] - mouse[1]).powi(2)).sqrt();
            (d <= PICK_RADIUS).then_some((c, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
}

/// The colour of section `n`.
fn colour_of(n: usize) -> [f32; 4] {
    PALETTE[n % PALETTE.len()]
}

fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// The route in the scene, each section in its colour and a blend thick and passing from one
/// colour to the next; the new section's checkpoint, the camera's and (while one is picked) the
/// dots of every checkpoint.
pub(super) fn overlay(ui: &Ui, screen: &Screen, editor: &Editor) {
    let s = &editor.sections;
    if !s.open || s.places.len() < 2 {
        return;
    }
    let list = ui.get_background_draw_list();
    let items = s.doc.items();
    let section_of = |c: u32| items.iter().rposition(|i| i.start <= c).unwrap_or(0);
    for c in 0..s.places.len() - 1 {
        let Some((a, b)) = screen.segment(s.places[c], s.places[c + 1]) else {
            continue;
        };
        let c = c as u32;
        let n = section_of(c);
        let blending = items.iter().enumerate().find_map(|(k, i)| {
            let blend = i.blend?;
            (blend.from <= c && c < blend.to).then_some((k, blend))
        });
        let (colour, width) = match blending {
            Some((k, Blend { from, to })) => {
                let t = (c - from) as f32 / (to - from).max(1) as f32;
                (mix(colour_of(k - 1), colour_of(k), t), BLEND_LINE)
            }
            None => (colour_of(n), LINE),
        };
        list.add_line(a, b, colour).thickness(width).build();
    }
    for (n, item) in items.iter().enumerate() {
        let Some(at) = s
            .places
            .get(item.start as usize)
            .and_then(|&p| screen.on_window(p))
        else {
            continue;
        };
        let colour = colour_of(n);
        let r = ui.current_font_size() * 0.5;
        list.add_circle(at, r, colour)
            .filled(n == s.selected)
            .thickness(2.0)
            .build();
        list.add_text(
            [at[0] + r + 3.0, at[1] - r],
            colour,
            format!(
                "{}. {} (checkpoint {})",
                n + 1,
                item.shown_name(n),
                item.start
            ),
        );
    }
    if let Some(at) = s
        .here
        .and_then(|c| s.places.get(c as usize))
        .and_then(|&p| screen.on_window(p))
    {
        let r = ui.current_font_size() * 0.35;
        list.add_circle(at, r, HERE).thickness(2.0).build();
    }
    if s.picking {
        let mouse = ui.mouse_pos();
        let near = nearest_dot(screen, &s.places, mouse);
        for (c, &p) in s.places.iter().enumerate() {
            if let Some(at) = screen.on_window(p) {
                let hot = near == Some(c);
                list.add_circle(
                    at,
                    if hot { 7.0 } else { 3.0 },
                    if hot { HERE } else { DOT },
                )
                .filled(true)
                .build();
                if hot {
                    list.add_text([at[0] + 10.0, at[1] - 8.0], HERE, format!("checkpoint {c}"));
                }
            }
        }
    }
}

/// How a figure is told in the window.
fn figure_slider(
    ui: &Ui,
    prefs: &[u8],
    figure: &rc2k_core::stage_edit::sections::Figure,
) -> Option<i32> {
    let mut value = figure.get(prefs);
    let moved = ui.slider(figure.name, figure.low, figure.high, &mut value);
    if ui.is_item_hovered()
        && let Some((_, tip)) = FIGURE_TIPS.iter().find(|(name, _)| *name == figure.name)
    {
        super::hint::tip(ui, tip);
    }
    moved.then_some(value)
}

/// What each look slider is for, by its name.
const FIGURE_TIPS: [(&str, &str); 7] = [
    (
        "Light level",
        "How bright the light on the objects and the cars is.",
    ),
    (
        "Light strength",
        "How strongly the light shades the objects and the cars.",
    ),
    ("Sky turn", "Turns the sky round."),
    (
        "Sun turn",
        "Which way the sun is: it turns the cars' shadows and the sun's glare.",
    ),
    (
        "Sun height",
        "How high the sun is (negative: below the horizon).",
    ),
    (
        "Weather least",
        "The least rain or snow that falls; it varies between least and most.",
    ),
    ("Weather most", "The most rain or snow that falls."),
];

/// Before the window is drawn: a slider let go ends the gesture that was one step of undo.
pub(super) fn begin_frame(ui: &Ui, editor: &mut Editor) {
    if editor.sections.sources.is_empty() {
        editor.sections.sources = looks_to_take(&editor.sections.own);
    }
    if !ui.is_any_item_active() {
        editor.sections.doc.end_gesture();
    }
}

/// A figure typed or dragged is one step of undo, however many keys or frames it takes.
fn gesture(ui: &Ui, editor: &mut Editor) {
    if ui.is_any_item_active() {
        editor.sections.doc.begin_gesture();
    }
}

/// What a step of the sections said: a refusal, or the line to show.
fn said(editor: &mut Editor, result: Result<String, String>) {
    match result {
        Ok(line) => {
            editor.sections.stale = true;
            if !line.is_empty() {
                editor.message = line;
            }
        }
        Err(why) => editor.refuse(format!("sections: {why}")),
    }
}

/// What the view is drawn in, chosen; the undo and redo of the sections beside it.
fn shown_choice(ui: &Ui, editor: &mut Editor) {
    let labels: Vec<&str> = Shown::ALL.iter().map(|s| s.label()).collect();
    let mut chosen = Shown::ALL
        .iter()
        .position(|s| *s == editor.sections.shown)
        .unwrap_or(0);
    ui.set_next_item_width(ui.current_font_size() * 18.0);
    if ui.combo_simple_string("The view shows", &mut chosen, &labels) {
        editor.sections.shown = Shown::ALL[chosen];
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(
            "What the view shows: the selected section's look wherever the camera is; the race's look at the camera (each section where it is, easing in over its blend); or the stage's own look, without sections.",
        );
    }
    ui.same_line();
}

/// The window's contents.
pub(super) fn body(ui: &Ui, editor: &mut Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text_wrapped(match editor.target {
        Target::Stage(_) => {
            "The stage's sections are saved with the stage (Ctrl+S): sections.toml and the look files in its folder."
        }
        _ => "The stage's sections are saved with its edits (Ctrl+S) in the mod's srclvls folder: sections.toml and the look files. The race has them while the mod is on.",
    });
    if let Some(why) = editor.sections.unread.clone() {
        ui.text_colored(
            [1.0, 0.45, 0.4, 1.0],
            format!("The stage's sections could not be read: {why}"),
        );
    }
    if !editor.sections.doc.faults().is_empty() {
        const RED: [f32; 4] = [1.0, 0.45, 0.4, 1.0];
        ui.text_colored(RED, "The game refuses the stage's sections:");
        for why in editor.sections.doc.faults() {
            ui.text_colored(RED, why);
        }
        match editor.sections.doc.still_wrong() {
            Some(why) => ui.text_colored(RED, format!("Still to be put right: {why}")),
            None => ui.text_wrapped("They are right now: save the stage."),
        }
    }
    shown_choice(ui, editor);
    {
        let _off = ui.begin_disabled_with_cond(!editor.can_undo());
        if ui.button("Undo") {
            super::panel::undo(editor);
        }
    }
    ui.same_line();
    {
        let _off = ui.begin_disabled_with_cond(!editor.can_redo());
        if ui.button("Redo") {
            super::panel::redo(editor);
        }
    }
    chooser(ui, editor);
    ui.separator_with_text("Sections");
    list(ui, editor);
    add_form(ui, editor);
    selected_section(ui, editor);
}

fn list(ui: &Ui, editor: &mut Editor) {
    let items: Vec<(String, u32, Option<Blend>)> = editor
        .sections
        .doc
        .items()
        .iter()
        .enumerate()
        .map(|(n, s)| (s.shown_name(n), s.start, s.blend))
        .collect();
    for (n, (name, start, blend)) in items.iter().enumerate() {
        let item = &editor.sections.doc.items()[n];
        let look = match (&item.look, &item.file) {
            (Some(_), _) => "own look",
            (None, Some(_)) => "its look is not there",
            (None, None) => "the stage's look",
        };
        let line = match blend {
            Some(b) => format!(
                "{}. {name}: from checkpoint {start}, {look}, changing over {}..{}",
                n + 1,
                b.from,
                b.to
            ),
            None => format!("{}. {name}: from checkpoint {start}, {look}", n + 1),
        };
        if ui
            .selectable_config(format!("{line}##section{n}"))
            .selected(editor.sections.selected == n)
            .build()
        {
            editor.sections.selected = n;
            // Where the section starts is where the camera is wanted: "here" follows the click.
            editor.sections.section_source = 0;
        }
    }
    let here = editor
        .sections
        .here
        .map_or_else(|| "none yet".to_owned(), |c| c.to_string());
    ui.text_disabled(format!(
        "The route has {} checkpoints; the camera is at checkpoint {here}.",
        editor.sections.finish + 1
    ));
}

fn add_form(ui: &Ui, editor: &mut Editor) {
    if !ui.collapsing_header("Add a section", TreeNodeFlags::DEFAULT_OPEN) {
        return;
    }
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    ui.input_int("Starts at checkpoint", &mut editor.sections.new_start);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The checkpoint of the route where the new section begins.",
        );
    }
    ui.same_line();
    if ui.button("Here")
        && let Some(c) = editor.sections.here
    {
        editor.sections.new_start = c as i32;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Uses the checkpoint of the route nearest to the camera.",
        );
    }
    ui.same_line();
    if ui.button(if editor.sections.picking {
        "Click the route..."
    } else {
        "Pick on the route"
    }) {
        editor.sections.picking = !editor.sections.picking;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Click the route in the view to choose the checkpoint where the new section begins.",
        );
    }
    ui.input_text("Name", &mut editor.sections.new_name).build();
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "A name to tell the sections apart; it may be left empty.",
        );
    }
    let labels: Vec<&str> = editor
        .sections
        .sources
        .iter()
        .map(|s| s.label.as_str())
        .collect();
    let mut chosen = editor
        .sections
        .new_source
        .min(labels.len().saturating_sub(1));
    if ui.combo_simple_string("Look of", &mut chosen, &labels) {
        editor.sections.new_source = chosen;
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Where the new section's look starts from: the stage's own look, or another look in the list.",
        );
    }
    if ui.button("Add the section") {
        let s = &mut editor.sections;
        let look = s
            .sources
            .get(s.new_source)
            .filter(|_| s.new_source != 0)
            .map(|src| src.prefs.clone());
        let start =
            u32::try_from(s.new_start).map_err(|_| "a checkpoint is not negative".to_owned());
        let result = start.and_then(|start| {
            let n = s.doc.add(s.finish, start, &s.new_name, look, FIRST_BLEND)?;
            s.selected = n;
            s.new_name.clear();
            Ok(format!("section {} added at checkpoint {start}", n + 1))
        });
        said(editor, result);
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Adds a section that begins at that checkpoint.");
    }
    if editor.sections.doc.items().len() >= MOST_SECTIONS {
        ui.text_disabled("A course has at most 64 sections.");
    }
}

fn selected_section(ui: &Ui, editor: &mut Editor) {
    let n = editor
        .sections
        .selected
        .min(editor.sections.doc.items().len() - 1);
    editor.sections.selected = n;
    ui.separator_with_text(format!("Section {}", n + 1));
    let finish = editor.sections.finish;
    let item = editor.sections.doc.items()[n].clone();
    let mut name = item.name.clone();
    ui.input_text("Name##selected", &mut name).build();
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "A name to tell the sections apart; it may be left empty.",
        );
    }
    if name != item.name {
        gesture(ui, editor);
        let result = editor
            .sections
            .doc
            .rename(finish, n, &name)
            .map(|()| String::new());
        said(editor, result);
    }
    if n > 0 {
        let mut start = item.start as i32;
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        ui.input_int("Starts at checkpoint##selected", &mut start);
        if ui.is_item_hovered() {
            super::hint::tip(ui, "The checkpoint of the route where this section begins.");
        }
        if start != item.start as i32 {
            gesture(ui, editor);
            let result = u32::try_from(start)
                .map_err(|_| "a checkpoint is not negative".to_owned())
                .and_then(|start| editor.sections.doc.set_start(finish, n, start))
                .map(|()| String::new());
            said(editor, result);
        }
        blend_controls(ui, editor, n, &item.blend);
        sky_and_look_remove(ui, editor, n);
    } else {
        ui.text_disabled(
            "The first section begins at checkpoint 0 and has nothing to change from.",
        );
        if (item.start != 0 || item.blend.is_some()) && ui.button("Begin it at checkpoint 0") {
            let result = editor
                .sections
                .doc
                .begin_at_start(finish)
                .map(|()| String::new());
            said(editor, result);
        }
        sky_and_look_remove(ui, editor, n);
    }
}

fn blend_controls(ui: &Ui, editor: &mut Editor, n: usize, blend: &Option<Blend>) {
    let finish = editor.sections.finish;
    let start = editor.sections.doc.items()[n].start;
    let most = editor.sections.doc.most_blend(n);
    let mut gradual = blend.is_some();
    if ui.checkbox("The look changes gradually", &mut gradual) {
        let result = if gradual {
            let over = u32::try_from(editor.sections.blend_over)
                .unwrap_or(0)
                .min(most);
            editor.sections.doc.set_blend(
                finish,
                n,
                Some(Blend {
                    from: start - over,
                    to: start,
                }),
            )
        } else {
            editor.sections.doc.set_blend(finish, n, None)
        }
        .map(|()| String::new());
        said(editor, result);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "On: the look eases in over some checkpoints before the section starts, instead of changing all at once.",
        );
    }
    if let Some(Blend { from, to }) = *blend {
        let shown = to.saturating_sub(from) as i32;
        let mut over = shown;
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        ui.input_int(
            "Checkpoints it takes (ends where the section starts)",
            &mut over,
        );
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "How many checkpoints before the section starts the change begins.",
            );
        }
        if over != shown && over >= 0 {
            gesture(ui, editor);
            editor.sections.blend_over = over;
            let over = (over as u32).min(most);
            let result = editor
                .sections
                .doc
                .set_blend(
                    finish,
                    n,
                    Some(Blend {
                        from: start - over,
                        to: start,
                    }),
                )
                .map(|()| String::new());
            said(editor, result);
        }
        ui.text_disabled(format!(
            "It begins at checkpoint {from} and is the section's own at {to} (at most {most} checkpoints here)."
        ));
    }
}

fn sky_and_look_remove(ui: &Ui, editor: &mut Editor, n: usize) {
    let finish = editor.sections.finish;
    let item = editor.sections.doc.items()[n].clone();
    let mut slot = item.sky_slot as i32;
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    ui.input_int("Sky (object slot)", &mut slot);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Which of the stage's object slots draws the sky in this section.",
        );
    }
    if slot != item.sky_slot as i32 {
        gesture(ui, editor);
        let result = u32::try_from(slot)
            .map_err(|_| "a slot is not negative".to_owned())
            .and_then(|slot| editor.sections.doc.set_sky(finish, n, slot))
            .map(|()| String::new());
        said(editor, result);
    }
    if let Some(prefs) = super::objects::stage_prefs(editor)
        && let Some(kind) = u8::try_from(item.sky_slot)
            .ok()
            .and_then(|s| prefs.slot_kind(s))
    {
        ui.text_disabled(format!("Slot {} holds object kind {kind}.", item.sky_slot));
    }
    ui.separator_with_text("Look");
    let labels: Vec<&str> = editor
        .sections
        .sources
        .iter()
        .map(|s| s.label.as_str())
        .collect();
    let mut chosen = editor
        .sections
        .section_source
        .min(labels.len().saturating_sub(1));
    if ui.combo_simple_string("Look to take", &mut chosen, &labels) {
        editor.sections.section_source = chosen;
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "Another look to copy into this section.");
    }
    ui.same_line();
    if ui.button("Take") {
        take_look(editor, n);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Copies the chosen look into this section; the sliders below then adjust it.",
        );
    }
    // The look as the section has it, adjusted by what the sliders say.
    let prefs = item
        .look
        .clone()
        .unwrap_or_else(|| editor.sections.own.clone());
    let mut change: Option<Change> = None;
    for (group, colours) in COLOURS.iter().enumerate() {
        let label = ["Dark colour", "Lit colour", "Fog colour"][group];
        let mut rgb: [f32; 3] = std::array::from_fn(|k| colours[k].get(&prefs) as f32 / 255.0);
        if ui.color_edit3(label, &mut rgb) {
            change = Some(Box::new(move |p: &mut [u8]| {
                for k in 0..3 {
                    colours[k].put(p, (rgb[k] * 255.0).round() as i32);
                }
            }));
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                [
                    "The colour the objects and the cars take in the shade.",
                    "The colour the objects and the cars take in the light.",
                    "The colour distant things fade into.",
                ][group],
            );
        }
    }
    for figure in &FIGURES {
        if let Some(value) = figure_slider(ui, &prefs, figure) {
            let figure = *figure;
            change = Some(Box::new(move |p: &mut [u8]| figure.put(p, value)));
        }
    }
    let mut snowing = snow(&prefs);
    if ui.checkbox(
        "Snow (rain when off; the weather sliders set how much)",
        &mut snowing,
    ) {
        change = Some(Box::new(move |p: &mut [u8]| set_snow(p, snowing)));
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Snow instead of rain. The weather sliders set how much falls.",
        );
    }
    let mut lights = cars_lights(&prefs);
    if ui.checkbox("The cars' lights are on", &mut lights) {
        change = Some(Box::new(move |p: &mut [u8]| set_cars_lights(p, lights)));
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "The cars drive with their lights on.");
    }
    let mut lamps_on = lamps(&prefs);
    if ui.checkbox("The lamps along the road are lit", &mut lamps_on) {
        change = Some(Box::new(move |p: &mut [u8]| set_lamps(p, lamps_on)));
    }
    if ui.is_item_hovered() {
        super::hint::tip(ui, "The lamps along the road are lit.");
    }
    ui.text_disabled(
        "As in the race, the light's level and strength light the objects and the cars (the ground keeps its own shading), and the sun turns the cars' shadows and the sun's glare.",
    );
    if let Some(change) = change {
        gesture(ui, editor);
        adjust_look(editor, n, change);
    }
    if n > 0 {
        ui.separator();
        if ui.button("Delete this section") {
            let result = editor
                .sections
                .doc
                .remove(finish, n)
                .map(|()| format!("section {} deleted", n + 1));
            editor.sections.selected = n - 1;
            said(editor, result);
        }
    }
}

/// Section `n` given the look chosen in "Look to take" (the stage's own: no look of its own).
fn take_look(editor: &mut Editor, n: usize) {
    let s = &mut editor.sections;
    let look = s
        .sources
        .get(s.section_source)
        .map(|src| src.prefs.clone())
        .filter(|prefs| *prefs != s.own);
    let result = s
        .doc
        .set_look(s.finish, n, look)
        .map(|()| "the look is taken".to_owned());
    said(editor, result);
}

/// Section `n`'s look changed by `change` (a step of undo, or part of the gesture going on).
fn adjust_look(editor: &mut Editor, n: usize, change: Change) {
    let s = &mut editor.sections;
    let result = s
        .doc
        .adjust(s.finish, n, &s.own, change)
        .map(|()| String::new());
    said(editor, result);
}

/// How far behind a checkpoint and how high the camera is put by `camera_behind`, in metres.
#[cfg(feature = "remote")]
const BEHIND: f64 = 14.0;
#[cfg(feature = "remote")]
const ABOVE: f64 = 4.0;

/// The camera put behind checkpoint `n`, looking along the route (the test driver's question):
/// where the checkpoint is, or why the camera was not moved.
#[cfg(feature = "remote")]
pub(super) fn camera_behind(editor: &mut Editor, n: u32) -> String {
    let unit = f64::from(rc2k_core::stage_edit::image::UNIT);
    let places = &editor.sections.places;
    let metres = |c: usize| places.get(c).map(|p| p.map(|v| f64::from(v) / unit));
    let (Some(at), Some(next)) = (
        metres(n as usize),
        metres(n as usize + 1).or_else(|| metres((n as usize).wrapping_sub(1))),
    ) else {
        return format!("no checkpoint {n} (the route has {})", places.len());
    };
    let forward = n as usize + 1 < places.len();
    let (mut dx, mut dz) = (next[0] - at[0], next[2] - at[2]);
    if !forward {
        (dx, dz) = (-dx, -dz);
    }
    let length = (dx * dx + dz * dz).sqrt().max(f64::EPSILON);
    let yaw = rc2k_core::math::portable::atan2(dx, dz).to_degrees();
    editor.views.leave();
    editor.camera.place = [
        at[0] - dx / length * BEHIND,
        at[1] + ABOVE,
        at[2] - dz / length * BEHIND,
    ];
    editor.camera.yaw = yaw.to_radians();
    editor.camera.pitch = (-10.0f64).to_radians();
    editor.map = None;
    format!("checkpoint {n} at {:.2} {:.2} {:.2}", at[0], at[1], at[2])
}

/// The sections held and where the camera is on the route, in words.
#[cfg(feature = "remote")]
pub(super) fn describe(editor: &Editor) -> String {
    let s = &editor.sections;
    let items: Vec<String> = s
        .doc
        .items()
        .iter()
        .enumerate()
        .map(|(n, i)| {
            format!(
                "{} start {} blend {} look {} sky {}",
                i.shown_name(n),
                i.start,
                i.blend
                    .map_or_else(|| "none".to_owned(), |b| format!("{}..{}", b.from, b.to)),
                if i.look.is_some() { "own" } else { "stage's" },
                i.sky_slot
            )
        })
        .collect();
    let selected = s.doc.items().get(s.selected).map(|i| {
        let prefs = i.look.as_deref().unwrap_or(&s.own);
        let figures: Vec<String> = FIGURES
            .iter()
            .map(|f| {
                format!(
                    "{} {}",
                    f.name.replace(' ', "").to_lowercase(),
                    f.get(prefs)
                )
            })
            .collect();
        format!(
            "selected {}: {} snow {} lights {} lamps {}",
            s.selected + 1,
            figures.join(" "),
            snow(prefs),
            cars_lights(prefs),
            lamps(prefs)
        )
    });
    format!(
        "{} sections [{}]; {}; camera at checkpoint {}; {} checkpoints; finish {}; view shows {}; unsaved {}",
        items.len(),
        items.join("; "),
        selected.unwrap_or_default(),
        s.here.map_or_else(|| "?".to_owned(), |c| c.to_string()),
        s.places.len(),
        s.finish,
        s.shown.word(),
        s.unsaved()
    )
}

/// The test driver's change of the sections, as the window makes it: `window on|off`, `select N`
/// (from 1), `show selected|camera|own` (the look the view is drawn in), `sources` (the looks to
/// take, numbered from 0), `take N` (look N taken for the selected section), `set FIGURE VALUE` (a
/// figure's name without spaces: `lightlevel`, `weathermost` ..), `colour dark|lit|fog R G B`,
/// `snow|lights|lamps on|off`. No words: the sections described.
#[cfg(feature = "remote")]
pub(super) fn remote(editor: &mut Editor, words: &[&str]) -> Result<String, String> {
    let number = |at: usize| -> Result<i32, String> {
        words
            .get(at)
            .and_then(|w| w.parse().ok())
            .ok_or_else(|| format!("a number expected after {}", words[at - 1]))
    };
    let on = |at: usize| match words.get(at).copied() {
        Some("on") => Ok(true),
        Some("off") => Ok(false),
        _ => Err("on or off expected".to_owned()),
    };
    let n = editor.sections.selected;
    let change: Change = match words.first().copied() {
        None => return Ok(describe(editor)),
        Some("window") => {
            editor.sections.open = on(1)?;
            return Ok(format!("the window is {}", words[1]));
        }
        Some("select") => {
            let k = usize::try_from(number(1)? - 1)
                .ok()
                .filter(|&k| k < editor.sections.doc.items().len())
                .ok_or("no such section")?;
            editor.sections.selected = k;
            return Ok(format!("section {} selected", k + 1));
        }
        Some("show") => {
            let word = words.get(1).copied().unwrap_or_default();
            editor.sections.shown = *Shown::ALL
                .iter()
                .find(|s| s.word() == word)
                .ok_or("selected, camera or own expected")?;
            return Ok(format!("the view shows {word}"));
        }
        Some("sources") => {
            let labels: Vec<String> = editor
                .sections
                .sources
                .iter()
                .enumerate()
                .map(|(k, s)| format!("{k} {}", s.label))
                .collect();
            return Ok(labels.join(" | "));
        }
        Some("take") => {
            let k = usize::try_from(number(1)?)
                .ok()
                .filter(|&k| k < editor.sections.sources.len())
                .ok_or("no such look")?;
            editor.sections.section_source = k;
            take_look(editor, n);
            return Ok(editor.message.clone());
        }
        Some("set") => {
            let name = words.get(1).ok_or("a figure's name expected")?;
            let figure = *FIGURES
                .iter()
                .find(|f| f.name.replace(' ', "").eq_ignore_ascii_case(name))
                .ok_or_else(|| format!("no figure {name}"))?;
            let value = number(2)?;
            Box::new(move |p: &mut [u8]| figure.put(p, value))
        }
        Some("colour") => {
            let group = ["dark", "lit", "fog"]
                .iter()
                .position(|g| Some(g) == words.get(1))
                .ok_or("dark, lit or fog expected")?;
            let rgb = [number(2)?, number(3)?, number(4)?];
            Box::new(move |p: &mut [u8]| {
                for (figure, value) in COLOURS[group].iter().zip(rgb) {
                    figure.put(p, value);
                }
            })
        }
        Some("snow") => {
            let on = on(1)?;
            Box::new(move |p: &mut [u8]| set_snow(p, on))
        }
        Some("lights") => {
            let on = on(1)?;
            Box::new(move |p: &mut [u8]| set_cars_lights(p, on))
        }
        Some("lamps") => {
            let on = on(1)?;
            Box::new(move |p: &mut [u8]| set_lamps(p, on))
        }
        Some(other) => return Err(format!("no sections command {other}")),
    };
    adjust_look(editor, n, change);
    Ok(format!("section {} changed: {}", n + 1, words.join(" ")))
}

#[cfg(all(test, debug_ui))]
mod tests {
    use super::*;
    use rc2k_core::stage_edit::sections::FIGURES;

    #[test]
    fn every_look_slider_has_a_tip() {
        for figure in &FIGURES {
            assert!(
                FIGURE_TIPS.iter().any(|(name, _)| *name == figure.name),
                "no tip for {}",
                figure.name
            );
        }
    }
}
