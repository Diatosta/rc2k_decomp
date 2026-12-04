//! `make_masks`' rasteriser: a quad split into two triangles, each triangle's corners sorted by
//! height and its two halves turned into rows of spans (x and length, whole numbers) at the masks'
//! cursor in the work block, with a run record (spans, first row, count) for `draw_mask`. The
//! triangle sets the x87 to round toward zero for all of it.

use crate::effects::mask_store::Masks;
use crate::errors::{BadInput, Refused};
use crate::math::x87;
use crate::math::x87_float as bh;

/// The edge pair `span_edges` works from (`MASKS.edge`): y0, y1, the left and right x at y0, at y1.
/// The control words (`MASKS.control_word`, `MASKS.status_word`): the one the triangle came
/// with, then its own (later the compares' status words).
const WORK_LEN: u32 = 0x80000;
const MOST_ROWS: u32 = 0x1000;

/// The dword at byte `at` of the runs' table (`MASKS.run_table`; the runs, and the shapes'
/// `rows`, are offsets in it).
pub(super) fn run_get(masks: &Masks, at: u32) -> Result<u32, BadInput> {
    let vars = masks.vars.borrow();
    let bytes = vars
        .run_table
        .get(at as usize..)
        .and_then(|rest| rest.first_chunk::<4>())
        .ok_or(BadInput("the mask runs"))?;
    Ok(u32::from_le_bytes(*bytes))
}

/// `v` put at byte `at` of the runs' table.
fn run_put(masks: &Masks, at: u32, v: u32) -> Result<(), BadInput> {
    let mut vars = masks.vars.borrow_mut();
    let bytes = vars
        .run_table
        .get_mut(at as usize..)
        .and_then(|rest| rest.first_chunk_mut::<4>())
        .ok_or(BadInput("the mask runs"))?;
    *bytes = v.to_le_bytes();
    Ok(())
}

/// The rows the edge pair's loop runs (its check: the row rounded below y1 rounded, the
/// row counting up by `MaskConstants.ones[2]`), or `None` past `MOST_ROWS`.
fn edge_rows(edge: &[u32; 6], effects: &crate::effects::owner::Effects) -> Option<u32> {
    let one = effects.setup.mask_constants.borrow().ones[2];
    let mut row = x87::round_float(edge[0]);
    let end = x87::to_int(edge[1]);
    let mut rows = 0;
    loop {
        let r = x87::to_int(row);
        row = x87::add(row, one);
        if r >= end {
            return Some(rows);
        }
        rows += 1;
        if rows > MOST_ROWS {
            return None;
        }
    }
}

/// Refuses rows that would run past the work block (or away), from `cursor` (a byte
/// offset in `effects::masks::MASK_WORK`).
fn room(cursor: u32, rows: Option<u32>) -> Result<(), Refused> {
    match rows {
        Some(n) if cursor as u64 + 8 * n as u64 <= WORK_LEN as u64 => Ok(()),
        Some(_) => Err(BadInput("mask spans past the work block").into()),
        None => Err(BadInput("mask spans that run away (more than 0x1000 rows)").into()),
    }
}

/// `effects::span_edges`: from the edge pair (`MaskVars.edge[0]` ..), a row of spans
/// at `to` (a byte offset in the work; 8 bytes: x, length) for each whole row from y0
/// rounded up to y1: both x's at the row's middle by the slopes, the two put in order
/// (swapped also when equal), the left rounded and the length the right less it. The x87's
/// rounding as it is set (the triangle sets toward zero); a half of no height has slopes 0
/// (nothing reads them). Gives where the next row would go. Refuses rows past the work
/// block or more than 0x1000, before writing.
pub(super) fn span_edges(
    masks: &Masks,
    to: u32,
    effects: &crate::effects::owner::Effects,
) -> Result<u32, Refused> {
    let setup = &effects.setup;
    let mut to = to;
    {
        let e: [u32; 6] = masks.vars.borrow().edge;
        room(to, edge_rows(&e, effects))?;
        let [y0, y1, xa0, xb0, xa1, xb1] = e;
        let ones: [u32; 3] = setup.mask_constants.borrow().ones.map(f32::to_bits);
        let height = x87::sub(y1, y0);
        masks.vars.borrow_mut().height = height;
        // A half of no height (two corners at the same y) has no rows: the loop below ends
        // at once. Here such a half's slopes are 0, so its x's are those at y0 (the earlier
        // code divided by a height of 0 and kept infinities or NaNs, which nothing reads).
        let slopes = if height == 0.0 {
            [0.0, 0.0]
        } else {
            [
                x87::sub_div(xa1, xa0, height),
                x87::sub_div(xb1, xb0, height),
            ]
        };
        masks.vars.borrow_mut().slopes = slopes;
        let (n, mut xa) = x87::frac_step(y0, ones[0], slopes[0], xa0);
        masks.vars.borrow_mut().row_int = n as u32;
        let (n, mut xb) = x87::frac_step(y0, ones[1], slopes[1], xb0);
        masks.vars.borrow_mut().row_int = n as u32;
        let mut row = x87::round_float(y0);
        loop {
            let r = x87::to_int(row);
            let end = x87::to_int(y1);
            setup.work.borrow_mut().scratch = end as u32;
            row = x87::add(row, ones[2]);
            if r >= end {
                break;
            }
            let mut a = x87::loaded(xa);
            xa = x87::add(xa, slopes[0]);
            let mut b = x87::loaded(xb);
            xb = x87::add(xb, slopes[1]);
            let status = x87::compare_status(a, b);
            masks.vars.borrow_mut().status_word = status;
            if status == 0 {
                (a, b) = (b, a);
            }
            let left = x87::to_int(a);
            crate::effects::masks::work_put(masks, to, left as u32)?;
            crate::effects::masks::work_put(
                masks,
                to + 4,
                bh::to_int(bh::ld(b) - bh::int(left)) as u32,
            )?;
            to += 8;
        }
        masks.vars.borrow_mut().row = row;
        masks.vars.borrow_mut().xs = [xa, xb];
    }
    Ok(to)
}

/// The corners sorted by y: pass after pass, a pair swapped when the second's y compares
/// below the first's. Also the last compare's status (C0 .. C2), which is left in
/// `MaskVars.status_word`.
fn sorted(mut t: [u32; 6]) -> ([u32; 6], u16) {
    loop {
        let mut swapped = false;
        let mut status = 0;
        for c in 0..2 {
            status = x87::compare_status(t[2 * c + 3], t[2 * c + 1]);
            if status == crate::math::x87::C0 {
                swapped = true;
                t.swap(2 * c, 2 * c + 2);
                t.swap(2 * c + 1, 2 * c + 3);
            }
        }
        if !swapped {
            return (t, status);
        }
    }
}

/// A triangle's two halves' edge pairs after sorting, and the split x (the x87 set as the
/// triangle sets it).
fn halves(t: &[u32; 6]) -> ([[u32; 6]; 2], f32) {
    let [x0, y0, x1, y1, x2, y2] = *t;
    let split = x87::split_x(y0, y1, y2, x0, x2);
    (
        [
            [y0, y1, x0, x0, x1, split.to_bits()],
            [y1, y2, x1, split.to_bits(), x2, x2],
        ],
        split,
    )
}

/// The rows a triangle's spans take (its corners as given, sorted here), or `None` when
/// one half would run away; with the x87 rounding toward zero, as `span_triangle` has it.
pub(super) fn triangle_rows(
    corners: [u32; 6],
    effects: &crate::effects::owner::Effects,
) -> Option<u32> {
    let came = x87::control_word();
    x87::set_control_word((came & 0xF3FF) | 0xC00);
    let (h, _) = halves(&sorted(corners).0);
    let rows = match (edge_rows(&h[0], effects), edge_rows(&h[1], effects)) {
        (Some(a), Some(b)) => Some(a + b),
        _ => None,
    };
    x87::set_control_word(came);
    rows
}

/// Refuses `triangles` runs or `rows` spans (`None`: away) past their room.
pub(super) fn spans_fit(masks: &Masks, triangles: u32, rows: Option<u32>) -> Result<(), Refused> {
    let (runs, cursor) = {
        let vars = masks.vars.borrow();
        (vars.runs, vars.cursor)
    };
    if runs as u64 + 16 * triangles as u64 > 0x2000 {
        return Err(BadInput("mask runs past their table").into());
    }
    room(cursor, rows)
}

/// `effects::span_triangle`: the triangle `at` (three x, y floats) copied to the work and
/// sorted by y; a run (16 bytes on) at the cursor; its top
/// half and its bottom (split at the middle corner's height, x by `x87::split_x`) spanned
/// (`span_edges`); the run's first row (the top y rounded) and count noted, the cursor on,
/// `MaskVars.spans_total` counting the spans. All with the x87 rounding toward zero; its control
/// word put back after. Refuses runs past their table, and spans past the work block or
/// away, before writing.
pub(super) fn span_triangle(
    masks: &Masks,
    at: [f32; 6],
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    {
        let came = x87::control_word();
        let own = (came & 0xF3FF) | 0xC00;
        x87::set_control_word(own);
        let (t, status) = sorted(at.map(f32::to_bits));
        let y0 = t[1];
        let (halves, split) = halves(&t);
        let (runs, cursor) = {
            let vars = masks.vars.borrow();
            (vars.runs, vars.cursor)
        };
        let rows = match (
            edge_rows(&halves[0], effects),
            edge_rows(&halves[1], effects),
        ) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        };
        let fits = spans_fit(masks, 1, rows);
        if let Err(e) = fits {
            x87::set_control_word(came);
            return Err(e);
        }
        // The sort's compares write their status over the own word (`fstsw`).
        {
            let mut vars = masks.vars.borrow_mut();
            vars.control_word = came;
            vars.status_word = status;
            vars.triangle = t.map(f32::from_bits);
            vars.runs = runs + 16;
        }
        run_put(masks, runs, cursor)?;
        let mut to = cursor;
        masks.vars.borrow_mut().split = split;
        for half in halves {
            masks.vars.borrow_mut().edge = half;
            to = span_edges(masks, to, effects)?;
        }
        masks.vars.borrow_mut().cursor = to;
        let count = (to - cursor) >> 3;
        // Through `MarksWork.scratch`.
        let first = x87::to_int(y0) as u32;
        effects.setup.work.borrow_mut().scratch = first;
        run_put(masks, runs + 4, first)?;
        run_put(masks, runs + 8, count)?;
        {
            let mut vars = masks.vars.borrow_mut();
            vars.spans_total = vars.spans_total.wrapping_add(count);
        }
        x87::set_control_word(came);
    }
    Ok(())
}

/// `effects::span_quad`: the quad `at` (four x, y floats) as two triangles, its
/// corners 0, 1, 2 and then 2, 3, 0 each `span_triangle`d. Refuses as
/// `span_triangle` (the second only after the first is made).
pub(super) fn span_quad(
    masks: &Masks,
    at: [f32; 8],
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    {
        let q: [u32; 8] = at.map(f32::to_bits);
        for corners in [[0usize, 1, 2], [2, 3, 0]] {
            let mut t = [0u32; 6];
            for (k, &c) in corners.iter().enumerate() {
                t[2 * k] = q[2 * c];
                t[2 * k + 1] = q[2 * c + 1];
            }
            let triangle = t.map(f32::from_bits);
            masks.vars.borrow_mut().quad_triangle = triangle;
            span_triangle(masks, triangle, effects)?;
        }
    }
    Ok(())
}
