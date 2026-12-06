//! `race::keep_undo`: keeps the viewed replay for one undo before an edit: the block count into
//! `undo_blocks`, the index's places into `undo_places`, the blocks' cameras
//! (`block_cameras`) into `undo_cameras`.

use crate::race::owner::Race;

pub fn keep_undo(race: &Race) {
    let shared = &race.shared;
    let file = shared.replay_file();
    let mut buffers = race.viewer_buffers_mut();
    // Dword by dword, as `rc2k_core::race::viewer_flow::copy_tables`.
    buffers.undo_blocks = file.index.block_count;
    buffers.undo_places.clone_from(&file.index.block_places);
    let cameras = buffers.block_cameras.clone();
    buffers.undo_cameras = cameras;
}
