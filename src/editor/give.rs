//! Giving looks to faces: the one place where a picture, a whole look (the eyedropper's) or a step
//! of light is put on a list of faces. Ctrl+T, the eyedropper's clicks and paint mode's strokes all
//! come here, so a course a mod's mode builds is changed through the mode's own entries in every
//! case, and each gift is one step to undo.

use super::panel::{looks_to_change_in, said};
use super::state::Target;
use super::state::{Editor, Mode};
use rc2k_core::race::extended_course::OVER_PICTURE;
use rc2k_core::stage_edit::dropper::{CornersGift, OverGift, Parts, Taken};
use rc2k_core::stage_edit::image::is_drawn;
use rc2k_core::stage_edit::light::{LightEdit, corner_lights};
use rc2k_core::stage_edit::look::{Look, corner_points, lights_of};
use rc2k_core::stage_edit::over::opacity_of;
use rc2k_core::stage_edit::placement::record_hex;
use rc2k_core::stage_edit::session::GivenLook;
use rc2k_program::editor::calls::{HostEditIn, NO_ORDER, PlacedFace};
use rc2k_program::editor::mode::HostEdits;

/// What is given.
#[derive(Clone, Debug)]
pub(super) enum Gift {
    /// A texture of the course's table as the faces' own picture.
    Picture(u16),
    /// The parts of a taken look (boxed: it carries a texture record).
    Look(Box<Taken>, Parts),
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

/// The look of face `face` of the course as it is edited, with its picture's texture entry's own
/// record (its repeat and mirror) when the entry has one; `None` for a face that is not drawn.
pub(super) fn taken_of(editor: &Editor, face: u32) -> Option<Taken> {
    let taken = Taken::of(&editor.image, face)?;
    let record = editor
        .texture_entries()
        .nth(usize::from(taken.look.texture))
        .and_then(|(_, record)| record);
    Some(taken.with_record(record))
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

/// The parts `parts` of the taken look; the looks, the lights, the opacities of the pictures over
/// and the faces' own picture corners go in one step.
fn look(editor: &mut Editor, faces: &[u32], taken: &Taken, parts: Parts) -> bool {
    if parts.is_empty() {
        editor.refuse("not changed: no part of the look is ticked to give");
        return false;
    }
    // A mode gives an entry's own record only with the picture laid: Ctrl+T's plain picture is
    // the texture's place otherwise.
    if parts == Parts::PICTURE_ONLY && (editor.program.is_none() || taken.record.is_none()) {
        return picture(editor, faces, taken.look.texture);
    }
    if editor.program.is_some() {
        return look_in_mode(editor, faces, taken, parts);
    }
    let given = match given_look(editor, faces, taken, parts) {
        Ok(given) => given,
        Err(why) => {
            editor.refuse(format!("not changed: {why}"));
            return false;
        }
    };
    match editor.session.give_look(&mut editor.image, &given) {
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

/// What giving `parts` of `taken` to `faces` changes in a course the editor keeps (not a mode's).
/// Refused: own picture corners given to a game stage's own face, which its edit list cannot
/// keep.
fn given_look(
    editor: &Editor,
    faces: &[u32],
    taken: &Taken,
    parts: Parts,
) -> Result<GivenLook, String> {
    let mut given = GivenLook::default();
    let corners = taken.corners_given(parts);
    for &face in faces {
        let bytes = &editor.image.faces[face as usize];
        let (before, lights) = (Look::of(bytes), lights_of(bytes));
        let after = taken.given(before, parts);
        // A face whose look stays is left to the session's own "nothing changes" for that part.
        if after != before {
            given.looks.push((face, after));
        }
        let lit = taken.lights_given(lights, parts);
        if lit != lights {
            given.lights.push((face, lit));
        }
        if let Some(opacity) = taken.opacity_given(after, parts)
            && opacity != opacity_of(bytes)
        {
            given.opacities.push((face, opacity));
        }
        for (gift, key) in corners.iter().zip([face, face | OVER_PICTURE]) {
            if let CornersGift::Become(now) = *gift
                && editor.image.pictures.get(&key).copied() != now
            {
                if matches!(editor.target, Target::Edits) && !editor.session.is_added_face(face) {
                    return Err(format!(
                        "face {face} is the stage's own, and an edit list keeps no picture corners of a stage's own face (the taken face has its own): untick the lay, or give it to faces added"
                    ));
                }
                given.pictures.push((key, now));
            }
        }
    }
    Ok(given)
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
                editor.message = format!(
                    "the look is given (the mode's document keeps it; the course is built again){}",
                    if corners_not_given(editor, faces, taken, parts) {
                        "; the faces' own picture corners are not given: a mode's document has no entry for them"
                    } else {
                        ""
                    }
                );
            }
            given
        }
        Err(why) => {
            editor.refuse(format!("not changed: {why}"));
            false
        }
    }
}

/// Whether giving `parts` of `taken` would change a face's own picture corners (the taken face's
/// given, or a face's own taken away), which a mode's document has no entry for.
fn corners_not_given(editor: &Editor, faces: &[u32], taken: &Taken, parts: Parts) -> bool {
    let corners = taken.corners_given(parts);
    faces.iter().any(|&face| {
        corners
            .iter()
            .zip([face, face | OVER_PICTURE])
            .any(|(gift, key)| {
                matches!(*gift, CornersGift::Become(now) if editor.image.pictures.get(&key).copied() != now)
            })
    })
}

/// The mode's edits that give `parts` of the look `taken` to `faces`, in the order the document
/// is to apply them (the picture over before the picture, whose entry also lays the picture over;
/// the opacity of the picture over after both, as a picture over put on a face that showed none
/// shows whole). A texture entry with a record of its own (its repeat and mirror) is given by its
/// record. Refused, with the reason: a part the mode does not take, or a picture the course's
/// table has no kind for.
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
        let record = taken.record.as_ref().map(record_hex);
        if parts.lay || record.is_some() {
            // Without the lay, an entry's own record is given with the faces' orders as they are.
            let (order, second_order) = if parts.lay {
                (taken.look.kind & 7, second_order)
            } else {
                (NO_ORDER, NO_ORDER)
            };
            edits.push(HostEditIn::Placed {
                kind,
                record,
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
    // The faces that have a picture over after the gift take its opacity, corner for corner.
    let opaque: Vec<u32> = faces
        .iter()
        .copied()
        .filter(|&face| {
            let before = Look::of(&editor.image.faces[face as usize]);
            taken
                .opacity_given(taken.given(before, parts), parts)
                .is_some()
        })
        .collect();
    if !opaque.is_empty() {
        if !editor.mode_takes(HostEdits::OVER) {
            return Err(refused(
                "the opacity of the picture over the faces' own cannot be changed in this course",
            ));
        }
        edits.push(HostEditIn::OverCorners {
            opacity: taken.opacity,
            faces: opaque,
        });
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
