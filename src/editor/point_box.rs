//! The Lines tool's two things at the road point: the fields of the chosen point in a small box
//! beside it in the view (its height, bend radius or kerb radius, and road width), and the
//! junction palette (a T, a crossroads, a square corner, a bend) that sets a junction on it. Both are
//! windows, drawn with the editor's other windows (the point's place in the view is found with the
//! lines' own drawing, `track`). The rules are `rc2k_core::stage_edit::junction_place` and
//! `line_tool`; the Item panel keeps the same fields.

use super::panel::Screen;
use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{Condition, ItemHoveredFlags, Ui, WindowFlags};
use rc2k_core::stage_edit::junction_place::{self, Junction, KERB_RADIUS, Side};
use rc2k_core::stage_edit::line_tool::{self, ReachSide};
use rc2k_core::stage_edit::lines::{Line, Spec};
use rc2k_core::stage_edit::road_height;
use rc2k_core::stage_edit::road_line::{self, Road, point_facts};
use rc2k_core::stage_edit::road_looks::{PictureTurn, PictureTurns, Strip};
use rc2k_core::stage_edit::ui_scale::UiSettings;

/// The colour of a refusal.
const REFUSED: [f32; 4] = [1.0, 0.45, 0.4, 1.0];
/// How far from the point the box stands, in font heights, and its width (the display edge keeps it).
const OFFSET: f32 = 1.4;
const WIDTH: f32 = 22.0;
const HEIGHT: f32 = 10.5 + 4.0 * SLIDER_LINE + 3.0 * TURN_LINE;
/// The room a picture turn's choice takes, in font heights.
const TURN_LINE: f32 = 1.7;
/// The room a slider under a field takes, in font heights, and its width.
const SLIDER_LINE: f32 = 1.7;
const SLIDER_WIDTH: f32 = 18.0;
/// The room a refusal under the fields takes, in font heights.
const REFUSAL_LINES: f32 = 6.0;

/// The state of the box and the palette.
pub struct PointBox {
    /// Where the chosen road point is in the window (set each frame the view is drawn).
    at: Option<[f32; 2]>,
    /// F2 asked for the first field.
    pub focus: bool,
    /// The side a T's side road leaves on, and the kerb radius a junction is given, in metres.
    side: Side,
    kerb: f64,
    /// Why a palette button the mouse is on cannot be used (shown at the point).
    refusal: Option<String>,
    /// The slider being dragged (its id) and where it stands, in metres, until it is let go.
    drag: Option<(&'static str, f32)>,
}

impl Default for PointBox {
    fn default() -> Self {
        Self {
            at: None,
            focus: false,
            side: Side::Right,
            kerb: f64::from(KERB_RADIUS) / 1000.0,
            refusal: None,
            drag: None,
        }
    }
}

/// The road line being edited, its settings and the one point chosen on it.
fn chosen_road_point(editor: &Editor) -> Option<(&Line, Road, usize)> {
    if editor.tool != Tool::Line {
        return None;
    }
    let line = super::lines::current(editor)?;
    let Spec::Road(road) = line.spec else {
        return None;
    };
    let mut chosen = editor.lines.selected.iter();
    let (&k, None) = (chosen.next()?, chosen.next()) else {
        return None;
    };
    (k < line.points.len()).then_some((line, road, k))
}

/// Finds where the chosen point is in the view this frame (the box follows it).
pub(super) fn track(screen: &Screen, editor: &mut Editor) {
    let at = chosen_road_point(editor).and_then(|(line, _, k)| {
        let ground = super::lines::ground_of_ref(editor);
        let shown = super::lines::shown_points(editor, line);
        super::lines::on_window(screen, &ground, shown.get(k)?)
    });
    editor.lines.point_box.at = at;
}

/// The two windows.
pub(super) fn windows(ui: &Ui, editor: &mut Editor) {
    if editor.tool != Tool::Line {
        return;
    }
    palette(ui, editor);
    fields(ui, editor);
    editor.lines.point_box.refusal = None;
}

/// What the box edits: the fields' values now, read from the line.
struct Values {
    label: String,
    height: f64,
    fixed: bool,
    /// Whether the fixed height is a bump, and its reach before and after, in metres.
    bump: bool,
    reach: [f64; 2],
    radius: Option<f64>,
    kerb: Option<f64>,
    /// Whether the point is a split, for a point of the main road between its ends.
    split: Option<bool>,
    width: f64,
    /// How the pictures beside the road are turned against it from the point on.
    turns: PictureTurns,
    way: f64,
    least_radius: f64,
    k: usize,
}

fn values_of(line: &Line, road: Road, k: usize) -> Option<Values> {
    let facts = point_facts(line, &road, k)?;
    let p = line.points[k];
    let ends = k == 0 || k + 1 == line.points.len();
    Some(Values {
        label: format!("Point {} of {}", k + 1, line.label()),
        height: facts.height,
        fixed: p.height.is_some(),
        bump: p.bump,
        reach: [p.reach_before, p.reach_after]
            .map(|r| f64::from(r.unwrap_or(road_height::DEFAULT_REACH)) / 1000.0),
        // A bend and a square corner are one or the other, never on an end.
        radius: (p.corner.is_none() && !ends)
            .then(|| p.radius.map_or(0.0, |r| f64::from(r) / 1000.0)),
        kerb: line_tool::kerb_field(line, &road, k).map(|c| f64::from(c) / 1000.0),
        split: (road.main && !ends).then_some(p.split),
        width: facts.cross.half * 2.0,
        turns: facts.cross.turns,
        way: facts.way,
        least_radius: road_line::least_radius(&road),
        k,
    })
}

/// The box beside the chosen road point.
fn fields(ui: &Ui, editor: &mut Editor) {
    let Some(at) = editor.lines.point_box.at else {
        return;
    };
    let Some(values) = chosen_road_point(editor).and_then(|(l, r, k)| values_of(l, r, k)) else {
        return;
    };
    let size = ui.current_font_size();
    let [width, height] = ui.io().display_size();
    let refusal = editor.lines.point_box.refusal.clone().or_else(|| {
        editor
            .lines
            .preview
            .on
            .then(|| editor.lines.preview.problem().map(str::to_owned))
            .flatten()
    });
    // Right of the point and below it; left of it when the display's edge is in the way.
    let right = at[0] + size * OFFSET;
    let place = [
        if right + size * WIDTH > width {
            (at[0] - size * OFFSET - size * WIDTH).max(0.0)
        } else {
            right
        },
        // A refusal under the fields makes the box taller.
        (at[1] + size * OFFSET)
            .min(
                height
                    - size
                        * (HEIGHT
                            + if refusal.is_some() {
                                REFUSAL_LINES
                            } else {
                                0.0
                            }),
            )
            .max(0.0),
    ];
    // F2 opens the box (the player's choice is kept in the interface settings).
    let mut settings = super::interface::settings();
    if editor.lines.point_box.focus && !settings.point_box_open {
        settings.point_box_open = true;
        super::interface::change(settings.clone());
    }
    if !settings.point_box_open {
        if tab(ui, place, &values.label) {
            settings.point_box_open = true;
            super::interface::change(settings.clone());
            editor.lines.point_box.focus = true;
        }
        return;
    }
    let mut open = true;
    let mut edits: Vec<Edit> = Vec::new();
    let mut drag = editor.lines.point_box.drag;
    let focus = std::mem::take(&mut editor.lines.point_box.focus);
    ui.window(format!("{}###edit_point_box", values.label))
        .opened(&mut open)
        .flags(
            WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_FOCUS_ON_APPEARING
                | WindowFlags::NO_COLLAPSE,
        )
        .position(place, Condition::Always)
        .bg_alpha(0.92)
        .build(|| {
            if focus {
                ui.set_keyboard_focus_here();
            }
            let _width = ui.push_item_width(size * 7.0);
            if let Some(metres) = field(ui, "Height (m)##boxh", values.height, 2) {
                edits.push(Edit::Height(Some(line_tool::typed_millimetres(metres))));
            }
            let (low, high) = line_tool::SLIDER_HEIGHTS;
            if let Some(metres) = slider(ui, &mut drag, "boxh", values.height, (low, high), |m| m) {
                edits.push(Edit::Height(Some(line_tool::typed_millimetres(metres))));
            }
            if values.fixed {
                ui.same_line();
                if ui.small_button("Free##boxfree") {
                    edits.push(Edit::Height(None));
                }
                if ui.is_item_hovered() {
                    ui.tooltip_text("Let the height go: the road's height is worked out again.");
                }
                let mut slope = !values.bump;
                if ui.checkbox("Slope to the next##boxslope", &mut slope) {
                    edits.push(Edit::Bump(!slope));
                }
                if ui.is_item_hovered() {
                    ui.tooltip_text(
                        "On: the road runs smoothly through this height to the next points that fix one. Off (a bump): the height eases back to what the road would have without it, over the reach each side.",
                    );
                }
                if !slope {
                    for (label, side, reach) in [
                        ("Reach before (m)##boxreachb", ReachSide::Before, values.reach[0]),
                        ("Reach after (m)##boxreacha", ReachSide::After, values.reach[1]),
                    ] {
                        if let Some(metres) = field(ui, label, reach, 1) {
                            edits.push(Edit::Reach(side, line_tool::typed_reach(metres)));
                        }
                    }
                }
            }
            if let Some(radius) = values.radius
                && let Some(metres) = field(ui, "Bend radius (m)##boxr", radius, 1)
            {
                edits.push(Edit::Radius(line_tool::typed_radius(metres)));
            }
            if let Some(radius) = values.radius {
                let range = (0.0, line_tool::SLIDER_MOST_RADIUS);
                let least = values.least_radius as f32;
                let rest = |m: f32| line_tool::slider_rest(m, least);
                if let Some(metres) = slider(ui, &mut drag, "boxr", radius, range, rest) {
                    edits.push(Edit::Radius(line_tool::typed_radius(metres)));
                }
            }
            if let Some(kerb) = values.kerb
                && let Some(metres) = field(ui, "Kerb radius (m)##boxk", kerb, 1)
            {
                edits.push(Edit::Kerb(line_tool::typed_kerb(metres)));
            }
            if let Some(kerb) = values.kerb {
                let range = (0.0, line_tool::SLIDER_MOST_RADIUS);
                if let Some(metres) = slider(ui, &mut drag, "boxk", kerb, range, |m| m) {
                    edits.push(Edit::Kerb(line_tool::typed_kerb(metres)));
                }
            }
            if let Some(metres) = field(ui, "Road width (m)##boxw", values.width, 1) {
                edits.push(Edit::Width(metres));
            }
            if let Some(metres) = slider(ui, &mut drag, "boxw", values.width, line_tool::slider_widths(), |m| m) {
                edits.push(Edit::Width(metres));
            }
            // The picture turns by band, in one table of labels and combos.
            if let Some(_table) = super::lines_over_ui::band(ui, "box", "Picture turn") {
                for (label, strip) in [
                    ("Verge", Strip::Verge),
                    ("Sidewalk", Strip::Sidewalk),
                    ("Kerb", Strip::Kerb),
                    ("Ground", Strip::Ground),
                ] {
                    if let Some(turn) = super::lines_over_ui::turn_row(
                        ui,
                        label,
                        strip,
                        values.turns.of(strip),
                        "boxturn",
                    ) {
                        edits.push(Edit::Turn(strip, turn));
                    }
                }
            }
            if let Some(mut on) = values.split
                && ui.checkbox("Split here##boxsplit", &mut on)
            {
                edits.push(Edit::Split(on));
            }
            {
                let _wrap = ui.push_text_wrap_pos(size * (WIDTH - 2.0));
                ui.text_disabled(format!(
                    "{:.1} m along the road. Tab: next field, Enter: set, Esc: leave, F2: first field.",
                    values.way
                ));
            }
            if let Some(why) = &refusal {
                let _wrap = ui.push_text_wrap_pos(size * (WIDTH - 2.0));
                ui.text_colored(REFUSED, why);
            }
        });
    if !open {
        super::interface::change(UiSettings {
            point_box_open: false,
            ..settings.clone()
        });
    }
    editor.lines.point_box.drag = drag;
    let k = values.k;
    for edit in edits {
        apply(editor, k, edit);
    }
}

/// The collapsed box: a small tab at `place`, true when it is clicked.
fn tab(ui: &Ui, place: [f32; 2], label: &str) -> bool {
    let mut clicked = false;
    ui.window("###edit_point_tab")
        .flags(
            WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_FOCUS_ON_APPEARING
                | WindowFlags::NO_COLLAPSE
                | WindowFlags::NO_TITLE_BAR,
        )
        .position(place, Condition::Always)
        .bg_alpha(0.8)
        .build(|| {
            clicked = ui.small_button(format!("{label} +##opentab"));
            if ui.is_item_hovered() {
                ui.tooltip_text("Open the box with this point's numbers (F2).");
            }
        });
    clicked
}

enum Edit {
    Height(Option<i32>),
    Bump(bool),
    Reach(ReachSide, i32),
    Radius(i32),
    Kerb(i32),
    Width(f64),
    Split(bool),
    Turn(Strip, PictureTurn),
}

/// A slider under a field over `range` (metres): dragging shows the value on it, and letting go
/// gives the value to set (one undo step). `rest` is the rule that settles a dragged value, as
/// the Item panel's slider has it.
fn slider(
    ui: &Ui,
    drag: &mut Option<(&'static str, f32)>,
    id: &'static str,
    shown: f64,
    range: (f64, f64),
    rest: impl Fn(f32) -> f32,
) -> Option<f64> {
    let mut value = match *drag {
        Some((now, v)) if now == id => v,
        _ => shown.clamp(range.0, range.1) as f32,
    };
    ui.set_next_item_width(ui.current_font_size() * SLIDER_WIDTH);
    let moved = ui
        .slider_config(format!("##{id}slider"), range.0 as f32, range.1 as f32)
        .try_display_format("%.1f m")
        .is_ok_and(|slider| slider.build(&mut value));
    if moved {
        *drag = Some((id, rest(value)));
    }
    if ui.is_item_deactivated_after_edit() {
        let set = drag.take().map_or(value, |(_, v)| v);
        return Some(f64::from(set));
    }
    None
}

/// One field: its new value in metres when it was typed and left (Enter, Tab or a click elsewhere)
/// and is not what is shown (the field shows `decimals` places: going through it with Tab, or
/// typing what it shows, changes nothing).
fn field(ui: &Ui, label: &str, shown: f64, decimals: usize) -> Option<f64> {
    let mut typed = shown;
    if let Ok(input) = ui
        .input_double_config(label)
        .try_display_format(format!("%.{decimals}f"))
    {
        input.build(&mut typed);
    }
    let unit = 10f64.powi(-(decimals as i32));
    (ui.is_item_deactivated_after_edit() && (typed - shown).abs() >= unit / 2.0).then_some(typed)
}

fn apply(editor: &mut Editor, k: usize, edit: Edit) {
    let Some((_, road, _)) = chosen_road_point(editor) else {
        return;
    };
    let only = std::collections::BTreeSet::from([k]);
    super::lines::edit(editor, |line, _| match edit {
        Edit::Height(h) => line_tool::set_height(line, &only, h),
        Edit::Bump(bump) => line_tool::set_bump(line, &only, bump),
        Edit::Reach(side, mm) => line_tool::set_reach(line, &only, side, mm),
        Edit::Radius(mm) => line_tool::set_radius(line, &only, mm),
        Edit::Kerb(mm) => line_tool::set_corner(line, &only, true, mm),
        Edit::Width(metres) => line_tool::set_road_width(line, road, k, metres),
        Edit::Split(on) => line_tool::set_split(line, &only, on),
        Edit::Turn(strip, turn) => line_tool::set_picture_turn(line, road, k, strip, turn),
    });
}

/// The junction palette: a button for each thing, working on the chosen road point.
fn palette(ui: &Ui, editor: &mut Editor) {
    let Some(line) = super::lines::current(editor) else {
        return;
    };
    if !matches!(line.spec, Spec::Road(_)) {
        return;
    }
    let target = chosen_road_point(editor).map(|(l, _, k)| (l.id, k));
    let size = ui.current_font_size();
    let mut chosen: Option<Junction> = None;
    let mut refusal: Option<String> = None;
    let state = &mut editor.lines.point_box;
    let (mut side, mut kerb) = (state.side, state.kerb);
    // Folded or open as the player left it (the fold arrow is the window's own).
    let drawn = ui
        .window("Junctions##edit_junctions")
        .flags(WindowFlags::NO_SAVED_SETTINGS | WindowFlags::ALWAYS_AUTO_RESIZE)
        .collapsed(
            !super::interface::window_open("junctions"),
            Condition::Always,
        )
        .position([size * 16.0, size * 3.0], Condition::FirstUseEver)
        .build(|| {
            ui.text_disabled(match target {
                Some((_, k)) => format!("Place on point {}:", k + 1),
                None => "Choose one point of the road line to place on.".to_owned(),
            });
            for junction in Junction::ALL {
                let reason = match target {
                    None => Some("choose one point of the road line first".to_owned()),
                    Some((id, k)) => {
                        junction_place::refusal(editor.session.lines(), id, k, junction, side)
                    }
                };
                let off = ui.begin_disabled_with_cond(reason.is_some());
                let pressed = ui.button_with_size(
                    format!("{}##junction_{}", junction.name(), junction.name()),
                    [size * 7.0, size * 2.0],
                );
                drop(off);
                if let Some(why) = &reason
                    && ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED)
                {
                    ui.tooltip_text(why);
                    refusal = Some(why.clone());
                } else if reason.is_none() && ui.is_item_hovered() {
                    ui.tooltip_text(describe(junction));
                }
                if pressed && reason.is_none() {
                    chosen = Some(junction);
                }
                ui.same_line();
            }
            ui.new_line();
            ui.text("A T or a fork on a straight road leaves on");
            for (s, name) in [(Side::Left, "Left"), (Side::Right, "Right")] {
                ui.same_line();
                if ui.radio_button_bool(format!("{name}##junction_side"), side == s) {
                    side = s;
                }
            }
            ui.set_next_item_width(size * 7.0);
            if let Ok(input) = ui
                .input_double_config("Kerb radius (m)##junction_kerb")
                .try_display_format("%.1f")
            {
                input.build(&mut kerb);
            }
            kerb = kerb.max(0.0);
        });
    super::interface::set_window_open("junctions", drawn.is_some());
    let state = &mut editor.lines.point_box;
    state.side = side;
    state.kerb = kerb;
    if refusal.is_some() {
        state.refusal = refusal;
    }
    if let (Some(junction), Some((id, k))) = (chosen, target) {
        place(editor, id, k, junction);
    }
}

/// What a thing does, for its tooltip.
fn describe(junction: Junction) -> &'static str {
    match junction {
        Junction::T => {
            "A side road leaves the chosen point. On a straight road it leaves to the side chosen below; on a road that turns here the point is a square corner and the side road goes straight on. Drag its end point to lead it where you want."
        }
        Junction::Fork => {
            "A side road peels off a straight road at a shallow angle and runs beside it: the two share a widening carriageway and part round the rounded nose of a gore. Drag its end point to lead it where you want."
        }
        Junction::Crossroads => {
            "Side roads leave both sides of the chosen point of a road that is straight there. Drag their end points."
        }
        Junction::SquareCorner => {
            "The road turns here with a square outer corner; the kerb radius rounds its inside."
        }
        Junction::Bend => {
            "The road turns here round an arc (a bend radius at the least the road allows)."
        }
    }
}

/// Places `junction` on point `k` of line `id`: one step; a side road is chosen with its far end
/// point, to drag.
fn place(editor: &mut Editor, id: u32, k: usize, junction: Junction) {
    let state = &editor.lines.point_box;
    let kerb = line_tool::typed_kerb(state.kerb);
    let first_new = line_tool::next_id(editor.session.lines());
    let placed = match junction_place::place(
        editor.session.lines(),
        id,
        k,
        junction,
        state.side,
        kerb,
        first_new,
    ) {
        Ok(placed) => placed,
        Err(why) => {
            editor.refuse(format!("not placed: {why}"));
            return;
        }
    };
    let mut lines = editor.session.lines().to_vec();
    if let Some(line) = lines.iter_mut().find(|l| l.id == id) {
        *line = placed.line;
    }
    let first_side = placed.sides.first().map(|s| s.id);
    let count = placed.sides.len();
    lines.extend(placed.sides);
    super::lines::set_lines(editor, lines);
    if let Some(side) = first_side {
        editor.lines.current = Some(side);
        editor.lines.selected = std::collections::BTreeSet::from([1]);
    }
    editor.message = format!(
        "{} placed at point {}{}",
        junction.name(),
        k + 1,
        match count {
            0 => String::new(),
            1 => ": drag the side road's end point where it should go".to_owned(),
            _ => ": drag the side roads' end points where they should go".to_owned(),
        }
    );
}
