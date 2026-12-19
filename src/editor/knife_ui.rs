//! The knife (Shift+K, Blender's K): a line drawn over the view, by two clicks or a drag, cuts the
//! faces it passes over in two along the plane the line and the eye make. The selected faces the
//! line crosses on the screen are cut; with none selected, the faces under the line (the nearest
//! one under each point of it). Each face is cut edge to edge into the simplest pieces where its
//! look stays (a quad cut across is two quads), else, or with the option "Keep the exact look" (kept
//! in the interface settings), as its two triangles each cut on its own. A face beside one cut that
//! shares the edge the cut crosses gets the new corner too, so no crack opens
//! (`rc2k_program::knife`).
//! In a stage the cut is one step of the session; in a mode that takes it
//! (`HostEdits::CUT`, the connected rally's join editor) it is an entry of the mode's document.
//! The pieces are picked afterwards.

use super::kept_picks::PickNames;
use super::panel::{Screen, faces_to_act_on, game_place, said};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use crate::race::owner::Race;
use rc2k_core::race::extended_course::OVER_PICTURE;
use rc2k_core::stage_edit::image::{Point, is_drawn};
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::refind::FaceName;
use rc2k_program::editor::calls::{CUT_ACROSS, HostEditIn};
use rc2k_program::editor::mode::HostEdits;
use rc2k_program::knife::{Laying, Plane};

/// The fewest window pixels apart the line's two ends must be.
const LEAST_LINE: f32 = 4.0;
/// How far apart, in window pixels, the places the line is looked under are (no face selected).
const SAMPLE_STEP: f32 = 3.0;
/// The line's colour, and its dark rim.
const LINE: [f32; 4] = [1.0, 0.85, 0.2, 1.0];
const RIM: [f32; 4] = [0.0, 0.0, 0.0, 0.8];

/// A knife line being drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Knife {
    /// The line's first end (window pixels), once clicked or pressed.
    pub from: Option<[f32; 2]>,
    /// Whether the button is held since the first end was pressed (a drag ends where it is let go).
    pub held: bool,
}

/// A cut asked for, made where the course's texture records can be read.
#[derive(Clone, Debug)]
pub struct Pending {
    plane: Plane,
    faces: Vec<u32>,
    /// Each face cut as its two triangles, its look kept exactly.
    exact_look: bool,
}

/// Whether the knife keeps the exact look of the faces it cuts (the interface settings keep it).
fn exact_look() -> bool {
    super::interface::settings().knife_exact_look
}

/// The knife's option, in the tool's part of the Item panel: "Keep the exact look", kept in the
/// interface settings.
pub(super) fn option(ui: &Ui) {
    let mut exact = exact_look();
    if ui.checkbox("Knife: keep the exact look", &mut exact) {
        super::interface::change(rc2k_core::stage_edit::ui_scale::UiSettings {
            knife_exact_look: exact,
            ..super::interface::settings()
        });
    }
    super::hint::note(
        ui,
        "Off: the simplest pieces (a quad cut across is two quads).",
        "Off, the knife (Shift+K) cuts a face into the simplest pieces where its look stays (it is flat and its picture lies evenly on it): a quad cut from edge to edge is two quads, and the light, opacity and picture of the new corners are mixed along the edges. On, each of the two triangles the game draws a face as is cut on its own, so its shading does not change at all (more pieces, some of them triangles).",
    );
}

/// Shift+K: the knife is taken up.
pub(super) fn begin(editor: &mut Editor) {
    if !editor.mode_takes(HostEdits::CUT) && editor.host_edits_refused() {
        return;
    }
    editor.grab = None;
    editor.knife = Some(Knife::default());
    editor.message = if editor.selected.is_empty() {
        "knife: click the line's two ends (or drag it); it cuts the faces under it. Escape or a right click puts the knife down".to_owned()
    } else {
        "knife: click the line's two ends (or drag it); it cuts the selected faces it crosses. Escape or a right click puts the knife down".to_owned()
    };
}

/// The knife put down without a cut.
pub(super) fn cancel(editor: &mut Editor) {
    if editor.knife.take().is_some() {
        editor.message = "knife put down".to_owned();
    }
}

/// Whether the knife is up.
pub(super) fn active(editor: &Editor) -> bool {
    editor.knife.is_some()
}

/// The mouse while the knife is up: the first click (or press) puts the line's first end, the
/// second click (or the release of a drag) its other end, which cuts.
pub(super) fn mouse(ui: &Ui, screen: &Screen, editor: &mut Editor, at: [f32; 2]) {
    use crate::platform::ffi::imgui::ui::MouseButton;
    let Some(knife) = editor.knife else {
        return;
    };
    if ui.is_mouse_clicked(MouseButton::Right) {
        cancel(editor);
        return;
    }
    if ui.io().want_capture_mouse() && knife.from.is_none() {
        return;
    }
    match knife.from {
        None => {
            if ui.is_mouse_clicked(MouseButton::Left) {
                editor.knife = Some(Knife {
                    from: Some(at),
                    held: true,
                });
            }
        }
        Some(from) => {
            let far = (at[0] - from[0]).abs().max((at[1] - from[1]).abs()) >= LEAST_LINE;
            if knife.held && !ui.is_mouse_down(MouseButton::Left) {
                if far {
                    finish(editor, screen, from, at);
                } else if let Some(k) = editor.knife.as_mut() {
                    // A click: the first end stays, the second is clicked next.
                    k.held = false;
                }
            } else if !knife.held && ui.is_mouse_clicked(MouseButton::Left) && far {
                finish(editor, screen, from, at);
            }
        }
    }
}

/// The line drawn from its first end to the mouse.
pub(super) fn draw(ui: &Ui, editor: &Editor) {
    let Some(Knife {
        from: Some(from), ..
    }) = editor.knife
    else {
        return;
    };
    let to = ui.mouse_pos();
    let list = ui.get_foreground_draw_list();
    list.add_line(from, to, RIM).thickness(4.0).build();
    list.add_line(from, to, LINE).thickness(2.0).build();
    list.add_circle(from, 4.0, LINE).filled(true).build();
}

/// The plane through the eye's two lines of sight at the line's ends: what cuts.
fn plane_of(screen: &Screen, a: [f32; 2], b: [f32; 2]) -> Option<Plane> {
    let ra = screen.projection.ray(game_place(screen, a))?;
    let rb = screen.projection.ray(game_place(screen, b))?;
    // Through `ra`'s origin and along both lines (the same eye for a view in perspective, two
    // origins along one direction for a flat one).
    let far_b: [f64; 3] = std::array::from_fn(|k| rb.origin[k] + rb.direction[k] - ra.origin[k]);
    let d = ra.direction;
    let across = [
        d[1] * far_b[2] - d[2] * far_b[1],
        d[2] * far_b[0] - d[0] * far_b[2],
        d[0] * far_b[1] - d[1] * far_b[0],
    ];
    let length = across.iter().map(|v| v * v).sum::<f64>().sqrt();
    // The lines of sight are in metres; the plane is in course units.
    let unit = f64::from(rc2k_core::stage_edit::image::UNIT);
    (length.is_finite() && length > 0.0).then(|| Plane {
        at: ra.origin.map(|v| v * unit),
        across: across.map(|v| v / length),
    })
}

/// Whether the segments `a`-`b` and `c`-`d` (window pixels) cross or touch.
fn crossing(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let side = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (d1, d2) = (side(a, b, c), side(a, b, d));
    let (d3, d4) = (side(c, d, a), side(c, d, b));
    d1 * d2 <= 0.0 && d3 * d4 <= 0.0
}

/// The faces the line from `a` to `b` cuts: the selected ones whose outline on the screen it
/// crosses, or, with none selected, the nearest face under each point of it.
fn faces_under(editor: &Editor, screen: &Screen, a: [f32; 2], b: [f32; 2]) -> Vec<u32> {
    let picked = faces_to_act_on(editor);
    if !picked.is_empty() {
        return picked
            .into_iter()
            .filter(|&n| {
                let Some(face) = editor.image.faces.get(n as usize).filter(|f| is_drawn(f)) else {
                    return false;
                };
                let corners: Option<Vec<[f32; 2]>> = editor
                    .shown_corners(face)
                    .into_iter()
                    .map(|c| screen.on_window(c))
                    .collect();
                let Some(corners) = corners else {
                    return false;
                };
                let ring: Vec<[f32; 2]> = if corners.len() == 4 {
                    vec![corners[0], corners[1], corners[3], corners[2]]
                } else {
                    corners
                };
                (0..ring.len()).any(|i| crossing(a, b, ring[i], ring[(i + 1) % ring.len()]))
            })
            .collect();
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = (dx * dx + dy * dy).sqrt();
    let steps = (length / SAMPLE_STEP).ceil().max(1.0) as usize;
    let mut found: Vec<u32> = Vec::new();
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let Some(ray) = screen.projection.ray(game_place(screen, at)) else {
            continue;
        };
        let hit = pick(&editor.image, &ray, |f| {
            editor.pickable(f) && editor.image.faces.get(f as usize).is_some_and(is_drawn)
        })
        .first()
        .map(|h| h.face);
        if let Some(face) = hit
            && !found.contains(&face)
        {
            found.push(face);
        }
    }
    found
}

/// The line's second end: the faces it cuts are asked for, cut when the course's texture records
/// can be read (`apply`).
fn finish(editor: &mut Editor, screen: &Screen, a: [f32; 2], b: [f32; 2]) {
    editor.knife = None;
    let Some(plane) = plane_of(screen, a, b) else {
        editor.refuse("not cut: the view cannot be turned back into places");
        return;
    };
    let faces = faces_under(editor, screen, a, b);
    if faces.is_empty() {
        editor.refuse(if editor.selected.is_empty() {
            "not cut: the line passes over no face"
        } else {
            "not cut: the line crosses none of the selected faces"
        });
        return;
    }
    editor.knife_cut = Some(Pending {
        plane,
        faces,
        exact_look: exact_look(),
    });
}

/// How face `n`'s own picture and the one over it are laid: by the face's own picture corners where
/// it has them, else by its textures' records (from the world, or by their tiles' corners).
fn pictures_of(race: &Race, editor: &Editor, n: u32) -> Result<(Laying, Laying), String> {
    let face = editor
        .image
        .faces
        .get(n as usize)
        .ok_or("the face is not there")?;
    let look = Look::of(face);
    let laid = |texture: u16, order: u8| -> Result<Laying, String> {
        if texture == 0 {
            return Ok(Laying::None);
        }
        let record = super::picture_ui::record_of(race, editor, texture)?;
        let kind = editor
            .texture_kinds()
            .nth(usize::from(texture))
            .unwrap_or(0);
        Laying::of_record(&record, order, kind)
            .ok_or_else(|| "its texture's record is cut short".to_owned())
    };
    let own = editor.image.pictures.get(&n).copied();
    let own_over = editor.image.pictures.get(&(n | OVER_PICTURE)).copied();
    let first = match own {
        Some(corners) => Laying::Corners(corners),
        None => laid(look.texture, look.kind & 7)?,
    };
    let over = if look.second_texture == 0 {
        Laying::None
    } else {
        match (own_over, own) {
            (Some(corners), _) | (None, Some(corners)) => Laying::Corners(corners),
            (None, None) => laid(look.second_texture, look.second_kind & 7)?,
        }
    };
    Ok((first, over))
}

/// The cut asked for made: in a stage, one step of the session with the pieces picked after it; in
/// a mode that takes it, asked of the mode, the pieces to be picked when the course is built again.
pub(super) fn apply(race: &Race, editor: &mut Editor) {
    let Some(Pending {
        plane,
        faces,
        exact_look,
    }) = editor.knife_cut.take()
    else {
        return;
    };
    let away = |n: u32| editor.session.is_removed(n);
    let pictures = |n: u32| pictures_of(race, editor, n);
    let made = match rc2k_core::stage_edit::knife::cut(
        &editor.image,
        &faces,
        plane,
        exact_look,
        &away,
        &pictures,
    ) {
        Ok(made) => made,
        Err(why) => {
            editor.refuse(why.0);
            return;
        }
    };
    let pieces = made.pieces;
    if editor.mode_takes(HostEdits::CUT) {
        // The pieces are named where they will stand: the course built again picks them.
        let first_point = editor.image.points.len() as u32;
        let place = |p: u32| -> Option<Point> {
            match p.checked_sub(first_point) {
                Some(k) => made.points.get(k as usize).copied(),
                None => editor.image.points.get(p as usize).copied(),
            }
        };
        let names: Vec<FaceName> = made.faces[..pieces]
            .iter()
            .map(|f| FaceName {
                number: u32::MAX,
                corners: f.points[..f.corners()]
                    .iter()
                    .filter_map(|&p| place(p))
                    .collect(),
                away: false,
            })
            .collect();
        let cut: Vec<u32> = made
            .away
            .iter()
            .copied()
            .filter(|n| faces.contains(n))
            .collect();
        let cut_count = cut.len();
        editor.follow_picks = Some(PickNames::of_faces(names));
        editor.ask_mode(HostEditIn::Cut {
            at: plane.at.map(|v| v.round() as i32),
            across: plane
                .across
                .map(|v| (v * f64::from(CUT_ACROSS)).round() as i32),
            faces: cut,
            exact_look,
        });
        editor.message = format!(
            "{} cut (Ctrl+Z takes it back)",
            super::words::count(cut_count, "face")
        );
        return;
    }
    let count = made.away.len();
    match editor
        .session
        .replace_faces(&mut editor.image, &made.away, &made.points, &made.faces)
    {
        Ok(changed) => {
            said(editor, Some(changed), "");
            // The pieces of the faces cut are the first of the faces added, the last of the image.
            let first = (editor.image.faces.len() - made.faces.len()) as u32;
            editor.selected = (first..first + pieces as u32).collect();
            editor.hits.clear();
            editor.picked = 0;
            editor.sync_corners();
            editor.message = format!(
                "cut: {} picked, {} laid again in all (Ctrl+Z takes it back)",
                super::words::count(pieces, "piece"),
                super::words::count(count, "face")
            );
        }
        Err(why) => editor.refuse(format!("not cut: {}", why.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_cross_or_not() {
        assert!(crossing([0.0, 0.0], [10.0, 10.0], [0.0, 10.0], [10.0, 0.0]));
        assert!(!crossing([0.0, 0.0], [1.0, 1.0], [5.0, 0.0], [5.0, 10.0]));
    }
}
