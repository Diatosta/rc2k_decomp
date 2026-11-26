//! Enter on the lobby's chat item starts a message: the input is emptied and edited with
//! `menu::net_screens::begin_edit`. Returns the item, input, width and font the edit uses.

use crate::net::owner::Net;

const CHAT_FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::CHAT_LINE;

/// Starts the chat line's edit (item, input, width 0x30C and the chat font).
pub(super) fn begin_chat(
    net: &Net,
    list_state: &crate::menu::list_state::ListState,
) -> Result<(), crate::errors::Refused> {
    net.lobby().chat_input.set(0, 0);
    crate::menu::net_screens::begin_edit::begin_edit(
        net,
        &net.lobby().edit,
        list_state.read().choice,
        crate::net::store::EditedText::ChatInput,
        0x30C,
        CHAT_FONT,
    )
}
