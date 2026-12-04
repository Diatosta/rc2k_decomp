//! The controller page's axis learning: while `controls.learning` holds a control (for at most
//! 5 s from its start time), the control being learnt takes the axis or the direction the player
//! moves, into the player's profile for the controller.

use crate::errors::{BadInput, Refused};
use crate::input::owner::Input;
use crate::menu::owner::Menus;
use rc2k_core::system::time::Millis;

/// With 5 s gone the learning stops and the control stays as it was. The chosen item's prompt
/// (string 0x3BE) is drawn while `DrawWork.blink` is 1. The first button, hat direction or (for
/// accelerate, brake, left and right) axis that moves from the controller's rest goes into the
/// player's profile. Space stops it with nothing; Delete or Backspace, and a pad's Back held for
/// a second (let go sooner it is learnt as a button), take the row's binding away.
/// Refuses a player without its record.
pub fn learn_axis(
    o: crate::owners::Owners<'static>,
    input: &Input,
    gfx: &'static crate::gfx::owner::Gfx,
) -> Result<(), Refused> {
    let data = o.data;
    let menus = o.menus;
    let controls = &menus.screens.controls;
    let screens = &menus.screens;
    let Some(learning) = controls.learning.get() else {
        return Ok(());
    };
    let Some(player) =
        crate::game_data::player::player(&data.slots, screens.event.read().current_player)
    else {
        return Err(crate::errors::BadInput("no current player record").into());
    };
    // The logic is in `rc2k_core::screens::learning` (`timed_out`).
    use rc2k_core::screens::learning as l;
    let since = crate::clock::tick_count::tick_count(&o.system.session.picture_clock)
        .since(learning.started);
    if l::timed_out(since) {
        controls.learning.set(None);
        return Ok(());
    }
    if screens.draw_work.read().blink {
        let item = screens
            .loop_flags
            .menu
            .get()?
            .item(&menus.tables.menus, screens.loop_flags.read().item)?;
        // The prompt names what the row takes.
        use rc2k_core::input::profile::Row;
        let prompt = match rc2k_core::input::profile::Row::of_control(learning.control) {
            Some(Row::SteeringAxis) => rc2k_core::strings::own::id::PROMPT_STEERING,
            Some(Row::AccelerateAxis | Row::BrakeAxis) => rc2k_core::strings::own::id::PROMPT_AXIS,
            _ => rc2k_core::strings::own::id::PROMPT_BUTTON,
        };
        crate::text::draw_string_by_id::draw_string_by_id_at(
            o.string_owners(),
            prompt,
            crate::gfx::typefaces::fonts::LIST,
            0x1B8,
            item.fixed().alignment_or_text_y,
            &mut crate::text::draw_text::GameCanvas::new(gfx),
        )?;
    }
    // Space cancels, Delete and Backspace clear the row; else what moved from the controller's
    // rest is learnt into the player's profile for the controller.
    let key_ending = l::key_ending(crate::input::take_key::take_key(input));
    if key_ending == Some(l::Ending::Stop) {
        controls.learning.set(None);
        return Ok(());
    }
    let mut clear = key_ending == Some(l::Ending::Clear);
    let Some(row) = rc2k_core::input::profile::Row::of_control(learning.control) else {
        return Err(crate::errors::BadInput("a learned control past the bindings").into());
    };
    let controller = player.get().controller;
    let Some(now) = crate::input::profiles::first_reading(input) else {
        return Ok(());
    };
    let Some((kind, axes)) = crate::input::profiles::controller_kind(input, controller) else {
        return Ok(());
    };
    let current = screens.event.read().current_player;
    let mut now = now;
    let mut found = None;
    if kind == rc2k_core::input::profile::Kind::Pad {
        // A pad's Back held for a second clears the row, as Delete does; let go sooner it is a
        // button like another to learn. While it is down nothing else is looked at.
        let clock = crate::clock::tick_count::tick_count(&o.system.session.picture_clock);
        match back_hold(input, now.buttons >> BACK_BUTTON & 1 != 0, clock) {
            BackHold::Held => return Ok(()),
            BackHold::Cleared => clear = true,
            BackHold::Tapped if row.takes_axis() => {}
            BackHold::Tapped => {
                found = Some(rc2k_core::input::profile::Learned::Digital(
                    rc2k_core::input::profile::Digital::Button {
                        button: BACK_BUTTON,
                    },
                ));
            }
            BackHold::Up => {}
        }
        now.buttons &= !(1 << BACK_BUTTON);
    }
    if clear {
        crate::input::profiles::with_profile(input, current, controller, |profile| {
            rc2k_core::input::profile::clear(profile, row);
        });
        controls.learning.set(None);
        return Ok(());
    }
    let rest = crate::input::profiles::learning_rest(input, &now);
    let found =
        found.or_else(|| rc2k_core::input::profile::detect(&now, &rest, axes, row.takes_axis()));
    if let Some(found) = found {
        crate::input::profiles::with_profile(input, current, controller, |profile| {
            rc2k_core::input::profile::learn(profile, row, found);
        });
        controls.learning.set(None);
    }
    Ok(())
}

/// The pad's Back in the profiles' numbering of a gamepad's buttons.
const BACK_BUTTON: u8 = 6;

/// How long the pad's Back is held to clear a row's binding while it is learnt (ms).
const BACK_CLEAR_MS: u32 = 1000;

/// What the pad's Back is doing in a learning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BackHold {
    Up,
    Held,
    Cleared,
    Tapped,
}

/// Follows the pad's Back through a learning: `down` now, at the clock's reading `now`. Held for
/// `BACK_CLEAR_MS` it clears; let go before that it was a tap.
fn back_hold(input: &Input, down: bool, now: Millis) -> BackHold {
    use std::sync::atomic::Ordering::Relaxed;
    let since = &input.learn_back_since;
    let began = since.load(Relaxed);
    match (down, began) {
        (false, 0) => BackHold::Up,
        (false, _) => {
            since.store(0, Relaxed);
            BackHold::Tapped
        }
        (true, 0) => {
            since.store(u64::from(now.get()) + 1, Relaxed);
            BackHold::Held
        }
        (true, began) => {
            if now.since(Millis::new((began - 1) as u32)) >= BACK_CLEAR_MS {
                since.store(0, Relaxed);
                BackHold::Cleared
            } else {
                BackHold::Held
            }
        }
    }
}

/// What the controller page reads: refused before anything.
pub(super) fn controller_page_refuses<'a>(
    menus: &Menus,
    data: &'a crate::game_data::owner::GameData,
) -> Result<crate::game_data::players_store::PlayerCell<'a>, Refused> {
    let Some(player) =
        crate::game_data::player::player(&data.slots, menus.screens.event.read().current_player)
    else {
        return Err(crate::errors::BadInput("no current player record").into());
    };
    Ok(player)
}

/// The player's controller (none: items 3 to 6 off and string 0x56D), else items 3 to 6 on; the
/// device's name; the shifter switch; item 4 only for a device that has it, with its strength (a
/// percent, or string 0x56D). Refuses no current player record, or a device of the player's past the controllers' table for a player
/// that has one.
pub fn draw_controller_page(
    o: crate::owners::Owners<'static>,
    input: &Input,
    canvas: &mut dyn crate::text::draw_text::Canvas,
) -> Result<(), Refused> {
    let data = o.data;
    let menus = o.menus;
    // The logic is in `rc2k_core::screens::controller_page::controller_page`.
    use rc2k_core::screens::controller_page::{Controller, Font, Work, controller_page};
    let player = controller_page_refuses(menus, data)?;
    let p = player.get();
    let device = p.controller;
    use crate::screens::game_screen::HeldText;
    let mut screen =
        crate::screens::game_screen::GameScreen::<Font, Work, HeldText>::new(canvas, o);
    if device == 0 {
        return controller_page(&mut screen, None);
    }
    // Device n is the controllers' record n - 1.
    let Some(entry) = (device as usize)
        .checked_sub(1)
        .and_then(|n| input.devices.controller(n))
    else {
        return Err(BadInput("a player's device past the controllers").into());
    };
    let c = Controller {
        name: crate::screens::game_screen::held_bytes(&entry.name)?,
        has_strength: entry.force_feedback,
        mode: crate::input::profiles::with_profile(
            input,
            menus.screens.event.read().current_player,
            device,
            |profile| u32::from(profile.shifter),
        )
        .unwrap_or(0),
        strength: p.strength,
        icons: rc2k_core::strings::own::id::ICON_STYLES
            + crate::input::profiles::with_profile(
                input,
                menus.screens.event.read().current_player,
                device,
                |profile| profile.button_icons.place() as u32,
            )
            .unwrap_or(0),
        engine_vibration: crate::input::profiles::with_profile(
            input,
            menus.screens.event.read().current_player,
            device,
            |profile| profile.engine_vibration,
        )
        .unwrap_or(true),
    };
    controller_page(&mut screen, Some(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_back_held_a_second_clears_and_a_tap_is_learnt() {
        let input = Input::new();
        assert_eq!(back_hold(&input, false, Millis::new(100)), BackHold::Up);
        assert_eq!(back_hold(&input, true, Millis::new(200)), BackHold::Held);
        assert_eq!(back_hold(&input, true, Millis::new(1199)), BackHold::Held);
        assert_eq!(
            back_hold(&input, true, Millis::new(1200)),
            BackHold::Cleared
        );
        // let go after the clear: nothing more
        assert_eq!(back_hold(&input, false, Millis::new(1300)), BackHold::Up);
        // a short press and release
        assert_eq!(back_hold(&input, true, Millis::new(2000)), BackHold::Held);
        assert_eq!(
            back_hold(&input, false, Millis::new(2300)),
            BackHold::Tapped
        );
        assert_eq!(back_hold(&input, false, Millis::new(2400)), BackHold::Up);
    }

    #[test]
    fn the_back_hold_runs_over_the_clock_wrapping() {
        let input = Input::new();
        let start = 0xFFFF_FFF0;
        assert_eq!(back_hold(&input, true, Millis::new(start)), BackHold::Held);
        let later = Millis::new(start).after(BACK_CLEAR_MS);
        assert_eq!(later.get(), BACK_CLEAR_MS - 0x10);
        assert_eq!(back_hold(&input, true, later), BackHold::Cleared);
    }
}
