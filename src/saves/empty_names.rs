//! The default names of a list of slots: every empty name becomes the list's string and the
//! slot's number.

use crate::errors::BadInput;
use crate::owners::Owners;
use crate::saves::owner::SLOT_NAME_LEN as NAME_LEN;
use crate::strings::append_string_by_id::push_string;

/// The names of `slots` in a list: every empty one becomes the string and the slot's number
/// (in a page of the list, from 0).
pub(crate) fn number_empty_names(
    o: Owners<'static>,
    names: &impl crate::memory::session::ByteBuffer,
    id: u32,
    slots: std::ops::Range<u32>,
) -> Result<(), BadInput> {
    let first = slots.start;
    for slot in slots {
        let name = slot as usize * NAME_LEN;
        if names.get_byte(name) == 0 {
            let mut string = Vec::new();
            push_string(o.string_owners(), &mut string, id)?;
            let bytes = rc2k_core::system::game_data::slot_name(&string, slot - first, NAME_LEN)
                .ok_or(BadInput("a default name longer than its place"))?;
            // The name bytes at their slot in the names buffer.
            names.write_bytes_at(name, &bytes, "a default slot name")?;
        }
    }
    Ok(())
}
