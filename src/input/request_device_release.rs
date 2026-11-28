//! The end-of-race command: the input thread ends the effects and gives both devices back
//! (`input::device_command`). The same store as `race::release_controls`.

use rc2k_core::input::devices::DeviceCommand;

/// See the header.
pub fn request_device_release(input: &crate::input::owner::Input) {
    input.devices.commands.post(DeviceCommand::EndRace);
}
