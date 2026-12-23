//! Apply of a line: the stage made again from the line, what the road line's Apply carries over, and the
//! history that takes an Apply back and does it again.

use super::*;
use crate::editor::preset_pictures::{Added, add_missing, slot_table};
use crate::editor::state::KeptStage;
use rc2k_core::stage_edit::image::FaceBytes;
use rc2k_core::stage_edit::pace_doc::MainRoad;
use rc2k_core::stage_edit::wall_preset;

/// What a line made of poles needs from the game's objects: the record of its marker and the
/// tables (a slot, pictures) the stage needs to draw the kind.
pub(super) fn pole_record(
    editor: &Editor,
    poles: &Poles,
) -> Result<(rc2k_core::stage_edit::image::FaceBytes, Extras, Vec<String>), String> {
    let entry = editor
        .objects
        .catalogue
        .entry(poles.kind)
        .cloned()
        .ok_or_else(|| {
            format!(
                "object {} is not known (the game's objects are read when the tool's panel is up: {})",
                poles.kind,
                editor
                    .objects
                    .catalogue
                    .progress()
                    .unwrap_or_else(|| "none has that kind".to_owned())
            )
        })?;
    let prefs = crate::editor::objects::stage_prefs(editor)
        .ok_or_else(|| "the stage's settings are not known".to_owned())?;
    let face = editor
        .image
        .faces
        .iter()
        .position(is_drawn)
        .ok_or_else(|| "the course has no drawn face".to_owned())?;
    let plan = objects::plan(
        &editor.image,
        &prefs,
        &entry.choice,
        &entry.skins,
        &entry.places,
        [0; 3],
        0,
        face as u32,
    )
    .map_err(|e| e.0)?;
    let record = plan
        .face
        .marker
        .ok_or_else(|| "the object has no record".to_owned())?;
    Ok((record, plan.tables, plan.notes))
}

/// What line `id` makes on the ground as the editor holds it: its faces (and the ground it cuts,
/// the objects it stands), the tables its objects need, and what is to be told.
pub(in crate::editor) fn build_made(
    editor: &Editor,
    id: u32,
) -> Result<(Made, Extras, Vec<String>), EditError> {
    let line = editor
        .session
        .line(id)
        .cloned()
        .ok_or_else(|| EditError::new(format!("line {id} is not there")))?;
    let (made, tables, mut notes) = match line.spec {
        Spec::Wall(f) => (
            line_tool::wall_made(&editor.image, &editor.session, &line, &f)
                .map_err(EditError::new)?,
            Extras::default(),
            Vec::new(),
        ),
        Spec::Poles(p) => {
            let (record, tables, notes) = pole_record(editor, &p).map_err(EditError::new)?;
            let made = line_tool::poles_made(&editor.image, &editor.session, &line, &p, &record)
                .map_err(EditError::new)?;
            (made, tables, notes)
        }
        Spec::Stream(t) => {
            let worked =
                crate::editor::lines_tie_ui::roads_for_stream(editor).map_err(EditError::new)?;
            let roads: Vec<RoadRef<'_>> = worked
                .iter()
                .map(|(label, road)| RoadRef {
                    label: label.clone(),
                    road,
                })
                .collect();
            let made = line_tool::stream_made(&editor.image, &editor.session, &line, &t, &roads)?;
            (made, Extras::default(), Vec::new())
        }
        Spec::Road(_) => return Err(EditError::new(line_tool::ROAD_BUILDS_A_STAGE)),
    };
    notes.extend(made.notes.iter().cloned());
    Ok((made, tables, notes))
}

/// Apply: line `id` is built again from its points and settings (one step). A refusal rings the
/// line's points in the view.
pub(in crate::editor) fn apply(editor: &mut Editor, id: u32) {
    let refusals = editor.status.refusals;
    editor.lines.refused = None;
    apply_built(editor, id);
    // The bar at the top of the Item panel tells it until the line changes or an Apply starts.
    if editor.status.refusals != refusals
        && let Some(line) = editor.session.line(id)
    {
        let why = editor.refusal.clone().unwrap_or_default();
        editor.lines.refused = Some(super::ApplyRefusal {
            line: id,
            fingerprint: line.fingerprint(),
            why: why.strip_prefix("not applied: ").unwrap_or(&why).to_owned(),
        });
    }
    // A refusal that names its place is marked there; one that does not rings the line's points.
    if editor.status.refusals != refusals
        && editor.status.place.is_none()
        && let Some(points) = editor.session.line(id).map(|l| l.points.clone())
    {
        let ground = ground_of(editor);
        let places = points.iter().map(|p| world(&ground, p, 0.15)).collect();
        crate::editor::status::ring(editor, places);
    }
}

pub(super) fn apply_built(editor: &mut Editor, id: u32) {
    if crate::editor::host_edits::takes_faces(editor) {
        // A mode that takes the faces tools add lays what the line builds as entries of its document.
        crate::editor::host_edits::apply_line(editor, id);
        return;
    }
    if editor.host_edits_refused() {
        return;
    }
    let Some(line) = editor.session.line(id).cloned() else {
        return;
    };
    if let Some(why) = super::missing_texture_of(editor, &line) {
        editor.refuse(format!("not applied: {why}"));
        return;
    }
    if matches!(line.spec, Spec::Road(_)) {
        apply_road(editor, &line);
        return;
    }
    let (made, tables, notes) = match build_made(editor, id) {
        Ok(built) => built,
        // A refusal about a place (a bridge's crossing) marks it in the view.
        Err(why) => {
            editor.refuse_at(format!("not applied: {}", why.0), why.1);
            return;
        }
    };
    match editor
        .session
        .apply_line(&mut editor.image, id, &made, &tables)
    {
        Ok(applied) => {
            let mut message = line_tool::built_message(&line.label(), &applied, &notes);
            // A closed road's barrier is laid with its road: a wall it ends at, applied alone,
            // leaves the bar as it was.
            let fit = crate::editor::lines_tie_ui::barriers_meeting(editor, &line);
            if !fit.is_empty() {
                message.push_str(&format!(
                    " - Apply {} to fit its barrier to the wall",
                    fit.join(", ")
                ));
            }
            said(editor, Some(applied.changed), "");
            editor.refusal = None;
            if !made.warnings.is_empty() {
                message.push_str(&warnings_tail(made.warnings.len()));
            }
            told_warnings(editor, made.warnings);
            editor.message = message;
        }
        Err(why) => editor.refuse(format!("not applied: {}", why.0)),
    }
}

/// What a build's message says of its warnings.
pub(in crate::editor) fn warnings_tail(count: usize) -> String {
    format!(
        " - WARNING: {count} place(s) may look or drive wrong, ringed in the view (the Lines panel lists them)"
    )
}

/// The warnings of the build just made become the ones ringed in the view, and each is in the
/// history with its place.
pub(in crate::editor) fn told_warnings(
    editor: &mut Editor,
    warnings: Vec<rc2k_core::stage_edit::trouble::Warning>,
) {
    for warning in &warnings {
        editor.status.warned(&warning.message, warning.place);
    }
    editor.build_warnings = warnings;
}

/// The lines the road line's Apply left to build again, now that the new course is the editor's:
/// each is applied as the player's Apply would, in the order `road_apply::others_in_order` gives.
/// What they build is part of the Apply's one step (the session starts after them). A line that no
/// longer builds (its ground is gone) stays a line, unbuilt, and is named with its reason.
pub(in crate::editor) fn reapply(editor: &mut Editor) {
    if editor.rebase.is_some() || editor.rebase_kept.is_some() || editor.reapply_lines.is_empty() {
        return;
    }
    let ids = std::mem::take(&mut editor.reapply_lines);
    let before = editor.message.clone();
    // The warnings of the road build stay, with those of each line built again after it.
    let mut warned = std::mem::take(&mut editor.build_warnings);
    let mut refused: Vec<String> = Vec::new();
    for &id in &ids {
        let Some(label) = editor.session.line(id).map(Line::label) else {
            continue;
        };
        editor.refusal = None;
        apply(editor, id);
        warned.append(&mut editor.build_warnings);
        if let Some(why) = editor.refusal.take() {
            // The reason without the words the line's own Apply puts before it.
            let why = why.strip_prefix("not applied: ").unwrap_or(&why);
            let why = why.strip_prefix(&format!("{label}: ")).unwrap_or(why);
            refused.push(format!("{label} ({why})"));
        }
    }
    editor.build_warnings = warned;
    editor.session.begin_here();
    editor
        .modes
        .timeline
        .settle(rc2k_core::stage_edit::timeline::Owner::Stage, 0);
    let message = road_apply::reapplied_message(&before, ids.len() - refused.len(), &refused);
    if refused.is_empty() {
        editor.refusal = None;
        editor.message = message;
    } else {
        // Shown in red, and kept in the Messages window.
        editor.refuse(message);
    }
}

/// Apply of the road line: the stage is made again from the line (the road, verges and ground, the
/// route, the cameras; the map picture is written with the stage when it is saved). The editor goes
/// on from the new course with the lines kept, and the history of edits starts again (a rebuilt stage
/// has no step to undo to). The other lines stood on the ground it replaces: they are applied again
/// on the new ground once the editor holds the new course (`reapply`).
pub(super) fn apply_road(editor: &mut Editor, line: &Line) {
    let bare = editor.lines.bare == Bare::Laying(line.id);
    let waiting = apply_road_as(editor, line, bare);
    // Laying the stage from its lines alone is this one Apply: once it is done or refused, an
    // Apply is an Apply again.
    if bare && !waiting {
        editor.lines.bare = Bare::Off;
    }
}

/// `apply_road`, laying the stage from its lines alone when `bare` (`road_apply::lay_bare`).
/// Whether it waits for its build (started here: the apply is asked again when it is done).
fn apply_road_as(editor: &mut Editor, line: &Line, bare: bool) -> bool {
    let label = line.label();
    // The kinds of the textures numbered after the stage's own (a game stage's edit list has some).
    let listed: Vec<u32> = if matches!(editor.target, crate::editor::state::Target::Edits) {
        editor
            .session
            .list()
            .textures
            .iter()
            .map(|t| t.kind)
            .collect()
    } else {
        Vec::new()
    };
    // The posts of the gates and the barriers of closed roads, with the tables the stage needs to
    // draw them.
    let gates = match kits(editor, line.id) {
        Ok(kits) => kits,
        Err(why) => {
            editor.refuse(format!("not applied: {why}"));
            return false;
        }
    };
    let mut textures = Textures {
        records: &editor.lines.records,
        base: &editor.base_table,
        extras: &mut editor.extras.textures,
        listed: &listed,
    };
    let kit = gates.0.clone();
    let planned = if bare {
        road_apply::plan_bare(&editor.image, &editor.session, &mut textures, line.id, kit)
    } else {
        road_apply::plan(
            &editor.image,
            &editor.session,
            &mut textures,
            line.id,
            editor.laid_reference.is_some(),
            kit,
        )
    };
    let plan = match planned {
        Ok(plan) => plan,
        Err(why) => {
            editor.refuse(format!("not applied: {why}"));
            return false;
        }
    };
    // The roads are built on a thread of their own (a very long road takes a while, and may be
    // cancelled): the first time here starts the build and waits for it; when it is done the
    // apply is asked again and finds it.
    let inputs = plan.inputs();
    let output = match editor.lines.jobs.take_apply(&inputs) {
        Some(Ok(output)) => output,
        Some(Err(why)) => {
            editor.refuse_at(format!("not applied: {}", why.0), why.1);
            return false;
        }
        None => {
            editor
                .lines
                .jobs
                .start(inputs, crate::editor::road_job::Purpose::Apply(line.id));
            return true;
        }
    };
    // What the last Apply laid, which hand work is told from (not wanted when nothing is carried).
    let stored = match editor
        .laid_reference
        .as_deref()
        .filter(|_| !bare)
        .map(CourseImage::parse_file)
    {
        Some(Ok((image, _))) => Some(image),
        Some(Err(why)) => {
            editor.refuse(format!(
                "not applied: the record of what the roads laid last time (lines.laid beside the stage's lines) cannot be read: {}",
                why.0
            ));
            return false;
        }
        None => None,
    };
    let before_failed = output.before_failed;
    let laid = if bare {
        road_apply::lay_bare(plan, output.built)
    } else {
        road_apply::lay_from(
            &editor.image,
            &editor.session,
            plan,
            output.built,
            output.before,
            stored,
        )
    };
    // The view's reach the stage's settings give: the faces one view holds are counted with it.
    let reach = crate::editor::objects::stage_prefs(editor)
        .map(|prefs| rc2k_core::stage_edit::view_room::most_reach(&prefs.reach_by_level()))
        .ok_or_else(|| "the stage's settings cannot be read".to_owned());
    let finished = reach.and_then(|reach| {
        editor.extras_to_save().and_then(|mut extras| {
            merge_tables(&mut extras, &gates.1);
            road_apply::finish(
                &laid,
                editor.session.lines(),
                editor.stage,
                &extras,
                &label,
                reach,
            )
        })
    });
    let finished = match finished {
        Ok(finished) => finished,
        Err(why) => {
            editor.refuse(format!("not applied: {why}"));
            return false;
        }
    };
    editor.lines.preview.set_place(None);
    // The stage as it is now, with its history of edits, to give back when the Apply is undone.
    let dropped = editor.apply_history.applied(kept_of(editor));
    crate::editor::panel::sync_timeline(editor);
    editor
        .modes
        .timeline
        .made(rc2k_core::stage_edit::timeline::Owner::Apply);
    editor.message = format!(
        "{}{}{}",
        if bare {
            "the stage laid again from its lines alone: "
        } else {
            ""
        },
        road_apply::message(&label, &laid, &finished),
        dropped.note(editor.apply_history.budget())
    );
    // The pace notes stay on their road: the main road as the course on the editor was made from
    // it, and as it is made now.
    let lines = editor.session.lines();
    let (road_before, road_after) = (MainRoad::built_of(lines), MainRoad::now_of(lines));
    if let Some(line) = crate::editor::pace_notes::follow_apply(
        editor,
        road_before.as_ref(),
        road_after.as_ref(),
        &finished.file,
    ) {
        editor.message.push_str(&line);
    }
    if let Some(why) = before_failed {
        editor.message.push_str(&format!(
            " (the roads as they were could not be built, so hand work was told without them and may include what the roads laid: {why})"
        ));
    }
    editor.rebase = Some(finished.file);
    editor.rebase_after_apply = true;
    editor.road_work_unsaved = true;
    editor.rebase_lines = finished.side;
    editor.keep_message = true;
    editor.carry_notes = laid.carried.unplaced;
    editor.carry_count = laid.carried.unplaced_count;
    editor.carry_stuck = laid.carried.stuck;
    editor.build_notes = laid.built.notes;
    told_warnings(editor, laid.built.warnings);
    // The build's notes are in the Messages window too.
    for note in &editor.build_notes {
        editor.status.noted(&format!("Warning: {note}"));
    }
    if !editor.build_warnings.is_empty() {
        let tail = warnings_tail(editor.build_warnings.len());
        editor.message.push_str(&tail);
    }
    editor.reapply_lines = finished.others;
    editor.refusal = None;
    false
}

/// What an Apply of road line `applied` makes its gates and the barriers of its closed roads of
/// (`road_apply::Kits`), with the tables (slots, pictures) the stage still needs to draw them.
/// Refused with the reason (also when the barrier's textures had to be asked for: the Apply is
/// made again once the stage has them).
fn kits(editor: &mut Editor, applied: u32) -> Result<(road_apply::Kits, Extras), String> {
    let lines = editor.session.lines();
    let gates = road_apply::needs_gate_kit(lines, applied);
    let closed = road_apply::needs_closed_kit(lines, applied);
    let mut kinds = Vec::new();
    if gates {
        kinds.extend([road_gates::START_POST, road_gates::SPLIT_POST]);
    }
    if closed == Some(true) {
        kinds.push(road_closed::CONE);
    }
    let wall = match closed {
        Some(_) => Some(barrier_wall(editor)?),
        None => None,
    };
    let (records, tables) = object_records(editor, &kinds)?;
    let mut records = records.into_iter();
    let mut kits = road_apply::Kits::default();
    if gates {
        let (Some(start), Some(split)) = (records.next(), records.next()) else {
            return Err("the gates' posts: their records are not two".to_owned());
        };
        kits.gates = Some(road_gates::GateKit { start, split });
    }
    kits.closed = wall.map(|wall| road_closed::ClosedKit {
        wall,
        cone: records.next(),
        walls: editor
            .session
            .lines()
            .iter()
            .filter(|l| matches!(l.spec, Spec::Wall(_)))
            .cloned()
            .collect(),
    });
    Ok((kits, tables))
}

/// The wall of the look "Road closed" on the stage's textures, the textures it needs added to the
/// stage first.
fn barrier_wall(editor: &mut Editor) -> Result<Wall, String> {
    let preset = wall_preset::road_closed();
    let missing = preset.missing(&slot_table(editor));
    match add_missing(editor, missing, 0)? {
        Added::Now(_) => {}
        Added::Asked(n) => {
            return Err(format!(
                "the barrier of a closed road needs {n} texture(s) the stage has not got: they are asked for, Apply again when the stage has them"
            ));
        }
    }
    let base = Wall {
        snap: false,
        ..Wall::default()
    };
    preset
        .laid_on(base, &slot_table(editor))
        .map_err(|e| format!("the barrier of a closed road: {}", e.0))
}

/// The records of objects of `kinds` as the stage can stand them (in that order), with the slots of
/// the stage's table of objects that hold their kinds, and the tables (a slot, pictures) the stage
/// still needs to draw them.
fn object_records(editor: &Editor, kinds: &[u32]) -> Result<(Vec<FaceBytes>, Extras), String> {
    if kinds.is_empty() {
        return Ok((Vec::new(), Extras::default()));
    }
    let entries = crate::editor::objects::entries_of(editor.stage, kinds)?;
    let mut prefs = crate::editor::objects::stage_prefs(editor)
        .ok_or_else(|| "the stage's settings are not known".to_owned())?;
    let face = editor
        .image
        .faces
        .iter()
        .position(is_drawn)
        .ok_or_else(|| "the course has no drawn face".to_owned())?;
    let mut tables = Extras::default();
    let mut records = Vec::new();
    for entry in &entries {
        let plan = objects::plan(
            &editor.image,
            &prefs,
            &entry.choice,
            &entry.skins,
            &entry.places,
            [0; 3],
            0,
            face as u32,
        )
        .map_err(|e| e.0)?;
        records.push(
            plan.face
                .marker
                .ok_or_else(|| "the object has no record".to_owned())?,
        );
        // The next object knows the slot and the pictures this one takes.
        prefs
            .add_objects(&plan.tables)
            .map_err(|e| e.0.to_owned())?;
        merge_tables(&mut tables, &plan.tables);
    }
    if records.len() != kinds.len() {
        return Err(format!(
            "{} object record(s) for {} kind(s)",
            records.len(),
            kinds.len()
        ));
    }
    Ok((records, tables))
}

/// The tables `from` has laid over `into`'s: what `into` has stays.
pub(super) fn merge_tables(into: &mut Extras, from: &Extras) {
    for &(slot, kind) in &from.object_slots {
        if !into.object_slots.iter().any(|&(s, _)| s == slot) {
            into.object_slots.push((slot, kind));
        }
    }
    for &(kind, picture) in &from.skins {
        if !into.skins.iter().any(|&(k, _)| k == kind) {
            into.skins.push((kind, picture));
        }
    }
    for &picture in &from.pictures {
        if !into.pictures.contains(&picture) {
            into.pictures.push(picture);
        }
    }
}

/// The hand work the last Apply could not place is forgotten: what was kept where it was is taken
/// out of the stage (one step), and the list is cleared.
pub(super) fn forget_carried(editor: &mut Editor) {
    if editor.host_edits_refused() {
        return;
    }
    let carried = road_carry::Carried {
        stuck: std::mem::take(&mut editor.carry_stuck),
        ..road_carry::Carried::default()
    };
    let faces = carried.stuck_faces(&editor.image, &road_apply::hand_work(&editor.session));
    editor.carry_notes.clear();
    editor.carry_count = 0;
    if faces.is_empty() {
        editor.message = "the list of hand work not placed is cleared".to_owned();
        return;
    }
    let count = faces.len();
    let did = editor.session.set_removed(&mut editor.image, &faces, true);
    let taken = did.is_some();
    said(editor, did, "nothing to take out");
    if taken {
        editor.message = format!(
            "{count} piece(s) of hand work not placed taken out of the stage (the list is cleared; Ctrl+Z puts the faces back, not the list)"
        );
    }
}

/// The stage as the editor holds it now, with its history of edits.
fn kept_of(editor: &Editor) -> KeptStage {
    KeptStage {
        image: editor.image.clone(),
        session: editor.session.clone(),
        extras: editor.extras.clone(),
        laid_reference: editor.laid_reference.clone(),
    }
}

/// The editor goes on from `kept`, a stage as it was (the road line's Apply undone or redone).
fn go_to(editor: &mut Editor, kept: KeptStage, message: &str) {
    editor.rebase_kept = Some(Box::new(kept));
    editor.road_work_unsaved = true;
    editor.reapply_lines.clear();
    editor.carry_notes.clear();
    editor.carry_count = 0;
    editor.carry_stuck.clear();
    editor.build_notes.clear();
    editor.build_warnings.clear();
    editor.keep_message = true;
    editor.refusal = None;
    editor.message = message.to_owned();
}

/// Undo of the road line's Apply: the stage as it was before it, with its edits and the steps that
/// made them (undone one by one after it). False where there is none to take back, or the stage is
/// still being made again. A course a mod's program builds has no Apply of a road line (it is
/// refused there), so none is taken back over it.
pub(in crate::editor) fn undo_apply(editor: &mut Editor) -> bool {
    if editor.remaking() || editor.program.is_some() {
        return false;
    }
    let Some((before, dropped)) = editor.apply_history.undo(kept_of(editor)) else {
        return false;
    };
    let message = format!(
        "undone: the road line's Apply; the stage is as it was (Ctrl+Y does it again){}",
        dropped.note(editor.apply_history.budget())
    );
    go_to(editor, before, &message);
    true
}

/// Redo of the road line's Apply taken back: the stage as the Apply left it, with the edits made on
/// it after (and their steps).
pub(in crate::editor) fn redo_apply(editor: &mut Editor) -> bool {
    if editor.remaking() || editor.program.is_some() {
        return false;
    }
    let Some((after, dropped)) = editor.apply_history.redo(kept_of(editor)) else {
        return false;
    };
    let message = format!(
        "done again: the road line's Apply (Ctrl+Z takes it back){}",
        dropped.note(editor.apply_history.budget())
    );
    go_to(editor, after, &message);
    true
}

/// Laying the stage again from its road lines alone, for road line `id` (the main road's panel):
/// started at once when no hand work would be left out, else the question lists what would be
/// (`bare_question`).
pub(in crate::editor) fn ask_bare(editor: &mut Editor, id: u32) {
    let laid = match editor
        .laid_reference
        .as_deref()
        .map(CourseImage::parse_file)
    {
        Some(Ok((image, _))) => Some(image),
        _ => None,
    };
    let lost = road_apply::hand_work_of(&editor.image, &editor.session, laid.as_ref()).map(
        |(carried, sculpted)| {
            let mut list = carried.kept;
            if sculpted > 0 {
                list.insert(0, format!("{sculpted} point(s) of the sculpted ground"));
            }
            list
        },
    );
    match lost {
        Some(list) if list.is_empty() => lay_bare(editor, id),
        lost => editor.lines.bare = Bare::Asked { line: id, lost },
    }
}

/// The stage laid again from road line `id`'s lines alone: an Apply that carries nothing.
pub(in crate::editor) fn lay_bare(editor: &mut Editor, id: u32) {
    editor.lines.bare = Bare::Laying(id);
    apply(editor, id);
}

/// The question asked before the stage is laid again from its lines alone, with the hand work it
/// leaves out: Lay again, or Cancel (Escape).
pub(in crate::editor) fn bare_question(ui: &Ui, editor: &mut Editor) {
    const TITLE: &str = "Lay the stage again from the lines";
    let Bare::Asked { line, lost } = editor.lines.bare.clone() else {
        return;
    };
    if !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let mut answer = None;
    ui.modal_popup(TITLE, || {
        ui.text("The stage is laid again from its road lines alone, as a first Apply lays it;");
        ui.text("its other lines are built again on it. Ctrl+Z takes it back.");
        match &lost {
            None => {
                ui.text("The stage has no record of what its lines laid last, so what was done");
                ui.text("by hand cannot be told from it: anything done by hand is left out.");
            }
            Some(list) => {
                ui.text("This hand work is left out:");
                for item in list {
                    ui.text(format!("  - {item}"));
                }
            }
        }
        if ui.button("Lay again") {
            answer = Some(true);
        }
        ui.same_line();
        if ui.button("Cancel") || ui.is_key_pressed(crate::platform::ffi::imgui::ui::Key::Escape) {
            answer = Some(false);
        }
        if answer.is_some() {
            ui.close_current_popup();
        }
    });
    if answer.is_none() && !ui.is_popup_open(TITLE) {
        // Closed by the popup's own Escape.
        answer = Some(false);
    }
    let Some(yes) = answer else { return };
    editor.lines.bare = Bare::Off;
    editor.escape_eaten = !yes;
    if yes {
        lay_bare(editor, line);
    }
}
