//! The record properties of an object kind in the Item panel: what the kind does when a car hits
//! it (`hit`, `reach`), the sound of the touch and the distance it is drawn to (the rules and names
//! are `rc2k_core::scene::kind_props`).
//!
//! The kinds of the game are shown and cannot be changed here: their records belong to the game's
//! files. A model a mod adds is edited in place when the mod is a folder (its `assets.toml` is
//! written when the player saves; an archive is read only). Each change is one step to undo, and the
//! race uses the new values when the mods are read again, at the editor's close.

use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};
use rc2k_core::mods::added::{ModelAsset, PLAIN};
use rc2k_core::scene::kind_props::{Hit, Overrides, Props, SOUNDS, reaches_of};
use rc2k_core::scene::kind_records::KindRecords;
use std::collections::BTreeMap;

/// The colour of a note about what cannot be changed.
const NOTE: [f32; 4] = [1.0, 0.8, 0.4, 0.95];
/// The file of a mod the properties are written into.
const FILE: &str = rc2k_core::mods::added::FILE;

/// One change to a model's named properties.
struct Step {
    /// How many steps the stage's edits had when it was made: it is the newest step while the
    /// stage has this many again (the stage's own newer steps are undone first).
    at: usize,
    id: String,
    before: Overrides,
    after: Overrides,
}

/// The editor's hold on the kinds' records and on the changes made to the added models'.
#[derive(Default)]
pub struct State {
    /// The game's records, read once the race is up.
    records: Option<KindRecords>,
    /// The named properties each added model has now (only those that were looked at or changed).
    now: BTreeMap<String, Overrides>,
    /// What the files hold of them.
    saved: BTreeMap<String, Overrides>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Why the records could not be read, once they were tried.
    unread: Option<String>,
}

impl State {
    /// Whether a change is not written to its file yet.
    pub fn unsaved(&self) -> bool {
        self.now
            .iter()
            .any(|(id, now)| self.saved.get(id) != Some(now))
    }

    /// Whether the newest step made is a property step (the stage has as many steps as it had then).
    pub fn can_undo(&self, stage_steps: usize) -> bool {
        self.undo.last().is_some_and(|s| s.at == stage_steps)
    }

    /// Whether the step undone last is a property step that is next to be done again.
    pub fn can_redo(&self, stage_steps: usize) -> bool {
        self.redo.last().is_some_and(|s| s.at == stage_steps)
    }

    /// A stage step made after property steps were undone ends their redo.
    fn forget_stale_redo(&mut self, stage_steps: usize) {
        if self.redo.last().is_some_and(|s| s.at < stage_steps) {
            self.redo.clear();
        }
    }

    fn declared(&mut self, model: &ModelAsset) -> Overrides {
        *self.now.entry(model.id.clone()).or_insert_with(|| {
            self.saved.insert(model.id.clone(), model.props);
            model.props
        })
    }

    fn change(&mut self, model: &ModelAsset, after: Overrides, stage_steps: usize) {
        let before = self.declared(model);
        if before == after {
            return;
        }
        self.now.insert(model.id.clone(), after);
        self.undo.push(Step {
            at: stage_steps,
            id: model.id.clone(),
            before,
            after,
        });
        self.redo.clear();
    }

    /// The newest step taken back (or done again); its model's id.
    fn step(&mut self, redo: bool) -> Option<String> {
        let step = if redo {
            self.redo.pop()?
        } else {
            self.undo.pop()?
        };
        self.now
            .insert(step.id.clone(), if redo { step.after } else { step.before });
        let id = step.id.clone();
        if redo {
            self.undo.push(step);
        } else {
            self.redo.push(step);
        }
        Some(id)
    }
}

/// Undo or redo of the properties, when theirs is the newest step. True: it was.
pub(super) fn undo_props(editor: &mut Editor, redo: bool) -> bool {
    let steps = editor.session.steps();
    editor.kind_props.forget_stale_redo(steps);
    let ready = if redo {
        editor.kind_props.can_redo(steps)
    } else {
        editor.kind_props.can_undo(steps)
    };
    if !ready {
        return false;
    }
    let done = editor.kind_props.step(redo);
    let changed = done.is_some();
    if let Some(id) = done {
        editor.message = format!(
            "{id}: properties {}",
            if redo { "done again" } else { "taken back" }
        );
    }
    changed
}

/// The game's records, read the first time they are asked for (the race's files).
pub(super) fn sync(
    race: &crate::race::owner::Race,
    scene: &crate::scene::owner::Scene,
    editor: &mut Editor,
) {
    // Looked at each frame, so that a stage step made after property steps were undone is seen.
    let steps = editor.session.steps();
    editor.kind_props.forget_stale_redo(steps);
    if editor.kind_props.records.is_some() || editor.kind_props.unread.is_some() {
        return;
    }
    match crate::scene::read_kind_records::read_kind_records(race, scene) {
        Ok(records) => editor.kind_props.records = Some(records),
        Err(why) => {
            let line = format!("the kinds' records could not be read: {why:?}");
            crate::program_log::log(&format!("editor: {line}"));
            editor.kind_props.unread = Some(line);
        }
    }
}

/// The kind the panel shows the properties of: the object the New object tool has chosen or the
/// first object selected on the course.
fn shown_kind(editor: &Editor) -> Option<u32> {
    if editor.tool == Tool::Object {
        return editor.objects.kind;
    }
    let first = *super::panel::selected_objects(editor).first()?;
    let prefs = super::objects::stage_prefs(editor)?;
    prefs
        .slot_kind(editor.image.faces.get(first as usize)?[1])
        .filter(|&k| k != 0)
}

/// The properties a record gives before the named ones of a model are laid over it: the record of
/// the kind it behaves like, or the plain default. `unnamed` as `Props::of` has it.
fn base_of(records: &KindRecords, model: &ModelAsset) -> Option<(Props, Option<u8>)> {
    match model.behaves_like {
        Some(like) => Props::of(records.record(like as usize).ok()?).ok(),
        None => Some((PLAIN, None)),
    }
}

/// The overrides that make `wanted` of `base`: each property that differs is named.
fn overrides_for(base: Props, wanted: Props) -> Overrides {
    Overrides {
        hit: (wanted.hit != base.hit).then_some(wanted.hit),
        reach: (wanted.reach != base.reach).then_some(wanted.reach),
        sound: (wanted.sound != base.sound).then_some(wanted.sound),
        fades_at: (wanted.fades_at != base.fades_at).then_some(wanted.fades_at),
    }
}

/// The section of the Item panel: the properties of the kind in hand.
pub(super) fn section(ui: &Ui, editor: &mut Editor) {
    let Some(kind) = shown_kind(editor) else {
        return;
    };
    if !ui.collapsing_header("Object properties", TreeNodeFlags::DEFAULT_OPEN) {
        return;
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    let assets = crate::mods::assets();
    let model = assets.models.iter().find(|m| m.kind == kind);
    // (what the model or kind starts from, the contact kind the game gives no name)
    let start = editor
        .kind_props
        .records
        .as_ref()
        .and_then(|records| match model {
            Some(m) => base_of(records, m),
            None => Props::of(records.record(kind as usize).ok()?).ok(),
        });
    let Some((base, unnamed)) = start else {
        match &editor.kind_props.unread {
            Some(why) => ui.text_colored(NOTE, why),
            None => ui.text_disabled("The kinds' records are not read yet."),
        }
        return;
    };
    let props = match model {
        Some(m) => match editor.kind_props.declared(m).apply(base) {
            Ok(props) => props,
            Err(why) => {
                ui.text_colored(NOTE, format!("{FILE}: {why}"));
                return;
            }
        },
        None => base,
    };
    let shown = Some((props, base, unnamed));
    let Some((props, base, unnamed)) = shown else {
        ui.text_colored(NOTE, "This kind's record cannot be read.");
        return;
    };
    let writable = model.is_some_and(|m| mod_is_folder(&m.mod_id.to_string()));
    match model {
        Some(m) => ui.text(format!("{} ({})", m.title, m.id)),
        None => ui.text(format!("Object {kind} of the game")),
    }
    if let Some(byte) = unnamed {
        ui.text_colored(
            NOTE,
            format!("Its record's contact kind {byte} has no name here; it is shown as `none`."),
        );
    }
    let mut next = props;
    {
        let _off = ui.begin_disabled_with_cond(!writable);
        let mut at = Hit::ALL.iter().position(|&h| h == props.hit).unwrap_or(0);
        if ui.combo_simple_string("Hit##props", &mut at, &Hit::ALL.map(Hit::name)) {
            next.hit = Hit::ALL[at];
            // The reach the new response has none of is changed to the one it has.
            if let Some(&fit) = reaches_of(next.hit)
                .last()
                .filter(|_| !reaches_of(next.hit).contains(&next.reach))
            {
                next.reach = fit;
            }
        }
        let reaches = reaches_of(props.hit);
        let mut at = reaches.iter().position(|&r| r == props.reach).unwrap_or(0);
        let names: Vec<&str> = reaches.iter().map(|r| r.name()).collect();
        let only_one = reaches.len() < 2;
        {
            let _one = ui.begin_disabled_with_cond(only_one);
            if ui.combo_simple_string("Reach##props", &mut at, &names) {
                next.reach = reaches[at];
            }
        }
        let mut sound = i32::from(props.sound);
        ui.set_next_item_width(ui.current_font_size() * 8.0);
        if ui.input_int("Sound (0 to 11)##props", &mut sound) {
            next.sound = sound.clamp(0, i32::from(SOUNDS) - 1) as u8;
        }
        let mut fades = i32::from(props.fades_at);
        ui.set_next_item_width(ui.current_font_size() * 8.0);
        if ui.input_int("Drawn to (units, 0 = always)##props", &mut fades) {
            next.fades_at = fades.clamp(0, i32::from(u16::MAX)) as u16;
        }
    }
    ui.text_disabled(format!("Hit: {}.", props.hit.describe()));
    ui.text_disabled(format!("Reach: {}.", props.reach.describe()));
    match model {
        Some(m) if writable => {
            if next != props {
                let after = overrides_for(base, next);
                let steps = editor.session.steps();
                editor.kind_props.change(m, after, steps);
            }
            ui.text_disabled(format!(
                "Written into {FILE} of the mod {} when saved (Ctrl+S); the race uses it once the editor is closed.",
                m.mod_id
            ));
        }
        Some(m) => {
            ui.text_colored(
                NOTE,
                format!(
                    "The mod {} is an archive: its properties are read, not written. Unpack it into a folder of mods to change them.",
                    m.mod_id
                ),
            );
        }
        None => {
            ui.text_colored(
                NOTE,
                "These belong to the game: they are shown, not changed. A model of a mod can take this kind's record (behaves_like) and change what it names.",
            );
        }
    }
}

fn mod_is_folder(mod_id: &str) -> bool {
    super::save::mods_root().is_ok_and(|root| root.join(mod_id).join("mod.toml").is_file())
}

/// The changed models' properties written into their mods' files: the line to add to the saved
/// message (none when nothing was changed).
pub(super) fn save(editor: &mut Editor) -> Option<String> {
    let state = &mut editor.kind_props;
    let changed: Vec<String> = state
        .now
        .iter()
        .filter(|(id, now)| state.saved.get(*id) != Some(now))
        .map(|(id, _)| id.clone())
        .collect();
    if changed.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for id in changed {
        let wanted = state.now[&id];
        let result = write_model(&id, &wanted);
        match result {
            Ok(()) => {
                state.saved.insert(id.clone(), wanted);
                lines.push(format!("properties of {id} saved"));
            }
            Err(why) => lines.push(format!("properties of {id} not saved: {why}")),
        }
    }
    Some(lines.join("; "))
}

/// `text` written as the file `path`: first beside it and then moved into its place, so a failed
/// save never leaves half a file, and nothing else is left in the mod's folder.
fn write_beside(path: &std::path::Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let temporary = path.with_file_name(name);
    std::fs::write(&temporary, text).map_err(fail)?;
    std::fs::rename(&temporary, path).map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        fail(e)
    })
}

fn write_model(id: &str, wanted: &Overrides) -> Result<(), String> {
    let (mod_id, name) = id.split_once('/').ok_or("an id without a slash")?;
    let opened = super::save::open_mod(mod_id)?;
    let path = opened.folder.join(FILE);
    // Measured before it is read: the file is the mod author's.
    let most = rc2k_core::mods::MOST_TEXT_BYTES as u64;
    let text = super::save::read_text_limited(&path, most)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let written = rc2k_core::mods::added::set_model_props(&text, name, wanted)?;
    write_beside(&path, &written)?;
    super::save::set_wrote();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::scene::kind_props::Reach;

    #[test]
    fn a_property_is_named_only_when_it_differs_from_the_base() {
        let base = Props {
            hit: Hit::Shakes,
            reach: Reach::Outline,
            sound: 2,
            fades_at: 0,
        };
        let wanted = Props {
            hit: Hit::Falls,
            reach: Reach::Centre,
            ..base
        };
        let named = overrides_for(base, wanted);
        assert_eq!(named.sound, None);
        assert_eq!(named.apply(base).unwrap(), wanted);
        assert!(overrides_for(base, base).is_empty());
    }

    fn model() -> ModelAsset {
        ModelAsset {
            id: "m/a".into(),
            mod_id: rc2k_core::mods::id::ModId::new("m").unwrap(),
            title: String::new(),
            kind: 800,
            file: String::new(),
            pictures: Vec::new(),
            behaves_like: None,
            props: Overrides::default(),
        }
    }

    fn named(hit: Hit) -> Overrides {
        Overrides {
            hit: Some(hit),
            ..Default::default()
        }
    }

    #[test]
    fn property_steps_and_stage_steps_undo_and_redo_in_the_order_made() {
        let m = model();
        let mut s = State::default();
        // Stage step 1, property step, stage step 2.
        s.change(&m, named(Hit::Solid), 1);
        assert!(s.can_undo(1) && !s.can_undo(2));
        // The stage step 2 is the newest: the caller undoes it (steps 1), then the property.
        assert!(s.can_undo(1));
        assert_eq!(s.step(false).as_deref(), Some("m/a"));
        assert_eq!(s.now["m/a"], Overrides::default());
        // Redo: the property step is next once the stage is back at 1.
        assert!(s.can_redo(1) && !s.can_redo(0));
        assert_eq!(s.step(true).as_deref(), Some("m/a"));
        assert_eq!(s.now["m/a"], named(Hit::Solid));
        // A property step made after an undone one ends its redo.
        s.step(false);
        s.change(&m, named(Hit::Falls), 1);
        assert!(!s.can_redo(1));
        // A stage step made while a property step was undone: its redo is forgotten.
        s.step(false);
        assert!(s.can_redo(1));
        s.forget_stale_redo(2);
        assert!(!s.can_redo(1));
    }
}
