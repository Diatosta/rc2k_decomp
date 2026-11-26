//! DirectSound's device and primary buffer, given back and asked after: `audio::release_primary`,
//! `read_caps`, `close_sound`. Their logging and calls go through a `Part`, so that
//! the tests can stand them in.

use crate::audio::own::AudioOwn;
use crate::errors::{BadInput, Refused};
use crate::memory::session::Dword;
use crate::system::owner::System;

const CAPS_TEXT: &std::ffi::CStr = c"AUD: sound caps: flgs/pri/min/max:\t";
const MAX_HW_TEXT: &std::ffi::CStr = c" maxhw: all/static/stream (free)\t";
const MAX_3D_TEXT: &std::ffi::CStr = c" max3d: all/static/stream (free)\t";
const CLOSE_TEXT: &std::ffi::CStr = c"AUD: close sound";

/// A text to the log at level 2, with a line's end or not.
pub fn log_text(text: &std::ffi::CStr, end: bool) {
    crate::logfile::write_line::log_text(text.to_bytes(), end, 2);
}

/// A number to the log at level 2 as eight hex digits, with a line's end or not.
pub fn log_hex(value: u32, end: bool) {
    crate::logfile::log_hex8::log_hex8(value, end, 2);
}

/// A number to the log at level 2 in decimal, with a line's end or not.
pub fn log_number(value: u32, end: bool) {
    crate::logfile::log_int::log_int(value as i32, end, 2);
}

/// The primary buffer stopped.
pub(super) fn stop_primary(state: &AudioOwn) {
    crate::audio::thread_parts::stop_primary(state);
}

/// The 3D listener released.
pub(super) fn release_listener(state: &AudioOwn) {
    crate::audio::thread_parts::release_sound_listener(state);
}

/// The primary buffer's format set for `mode` (at the mix rate setting): false when it failed.
pub(super) fn set_primary_format(state: &AudioOwn, mode: u32) -> Result<bool, Refused> {
    let rate = state.mix_rate_setting.get();
    crate::audio::primary::set_primary_format(state, mode, rate)
}

/// The 3D listener opened: false when it failed.
pub fn open_listener(state: &AudioOwn, system: &System) -> Result<bool, Refused> {
    crate::audio::primary::open_listener(state, system.session.host.has_fpu.get())
}

/// DirectSound opened (GUID `guid`) with the game's variables: false when it failed.
pub(super) fn open_sound_with_direct_sound(
    state: &AudioOwn,
    system: &'static System,
    guid: u32,
) -> Result<bool, Refused> {
    open_sound(state, system, guid, &mut |guid| {
        game_direct_sound_create(guid, &system.session.flags.window_focused)
    })
}

/// Unless there is no primary buffer: stopped, its kept volume put back, the listener released, the
/// buffer released and forgotten.
pub fn release_primary(state: &AudioOwn) {
    {
        let p = state.vars().primary_buffer;
        if p == 0 {
            return;
        }
        stop_primary(state);
        use rc2k_core::audio::device::{NO_KEPT_VOLUME, kept_volume};
        // (The kept volume is read first: a borrow in the condition would live through the block.)
        let (kept, buffer) = {
            let vars = state.vars();
            (vars.primary_volume_kept, vars.primary_buffer)
        };
        if let Some(volume) = kept_volume(kept) {
            crate::platform::sound::set_volume(buffer, volume as i32);
            state.vars_mut().primary_volume_kept = NO_KEPT_VOLUME;
        }
        release_listener(state);
        crate::platform::sound::release(state.vars().primary_buffer);
        state.vars_mut().primary_buffer = 0;
    }
}

/// `GetCaps` into the sound caps (zeroed, its size 0x60), logged. False when it failed (nothing
/// logged).
pub fn read_caps(state: &AudioOwn) -> Result<bool, Refused> {
    let caps = &state.sound_caps;
    {
        let ds = state.vars().direct_sound;
        if ds == 0 {
            return Err(BadInput("no DirectSound to ask (the original calls through 0)").into());
        }
        // `DSCAPS` zeroed, its size, then `GetCaps`'s first four result dwords.
        for n in (0..0x60).step_by(4) {
            caps.set_u32(n, 0);
        }
        caps.set_u32(0, rc2k_core::audio::device::CAPS_SIZE);
        let got = crate::platform::sound::device_caps();
        for (n, value) in [
            (4, got.flags),
            (8, got.min_rate),
            (0xC, got.max_rate),
            (0x10, got.primary_buffers),
        ] {
            caps.set_u32(n, value);
        }
        use rc2k_core::audio::device::{CAPS_LOG, CapsLog, CapsText};
        for entry in CAPS_LOG {
            let field = |n: u32| caps.get_u32(n as usize);
            match entry {
                CapsLog::Text(text) => {
                    let at = match text {
                        CapsText::Caps => CAPS_TEXT,
                        CapsText::MaxHardware => MAX_HW_TEXT,
                        CapsText::Max3d => MAX_3D_TEXT,
                    };
                    log_text(at, false);
                }
                CapsLog::Hex(n) => log_hex(field(n), false),
                CapsLog::Int(n) => log_number(field(n), false),
                CapsLog::IntLine(n) => log_number(field(n), true),
            };
        }
        Ok(true)
    }
}

/// DirectSound's cooperative level 1 (normal), released, forgotten.
pub(super) fn close_sound(state: &AudioOwn, system: &System) -> Result<(), Refused> {
    {
        let ds = state.vars().direct_sound;
        if ds != 0 {
            log_text(CLOSE_TEXT, true);
            crate::platform::sound::set_cooperative_level(ds, system.session.host.window.get(), 1);
            crate::platform::sound::release(state.vars().direct_sound);
            state.vars_mut().direct_sound = 0;
        }
    }
    Ok(())
}

const OPEN_TEXT: &std::ffi::CStr = c"AUD: open sound";
const OPEN_FAILED_TEXT: &std::ffi::CStr = c"AUD: open failed rc=";

/// `DirectSoundCreate` for the device's GUID: the device, or the failure's result.
type CreateSound<'a> = &'a mut dyn FnMut(u32) -> Result<u32, i32>;

/// The program's DirectSound on SDL (`platform::sound`), whatever the GUID.
fn game_direct_sound_create(_guid: u32, focus: &'static Dword) -> Result<u32, i32> {
    crate::platform::sound::create_device(focus)
}

struct Open<'a> {
    state: &'a AudioOwn,
    system: &'a System,
    create: CreateSound<'a>,
}

impl rc2k_core::audio::device::Opening for Open<'_> {
    type Error = Refused;
    fn mode(&mut self) -> u32 {
        self.state.sound_mode.get()
    }
    fn log_open(&mut self, guid: u32) -> Result<(), Refused> {
        log_text(OPEN_TEXT, false);
        log_hex(guid, true);
        Ok(())
    }
    fn log_failed(&mut self, code: u32) -> Result<(), Refused> {
        log_text(OPEN_FAILED_TEXT, false);
        log_hex(code, true);
        Ok(())
    }
    fn create(&mut self, guid: u32) -> i32 {
        // A failed `DirectSoundCreate` leaves its out-variable as it was.
        match (self.create)(guid) {
            Ok(device) => {
                self.state.vars_mut().direct_sound = device;
                crate::platform::sound::OK
            }
            Err(r) => r,
        }
    }
    fn cooperate(&mut self) -> i32 {
        let ds = self.state.vars().direct_sound;
        crate::platform::sound::set_cooperative_level(ds, self.system.session.host.window.get(), 3)
    }
}

/// "AUD: open sound" and the GUID logged; then only with bit 0x1000:
/// `DirectSoundCreate`; cooperative level 3. A failure (or no bit 0x1000) logs "AUD: open failed
/// rc=" and a code (the GUID, or the call's result) and gives false.
pub fn open_sound(
    state: &AudioOwn,
    system: &System,
    guid: u32,
    create: CreateSound,
) -> Result<bool, Refused> {
    rc2k_core::audio::device::open_sound(
        guid,
        &mut Open {
            state,
            system,
            create,
        },
    )
}

/// When the mode's 0xF000 bits differ from those DirectSound was opened with: `close_sound` and
/// `open_sound` (GUID 0). Returns failure of `open_sound`, when it ran.
pub fn reopen_sound(state: &AudioOwn, system: &'static System) -> Result<bool, Refused> {
    if !rc2k_core::audio::device::needs_reopen(
        state.sound_mode.get(),
        state.vars().opened_sound_mode,
    ) {
        return Ok(false);
    }
    close_sound(state, system)?;
    Ok(!open_sound_with_direct_sound(state, system, 0)?)
}
