//! The screens' fixed pauses: the window's events go on during them, so a close is seen at
//! once, and where the pause only gives time to read, a key (or a pad's button) ends it.

use crate::owners::Owners;

/// How often a pause looks at the window's events, in milliseconds.
const LOOK_MS: u32 = 10;

/// What a key does to a pause.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    /// Ends it and is taken.
    Taken,
    /// Ends it and stays the pending key.
    Kept,
    /// Nothing.
    Ignored,
}

/// Waits `milliseconds`, the window's events pumped meanwhile; the game's quitting ends the
/// wait, and a key as `key` says.
fn wait(o: Owners<'static>, milliseconds: u32, key: Key) {
    use crate::clock::tick_count::tick_count;
    use crate::input::take_key::{pending_key, take_key};
    use std::sync::atomic::Ordering;
    let clock = &o.system.session.picture_clock;
    let end = tick_count(clock).after(milliseconds);
    loop {
        crate::shell::frame::pump_messages_now(o);
        let ended = match key {
            Key::Taken => take_key(o.input) != 0,
            Key::Kept => pending_key(o.input).load(Ordering::SeqCst) != 0,
            Key::Ignored => false,
        };
        let now = tick_count(clock);
        if ended || o.system.session.flags.quitting.is_set() || now.has_reached(end) {
            return;
        }
        crate::clock::sleep::sleep(end.since(now).min(LOOK_MS));
    }
}

/// A pause of `milliseconds` before another screen, which a key ends early. The key is
/// taken: the screen that follows does not see it.
pub fn pause(o: Owners<'static>, milliseconds: u32) {
    wait(o, milliseconds, Key::Taken);
}

/// A pause of `milliseconds` inside a menu, which a key ends early. The key stays the
/// pending one: the menu takes it as it would have after the whole pause.
pub fn pause_keeping_key(o: Owners<'static>, milliseconds: u32) {
    wait(o, milliseconds, Key::Kept);
}

/// A pause of `milliseconds` that keys do not end (the time before a screen takes keys, so
/// that a key still held does not answer it); a key pressed meanwhile stays the pending one.
pub fn hold(o: Owners<'static>, milliseconds: u32) {
    wait(o, milliseconds, Key::Ignored);
}

/// What was pressed before a screen that opens after a load is dropped: the presses kept while nobody
/// looked at the window, the pending key and answer, and the repeats of a button still held, which does
/// nothing until it is let go. The screen acts on what is pressed when it is there to be seen.
pub fn forget_presses(o: Owners<'static>) {
    crate::shell::frame::pump_messages_now(o);
    crate::shell::events::give_up_held_buttons();
    crate::input::take_key::take_key(o.input);
    crate::input::menu_pad::take_answer(o.input);
}

/// The longest the wait for a confirm to be let go lasts (ms): a button that never comes up
/// must not hold the screen for ever.
const RELEASE_LIMIT_MS: u32 = 1000;

/// Waits until the confirming key or button the player pressed to open this screen is let go,
/// and drops the key it left pending (and its repeats), so that the screen acts on a new press
/// and never on the one that opened it. Bounded: a pad button that stays down is logged and ignored until it is let go.
pub fn release_confirm(o: Owners<'static>) {
    use crate::clock::tick_count::tick_count;
    let clock = &o.system.session.picture_clock;
    let end = tick_count(clock).after(RELEASE_LIMIT_MS);
    loop {
        crate::shell::frame::pump_messages_now(o);
        let held = crate::shell::events::confirm_held(o.input);
        let now = tick_count(clock);
        if !held || o.system.session.flags.quitting.is_set() {
            break;
        }
        if now.has_reached(end) {
            // A pad button that never comes up is ignored until it is seen released; the
            // keyboard's Enter is the keyboard's own (its release is seen by the system).
            let pad = crate::shell::events::give_up_held_confirm();
            crate::program_log::log(&format!(
                "menu: a confirm is still held after 1 s: not waited for{}",
                if pad {
                    " (the pad's button is ignored until it is let go)"
                } else {
                    ""
                }
            ));
            break;
        }
        crate::clock::sleep::sleep(end.since(now).min(LOOK_MS));
    }
    crate::input::take_key::take_key(o.input);
}
