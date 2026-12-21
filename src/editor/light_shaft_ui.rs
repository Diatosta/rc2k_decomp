//! The Face tool's "Light shaft" preset: the selected faces become light shafts (the game's "god
//! rays"): no picture of their own, an additive texture over them that fades from the foot, not driven
//! on, the picture laid with its streaks along the face's height. The rules are in
//! `rc2k_core::stage_edit::light_shaft`.

use super::panel::{looks_to_change, said};
use super::state::Editor;
use rc2k_core::stage_edit::light_shaft::{DrawKind, SHAFT_KIND, shaft_of};
use rc2k_core::stage_edit::look::{Look, corner_points};
use rc2k_program::editor::calls::{HostEditIn, LookedFace, MOST_LOOKED};
use rc2k_program::editor::mode::HostEdits;

/// What the picture over a shaft is to be.
enum Picture {
    /// This texture of the stage's table.
    Slot(u16),
    /// The stage's table lacks it: the texture of a game stage that is to be added to it first.
    Add { course: u32, texture: u32 },
}

/// The texture the shafts take: the one chosen in the browser when its record adds light, else the
/// game's shaft texture (in the table, or added to it from a stage that has it), else why not.
fn picture(editor: &Editor) -> Result<Picture, String> {
    let table = editor.texture_table();
    let adds = |texture: u16| {
        let id = super::browser::id_of_texture(editor, &table, texture)?;
        (super::browser::draw_of(editor, &id)? == DrawKind::Added).then_some(texture)
    };
    if let Some(chosen) = editor.chosen_texture.and_then(adds) {
        return Ok(Picture::Slot(chosen));
    }
    if let Some(at) = table.iter().skip(1).position(|&k| k == SHAFT_KIND) {
        return Ok(Picture::Slot((at + 1) as u16));
    }
    match super::browser::game_place_of(editor, SHAFT_KIND) {
        Some(place) => Ok(Picture::Add {
            course: place.course,
            texture: place.texture,
        }),
        None => Err(
            "no texture that adds light is chosen, and the game's light shaft texture (kind 11776, picture 736) is not in the stage's table or in any stage the game has: choose one from the list \"Default: Light (added)\" first"
                .to_owned(),
        ),
    }
}

/// The selected faces made light shafts, in one undo step. A texture the stage's table lacks is added
/// first (the next frame) and the shafts are made then.
pub(super) fn make(editor: &mut Editor) {
    let faces = looks_to_change(editor);
    if faces.is_empty() {
        editor.message = "select a drawn face first".to_owned();
        return;
    }
    let by_mode = editor.mode_takes(HostEdits::LOOKS);
    if !by_mode && editor.program_looks_refused("a light shaft cannot be made in this course") {
        return;
    }
    let texture = match picture(editor) {
        Ok(Picture::Slot(texture)) => texture,
        Ok(Picture::Add { .. }) if by_mode => {
            // The course's table is the program's: the mode adds the shaft texture to it by an
            // entry, and the shafts are made once the course built again has it.
            if !editor.mode_takes(HostEdits::TEXTURE) {
                editor.refuse(
                    "not changed: the course's table has no light shaft texture, and the mode open \
                     cannot add one",
                );
                return;
            }
            editor.ask_mode(HostEditIn::TextureAdd {
                kind: SHAFT_KIND,
                record: None,
            });
            editor.shaft_after_build = true;
            editor.message = "adding the light shaft texture to the course's table (the course is \
                              built again; the shafts are made then)"
                .to_owned();
            return;
        }
        Ok(Picture::Add { course, texture }) => {
            editor.add_texture = Some((course, texture));
            editor.shaft_after_add = true;
            editor.message = "adding the light shaft texture to the stage's table".to_owned();
            return;
        }
        Err(why) => {
            editor.refuse(format!("not changed: {why}"));
            return;
        }
    };
    let mut made = Vec::new();
    for &face in &faces {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            continue;
        };
        let ids = corner_points(bytes);
        if ids[3] == ids[2] {
            editor.refuse(format!(
                "not changed: face {face} is a triangle; a light shaft needs a face of four corners"
            ));
            return;
        }
        let corners = ids.map(|p| editor.image.points.get(p as usize).copied());
        let [Some(a), Some(b), Some(c), Some(d)] = corners else {
            continue;
        };
        match shaft_of(Look::of(bytes), [a, b, c, d], texture) {
            Some((look, opacity)) => made.push((face, look, opacity)),
            None => {
                editor.refuse(format!(
                    "not changed: face {face} has no height (a light shaft rises from its foot to its top)"
                ));
                return;
            }
        }
    }
    if by_mode {
        ask_looks(editor, &made, texture);
        return;
    }
    let did = editor
        .session
        .give_looks_and_opacities(&mut editor.image, &made);
    match did {
        Ok(changed) => {
            said(editor, Some(changed), "");
            editor.message = format!(
                "{} made a light shaft (texture {texture} over it, fading from the foot)",
                super::words::count(made.len(), "face")
            );
        }
        Err(why) => editor.message = format!("not changed: {why}"),
    }
}

/// The shafts `made` (each face with its look and opacities) asked of the open mode as one step: its
/// program makes entries of them. The textures go by their kinds, which another build keeps.
fn ask_looks(editor: &mut Editor, made: &[(u32, Look, [u8; 4])], texture: u16) {
    if made.len() > MOST_LOOKED {
        editor.refuse(format!(
            "not changed: {MOST_LOOKED} faces at most are made light shafts at once"
        ));
        return;
    }
    let kind_of = |slot: u16| match slot {
        0 => Some(0),
        _ => editor.texture_kind(usize::from(slot)),
    };
    let mut faces = Vec::with_capacity(made.len());
    for &(face, look, opacity) in made {
        let (Some(own), Some(over)) = (kind_of(look.texture), kind_of(look.second_texture)) else {
            editor.refuse(format!(
                "not changed: a texture face {face} is to have is not in the course's table"
            ));
            return;
        };
        faces.push(LookedFace {
            face,
            type_byte: look.kind,
            texture: own,
            over_type_byte: look.second_kind,
            over_texture: over,
            switches: look.switches,
            opacity,
        });
    }
    let count = faces.len();
    editor.ask_mode(HostEditIn::Looks { faces });
    editor.message = format!(
        "{} made a light shaft (texture {texture} over it, fading from the foot)",
        super::words::count(count, "face")
    );
}

/// The selected faces made light shafts once the course a mode built again has the shaft texture
/// its program was asked to add (`shaft_after_build`).
pub(super) fn make_after_build(editor: &mut Editor) {
    if !editor.shaft_after_build
        || !editor
            .texture_table()
            .iter()
            .skip(1)
            .any(|&k| k == SHAFT_KIND)
    {
        return;
    }
    editor.shaft_after_build = false;
    make(editor);
}
