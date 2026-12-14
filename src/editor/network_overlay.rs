//! The road network overlay (View section): the places where roads meet or end, with their legs and
//! the claim order of the roads at each (1 is the strongest), and the outlines of the patches
//! (places whose regions touch). It only shows what the road builder will read from the lines; it
//! changes nothing.

use super::lines::{ground_of, road_lines, world};
use super::panel::Screen;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::image::Point;
use rc2k_core::stage_edit::lines::{Line, LinePoint, Spec};
use rc2k_core::stage_edit::road_line::Road;
use rc2k_core::stage_edit::road_network::{self, Network};

/// A place's circle, a leg's line and a patch's outline.
const PLACE: u32 = 0xFF30_30FF;
const DEAD_END: u32 = 0xFFA0_A0A0;
const LEG: u32 = 0xFF40_E0FF;
const PATCH: u32 = 0xFF20_90FF;
/// How long a leg is drawn, in metres.
const LEG_LENGTH: f64 = 7.0;
/// How far above the ground the overlay is drawn, in metres.
const LIFT: f64 = 0.4;
/// The places and patches within this many metres of the camera on the plan are drawn.
const DRAW_RADIUS: f64 = 250.0;

struct DrawnLeg {
    tip: Point,
    order: usize,
}

struct DrawnPlace {
    at: Point,
    meeting: bool,
    legs: Vec<DrawnLeg>,
}

/// What is shown, ready to be drawn.
#[derive(Default)]
pub struct Shown {
    places: Vec<DrawnPlace>,
    patches: Vec<Vec<Vec<Point>>>,
    patch_count: usize,
    meeting: usize,
}

/// The overlay's state: on or off, and what was found for which lines.
#[derive(Default)]
pub struct NetworkView {
    pub on: bool,
    built_for: Option<u32>,
    shown: Option<Result<Shown, String>>,
}

/// The checkbox of the View section, and the count while the overlay is on.
pub(super) fn section(ui: &Ui, editor: &mut Editor) {
    if ui.checkbox("Road network", &mut editor.network_view.on) {
        editor.network_view.built_for = None;
    }
    if !editor.network_view.on {
        return;
    }
    match &editor.network_view.shown {
        Some(Ok(s)) => ui.text_disabled(format!(
            "{} where roads meet, {} (1 = the road that wins)",
            super::words::count(s.meeting, "place"),
            super::words::count(s.patch_count, "patch")
        )),
        Some(Err(why)) => ui.text_disabled(format!("not worked out: {why}")),
        None => {}
    }
}

/// Works the network out again when the lines changed (while the overlay is on).
pub(super) fn refresh(editor: &mut Editor) {
    if !editor.network_view.on {
        editor.network_view.shown = None;
        editor.network_view.built_for = None;
        return;
    }
    if editor.lines.drag.as_ref().is_some_and(|d| d.moving) {
        return;
    }
    let roads: Vec<(Line, Road)> = road_lines(editor)
        .into_iter()
        .filter(|l| l.points.len() >= 2)
        .filter_map(|l| match l.spec {
            Spec::Road(r) => Some((l.clone(), r)),
            _ => None,
        })
        .collect();
    let key = roads.iter().fold(0u32, |key, (l, _)| {
        key.rotate_left(5) ^ l.fingerprint() ^ l.id
    });
    if editor.network_view.built_for == Some(key) {
        return;
    }
    editor.network_view.built_for = Some(key);
    let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
    let shown = match roads.iter().find_map(|(l, _)| l.problem()) {
        Some(why) => Err(why),
        None => road_network::of_lines(&refs, &[])
            .map(|n| lay(editor, &n))
            .map_err(|e| e.0),
    };
    editor.network_view.shown = Some(shown);
}

/// The network's places on the ground of the stage.
fn lay(editor: &mut Editor, net: &Network) -> Shown {
    let ground = ground_of(editor);
    let at = |p: [f64; 2]| -> Point {
        world(
            &ground,
            &LinePoint::new(
                (p[0] * 1000.0).round() as i32,
                (p[1] * 1000.0).round() as i32,
            ),
            LIFT,
        )
    };
    let places = net
        .places
        .iter()
        .map(|p| DrawnPlace {
            at: at(p.at),
            meeting: p.is_meeting(),
            legs: p
                .legs
                .iter()
                .map(|l| {
                    let a = l.angle.to_radians();
                    DrawnLeg {
                        tip: at([
                            p.at[0] + LEG_LENGTH * rc2k_core::math::portable::cos(a),
                            p.at[1] + LEG_LENGTH * rc2k_core::math::portable::sin(a),
                        ]),
                        order: l.order,
                    }
                })
                .collect(),
        })
        .collect();
    let patches = net
        .patches
        .iter()
        .map(|p| {
            p.outline
                .iter()
                .map(|ring| ring.iter().map(|&v| at(v)).collect())
                .collect()
        })
        .collect();
    Shown {
        places,
        patches,
        patch_count: net.patches.len(),
        meeting: net.places.iter().filter(|p| p.is_meeting()).count(),
    }
}

/// Draws the places, their legs with the order numbers, and the patches' outlines.
pub(super) fn draw(ui: &Ui, screen: &Screen, editor: &Editor) {
    let view = &editor.network_view;
    let Some(Ok(shown)) = view.shown.as_ref().filter(|_| view.on) else {
        return;
    };
    let focus = editor.views.focus(&editor.camera);
    let unit = f64::from(rc2k_core::stage_edit::image::UNIT);
    let near = |p: Point| {
        let (dx, dz) = (
            f64::from(p[0]) / unit - focus[0],
            f64::from(p[2]) / unit - focus[2],
        );
        dx * dx + dz * dz <= DRAW_RADIUS * DRAW_RADIUS
    };
    let list = ui.get_background_draw_list();
    for ring in shown.patches.iter().flatten() {
        if !ring.first().is_some_and(|&p| near(p)) {
            continue;
        }
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            if let Some((a, b)) = screen.segment(a, b) {
                list.add_line(a, b, PATCH).thickness(1.5).build();
            }
        }
    }
    let r = ui.current_font_size() * 0.35;
    for place in shown.places.iter().filter(|p| near(p.at)) {
        let Some(centre) = screen.on_window(place.at) else {
            continue;
        };
        for leg in &place.legs {
            if let Some((a, b)) = screen.segment(place.at, leg.tip) {
                list.add_line(a, b, LEG).thickness(2.0).build();
            }
            if place.meeting
                && let Some(tip) = screen.on_window(leg.tip)
            {
                list.add_text(tip, LEG, format!("{}", leg.order + 1));
            }
        }
        let colour = if place.meeting { PLACE } else { DEAD_END };
        list.add_circle(centre, r, colour).filled(true).build();
    }
}
