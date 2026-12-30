//! The first player's key and controller button for the names over the cars, in the replay viewer.
//! While the replay plays a press shows or hides the names at once and nothing else hears of it, so
//! the play goes on; on the still picture it is noted for the viewer's loop, whose own keys go
//! first (`rc2k_core::race::viewer_names`). In a race the car's controls have them
//! (`drive::read_car_controls`).

use crate::owners::Owners;
use crate::platform::event::JoystickId;
use crate::platform::ffi::sdl::JoystickInput;
use rc2k_core::race::viewer_names::is_names_key;

/// The player whose key and button these are.
const PLAYER: u32 = 0;

/// Whether the viewer is up and somebody watches it: a video made of a replay shows the names as
/// they were when it was asked for.
fn watched(o: &Owners<'static>) -> bool {
    o.race.shared.replay_file().hold_car_revs && !crate::video::active()
}

/// The names key or button was pressed: whether the press is done with.
fn pressed(o: &Owners<'static>) -> bool {
    let playing = !o.race.shared.replay_file().viewer_stopped;
    if playing {
        crate::net::car_names::turn();
    } else {
        o.input.note_names_press();
    }
    playing
}

/// `key` went down, or repeats: whether nothing else is to hear of it. Called before the key is
/// noted as held.
pub fn key_down(o: &Owners<'static>, key: u8) -> bool {
    let own = watched(o)
        && crate::game_data::player::player(&o.data.slots, PLAYER).is_some_and(|player| {
            is_names_key(
                player.get().keys[rc2k_core::screens::controls::NAMES_PLACE],
                key,
            )
        });
    if !own {
        return false;
    }
    if o.input.devices.keys_down.is_down(usize::from(key)) {
        // A repeat of the key held: it acts once, and no more ends the play than its press did.
        return !o.race.shared.replay_file().viewer_stopped;
    }
    pressed(o)
}

/// A button or a hat of the controller `id` moved, numbered as its profile has it: whether nothing
/// else is to hear of it.
pub fn control_moved(o: &Owners<'static>, id: JoystickId, moved: JoystickInput) -> bool {
    if !watched(o) {
        return false;
    }
    let Some(player) = crate::game_data::player::player(&o.data.slots, PLAYER) else {
        return false;
    };
    let name = crate::platform::ffi::sdl_input::joystick_name_for_id(id, "");
    let controller = player.get().controller;
    let Some(names) = crate::input::profiles::names_control(o.input, PLAYER, controller, &name)
    else {
        return false;
    };
    let held = match moved {
        JoystickInput::Button(button, down) => names.held_by_button(button, down),
        JoystickInput::Hat(hat, bits) => names.held_by_hat(hat, bits),
    };
    match held {
        Some(held) => o.input.names_control_newly_held(held) && pressed(o),
        None => false,
    }
}
