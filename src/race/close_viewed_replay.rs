//! Closes the viewer's replay if it is open: the physics patches go back
//! (`restore_replay_patches`) and the replay file is closed (`files::close`).
//! Called when the viewer ends, on action 0x14, when opening a replay fails and when saving the
//! last replay.

use crate::errors::Refused;
use crate::race::owner::Race;

pub fn close_viewed_replay(race: &Race) -> Result<(), Refused> {
    let shared = &race.shared;
    if rc2k_core::race::viewer_flow::closes(shared.replay_open()) {
        crate::race::replay_patches::restore_replay_patches(race)?;
        let file = shared.take_replay_file_id();
        if let Some(file) = file {
            crate::files::handle::close(file);
        }
        // The changes a replay brought to its cars end with it.
        crate::programs::race_setup::race_over();
        // So do its arcade level's settings.
        crate::race::arcade_level::clear_for_replay();
        // And the rules its race was played by.
        crate::race::opponents::clear(race);
    }
    Ok(())
}
