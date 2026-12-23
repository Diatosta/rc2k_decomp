//! The models of the objects standing on the course, by the slot of the stage's table each stands
//! as: what a click meets an object on (its model as it stands: turned, leant, sized) and what the
//! outline of the object under the cursor draws. A kind's model is read from the game's files the
//! first time the course has one of it (the Objects window's list is not needed).

use super::state::Editor;
use crate::programs::game_files::GameFiles;
use rc2k_core::programs::host::Files;
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::stage_edit::image::FaceBytes;
use rc2k_core::stage_edit::look::is_object;
use rc2k_core::stage_edit::objects::{Facing, Model, model_file};
use rc2k_core::stage_edit::pick::{Hit, Ray, pick_models};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// The models of the objects on the course.
#[derive(Default)]
pub struct ObjectShapes {
    /// The course's revision the slots were found for, and whether the kinds' records were read
    /// then (their materials say which models turn to the view).
    revision: Option<(u32, bool)>,
    /// The model of each slot that holds a kind whose model was read, and how a race turns it.
    by_slot: HashMap<u8, (Arc<Model>, Facing)>,
    /// The models read, by kind (`None`: the game's files give none the editor can read).
    models: HashMap<u32, Option<Arc<Model>>>,
}

impl ObjectShapes {
    /// The model the object `face` (a marker) stands as, if it is known, and how a race turns it.
    pub fn model_of(&self, face: &FaceBytes) -> Option<(&Model, Facing)> {
        self.by_slot
            .get(&face[1])
            .map(|(m, facing)| (&**m, *facing))
    }
}

/// The slots' models found again when the course changed (a model read once is kept).
pub(super) fn refresh(editor: &mut Editor) {
    let revision = (editor.course_revision, editor.kind_props.tried());
    if editor.object_shapes.revision == Some(revision) {
        return;
    }
    editor.object_shapes.revision = Some(revision);
    editor.object_shapes.by_slot.clear();
    let Some(prefs) = super::objects::stage_prefs(editor) else {
        return;
    };
    let slots: BTreeSet<u8> = editor
        .image
        .faces
        .iter()
        .filter(|f| is_object(f))
        .map(|f| f[1])
        .collect();
    let kinds = &editor.kind_props;
    let shapes = &mut editor.object_shapes;
    for slot in slots {
        let Some(kind) = prefs.slot_kind(slot).filter(|&k| k != 0) else {
            continue;
        };
        let model = shapes.models.entry(kind).or_insert_with(|| read(kind));
        if let Some(model) = model {
            let facing = kinds
                .material(kind)
                .map_or(Facing::Stance, Facing::of_material);
            shapes.by_slot.insert(slot, (Arc::clone(model), facing));
        }
    }
}

/// The model of object kind `kind` from the game's files (or a mod's), told in the log when it
/// cannot be read: such an object is then met by its marker's small sphere.
fn read(kind: u32) -> Option<Arc<Model>> {
    let key = model_file(kind);
    let read = GameFiles
        .load(&key, MAX_FILE_BYTES)
        .map_err(|e| format!("{e:?}"))
        .and_then(|file| Model::parse(&file, kind).map_err(|e| e.0));
    match read {
        Ok(model) => Some(Arc::new(model)),
        Err(why) => {
            crate::program_log::log(&format!(
                "editor: object {kind}'s model ({key}) cannot be read for picking: {why}"
            ));
            None
        }
    }
}

/// The faces `ray` meets that the editor lets a click pick, nearest first: an object on its model.
pub(super) fn pick_pickable(editor: &mut Editor, ray: &Ray) -> Vec<Hit> {
    refresh(editor);
    let editor = &*editor;
    pick_models(
        &editor.image,
        ray,
        |f| editor.pickable(f),
        |face| editor.object_shapes.model_of(face),
    )
}
