//! The graphics device lost while the game runs (`rc2k_core::gfx::device_loss`): the GPU renderer
//! made again, once, on a new device, and the player told; a second loss soon after, or a device
//! that cannot be made again, ends the game with the reason. No other renderer takes over: the
//! one that ran is the player's choice.
//!
//! The backend that meets the loss leaves its drawing out (`render::gpu`), so nothing of the
//! game's own depends on it; the renderer is made again here, at a frame's end, where nothing
//! holds the old one.

use crate::owners::Owners;
use crate::platform::ffi::sdl_gpu;
use crate::program_log::log;
use rc2k_core::gfx::device_loss::{Answer, Losses};
use rc2k_core::strings::own::id;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static LOSSES: Mutex<Losses> = Mutex::new(Losses::new());

/// Milliseconds of the machine's time since the first call (a game run faster or held is no
/// measure of a card's recovery).
fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// If the device is lost, the renderer made again and the player told; whether it was. On the
/// game's thread, outside a frame's showing. Does not come back when the game has to end.
pub(super) fn recover(o: Owners<'static>) -> bool {
    let Some(reason) = sdl_gpu::lost() else {
        return false;
    };
    log(&format!("render: the graphics device is lost: {reason}"));
    // A video's frames cannot be made up for: the file would have a hole nobody is told of.
    if crate::video::active() {
        end(&reason, "a video was being made");
    }
    let answer = LOSSES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .note(now_ms());
    if answer == Answer::End {
        end(&reason, "it was lost a short time ago already");
    }
    if let Err(why) = super::screen::remake_gpu(&o) {
        end(&reason, &why);
    }
    if let Some(again) = sdl_gpu::lost() {
        end(&again, "the new device was lost at once");
    }
    let card = crate::render::gpu_choice::running().unwrap_or_default();
    log(&format!("render: the GPU renderer runs again on {card}"));
    tell(o, &card);
    true
}

/// The game ended for the loss `reason`; `why` it was not recovered from goes to the log.
fn end(reason: &str, why: &str) -> ! {
    crate::standalone::finish_saying(
        &format!("the graphics device is lost ({reason}) and is not made again: {why}"),
        &crate::notices::text_with(id::GPU_LOST, reason),
        1,
    )
}

/// The player told. A race stops for it, as for the window's losing the focus: the picture was
/// away for a moment, and the notice covers the road. A network race goes on for the others, so
/// its notice waits for the menus; so does one that comes while another dialog is up.
fn tell(o: Owners<'static>, card: &str) {
    if o.net.race_slot.is_on() || crate::error_dialog::is_up() {
        crate::notices::notice_own_each_time(id::GPU_REMADE, card);
        return;
    }
    if o.race.course.in_race() {
        o.system.window_loop().paused.set(1);
    }
    crate::notices::notice_with(id::GPU_REMADE, card);
}
