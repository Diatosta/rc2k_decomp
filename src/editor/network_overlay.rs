//! The road network overlay (View section): the places where roads meet or end, with their legs and
//! the claim order of the roads at each (1 is the strongest), and the outlines of the patches
//! (places whose regions touch). It shows what the road builder will read from the lines, and lets
//! a place be told which road runs through it (a click on the place; the box lists its roads): that
//! is kept with the lines (`PlaceOverride`) and read by the build at the next Apply.

use super::lines::{ground_of, road_lines, world};
use super::panel::Screen;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{Condition, Ui, WindowFlags};
use rc2k_core::stage_edit::image::Point;
use rc2k_core::stage_edit::lines::{Line, LinePoint, Spec};
use rc2k_core::stage_edit::road_line::Road;
use rc2k_core::stage_edit::road_network::{self, Network, PlaceKey};

/// A place's circle, a leg's line and a patch's outline.
const PLACE: u32 = 0xFF30_30FF;
const DEAD_END: u32 = 0xFFA0_A0A0;
const LEG: u32 = 0xFF40_E0FF;
const PATCH: u32 = 0xFF20_90FF;
/// How long a leg is drawn, in metres.
const LEG_LENGTH: f64 = 7.0;
/// How far above the ground the overlay is drawn, in metres.
const LIFT: f64 = 0.4;
/// A place told which road runs through it and the place that is selected.
const TOLD: u32 = 0xFF50_E050;
const SELECTED: u32 = 0xFFFF_FFFF;
/// An override no place takes, and its words.
const LOST: u32 = 0xFF00_8CFF;
const LOST_TEXT: [f32; 4] = [1.0, 0.55, 0.0, 1.0];
/// How near the mouse must be to a place to pick it, in pixels.
const PICK_RADIUS: f32 = 14.0;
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
    key: PlaceKey,
    /// Whether the place was told which road runs through it.
    told: bool,
    info: PlaceInfo,
}

/// What the box says of a place.
struct PlaceInfo {
    name: String,
    /// The roads in claim order: line number, name, and whether the road goes on through the place.
    roads: Vec<(u32, String, bool)>,
    /// The roads that may be told to run through the place (none when it has no choice).
    candidates: Vec<(u32, String)>,
    /// What stops a choice, when nothing is to choose.
    fixed: Option<&'static str>,
    runs_through: Option<u32>,
}

/// An override no place takes: where it was last seen (when its road is still there) and its words.
struct Lost {
    at: Option<Point>,
    key: PlaceKey,
    text: String,
}

/// What is shown, ready to be drawn.
#[derive(Default)]
pub struct Shown {
    places: Vec<DrawnPlace>,
    patches: Vec<Vec<Vec<Point>>>,
    patch_count: usize,
    meeting: usize,
    lost: Vec<Lost>,
}

/// The overlay's state: on or off, and what was found for which lines.
#[derive(Default)]
pub struct NetworkView {
    pub on: bool,
    built_for: Option<u32>,
    shown: Option<Result<Shown, String>>,
    /// The place chosen by a click, which the box is about.
    selected: Option<PlaceKey>,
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
    ui.text_disabled("Click a place to choose which road runs through it");
    let mut forget: Option<PlaceKey> = None;
    if let Some(Ok(shown)) = &editor.network_view.shown {
        for (n, lost) in shown.lost.iter().enumerate() {
            ui.text_colored(LOST_TEXT, &lost.text);
            if ui.button(format!("Forget it##lost{n}")) {
                forget = Some(lost.key);
            }
        }
    }
    if let Some(key) = forget {
        tell(editor, key, None);
    }
}

/// The place `key` told that `road` runs through it, or (none) left to the order again, as one step.
fn tell(editor: &mut Editor, key: PlaceKey, road: Option<u32>) {
    let after = road_network::told_place(editor.session.junctions(), key, road);
    let did = editor.session.set_junctions(&mut editor.image, after);
    let changed = did.is_some();
    super::panel::said(editor, did, "no change");
    editor.network_view.built_for = None;
    if changed {
        editor.message = match road {
            Some(road) => format!("road line {road} runs through the place (Apply builds it)"),
            None => "the place is left to the order again (Apply builds it)".to_owned(),
        };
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
    let key = editor.session.junctions().iter().fold(
        roads.iter().fold(0u32, |key, (l, _)| {
            key.rotate_left(5) ^ l.fingerprint() ^ l.id
        }),
        |key, o| {
            key.rotate_left(5) ^ o.at.road ^ o.at.way_mm as u32 ^ o.runs_through.rotate_left(16)
        },
    );
    if editor.network_view.built_for == Some(key) {
        return;
    }
    editor.network_view.built_for = Some(key);
    let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
    let shown = match roads.iter().find_map(|(l, _)| l.problem()) {
        Some(why) => Err(why),
        None => road_network::of_lines(&refs, editor.session.junctions())
            .map(|n| lay(editor, &n, &roads))
            .map_err(|e| e.0),
    };
    editor.network_view.shown = Some(shown);
}

/// The network's places on the ground of the stage.
fn lay(editor: &mut Editor, net: &Network, roads: &[(Line, Road)]) -> Shown {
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
    let label = |id: u32| {
        roads
            .iter()
            .find(|(l, _)| l.id == id)
            .map_or_else(|| format!("road {id}"), |(l, _)| l.label())
    };
    let places = net
        .places
        .iter()
        .map(|p| DrawnPlace {
            at: at(p.at),
            meeting: p.is_meeting(),
            key: p.key,
            told: p.runs_through.is_some(),
            info: info_of(p, roads, &label),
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
    let told = editor.session.junctions().to_vec();
    let lost = net
        .unmatched
        .iter()
        .zip(&net.unmatched_at)
        .map(|(&k, seen)| {
            let o = told[k];
            Lost {
                at: seen.map(at),
                key: o.at,
                text: format!(
                    "{} was told to run through a place {:.0} m along {} that no longer has it (the roads changed)",
                    label(o.runs_through),
                    f64::from(o.at.way_mm) / 1000.0,
                    label(o.at.road)
                ),
            }
        })
        .collect();
    Shown {
        places,
        patches,
        patch_count: net.patches.len(),
        meeting: net.places.iter().filter(|p| p.is_meeting()).count(),
        lost,
    }
}

/// What the box says of `place`.
fn info_of(
    place: &road_network::Place,
    roads: &[(Line, Road)],
    label: &dyn Fn(u32) -> String,
) -> PlaceInfo {
    let goes_on = |id: u32| place.legs.iter().any(|l| l.road == id && l.end.is_none());
    let main_here = place
        .order
        .iter()
        .any(|id| roads.iter().any(|(l, r)| l.id == *id && r.main));
    let through: Vec<u32> = place
        .order
        .iter()
        .copied()
        .filter(|&id| goes_on(id))
        .collect();
    let (candidates, fixed) = if main_here {
        (Vec::new(), Some("the main road always runs through"))
    } else if through.len() < 2 {
        (
            Vec::new(),
            Some("only one road goes on through here, the others end"),
        )
    } else {
        (through.iter().map(|&id| (id, label(id))).collect(), None)
    };
    PlaceInfo {
        name: place.name(),
        roads: place
            .order
            .iter()
            .map(|&id| (id, label(id), goes_on(id)))
            .collect(),
        candidates,
        fixed,
        runs_through: place.runs_through,
    }
}

/// A click at `at` on a place that joins roads picks it for the box. Whether the click was taken.
pub(super) fn click(editor: &mut Editor, screen: &Screen, at: [f32; 2]) -> bool {
    if !editor.network_view.on {
        return false;
    }
    let Some(Ok(shown)) = &editor.network_view.shown else {
        return false;
    };
    let near = shown
        .places
        .iter()
        .filter(|p| p.meeting)
        .filter_map(|p| {
            let w = screen.on_window(p.at)?;
            let d = ((w[0] - at[0]).powi(2) + (w[1] - at[1]).powi(2)).sqrt();
            (d <= PICK_RADIUS).then_some((d, p.key))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    match near {
        Some((_, key)) => {
            editor.network_view.selected = Some(key);
            true
        }
        None => false,
    }
}

/// The box of the selected place: its roads in claim order and the choice of the road that runs
/// through it.
pub(super) fn window(ui: &Ui, editor: &mut Editor) {
    if !editor.network_view.on {
        return;
    }
    let Some(key) = editor.network_view.selected else {
        return;
    };
    let Some(Ok(shown)) = &editor.network_view.shown else {
        return;
    };
    let Some(place) = shown.places.iter().find(|p| p.key.is_place_of(key)) else {
        editor.network_view.selected = None;
        return;
    };
    let mut open = true;
    let mut choice: Option<Option<u32>> = None;
    ui.window("Place where roads meet###network_place")
        .opened(&mut open)
        .flags(WindowFlags::NO_SAVED_SETTINGS | WindowFlags::ALWAYS_AUTO_RESIZE)
        .position(
            [ui.current_font_size() * 2.0, ui.current_font_size() * 8.0],
            Condition::FirstUseEver,
        )
        .build(|| {
            let info = &place.info;
            ui.text(format!(
                "A {} at {:.0} m along {}",
                info.name,
                f64::from(place.key.way_mm) / 1000.0,
                info.roads
                    .iter()
                    .find(|r| r.0 == place.key.road)
                    .map_or_else(|| format!("road {}", place.key.road), |r| r.1.clone())
            ));
            ui.text_disabled("Roads, the one that runs through first:");
            for (n, (_, name, goes_on)) in info.roads.iter().enumerate() {
                ui.text(format!(
                    "{}. {name}{}",
                    n + 1,
                    if *goes_on { "" } else { " (ends here)" }
                ));
            }
            if let Some(why) = info.fixed {
                ui.text_disabled(why);
                return;
            }
            if ui.radio_button_bool(
                "Automatic (older line, main road first)##net_auto",
                info.runs_through.is_none(),
            ) {
                choice = Some(None);
            }
            for (id, name) in &info.candidates {
                if ui.radio_button_bool(
                    format!("{name} runs through##net_run{id}"),
                    info.runs_through == Some(*id),
                ) {
                    choice = Some(Some(*id));
                }
            }
        });
    if !open {
        editor.network_view.selected = None;
    }
    if let Some(road) = choice {
        tell(editor, key, road);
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
        if place.told {
            list.add_circle(centre, r * 1.9, TOLD)
                .thickness(2.5)
                .build();
        }
        if view.selected.is_some_and(|k| k.is_place_of(place.key)) {
            list.add_circle(centre, r * 2.8, SELECTED)
                .thickness(2.0)
                .build();
        }
    }
    // An override no place takes: a ring where its road was.
    for lost in &shown.lost {
        if let Some(at) = lost.at
            && near(at)
            && let Some(centre) = screen.on_window(at)
        {
            list.add_circle(centre, r * 2.4, LOST)
                .thickness(3.0)
                .build();
        }
    }
}
