//! The players' input devices, as the input thread keeps them (`store::DeviceSlot`): a record of
//! typed fields and a link of what the game's thread shares. What is known of a record:
//! - `controller` the controller's number, `device` its pad (none: no pad),
//!   `kind` how its axes are used, its settings from `strength` to `sensitivity` (`axis_code`
//!   and `axis_pick` hold, a byte each, which of the pad's axes its axes are), `acquired` while
//!   it is, and six `effects`;
//! - `axes` (three) and `buttons` (bits), copied from the pad's reading at each poll;
//! - `reading` while it is read; the twelve keys its bindings read: steering left and right,
//!   throttle, brake, then eight buttons;
//! - the link's `readings`, which `drive::device_axes` reads, and its `effects_on` while the
//!   effects run.

use crate::errors::BadInput;
use crate::input::store::Devices;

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

/// The key table, for the core.
pub fn key_table(devices: &Devices) -> rc2k_core::input::devices::KeyTable {
    devices.key_table()
}
