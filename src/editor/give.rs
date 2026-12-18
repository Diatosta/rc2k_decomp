//! Giving looks to faces: the one place where a picture, a whole look (the eyedropper's) or a step
//! of light is put on a list of faces. Ctrl+T, the eyedropper's clicks and paint mode's strokes all
//! come here, so a course a mod's mode builds is changed through the mode's own entries in every
//! case, and each gift is one step to undo.

use super::panel::{looks_to_change_in, said};
use super::state::{Editor, Mode};
use rc2k_core::stage_edit::dropper::{OverGift, Parts, Taken};
use rc2k_core::stage_edit::image::is_drawn;
use rc2k_core::stage_edit::light::{LightEdit, corner_lights};
use rc2k_core::stage_edit::look::{Look, corner_points, lights_of};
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
        looks.push((face, taken.given(Look::of(bytes), parts)));
        lights.push((face, taken.lights_given(lights_of(bytes), parts)));
    }
    // A face whose look stays is left to the session's own "nothing changes" for that part.
    looks.retain(|&(face, new)| new != Look::of(&editor.image.faces[face as usize]));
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

/// The look in a course a mod's mode builds: the picture (with the way it lies and the picture
/// over it, when the lay is given too), the switches and the corners' lights are entries of the
/// mode's document, asked of it as one step: all of them, or none when the mode refuses one (the
/// reason is said).
fn look_in_mode(editor: &mut Editor, faces: &[u32], taken: &Taken, parts: Parts) -> bool {
    match edits_in_mode(editor, faces, taken, parts) {
        Ok(edits) => {
            let given = super::host_edits::ask_as_one_step(editor, "look given", edits);
            if given {
                editor.message =
                    "the look is given (the mode's document keeps it; the course is built again)"
                        .to_owned();
            }
            given
        }
        Err(why) => {
            editor.refuse(format!("not changed: {why}"));
            false
        }
    }
}

/// The mode's edits that give `parts` of the look `taken` to `faces`, in the order the document
/// is to apply them (the picture over before the picture, whose entry also lays the picture over).
/// Refused, with the reason: a part the mode does not take, or a picture the course's table has
/// no kind for.
fn edits_in_mode(
    editor: &Editor,
    faces: &[u32],
    taken: &Taken,
    parts: Parts,
) -> Result<Vec<HostEditIn>, String> {
    let refused = |what: &str| {
        let mod_id = editor.program.as_ref().map_or("", |p| p.mod_id.as_str());
        format!("this course is built by a mod's program ({mod_id}); {what}")
    };
    let kind_of = |texture: u16| {
        editor
            .texture_kind(usize::from(texture))
            .ok_or_else(|| format!("the course has no texture {texture}"))
    };
    let mut edits = Vec::new();
    if parts.lay && !parts.picture {
        return Err(
            "in a course a mod's mode builds the way a picture lies is given with the picture"
                .to_owned(),
        );
    }
    if parts.picture {
        if !editor.mode_takes(HostEdits::TEXTURE) {
            return Err(refused("a picture cannot be given to faces in this course"));
        }
        let kind = kind_of(taken.look.texture)?;
        let over = taken.over_given(parts);
        // The faces whose picture over changes: all of them when one is given, those that have
        // one when it is taken off.
        let over_faces: Vec<u32> = match over {
            OverGift::Stays => Vec::new(),
            OverGift::Given { .. } => faces.to_vec(),
            OverGift::TakenOff => faces
                .iter()
                .copied()
                .filter(|&face| Look::of(&editor.image.faces[face as usize]).second_texture != 0)
                .collect(),
        };
        if !over_faces.is_empty() && !editor.mode_takes(HostEdits::OVER) {
            return Err(refused(
                "the picture over the faces' own cannot be changed in this course",
            ));
        }
        let second_order = match over {
            OverGift::Given { texture, order } => {
                edits.push(HostEditIn::OverTexture {
                    texture,
                    kind: kind_of(texture)?,
                    faces: over_faces,
                });
                order
            }
            OverGift::TakenOff if !over_faces.is_empty() => {
                edits.push(HostEditIn::OverRemove { faces: over_faces });
                NO_ORDER
            }
            OverGift::TakenOff | OverGift::Stays => NO_ORDER,
        };
        if parts.lay {
            let order = taken.look.kind & 7;
            edits.push(HostEditIn::Placed {
                kind,
                record: None,
                faces: faces
                    .iter()
                    .map(|&face| PlacedFace {
                        face,
                        order,
                        second_order,
                    })
                    .collect(),
            });
        } else {
            edits.push(HostEditIn::Texture {
                texture: taken.look.texture,
                kind,
                faces: faces.to_vec(),
            });
        }
    }
    if parts.switches {
        if !editor.mode_takes(HostEdits::SWITCHES) {
            return Err(refused(
                "the switches of faces cannot be changed in this course",
            ));
        }
        let set = taken.look.switches;
        edits.push(HostEditIn::Switches {
            set,
            clear: !set,
            faces: faces.to_vec(),
        });
    }
    if parts.light {
        if !editor.mode_takes(HostEdits::LIGHT) {
            return Err(refused(
                "the corner lights of this course cannot be changed here",
            ));
        }
        edits.push(light_corners_edit(faces, taken.lights));
    }
    Ok(edits)
}

/// The edit that gives the faces' corners the lights `lights` (one for each corner of a face, as
/// taken), in the mode's own entries: all the faces in one request, one step of its document.
fn light_corners_edit(faces: &[u32], lights: [u8; 4]) -> HostEditIn {
    HostEditIn::LightCorners {
        lights,
        faces: faces.to_vec(),
    }
}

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

/// The light of the corners of `faces` set or stepped, in every face that uses them.
fn light(editor: &mut Editor, faces: &[u32], edit: LightEdit) -> bool {
    if let (LightEdit::Set(value), true) = (edit, editor.mode_takes(HostEdits::LIGHT)) {
        editor.ask_mode(light_corners_edit(faces, [value; 4]));
        return true;
    }
    if editor.mode_takes(HostEdits::LIGHT) {
        // The mode lights the corners of the faces picked, all of them in one step of its
        // document.
        ask_light(editor, faces.to_vec(), edit);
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
