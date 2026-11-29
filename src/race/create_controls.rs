//! Posts the race's start command to the input thread (the "createcontrols" step of
//! `load_stage`, its only caller). The race's players go with it, for the input thread to set up
//! a device for each.

use rc2k_core::input::devices::DeviceCommand;

pub(super) fn create_controls(input: &crate::input::owner::Input, players: u32) {
    input.devices.set_race_player_count(players);
    input.devices.commands.post(DeviceCommand::StartRace);
}
