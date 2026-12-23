//! The Item panel's parts for a line's chosen points: a wall's snapping per point, and a road's
//! bends, junction corners, kerbs, bumps, splits, sections, side roads and fords.

use super::*;

pub(super) fn points_options(ui: &Ui, editor: &mut Editor, line: &Line) {
    let chosen: Vec<usize> = editor.lines.selected.iter().copied().collect();
    if chosen.is_empty() {
        ui.text_disabled("No point chosen.");
        return;
    }
    let first = line.points.get(chosen[0]).copied();
    // Where the point is drawn: at the height the road works out for it when it fixes none.
    let drawn = editor
        .lines
        .worked
        .lifted(line)
        .points
        .get(chosen[0])
        .copied();
    ui.text(format!(
        "{} chosen{}",
        crate::editor::words::count(chosen.len(), "point"),
        drawn
            .filter(|_| chosen.len() == 1)
            .map(|p| format!(": {}", units_text(world(&ground_of_ref(editor), &p, 0.0))))
            .unwrap_or_default()
    ));
    let road = matches!(line.spec, Spec::Road(_));
    // A road line always curves smoothly: Corners and Curves apply to the other kinds of line.
    if !road {
        if ui.button("Corners") {
            edit(editor, |l, s| line_tool::set_smooth(l, s, false));
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "Makes the chosen points sharp corners: the line runs straight into and out of each.",
            );
        }
        ui.same_line();
        if ui.button("Curves") {
            edit(editor, |l, s| line_tool::set_smooth(l, s, true));
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "Makes the chosen points smooth curves: the line bends gently through each.",
            );
        }
        ui.same_line();
    }
    if matches!(line.spec, Spec::Wall(_)) {
        snap_point_option(ui, editor, line, &chosen);
    }
    if let Spec::Road(settings) = line.spec {
        bend_radius_options(ui, editor, line, &settings, &chosen);
        junction_corner_options(ui, editor, line, &chosen);
        if settings.main {
            split_option(ui, editor, line, &chosen);
            route_end_options(ui, editor, line, &settings, &chosen);
        }
        if chosen.len() == 1 && ui.button("Point box (F2)##openbox") {
            crate::editor::commands::run(editor, Cmd::PointBox);
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "Opens a small box beside the point in the view with its height, bend radius, kerb radius and road width.",
            );
        }
        crate::editor::point_box::junction_row(ui, editor);
    }
    if matches!(line.spec, Spec::Stream(_)) {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled("The water follows the ground: a stream's points have no height.");
        return;
    }
    let none_fixed = chosen
        .iter()
        .all(|&k| line.points.get(k).is_none_or(|p| p.height.is_none()));
    let release = crate::editor::greyed::unless(
        ui,
        none_fixed.then_some("no chosen point has a height fixed"),
        || {
            ui.button(if road {
                "Clear height"
            } else {
                "Follow the ground"
            })
        },
    );
    if !none_fixed && ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            if road {
                "Lets the chosen points' fixed heights go: the road works its height out again."
            } else {
                "Lets the chosen points' fixed heights go: they stand on the ground again."
            },
        );
    }
    if release {
        edit(editor, |l, s| line_tool::set_height(l, s, None));
    }
    // A road point that fixes no height has the one the slope gives it (what the build will give).
    let followed = match (road, chosen.as_slice()) {
        (true, [k]) if line.points.get(*k).is_some_and(|p| p.height.is_none()) => editor
            .lines
            .worked
            .of(line)
            .and_then(|w| w.heights.get(*k).copied()),
        _ => None,
    };
    if let Some(metres) = followed {
        ui.text_disabled(format!("Height: {metres:.2} m (follows the slope)"));
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "This point fixes no height: the road works it out from the points around it. Fix it to keep it where it is.",
            );
        }
        if ui.button(format!("Fix at {metres:.2} m##fixfollowed")) {
            let mm = line_tool::typed_millimetres(metres);
            edit(editor, |l, s| line_tool::set_height(l, s, Some(mm)));
        }
    }
    let mut typed = if let Some(h) = first.and_then(|p| p.height) {
        f64::from(h) / 1000.0
    } else {
        followed.unwrap_or(editor.lines.height)
    };
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    if let Ok(field) = ui
        .input_double_config("Fixed height (m)##pointh")
        .try_display_format("%.3f")
    {
        field.build(&mut typed);
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "Holds the chosen points at this height (the flat ground is 10 m); the road climbs smoothly through them.",
        );
    }
    if followed.is_none() {
        editor.lines.height = typed;
    }
    if ui.is_item_deactivated_after_edit() {
        let mm = line_tool::typed_millimetres(typed);
        edit(editor, |l, s| line_tool::set_height(l, s, Some(mm)));
    }
    if ui.is_mouse_clicked(MouseButton::Right) && ui.is_item_hovered() {
        editor.lines.height = 0.0;
    }
    if road {
        bump_options(ui, editor, line, &chosen);
        super::super::height_strip::strip(ui, editor, line);
        land_options(ui, editor, line, &chosen);
    }
    if let (Spec::Road(settings), [k]) = (line.spec, chosen.as_slice()) {
        side_road_options(ui, editor, line, settings, *k);
        // A section or a ford that is there has its own tab; here is where one is made.
        if line.section_from(*k).is_none() {
            start_section(ui, editor, line, settings, *k);
        }
        if line.points.get(*k).is_some_and(|p| p.ford.is_none()) {
            make_ford(ui, editor, *k);
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    if road {
        crate::editor::hint::note(
            ui,
            "Alt+drag or Ctrl+drag a chosen point raises or lowers it.",
            "Alt+drag or Ctrl+drag a chosen point raises or lowers it (a drag over the ground moves it \
             along). A point with a height fixes the road's height there (metres, the stage's flat \
             ground is 10); the road climbs smoothly between them, at any grade, and is level \
             at each. The main road's first and last point are at the flat ground unless fixed (a \
             secondary road runs level to an end with no height); a point with no height \
             follows the ones around it.",
        );
    } else {
        ui.text_disabled("Alt+drag or Ctrl+drag a chosen point raises or lowers it.");
    }
}

/// The bend radius of the chosen points of a road line: a point with a radius is rounded by an arc of
/// that radius that touches both straight legs; 0 is none.
pub(super) fn bend_radius_options(
    ui: &Ui,
    editor: &mut Editor,
    line: &Line,
    road: &Road,
    chosen: &[usize],
) {
    let first = chosen.first().and_then(|&k| line.points.get(k)).copied();
    let least = road_line::least_radius(road);
    let radius = first
        .and_then(|p| p.radius)
        .map_or(0.0, |r| f64::from(r) / 1000.0);
    ui.new_line();
    // Between none and the least the radius rests at the least: a smaller radius is refused.
    let rest = |m: f64| f64::from(line_tool::slider_rest(m as f32, least as f32));
    ui.set_next_item_width(ui.current_font_size() * 14.0);
    let scale = Scale::Slider {
        low: 0.0,
        high: SLIDER_MOST_RADIUS,
    };
    let field = Field::new("Bend radius##pointradius", scale, Format::metres(1))
        .tip("The radius of the arc that rounds the corner at the point (0 is none).")
        .rest(&rest);
    if let Some(metres) = field.finished(ui, radius) {
        let mm = line_tool::typed_radius(metres);
        edit(editor, |l, s| line_tool::set_radius(l, s, mm));
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    crate::editor::hint::note(
        ui,
        format!(
            "A bend radius rounds the corner at the point (0 is none; the least is {least:.1} m)."
        ),
        format!(
            "To make a corner give the point a bend radius: the road runs straight to the bend and \
         round an arc of that radius, then straight on (0 is none; the slider goes to \
         {SLIDER_MOST_RADIUS:.0} m, a typed number further). The least radius is {least:.1} m for this \
         road (its half width and {:.0} m): inside a tighter bend than the verge and the ground \
         fit the verge and the ground end where the ground of the two legs meets. The straight legs \
         each side of the point need room for the arc.",
            road_line::CORNER_EDGE
        ),
    );
}

/// The square junction corner of the chosen points of a road line: the road runs straight to the
/// point and meets there at a square corner (a T when a side road starts there); the kerb radius
/// rounds the corner's inside. On a side road's first point the radius rounds the corners at its
/// mouth.
pub(super) fn junction_corner_options(ui: &Ui, editor: &mut Editor, line: &Line, chosen: &[usize]) {
    if let ([k], Spec::Road(road)) = (chosen, line.spec)
        && (*k == 0 || *k + 1 == line.points.len())
    {
        // (A road's end is not a square corner: it just ends, on another road or on none.)
        end_junction_options(ui, editor, line, road, *k);
        closed_end_options(ui, editor, line, road, *k);
        return;
    }
    let first = chosen.first().and_then(|&k| line.points.get(k)).copied();
    let mut on = first.is_some_and(|p| p.corner.is_some());
    let mut kerb = first
        .and_then(|p| p.corner)
        .map_or(0.0, |r| f64::from(r) / 1000.0);
    ui.new_line();
    let mut changed = false;
    if ui.checkbox("Square junction corner##pointcorner", &mut on) {
        changed = true;
    }
    if on {
        ui.same_line();
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        if let Ok(field) = ui
            .input_double_config("Kerb radius (m, 0 none)##pointcornerkerb")
            .try_display_format("%.1f")
        {
            field.build(&mut kerb);
        }
        changed |= ui.is_item_deactivated_after_edit();
    }
    if changed {
        let mm = line_tool::typed_kerb(kerb);
        edit(editor, |l, s| line_tool::set_corner(l, s, on, mm));
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    crate::editor::hint::note(
        ui,
        "Square corner: laid as a T; the kerb radius rounds its inside.",
        "A square junction corner is laid as a T, not a curve: the road runs straight to the point \
         (for as far as the corner reaches, which is about the road's half width, its verge, the \
         kerb radius and a few metres; the drawn curve is made straight there and blended into \
         the rest, and a point nearer than that is refused with how far to move it) \
         and meets there with a square outer corner (the route alone takes a small arc, so cars \
         can drive it). The bend radius rule does not apply at such a point. The kerb radius rounds \
         the corner's inside (0 for none); on the first point of a side road it rounds the corners \
         at the side road's mouth (each corner of the junction takes the radius of the road that \
         starts or ends there; between the main road's own legs, the corner's). Two side roads \
         starting at one point, one each side, make a crossroads, and so does a road drawn across another. Every wedge between two roads \
         at the point needs at least 40 degrees.",
    );
}

/// What an end of a road line sets for the junction it makes: the kerb radius of a secondary road's
/// end, and the blend length of any end.
pub(super) fn end_junction_options(
    ui: &Ui,
    editor: &mut Editor,
    line: &Line,
    road: Road,
    k: usize,
) {
    ui.new_line();
    if let Some(mm) = line_tool::kerb_field(line, &road, k)
        && !road.main
    {
        let mut kerb = f64::from(mm) / 1000.0;
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        if let Ok(field) = ui
            .input_double_config("Kerb radius (m, 0 none)##endkerb")
            .try_display_format("%.1f")
        {
            field.build(&mut kerb);
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "How round the kerbs are where this end meets another road: 0 is a sharp corner. A radius the roads' edges have no room for is made smaller.",
            );
        }
        if ui.is_item_deactivated_after_edit() {
            let mm = line_tool::typed_kerb(kerb);
            edit(editor, |l, s| line_tool::set_corner(l, s, true, mm));
        }
    }
    if let Some(mm) = line_tool::junction_blend_field(line, k) {
        let mut blend = f64::from(mm) / 1000.0;
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        if let Ok(field) = ui
            .input_double_config("Junction blend (m)##endblend")
            .try_display_format("%.1f")
        {
            field.build(&mut blend);
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "How many metres this end of the road takes to ease into a junction from its curve. The longer of a road's two ends is also the room kept between two close junctions on a bent road.",
            );
        }
        if ui.is_item_deactivated_after_edit() {
            let mm = line_tool::typed_blend(blend);
            edit(editor, |l, s| line_tool::set_junction_blend(l, s, mm));
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    crate::editor::hint::note(
        ui,
        "Where this end meets another road the kerbs and the blend are these.",
        format!(
            "Kerb radius (a secondary road's ends): how round the kerbs are where this road starts or ends on another road ({} m until set; 0 is sharp). Junction blend: how many metres the road takes to ease into a junction from its curve ({} m until set). The kerb radius does nothing at an end that is on no road; each end has its own values, and a road's other uses of the blend (the room between two close junctions) take the longer of its two.",
            f64::from(road_line::DEFAULT_KERB_RADIUS) / 1000.0,
            f64::from(road_line::DEFAULT_BLEND_LENGTH) / 1000.0
        ),
    );
}

/// "Closed to cars" on an end of a road that meets another: a Road Closed barrier across the road
/// near the junction (`road_closed`), made again from the road at every Apply; how far from the
/// met road's edge it stands, and whether cones stand in front of it.
fn closed_end_options(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    if !road_closed::offered(line, k) {
        return;
    }
    let was = line.points[k].closed;
    let mut on = was.is_some();
    if road.main && !on {
        ui.text_disabled("Closed to cars: not on the main road");
        if ui.is_item_hovered() {
            crate::editor::hint::tip(ui, road_closed::ON_MAIN_ROAD);
        }
        return;
    }
    let mut changed = None;
    if ui.checkbox("Closed to cars##endclosed", &mut on) {
        changed = Some(on.then(|| was.unwrap_or_default()));
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "Stands a Road Closed barrier (a concrete bar with its board) across this road near where it meets the other road; it is made again from the road at every Apply.",
        );
    }
    if let Some(closed) = was {
        let mut metres = closed.from_edge_metres();
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        if let Ok(field) = ui
            .input_double_config("Barrier from the road met (m)##endclosedat")
            .try_display_format("%.1f")
        {
            field.build(&mut metres);
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "How far the barrier stands from the edge of the road this one meets, in metres. It never stands nearer than the junction's corners and middle piece allow.",
            );
        }
        if ui.is_item_deactivated_after_edit() {
            let (least, most) = (
                *road_closed::FROM_EDGES.start(),
                *road_closed::FROM_EDGES.end(),
            );
            let mm = ((metres * 1000.0).round() as i32).clamp(least, most);
            changed = Some(Some(road_closed::Closed {
                from_edge: Some(mm),
                ..closed
            }));
        }
        let mut cones = closed.cones;
        if ui.checkbox("Cones in front##endclosedcones", &mut cones) {
            changed = Some(Some(road_closed::Closed { cones, ..closed }));
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "A row of traffic cones across the road a few metres in front of the barrier, on the junction's side.",
            );
        }
    }
    if let Some(closed) = changed {
        let mut test = line.clone();
        if let Err(why) = road_closed::set(&mut test, k, closed) {
            editor.refuse(why.0);
            return;
        }
        edit(editor, |l, _| {
            // Checked on a copy of the line just before: it cannot be refused here.
            let _ = road_closed::set(l, k, closed);
        });
    }
}

/// "Split here": the chosen points of the main road are timed places (splits) of the stage, besides
/// the ones the road's spacing makes.
/// How the chosen points' fixed heights act on the road: a bump (it eases back to the height the
/// road would have without it, over a reach each side) or a slope to the next point that fixes one.
pub(super) fn bump_options(ui: &Ui, editor: &mut Editor, line: &Line, chosen: &[usize]) {
    let fixed = |k: &&usize| line.points.get(**k).is_some_and(|p| p.height.is_some());
    let Some(&first) = chosen.iter().find(fixed) else {
        return;
    };
    let p = line.points[first];
    let mut slope = !p.bump;
    ui.new_line();
    if ui.checkbox("Part of the road's long slope##pointslope", &mut slope) {
        edit(editor, |l, s| line_tool::set_bump(l, s, !slope));
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "On: the road rises smoothly through this height to the next point that fixes one. Off: a bump, where the height eases back to the road's own over the reach each side.",
        );
    }
    if slope {
        return;
    }
    for (label, side, mm) in [
        (
            "Reach before (m)##bumpbefore",
            ReachSide::Before,
            p.reach_before,
        ),
        (
            "Reach after (m)##bumpafter",
            ReachSide::After,
            p.reach_after,
        ),
    ] {
        let mm = mm.unwrap_or(road_height::DEFAULT_REACH);
        if let Some(mm) = metres_field(ui, label, mm) {
            let mm = line_tool::typed_reach(f64::from(mm) / 1000.0);
            edit(editor, |l, s| line_tool::set_reach(l, s, side, mm));
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                match side {
                    ReachSide::Before => "How far before this bump the road starts to rise.",
                    ReachSide::After => "How far after this bump the road takes to come back down.",
                },
            );
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    crate::editor::hint::note(
        ui,
        "Chosen points next to each other that are bumps make one raised stretch.",
        "A bump's height eases back to the road's own height over its reach before and after, so the road beyond is as it was. Neighbouring bumps make one raised stretch.",
    );
}

/// "Snap this point": whether the chosen points of a wall line that snaps to the ground's corners go
/// to a corner, or stay free where they are put (the stretches to and from a free point are laid as
/// a wall that does not snap).
pub(super) fn snap_point_option(ui: &Ui, editor: &mut Editor, line: &Line, chosen: &[usize]) {
    let snaps = line_tool::snapping(line).is_some();
    let first = chosen.first().and_then(|&k| line.points.get(k));
    let mut on = first.is_some_and(|p| !p.stays());
    let attached = chosen
        .iter()
        .any(|&k| line.points.get(k).is_some_and(|p| p.attach_end.is_some()));
    ui.new_line();
    let why = (!snaps || attached).then_some(if attached {
        "the point is attached to another wall's end, which places it: press Detach first"
    } else if line.tie.is_some() {
        "a wall tied to a road follows the road's edge: it does not snap"
    } else {
        "the wall does not snap to the ground's corners: turn its Snap on first"
    });
    let toggled = crate::editor::greyed::unless(ui, why, || {
        ui.checkbox("Snap this point##pointsnap", &mut on)
    });
    if why.is_none() && ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "On: the point goes to the ground's nearest corner and the wall follows the ground's edges to and from it. Off: the point stays where you put it and the wall there is a straight cut. Alt+click while drawing places an unsnapped point.",
        );
    }
    if toggled {
        let graph = super::graph_of(editor, line);
        let mut said = Ok(String::new());
        edit(editor, |l, s| {
            said = line_tool::snap_points(l, s, on, &graph);
        });
        match said {
            Ok(message) => editor.message = message,
            Err(why) => editor.refuse(why.0),
        }
    }
}

/// The land beside the road from the chosen points on (`land_ease`): whether they set it, the
/// curve of a set side's slope and the land's height at the road's edge.
pub(super) fn land_options(ui: &Ui, editor: &mut Editor, line: &Line, chosen: &[usize]) {
    let Some(p) = chosen.first().and_then(|&k| line.points.get(k)).copied() else {
        return;
    };
    ui.new_line();
    let mut set = p.land.is_some();
    if ui.checkbox("Land set here##landset", &mut set) {
        if set {
            edit(editor, |l, s| line_tool::change_land(l, s, |_| {}));
        } else {
            edit(editor, |l, s| line_tool::clear_land(l, s));
        }
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "For a ditch or a bank shaped along part of the road. On: the land beside the road takes these settings at this point, and eases to the next point that sets them. Off: the land follows the points around it. A side's height and widths are set in the Section tab.",
        );
    }
    let Some(land) = p.land else {
        return;
    };
    let names: Vec<&str> = EaseShape::ALL.iter().map(|s| s.name()).collect();
    let mut at = EaseShape::ALL
        .iter()
        .position(|&s| s == land.shape)
        .unwrap_or(0);
    ui.set_next_item_width(ui.current_font_size() * 9.0);
    if ui.combo_simple_string("Curve##landshape", &mut at, &names) {
        let shape = EaseShape::ALL[at];
        edit(editor, |l, s| {
            line_tool::change_land(l, s, |d| d.shape = shape);
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "The shape of the slope of a side set to a height, from the road's edge to that height: smooth, an even slope, steep by the road then flat (a bank), or flat by the road then steep (a shelf). A side that follows the road has no slope.",
        );
    }
    if let Some(typed) = metres_field(ui, "Land at the edge (m)##landoffset", land.offset) {
        let mm = line_tool::typed_land_offset(f64::from(typed) / 1000.0);
        edit(editor, |l, s| {
            line_tool::change_land(l, s, |d| d.offset = mm);
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "For a ditch or a raised bank: how far the land at the road's edge is above the road (below it when negative). A side that follows the road holds that height out to its land width; a set side's slope starts from it.",
        );
    }
}

pub(super) fn split_option(ui: &Ui, editor: &mut Editor, line: &Line, chosen: &[usize]) {
    let inner = |k: &&usize| **k > 0 && **k + 1 < line.points.len();
    let mut on = chosen
        .iter()
        .find(inner)
        .is_some_and(|&k| line.points[k].split);
    let none = chosen.iter().find(inner).is_none();
    ui.new_line();
    let toggled = crate::editor::greyed::unless(
        ui,
        none.then_some(
            "the start and the finish are timed places already: choose a point between them",
        ),
        || ui.checkbox("Split here##pointsplit", &mut on),
    );
    if toggled {
        edit(editor, |l, s| line_tool::set_split(l, s, on));
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    crate::editor::hint::note(
        ui,
        "A split is a timed place of the stage.",
        format!(
            "A timed place of the stage on this point, kept besides the ones \"Splits every\" makes (a spaced split within {:.0} m of it is dropped). A split is refused within {:.0} m of the start, the finish or another placed split, with the metres to move it. A stage has at most {} timed places.",
            f64::from(road_line::LEAST_SPLIT) / 1000.0,
            f64::from(road_line::LEAST_SPLIT) / 1000.0,
            rc2k_core::stage_edit::new_stage::MOST_TIMED
        ),
    );
}

/// "Start line here" and "Finish line here": the chosen point of the main road is where its start
/// line or its finish line is, in place of a run-up's length after the first point or a run-out's
/// before the last (a road whose ends are at its points only).
fn route_end_options(ui: &Ui, editor: &mut Editor, line: &Line, road: &Road, chosen: &[usize]) {
    let one = match chosen {
        [k] => Some(*k),
        _ => None,
    };
    let why = if road.ends != RoadEnds::AtPoints {
        Some(
            "the road's start and finish are its first and last points: tick \"Road ends at its points\" in the Road tab to place them",
        )
    } else if one.is_none() {
        Some("choose one point")
    } else {
        None
    };
    for (label, end) in [
        ("Start line here##pointstart", RouteEnd::Start),
        ("Finish line here##pointfinish", RouteEnd::Finish),
    ] {
        let mut on = one.is_some_and(|k| line.points[k].route_end == Some(end));
        if end == RouteEnd::Finish {
            ui.same_line();
        } else {
            ui.new_line();
        }
        let toggled = crate::editor::greyed::unless(ui, why, || ui.checkbox(label, &mut on));
        if toggled && let Some(k) = one {
            edit(editor, |l, _| line_tool::set_route_end(l, k, end, on));
        }
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    crate::editor::hint::note(
        ui,
        "The start or finish line is at this point.",
        format!(
            "Puts the line here instead of a run-up ({RUN_UP} checkpoints, about {:.0} m) after the first point, or a run-out ({RUN_OUT}, about {:.0} m) before the last. The road needs that much room before the start line and after the finish line. A road has one of each: marking a point takes the mark off another. The view shows the start in green and the finish in red.",
            RUN_UP as f64 * f64::from(TILE),
            RUN_OUT as f64 * f64::from(TILE)
        ),
    );
}

use rc2k_core::stage_edit::line_tool::SLIDER_MOST_RADIUS;

/// The button that starts a section at the chosen point of a road line (it begins as what is in
/// force there), with a note that none starts there.
fn start_section(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    ui.separator();
    crate::editor::hint::note(
        ui,
        "No section starts at this point.",
        "The road here is as the section before it has it.",
    );
    if ui.button("Start a section here") {
        start_section_here(editor, line, road, k);
    }
}

/// The Section tab of a road line: the section that starts at the one chosen point (its looks,
/// widths and sidewalks), else the line's sections to choose from (and, at a chosen point where
/// none starts, the button that starts one).
pub(super) fn sections_tab(ui: &Ui, editor: &mut Editor, line: &Line, road: Road) {
    let chosen: Vec<usize> = editor.lines.selected.iter().copied().collect();
    if let [k] = chosen[..]
        && line.section_from(k).is_some()
    {
        section_options(ui, editor, line, road, k);
        return;
    }
    let _wrap = ui.push_text_wrap_pos(0.0);
    match chosen[..] {
        [k] if k < line.points.len() => {
            let from = (0..=k)
                .rev()
                .find(|&n| line.section_from(n).is_some())
                .unwrap_or(0);
            ui.text(format!(
                "No section starts at point {}: it is in the section from point {}.",
                k + 1,
                from + 1
            ));
            if ui.button("Start a section here##sectionstart") {
                start_section_here(editor, line, road, k);
            }
        }
        _ => {
            ui.text("Choose a point to see the section that starts there.");
        }
    }
    crate::editor::hint::note(
        ui,
        "A section changes the road's looks from this point on.",
        "From this point the road can have its own pictures, widths, sidewalks and ground. Section 1 starts at point 1 and holds until the next section.",
    );
    ui.separator();
    ui.text("Sections:");
    let starts: Vec<usize> = (0..line.points.len())
        .filter(|&n| line.section_from(n).is_some())
        .collect();
    for (number, n) in starts.into_iter().enumerate() {
        if ui.button(format!(
            "Section {} from point {}##sectionat{n}",
            number + 1,
            n + 1
        )) {
            editor.lines.selected = BTreeSet::from([n]);
        }
    }
}

/// A section of road line `line` started at its point `k`, as the road is there (one step).
pub(in crate::editor) fn start_section_here(
    editor: &mut Editor,
    line: &Line,
    road: Road,
    k: usize,
) {
    let now = line_tool::section_in_force(line, road, k);
    edit(editor, |l, _| {
        if let Some(p) = l.points.get_mut(k) {
            p.section = Some(now);
        }
    });
}

/// The land beyond the verge on one side of a section (0 the driver's right, 1 the left): whether
/// it follows the road or is set to a height, for a set side what the height is measured from, the
/// height and the distance the land takes to reach it, and for either how wide the land is.
fn side_land_options(
    ui: &Ui,
    editor: &mut Editor,
    section: &RoadSection,
    side: usize,
    set: super::looks::SetSection,
) {
    let name = if side == 0 { "right" } else { "left" };
    let land = section.land(side);
    let width = land.width();
    ui.text(format!("Land on the {name}:"));
    ui.same_line();
    let follows = land.set().is_none();
    if ui.radio_button_bool(format!("follows the road##secland{name}f"), follows) && !follows {
        set(editor, &|s| {
            s.set_land(side, SideLand::Follows { width });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "For land level with the road beside it. The land keeps the height of the road's edge straight out to the land width, climbing and falling with the road, and ends there in an open edge, with nothing laid beyond: the same as \"set height\", over the road, 0 m. A point's \"Land at the edge\" lifts or lowers it.",
        );
    }
    ui.same_line();
    if ui.radio_button_bool(format!("set height##secland{name}s"), !follows) && follows {
        set(editor, &|s| {
            s.set_land(side, SideLand::Set(SetLand::default().with_width(width)));
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            format!(
                "For a cutting (both sides over the road), an embankment (both under) or a road along a hillside. The land beside the verge goes to a height you set and holds it out to the land width ({:.0} m to start with), where it ends in an open edge, with nothing laid beyond. It changes over {EASE:.0} m where the next section differs.",
                f64::from(land_ease::DEFAULT_LAND_WIDTH) / 1000.0
            ),
        );
    }
    ui.indent();
    match land.set() {
        Some(held) => set_height_options(ui, editor, held, side, set),
        None => {
            // Shown greyed: a side that follows the road holds the road's own height.
            ui.text_disabled(
                "Height and slope width: the road's own (set a height to change them)",
            );
        }
    }
    let (narrowest, widest) = land_ease::LAND_WIDTHS.into_inner();
    if let Some(mm) = metres_field(ui, &format!("Land width (m)##secland{name}w"), width) {
        let width = mm.clamp(narrowest, widest);
        set(editor, &|s| {
            s.set_land(side, land.with_width(width));
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            format!(
                "Where the land on the {name} ends, in metres from the verge's edge ({:.0} to {:.0} m): an open edge, best out of the player's sight. Another road's land laid past it eases to its own within {:.0} m; the section's own ground is always laid whole.",
                f64::from(narrowest) / 1000.0,
                f64::from(widest) / 1000.0,
                land_ease::PAST_END + land_ease::END_FADE
            ),
        );
    }
    ui.unindent();
}

/// The settings of a side set to a height (`held`): what the height is measured from, the height
/// and the distance the land takes to reach it.
fn set_height_options(
    ui: &Ui,
    editor: &mut Editor,
    held: SetLand,
    side: usize,
    set: super::looks::SetSection,
) {
    let name = if side == 0 { "right" } else { "left" };
    for from in LandFrom::ALL {
        if ui.radio_button_bool(
            format!("{}##secland{name}{from:?}", from.name()),
            held.from == from,
        ) && held.from != from
        {
            // The number is kept as the same height beside a road at the flat ground's height.
            let now = held.measured_from(from, new_stage::HEIGHT * 1000);
            set(editor, &|s| s.set_land(side, SideLand::Set(now)));
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                match from {
                    LandFrom::Road => {
                        "Metres above the road (below it when negative): the land follows the road up and down."
                    }
                    LandFrom::Stage => {
                        "A level of the stage, on the same scale as the points' heights (the flat ground is 10 m): the land stays there however the road climbs."
                    }
                },
            );
        }
        ui.same_line();
    }
    ui.new_line();
    let (least, most) = SetLand::heights(held.from).into_inner();
    if let Some(mm) = metres_field(ui, &format!("Height (m)##secland{name}h"), held.height) {
        let height = mm.clamp(least, most);
        set(editor, &|s| {
            s.set_land(side, SideLand::Set(SetLand { height, ..held }));
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            format!(
                "The height the land on the {name} goes to: {} ({:.0} to {:.0} m).",
                match held.from {
                    LandFrom::Road => "metres over the road, negative under it",
                    LandFrom::Stage => "the level, as the points' heights are given",
                },
                f64::from(least) / 1000.0,
                f64::from(most) / 1000.0
            ),
        );
    }
    let (nearest, furthest) = land_ease::EASES.into_inner();
    if let Some(mm) = metres_field(ui, &format!("Slope width (m)##secland{name}d"), held.ease) {
        let ease = mm.clamp(nearest, furthest);
        set(editor, &|s| {
            s.set_land(side, SideLand::Set(held.with_ease(ease)));
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            format!(
                "How far from the verge's edge the land takes to reach that height ({:.0} to {:.0} m): short is a steep bank, long a gentle slope. Past it the height holds out to the land width.",
                f64::from(nearest) / 1000.0,
                f64::from(furthest) / 1000.0
            ),
        );
    }
}

/// The section that starts at the chosen point of a road line: its looks, widths and sidewalks,
/// and the button that takes it away (the first section, at point 1, is always there).
fn section_options(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    let Some(section) = line.section_from(k) else {
        return;
    };
    let number = (0..=k).filter(|&n| line.section_from(n).is_some()).count();
    ui.text(format!("Section {number}, from point {}", k + 1));
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        if k == 0 {
            crate::editor::hint::note(
                ui,
                "The road's first section: it starts at point 1 and is always there.",
                "From the first point the road has these looks, widths and sidewalks until the next section. Every road has one; it cannot be deleted.",
            );
        } else {
            crate::editor::hint::note(
                ui,
                "From here the road has these looks, widths and sidewalks.",
                "Until the next section the road has these looks, widths and sidewalks. Widths and sidewalks ease in over a short run; the looks change in one cut across the road.",
            );
        }
    }
    let set = move |editor: &mut Editor, change: &dyn Fn(&mut RoadSection)| {
        edit(editor, |l, _| {
            if let Some(s) = l.section_from_mut(k) {
                change(s);
            }
        });
    };
    take_looks_from_stage(ui, editor, k);
    if crate::editor::lines::world_mapped(editor, section.road.texture) {
        let _wrap = ui.push_text_wrap_pos(0.0);
        crate::editor::hint::note(
            ui,
            "The road's picture is laid from the world: Apply gives it a texture of its own.",
            "The road's picture is laid from the world, so it would turn with the road's direction. Apply gives the road a texture of its own, laid along the road.",
        );
    }
    section_bands(ui, editor, &section, road.ground, k, &set);
    picture_blend_options(ui, editor, &section, k, &set);
    if let Some(mm) = metres_field(ui, "Road half width (m)##secroadh", section.half_width) {
        set(editor, &|s| s.half_width = mm);
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "Half the width of the road surface, from the middle to the edge, as the section has it.",
        );
    }
    if let Some(mm) = metres_field(ui, "Verge width (m)##secroadv", section.verge_width) {
        set(editor, &|s| s.verge_width = mm);
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "How wide the verge is on each side of the road, beside the road surface.",
        );
    }
    if let Some(mm) = metres_field(
        ui,
        "Ground on the right (m)##secgroundr",
        section.ground_right,
    ) {
        set(editor, &|s| {
            s.ground_right = mm.clamp(*GROUNDS.start(), *GROUNDS.end());
        });
    }
    if let Some(mm) = metres_field(
        ui,
        "Ground on the left (m)##secgroundl",
        section.ground_left,
    ) {
        set(editor, &|s| {
            s.ground_left = mm.clamp(*GROUNDS.start(), *GROUNDS.end());
        });
    }
    crate::editor::hint::note(
        ui,
        format!(
            "Flat ground beside the verge: {} to {} m each side.",
            f64::from(*GROUNDS.start()) / 1000.0,
            f64::from(*GROUNDS.end()) / 1000.0
        ),
        format!(
            "The flat ground beside the verge, {} to {} m each side (as a driver sees the road; 0 is no ground there, the verge is the last of the road); it eases over the same run as the other widths.",
            f64::from(*GROUNDS.start()) / 1000.0,
            f64::from(*GROUNDS.end()) / 1000.0
        ),
    );
    for side in 0..2 {
        side_land_options(ui, editor, &section, side, &set);
    }
    ui.text("Sidewalks:");
    for sides in Sides::ALL {
        ui.same_line();
        if ui.radio_button_bool(
            format!("{}##secwalks{}", sides.name(), sides.name()),
            section.sidewalks.sides == sides,
        ) {
            // The first time a sidewalk is asked for, it gets the pictures Port Soderick's town has.
            let first = line_tool::first_sidewalk(&section, sides);
            let pictures = if first {
                default_sidewalk_pictures(editor)
            } else {
                None
            };
            set(editor, &|s| {
                line_tool::set_sidewalks(s, sides, first, pictures);
            });
        }
    }
    if section.sidewalks.sides != Sides::None {
        sidewalk_band(ui, editor, &section, &set);
        if section.verge_looks_like_sidewalk() {
            ui.text_colored(
                PICKING,
                "The verge has the sidewalk's picture, so it looks like a second sidewalk. Pick another picture for the verge (the section's Verge, grass for instance).",
            );
        }
        ui.text_disabled(format!(
            "The kerb is {} to {} m high, the sidewalk {} to {} m wide.",
            f64::from(*KERBS.start()) / 1000.0,
            f64::from(*KERBS.end()) / 1000.0,
            f64::from(*SIDEWALKS.start()) / 1000.0,
            f64::from(*SIDEWALKS.end()) / 1000.0
        ));
    }
    if k > 0 && ui.button("Delete the section") {
        edit(editor, |l, _| {
            if let Some(p) = l.points.get_mut(k) {
                p.section = None;
            }
        });
    }
}

/// "Blend into this section": where this section changes the road's, verge's or sidewalk's picture
/// from the section before's, whether the new one fades in over the faces before the section starts
/// (and over how far) instead of cutting. Section 1 has no section before it: greyed, with why.
fn picture_blend_options(
    ui: &Ui,
    editor: &mut Editor,
    section: &RoadSection,
    k: usize,
    set: SetSection,
) {
    let no_blend = (k == 0)
        .then_some("Section 1 starts the road: there is no section before it to blend from.");
    let mut on = section.blend.on;
    let toggled = crate::editor::greyed::unless(ui, no_blend, || {
        ui.checkbox("Blend into this section##secblend", &mut on)
    });
    if no_blend.is_none() && ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "Fades this section's pictures in where they differ from the section before's, instead of cutting. A face that already has a picture over its own keeps it.",
        );
    }
    if toggled {
        set(editor, &|s| s.blend.on = on);
    }
    if section.blend.on && k > 0 {
        let typed = metres_field(ui, "Blend length (m)##secblendlen", section.blend.length);
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "How many metres before this section starts the new picture fades in (no further back than the section before starts).",
            );
        }
        if let Some(mm) = typed {
            let (least, most) = road_blend::BLEND_LENGTHS.into_inner();
            set(editor, &|s| s.blend.length = mm.clamp(least, most));
        }
    }
}

/// "Take the looks from the stage as it is now": the stage's road, verge (with the picture over it
/// and its fade) and ground pictures given to the section from point `k` and the line's ground.
fn take_looks_from_stage(ui: &Ui, editor: &mut Editor, k: usize) {
    if !ui.button("Take the looks from the stage as it is now") {
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "Gives this section the stage's own road and verge pictures, and the line the stage's ground picture (only the ground a car drives on counts).",
            );
        }
        return;
    }
    let Some((r, v, g)) = new_stage::looks_of_three(&editor.image) else {
        editor.refuse("the stage has no road, verge and ground looks to take".to_owned());
        return;
    };
    // The stage's own picture over the verge and its fade come with the verge's look.
    let over = new_stage::verge_over_of(&editor.image, v);
    edit(editor, |l, _| {
        if let Spec::Road(road) = &mut l.spec {
            road.ground = g;
        }
        if let Some(s) = l.section_from_mut(k) {
            s.road = r;
            s.verge = Look {
                second_texture: over.map_or(0, |(texture, _)| texture),
                ..v
            };
            if let Some((_, fade)) = over {
                s.fades = s.fades.with(Band::Verge, fade);
            }
        }
    });
}

/// The button that starts a side road at the chosen point of a road line: a new secondary road line
/// whose first point is there (a point with a bend radius makes the side road start on the bend's
/// arc); the points clicked next lead away from it.
pub(super) fn side_road_options(ui: &Ui, editor: &mut Editor, line: &Line, road: Road, k: usize) {
    ui.separator();
    if !ui.button("Start a side road here") {
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "Starts a secondary road at this point (it follows the point and takes the road's height there): click the ground for its next points. Where it meets this road a junction is made; at a bend it starts on the arc, at a square corner it makes a T.",
            );
        }
        return;
    }
    start_side_road(editor, line, road, k);
}

/// A new secondary road started at point `k` of road line `line`, its first point attached to it:
/// it is the line being edited, its first point chosen.
pub(in crate::editor) fn start_side_road(editor: &mut Editor, line: &Line, road: Road, k: usize) {
    let id = editor.next_line_id();
    let Some(side) = line_tool::side_road(id, line, road, k) else {
        return;
    };
    let mut lines = editor.session.lines().to_vec();
    lines.push(side);
    editor.lines.current = Some(id);
    editor.lines.selected = BTreeSet::from([0]);
    set_lines(editor, lines);
    editor.message = format!(
        "side road {id} started at point {} of {}: click the ground for its next points",
        k + 1,
        line.label()
    );
}

/// The button that makes a ford at the chosen point of a road line (the road dips under water
/// there), with a note that none is there.
fn make_ford(ui: &Ui, editor: &mut Editor, k: usize) {
    ui.separator();
    crate::editor::hint::note(
        ui,
        "No ford at this point.",
        "A ford dips the road under flat water, as the game's fords do. It is refused when too deep, too steep or uneven, on a junction, beside a sidewalk or near the road's end.",
    );
    if ui.button("Make a ford here") {
        // The water's picture starts from one of the stage's own water textures, if it has one.
        let texture = crate::editor::browser::water_texture(editor).unwrap_or(0);
        let ford = Ford {
            water: Look {
                kind: 4,
                texture,
                ..Look::default()
            },
            ..Ford::default()
        };
        edit(editor, |l, _| {
            if let Some(p) = l.points.get_mut(k) {
                p.ford = Some(ford);
            }
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "The road dips under flat water here, as the game's fords do; the wheels get the game's splash, sound and slowing. Not on a junction, a sidewalk or a steep road.",
        );
    }
}

/// The ford at the chosen point of a road line (the Ford tab): its length, depth, bank and water,
/// and the button that takes it away.
pub(super) fn ford_options(ui: &Ui, editor: &mut Editor, line: &Line, k: usize) {
    let Some(ford) = line.points.get(k).and_then(|p| p.ford) else {
        return;
    };
    ui.text(format!("A ford at point {}:", k + 1));
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        crate::editor::hint::note(
            ui,
            "The ford is centred on the point.",
            "The bed is flat for the bottom's length and eases up over a ramp each side.",
        );
    }
    let set = move |editor: &mut Editor, change: &dyn Fn(&mut Ford)| {
        edit(editor, |l, _| {
            if let Some(f) = l.points.get_mut(k).and_then(|p| p.ford.as_mut()) {
                change(f);
            }
        });
    };
    if let Some(mm) = metres_field(ui, "Bottom length (m)##fordbottom", ford.bottom) {
        set(editor, &|f| f.bottom = mm);
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "How long the flat bottom of the ford is along the road.",
        );
    }
    if let Some(mm) = metres_field(ui, "Depth (m)##forddepth", ford.depth) {
        set(editor, &|f| f.depth = mm);
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "How far the road dips below its own level at the ford's bottom.",
        );
    }
    if let Some(mm) = metres_field(ui, "Bank beyond the verge (m)##fordbank", ford.bank) {
        set(editor, &|f| f.bank = mm);
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(ui, "How far the water's bank reaches out beyond the verge.");
    }
    {
        let _id = ui.push_id("ford water");
        look_picker(
            ui,
            editor,
            PickTarget::FordWater,
            "Water",
            "none chosen",
            ford.water,
            |editor, look| {
                set(editor, &|f| f.water = look);
            },
        );
    }
    crate::editor::hint::note(
        ui,
        format!("The ramps are {:.1} m long here.", ford.ramp()),
        format!(
            "The bottom is {} to {} m long, the depth {} to {} m, the bank {} to {} m wide. The ramps are {:.1} m long here.",
            f64::from(*BOTTOMS.start()) / 1000.0,
            f64::from(*BOTTOMS.end()) / 1000.0,
            f64::from(*DEPTHS.start()) / 1000.0,
            f64::from(*DEPTHS.end()) / 1000.0,
            f64::from(*BANKS.start()) / 1000.0,
            f64::from(*BANKS.end()) / 1000.0,
            ford.ramp()
        ),
    );
    if ui.button("Delete the ford") {
        edit(editor, |l, _| {
            if let Some(p) = l.points.get_mut(k) {
                p.ford = None;
            }
        });
    }
}
