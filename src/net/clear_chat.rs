//! Empties the lobby's chat: eight empty lines.
pub(crate) fn clear_chat(net: &crate::net::owner::Net) {
    // The logic is in `rc2k_core::net::chat::EMPTY`.
    if let Err(e) = net
        .lobby()
        .chat
        .write_at(0, &rc2k_core::net::chat::EMPTY, "the chat line")
    {
        crate::fatal::raise::end("the chat line", e)
    }
}
