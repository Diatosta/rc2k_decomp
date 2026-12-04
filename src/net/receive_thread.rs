//! The network's receiving thread ("NETRXTDB"): until the game is quitting, waits up to a
//! second for the event; when signalled and a network session is on, takes the messages
//! (`net::take_messages`); a call posted by `net::post_call` is made and its result kept. Ends
//! with "NETRXTDB:QUIT".

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::platform::sync::Wait;
use crate::system::owner::System;
use std::sync::atomic::Ordering;

const START_TEXT: &std::ffi::CStr = c"NETRXTDB:START";
const QUIT_TEXT: &std::ffi::CStr = c"NETRXTDB:QUIT";
/// How long the wait for the event lasts at most.
const WAIT: std::time::Duration = std::time::Duration::from_millis(1000);

/// Runs to the thread's end.
pub fn receive_thread(net: &Net, system: &System) -> Result<(), Refused> {
    let lines = &crate::race::viewer_screen_store::NET_TEXTS;
    let vars = &net.vars;
    let running = &crate::threading::thread_slot::SlotThread::NetReceive
        .slot()
        .running;
    if !running.swap(true, Ordering::SeqCst) {
        crate::logfile::log_write::log_nul(&START_TEXT, true, 2);
        if !vars.receive_done.is_set() {
            loop {
                // No event (not made yet, or let go at the shut-down) counts as the time running
                // out.
                let waited = vars
                    .event
                    .get()
                    .map_or(Wait::TimedOut, |event| event.wait(WAIT));
                if waited == Wait::Signalled {
                    vars.receiver.receiving.set(true);
                    if net.race_slot.is_on() {
                        match crate::net::take_messages::take_messages(
                            net,
                            lines,
                            &system.session.picture_clock,
                        ) {
                            // What a sender's data makes the take refuse is dropped, with a
                            // notice; the session goes on.
                            Err(Refused::BadInput(why)) => {
                                crate::net::bad_peer::dropped_message(None, why.0);
                            }
                            other => other?,
                        }
                    }
                }
                vars.receiver.receiving.set(false);
                if vars.receiver.posting.is_set()
                    && let Some(call) = crate::net::post_call::take_posted(&net.vars)
                {
                    vars.receiver.set_posted_result(call(net, lines));
                    vars.receiver.posted_answered.set(true);
                }
                if system.session.flags.quitting.is_set() {
                    break;
                }
            }
        }
    }
    vars.receive_done.set(true);
    crate::logfile::log_write::log_nul(&QUIT_TEXT, true, 2);
    running.store(false, Ordering::SeqCst);
    // The routine's end ends its thread.
    Ok(())
}
