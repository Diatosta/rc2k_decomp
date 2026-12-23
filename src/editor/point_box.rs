//! The Lines tool's two things at the road point: the fields of the chosen point in a small box
//! beside it in the view (its height, bend radius or kerb radius, and road width), and the
//! junction palette (a T, a fork, a crossroads, a square corner) that sets a junction on it, with
//! arrows on the road at the point showing which way the line runs and which side is chosen. Both
//! are windows, drawn with the editor's other windows (the point's place in the view is found with
//! the lines' own drawing, `track`). The rules are `rc2k_core::stage_edit::junction_place` and
//! `line_tool`; the Item panel keeps the same fields.

use super::panel::Screen;
use super::state::{Editor, Tool};
use super::value_field::{Field, Format, Scale};
use crate::platform::ffi::imgui::ui::{
    Condition, ItemHoveredFlags, TreeNodeFlags, Ui, WindowFlags,
};
use rc2k_core::stage_edit::box_place;
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::junction_place::{self, Junction, KERB_RADIUS, Side};
use rc2k_core::stage_edit::line_tool::{self, ReachSide};
use rc2k_core::stage_edit::lines::{Line, Spec};
use rc2k_core::stage_edit::road_height;
use rc2k_core::stage_edit::road_line::{self, Road, point_facts};
use rc2k_core::stage_edit::road_looks::{PictureTurn, PictureTurns, Strip};
use rc2k_core::stage_edit::ui_scale::UiSettings;

/// How far from the point the box stands, in font heights, and its width (the display edge keeps it).
const OFFSET: f32 = 1.4;
const WIDTH: f32 = 22.0;
const HEIGHT: f32 = 10.5 + 3.0 * TURN_LINE;
/// The room a picture turn's choice takes, in font heights.
const TURN_LINE: f32 = 1.7;

/// The state of the box and the palette.
pub struct PointBox {
    /// Where the chosen road point is in the window (set each frame the view is drawn), and the
    /// direction the line runs there.
    at: Option<[f32; 2]>,
    heading: [f32; 2],
    /// The field the keyboard is asked into (F2: the first; the menu's Bend radius: the radius).
    pub focus: Option<BoxField>,
    /// The side a T's or a fork's side road leaves on, and the kerb radius a junction is given,
    /// in metres.
    side: Side,
    kerb: f64,
    /// A junction button or a side was hovered last frame (the arrows at the point are bolder).
    hovered: bool,
}

impl Default for PointBox {
    fn default() -> Self {
        Self {
            at: None,
            heading: [0.0; 2],
            focus: None,
            side: Side::Right,
            kerb: f64::from(KERB_RADIUS) / 1000.0,
            hovered: false,
        }
    }
}

/// A field of the box the keyboard can be put in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxField {
    /// The first field (the height).
    First,
    /// The bend radius.
    Radius,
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
    let found = chosen_road_point(editor).and_then(|(line, _, k)| {
        let ground = super::lines::ground_of_ref(editor);
        let shown = Line {
            points: super::lines::shown_points(editor, line),
            ..line.clone()
        };
        let shown = editor.lines.worked.lifted(&shown).points;
        let here = super::lines::on_window(screen, &ground, shown.get(k)?)?;
        // The line's direction here, from the point before to the point after.
        let near = |at: Option<usize>| {
            at.and_then(|i| shown.get(i))
                .and_then(|p| super::lines::on_window(screen, &ground, p))
        };
        let (before, after) = (near(k.checked_sub(1)), near(Some(k + 1)));
        let heading = match (before, after) {
            (Some(a), Some(b)) => [b[0] - a[0], b[1] - a[1]],
            (Some(a), None) => [here[0] - a[0], here[1] - a[1]],
            (None, Some(b)) => [b[0] - here[0], b[1] - here[1]],
            (None, None) => [0.0; 2],
        };
        Some((here, heading))
    });
    editor.lines.point_box.at = found.map(|f| f.0);
    editor.lines.point_box.heading = found.map_or([0.0; 2], |f| f.1);
}

/// The box beside the chosen point (the junction palette is a row of the Item panel's Point tab).
pub(super) fn windows(ui: &Ui, editor: &mut Editor, free: box_place::Area) {
    if editor.tool != Tool::Line {
        return;
    }
    fields(ui, editor, free);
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
fn fields(ui: &Ui, editor: &mut Editor, free: box_place::Area) {
    let Some(at) = editor.lines.point_box.at else {
        return;
    };
    let Some(values) = chosen_road_point(editor).and_then(|(l, r, k)| values_of(l, r, k)) else {
        return;
    };
    let size = ui.current_font_size();
    // Across the road from the point, inside the free part of the view.
    let place = box_place::place(
        at,
        editor.lines.point_box.heading,
        [size * WIDTH, size * HEIGHT],
        size * OFFSET,
        free,
    );
    // F2 opens the box (the player's choice is kept in the interface settings).
    let mut settings = super::interface::settings();
    if editor.lines.point_box.focus.is_some() && !settings.point_box_open {
        settings.point_box_open = true;
        super::interface::change(settings.clone());
    }
    if !settings.point_box_open {
        tab(ui, place, &values.label);
        return;
    }
    let mut open = true;
    let mut edits: Vec<Edit> = Vec::new();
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
            if focus == Some(BoxField::First) {
                ui.set_keyboard_focus_here();
            }
            let _width = ui.push_item_width(size * 14.0);
            let (low, high) = line_tool::SLIDER_HEIGHTS;
            let height = Field::new("Height##boxh", Scale::Slider { low, high }, Format::metres(2))
                .tip("Holds this point at a height (the flat ground is 10 m); the road climbs smoothly through it.");
            if let Some(metres) = height.finished(ui, values.height) {
                edits.push(Edit::Height(Some(line_tool::typed_millimetres(metres))));
            }
            if values.fixed {
                ui.same_line();
                if ui.small_button("Free##boxfree") {
                    edits.push(Edit::Height(None));
                }
                if ui.is_item_hovered() {
                    super::hint::tip(ui, "Lets the height go: the road works its height out again.");
                }
                let mut slope = !values.bump;
                if ui.checkbox("Part of the road's long slope##boxslope", &mut slope) {
                    edits.push(Edit::Bump(!slope));
                }
                if ui.is_item_hovered() {
                    super::hint::tip(ui,
                        "On: the road rises smoothly through this height to the next point that fixes one. Off: a bump, where the height eases back to the road's own over the reach each side.",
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
                        if ui.is_item_hovered() {
                            super::hint::tip(
                                ui,
                                match side {
                                    ReachSide::Before => "How far before this bump the road starts to rise.",
                                    ReachSide::After => "How far after this bump the road takes to come back down.",
                                },
                            );
                        }
                    }
                }
            }
            if let Some(radius) = values.radius {
                let scale = Scale::Slider {
                    low: 0.0,
                    high: line_tool::SLIDER_MOST_RADIUS,
                };
                let least = values.least_radius as f32;
                let rest = |m: f64| f64::from(line_tool::slider_rest(m as f32, least));
                let field = Field::new("Bend radius##boxr", scale, Format::metres(1))
                    .tip("The radius of the arc that rounds the corner at this point (0 is none).")
                    .rest(&rest);
                if focus == Some(BoxField::Radius) {
                    ui.set_keyboard_focus_here();
                }
                if let Some(metres) = field.finished(ui, radius) {
                    edits.push(Edit::Radius(line_tool::typed_radius(metres)));
                }
            }
            if let Some(kerb) = values.kerb {
                let scale = Scale::Slider {
                    low: 0.0,
                    high: line_tool::SLIDER_MOST_RADIUS,
                };
                let field = Field::new("Kerb radius##boxk", scale, Format::metres(1)).tip(
                    "How round the kerbs are where a road meets this one here (0 is a sharp corner).",
                );
                if let Some(metres) = field.finished(ui, kerb) {
                    edits.push(Edit::Kerb(line_tool::typed_kerb(metres)));
                }
            }
            let (low, high) = line_tool::slider_widths();
            let width = Field::new("Road width##boxw", Scale::Slider { low, high }, Format::metres(1)).tip(
                "The road's width from this point on. Typing a width starts a section here.",
            );
            if let Some(metres) = width.finished(ui, values.width) {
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
            if values.split.is_some() && ui.is_item_hovered() {
                super::hint::tip(ui, "Makes this point a timed split of the stage.");
            }
            {
                let _wrap = ui.push_text_wrap_pos(size * (WIDTH - 2.0));
                ui.text_disabled(format!(
                    "{:.1} m along the road. Tab: next field, Enter: set, Esc: leave, F2: first field.",
                    values.way
                ));
            }
        });
    if !open {
        super::interface::change(UiSettings {
            point_box_open: false,
            ..settings.clone()
        });
    }
    let k = values.k;
    for edit in edits {
        apply(editor, k, edit);
    }
}

/// The collapsed box: a small label at `place` that takes no input at all, so that a click on it
/// goes to the road under it (F2 or the Item panel's button opens the box).
fn tab(ui: &Ui, place: [f32; 2], label: &str) {
    ui.window("###edit_point_tab")
        .flags(
            WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_FOCUS_ON_APPEARING
                | WindowFlags::NO_COLLAPSE
                | WindowFlags::NO_TITLE_BAR
                | WindowFlags::NO_MOUSE_INPUTS,
        )
        .position(place, Condition::Always)
        .bg_alpha(0.8)
        .build(|| ui.text(format!("{label} (F2: its numbers)")));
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

/// The junction palette, a fold-out row of the Item panel's Point tab: a button for each thing,
/// working on the chosen road point. Folded or open as the player left it.
pub(super) fn junction_row(ui: &Ui, editor: &mut Editor) {
    let Some(line) = super::lines::current(editor) else {
        return;
    };
    if !matches!(line.spec, Spec::Road(_)) {
        return;
    }
    let target = chosen_road_point(editor).map(|(l, _, k)| (l.id, k));
    let count = line.points.len();
    let size = ui.current_font_size();
    let mut chosen: Option<Junction> = None;
    let mut hovered = false;
    let state = &mut editor.lines.point_box;
    let (mut side, mut kerb) = (state.side, state.kerb);
    let was = super::interface::window_open("junctions");
    ui.set_next_item_open(was);
    let open = ui.collapsing_header("Junctions##junction_row", TreeNodeFlags::empty());
    if open != was {
        super::interface::set_window_open("junctions", open);
    }
    if open {
        ui.text_disabled(match target {
            Some((_, k)) => format!("Place on point {}:", k + 1),
            None => "Choose one point of the road line to place on.".to_owned(),
        });
        let mut flow = super::flow::Flow::of_window(ui);
        for junction in Junction::ALL {
            let reason = match target {
                None => Some("choose one point of the road line first".to_owned()),
                Some((id, k)) => {
                    junction_place::refusal(editor.session.lines(), id, k, junction, side)
                }
            };
            flow.next_label(ui, junction.name());
            let off = ui.begin_disabled_with_cond(reason.is_some());
            let pressed = ui.button(format!("{}##junction_{}", junction.name(), junction.name()));
            drop(off);
            hovered |= ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED);
            if let Some(why) = &reason
                && ui.is_item_hovered_with_flags(ItemHoveredFlags::ALLOW_WHEN_DISABLED)
            {
                super::hint::tip(ui, why);
            } else if reason.is_none() && ui.is_item_hovered() {
                super::hint::tip(ui, describe(junction));
            }
            if pressed && reason.is_none() {
                chosen = Some(junction);
            }
        }
        {
            let _wrap = ui.push_text_wrap_pos(0.0);
            ui.text(format!(
                "Side of a T or a fork, as you drive along the line from point 1 towards point {count} (the arrows on the road at the point):"
            ));
        }
        for (n, (s, name)) in [(Side::Left, "Left"), (Side::Right, "Right")]
            .into_iter()
            .enumerate()
        {
            if n > 0 {
                ui.same_line();
            }
            if ui.radio_button_bool(format!("{name}##junction_side"), side == s) {
                side = s;
            }
            hovered |= ui.is_item_hovered();
        }
        ui.set_next_item_width(size * 7.0);
        if let Ok(input) = ui
            .input_double_config("Kerb radius (m)##junction_kerb")
            .try_display_format("%.1f")
        {
            input.build(&mut kerb);
        }
        kerb = kerb.max(0.0);
        ui.separator();
    }
    let state = &mut editor.lines.point_box;
    state.side = side;
    state.kerb = kerb;
    state.hovered = open && hovered;
    if let (Some(junction), Some((id, k))) = (chosen, target) {
        place(editor, id, k, junction, side);
    }
}

/// The remote's `junction KIND [left|right]`: the palette's button for KIND (`t`, `fork`,
/// `crossroads`, `square-corner`) pressed on the chosen road point, a T or a fork leaving on the
/// side named (the side chosen under the buttons otherwise). None for another word.
#[cfg(feature = "remote")]
pub(super) fn probe(editor: &mut Editor, what: &str) -> Option<String> {
    let mut words = what.split_whitespace();
    if words.next() != Some("junction") {
        return None;
    }
    let junction = match words.next() {
        Some("t") => Junction::T,
        Some("fork") => Junction::Fork,
        Some("crossroads") => Junction::Crossroads,
        Some("square-corner") => Junction::SquareCorner,
        _ => return Some("junction t|fork|crossroads|square-corner [left|right]".to_owned()),
    };
    match words.next() {
        Some("left") => editor.lines.point_box.side = Side::Left,
        Some("right") => editor.lines.point_box.side = Side::Right,
        None => {}
        Some(_) => return Some("the side is left or right".to_owned()),
    }
    let Some((id, k)) = chosen_road_point(editor).map(|(l, _, k)| (l.id, k)) else {
        return Some("choose one point of a road line first".to_owned());
    };
    let side = editor.lines.point_box.side;
    place(editor, id, k, junction, side);
    Some(editor.message.clone())
}

/// How high over the road the arrows at the chosen point are drawn, in metres, their colours (the
/// line's direction, the chosen side) and their thickness, plain and while a junction button is
/// hovered, in pixels at the base font size.
const MARK_LIFT: f64 = 0.3;
const MARK_AHEAD: [f32; 4] = [0.35, 1.0, 0.45, 1.0];
const MARK_SIDE: [f32; 4] = [1.0, 0.55, 0.15, 1.0];
const MARK_OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
const MARK_THICK: [f32; 2] = [2.0, 4.0];

/// While the Junctions row is open, arrows on the road at the chosen point: one along the road the
/// way the line runs (from its first point towards its last) and one to the chosen side, with
/// their words, so that Left and Right are plain in any view; bolder while a junction button or a
/// side is hovered.
pub(super) fn marks(ui: &Ui, screen: &Screen, editor: &Editor) {
    if !super::interface::window_open("junctions") {
        return;
    }
    let Some((line, road, k)) = chosen_road_point(editor) else {
        return;
    };
    let shown = Line {
        points: super::lines::shown_points(editor, line),
        ..line.clone()
    };
    let shown = editor.lines.worked.lifted(&shown);
    let state = &editor.lines.point_box;
    let Some(marks) = junction_place::direction_marks(&shown, &road, k, state.side) else {
        return;
    };
    let ground = super::lines::ground_of_ref(editor);
    let height = super::lines::world(&ground, &shown.points[k], MARK_LIFT)[1];
    let unit = f64::from(UNIT);
    let on = |m: [f64; 2]| {
        screen.on_window([
            (m[0] * unit).round() as i32,
            height,
            (m[1] * unit).round() as i32,
        ])
    };
    let scale = ui.current_font_size() / 13.0;
    let thick = MARK_THICK[usize::from(state.hovered)] * scale;
    let list = ui.get_background_draw_list();
    for (strokes, colour) in [(&marks.along, MARK_AHEAD), (&marks.aside, MARK_SIDE)] {
        for &[a, b] in strokes {
            if let (Some(a), Some(b)) = (on(a), on(b)) {
                list.add_line(a, b, MARK_OUTLINE)
                    .thickness(thick + 2.0 * scale)
                    .build();
                list.add_line(a, b, colour).thickness(thick).build();
            }
        }
    }
    let side = match state.side {
        Side::Left => "Left",
        Side::Right => "Right",
    };
    for (tip, colour, words) in [
        (
            marks.ahead_tip,
            MARK_AHEAD,
            format!("towards point {}", line.points.len()),
        ),
        (marks.side_tip, MARK_SIDE, side.to_owned()),
    ] {
        if let Some(at) = on(tip) {
            let at = [at[0] + 4.0 * scale, at[1] - 6.0 * scale];
            list.add_text([at[0] + 1.0, at[1] + 1.0], MARK_OUTLINE, &words);
            list.add_text(at, colour, words);
        }
    }
}

/// What a thing does, for its tooltip.
fn describe(junction: Junction) -> String {
    match junction {
        Junction::T => {
            "A side road leaves the chosen point. On a road that goes straight through it, it leaves square to the road on the side chosen below; on a road that turns at the point the point is a square corner and the side road goes straight on. Drag its end point to lead it where you want.".to_owned()
        }
        Junction::Fork => format!(
            "A side road peels off the road at {:.0} degrees from its direction at the point, on the side chosen below, and runs beside it: the two share a widening carriageway and part round the rounded nose of a gore. On a road that turns it leaves the outside of the turn up to {:.0} degrees, the inside up to {:.0}. Drag its end point to lead it where you want.",
            junction_place::FORK_ANGLE,
            junction_place::FORK_MOST_TURN_OUTSIDE,
            junction_place::FORK_MOST_TURN_INSIDE
        ),
        Junction::Crossroads => format!(
            "Side roads leave both sides of the chosen point, square to the road's direction there (the road may turn up to {:.0} degrees over the junction). Drag their end points.",
            junction_place::CROSSROADS_MOST_TURN
        ),
        Junction::SquareCorner => {
            "The road turns here with a square outer corner; the kerb radius rounds its inside.".to_owned()
        }
    }
}

/// Places `junction` on point `k` of line `id`, a T's or a fork's side road on `side`: one step; a side road is chosen with its far end
/// point, to drag.
pub(super) fn place(editor: &mut Editor, id: u32, k: usize, junction: Junction, side: Side) {
    let lines = editor.session.lines().to_vec();
    place_among(editor, lines, id, k, junction, side);
}

/// `place` on `lines` (the session's lines with a change of the same step, such as a road just
/// started taken away), set as the lines in one step.
pub(super) fn place_among(
    editor: &mut Editor,
    mut lines: Vec<Line>,
    id: u32,
    k: usize,
    junction: Junction,
    side: Side,
) {
    let kerb = line_tool::typed_kerb(editor.lines.point_box.kerb);
    let first_new = editor.next_line_id();
    let placed = match junction_place::place(&lines, id, k, junction, side, kerb, first_new) {
        Ok(placed) => placed,
        Err(why) => {
            editor.refuse(format!("not placed: {why}"));
            return;
        }
    };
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
