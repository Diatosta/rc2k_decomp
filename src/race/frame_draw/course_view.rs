//! The course view: the depth-sorted entry lists and the grid of course faces seen from the view.

use super::*;
use crate::errors::{BadInput, Refused};
use crate::math::x87_float as bh;
use crate::race::owner_course::CourseReads;
use crate::race::trap::Trap;
use crate::race::view_scratch::{DrawCtx, SortLists};
use std::cell::Cell;

/// The shift added to a face's depth before it is tested against the view's depth.
const DEPTH_SHIFT: f32 = 3_000_000.0;

/// The most entries in a sort list (`race::view_scratch`).
pub(super) const SORT_MAX: u32 = crate::race::view_scratch::ENTRIES as u32;

/// Adds entry `sort_entry_count` of the view's sort entries for `face`: the entry's face, and its
/// key 0, or with the face number (without its top bit) below 0x1000000 the object `kind` << 16 |
/// the face's low 16 bits; the count + 1. Refused (before anything): an entry past the room.
fn add_sort_entry(lists: &SortLists, kind: u32, face: u32) -> Result<(), Refused> {
    let n: u32 = lists.sort_entry_count.get();
    if n >= SORT_MAX {
        return Err(BadInput("a sort entry past the view's room").into());
    }
    let entry = rc2k_core::race::frame::sort_entry(kind, face);
    let at = lists.sort_entry(n)?;
    at[0].set(entry.first.unwrap_or(0));
    at[1].set(face);
    lists.sort_entry_count.set(n.wrapping_add(1));
    Ok(())
}

/// Whether the view is an editor's free camera, not a car's: the course is drawn as far as the
/// car's checkpoint allows in either direction (not only the way the car faces), and no face is
/// hidden for what the car stands on (a car on a face of a tunnel hides what such a face hides).
pub static FREE_VIEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Colours for the current checkpoint's (`CAR.checkpoint`) face (`checkpoint_faces`, records of
/// 0x40 at `course_faces`): its colour byte's low and high nibbles (0 read as 0x10) and
/// `CHECKPOINTS.angles[2][checkpoint]` - `CAR.car_heading`; returns the far cells' limit: the low
/// (twice the distance below 0x40000000 as signed), the high (from), else the larger. The tables
/// are read unchecked.
pub fn checkpoint_colours(
    checkpoints: crate::race::checkpoints_store::CheckpointsRef,
    course: CourseReads<'_>,
    car: &crate::physics::car_store::ViewCar,
) -> Result<u32, BadInput> {
    {
        let n: u32 = car.checkpoint;
        let face = crate::race::checkpoints_store::face_run_on(checkpoints, n as usize);
        let byte: u8 = face_field(course, face, 0x10)?;
        let along = crate::race::checkpoints_store::angle_run_on(checkpoints, n as usize);
        let c = rc2k_core::race::frame::checkpoint_colours(byte, along, car.car_heading);
        // A camera that is not a car's (the editors') sees as far as the checkpoint allows in
        // either direction.
        if FREE_VIEW.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(c.near.max(c.far));
        }
        Ok(c.level)
    }
}

/// How much wider than 4:3 the screen's view is (1.0 up to 4:3): the tests that cut the course to
/// the sides of the view widen by it.
pub fn side_widening(
    reads: crate::scene::workers::DrawReads<'_>,
    view: &crate::race::view_scratch::ViewScratch,
) -> f32 {
    // With more than two players the view is a part of the screen, with a shape of its own.
    let (width, height) = if reads.view.players() > 2 {
        let size = view.polygon.window.borrow().view_size;
        (size[0], size[1])
    } else {
        (reads.screen.width, reads.screen.height)
    };
    rc2k_core::scene::view_window::side_widening(width, height)
}

/// A scene point's record: the record at `point_records` + (point & 0xFFF) x 0x20, made anew
/// (`scene::make_scene_record`) when its first field is not the point.
pub fn point_record(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
    point: u32,
) -> Result<u32, Refused> {
    let record = crate::scene::point_records::of_scene_point(point);
    if crate::scene::point_records::field(ctx.part, record, 0)? != point {
        crate::scene::project_point::make_scene_record(
            ctx.part, point, record, &ctx.reads, ctx.view,
        )?;
    }
    Ok(record)
}

/// What `point_record` needs to make a record: the records and the points.
pub fn points_there(ctx: &crate::race::view_scratch::DrawCtx<'_>) -> Result<(), Refused> {
    if !crate::scene::point_records::held(ctx.reads.course_lists)
        || !crate::race::scene_points::held(&ctx.reads.stage.course)
    {
        return Err(BadInput("no point records or no points").into());
    }
    Ok(())
}

/// Whether the face record is hidden from the shown view: when the view's
/// `race().frame.view_and_records.view_vars.view_hides` entry is 0, `scene_set_up` is set and the
/// face's switches word has a bit of `race().frame.frame_work.face_hide_mask`; else by its first
/// point's record: `object_position` = |x| and `face_depth` = depth + `depth_shift` as whole
/// numbers, hidden when the depth is below |x| (the sign of the difference); on a view wider than
/// 4:3 a face of corners is hidden only when each of its corners is. Refused (before anything):
/// no point records or points.
fn face_hidden(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
    face: &rc2k_core::race::faces::Face,
) -> Result<bool, Refused> {
    // The depths' roundings are the x87's.
    use rc2k_core::race::faces::{hidden_by_depth, hidden_by_switches};
    let view: u32 = ctx.view.car.borrow().camera_view;
    let shows: u32 = *crate::race::view_vars_store::VIEW_HIDES
        .get(view as usize)
        .ok_or(BadInput("the view hides: a camera view past the table"))?;
    let (_, hidden) = hidden_by_switches(shows, ctx.reads.switches.scene_set_up(), || {
        face.switches() as u32 & ctx.view.face.borrow().face_hide_mask
    });
    if hidden {
        return Ok(true);
    }
    points_there(ctx)?;
    let widening = side_widening(ctx.reads, ctx.view);
    let cuts = crate::race::view_cuts::off();
    let (x, depth) = corner_place(ctx, face.point(0))?;
    ctx.view.object.borrow_mut().position[0] = x as u32;
    ctx.view.object.borrow_mut().face_depth = depth as u32;
    if cuts.hidden || !hidden_by_depth(depth as u32, x as u32, widening) {
        return Ok(false);
    }
    // On a wide view a face of corners (kinds below 0x10) can reach into the cone from a first
    // corner outside it: it is hidden only when every corner is.
    if rc2k_core::race::view::tests_every_corner(widening) && face.kind() < CORNERLESS_KIND {
        for n in 1..4 {
            let point = face.point(n);
            if n == 3 && point == u32::MAX {
                break;
            }
            let (x, depth) = corner_place(ctx, point)?;
            if !hidden_by_depth(depth as u32, x as u32, widening) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// The kind from which a face is a single object, placed by its first point only.
const CORNERLESS_KIND: u8 = 0x10;

/// Scene point `point`'s |x| and its depth plus `DEPTH_SHIFT`, as whole numbers.
fn corner_place(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
    point: u32,
) -> Result<(i32, i32), Refused> {
    let record = point_record(ctx, point)?;
    let x = bh::to_int(bh::ld(crate::scene::point_records::field(ctx.part, record, 0x10)?).abs());
    let depth = crate::math::x87::add_to_int(
        crate::scene::point_records::field(ctx.part, record, 0x18)?,
        DEPTH_SHIFT,
    );
    Ok((x, depth))
}

/// Works out the depth key of `face` (records of 0x40 at `course_faces`) into
/// `face_depth_key`: for a kind of 0x10 or more, its first point's depth (rounded;
/// and `face_side` its x); else, with bit 1 of its object's texture info, the largest of
/// its four points' depths (each rounded), otherwise their float sum rounded and
/// shifted right 2. Then + 0x2000000, shifted right 10 (logical). Refused (before anything): no
/// point records or points.
pub fn face_depth(ctx: &crate::race::view_scratch::DrawCtx<'_>, face: u32) -> Result<(), Refused> {
    use crate::math::x87::{add, to_int};
    points_there(ctx)?;
    let depth = |k: u32| -> Result<u32, Refused> {
        let record = point_record(ctx, face_field(ctx.reads.course(), face, 4 + 4 * k)?)?;
        Ok(crate::scene::point_records::field(ctx.part, record, 0x18)?)
    };
    // The roundings and the sum are the x87's.
    use rc2k_core::race::faces::{DepthBy, average_key, deeper, depth_by};
    let kind: u8 = face_field(ctx.reads.course(), face, 0)?;
    let trap = Trap::new();
    let by = depth_by(kind, || {
        let texture = trap.keep_read(crate::race::course_places::drawn_face_texture(
            ctx.reads.course(),
            face,
        ));
        // A byte of the texture's 0x40-byte info (a texture the stage has: `level_init` makes
        // the records of all it can name).
        ctx.reads
            .polygon_tables
            .read(|tables| {
                tables
                    .texture_info(texture as usize)
                    .map(|info| info.words[11])
            })
            .unwrap_or_else(|| {
                trap.keep(BadInput("a texture past the stage's texture records"));
                0
            })
            .to_le_bytes()[2]
    });
    trap.finish()?;
    let key = match by {
        DepthBy::First => {
            let record = point_record(ctx, face_field(ctx.reads.course(), face, 4)?)?;
            to_int(crate::scene::point_records::field(ctx.part, record, 0x18)?) as u32
        }
        DepthBy::Deepest => {
            let mut key = to_int(depth(0)?) as u32;
            for k in 1..4 {
                let d = to_int(depth(k)?) as u32;
                key = deeper(key, d);
            }
            key
        }
        DepthBy::Average => {
            let mut sum = depth(0)?;
            for k in 1..3 {
                sum = add(depth(k)?, sum).to_bits();
            }
            average_key(crate::math::x87::add_to_int(depth(3)?, sum))
        }
    };
    let key = rc2k_core::race::faces::depth_key(key);
    ctx.view.face.borrow_mut().depth_key = key;
    Ok(())
}

/// Adds `face`'s depth entry (`face_depth`) as entry `depth_entry_count` of the view's depth
/// entries: the key and the face; the count + 1. Refused (before anything): an entry past the
/// 0x1000, or what `face_depth` refuses.
fn add_depth_entry(ctx: &DrawCtx, face: u32) -> Result<(), Refused> {
    let DrawCtx { view, .. } = *ctx;
    let lists = &view.lists;
    let n: u32 = lists.depth_entry_count.get();
    rc2k_core::race::faces::depth_entry_room(n)?;
    face_depth(ctx, face)?;
    let key: u32 = ctx.view.face.borrow().depth_key;
    let at = lists.depth_entry(n)?;
    at[0].set(key);
    at[1].set(face);
    lists.depth_entry_count.set(n.wrapping_add(1));
    Ok(())
}
// `course_grid[0x400]`: 32 x 32 course records.

/// Makes the course records around the view into a 32 x 32 grid. The half size `grid_half` =
/// `hold_to_limit(grid_reach)`, the span `grid_span` twice that; the corner is the view's place
/// (`race().frame.view_and_records.view_vars.view_x` / `view_z` >> 21, arithmetic) less the half.
/// With an unchanged corner nothing more happens. Else the corner is kept, the grid cleared to
/// 0x0FFFFFFF, and each record (0x20 bytes at `course_records`, its first dword two 11-bit cell
/// numbers, -1 none; each into `COURSE.record_place` / `COURSE.record_place[1]`) whose cell less
/// the corner (& 0x7FF) is within the span on both axes goes in at row z, column x. Refused (before
/// anything is written): no records when the grid is to be made. `vars`: the view's variables (its
/// place, `ViewScratch::vars`).
pub fn course_grid(
    course: CourseReads<'_>,
    work: &crate::race::work_store::RaceWork,
    view: &crate::race::view_grid::GridSlot,
    vars: &crate::race::view_vars_store::ViewVarsCopy,
) -> Result<(), Refused> {
    use rc2k_core::race::frame::{GRID_EMPTY, GRID_SIDE, grid_cell, grid_corner, record_cell};
    let half = hold_to_limit(work, course.stage_prefs.read(|p| p.grid_reach));
    let span = half.wrapping_add(half);
    let (gx, gz) = grid_corner(vars.view_x, vars.view_z, half);
    let mut grid = view.borrow_mut();
    let unchanged = gx == grid.x && gz == grid.z;
    let count: u32 = course.course.get().course_record_count;
    if !unchanged && count == 0 {
        return Err(BadInput("no course records (the loop would not end)?").into());
    }
    grid.half = half;
    grid.span = span;
    if unchanged {
        return Ok(());
    }
    grid.x = gx;
    grid.z = gz;
    for k in 0..GRID_SIDE * GRID_SIDE {
        grid.cells[k as usize] = GRID_EMPTY;
    }
    for n in 0..count {
        let Some((cx, cz)) = record_cell(record_field(course, n, 0)?) else {
            continue;
        };
        if let Some(cell) = grid_cell(cx, cz, (gx, gz), span) {
            *grid.cell_mut(cell)? = n;
        }
    }
    Ok(())
}

/// Byte `which` of face table entry `n`, an object or texture number: the tables hold the first
/// 0x100; a texture of the extended course format has its bytes worked out from its record.
pub(super) fn byte_at(ctx: &DrawCtx, which: usize, n: u32) -> Result<u32, BadInput> {
    if n >= 0x100 {
        // A texture of the extended course format: its four bytes are worked out from its record.
        return Ok(u32::from(super::panel::texture_bytes(ctx.reads, n)?[which]));
    }
    Ok(ctx.view.course.borrow().face_tables[which][n as usize] as u32)
}

/// A course record's faces (its first and last face; -1 none), or None.
pub(super) fn record_faces(
    course: CourseReads<'_>,
    record: u32,
) -> Result<Option<(u32, u32)>, BadInput> {
    let (first, last) = (
        record_field(course, record, 8)?,
        record_field(course, record, 0xC)?,
    );
    Ok((first != u32::MAX && first <= last).then_some((first, last)))
}

/// Gathers each face of course record `record` (its first to last face),
/// `COURSE.current_course_face` the face: a kind of 0xFF, or below 0x10, not `face_hidden`, goes to
/// `add_depth_entry` when its object's flag says so (`face_table_b` / `face_table_a`), else to
/// `add_sort_entry` with the object's kind byte (`face_table_d` / `face_table_c`). For kinds below
/// 0x10 the object is the face's object, or the second object when that is 0. Refused: a last face
/// of -1 (the loop would not end); the full tables and missing points are refused where they are
/// met.
pub fn gather_record_faces(ctx: &DrawCtx, record: u32) -> Result<(), Refused> {
    let DrawCtx { view, .. } = *ctx;
    let Some((first, last)) = record_faces(ctx.reads.course(), record)? else {
        return Ok(());
    };
    if last == u32::MAX {
        return Err(BadInput("a course record's last face is -1").into());
    }
    let mut face = first;
    loop {
        ctx.view.face.borrow_mut().course_face = face;
        // The face read once for its kind, objects, switches and first point.
        let read = crate::race::course_places::face_number(ctx.reads.course(), face)?;
        let kind = read.kind();
        use rc2k_core::race::faces::{Gathered, face_object, gathered};
        let how = gathered(kind);
        if how != Gathered::No && !face_hidden(ctx, &read)? {
            let object = face_object(how, read.texture(), || read.second_texture());
            let (depth, kind) = if how == Gathered::Lit { (1, 3) } else { (0, 2) };
            if byte_at(ctx, depth, object)? != 0 {
                add_depth_entry(ctx, face)?;
            } else {
                add_sort_entry(&view.lists, byte_at(ctx, kind, object)?, face)?;
            }
        }
        face = face.wrapping_add(1);
        if face > record_field(ctx.reads.course(), record, 0xC)? {
            break;
        }
    }
    Ok(())
}

/// Runs `gather_record_faces` on each record in `course_grid` (numbers below), then on the last
/// record unless the grid held it. Refused as `gather_record_faces`.
pub fn gather_visible_faces(ctx: &DrawCtx) -> Result<(), Refused> {
    let todo = visible_records(ctx.reads.course(), &ctx.view.grid)?;
    for &record in &todo {
        gather_record_faces(ctx, record)?;
    }
    Ok(())
}

/// Runs `physics::probe_ground`, then, unless the face under the car (`car.probe_point_face[4]`) is
/// -1, sets `race().frame.frame_work.face_hide_mask` = its switches word's bits 1 and 3 flipped
/// when any is set (0xA), or'd with bits 4 and 5 likewise (0x30).
pub fn face_hide_mask(
    reads: crate::scene::workers::DrawReads<'_>,
    view: &crate::race::view_scratch::ViewScratch,
    part: &crate::scene::scratch_store::PartScratch,
) -> Result<(), Refused> {
    crate::physics::probe_ground::probe_ground_in_view(
        &crate::physics::probe_ground::ProbeInputs {
            numbers: reads.numbers,
            handling: reads
                .physics_tables
                .read(|tables| [tables.handling[2], tables.handling[3]]),
            course: reads.course(),
            engine_tables: reads.engine_tables,
        },
        &mut view.car.borrow_mut(),
        &part.points,
    )?;
    if FREE_VIEW.load(std::sync::atomic::Ordering::Relaxed) {
        view.face.borrow_mut().face_hide_mask = 0;
        return Ok(());
    }
    let ground: u32 = view.car.borrow().probe_point_face[4];
    if ground == u32::MAX {
        return Ok(());
    }
    let word: u16 = face_field(reads.course(), ground, 2)?;
    view.face.borrow_mut().face_hide_mask = rc2k_core::race::faces::hide_mask(word);
    Ok(())
}

/// Marks the far cells: every `course_grid` cell's top bits cleared (& 0x0FFFFFFF); then each cell
/// (column x, row z, each less the half `grid_half`) turned by `view_turn_matrix` (the
/// length of the middle taken): not marked when the length is below 2.0; marked (bit 31) when the
/// turned z is below 0, or when |x / 2| - 2 is not below z (only on a view up to 16:9: wider, a
/// cell is left to the faces' own sight test), or when the length is not below `limit` (as a
/// float). The limit and
/// the turned values are locals: nothing reads them back from `far_cell_limit`, `turned_x` /
/// `turned_z` or `work_float_b`.
pub fn mark_far_cells(
    numbers: &crate::race::numbers_store::Numbers,
    scratch: &crate::race::view_scratch::ViewScratch,
    limit: u32,
    widening: f32,
) -> Result<(), BadInput> {
    let view = &scratch.grid;
    crate::math::x87_float::at_rounding!(|r| mark_far_cells_with(
        r, numbers, scratch, view, limit, widening
    ));
    Ok(())
}

/// `mark_far_cells` at the rounding `r`.
fn mark_far_cells_with<R: crate::math::x87_float::Rounds>(
    r: R,
    numbers: &crate::race::numbers_store::Numbers,
    scratch: &crate::race::view_scratch::ViewScratch,
    view: &crate::race::view_grid::GridSlot,
    limit: u32,
    widening: f32,
) {
    use crate::math::x87::{
        below_or_unordered, float_hypot_with, from_int_with, scaled_abs_less_below_with,
    };
    let cuts = crate::race::view_cuts::off();
    let mut grid = view.borrow_mut();
    for cell in &mut grid.cells {
        *cell &= 0x0FFF_FFFF;
    }
    let half: u32 = grid.half;
    // Nothing in the loop writes the matrix: its floats read once.
    let matrix = scratch.matrices.borrow().view_turn_matrix;
    let two = numbers.two.get();
    let zero = numbers.zero.get();
    // The cone to the sides is as much wider as the view is wider than 4:3.
    let point_five = match numbers.half.get() {
        half if widening > 1.0 => half / widening,
        half => half,
    };
    let mut out = [0u32; 8];
    let cone_cut = rc2k_core::race::view::cuts_cells_to_cone(
        widening,
        FREE_VIEW.load(std::sync::atomic::Ordering::Relaxed),
    );
    for cell in 0..0x400u32 {
        let x = (cell & 0x1F).wrapping_sub(half);
        let z = (cell >> 5).wrapping_sub(half);
        let point = [x, 0, z];
        crate::scene::project_point::rotate_with(r, &point, &matrix, &mut out);
        let (x, z) = (out[4], out[6]);
        let length = float_hypot_with(r, x, z);
        let limit = from_int_with(r, limit as i32);
        if below_or_unordered(length, two) {
            continue;
        }
        let mark = ((cone_cut && !cuts.cells)
            && (below_or_unordered(z, zero)
                || !scaled_abs_less_below_with(r, x, point_five, two, z)))
            || (!cuts.distance && !below_or_unordered(length, limit));
        if mark {
            grid.cells[cell as usize] |= 0x8000_0000;
        }
    }
}

/// Runs `face_hide_mask` and `course_grid`; with `scene_set_up` set, then
/// `mark_far_cells` with the limit `checkpoint_colours` gives with two checkpoints or more
/// (`checkpoint_count`), else 0x10. Refused (before anything): what `course_grid` would refuse.
pub fn prepare_course_view(
    reads: crate::scene::workers::DrawReads<'_>,
    view: &crate::race::view_scratch::ViewScratch,
    part: &crate::scene::scratch_store::PartScratch,
) -> Result<(), Refused> {
    check_course_grid(reads.course())?;
    face_hide_mask(reads, view, part)?;
    course_grid(
        reads.course(),
        &reads.work.borrow(),
        &view.grid,
        &view.vars.borrow(),
    )?;
    if !reads.switches.scene_set_up() {
        return Ok(());
    }
    let limit = if reads.vars.checkpoint_count() >= 2 {
        checkpoint_colours(reads.checkpoints, reads.course(), &view.car.borrow())?
    } else {
        0x10
    };
    mark_far_cells(reads.numbers, view, limit, side_widening(reads, view))?;
    Ok(())
}

/// `course_grid`'s refusal, before anything.
pub(super) fn check_course_grid(course: CourseReads<'_>) -> Result<(), Refused> {
    if course.course.get().course_record_count == 0 {
        return Err(BadInput("no course records").into());
    }
    Ok(())
}

/// The records `gather_visible_faces` gathers.
pub fn visible_records(
    course: CourseReads<'_>,
    view: &crate::race::view_grid::GridSlot,
) -> Result<Vec<u32>, BadInput> {
    let grid = view.borrow();
    Ok(rc2k_core::race::view::visible_records(
        grid.cells.iter().copied(),
        course.course.get().course_record_count,
    ))
}

/// Sorts the sort list or the depth list: with two entries or more, the list's quicksort (and its
/// twin: 8-byte entries by their first dword, the largest first) from its first entry to its last.
/// Refused (before anything): a sort that would go past the list. `entries` is the list's cells.
pub fn sort_entries(count: &Cell<u32>, entries: &[Cell<u32>]) -> Result<(), Refused> {
    use rc2k_core::race::quick_sort::Order;
    let n: u32 = count.get();
    crate::race::sorting::sort_cells::<2>(entries, n, 0, Order::Down)
}
