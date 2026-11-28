//! The input thread's command (`DeviceCommand`): `Reacquire` gives the device back and acquires
//! it again; `EndRace` switches the race off, ends the effects, ticks, gives both devices back;
//! `StartRace` sets up device 0 from player 1's controls and, unless one player uses one device,
//! device 1 from player 2's, begins the effects, ticks and switches the race on;
//! `SwitchPlayerOne` (a phone's player 1 changing between the touch pad and a controller in a
//! race) sets device 0 up again. Refuses (before anything) a device past 1 for `Reacquire`.

use crate::errors::Refused;
use crate::input::owner::Input;
use crate::race::owner::Race;
use crate::system::owner::System;
use rc2k_core::input::devices::DeviceCommand;

/// The command `command` (see the header).
pub fn device_command(
    input: &Input,
    command: DeviceCommand,
    sound: &crate::sound::store::SoundShared,
    system: &System,
    race: &Race,
) -> Result<(), Refused> {
    use rc2k_core::input::devices::{CommandStep::*, command_steps};
    {
        let steps = command_steps(
            command,
            input.devices.two_devices_one_player.is_set(),
            sound.players() == 1,
            input.devices.race_player_count(),
        )?;
        for step in steps {
            match step {
                EffectsOn(on) => input.force_feedback.set_race_on(on),
                Release(n) => crate::input::release_device::release_device(
                    &input.devices,
                    &mut input.devices.slot(n)?.lock(),
                )?,
                Acquire(n) => {
                    crate::input::acquire_device::acquire_device(
                        input,
                        system,
                        &mut input.devices.slot(n)?.lock(),
                    )?;
                }
                EndEffects => crate::input::end_effects::end_effects(input)?,
                Tick => crate::input::input_tick::input_tick(input, sound, system, race)?,
                SetUp(n) => {
                    // A phone has no keyboard to drive with: the first car's keyboard is the
                    // touch screen's controls, or the controller last used.
                    #[cfg(phone)]
                    if n == 0 {
                        let controls = &race.shared.state.controls[0];
                        controls
                            .controller
                            .set(crate::platform::touch::player_one_controller(
                                &crate::input::device_ids::listed(input),
                                controls.controller.get(),
                            ));
                    }
                    crate::input::set_up_device::set_up_device(
                        input,
                        system,
                        n,
                        &mut input.devices.slot(n)?.lock(),
                        &race.shared.state.controls[n],
                    )?;
                }
                Reading(n, on) => input.devices.slot(n)?.record().reading = on,
                SecondApart => {
                    if race.shared.state.controls[0].controller.get()
                        == race.shared.state.controls[1].controller.get()
                    {
                        race.shared.state.controls[1].controller.set(0);
                    }
                }
                ApartFrom(n) => {
                    let state = &race.shared.state;
                    let controller = state.controls[n].controller.get();
                    if (0..n).any(|earlier| state.controls[earlier].controller.get() == controller)
                    {
                        state.controls[n].controller.set(0);
                    }
                }
                BeginEffects => crate::input::begin_effects::begin_effects(
                    input,
                    sound,
                    &system.session.picture_clock,
                )?,
            }
        }
    }
    Ok(())
}
