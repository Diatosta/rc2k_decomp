//! `race::undo_edit`: the viewer's undo. With something kept (`undo_blocks` not 0) the block
//! count, the places and the cameras are restored from the undo tables (`race::keep_undo`'s), the
//! undo is emptied and the marks are reset (`race::reset_marks`).
//!
//! Refuses what `reset_marks` refuses (everything is put back).

use crate::errors::Refused;
use crate::race::owner::Race;
use crate::system::owner::System;

/// Undoes the last edit; see the module header.
pub fn undo_edit(race: &Race, system: &System) -> Result<(), Refused> {
    let shared = &race.shared;
    use rc2k_core::race::viewer_flow::undo_count;
    let Some(count) = undo_count(race.viewer_buffers().undo_blocks) else {
        return Ok(());
    };
    {
        let mut file = shared.replay_file_mut();
        let mut buffers = race.viewer_buffers_mut();
        file.index.block_count = count;
        // The tables are copied dword by dword.
        file.index.block_places.clone_from(&buffers.undo_places);
        let cameras = buffers.undo_cameras.clone();
        buffers.block_cameras = cameras;
        buffers.undo_blocks = 0;
        // The tables kept may have been smaller than they have since grown to.
        file.index.ensure_blocks(count);
        buffers.ensure_blocks(count);
    }
    crate::race::reset_marks::reset_marks(race, system)
}
