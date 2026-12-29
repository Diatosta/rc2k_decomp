//! The host's address asked for as the menu's join item is chosen (TCP/IP only): typed, or pasted
//! with Ctrl+V, on the same entry the settings' texts use. It is the settings' own "host's address",
//! so the last one is there to be used again; the first character typed (or the paste) takes its
//! place, Backspace changes it. Enter goes on to the sessions (with nothing typed,
//! those of the local network), Escape goes back to the menu.

use crate::errors::Refused;
use crate::menu::net_screens::begin_edit::begin_edit;
use crate::menu::net_screens::edit_key::{EditOutcome, edit_key};
use crate::menu::net_screens::message_frame::FONT_B;
use crate::menu::net_screens::screen_calls::{
    FONT, PALETTE, copy_picture, draw_string, list_key, lock_surface, push_id, store_text,
};
use crate::net::lobby::run_frame;
use crate::net::store::EditedText;
use crate::text::draw_text::GameCanvas;
use rc2k_core::net::{editing, screens};
use rc2k_core::strings::own::id::{ADDRESS_HELP, ADDRESS_PROMPT};
use std::sync::atomic::Ordering::Relaxed;

/// The item number the entry is kept under (any but "not editing").
const ENTRY: u32 = 0;

/// The middle of the screen, and where the question, the address and the help stand: high, so
/// that the on-screen keyboard (below the field) leaves them in view.
const MIDDLE: u32 = 0x190;
const QUESTION_Y: u32 = 0x80;
const FIELD_Y: u32 = 0xB0;
const HELP_Y: u32 = 0xE0;

/// The frame: the background, the question, the address typed so far with the caret, the help.
fn frame(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let Some(locked) = lock_surface(o.gfx, o.system) else {
        return Ok(());
    };
    copy_picture(o.gfx, o.system)?;
    for (text, font, y) in [
        (ADDRESS_PROMPT, FONT_B, QUESTION_Y),
        (ADDRESS_HELP, FONT, HELP_Y),
    ] {
        draw_string(o.string_owners(), text, font, MIDDLE, y, o.gfx)?;
    }
    crate::input::typed_text::note_field_y(FIELD_Y as i32);
    let typed = o.net.setup().host_address.read();
    let length = typed.iter().position(|&b| b == 0).unwrap_or(typed.len());
    let mut shown = typed[..length].to_vec();
    push_id(o, &mut shown, screens::CARET)?;
    let shown = store_text(o.strings, shown)?;
    crate::text::draw_text::draw_text_at(
        FONT,
        &shown,
        MIDDLE as i32,
        FIELD_Y as i32,
        &mut GameCanvas::new(o.gfx),
    )?;
    drop(locked);
    crate::shell::frame::show_frame_now(o);
    Ok(())
}

/// Asks for the address: true to go on, false when the player goes back (Escape, or the game
/// closing), the address then as it was.
pub fn ask(o: crate::owners::Owners<'static>) -> Result<bool, Refused> {
    let (net, system) = (o.net, o.system);
    let list_state = &o.menus.list;
    let edit = &net.settings().edit;
    begin_edit(
        net,
        edit,
        ENTRY,
        EditedText::HostAddress,
        editing::WIDTH,
        PALETTE,
    )?;
    let now = system.session.key_clock.ticks.load(Relaxed);
    list_state.write().move_clock = now;
    list_state.write().key_clock = now;
    // The last address, until something is typed in its place or a key changes it.
    let mut last_one = true;
    let on = loop {
        run_frame(o, || frame(o))?;
        list_state.write().frame_clock = system.session.key_clock.ticks.load(Relaxed);
        let key = list_key(list_state, o.input)?;
        if last_one && crate::input::typed_text::waiting() {
            net.setup().host_address.write(&[0; editing::TEXT_LEN]);
            last_one = false;
        }
        last_one &= editing::EditKey::of(key) != editing::EditKey::Backspace;
        match edit_key(net, edit, key, o.gfx)? {
            _ if system.session.flags.quitting.is_set() => break false,
            EditOutcome::Done => break true,
            EditOutcome::Cancelled => break false,
            EditOutcome::Editing => {}
        }
    };
    edit.vals_mut().edited = None;
    Ok(on)
}
