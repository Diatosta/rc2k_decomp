//! The viewer's two plays, sharing one tail:
//! - `race::play_marked`: from the first mark (`mark_in`, frame 0) to the
//!   second (`mark_out`).
//! - `race::play_from_here`: from the block and frame shown (`replay_block`,
//!   `replay_frame`) to the end (the index's `block_count`); it jumps into `play_marked`'s tail.
//!
//! The tail: the block to stop at into `play_end`, `viewer_stopped` 0 (playing), the
//! pace notes' symbols forgotten (`forget_pace_arrows`), the
//! start read (`drive::read_replay_frame` with the block and the frame; its failure not
//! looked at), the messages as the race had them there (`race::set_replay_play_messages`), the
//! play (`race::play_replay_range`), `play_from_here` 0.

use crate::errors::Refused;
use crate::race::owner::Race;
use rc2k_core::race::viewer_flow::Play;

/// The shared tail: from block `play.from`, frame `play.frame`, to block
/// `play.end`. The start read's carry is not looked at.
pub(super) fn play_tail(
    race: &Race,
    o: crate::owners::Owners<'static>,
    play: Play,
) -> Result<(), Refused> {
    let replay = &race.replay;
    replay.replay_view().play_end.set(Some(play.end));
    race.shared.replay_file_mut().viewer_stopped = false;
    forget_pace_arrows(race);
    { crate::drive::read_replay_frame::read_replay_frame(race, o.system, play.from, play.frame) }?;
    // The notices are not in the replay's frames: those of the race's start for a play from its
    // start, none from further in.
    let steps = play
        .from
        .saturating_mul(rc2k_core::drive::replay_frames::TENTHS)
        .saturating_add(play.frame);
    crate::race::race_init::set_replay_play_messages(race, steps)?;
    crate::race::play_replay_range::play_replay_range(race, o)?;
    Ok(())
}

/// The pace notes' symbols the cars show forgotten: a replay played or shown from another place
/// shows the calls of that place only, from there on.
pub fn forget_pace_arrows(race: &Race) {
    for car in race.car_blocks_mut().cars.iter_mut() {
        crate::physics::queue_car_event::forget(car);
    }
}

/// `play_marked`.
pub fn play_marked(race: &Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    // The marks are read before the play, which writes the viewer's buffers.
    let (mark_in, mark_out) = {
        let buffers = race.viewer_buffers();
        (buffers.mark_in, buffers.mark_out)
    };
    // Logic in `rc2k_core::race::viewer_flow::marked_play`.
    play_tail(
        race,
        o,
        rc2k_core::race::viewer_flow::marked_play(mark_in, mark_out),
    )
}

/// `play_from_here`.
pub fn play_from_here(race: &Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let replay = &race.replay;
    // The block count is read before the play, which writes the replay's file state.
    let blocks = race.shared.replay_file().index.block_count;
    // Logic in `rc2k_core::race::viewer_flow::play_from_here`.
    play_tail(
        race,
        o,
        rc2k_core::race::viewer_flow::play_from_here(
            replay.replay_view().replay_block.get(),
            replay.replay_view().replay_frame.get(),
            blocks,
        ),
    )
}
