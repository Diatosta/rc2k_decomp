//! The road line's preview: while a road line is being edited and before Apply, a see-through shaded
//! picture of the road, its kerbs and sidewalks, the verges and the ground beside them, laid over the
//! stage where Apply would put them. It is built (the same `road_line::build` Apply runs) when the
//! line or its settings change, which is when a point is released, not while one is dragged, and is
//! switched by the Lines tool's panel.

use super::panel::Screen;
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::EditError;
use rc2k_core::stage_edit::image::{Point, is_drawn};
use rc2k_core::stage_edit::lines::{Line, Spec};
use rc2k_core::stage_edit::road_line::Band;
use rc2k_core::stage_edit::trouble::Where;

/// How much of its colour a face of the preview shows.
const FILL: f32 = 0.62;
/// How much of its colour the outline of a face shows.
const EDGE: f32 = 0.95;
/// How dark a face turned from the light is (of full), and the light's direction in the window's
/// view (right, up, away).
const LEAST_LIGHT: f32 = 0.6;
const LIGHT: [f64; 3] = [-0.4, 0.7, -0.6];
/// The most faces drawn in a frame (the nearest ones: a long road has many more).
const MOST_DRAWN: usize = 12_000;

/// A face of the preview: its corners (three or four) and what it is.
struct Piece {
    corners: Vec<Point>,
    band: Band,
}

/// A face of the preview as it is drawn: its depth, its corners in the window, how lit it is, its
/// band and whether it is in the stretch at fault.
type Shown = (f64, Vec<[f32; 2]>, f32, Band, bool);

/// The preview's state: whether it is on, and what was built for which line.
pub struct Preview {
    pub on: bool,
    /// The check number of the line the pieces (or the refusal) are of.
    built_for: Option<u32>,
    /// Whether the picture is of the roads as they were at the last look (`refresh`).
    current: bool,
    pieces: Vec<Piece>,
    /// Why the roads as they are now cannot be previewed: the pieces are then the last that could.
    problem: Option<String>,
    /// The place the problem (the preview's or Apply's refusal) is at: marked in every view, and the
    /// stretch of road round it drawn in red.
    place: Option<Where>,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            on: true,
            built_for: None,
            current: false,
            pieces: Vec::new(),
            problem: None,
            place: None,
        }
    }
}

impl Preview {
    /// Why the road line cannot be previewed, if it cannot (shown in the panel).
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Whether the picture (or the refusal) shown is of the roads as they are now.
    pub fn is_current(&self) -> bool {
        self.current
    }

    /// The place on a road line the problem is at, when the refusal told one.
    pub fn place(&self) -> Option<Where> {
        self.place
    }

    /// Sets the place the problem is at (none when there is none or it is mended).
    pub fn set_place(&mut self, place: Option<Where>) {
        self.place = place;
    }
}

/// The colour of a band, red green blue.
fn colour(band: Band) -> [f32; 3] {
    match band {
        Band::Road => [0.55, 0.6, 0.7],
        Band::Verge => [0.55, 0.75, 0.35],
        Band::Ground => [0.35, 0.65, 0.3],
        Band::Sidewalk => [0.95, 0.85, 0.55],
        Band::Kerb => [1.0, 0.55, 0.3],
        Band::Water => [0.25, 0.5, 0.95],
    }
}

/// Whether the preview is on for the road line being edited: the Lines tool is up and a road line is
/// being edited that was not applied as it is (what Apply made is the stage already; the roads of
/// the stage are previewed together, as Apply lays them).
fn previewed(editor: &Editor) -> bool {
    if !editor.lines.preview.on || editor.tool != Tool::Line {
        return false;
    }
    let roads = super::lines::road_lines(editor);
    editor
        .lines
        .current
        .and_then(|id| editor.session.line(id))
        .is_some_and(|l| matches!(l.spec, Spec::Road(_)))
        && roads.iter().any(|l| !l.is_built())
}

/// Builds the preview of the stage's roads when they changed since the last one.
pub(super) fn refresh(editor: &mut Editor) {
    if !previewed(editor) {
        return;
    }
    // A point being dragged is not a change yet: the preview follows when it is let go.
    if editor.lines.drag.as_ref().is_some_and(|d| d.moving) {
        return;
    }
    // The roads with fewer than two points are not roads yet.
    let roads: Vec<_> = super::lines::road_lines(editor)
        .into_iter()
        .filter(|l| l.points.len() >= 2 || editor.lines.current == Some(l.id))
        .map(|l| match editor.lines.grab {
            // A grab in progress is shown in the preview: the road as it would be if kept.
            Some(ref grab) if grab.line == l.id => Line {
                points: super::lines::shown_points(editor, l),
                ..l.clone()
            },
            _ => l.clone(),
        })
        .collect();
    let key = editor.session.junctions().iter().fold(
        roads
            .iter()
            .fold(0u32, |key, l| key.rotate_left(5) ^ l.fingerprint() ^ l.id),
        |key, o| {
            key.rotate_left(5) ^ o.at.road ^ o.at.way_mm as u32 ^ o.runs_through.rotate_left(16)
        },
    );
    editor.lines.preview.current = editor.lines.preview.built_for == Some(key);
    if editor.lines.preview.current {
        return;
    }
    let pieces = match roads.iter().find_map(Line::problem) {
        Some(why) => Err(EditError::new(why)),
        None => {
            let inputs = super::road_job::Inputs {
                now: roads
                    .iter()
                    .filter_map(|l| match l.spec {
                        Spec::Road(r) => Some((l.clone(), r)),
                        _ => None,
                    })
                    .collect(),
                was: None,
                gates: None,
                pictures: Default::default(),
                told: editor.session.junctions().to_vec(),
            };
            // Built on a thread of its own (a very long road takes a while): the last picture
            // stays until the new one is there.
            let jobs = &mut editor.lines.jobs;
            match jobs.take_preview(&inputs) {
                Some(Ok(output)) => {
                    let built = output.built;
                    Ok(built
                        .bands
                        .iter()
                        .enumerate()
                        .filter_map(|(n, &band)| {
                            let face = built.image.faces.get(n)?;
                            is_drawn(face).then(|| Piece {
                                corners: built.image.corners(face),
                                band,
                            })
                        })
                        .collect())
                }
                Some(Err(why)) => Err(why),
                None => {
                    // An Apply that is being built is not given up for a preview.
                    if jobs.apply_progress().is_none()
                        && !jobs.is_running(&inputs, super::road_job::Purpose::Preview)
                    {
                        jobs.start(inputs, super::road_job::Purpose::Preview);
                    }
                    return;
                }
            }
        }
    };
    let preview = &mut editor.lines.preview;
    preview.built_for = Some(key);
    preview.current = true;
    // A refusal keeps the last picture, so that the road does not vanish while the panel says why.
    match pieces {
        Ok(pieces) => {
            preview.pieces = pieces;
            preview.problem = None;
            preview.place = None;
        }
        Err(why) => {
            preview.problem = Some(why.0);
            preview.place = why.1;
        }
    }
}

/// Draws the preview, far faces first so that near ones cover them.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let preview = &editor.lines.preview;
    if !previewed(editor) {
        return;
    }
    let display = ui.io().display_size();
    let place = preview.place();
    let mut shown: Vec<Shown> = Vec::new();
    for piece in &preview.pieces {
        let seen: Option<Vec<[f64; 3]>> = piece
            .corners
            .iter()
            .map(|&p| screen.projection.project_deep(p))
            .collect();
        let Some(seen) = seen.filter(|s| s.len() >= 3) else {
            continue;
        };
        let corners: Vec<[f32; 2]> = seen
            .iter()
            .map(|p| [p[0] as f32 * screen.scale[0], p[1] as f32 * screen.scale[1]])
            .collect();
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for c in &corners {
            for k in 0..2 {
                low[k] = low[k].min(c[k]);
                high[k] = high[k].max(c[k]);
            }
        }
        if high[0] < 0.0 || high[1] < 0.0 || low[0] > display[0] || low[1] > display[1] {
            continue;
        }
        let depth = seen.iter().map(|p| p[2]).sum::<f64>() / seen.len() as f64;
        let red =
            place.is_some_and(|place| super::problem_spot::in_stretch(&place, &piece.corners));
        shown.push((depth, corners, shade(&seen), piece.band, red));
    }
    if shown.len() > MOST_DRAWN {
        shown.select_nth_unstable_by(MOST_DRAWN, |a, b| a.0.total_cmp(&b.0));
        shown.truncate(MOST_DRAWN);
    }
    shown.sort_by(|a, b| b.0.total_cmp(&a.0));
    let list = ui.get_background_draw_list();
    for (_, corners, light, band, red) in &shown {
        // The stretch of road at fault is red, the rest keeps the bands' colours.
        let c = if *red {
            [
                super::problem_spot::RED[0],
                super::problem_spot::RED[1],
                super::problem_spot::RED[2],
            ]
        } else {
            colour(*band)
        };
        let fill = [c[0] * light, c[1] * light, c[2] * light, FILL];
        // A quadrilateral of the course is two triangles (0 1 2) and (1 3 2).
        if let [a, b, c2, d] = corners[..] {
            list.add_triangle(a, b, c2, fill).filled(true).build();
            list.add_triangle(b, d, c2, fill).filled(true).build();
        } else if let [a, b, c2] = corners[..] {
            list.add_triangle(a, b, c2, fill).filled(true).build();
        }
        // The outline, in the band's colour at full strength, as the objects' ghost has.
        let ring: Vec<[f32; 2]> = match corners[..] {
            [a, b, c2, d] => vec![a, b, d, c2],
            _ => corners.clone(),
        };
        list.add_polyline(ring, [c[0], c[1], c[2], EDGE])
            .closed(true)
            .thickness(1.0)
            .build();
    }
}

/// How lit a face seen as `corners` (the window's x and y, and the depth) is: its normal against the
/// light, from either side.
fn shade(corners: &[[f64; 3]]) -> f32 {
    let [a, b, c] = [corners[0], corners[1], corners[2]];
    let (u, v) = (
        [b[0] - a[0], -(b[1] - a[1]), b[2] - a[2]],
        [c[0] - a[0], -(c[1] - a[1]), c[2] - a[2]],
    );
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    let dot = (n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2]) / length;
    LEAST_LIGHT + (1.0 - LEAST_LIGHT) * dot.abs().min(1.0) as f32
}
