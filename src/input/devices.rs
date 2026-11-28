//! The players' input devices, as the input thread keeps them (`store::DeviceSlot`): a record of
//! typed fields and a link of what the game's thread shares. What is known of a record:
//! - `controller` the controller's number, `device` its DirectInput device (none: no device),
//!   `kind` how its axes are used, its settings from `strength` to `sensitivity` (`axis_code`
//!   and `axis_pick` hold, a byte each, which state dwords its axes are), `acquired` while it
//!   is, and six `effects`;
//! - `axes` (three) and `buttons` (bits), copied from the device's state at each poll;
//! - `reading` while it is read; the twelve keys its bindings read: steering left and right,
//!   throttle, brake, then eight buttons;
//! - the link's `readings`, which `drive::device_axes` reads, and its `effects_on` while the
//!   effects run.

use crate::errors::BadInput;
use crate::input::store::Devices;

/// The device's state, 0x50 bytes.
pub(super) const STATE_LEN: usize = 0x50;

/// The state's dwords: the axes, the sliders and the hats, then the 32 buttons' bytes.
pub(super) type State = [u32; STATE_LEN / 4];

/// The 32 button bytes of a device's state.
pub(super) fn buttons_of(state: &State) -> [u8; 32] {
    let mut buttons = [0u8; 32];
    for (bytes, dword) in buttons.as_chunks_mut::<4>().0.iter_mut().zip(&state[12..]) {
        bytes.copy_from_slice(&dword.to_le_bytes());
    }
    buttons
}

/// A refusal met inside a closure the core asks for a value (it has no failure to give):
/// the first one is kept, the closure answers 0, and the caller asks `finish` afterwards.
#[derive(Default)]
pub struct Deferred(std::cell::Cell<Option<BadInput>>);

impl Deferred {
    pub fn get<T: Default>(&self, read: Result<T, BadInput>) -> T {
        read.unwrap_or_else(|e| {
            self.0.set(self.0.get().or(Some(e)));
            T::default()
        })
    }

    pub fn finish(&self) -> Result<(), BadInput> {
        self.0.get().map_or(Ok(()), Err)
    }
}

/// What the program does with a refusal where a Windows callback leaves no way to hand it
/// on: it ends, saying which function refused and why.
pub(super) fn refused_here(name: &str, e: impl Into<crate::errors::Refused>) {
    crate::fatal::raise::refused(name, e);
}

/// The key table and the device's state, for the core.
pub fn key_table(devices: &Devices) -> rc2k_core::input::devices::KeyTable {
    devices.key_table()
}
