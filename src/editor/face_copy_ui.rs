//! Faces copied or split off (`rc2k_program::face_copy`):
//!
//! - Split (Y) gives the picked faces points of their own where they share corners with faces not
//!   picked, so that moving them leaves the others where they are. In a stage it is one step of the
//!   session (the faces are laid again as added faces on the copies); in a mode that takes it
//!   (`HostEdits::SPLIT`) an entry of the mode's document. The faces stay picked.
//! - Extrude (Ctrl+E) carries a face on across one of its edges (the two corners picked, or the
//!   picked face's edge nearest the mouse): a new face sharing the edge, the face moved across it,
//!   with its picture, light, kind and switches. Duplicate (Ctrl+D) copies the picked faces. Both
//!   then follow the mouse (the new face's far edge, the copies whole) until a click or Enter lays
//!   them; Escape or a right click lays them as they began (the face straight on, the copies where
//!   the faces are). One step: in a stage faces added, in a mode the faces laid
//!   (`HostEdits::ADD_FACES`). What was laid is picked.

use super::kept_picks::PickNames;
use super::panel::{Screen, faces_to_act_on, game_place, said};
use super::state::{Editor, Mode};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::race::extended_course::PictureCorners;
use rc2k_core::stage_edit::build::Plan;
use rc2k_core::stage_edit::handle;
use rc2k_core::stage_edit::image::{FaceBytes, Point, is_drawn};
use rc2k_core::stage_edit::look::AddedFace;
use rc2k_core::stage_edit::refind::FaceName;
use rc2k_program::editor::calls::HostEditIn;
use rc2k_program::editor::mode::HostEdits;
use rc2k_program::face_copy;
use std::collections::BTreeSet;

/// The outline of the faces being laid.
const OUTLINE: [f32; 4] = [0.4, 1.0, 0.5, 1.0];

/// What is being copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyKind {
    Extrude,
    Duplicate,
}

/// A face to be laid: the face it copies (its record and picture corners), where its corners are,
/// which of them follow the mouse, and which stand on a corner of the course (shared, welded).
#[derive(Clone, Debug)]
struct NewFace {
    record: FaceBytes,
    picture: Option<PictureCorners>,
    places: Vec<Point>,
    moving: Vec<bool>,
    /// The point of the course each corner is (a corner of the edge carried on), if any.
    shared: Vec<Option<u32>>,
}

/// Faces being copied, following the mouse until they are laid.
#[derive(Clone, Debug)]
pub struct Copying {
    kind: CopyKind,
    faces: Vec<NewFace>,
    /// The plane the mouse moves them on (through `origin`, facing the camera) and where the mouse
    /// met it first, in units.
    origin: [f64; 3],
    normal: [f64; 3],
    start: [f64; 3],
    offset: [f64; 3],
}

/// The drawn faces among those picked (taken away ones left out).
fn picked_drawn(editor: &Editor) -> Vec<u32> {
    faces_to_act_on(editor)
        .into_iter()
        .filter(|&n| {
            !editor.session.is_removed(n)
                && editor.image.faces.get(n as usize).is_some_and(is_drawn)
        })
        .collect()
}

/// Y: the picked faces split off the faces they share corners with.
pub(super) fn split(editor: &mut Editor) {
    if !editor.mode_takes(HostEdits::SPLIT) && editor.host_edits_refused() {
        return;
    }
    let faces = picked_drawn(editor);
    if faces.is_empty() {
        editor.refuse("not split: pick the faces to split off first");
        return;
    }
    let set: BTreeSet<u32> = faces.iter().copied().collect();
    let corners: Vec<Vec<u32>> = faces
        .iter()
        .map(|&n| editor.image.corner_numbers(&editor.image.faces[n as usize]))
        .collect();
    let used_outside = |p: u32| {
        editor
            .users
            .of(p)
            .iter()
            .any(|f| !set.contains(f) && !editor.session.is_removed(*f))
    };
    if editor.mode_takes(HostEdits::SPLIT) {
        // The mode joins corners by their places (its builder splits faces that meet others there):
        // the faces keep their numbers in the course built again and stay picked.
        editor.ask_mode(HostEditIn::Split { faces });
        editor.message = format!(
            "{} split off (Ctrl+Z takes it back)",
            super::words::count(set.len(), "face")
        );
        return;
    }
    let shared = face_copy::split_points(&corners, used_outside);
    if shared.is_empty() {
        editor.refuse("not split: the picked faces share no corner with others");
        return;
    }
    let first = editor.image.points.len() as u32;
    let points: Vec<_> = shared
        .iter()
        .map(|&p| editor.image.points[p as usize])
        .collect();
    let added: Vec<AddedFace> = faces
        .iter()
        .filter_map(|&n| {
            let mut face = AddedFace::of_image(&editor.image, n as usize)?;
            for point in &mut face.points {
                if let Some(at) = shared.iter().position(|s| s == point) {
                    *point = first + at as u32;
                }
            }
            Some(face)
        })
        .collect();
    let count = added.len();
    match editor
        .session
        .replace_faces(&mut editor.image, &faces, &points, &added)
    {
        Ok(changed) => {
            said(editor, Some(changed), "");
            let last = editor.image.faces.len() as u32;
            editor.selected = (last - count as u32..last).collect();
            editor.hits.clear();
            editor.picked = 0;
            editor.sync_corners();
            editor.message = format!(
                "{} split off at {} (Ctrl+Z takes it back)",
                super::words::count(count, "face"),
                super::words::count(shared.len(), "corner")
            );
        }
        Err(why) => editor.refuse(format!("not split: {}", why.0)),
    }
}

/// Whether faces are being copied.
pub(super) fn active(editor: &Editor) -> bool {
    editor.copying.is_some()
}

/// The faces to be laid, each with its corners where they now are.
fn laid_places(copying: &Copying) -> Vec<Vec<Point>> {
    let by: Point = copying.offset.map(handle::to_fixed);
    copying
        .faces
        .iter()
        .map(|f| {
            f.places
                .iter()
                .zip(&f.moving)
                .map(|(p, &m)| {
                    if m {
                        std::array::from_fn(|k| p[k].saturating_add(by[k]))
                    } else {
                        *p
                    }
                })
                .collect()
        })
        .collect()
}

/// The copy begun: the faces follow the mouse from `at`.
fn begin(editor: &mut Editor, screen: &Screen, at: [f32; 2], kind: CopyKind, faces: Vec<NewFace>) {
    let moving: Vec<Point> = faces
        .iter()
        .flat_map(|f| {
            f.places
                .iter()
                .zip(&f.moving)
                .filter(|(_, m)| **m)
                .map(|(p, _)| *p)
        })
        .collect();
    let Some(middle) = handle::centre(&moving) else {
        editor.refuse("nothing to copy");
        return;
    };
    let origin = handle::in_units(middle);
    let normal = super::run::forward(&editor.camera);
    let start = screen
        .projection
        .ray(game_place(screen, at))
        .and_then(|ray| handle::on_plane(&ray, origin, normal))
        .unwrap_or(origin);
    editor.grab = None;
    editor.copying = Some(Copying {
        kind,
        faces,
        origin,
        normal,
        start,
        offset: [0.0; 3],
    });
    editor.message = match kind {
        CopyKind::Extrude => "extrude: move the mouse to place the new face's far edge; a click or Enter lays it, Escape or a right click lays it straight on".to_owned(),
        CopyKind::Duplicate => "duplicate: move the mouse to place the copies; a click or Enter lays them, Escape or a right click lays them where the faces are".to_owned(),
    };
}

/// The record and picture corners of face `n`.
fn source(editor: &Editor, n: u32) -> Option<(FaceBytes, Option<PictureCorners>)> {
    let face = *editor.image.faces.get(n as usize).filter(|f| is_drawn(f))?;
    Some((face, editor.image.pictures.get(&n).copied()))
}

/// Ctrl+E: the edge of the picked corners (two corners of one face), or the picked face's edge
/// nearest the mouse, carried on.
pub(super) fn begin_extrude(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    if !editor.mode_takes(HostEdits::ADD_FACES) && editor.host_edits_refused() {
        return;
    }
    let found = if editor.mode == Mode::Corner {
        edge_of_picks(editor)
    } else {
        let faces = picked_drawn(editor);
        match faces[..] {
            [face] => {
                let corners: Option<Vec<[f64; 2]>> = editor
                    .shown_corners(&editor.image.faces[face as usize])
                    .into_iter()
                    .map(|c| screen.on_window(c).map(|w| [f64::from(w[0]), f64::from(w[1])]))
                    .collect();
                corners
                    .and_then(|c| face_copy::nearest_edge(&c, [f64::from(at[0]), f64::from(at[1])]))
                    .map(|edge| (face, edge))
                    .ok_or_else(|| "its corners are not all in view".to_owned())
            }
            _ => Err("pick one face (its edge nearest the mouse is carried on) or, picking corners, the two corners of an edge".to_owned()),
        }
    };
    let (face, edge) = match found {
        Ok(found) => found,
        Err(why) => {
            editor.refuse(format!("not extruded: {why}"));
            return;
        }
    };
    let Some((record, picture)) = source(editor, face) else {
        editor.refuse("not extruded: the face is not a drawn face");
        return;
    };
    let numbers = editor.image.corner_numbers(&record);
    let places = editor.image.corners(&record);
    let Some(new) = face_copy::extruded(&places, edge) else {
        editor.refuse("not extruded: that is not an edge of the face");
        return;
    };
    // The new face's corners on the edge are the edge's own points (welded); the others follow.
    let shared: Vec<Option<u32>> = new
        .iter()
        .map(|p| edge.iter().find(|&&k| places[k] == *p).map(|&k| numbers[k]))
        .collect();
    let moving = shared.iter().map(Option::is_none).collect();
    let faces = vec![NewFace {
        record,
        picture,
        places: new,
        moving,
        shared,
    }];
    begin(editor, screen, at, CopyKind::Extrude, faces);
}

/// The face and edge the two picked corners make.
fn edge_of_picks(editor: &Editor) -> Result<(u32, [usize; 2]), String> {
    let [a, b] = editor.merge_picks[..] else {
        return Err(
            "pick the two corners of an edge (Tab, click one, Shift+click the other)".to_owned(),
        );
    };
    let place = |p: u32| editor.image.points.get(p as usize).copied();
    let (pa, pb) = (place(a.point), place(b.point));
    for face in [a.face, b.face] {
        let Some(bytes) = editor
            .image
            .faces
            .get(face as usize)
            .filter(|f| is_drawn(f))
        else {
            continue;
        };
        let corners = editor.image.corners(bytes);
        let ka = corners.iter().position(|c| Some(*c) == pa);
        let kb = corners.iter().position(|c| Some(*c) == pb);
        if let (Some(ka), Some(kb)) = (ka, kb)
            && face_copy::is_edge(corners.len(), ka, kb)
        {
            return Ok((face, [ka, kb]));
        }
    }
    Err("the two corners are not the ends of an edge of one face".to_owned())
}

/// Ctrl+D: the picked faces copied.
pub(super) fn begin_duplicate(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    if !editor.mode_takes(HostEdits::ADD_FACES) && editor.host_edits_refused() {
        return;
    }
    let faces: Vec<NewFace> = picked_drawn(editor)
        .into_iter()
        .filter_map(|n| {
            let (record, picture) = source(editor, n)?;
            let places = editor.image.corners(&record);
            Some(NewFace {
                moving: vec![true; places.len()],
                shared: vec![None; places.len()],
                record,
                picture,
                places,
            })
        })
        .collect();
    if faces.is_empty() {
        editor.refuse("not duplicated: pick the faces to copy first");
        return;
    }
    begin(editor, screen, at, CopyKind::Duplicate, faces);
}

/// The faces follow the mouse.
pub(super) fn follow(editor: &mut Editor, screen: &Screen, at: [f32; 2]) {
    let Some(copying) = editor.copying.as_mut() else {
        return;
    };
    if let Some(hit) = screen
        .projection
        .ray(game_place(screen, at))
        .and_then(|ray| handle::on_plane(&ray, copying.origin, copying.normal))
    {
        copying.offset = handle::grab_offset(copying.start, hit, None);
    }
}

/// The faces laid where they are (`straight`: where they began).
pub(super) fn lay(editor: &mut Editor, straight: bool) {
    let Some(mut copying) = editor.copying.take() else {
        return;
    };
    if straight {
        copying.offset = [0.0; 3];
    }
    let places = laid_places(&copying);
    let first = editor.image.points.len() as u32;
    let mut points: Vec<Point> = Vec::new();
    let mut added: Vec<AddedFace> = Vec::new();
    for (face, places) in copying.faces.iter().zip(&places) {
        let mut numbers = [0u32; 4];
        for (k, p) in places.iter().enumerate() {
            numbers[k] = match face.shared[k] {
                Some(point) => point,
                None => {
                    points.push(*p);
                    first + points.len() as u32 - 1
                }
            };
        }
        if places.len() == 3 {
            numbers[3] = numbers[2];
        }
        added.push(AddedFace {
            points: numbers,
            picture: face.picture,
            ..AddedFace::of(&face.record)
        });
    }
    let what = match copying.kind {
        CopyKind::Extrude => "face extruded",
        CopyKind::Duplicate => "faces duplicated",
    };
    if editor.mode_takes(HostEdits::ADD_FACES) {
        // The faces laid are picked once the course shows them.
        let names = places
            .iter()
            .map(|corners| FaceName {
                number: u32::MAX,
                corners: corners.clone(),
                away: false,
            })
            .collect();
        editor.follow_picks = Some(PickNames::of_faces(names));
        let plan = Plan {
            points,
            faces: added,
            looks: Vec::new(),
            notes: Vec::new(),
        };
        super::host_edits::laid(editor, &plan, what);
        return;
    }
    let count = added.len();
    match editor
        .session
        .replace_faces(&mut editor.image, &[], &points, &added)
    {
        Ok(changed) => {
            said(editor, Some(changed), "");
            let last = editor.image.faces.len() as u32;
            editor.mode = Mode::Faces;
            editor.drop_picks();
            editor.selected = (last - count as u32..last).collect();
            editor.hits.clear();
            editor.picked = 0;
            editor.message = format!(
                "{} (Ctrl+Z takes it back)",
                super::words::count(count, what)
            );
        }
        Err(why) => editor.refuse(format!("not laid: {}", why.0)),
    }
}

/// The faces being laid, outlined where they are.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let Some(copying) = &editor.copying else {
        return;
    };
    let list = ui.get_foreground_draw_list();
    for corners in laid_places(copying) {
        let ring: Vec<Point> = if corners.len() == 4 {
            vec![corners[0], corners[1], corners[3], corners[2]]
        } else {
            corners
        };
        for i in 0..ring.len() {
            if let Some((a, b)) = screen.segment(ring[i], ring[(i + 1) % ring.len()]) {
                list.add_line(a, b, OUTLINE).thickness(2.0).build();
            }
        }
    }
}
