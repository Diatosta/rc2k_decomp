//! One tick of the input thread's devices: the command is taken (swapped with 0); when there is
//! one, `input::device_command` runs; else the devices are read (`input::read_device`) and
//! their effects told (`input::device_effects`), and with one player on two devices
//! (`two_devices_one_player`) the second's readings are added to the first's (its bits: those
//! of 0x70FF).

use crate::errors::Refused;
use crate::input::owner::Input;

/// A tick of the devices (see the header). `sound` is the only sound state the input thread
/// reaches: the player count and the sound objects in use.
pub fn input_tick(
    input: &Input,
    sound: &crate::sound::store::SoundShared,
    system: &crate::system::owner::System,
    race: &crate::race::owner::Race,
) -> Result<(), Refused> {
    let command = input
        .devices
        .input_command
        .atomic()
        .swap(0, std::sync::atomic::Ordering::SeqCst);
    if command != 0 {
        return crate::input::device_command::device_command(input, command, sound, system, race);
    }
    let slots = input.devices.slots();
    for (device, slot) in slots.iter().enumerate() {
        crate::input::read_device::read_device(input, device, slot)?;
        crate::input::device_effects::device_effects(&input.devices, slot)?;
    }
    if input.devices.two_devices_one_player.is_set() {
        let (first, second) = (&slots[0].link, &slots[1].link);
        let mut merged = first.readings();
        rc2k_core::input::devices::merge_readings(&mut merged, &second.readings());
        first.set_readings(merged);
    }
    Ok(())
}
