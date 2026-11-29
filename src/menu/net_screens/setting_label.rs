//! A setting's label drawn as a button at x 0x190; returns the item's y moved down by 0x20.

use crate::errors::Refused;
use crate::menu::net_screens::draw_button::draw_button;
use crate::net::owner::Net;
use rc2k_core::net::screens::ButtonStyle;

/// The label `string` for item `item` at `y`; returns the next y (y + 0x20).
pub(super) fn setting_label(
    o: crate::owners::Owners<'static>,
    net: &Net,
    string: u32,
    item: u32,
    y: u32,
) -> Result<u32, Refused> {
    draw_button(
        o.string_owners(),
        &net.settings().edit,
        string,
        ButtonStyle::default(),
        0x190,
        y,
        item,
        o.gfx,
        o.menus,
    )?;
    Ok(y.wrapping_add(0x20))
}
