//! The input thread's routine ("INPUTTDB"). Unless its slot's flag is already 1: the flag set,
//! "INPUTTDB:START" logged, DirectInput made (none: to the end), the keyboard, the mouse and the
//! joysticks set up, the priority raised. Then every 20 ms (one wait for the time left on the tick
//! count, kept in `last_tick`; 5 ms looks while that clock is not the machine's): `clocks.key_ticks` one more for each 20 ms gone, the keyboard and the mouse
//! read, a tick of the devices, a wait of up to a second while the window is not the active one
//! (ended by its becoming active); until
//! the game is quitting. The end: both devices given back, the mouse, the keyboard and DirectInput
//! released, "INPUTTDB:QUIT" logged, the priority back, the flag 0.
//!
//! Started by `threading::start_threads`. DirectInput is Rust's here (`input::di_objects`, on
//! SDL's joysticks, `platform::input`); the keyboard and the mouse are SDL's events (they fill
//! the key table), so nothing is made, read or released for them. Refuses what its steps refuse.

use crate::errors::Refused;
use crate::input::devices::records;
use crate::input::owner::Input;
use crate::system::owner::System;

const START_TEXT: &std::ffi::CStr = c"INPUTTDB:START";
const QUIT_TEXT: &std::ffi::CStr = c"INPUTTDB:QUIT";
const TICK_MS: u32 = 20;

/// "INPUTTDB:.." to the game's log (level 2, a line).
fn log(text: &std::ffi::CStr) {
    crate::logfile::log_write::log_nul(&text, true, 2);
}

/// How long a tick waits for the window to be the active one again, and how often it looks.
const UNFOCUSED_WAIT_MS: u32 = 1000;
const UNFOCUSED_LOOK_MS: u32 = 10;

/// While the window is not the active one the devices are read only once a second; the wait
/// ends as soon as the window is active again or the game is quitting, so the controllers
/// answer at once after coming back to the window.
fn wait_while_unfocused(system: &System) {
    let flags = &system.session.flags;
    for _ in 0..UNFOCUSED_WAIT_MS / UNFOCUSED_LOOK_MS {
        if flags.window_focused.get() == 1 || flags.quitting.is_set() {
            return;
        }
        crate::clock::sleep::sleep(UNFOCUSED_LOOK_MS);
    }
}

/// Waits until about `left` ms of the game's clock remain: one sleep of that length while the
/// clock is the machine's (scaled with the sleeps by a test run's speed, so it cannot be there earlier), looks every 5 ms while it is another
/// (a video's, a held race's, the picture override), as it does not move with real time.
fn wait_for_next_tick(system: &System, left: u32) {
    if crate::clock::tick_count::follows_machine_clock(&system.session.picture_clock) {
        crate::clock::sleep::sleep(left);
    } else {
        crate::clock::sleep::sleep(5);
    }
}

/// The thread's work up to its `ExitThread` (see the header).
pub fn input_thread(
    input: &Input,
    sound: &crate::sound::store::SoundShared,
    system: &System,
    race: &crate::race::owner::Race,
) -> Result<(), Refused> {
    use crate::platform::sync::set_priority;
    use std::sync::atomic::Ordering;
    let running = &crate::threading::thread_slot::SlotThread::Input
        .slot()
        .running;
    'work: {
        if running.swap(true, Ordering::SeqCst) {
            break 'work;
        }
        log(START_TEXT);
        // DirectInput made (in Rust, on SDL's joysticks); the keyboard and the mouse are
        // SDL's events: nothing to make for them.
        let direct_input = crate::input::di_objects::create_input();
        input.devices.direct_input.set(direct_input);
        if direct_input == 0 {
            break 'work;
        }
        crate::input::list_joysticks::list_joysticks(input, system);
        set_priority(2);
        let mut last = crate::clock::tick_count::tick_count(&system.session.picture_clock).get();
        input.devices.last_tick.set(last);
        loop {
            let mut gone;
            loop {
                last = input.devices.last_tick.get();
                gone = crate::clock::tick_count::tick_count(&system.session.picture_clock)
                    .since(rc2k_core::system::time::Millis::new(last));
                if gone >= TICK_MS {
                    break;
                }
                wait_for_next_tick(system, TICK_MS - gone);
            }
            // A clock that jumped (stepped back, or the machine slept) is one tick, not millions.
            (last, gone) = rc2k_core::input::tick_gap::without_jump(last, gone, TICK_MS);
            loop {
                system
                    .session
                    .key_clock
                    .ticks
                    .set(system.session.key_clock.ticks.get().wrapping_add(1));
                gone -= TICK_MS;
                last = last.wrapping_add(TICK_MS);
                if gone < TICK_MS {
                    break;
                }
            }
            input.devices.last_tick.set(last);
            if crate::platform::input::take_devices_changed() {
                crate::input::list_joysticks::list_new_joysticks(input, system);
            }
            crate::input::input_tick::input_tick(input, sound, system, race)?;
            wait_while_unfocused(system);
            if system.session.flags.quitting.is_set() {
                break;
            }
        }
    }
    for record in records(&input.devices) {
        crate::input::release_device::release_device(&input.devices, record)?;
    }
    let direct_input = input.devices.direct_input.get();
    if direct_input != 0 {
        crate::input::di_objects::release(direct_input);
        input.devices.direct_input.set(0);
    }
    log(QUIT_TEXT);
    set_priority(0);
    running.store(false, Ordering::SeqCst);
    Ok(())
}
