//! The question a joiner is asked when the session chosen is locked: its password typed on the
//! same entry the settings' texts use (the keyboard, or the on-screen keyboard from a pad), shown
//! as stars. Enter answers, Escape goes back.

use crate::errors::Refused;
use crate::menu::net_screens::begin_edit::begin_edit;
use crate::menu::net_screens::screen_calls::{
    FONT, PALETTE, copy_picture, draw_string, list_key, lock_surface, push_id, store_text,
};
use crate::net::lobby::run_frame;
use crate::net::store::EditedText;
use crate::text::draw_text::GameCanvas;
use rc2k_core::net::{editing, screens};
use std::sync::atomic::Ordering::Relaxed;

/// The item number the entry is kept under (any but "not editing").
const ENTRY: u32 = 0;

/// Where the question and the typed stars stand: high on the screen, so the on-screen keyboard
/// (below the field) leaves both in view.
const QUESTION_Y: u32 = 0x80;
const FIELD_Y: u32 = 0xB0;

/// The question's frame: the background, the question and the stars typed so far with the caret.
fn frame(o: crate::owners::Owners<'static>, question: u32) -> Result<(), Refused> {
    let Some(locked) = lock_surface(o.gfx, o.system) else {
        return Ok(());
    };
    copy_picture(o.gfx, o.system)?;
    draw_string(
        o.string_owners(),
        question,
        crate::menu::net_screens::message_frame::FONT_B,
        0x190,
        QUESTION_Y,
        o.gfx,
    )?;
    crate::input::typed_text::note_field_y(FIELD_Y as i32);
    crate::input::typed_text::note_secret();
    let typed = o.net.settings().most_players_text.read();
    let length = typed.iter().position(|&b| b == 0).unwrap_or(typed.len());
    let mut shown = vec![b'*'; length];
    push_id(o, &mut shown, screens::CARET)?;
    let shown = store_text(o.strings, shown)?;
    crate::text::draw_text::draw_text_at(
        FONT,
        &shown,
        0x17C,
        FIELD_Y as i32,
        &mut GameCanvas::new(o.gfx),
    )?;
    drop(locked);
    crate::shell::frame::show_frame_now(o);
    Ok(())
}

/// Asks for the password (`wrong`: the last answer was refused). The answer, or `None` when the
/// player goes back (Escape, or the game closing).
pub fn ask(o: crate::owners::Owners<'static>, wrong: bool) -> Result<Option<Vec<u8>>, Refused> {
    use rc2k_core::strings::own::id::{PASSWORD_PROMPT, PASSWORD_WRONG};
    let (net, system) = (o.net, o.system);
    let list_state = &o.menus.list;
    let question = if wrong {
        PASSWORD_WRONG
    } else {
        PASSWORD_PROMPT
    };
    net.settings()
        .most_players_text
        .write_at(0, &[0], "a text line's bytes")?;
    begin_edit(
        net,
        &net.settings().edit,
        ENTRY,
        EditedText::MostPlayers,
        editing::WIDTH,
        PALETTE,
    )?;
    let now = system.session.key_clock.ticks.load(Relaxed);
    list_state.write().move_clock = now;
    list_state.write().key_clock = now;
    let answer = loop {
        run_frame(o, || frame(o, question))?;
        list_state.write().frame_clock = system.session.key_clock.ticks.load(Relaxed);
        let key = list_key(list_state, o.input)?;
        let went_back = editing::EditKey::of(key) == editing::EditKey::Escape
            || system.session.flags.quitting.is_set();
        let outcome =
            crate::menu::net_screens::edit_key::edit_key(net, &net.settings().edit, key, o.gfx)?;
        if went_back {
            break None;
        }
        if outcome == crate::menu::net_screens::edit_key::EditOutcome::Done {
            let typed = net.settings().most_players_text.read();
            let end = typed.iter().position(|&b| b == 0).unwrap_or(typed.len());
            break Some(typed[..end].to_vec());
        }
    };
    net.settings().edit.vals_mut().edited = None;
    net.settings()
        .most_players_text
        .write_at(0, &[0; 64], "a text line's bytes")?;
    Ok(answer)
}
