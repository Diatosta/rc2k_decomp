//! The shown car's name as the caption. Refuses an entry past the records, one without its
//! record and a caption longer than its place.

use crate::errors::Refused;
use crate::menu::car_description::{read, shown_description};
use crate::menu::owner::Menus;
use crate::strings::append_string_by_id::{StringOwners, append_string_by_id};

// ---- game data ----

// `event.shown.car`
const CAPTION_LEN: usize = 0x100;

/// A string and its NUL into a text buffer of the game's, if it fits.
pub(super) fn put_string(
    o: StringOwners<'_>,
    id: u32,
    buffer: &crate::memory::plain_buffer::PlainBuffer<0x100>,
    room: usize,
) -> Result<(), Refused> {
    let mut text = Vec::new();
    append_string_by_id(o, id, &mut |bytes| text.extend_from_slice(bytes))?;
    // The logic is in `rc2k_core::screens::captions::fit`.
    let text = rc2k_core::screens::captions::fit(text, room)?;
    buffer.write_at(0, &text, "a caption")?;
    Ok(())
}

pub fn car_caption(
    o: StringOwners<'_>,
    menus: &Menus,
    text: &crate::screens::text_buffers_store::TextBuffers,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let id = read(shown_description(menus, data)?, data)?.name;
    put_string(o, id, &text.caption, CAPTION_LEN)
}
