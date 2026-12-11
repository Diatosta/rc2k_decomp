//! Giving looks to faces: the one place where a picture, a whole look (the eyedropper's) or a step
//! of light is put on a list of faces. Ctrl+T, the eyedropper's clicks and paint mode's strokes all
//! come here, so a course a mod's mode builds is changed through the mode's own entries in every
//! case, and each gift is one step to undo.

use super::panel::{looks_to_change_in, said};
use super::state::{Editor, Mode};
use rc2k_core::stage_edit::dropper::{Parts, Taken};
use rc2k_core::stage_edit::image::is_drawn;
use rc2k_core::stage_edit::light::{LightEdit, corner_lights};
use rc2k_core::stage_edit::look::{corner_points, lights_of};
use rc2k_program::editor::calls::{HostEditIn, NO_ORDER, PlacedFace};
use rc2k_program::editor::mode::HostEdits;

/// What is given.
#[derive(Clone, Copy, Debug)]
pub(super) enum Gift {
    /// A texture of the course's table as the faces' own picture.
    Picture(u16),
    /// The parts of a taken look.
    Look(Taken, Parts),
    /// The light of the faces' corners set or stepped (up positive), in every face that uses them.
    Light(LightEdit),
}

/// Gives `gift` to `faces` (those that are drawn faces that are there), as one step. False, with
/// the reason in the editor's message, when nothing was given.
pub(super) fn give(editor: &mut Editor, faces: &[u32], gift: Gift) -> bool {
    let faces = looks_to_change_in(editor, faces);
    if faces.is_empty() {
        editor.refuse("not changed: no drawn face to change");
        return false;
    }
    match gift {
        Gift::Picture(texture) => picture(editor, &faces, texture),
        Gift::Look(taken, parts) => look(editor, &faces, &taken, parts),
        Gift::Light(edit) => light(editor, &faces, edit),
    }
}

/// The texture `texture` as the faces' first picture (a picture over theirs stays).
fn picture(editor: &mut Editor, faces: &[u32], texture: u16) -> bool {
    if editor.mode_takes(HostEdits::TEXTURE) {
        let Some(kind) = editor.texture_kind(usize::from(texture)) else {
            editor.refuse(format!("not changed: the course has no texture {texture}"));
            return false;
        };
        editor.ask_mode(HostEditIn::Texture {
            texture,
            kind,
            faces: faces.to_vec(),
        });
        return true;
    }
    if editor.program_looks_refused("a picture cannot be given to faces in this course") {
        return false;
    }
    match editor
        .session
        .change_looks(&mut editor.image, faces, |l| l.with_first_texture(texture))
    {
        Ok(changed) => {
            said(editor, Some(changed), "");
            true
        }
        Err(why) => {
            editor.message = format!("not changed: {why}");
            false
        }
    }
}

/// The parts `parts` of the taken look; the looks and the lights go in one step.
fn look(editor: &mut Editor, faces: &[u32], taken: &Taken, parts: Parts) -> bool {
    if parts.is_empty() {
        editor.refuse("not changed: no part of the look is ticked to give");
        return false;
    }
    if parts == Parts::PICTURE_ONLY {
        return picture(editor, faces, taken.look.texture);
    }
    if editor.program.is_some() {
        return look_in_mode(editor, faces, taken, parts);
    }
    let mut looks = Vec::new();
    let mut lights = Vec::new();
    for &face in faces {
        let bytes = &editor.image.faces[face as usize];
        looks.push((
            face,
            taken.given(rc2k_core::stage_edit::look::Look::of(bytes), parts),
        ));
        lights.push((face, taken.lights_given(lights_of(bytes), parts)));
    }
    // A face whose look stays is left to the session's own "nothing changes" for that part.
    looks.retain(|&(face, new)| {
        new != rc2k_core::stage_edit::look::Look::of(&editor.image.faces[face as usize])
    });
    lights.retain(|&(face, new)| new != lights_of(&editor.image.faces[face as usize]));
    match editor
        .session
        .give_looks_and_lights(&mut editor.image, &looks, &lights)
    {
        Ok(changed) => {
            said(editor, Some(changed), "");
            true
        }
        Err(why) => {
            editor.message = format!("not changed: {why}");
            false
        }
    }
}

/// The look in a course a mod's mode builds: the picture (with the way it lies, when that is
/// given) and the switches are entries of the mode's document; the light is set at the corners of
/// the faces, which end up selected, as the Light section would set it.
fn look_in_mode(editor: &mut Editor, faces: &[u32], taken: &Taken, parts: Parts) -> bool {
    let wants_edits = (parts.picture, parts.switches);
    if parts.lay && !parts.picture {
        editor.refuse(
            "not changed: in a course a mod's mode builds the way a picture lies is given with the picture",
        );
        return false;
    }
    if parts.picture {
        let texture = taken.look.texture;
        let Some(kind) = editor.texture_kind(usize::from(texture)) else {
            editor.refuse(format!("not changed: the course has no texture {texture}"));
            return false;
        };
        if !editor.mode_takes(HostEdits::TEXTURE) {
            editor.program_looks_refused("a picture cannot be given to faces in this course");
            return false;
        }
        if parts.lay {
            let order = taken.look.kind & 7;
            editor.ask_mode(HostEditIn::Placed {
                kind,
                record: None,
                faces: faces
                    .iter()
                    .map(|&face| PlacedFace {
                        face,
                        order,
                        second_order: NO_ORDER,
                    })
                    .collect(),
            });
        } else {
            editor.ask_mode(HostEditIn::Texture {
                texture,
                kind,
                faces: faces.to_vec(),
            });
        }
    }
    if parts.switches {
        if !editor.mode_takes(HostEdits::SWITCHES) {
            editor.program_looks_refused("the switches of faces cannot be changed in this course");
            return false;
        }
        let set = taken.look.switches;
        editor.ask_mode(HostEditIn::Switches {
            set,
            clear: !set,
            faces: faces.to_vec(),
        });
    }
    if parts.light {
        if !editor.mode_takes(HostEdits::LIGHT) {
            editor.program_looks_refused("the corner lights of this course cannot be changed here");
            return false;
        }
        light_corners(editor, faces, taken.lights);
    }
    editor.message =
        "the look is given (the mode's document keeps it; the course is built again)".to_owned();
    wants_edits.0 || wants_edits.1 || parts.light
}

/// The most faces one request for the mode's entries names (the mode answers for this many).
const MOST_ASKED: usize = 96;

/// The mode asked to give the faces' corners the lights `lights` (one for each corner of a face,
/// as taken), in its own entries.
fn light_corners(editor: &mut Editor, faces: &[u32], lights: [u8; 4]) {
    for chunk in faces.chunks(MOST_ASKED) {
        editor.ask_mode(HostEditIn::LightCorners {
            lights,
            faces: chunk.to_vec(),
        });
    }
}

/// The most faces the mode's light command takes picked at once.
const MOST_PICKED: usize = 12;

/// The faces picked and the mode asked to light their corners.
fn ask_light(editor: &mut Editor, faces: Vec<u32>, edit: LightEdit) {
    editor.mode = Mode::Faces;
    editor.selected = faces.into_iter().collect();
    super::mod_overlays::note_selection(editor);
    editor.ask_mode(match edit {
        LightEdit::Set(value) => HostEditIn::LightTo(value),
        LightEdit::Step(by) => HostEditIn::LightStep(by),
    });
}

/// The next dozen faces of a light gift the mode has not yet been asked for, once the mode has
/// answered the one before (called every frame).
pub(super) fn next_light_chunk(editor: &mut Editor) {
    if editor.paint.pending_light.is_empty()
        || !editor.modes.requests.is_empty()
        || editor.settling.is_some()
        || !super::program::course_is_current(editor)
    {
        return;
    }
    let Some((faces, edit)) = editor.paint.pending_light.pop_front() else {
        return;
    };
    ask_light(editor, faces, edit);
}

/// The light of the corners of `faces` set or stepped, in every face that uses them.
fn light(editor: &mut Editor, faces: &[u32], edit: LightEdit) -> bool {
    if let (LightEdit::Set(value), true) = (edit, editor.mode_takes(HostEdits::LIGHT)) {
        light_corners(editor, faces, [value; 4]);
        return true;
    }
    if editor.mode_takes(HostEdits::LIGHT) {
        // The mode lights the corners of the faces picked, a dozen at most: a longer list goes in
        // dozens, one after the other (`next_light_chunk`), each a step of the mode's document.
        let mut chunks = faces.chunks(MOST_PICKED).map(<[u32]>::to_vec);
        let first = chunks.next().unwrap_or_default();
        editor.paint.pending_light = chunks.map(|c| (c, edit)).collect();
        ask_light(editor, first, edit);
        return true;
    }
    if editor.program_looks_refused("the corner lights of this course cannot be changed here") {
        return false;
    }
    let mut points: Vec<u32> = Vec::new();
    let mut seen: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for &face in faces {
        let bytes = &editor.image.faces[face as usize];
        if is_drawn(bytes) {
            for p in corner_points(bytes) {
                if seen.insert(p) {
                    points.push(p);
                }
            }
        }
    }
    let lights = corner_lights(
        &editor.image,
        &editor.users,
        &points,
        |f| !editor.session.is_removed(f),
        edit,
    );
    if lights.is_empty() {
        editor.message = "nothing to change: the corners have that light".to_owned();
        return false;
    }
    match editor.session.set_lights(&mut editor.image, &lights) {
        Ok(changed) => {
            said(editor, Some(changed), "");
            true
        }
        Err(why) => {
            editor.message = format!("not changed: {why}");
            false
        }
    }
}
