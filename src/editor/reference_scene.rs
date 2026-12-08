//! The reference pictures drawn in the 3D scene, as a textured polygon with the depth buffer:
//! behind the stage's faces in an orthographic view of the picture's side (seen where no face is),
//! and on its plane in the world in a perspective view (hidden by the faces before it).
//!
//! The panel's frame says which pictures the next scene frame draws (`ask`, from what the editor
//! holds). The scene lays them with the view it is drawing, so that a picture never trails the
//! camera: one behind the faces right after the sky (`After::Sky`: the faces are drawn over it),
//! the others once the faces are drawn (`After::Faces`).

use super::reference_images::{Level, Look, look, plane_of, resolve};
use super::state::Editor;
use crate::race::view_scratch::ViewScratch;
use rc2k_core::scene::render_states::{PictureDepth, scene_picture};
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::references::Reference;
use rc2k_core::stage_edit::view::Projection;
use std::sync::Mutex;

/// The depth a picture behind the faces is written at: the far end of the depth buffer, so that every
/// face drawn after it is before it.
const BEHIND_DEPTH: f32 = 0.999_9;

/// The farthest depth a picture on its plane is laid at, so that the far part of a plane is drawn.
const FARTHEST_DEPTH: f32 = 0.999_99;

/// The 1/w of every vertex of an orthographic view, and the factor of a perspective view's
/// (`scene::draw_polygon`'s own).
const ORTHOGRAPHIC_RHW: f32 = 0.02;
const W_FACTOR: f32 = crate::race::overlay_store::W_FACTOR;

/// When in the scene's drawing a picture is laid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    /// After the sky, before the stage's faces.
    Sky,
    /// After the faces and the objects.
    Faces,
}

/// A picture the next scene frame lays.
#[derive(Clone, Debug)]
struct Asked {
    level: Level,
    reference: Reference,
    /// Behind the faces in an orthographic view: the picture is put at the far end of the depth
    /// buffer, whatever its plane; else it is on its plane.
    behind: bool,
    after: After,
    depth: PictureDepth,
}

static ASKED: Mutex<Vec<Asked>> = Mutex::new(Vec::new());

fn asked() -> std::sync::MutexGuard<'static, Vec<Asked>> {
    ASKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The pictures the scene lays from now on: what the view shows of the editor's list.
pub(super) fn ask(editor: &Editor) {
    let mut now = Vec::new();
    let level_of = |entry: &Reference| -> Option<Level> {
        let file = resolve(editor, &entry.path).ok()?;
        match look(&file) {
            Look::Ready { level, .. } => Some(level),
            _ => None,
        }
    };
    let drawn = |entry: &&Reference| entry.visible && !entry.path.is_empty();
    if let Some(side) = editor.views.side(&editor.camera) {
        // An orthographic view of a side: that side's picture, when it is set behind the faces. With
        // the wireframe on it is seen over the faces, between the lines.
        if let Some(entry) = editor
            .refs
            .list
            .get(side)
            .filter(drawn)
            .filter(|r| r.behind)
            && let Some(level) = level_of(entry)
        {
            // The plane is put where the view looks, so that it is ahead of the eye whatever
            // depth the picture's own plane has.
            let mut reference = entry.clone();
            reference.depth = plane_of(&editor.views, side).1;
            let (after, depth) = if editor.wireframe {
                (After::Faces, PictureDepth::Over)
            } else {
                (After::Sky, PictureDepth::Writes)
            };
            now.push(Asked {
                level,
                reference,
                behind: true,
                after,
                depth,
            });
        }
    } else if !editor.views.is_ortho() {
        for entry in editor
            .refs
            .list
            .items
            .iter()
            .filter(drawn)
            .filter(|r| r.perspective)
        {
            if let Some(level) = level_of(entry) {
                now.push(Asked {
                    level,
                    reference: entry.clone(),
                    behind: false,
                    after: After::Faces,
                    depth: if editor.wireframe {
                        PictureDepth::Over
                    } else {
                        PictureDepth::Tested
                    },
                });
            }
        }
    }
    *asked() = now;
}

/// A picture let go: it is not drawn again.
pub(super) fn forgotten(level: Level) {
    asked().retain(|a| a.level.id != level.id);
}

/// Lays the pictures asked for at this `after` of the drawing of `view`, noted by part `part`;
/// `matrix` is the view's matrix.
pub fn draw(
    part: &crate::scene::scratch_store::PartScratch,
    view: &ViewScratch,
    matrix: [f32; 16],
    after: After,
) {
    let now: Vec<Asked> = asked()
        .iter()
        .filter(|a| a.after == after)
        .cloned()
        .collect();
    if now.is_empty() {
        return;
    }
    let (projection, one_over_farthest, orthographic) = {
        let window = view.polygon.window.borrow();
        (
            Projection::new(matrix, window.view_scale, window.view_centre)
                .with_divisor(window.ortho_divisor),
            window.one_over_farthest,
            window.ortho_divisor > 0.0,
        )
    };
    for picture in now {
        if picture.behind != orthographic {
            // The view changed since the panel's frame asked.
            continue;
        }
        let Some(note) = crate::draw_calls::texture_store::levels::picture_note(
            picture.level.id,
            picture.level.width,
            picture.level.height,
        ) else {
            continue;
        };
        let aspect = f64::from(picture.level.file_height) / f64::from(picture.level.file_width);
        let corners = picture.reference.world_corners(aspect, f64::from(UNIT));
        let alpha = (picture.reference.opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
        let colour = alpha << 24 | 0x00FF_FFFF;
        let vertices: Vec<crate::render::rasteriser::Vertex> = projection
            .project_textured(&corners)
            .iter()
            .map(|seen| {
                let depth = if picture.behind {
                    BEHIND_DEPTH
                } else {
                    (seen.depth as f32 * one_over_farthest).clamp(f32::MIN_POSITIVE, FARTHEST_DEPTH)
                };
                let rhw = if orthographic {
                    ORTHOGRAPHIC_RHW
                } else {
                    W_FACTOR / depth
                };
                [
                    (seen.at[0] as f32).to_bits(),
                    (seen.at[1] as f32).to_bits(),
                    depth.to_bits(),
                    rhw.to_bits(),
                    colour,
                    0,
                    (seen.uv[0] as f32).to_bits(),
                    (seen.uv[1] as f32).to_bits(),
                ]
            })
            .collect();
        let states: Vec<(u32, u32)> = scene_picture(picture.depth)
            .iter()
            .map(|s| (s.state, s.value))
            .collect();
        crate::draw_calls::fans::note_fan::draw_picture_fan(part, &vertices, note, &states);
    }
}
