//! The sound device and primary buffer, given back and asked after: `audio::release_primary`,
//! `close_sound`, `open_sound`, `reopen_sound`.

use crate::audio::buffer_play::LogFailure;
use crate::audio::own::AudioOwn;
use crate::errors::Refused;
use crate::platform::sound::{self, Device};
use crate::system::owner::System;
use rc2k_core::audio::modes::{DIRECT_SOUND, SoundMode};
use std::sync::atomic::Ordering::Relaxed;

const CLOSE_TEXT: &std::ffi::CStr = c"AUD: close sound";
const OPEN_TEXT: &std::ffi::CStr = c"AUD: open sound";
const OPEN_FAILED_TEXT: &std::ffi::CStr = c"AUD: open failed: ";

/// A text to the log at level 2, with a line's end or not.
pub fn log_text(text: &std::ffi::CStr, end: bool) {
    crate::logfile::write_line::log_text(text.to_bytes(), end, 2);
}

/// A number to the log at level 2 as eight hex digits, with a line's end or not.
pub fn log_hex(value: u32, end: bool) {
    crate::logfile::log_hex8::log_hex8(value, end, 2);
}

/// The primary buffer stopped.
pub(super) fn stop_primary(state: &AudioOwn) {
    crate::audio::thread_parts::stop_primary(state);
}

/// The primary buffer's format set for `mode` (at the mix rate setting).
pub(super) fn set_primary_format(
    state: &AudioOwn,
    mode: SoundMode,
) -> Result<crate::audio::primary::FormatSet, Refused> {
    let rate = state.settings.mix_rate.load(Relaxed);
    crate::audio::primary::set_primary_format(state, mode, rate)
}

/// Unless there is no primary buffer: stopped, its kept volume put back, the buffer released and
/// forgotten.
pub fn release_primary(state: &AudioOwn) {
    let Some(buffer) = state.vars().primary_buffer else {
        return;
    };
    stop_primary(state);
    // (The kept volume is read first: a borrow in the condition would live through the block.)
    let kept = state.vars().primary_volume_kept;
    if let Some(volume) = kept {
        sound::set_volume(buffer, volume).log_failure("putting back the primary volume");
        state.vars_mut().primary_volume_kept = None;
    }
    sound::release(buffer);
    state.vars_mut().primary_buffer = None;
}

/// The sound device given up.
pub(super) fn close_sound(state: &AudioOwn) {
    let had_device = state.vars_mut().device.take().is_some();
    if had_device {
        log_text(CLOSE_TEXT, true);
    }
}

/// The sound device opened (and kept as the thread's), for a mode with the device bit: none when
/// it could not be opened (the log says why).
pub fn open_sound(state: &AudioOwn, system: &'static System) -> Result<Option<Device>, Refused> {
    log_text(OPEN_TEXT, true);
    let failed = |why: &str| {
        log_text(OPEN_FAILED_TEXT, false);
        crate::logfile::write_line::log_text(why.as_bytes(), true, 2);
        Ok(None)
    };
    if !state.facts.sound_mode.get().contains(DIRECT_SOUND) {
        return failed("not a mode with a sound device");
    }
    let focus = &system.session.flags.window_focused;
    match sound::open_device(move || focus.is_set()) {
        Ok(device) => {
            state.vars_mut().device = Some(device);
            Ok(Some(device))
        }
        Err(e) => failed(&e.to_string()),
    }
}

/// When the mode's device bits differ from those the device was opened with: it is closed and
/// opened again (no device is left when that failed).
pub fn reopen_sound(state: &AudioOwn, system: &'static System) -> Result<(), Refused> {
    if rc2k_core::audio::device::needs_reopen(
        state.facts.sound_mode.get(),
        state.vars().opened_sound_mode,
    ) {
        close_sound(state);
        open_sound(state, system)?;
    }
    Ok(())
}
