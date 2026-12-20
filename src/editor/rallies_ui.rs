//! The "Rallies" window (Windows group, a shelf button): the rallies of the mod the edits are saved
//! into. The rallies are listed, one is made (a name and an id) or opened, and an open rally shows
//! its stages (one to six) by the stages' names. The stage being edited goes into a slot with a button, any
//! other stage (the game's 36, the stages of the mod, those of the mods in force) is picked from a
//! filtered list, the slots are reordered by dragging one onto another or with the arrows, and each
//! slot's direction is set. Save writes `rallies/<id>.toml` in the mod; the file is first read back
//! by the game's own rally reader (`rc2k_core::stage_edit::rally_draft`), so a rally the game would
//! refuse is never written, and the reader's reason is shown.

use super::foreign_mod::{Resume, held_back};
use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{DragDropTargetFlags, StyleColor, Ui};
use rc2k_core::mods::id::{ContentId, ModId};
use rc2k_core::mods::rally::ArcadeLevel;
use rc2k_core::mods::rally::{Direction, ENDING, Place, Rally, STAGES};
use rc2k_core::stage_edit::rally_draft::{
    Draft, filter, game_stages, label, new_rally_problem, suggest_id, suggest_name,
};
use std::time::{Duration, Instant};

/// The colour of a reason the rally cannot be saved.
const PROBLEM: [f32; 4] = [1.0, 0.45, 0.4, 1.0];
/// The colour of the slot that takes the next stage picked.
const TARGET: [f32; 4] = [0.35, 0.55, 0.85, 1.0];
/// The name of the drag a slot starts.
const DRAG: &str = "rally_slot";
/// How often the mod's files are read again while the window is open.
const REREAD: Duration = Duration::from_millis(1500);
/// The share of the window's width a slot's name takes; its buttons are in the rest.
const LABEL_SHARE: f32 = 0.55;
/// The lines under the pick list: the problem, the buttons.
const LINES_BELOW: f32 = 5.0;
/// The fewest lines the pick list shows.
const LEAST_LIST_LINES: f32 = 5.0;
/// The most characters of a typed name or filter.
const MOST_TEXT: usize = 64;

/// A rally of the mod as the list shows it.
struct Row {
    id: String,
    /// The rally, or why the file is not one.
    parsed: Result<Rally, String>,
}

/// The rally being worked on.
struct Open {
    draft: Draft,
    /// The rally is in the mod already (its id is not changed).
    existed: bool,
    /// What was last saved or read: the rally is changed when the draft differs.
    saved: Draft,
    /// The arcade level's fields as typed (rivals, pace of the first, pace of the last, clock).
    arcade_text: [String; 4],
}

/// What a question put to the player is about, resumed when it is answered yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Pending {
    Save,
    Delete(String),
}

/// What the window keeps between frames.
#[derive(Default)]
pub struct State {
    pub open: bool,
    /// The mod whose files were read, and when.
    read: Option<(String, Instant)>,
    rows: Vec<Row>,
    /// The stages in the mod's folder: name and display name.
    own: Vec<(String, String)>,
    /// The stages in the mod's folder whose manifest could not be read: name and the reason.
    own_unread: Vec<(String, String)>,
    draft: Option<Open>,
    new_name: String,
    /// The suggestion last put into the name box: the box still holding it was not typed in.
    name_suggested: String,
    new_id: String,
    id_typed: bool,
    filter: String,
    /// The slot a picked stage goes into.
    slot: usize,
    /// The save or delete held back by the question about a mod the editor did not make.
    pub(super) pending: Option<Pending>,
    delete_ask: Option<String>,
}

/// The shelf button and the command: the window opened or closed.
pub(super) fn toggle(editor: &mut Editor) {
    editor.rallies.open = !editor.rallies.open;
}

/// Reads the mod's files again: the rallies and the stages of the mod.
fn reread(editor: &mut Editor) {
    let mod_id = editor.mod_id.clone();
    let Ok(id) = ModId::new(&mod_id) else {
        editor.rallies.rows.clear();
        editor.rallies.own.clear();
        editor.rallies.own_unread.clear();
        editor.rallies.read = Some((mod_id, Instant::now()));
        return;
    };
    editor.rallies.rows = super::save::read_rally_files(&mod_id)
        .into_iter()
        .map(|(rally, text)| Row {
            parsed: text.and_then(|text| Rally::parse(&id, &rally, &text)),
            id: rally,
        })
        .collect();
    let (own, unread): (Vec<_>, Vec<_>) = super::save::read_own_stages(&mod_id)
        .into_iter()
        .partition(|(_, shown)| shown.is_ok());
    editor.rallies.own = own
        .into_iter()
        .filter_map(|(name, shown)| Some((name, shown.ok()?)))
        .collect();
    editor.rallies.own_unread = unread
        .into_iter()
        .filter_map(|(name, why)| Some((name, why.err()?)))
        .collect();
    editor.rallies.read = Some((mod_id, Instant::now()));
}

/// The files are read when the window is first drawn, when the mod named changed, and now and then.
fn keep_read(editor: &mut Editor) {
    let stale = match &editor.rallies.read {
        Some((id, at)) => *id != editor.mod_id || at.elapsed() > REREAD,
        None => true,
    };
    if stale {
        let changed = editor
            .rallies
            .read
            .as_ref()
            .is_some_and(|(id, _)| *id != editor.mod_id);
        reread(editor);
        if changed {
            editor.rallies.draft = None;
        }
    }
}

/// A stage a list offers.
struct Candidate {
    place: Place,
    label: String,
}

/// What the stages are called, and which stages of mods exist.
struct Stages {
    mod_id: ModId,
    /// The display names of the stages of mods: this mod's own folder, then the mods in force.
    named: Vec<(ContentId, String)>,
}

impl Stages {
    fn of(editor: &Editor, mod_id: ModId) -> Stages {
        let mut named: Vec<(ContentId, String)> = editor
            .rallies
            .own
            .iter()
            .filter_map(|(name, shown)| {
                Some((ContentId::new(mod_id.clone(), name).ok()?, shown.clone()))
            })
            .collect();
        for stage in crate::mods::stages() {
            if !named.iter().any(|(id, _)| *id == stage.content_id) {
                named.push((stage.content_id, stage.def.name));
            }
        }
        Stages { mod_id, named }
    }

    fn label(&self, place: &Place) -> String {
        label(place, &self.mod_id, |id| {
            self.named
                .iter()
                .find(|(named, _)| named == id)
                .map(|(_, shown)| shown.clone())
        })
    }

    /// The game's stages, then the stages of mods.
    fn candidates(&self) -> Vec<Candidate> {
        let mut all: Vec<Candidate> = game_stages()
            .into_iter()
            .map(|(place, label)| Candidate { place, label })
            .collect();
        for (id, _) in &self.named {
            let place = Place::Mod(id.clone());
            all.push(Candidate {
                label: self.label(&place),
                place,
            });
        }
        all
    }

    /// The stages a rally of the mod may name.
    fn held(&self) -> Vec<ContentId> {
        self.named.iter().map(|(id, _)| id.clone()).collect()
    }
}

/// The stage being edited, as a stage of a rally: it must be one of the mod's own.
fn this_stage(editor: &Editor, mod_id: &ModId) -> Option<Place> {
    let Target::Stage(target) = &editor.target else {
        return None;
    };
    Some(Place::Mod(
        ContentId::new(mod_id.clone(), &target.name).ok()?,
    ))
}

/// The window's body.
pub(super) fn body(ui: &Ui, editor: &mut Editor) {
    keep_read(editor);
    ui.text(format!("Mod: {}", editor.mod_id));
    if matches!(editor.target, Target::Program) {
        ui.text_wrapped(
            "A course a mod's program builds has no rallies of its own: open a stage to make one.",
        );
        return;
    }
    let Ok(mod_id) = ModId::new(&editor.mod_id) else {
        ui.text_colored(PROBLEM, "the Mod field is not a mod's name");
        return;
    };
    ui.text_disabled("Saved into the mod named in the shelf's Mod box.");
    for (name, why) in &editor.rallies.own_unread {
        ui.text_colored(
            PROBLEM,
            format!("the stage {name} is left out of the list: {why}"),
        );
    }
    ui.separator();
    if editor.rallies.draft.is_some() {
        rally(ui, editor, mod_id);
    } else {
        list(ui, editor, &mod_id);
    }
    delete_question(ui, editor);
}

/// The rallies of the mod, and the form for a new one.
fn list(ui: &Ui, editor: &mut Editor, mod_id: &ModId) {
    if editor.rallies.rows.is_empty() {
        ui.text_disabled("The mod has no rallies yet.");
    }
    let mut opening = None;
    for (n, row) in editor.rallies.rows.iter().enumerate() {
        let _id = ui.push_id(n as i32);
        match &row.parsed {
            Ok(rally) => {
                let editable = Draft::from_rally(rally).is_ok();
                let text = format!("{}  ({}{ENDING})", rally.name, row.id);
                if ui.selectable(&text) && editable {
                    opening = Some(rally.clone());
                }
                if !editable && ui.is_item_hovered() {
                    super::hint::tip(
                        ui,
                        "a rally built by a course program (or of drives): it is not changed here",
                    );
                }
            }
            Err(why) => {
                ui.text_colored(PROBLEM, format!("{}{ENDING}: not a rally", row.id));
                if ui.is_item_hovered() {
                    super::hint::tip(ui, why);
                }
            }
        }
    }
    if let Some(rally) = opening
        && let Ok(draft) = Draft::from_rally(&rally)
    {
        editor.rallies.slot = 0;
        editor.rallies.filter.clear();
        editor.rallies.draft = Some(Open {
            saved: draft.clone(),
            arcade_text: draft.arcade.fields(),
            draft,
            existed: true,
        });
    }
    ui.separator();
    ui.text("New rally");
    suggest_new_name(editor);
    ui.set_next_item_width(ui.content_region_avail()[0]);
    if ui
        .input_text("##rally_name", &mut editor.rallies.new_name)
        .hint("name the stage choice shows")
        .build()
        && !editor.rallies.id_typed
    {
        editor.rallies.new_id = suggest_id(&editor.rallies.new_name);
    }
    ui.set_next_item_width(ui.content_region_avail()[0]);
    if ui
        .input_text("##rally_id", &mut editor.rallies.new_id)
        .hint("id (the file's name)")
        .build()
    {
        editor.rallies.id_typed = true;
    }
    let taken: Vec<String> = editor.rallies.rows.iter().map(|r| r.id.clone()).collect();
    let problem = new_rally_problem(&editor.rallies.new_id, &editor.rallies.new_name, &taken);
    // Nothing typed yet is no fault to write in red: the greyed button says what is missing.
    if let Some(why) = problem
        .as_ref()
        .filter(|_| !editor.rallies.new_name.trim().is_empty())
    {
        ui.text_colored(PROBLEM, why);
    }
    // The stage being edited starts the new rally in its first slot; a rally is never made
    // and left unsaved, so the one button makes it and saves it when the rally can be saved.
    let this = this_stage(editor, mod_id);
    let this_held = this.as_ref().is_some_and(|this| {
        Stages::of(editor, mod_id.clone())
            .held()
            .iter()
            .any(|id| Place::Mod(id.clone()) == *this)
    });
    let go = super::greyed::unless(ui, problem.as_deref(), || {
        ui.button_with_size(
            if this_held {
                "Make and save the rally"
            } else {
                "Make the rally"
            },
            [ui.content_region_avail()[0], 0.0],
        )
    });
    if go {
        let mut draft = Draft::new(&editor.rallies.new_id, editor.rallies.new_name.trim());
        // The stage being edited is the rally's first, once the mod holds it.
        if this_held && let Some(this) = this {
            draft.push(this);
        }
        editor.rallies.slot = draft.filled().min(STAGES - 1);
        editor.rallies.filter.clear();
        editor.rallies.draft = Some(Open {
            saved: Draft::new("", ""),
            draft,
            existed: false,
            arcade_text: Default::default(),
        });
        editor.rallies.new_name.clear();
        editor.rallies.name_suggested = suggested_name(editor);
        editor.rallies.new_id.clear();
        editor.rallies.id_typed = false;
        if this_held {
            save_now_or_ask(editor);
        }
    }
}

/// The name suggested for a new rally: from the stage being edited.
fn suggested_name(editor: &Editor) -> String {
    match &editor.target {
        Target::Stage(target) => suggest_name(&target.display),
        _ => String::new(),
    }
}

/// Puts the suggested name into the New rally box when the box was not typed in (it is empty at
/// the start, or still holds the last suggestion), and the id with it unless the id was typed.
fn suggest_new_name(editor: &mut Editor) {
    let suggestion = suggested_name(editor);
    let state = &mut editor.rallies;
    if suggestion == state.name_suggested || state.new_name != state.name_suggested {
        return;
    }
    state.new_name = suggestion.clone();
    state.name_suggested = suggestion;
    if !state.id_typed {
        state.new_id = suggest_id(&state.new_name);
    }
}

/// What a slot's buttons asked for.
enum Act {
    Up(usize),
    Down(usize),
    Clear(usize),
    Reverse(usize),
    Swap(usize, usize),
    Pick(usize),
}

/// The open rally: name, its stages (up to six, one row more adds one), the pick list and the buttons.
fn rally(ui: &Ui, editor: &mut Editor, mod_id: ModId) {
    let stages = Stages::of(editor, mod_id.clone());
    let candidates = stages.candidates();
    let this = this_stage(editor, &mod_id);
    let wide = ui.content_region_avail()[0];
    let Some(open) = editor.rallies.draft.as_mut() else {
        return;
    };
    if ui.button("< Rallies") {
        editor.rallies.draft = None;
        return;
    }
    ui.same_line();
    ui.text(format!("{ENDING_PREFIX}{}{ENDING}", open.draft.id));
    ui.set_next_item_width(wide);
    ui.input_text("##open_name", &mut open.draft.name)
        .hint("name")
        .build();
    // The arcade level's rivals and clock: blank is the game's level of the rally of the first
    // stage, and the game's clock.
    ui.text_disabled(
        "Arcade level (blank: the game's level of the first stage's rally, the game's clock)",
    );
    let size = ui.current_font_size();
    for (k, (label, hint)) in [
        ("Rivals##arcade_rivals", "1 to 89"),
        ("Pace of the first##arcade_first", "0.6 to 1"),
        ("Pace of the last##arcade_last", "0.6 to 1"),
        ("Clock##arcade_clock", "0.25 to 2"),
    ]
    .into_iter()
    .enumerate()
    {
        ui.set_next_item_width(size * 6.0);
        ui.input_text(label, &mut open.arcade_text[k])
            .hint(hint)
            .build();
        open.arcade_text[k].truncate(8);
    }
    let arcade_problem = match ArcadeLevel::from_fields(&open.arcade_text) {
        Ok(now) => {
            open.draft.arcade = now;
            None
        }
        Err(why) => Some(why),
    };
    if let Some(why) = &arcade_problem {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(PROBLEM, why);
    }
    ui.separator();
    let mut act = None;
    // The stages, and one row more, to add a stage at the end, while there is room.
    let rows = (open.draft.filled() + 1).min(STAGES);
    let mut selected = editor.rallies.slot.min(rows - 1);
    for n in 0..rows {
        let _id = ui.push_id(n as i32);
        let stage = open.draft.slots.get(n).cloned();
        let text = match &stage {
            Some(s) => format!("{}  {}", n + 1, stages.label(&s.place)),
            None => format!("{}  (add a stage)", n + 1),
        };
        let tint = (n == selected).then(|| ui.push_style_color(StyleColor::Text, TARGET));
        if ui
            .selectable_config(&text)
            .selected(n == selected)
            .size([wide * LABEL_SHARE, 0.0])
            .build()
        {
            act = Some(Act::Pick(n));
        }
        drop(tint);
        if let Some(source) = ui.drag_drop_source_config(DRAG).begin_payload(n) {
            ui.text(&text);
            drop(source);
        }
        if let Some(target) = ui.drag_drop_target()
            && let Some(Ok(dropped)) =
                target.accept_payload::<usize, _>(DRAG, DragDropTargetFlags::NONE)
            && dropped.delivery
        {
            act = Some(Act::Swap(dropped.data, n));
        }
        if let Some(stage) = &stage {
            ui.same_line();
            if ui.small_button("up") {
                act = Some(Act::Up(n));
            }
            ui.same_line();
            if ui.small_button("down") {
                act = Some(Act::Down(n));
            }
            ui.same_line();
            let way = match stage.direction {
                Direction::Forward => "forward",
                Direction::Reverse => "reverse",
            };
            if ui.small_button(way) {
                act = Some(Act::Reverse(n));
            }
            ui.same_line();
            if ui.small_button("remove") {
                act = Some(Act::Clear(n));
            }
        }
    }
    ui.text_disabled("Drag a slot onto another to swap; click a slot to fill it.");
    match act {
        Some(Act::Pick(n)) => selected = n,
        Some(Act::Up(n)) => {
            if let Some(to) = open.draft.up(n) {
                selected = to;
            }
        }
        Some(Act::Down(n)) => {
            if let Some(to) = open.draft.down(n) {
                selected = to;
            }
        }
        Some(Act::Clear(n)) => {
            open.draft.remove(n);
            selected = n;
        }
        Some(Act::Reverse(n)) => {
            let now = open.draft.slots.get(n).map(|s| s.direction);
            open.draft.set_direction(
                n,
                if now == Some(Direction::Reverse) {
                    Direction::Forward
                } else {
                    Direction::Reverse
                },
            );
        }
        Some(Act::Swap(a, b)) => {
            open.draft.swap(a, b);
            selected = b;
        }
        None => {}
    }
    editor.rallies.slot = selected;
    // The stage being edited, and the pick list.
    ui.separator();
    ui.text(format!("Stage for slot {}", selected + 1));
    let mut put: Option<Place> = None;
    if let Some(this) = &this {
        let saved = stages
            .held()
            .iter()
            .any(|id| Place::Mod(id.clone()) == *this);
        let why = (!saved).then_some("save the stage first: a rally names stages the mod holds");
        let shown = format!("Add this stage ({})", stages.label(this));
        if super::greyed::unless(ui, why, || ui.button_with_size(&shown, [wide, 0.0])) {
            put = Some(this.clone());
        }
    }
    ui.set_next_item_width(wide);
    ui.input_text("##rally_filter", &mut editor.rallies.filter)
        .hint("filter the stages")
        .build();
    editor.rallies.filter.truncate(MOST_TEXT);
    let labels: Vec<&str> = candidates.iter().map(|c| c.label.as_str()).collect();
    let shown = filter(&editor.rallies.filter, &labels);
    let line = ui.text_line_height_with_spacing();
    ui.child_window("##rally_stages")
        .size([
            0.0,
            (ui.content_region_avail()[1] - line * LINES_BELOW).max(line * LEAST_LIST_LINES),
        ])
        .border(true)
        .build(ui, || {
            for &n in &shown {
                let _id = ui.push_id(n as i32);
                if ui.selectable(&candidates[n].label) {
                    put = Some(candidates[n].place.clone());
                }
            }
            if shown.is_empty() {
                ui.text_disabled("No stage matches.");
            }
        });
    if let Some(place) = put {
        // The stage goes into the chosen slot, or at the end from the row that adds; the next
        // pick then adds another.
        if let Some(took) = open.draft.set(selected, place) {
            editor.rallies.slot = if open.draft.has_room() {
                open.draft.filled()
            } else {
                took
            };
        }
    }
    ui.separator();
    let held = stages.held();
    let checked = match arcade_problem {
        Some(why) => Err(why),
        None => open.draft.file(&mod_id, &held),
    };
    if let Err(why) = &checked {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(PROBLEM, format!("not savable: {why}"));
    } else if open.draft == open.saved {
        ui.text_disabled("saved as it is");
    }
    let (existed, id) = (open.existed, open.draft.id.clone());
    let save = super::greyed::unless(ui, checked.as_ref().err().map(String::as_str), || {
        ui.button("Save the rally")
    });
    if existed {
        ui.same_line();
        if ui.button("Delete the rally") {
            editor.rallies.delete_ask = Some(id);
        }
    }
    if save {
        save_now_or_ask(editor);
    }
}

/// Names the file in the heading.
const ENDING_PREFIX: &str = "rallies/";

/// A save, or the question about a mod the editor did not make first.
fn save_now_or_ask(editor: &mut Editor) {
    editor.rallies.pending = Some(Pending::Save);
    if held_back(editor, Resume::Rally) {
        return;
    }
    run_pending(editor);
}

/// The save or delete that waited for the question (or did not need it) carried out.
pub(super) fn run_pending(editor: &mut Editor) {
    let Some(pending) = editor.rallies.pending.take() else {
        return;
    };
    let Ok(mod_id) = ModId::new(&editor.mod_id) else {
        editor.refuse("the Mod field is not a mod's name");
        return;
    };
    match pending {
        Pending::Save => {
            let stages = Stages::of(editor, mod_id.clone());
            let Some(open) = editor.rallies.draft.as_mut() else {
                return;
            };
            let done = open
                .draft
                .file(&mod_id, &stages.held())
                .and_then(|text| super::save::save_rally(&editor.mod_id, &open.draft.id, &text));
            match done {
                Ok(line) => {
                    open.saved = open.draft.clone();
                    open.existed = true;
                    editor.message =
                        format!("{line}; {}", super::foreign_mod::line(&editor.mod_id));
                    crate::program_log::log(&format!("editor: {}", editor.message));
                    reread(editor);
                }
                Err(why) => editor.refuse(format!("rally not saved: {why}")),
            }
        }
        Pending::Delete(id) => match super::save::delete_rally(&editor.mod_id, &id) {
            Ok(line) => {
                editor.message = line;
                editor.rallies.draft = None;
                reread(editor);
            }
            Err(why) => editor.refuse(format!("rally not deleted: {why}")),
        },
    }
}

/// The question before a rally is deleted.
fn delete_question(ui: &Ui, editor: &mut Editor) {
    const TITLE: &str = "Delete the rally?";
    let Some(id) = editor.rallies.delete_ask.clone() else {
        return;
    };
    if !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let mut answer = None;
    ui.modal_popup(TITLE, || {
        ui.text(format!(
            "Delete rallies/{id}{ENDING} from mods/{}?",
            editor.mod_id
        ));
        if ui.button("Delete") {
            answer = Some(true);
        }
        ui.same_line();
        if ui.button("Cancel") {
            answer = Some(false);
        }
        if answer.is_some() {
            ui.close_current_popup();
        }
    });
    match answer {
        Some(true) => {
            editor.rallies.delete_ask = None;
            editor.rallies.pending = Some(Pending::Delete(id));
            if !held_back(editor, Resume::Rally) {
                run_pending(editor);
            }
        }
        Some(false) => editor.rallies.delete_ask = None,
        None => {}
    }
}
