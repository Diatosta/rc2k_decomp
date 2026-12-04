//! `menu::backup_text`: copies the 0x1F bytes of a text field to the text entry's
//! backup, before the field is edited.

use crate::menu::owner::Menus;
use crate::menu::text_entry::{field, with_entry};

pub fn backup_text(
    menus: &Menus,
    at: impl Into<crate::memory::place::BytePlace>,
    data: &'static crate::game_data::owner::GameData,
) -> Result<(), crate::errors::BadInput> {
    let text = field(at)?;
    with_entry(menus, |e| e.back_up(&text), data);
    Ok(())
}
