//! The review menus' three replay items (what each starts is a reading of the viewer's
//! modes 1, 2 and 3). A and B do nothing while the multi-player flag is 1 (a reading: the replay
//! not to be had); see `race/replay_mode.rs`.

use crate::errors::Refused;
use crate::menu::replay_viewer::Mode;

/// `menu::replay_item_a`: unless `RaceState.settings.no_replay` is 1, with a replay there
/// (`ReplayFileBlock.replay_closed` 1) `race::replay_mode_1`; else half a second's pause (a key ends it) and the
/// menu's sound 8.
pub(super) fn replay_item_a(
    race: &'static crate::race::owner::Race,
    o: crate::owners::Owners<'static>,
) -> Result<(), Refused> {
    if race.shared.state.data().settings.no_replay != 1
        && race.shared.replay_file().replay_closed.get() == 1
    {
        return crate::menu::replay_viewer::replay_mode::replay_mode(race, o, Mode::LastRace)
            .map(|_| ());
    }
    crate::system::pause::pause_keeping_key(o, 500);
    crate::sound::play_menu_sound::play_menu_sound(
        o.sound,
        o.audio,
        o.menus,
        &o.system.session.picture_clock,
        8,
    );
    Ok(())
}

/// `menu::replay_item_b`: unless `RaceState.settings.no_replay` is 1, `race::replay_mode_3`.
pub(super) fn replay_item_b(
    race: &'static crate::race::owner::Race,
    o: crate::owners::Owners<'static>,
) -> Result<(), Refused> {
    if race.shared.state.data().settings.no_replay != 1 {
        crate::menu::replay_viewer::replay_mode::replay_mode(race, o, Mode::SaveLast)?;
    }
    Ok(())
}

/// `menu::replay_item_c`: the viewer's mode 2. The viewer stops the music, so the menus' tune is
/// started again when it returns.
pub(super) fn replay_item_c(
    race: &'static crate::race::owner::Race,
    o: crate::owners::Owners<'static>,
) -> Result<(), Refused> {
    crate::menu::replay_viewer::replay_mode_2::replay_mode_2(race, o)?;
    crate::sound::play_tune_4::play_tune_4(o);
    Ok(())
}
