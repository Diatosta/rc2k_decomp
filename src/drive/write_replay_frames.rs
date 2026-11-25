//! While a replay is written to its file (`replay_open`
//! 1): `index_frame_count` + 100, the frame's head (`block`) 0, its byte +5 held to 2
//! ..= 3 (signed), or the split-screen layout in a race of three or four players (every player,
//! in the arrangement the screen is split in), unless
//! `header_one_player` is 1 (in a network race it names this machine's car: `network_view`), `race::write_replay_block` with `frames_in_block` 100
//! round it, and `block_used` the frame's address.
//!
//! Refuses what `write_replay_block` refuses, and a split screen with no replay layout (none
//! of three or four players).

use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use crate::system::owner::System;
use rc2k_core::drive::replay_frames::{network_view, written_view};

/// The layout byte of a local split-screen race of `views` players (three or four): the first
/// group in the arrangement the race is split in (`split_layout::chosen`).
fn split_screen_layout(views: u32) -> Result<u8, BadInput> {
    use rc2k_core::race::layouts::Shown;
    let split = crate::race::split_layout::chosen(views)
        .ok_or(BadInput("a split screen of a count with no layout"))?;
    Shown::Group {
        first: 0,
        count: views as usize,
        split,
    }
    .layout()
    .ok_or(BadInput("a split screen no replay layout shows"))
}

pub fn write_replay_frames(
    race: &Race,
    system: &System,
    net: &crate::net::owner::Net,
) -> Result<(), Refused> {
    let replay = &race.replay;
    if !race.shared.replay_file().replay_open {
        return Ok(());
    }
    {
        let mut file = race.shared.replay_file_mut();
        file.index.frame_count = file.index.frame_count.wrapping_add(0x64);
    }
    replay.replay_view().frames_in_block.set(0x64);
    {
        let mut buffers = race.viewer_buffers_mut();
        buffers.block[0] = 0;
        buffers.block[1] = 0;
    }
    if net.race_slot.is_on() {
        // A network race's replay opens on this machine's car.
        let mut buffers = race.viewer_buffers_mut();
        let v = if buffers.v2 {
            rc2k_core::race::replay_v2::layout_of_player(net.race_slot.player()) as u8
        } else {
            network_view(net.race_slot.player())
        };
        buffers.block[1] = buffers.block[1] & !0xFF00 | u32::from(v) << 8;
    } else if race.replay_work().header_one_player != 1 {
        // the header's byte 5 (the second dword's second byte)
        let views = race.shared.view.get().views.get();
        let v2 = race.viewer_buffers().v2;
        let v = if v2 && views > 2 {
            // A split-screen race opens its replay split as it was raced: every player, in the
            // layout chosen as the block was raced.
            split_screen_layout(views)? as i8
        } else {
            written_view((race.viewer_buffers().block[1] >> 8) as u8 as i8)
        };
        let mut buffers = race.viewer_buffers_mut();
        buffers.block[1] = buffers.block[1] & !0xFF00 | u32::from(v as u8) << 8;
    }
    { crate::race::replay::write_replay_block(race, system, replay) }?;
    race.viewer_buffers_mut().block_used = 0;
    replay.replay_view().frames_in_block.set(0);
    Ok(())
}
