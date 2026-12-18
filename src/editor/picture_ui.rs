//! The Item panel's Picture section: how the picture lies on the selected faces. Turning, flipping
//! and laying along the longest edge change a face's corner order (its type byte); laying from above,
//! repeating and shifting give the face a texture of its own (the same picture with another mapping
//! or window): in a stage of a mod it is in the course's extended format, in a game stage's edit list
//! it is an entry of the list (textures 256 and on). The rules are `rc2k_core::stage_edit::placement`; this makes the edits, as one undoable step.

use super::item_panel::Stand;
use super::panel::{looks_to_change, said};
use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::Ui;
use crate::race::owner::Race;
use rc2k_core::race::extended_course::{ExtraTexture, Traits};
use rc2k_core::race::faces::{BYTE_TEXTURES, MOST_TEXTURES};
use rc2k_core::stage_edit::EditError;
use rc2k_core::stage_edit::image::{CourseImage, FaceBytes, Point};
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::placement::{
    self, FaceAxis, MirrorAxis, Record, Turn, kind_with_order, longest_axis,
};
use rc2k_program::editor::calls::{HostEditIn, NO_ORDER, PlacedFace};
use rc2k_program::editor::mode::HostEdits;
use std::collections::BTreeMap;

/// How far Shift moves the picture's window: this share of the window's width or height.
pub(super) const SHIFT_SHARE: f64 = 0.25;

/// What the Picture section asks for, made by the frame that has the race at hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// The picture turned a quarter on the face.
    Turn(Turn),
    /// The picture turned the other way round along the face's longest edge (`along`) or across.
    Flip { along: bool },
    /// The picture laid with its right along the face's longest edge, by the face's corners.
    LayAlong,
    /// The picture laid from the world's x and z, as the neighbouring faces with the same entry.
    FromAbove,
    /// The picture repeated this many times as often (a window, or a world scale of the game's).
    Repeat(f64),
    /// The picture's window moved by shares of its width and height.
    Shift([f64; 2]),
    /// The mirrored repeat on an axis switched on or off (each copy flipped against its neighbour
    /// on that axis: the edges meet there).
    Mirror(MirrorAxis, bool),
}

/// The section's buttons.
pub(super) fn section(ui: &Ui, editor: &mut Editor) {
    let faces = looks_to_change(editor);
    let no_faces = faces.is_empty().then_some("select a drawn face first");
    let refused = editor.picture_why.clone();
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "How the picture lies on the selected faces.",
        "How the picture lies on the selected faces: turning and flipping change the face's corner order; \
         the rest give it a texture of its own (the same picture, laid another way).",
    );
    let mut ask = None;
    let mut button = |ui: &Ui, label: &str, tip: &str, op: Op| {
        // Greyed out before the click, for the reason the click would be refused with.
        let reason = no_faces.or_else(|| {
            refused
                .iter()
                .find(|(refused_op, _)| *refused_op == op)
                .map(|(_, why)| why.as_str())
        });
        if super::greyed::unless(ui, reason, || ui.button(label)) {
            ask = Some(op);
        }
        if reason.is_none() && ui.is_item_hovered() {
            super::hint::tip(ui, tip);
        }
    };
    button(
        ui,
        "Turn left##picture",
        "Turns the picture a quarter counter-clockwise (seen from above, with the top view's z up).",
        Op::Turn(Turn::Left),
    );
    ui.same_line();
    button(
        ui,
        "Turn right##picture",
        "Turns the picture a quarter clockwise (seen from above).",
        Op::Turn(Turn::Right),
    );
    button(
        ui,
        "Flip along##picture",
        "Reverses the picture end to end along the face's longest edge.",
        Op::Flip { along: true },
    );
    ui.same_line();
    button(
        ui,
        "Flip across##picture",
        "Reverses the picture side to side, across the face's longest edge.",
        Op::Flip { along: false },
    );
    button(
        ui,
        "Lay along the longest edge##picture",
        "Lays the picture with its right along the face's longest edge, by the face's corners (a picture \
         laid from above is laid by the corners again), turned the least from how it lies.",
        Op::LayAlong,
    );
    button(
        ui,
        "Lay from above##picture",
        "Lays the picture from the world's x and z, at the scale nearest to how it is now (4, 8, 16 or 32 pixels \
         a metre): faces with it join without a seam, whichever way they lie. Only for a \
         picture that is a whole texture page (the game repeats the whole page: a picture that is a part of a \
         page is refused). Gives the faces a texture of their own.",
        Op::FromAbove,
    );
    button(
        ui,
        "Repeat x2##picture",
        "The picture repeats twice as often (smaller). A picture laid from above goes to the next scale; \
         otherwise the window of the picture gets twice as wide, which a picture that is a part of a page \
         cannot do beyond its own place (refused: the pictures next to it would show). Gives the faces a texture of their own.",
        Op::Repeat(2.0),
    );
    ui.same_line();
    button(
        ui,
        "Repeat /2##picture",
        "The picture repeats half as often (larger, a part of it shows). Gives the faces a texture of their own.",
        Op::Repeat(0.5),
    );
    let mut mirror_ask = None;
    super::hint::note(
        ui,
        "Mirrored repeat",
        "Each repeated copy of the picture is flipped against its neighbour. It shows once the picture repeats (Repeat x2).",
    );
    for (label, axis, tip) in [
        (
            "Mirror across##picture",
            MirrorAxis::Across,
            "Each repeated copy of the picture is flipped sideways against its neighbour (along the \
             picture's u), so the picture's side edges meet and trees stay upright. It shows only once \
             the picture repeats (Repeat x2). Ticked when all the selected faces' pictures have it, \
             marked mixed when some do. Gives the faces a texture of their own.",
        ),
        (
            "Mirror up/down##picture",
            MirrorAxis::UpDown,
            "Each repeated copy of the picture is flipped up and down against its neighbour (along the \
             picture's v), so the picture's top and bottom edges meet. It shows only once the picture \
             repeats (Repeat x2). Ticked when all the selected faces' pictures have it, marked mixed when \
             some do. Gives the faces a texture of their own.",
        ),
    ] {
        let stand = editor.picture_mirror[axis as usize];
        let mut on = stand == Stand::On;
        let shown = if stand == Stand::Mixed {
            format!(
                "{} (mixed)##{}",
                &label[..label.find("##").unwrap_or(label.len())],
                axis as usize
            )
        } else {
            label.to_owned()
        };
        let _grey = ui.begin_disabled_with_cond(no_faces.is_some());
        // A mixed box is put on all by the first click.
        if ui.checkbox(shown, &mut on) {
            mirror_ask = Some(Op::Mirror(axis, on));
        }
        drop(_grey);
        if no_faces.is_none() && ui.is_item_hovered() {
            super::hint::tip(ui, tip);
        }
    }
    ui.text("Shift the picture");
    ui.same_line();
    for (label, by) in [
        ("<##pshift", [-SHIFT_SHARE, 0.0]),
        (">##pshift", [SHIFT_SHARE, 0.0]),
        ("^##pshift", [0.0, -SHIFT_SHARE]),
        ("v##pshift", [0.0, SHIFT_SHARE]),
    ] {
        button(
            ui,
            label,
            "Moves the part of the picture that shows by a quarter of its width or height: only inside the \
             picture (zoom in first with Repeat /2). Gives the faces a texture of their own.",
            Op::Shift(by),
        );
        ui.same_line();
    }
    ui.new_line();
    if let Some(op) = ask.or(mirror_ask) {
        editor.picture_op = Some(op);
    }
}

/// How the mirrored repeat stands over the selected faces' pictures (kept for the section's tick
/// boxes): `On` when every picture has it on that axis, `Mixed` when only some do.
pub(super) fn note_mirror(race: &Race, editor: &mut Editor) {
    let mut by_texture: BTreeMap<u16, Option<Record>> = BTreeMap::new();
    let mut flags: [Vec<bool>; 2] = [Vec::new(), Vec::new()];
    for face in looks_to_change(editor) {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            continue;
        };
        let texture = Look::of(bytes).texture;
        if texture == 0 {
            continue;
        }
        let record = *by_texture
            .entry(texture)
            .or_insert_with(|| record_of(race, editor, texture).ok());
        let Some(record) = record else {
            continue;
        };
        for axis in [MirrorAxis::Across, MirrorAxis::UpDown] {
            flags[axis as usize].push(placement::is_mirrored(&record, axis));
        }
    }
    editor.picture_mirror = flags.map(Stand::of_flags);
}

/// The button of the section a test driver names (`tools/remote.py editorpicture NAME`).
#[cfg(feature = "remote")]
pub(super) fn op_named(name: &str) -> Option<Op> {
    Some(match name {
        "turn-left" => Op::Turn(Turn::Left),
        "turn-right" => Op::Turn(Turn::Right),
        "flip-along" => Op::Flip { along: true },
        "flip-across" => Op::Flip { along: false },
        "lay-along" => Op::LayAlong,
        "from-above" => Op::FromAbove,
        "repeat-2" => Op::Repeat(2.0),
        "repeat-half" => Op::Repeat(0.5),
        "mirror-across" => Op::Mirror(MirrorAxis::Across, true),
        "mirror-across-off" => Op::Mirror(MirrorAxis::Across, false),
        "mirror-up-down" => Op::Mirror(MirrorAxis::UpDown, true),
        "mirror-up-down-off" => Op::Mirror(MirrorAxis::UpDown, false),
        "shift-left" => Op::Shift([-SHIFT_SHARE, 0.0]),
        "shift-right" => Op::Shift([SHIFT_SHARE, 0.0]),
        "shift-up" => Op::Shift([0.0, -SHIFT_SHARE]),
        "shift-down" => Op::Shift([0.0, SHIFT_SHARE]),
        _ => return None,
    })
}

/// A drawn face's four corners (a triangle's fourth is its third).
fn corners_of_face(image: &CourseImage, face: &FaceBytes) -> Option<[Point; 4]> {
    let c = image.corners(face);
    match c.len() {
        4 => Some([c[0], c[1], c[2], c[3]]),
        3 => Some([c[0], c[1], c[2], c[2]]),
        _ => None,
    }
}

/// The order `op` gives a face laid with `order` (an op that works on orders alone).
fn order_after(op: Op, order: u8, corners: [Point; 4]) -> Result<u8, String> {
    let none = || "a face with no length or width has no picture to place".to_owned();
    match op {
        Op::Turn(turn) => placement::turned(order, corners, turn).ok_or_else(none),
        Op::Flip { along } => {
            let long = longest_axis(corners).ok_or_else(none)?;
            let axis = match (long, along) {
                (FaceAxis::Side, true) | (FaceAxis::Down, false) => FaceAxis::Side,
                _ => FaceAxis::Down,
            };
            Ok(placement::flipped(order, axis))
        }
        Op::LayAlong => placement::along_longest(order, corners).ok_or_else(none),
        Op::FromAbove | Op::Repeat(_) | Op::Shift(_) | Op::Mirror(..) => Ok(order),
    }
}

/// The look with the order(s) of `op` put on it.
fn with_orders(op: Op, look: Look, corners: [Point; 4]) -> Result<Look, String> {
    let mut look = look;
    look.kind = kind_with_order(look.kind, order_after(op, look.kind & 7, corners)?);
    if look.second_texture != 0 {
        look.second_kind = kind_with_order(
            look.second_kind,
            order_after(op, look.second_kind & 7, corners)?,
        );
    }
    Ok(look)
}

/// The refusal of an op this course cannot take, or `None`.
fn not_here(editor: &Editor) -> Option<String> {
    editor
        .program
        .as_ref()
        .filter(|_| !editor.mode_takes(HostEdits::TEXTURE))
        .map(|program| {
            format!(
                "this course is built by a mod's program ({}): it holds its faces' looks itself, and \
                 the mode open has no entry kind for the picture's placement",
                program.mod_id
            )
        })
}

/// The editor made `op` on the selected faces (a frame with the race at hand).
pub(super) fn apply(race: &Race, editor: &mut Editor, op: Op) {
    let faces = looks_to_change(editor);
    if faces.is_empty() {
        editor.refuse("not changed: select a drawn face first");
        return;
    }
    let needs_entry = matches!(
        op,
        Op::FromAbove | Op::Repeat(_) | Op::Shift(_) | Op::Mirror(..)
    );
    if let Some(why) = not_here(editor) {
        editor.refuse(format!("not changed: {why}"));
        return;
    }
    let result = if editor.program.is_some() {
        in_mode(race, editor, op, &faces)
    } else if needs_entry {
        by_entries(race, editor, op, &faces)
    } else {
        by_orders(race, editor, op, &faces)
    };
    match result {
        Ok(done) => {
            editor.refusal = None;
            editor.message = done;
        }
        Err(why) => editor.refuse(format!("not changed: {why}")),
    }
}

/// Why a picture laid from the world's x and z is not laid from above again.
fn laid_from_above_already(texture: u16) -> String {
    format!("texture {texture} is laid from above already")
}

/// Why a picture laid from the world's x and z cannot be shifted.
fn cannot_shift(texture: u16) -> String {
    format!(
        "texture {texture} is laid from the world's x and z: its picture cannot be shifted \
         (lay it along the face first)"
    )
}

/// Why a picture laid from the world's x and z does not turn or flip with its face.
fn does_not_turn(texture: u16) -> String {
    format!(
        "texture {texture} is laid from the world's x and z, so it does not turn with the face: \
         \"Lay along the longest edge\" lays it by the face's corners"
    )
}

/// The record `op` gives `texture` (whose record is `record`, laid on a face with `order` and
/// `corners`), or `None` to keep the faces' entry as it is; the refusal when the op cannot be made.
/// This is the one rule of what each op may do to a picture: the panel asks it before the click to
/// grey a button, and the click makes the edit from it.
fn placed_record(
    race: &Race,
    editor: &Editor,
    op: Op,
    texture: u16,
    record: Record,
    order: u8,
    corners: [Point; 4],
) -> Result<Option<Record>, String> {
    let mapped = placement::pixels_per_metre(&record).is_some();
    Ok(match op {
        Op::FromAbove => {
            if mapped {
                return Err(laid_from_above_already(texture));
            }
            let here = placement::pixels_here(order, corners, &record)
                .ok_or("a face with no length or width has no picture to place")?;
            Some(placement::laid_from_above(
                record,
                placement::mapping_near(here).0,
                place_of_texture(race, editor, texture)?,
            ))
        }
        Op::Repeat(times) => Some(
            if mapped {
                placement::world_scaled(record, times)
            } else {
                placement::scaled_within(
                    record,
                    place_of_texture(race, editor, texture)?,
                    times,
                    times,
                )
            }
            .map_err(str::to_owned)?,
        ),
        Op::Mirror(axis, on) => Some(placement::with_mirrored(
            record,
            axis,
            on,
            place_of_texture(race, editor, texture)?,
        )),
        Op::Shift(share) => {
            if mapped {
                return Err(cannot_shift(texture));
            }
            let window = placement::corners_of(&record);
            let extent = |axis: usize| f64::from(window[3][axis].abs_diff(window[0][axis]));
            Some(
                placement::shifted_within(
                    record,
                    place_of_texture(race, editor, texture)?,
                    (share[0] * extent(0)).round() as i32,
                    (share[1] * extent(1)).round() as i32,
                )
                .map_err(str::to_owned)?,
            )
        }
        Op::LayAlong if mapped => Some(placement::with_mapping(record, 0)),
        Op::LayAlong | Op::Turn(_) | Op::Flip { .. } => {
            if mapped {
                return Err(does_not_turn(texture));
            }
            // The entry the faces have, as it is: an own one by its record.
            (usize::from(texture) >= BYTE_TEXTURES).then_some(record)
        }
    })
}

/// The ops of the section's buttons that can be refused (the mirrors cannot be).
const BUTTON_OPS: [Op; 12] = [
    Op::Turn(Turn::Left),
    Op::Turn(Turn::Right),
    Op::Flip { along: true },
    Op::Flip { along: false },
    Op::LayAlong,
    Op::FromAbove,
    Op::Repeat(2.0),
    Op::Repeat(0.5),
    Op::Shift([-SHIFT_SHARE, 0.0]),
    Op::Shift([SHIFT_SHARE, 0.0]),
    Op::Shift([0.0, -SHIFT_SHARE]),
    Op::Shift([0.0, SHIFT_SHARE]),
];

/// Why `op` cannot be made on the selected faces as they are, or `None`: the refusal the click
/// would give.
fn why_not(race: &Race, editor: &Editor, op: Op, faces: &[u32]) -> Option<String> {
    if let Some(why) = not_here(editor) {
        return Some(why);
    }
    let mut seen = std::collections::BTreeSet::new();
    for &face in faces {
        let bytes = editor.image.faces.get(face as usize)?;
        let look = Look::of(bytes);
        let by_order = matches!(op, Op::Turn(_) | Op::Flip { .. } | Op::LayAlong);
        if look.texture == 0 {
            // Turning a face with no texture is harmless; every other op needs the texture's record.
            if by_order && editor.program.is_none() {
                continue;
            }
            return Some(format!("face {face} has no texture to place"));
        }
        let Some(corners) = corners_of_face(&editor.image, bytes) else {
            return Some(format!(
                "face {face} has no four corners to place a picture by"
            ));
        };
        if by_order && let Err(why) = with_orders(op, look, corners) {
            return Some(why);
        }
        if !seen.insert(look.texture) {
            continue;
        }
        let record = match record_of(race, editor, look.texture) {
            Ok(record) => record,
            Err(why) => return Some(why),
        };
        if let Err(why) = placed_record(
            race,
            editor,
            op,
            look.texture,
            record,
            look.kind & 7,
            corners,
        ) {
            return Some(why);
        }
    }
    None
}

/// Each button's refusal for the selected faces (kept for the section, which has no race): called by
/// the frame that has it.
pub(super) fn note_refusals(race: &Race, editor: &mut Editor) {
    let faces = looks_to_change(editor);
    let why: Vec<(Op, String)> = if faces.is_empty() {
        Vec::new()
    } else {
        BUTTON_OPS
            .into_iter()
            .filter_map(|op| why_not(race, editor, op, &faces).map(|w| (op, w)))
            .collect()
    };
    editor.picture_why = why;
}

/// The picture placed in a mod's mode: the mode keeps it as entries of its document (one for each
/// dozen faces laid alike), which the course it builds again carries into its table of textures.
fn in_mode(race: &Race, editor: &mut Editor, op: Op, faces: &[u32]) -> Result<String, String> {
    let mut groups: BTreeMap<u16, (Option<Record>, Vec<PlacedFace>)> = BTreeMap::new();
    let mut seen_texture: BTreeMap<u16, Option<Record>> = BTreeMap::new();
    for &face in faces {
        let bytes = &editor.image.faces[face as usize];
        let look = Look::of(bytes);
        let texture = look.texture;
        if texture == 0 {
            return Err(format!("face {face} has no texture to place"));
        }
        let corners = corners_of_face(&editor.image, bytes)
            .ok_or_else(|| format!("face {face} has no four corners to place a picture by"))?;
        let record = record_of(race, editor, texture)?;
        // The record the faces' texture gets: none keeps the entry they have (its own record when it
        // is one of the course's own).
        let new: Option<Record> = if let Some(done) = seen_texture.get(&texture) {
            *done
        } else {
            let new = placed_record(race, editor, op, texture, record, look.kind & 7, corners)?;
            seen_texture.insert(texture, new);
            new
        };
        let (order, second) = if matches!(op, Op::Turn(_) | Op::Flip { .. } | Op::LayAlong) {
            let new = with_orders(op, look, corners)?;
            (
                new.kind & 7,
                if look.second_texture != 0 {
                    new.second_kind & 7
                } else {
                    NO_ORDER
                },
            )
        } else {
            (NO_ORDER, NO_ORDER)
        };
        groups
            .entry(texture)
            .or_insert_with(|| (new, Vec::new()))
            .1
            .push(PlacedFace {
                face,
                order,
                second_order: second,
            });
    }
    let count = groups.values().map(|(_, f)| f.len()).sum::<usize>();
    for (texture, (record, faces)) in groups {
        let kind = kind_of(editor, texture).ok_or("that texture is not in the table")?;
        editor.ask_mode(HostEditIn::Placed {
            kind,
            record: record.as_ref().map(placement::record_hex),
            faces,
        });
    }
    Ok(format!(
        "{count} face(s): the picture placed (the mode's document keeps it; the course is built again)"
    ))
}

/// The kind of texture `texture` of the stage as it is edited: the game's table, then the textures of
/// the stage's own (a game stage's are the edit list's).
fn kind_of(editor: &Editor, texture: u16) -> Option<u32> {
    own_of_list(editor, texture)
        .map(|t| t.kind)
        .or_else(|| editor.texture_kind(usize::from(texture)))
        .filter(|&k| k != 0)
}

/// The edit list's own texture `texture` (a game stage's edits), if it is one.
fn own_of_list(editor: &Editor, texture: u16) -> Option<&ExtraTexture> {
    if !matches!(editor.target, Target::Edits) {
        return None;
    }
    usize::from(texture)
        .checked_sub(BYTE_TEXTURES)
        .and_then(|n| editor.session.list().textures.get(n))
}

/// The record of a texture of the stage, as the faces use it.
pub(super) fn record_of(race: &Race, editor: &Editor, texture: u16) -> Result<Record, String> {
    match own_of_list(editor, texture).and_then(|t| t.record.as_deref()) {
        Some(own) => Ok(*own),
        None => super::run::template_record(race, editor, texture),
    }
}

/// The place of the texture's picture on its page: the window of its kind's own record in the
/// course info.
fn place_of_texture(
    race: &Race,
    editor: &Editor,
    texture: u16,
) -> Result<placement::Place, String> {
    let kind = kind_of(editor, texture).ok_or("that texture is not in the table")?;
    let bytes = crate::race::course_places::info_bytes(
        &race.course.stage.course,
        kind.wrapping_mul(0x80),
        0x80,
    )
    .map_err(|_| "the course info of that texture cannot be read")?;
    let record: Record = bytes
        .try_into()
        .map_err(|_| "the course info's record is cut short".to_owned())?;
    Ok(placement::place_of(&record))
}

/// Turning, flipping, laying along: the faces' orders (and, for a face whose picture is laid from the
/// world, laying along first gives it the same picture laid by its corners).
fn by_orders(race: &Race, editor: &mut Editor, op: Op, faces: &[u32]) -> Result<String, String> {
    // A picture laid from the world does not turn with the face: only laying along can make it.
    let mut unmapped: BTreeMap<u16, u16> = BTreeMap::new();
    let mut pending = Vec::new();
    for &face in faces {
        let Some(bytes) = editor.image.faces.get(face as usize) else {
            continue;
        };
        let texture = Look::of(bytes).texture;
        if texture == 0 || unmapped.contains_key(&texture) {
            continue;
        }
        let record = record_of(race, editor, texture)?;
        let corners = corners_of_face(&editor.image, bytes)
            .ok_or_else(|| format!("face {face} has no four corners to place a picture by"))?;
        let order = Look::of(bytes).kind & 7;
        let Some(laid) = placed_record(race, editor, op, texture, record, order, corners)? else {
            continue;
        };
        if placement::pixels_per_metre(&record).is_none() {
            continue;
        }
        unmapped.insert(texture, entry_for(editor, texture, laid, &mut pending)?);
    }
    let looks = looks_for(editor, faces, op, &unmapped)?;
    apply_looks(editor, faces, &looks, &pending, op)
}

/// Each face's new look for `op`, the textures laid by the corners (`unmapped`: old number to new).
fn looks_for(
    editor: &Editor,
    faces: &[u32],
    op: Op,
    unmapped: &BTreeMap<u16, u16>,
) -> Result<BTreeMap<u32, Look>, String> {
    let mut looks = BTreeMap::new();
    for &face in faces {
        let bytes = &editor.image.faces[face as usize];
        let Some(corners) = corners_of_face(&editor.image, bytes) else {
            return Err(format!(
                "face {face} has no four corners to place a picture by"
            ));
        };
        let mut look = Look::of(bytes);
        if let Some(&number) = unmapped.get(&look.texture) {
            look = look.with_first_texture(number);
        }
        looks.insert(face, with_orders(op, look, corners)?);
    }
    Ok(looks)
}

/// The step: every face takes the look made for it.
fn apply_looks(
    editor: &mut Editor,
    faces: &[u32],
    looks: &BTreeMap<u32, Look>,
    pending: &[ExtraTexture],
    op: Op,
) -> Result<String, String> {
    let changed = editor
        .session
        .change_looks_adding(&mut editor.image, faces, pending, |face, _, _| {
            looks
                .get(&face)
                .copied()
                .ok_or_else(|| EditError(format!("face {face} has no new look"), None))
        })
        .map_err(|e| e.0)?;
    said(editor, Some(changed), "");
    Ok(format!(
        "{}: {}",
        super::words::count(faces.len(), "face"),
        match op {
            Op::Turn(Turn::Left) => "the picture turned left",
            Op::Turn(Turn::Right) => "the picture turned right",
            Op::Flip { along: true } => "the picture flipped along the face",
            Op::Flip { along: false } => "the picture flipped across the face",
            Op::LayAlong => "the picture laid along the longest edge",
            Op::FromAbove => {
                "the picture laid from above"
            }
            Op::Repeat(_) => "the picture's repeat changed",
            Op::Mirror(MirrorAxis::Across, true) => "the picture mirrored across when it repeats",
            Op::Mirror(MirrorAxis::Across, false) => "the picture no longer mirrored across",
            Op::Mirror(MirrorAxis::UpDown, true) =>
                "the picture mirrored up and down when it repeats",
            Op::Mirror(MirrorAxis::UpDown, false) => "the picture no longer mirrored up and down",
            Op::Shift(_) => "the picture shifted",
        }
    ))
}

/// The number of the texture of the stage's own that has `texture`'s kind and `record`: one it has
/// already (the same placement is shared between faces), else a new one. A stage of a mod keeps it in
/// its course at once; a game stage's edit list gets it with the faces' looks (`pending`, in the
/// same undo step). Refused when the table is full.
fn entry_for(
    editor: &mut Editor,
    texture: u16,
    record: Record,
    pending: &mut Vec<ExtraTexture>,
) -> Result<u16, String> {
    let kind = kind_of(editor, texture).ok_or("that texture is not in the table")?;
    let full = |count: usize| {
        if BYTE_TEXTURES + count >= MOST_TEXTURES {
            Err(format!(
                "the stage's table of textures is full ({MOST_TEXTURES}): a placement of a picture \
                 needs a texture of its own; delete faces that use textures to free some"
            ))
        } else {
            Ok(())
        }
    };
    let same = |t: &ExtraTexture| t.kind == kind && t.record.as_deref() == Some(&record);
    if matches!(editor.target, Target::Edits) {
        if !editor.extras.textures.is_empty() {
            return Err(
                "textures of other stages were added to this stage this session, and an edit list cannot \
                 keep them: the textures of the placements would be numbered after them"
                    .to_owned(),
            );
        }
        let have = &editor.session.list().textures;
        let at = have.iter().chain(pending.iter()).position(same);
        let at = match at {
            Some(at) => at,
            None => {
                full(have.len() + pending.len())?;
                pending.push(ExtraTexture {
                    kind,
                    record: Some(Box::new(record)),
                    traits: Traits::default(),
                });
                editor.session.list().textures.len() + pending.len() - 1
            }
        };
        return Ok((at + BYTE_TEXTURES) as u16);
    }
    let at = match editor.extras.textures.iter().position(same) {
        Some(at) => at,
        None => {
            full(editor.extras.textures.len())?;
            editor.extras.textures.push(ExtraTexture {
                kind,
                record: Some(Box::new(record)),
                traits: Traits::default(),
            });
            editor.reload = true;
            editor.extras.textures.len() - 1
        }
    };
    Ok((at + BYTE_TEXTURES) as u16)
}

/// Laying from above, repeating and shifting: the faces' textures swapped for entries of the same
/// pictures with another mapping or window.
fn by_entries(race: &Race, editor: &mut Editor, op: Op, faces: &[u32]) -> Result<String, String> {
    let mut swaps: BTreeMap<u16, u16> = BTreeMap::new();
    let mut pending = Vec::new();
    for &face in faces {
        let bytes = &editor.image.faces[face as usize];
        let look = Look::of(bytes);
        let texture = look.texture;
        if texture == 0 {
            return Err(format!("face {face} has no texture to place"));
        }
        if swaps.contains_key(&texture) {
            continue;
        }
        let record = record_of(race, editor, texture)?;
        let corners = corners_of_face(&editor.image, bytes)
            .ok_or_else(|| format!("face {face} has no four corners to place a picture by"))?;
        let new = placed_record(race, editor, op, texture, record, look.kind & 7, corners)?
            .expect("a placement by entries makes a record");
        if matches!(op, Op::Mirror(..)) && new == record {
            // Already so: the faces keep their texture (no entry of its own for nothing).
            swaps.insert(texture, texture);
            continue;
        }
        swaps.insert(texture, entry_for(editor, texture, new, &mut pending)?);
    }
    if matches!(op, Op::Mirror(..)) && swaps.iter().all(|(old, new)| old == new) {
        return Ok(format!(
            "{} face(s): nothing to change, it is so already",
            faces.len()
        ));
    }
    let looks: BTreeMap<u32, Look> = faces
        .iter()
        .map(|&f| {
            let look = Look::of(&editor.image.faces[f as usize]);
            (f, look.with_first_texture(swaps[&look.texture]))
        })
        .collect();
    apply_looks(editor, faces, &looks, &pending, op)
}
