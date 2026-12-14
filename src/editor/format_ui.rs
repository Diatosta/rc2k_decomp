//! The "Format" line under the Save button: which course format a save writes now (the game's own
//! unless something in the stage needs the extended one), and what needs it.

use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::{TreeNodeFlags, Ui};
use rc2k_core::stage_edit::format_reasons::{self, Reason};

/// What the cached reasons were worked out from: the course's revision and the sizes of what the
/// extras and the lines add (the extras change without a face changing).
type Key = (u32, [usize; 5]);

/// The reasons last worked out.
#[derive(Default)]
pub(super) struct Cache(Option<(Key, Vec<Reason>)>);

/// The reasons the stage as it is now needs the extended format, worked out again only when the
/// course or what it carries changed. `None` for a course a mod's program builds (the program writes
/// it).
fn reasons(editor: &mut Editor) -> Option<&[Reason]> {
    if matches!(editor.target, Target::Program) {
        return None;
    }
    let extras = editor.extras_with_numbers();
    let named = editor.session.list().textures_named_by_lines();
    let key: Key = (
        editor.course_revision,
        [
            extras.textures.len(),
            extras.object_slots.len(),
            extras.skins.len(),
            named,
            editor.session.list().removed.len(),
        ],
    );
    if editor
        .format_cache
        .0
        .as_ref()
        .is_none_or(|(k, _)| *k != key)
    {
        let removed = &editor.session.list().removed;
        let found = format_reasons::of(
            &editor.image,
            |n, _| !removed.contains_key(&(n as u32)),
            &extras,
            named,
        );
        editor.format_cache.0 = Some((key, found));
    }
    editor.format_cache.0.as_ref().map(|(_, r)| r.as_slice())
}

/// The format line, and under it (folded) what needs the extended format.
pub(super) fn line(ui: &Ui, editor: &mut Editor) {
    let Some(found) = reasons(editor) else { return };
    let found = found.to_vec();
    let summary = format_reasons::summary(&found);
    if found.is_empty() {
        ui.text_disabled(&summary);
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Saving writes the game's own course format: nothing in this stage needs the extended one.",
            );
        }
        return;
    }
    let label = format!("{summary}###format");
    if !ui.collapsing_header(&label, TreeNodeFlags::empty()) {
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "Open it to see what needs the extended course format and what to do to save in the game's own.",
            );
        }
        return;
    }
    let mut show = None;
    for (n, reason) in found.iter().enumerate() {
        let _id = ui.push_id(n as i32);
        {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text(reason.words());
            ui.text_disabled(format!("To drop it: {}", reason.to_drop()));
        }
        if !reason.faces.is_empty() && ui.button("Show it") {
            show = Some(reason.faces.clone());
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                format!(
                    "Selects the {} face(s) and brings the camera to the first",
                    reason.faces.len()
                ),
            );
        }
    }
    if let Some(faces) = show {
        show_faces(editor, &faces);
    }
}

/// The faces selected and the camera put before the first.
fn show_faces(editor: &mut Editor, faces: &[u32]) {
    let Some(&first) = faces.first() else { return };
    editor.selected = faces.iter().copied().collect();
    editor.sync_corners();
    super::run::look_at_face(editor, first);
    editor.message = format!("{} face(s) that need the extended format", faces.len());
}
