//! Copies an acquired device's state into its record: `Poll`, then `GetDeviceState`; when that
//! fails, `Acquire` and the record's first 0x50 bytes are the state, and the rest then works
//! on the record 0x50 bytes further on (a slip kept as is: zeros were meant). Then the three
//! axes by the record's kind (x, y, and a third from a negative y or the state's other dwords,
//! made positive) go into `axes` and the 32 buttons (the state's `buttons`, bit 7) into
//! `buttons` as bits. Record layout: `input/devices.rs`.

use crate::errors::Refused;
use crate::input::devices::{STATE_LEN, State, buttons_of};
use crate::input::store::Device;
use crate::input::types::InputDevice;
use rc2k_core::input::devices::DeviceKind;
use rc2k_core::input::joystick::{SELECT_SECOND, SELECT_THIRD, SELECT_X, SELECT_Y};
use rc2k_core::input::joystick::{poll_axes, poll_buttons};

/// The record's byte at one of the four places of the axis codes (`axis_code` and `axis_pick`).
fn selector(record: &InputDevice, place: u32) -> u8 {
    match place {
        SELECT_SECOND => record.axis_code_byte(2),
        SELECT_THIRD => record.axis_code_byte(3),
        SELECT_Y => record.axis_pick_byte(0),
        SELECT_X => record.axis_pick_byte(1),
        _ => unreachable!("the core asks for the four places of the axis codes"),
    }
}

/// The device `device` polled (see the header).
pub(super) fn poll_device(device: &mut Device) -> Result<(), Refused> {
    let record = &mut *device.record;
    let Some(object) = record.device.filter(|_| record.acquired) else {
        return Ok(());
    };
    crate::input::di_objects::poll(object);
    let state: State = match crate::input::di_objects::get_device_state(object, STATE_LEN as u32) {
        Ok(state) => state.dwords(),
        Err(_) => {
            // The copy of a failed read moves its pointer on by 0x50 as well: what follows
            // reads and writes the record from there (sic) to the function's end.
            crate::input::di_objects::acquire(object);
            let state = record.first_dwords(device.link.effects_on());
            poll_shifted(record, device.link.pending(0), &state);
            return Ok(());
        }
    };
    let [x, y, z] = poll_axes(
        record.kind.is_none_or(DeviceKind::reads_two_axes),
        |place| selector(record, place),
        |n| state[n as usize],
    );
    record.axes = [x, y, z];
    record.buttons = poll_buttons(&buttons_of(&state));
    Ok(())
}

/// The rest of the poll after a failed read, on the record 0x50 bytes on (sic: the first
/// effect's fields stand where the axes were meant): the kind is the last dword of the
/// effect's GUID, the third and fourth bytes of its `pending` change and the first two of its
/// object are the four axis selectors, and the second axis lands in the effect's gain.
fn poll_shifted(record: &mut InputDevice, pending: u32, state: &State) {
    let effect = &mut record.effects[0];
    let object = effect.object.unwrap_or(0);
    let [_, y, _] = poll_axes(
        // The kind there is any dword: two axes up to 2.
        effect.shifted_kind() <= 2,
        |place| match place {
            SELECT_SECOND => pending.to_le_bytes()[2],
            SELECT_THIRD => pending.to_le_bytes()[3],
            SELECT_Y => object.to_le_bytes()[0],
            SELECT_X => object.to_le_bytes()[1],
            _ => unreachable!("the core asks for the four places of the axis codes"),
        },
        |n| state[n as usize],
    );
    effect.gain = y;
}
