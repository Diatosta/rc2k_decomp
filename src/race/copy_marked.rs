//! Copies the marked blocks (from `mark_in` up to `mark_out`) onto the clipboard: their count into
//! `clip_blocks`, their places into `clip_places` and their cameras (`block_cameras`) into
//! `clip_cameras`. Nothing happens when the marks are not in order (signed comparison). Refused,
//! before anything is written: a first mark below 0 or a second past 0x708.

use crate::errors::Refused;
use crate::race::owner::Race;
use crate::race::viewer::move_cells;

/// The count copied, none when the marks are not in order.
pub fn copy_marked(race: &Race) -> Result<Option<u32>, Refused> {
    let shared = &race.shared;
    let mut v = race.viewer_buffers_mut();
    let v = &mut *v;
    let first = v.mark_in;
    let Some((_, blocks)) = rc2k_core::race::viewer::clip(first, v.mark_out)? else {
        return Ok(None);
    };
    v.clip_blocks = blocks;
    let dwords = 2 * blocks as usize;
    let first = 2 * first as usize;
    move_cells(
        &mut v.clip_places,
        0,
        &shared.replay_file().index.block_places,
        first,
        dwords,
    )?;
    move_cells(&mut v.clip_cameras, 0, &v.block_cameras, first, dwords)?;
    Ok(Some(blocks))
}
