//! The stage past the game's draw distance, in the normal camera view. The game's own scene draws
//! only the grid of cells round the camera (at most 32 by 32 cells of 32 units, a few thousand faces
//! in its sorting tables), and a stage is some kilometres long, so the faces beyond the grid are
//! drawn by the editor itself over the scene, flat in the colour of what each is (as the whole-stage
//! view does), back to front and fading into haze with the distance. What this costs: the far faces
//! have no textures or lights, they are drawn over the scene, so a near hill or tree does not hide
//! them, and the window's draw list takes at most `MOST_FACES` of them a frame (the nearest).

use super::overview::{paint, shade};
use super::state::Editor;
use dear_imgui_rs::{DrawFlags, Ui};
use rc2k_core::stage_edit::describe::classify;
use rc2k_core::stage_edit::image::{FaceBytes, MARKER, Point, UNIT, is_drawn};
use rc2k_core::stage_edit::overview::Bounds;

/// The most far faces drawn in a frame.
pub const MOST_FACES: usize = 40_000;

/// The side of a cell of the game's grid, in units.
pub const CELL: f64 = 32.0;

/// How far past the grid's edge, in units, the haze takes to reach its full strength.
const HAZE_RANGE: f64 = 3000.0;

/// The most of a face's colour the haze takes.
const HAZE_STRENGTH: f32 = 0.65;

/// The haze's colour.
const HAZE: [f32; 3] = [0.62, 0.7, 0.8];

/// A face of the stage that may be drawn past the grid.
pub struct Far {
    centre: [f64; 3],
    corners: [Point; 4],
    count: usize,
    colour: [f32; 3],
}

/// Every face of the stage with a colour, in the places the editor shows them.
pub(super) fn gather(
    editor: &Editor,
    surface_of: &mut dyn FnMut(&FaceBytes) -> Option<u8>,
) -> Vec<Far> {
    let bounds = Bounds::of(editor.image.points.iter().copied());
    let height_of = |y: f64| {
        bounds.map_or(0.0, |b| {
            (y - b.least[1]) / (b.most[1] - b.least[1]).max(1.0)
        })
    };
    let unit = f64::from(UNIT);
    let mut out = Vec::new();
    for (n, face) in editor.image.faces.iter().enumerate() {
        if face[0] == MARKER || !is_drawn(face) || editor.session.is_removed(n as u32) {
            continue;
        }
        let shown = editor.shown_corners(face);
        if shown.len() < 3 {
            continue;
        }
        let class = classify(&editor.image, face, surface_of(face));
        let Some((base, _)) = paint(class) else {
            continue;
        };
        let count = shown.len().min(4);
        let mut corners = [[0; 3]; 4];
        corners[..count].copy_from_slice(&shown[..count]);
        let centre: [f64; 3] = std::array::from_fn(|k| {
            shown[..count].iter().map(|p| f64::from(p[k])).sum::<f64>() / count as f64 / unit
        });
        let colour = shade(base, height_of(centre[1]));
        out.push(Far {
            centre,
            corners,
            count,
            colour: [colour[0], colour[1], colour[2]],
        });
    }
    out
}

/// What a frame drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// The faces drawn.
    pub drawn: usize,
    /// The faces past the grid that were in front of the camera (some are left out past the most).
    pub candidates: usize,
}

/// Draws the faces of `far` that lie beyond `inside` units (square, in the ground's two axes) of the
/// camera at `eye` looking along `ahead`, back to front. `project` gives a place of the stage in the
/// window's pixels, none behind the camera.
pub(super) fn draw(
    ui: &Ui,
    far: &[Far],
    eye: [f64; 3],
    ahead: [f64; 3],
    inside: f64,
    project: &dyn Fn(Point) -> Option<[f32; 2]>,
) -> Drawn {
    struct Piece {
        distance: f64,
        corners: [[f32; 2]; 4],
        count: usize,
        colour: [f32; 4],
    }
    let display = ui.io().display_size();
    let mut pieces: Vec<(f64, &Far)> = far
        .iter()
        .filter_map(|f| {
            let d = [
                f.centre[0] - eye[0],
                f.centre[1] - eye[1],
                f.centre[2] - eye[2],
            ];
            if d[0].abs().max(d[2].abs()) < inside {
                return None;
            }
            // In front of the camera (the faces' corners are checked again when they are placed).
            let along = d[0] * ahead[0] + d[1] * ahead[1] + d[2] * ahead[2];
            (along > 0.0).then_some((d[0] * d[0] + d[1] * d[1] + d[2] * d[2], f))
        })
        .collect();
    let candidates = pieces.len();
    if pieces.len() > MOST_FACES {
        pieces.select_nth_unstable_by(MOST_FACES, |a, b| a.0.total_cmp(&b.0));
        pieces.truncate(MOST_FACES);
    }
    let mut placed: Vec<Piece> = Vec::with_capacity(pieces.len());
    for (square, f) in pieces {
        let mut corners = [[0.0f32; 2]; 4];
        let mut whole = true;
        for (k, p) in f.corners[..f.count].iter().enumerate() {
            match project(*p) {
                Some(at) => corners[k] = at,
                None => {
                    whole = false;
                    break;
                }
            }
        }
        if !whole {
            continue;
        }
        // A quad's corners are 0, 1, 2, 3 across (a Z): going round it is 0, 1, 3, 2.
        if f.count == 4 {
            corners.swap(2, 3);
        }
        let used = &corners[..f.count];
        if used.iter().all(|p| p[0] < 0.0)
            || used.iter().all(|p| p[1] < 0.0)
            || used.iter().all(|p| p[0] > display[0])
            || used.iter().all(|p| p[1] > display[1])
        {
            continue;
        }
        let distance = square.sqrt();
        let haze = (((distance - inside) / HAZE_RANGE).clamp(0.0, 1.0) as f32) * HAZE_STRENGTH;
        let colour = std::array::from_fn(|k| {
            if k < 3 {
                f.colour[k] * (1.0 - haze) + HAZE[k] * haze
            } else {
                1.0
            }
        });
        placed.push(Piece {
            distance,
            corners,
            count: f.count,
            colour,
        });
    }
    // Farther first: what is nearer covers it.
    placed.sort_by(|a, b| b.distance.total_cmp(&a.distance));
    let list = ui.get_background_draw_list();
    list.with_draw_flags(DrawFlags::AA_FILL, false, || {
        for p in &placed {
            if p.count == 3 {
                list.add_triangle(p.corners[0], p.corners[1], p.corners[2], p.colour)
                    .filled(true)
                    .build();
            } else {
                list.add_quad_filled(
                    p.corners[0],
                    p.corners[1],
                    p.corners[2],
                    p.corners[3],
                    p.colour,
                );
            }
        }
    });
    Drawn {
        drawn: placed.len(),
        candidates,
    }
}
