//! The frame of `menu::net_screens::choose_connection`: background, title and sixteen connection names from
//! the list's top, the highlighted one in the lit font during the blink's lit half.

use crate::errors::Refused;
use crate::menu::net_screens::connecting::STATUS_FONT;
use crate::menu::net_screens::screen_calls::{FONT, copy_picture, draw_string, lock_surface};
use rc2k_core::net::screens;

const LIT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::BUTTON_LIT;

/// The longest reason of the library's that the line on a missing Steam shows (in characters).
const STEAM_REASON_MOST: usize = 60;

/// A list screen's frame: the title, then up to sixteen names from the list's top, each the
/// name (`name`) of an item below the count, the highlighted one blinking, and `note` (a NUL-ended
/// line) under the rows. Shared with `menu::net_screens::sessions_frame`.
pub(super) fn list_frame(
    o: crate::owners::Owners<'static>,
    title: u32,
    count: &crate::net::link::ListedCount,
    name: impl Fn(u32) -> Result<[u8; 0x40], Refused>,
    note: Option<&[u8]>,
) -> Result<(), Refused> {
    let (gfx, system) = (o.gfx, o.system);
    let list_state = &o.menus.list;
    let Some(locked) = lock_surface(gfx, system) else {
        return Ok(());
    };
    copy_picture(gfx, system)?;
    draw_string(o.string_owners(), title, STATUS_FONT, 0x316, 0x6F, gfx)?;
    let mut y: u32 = 0x6F + 0x2C;
    // The logic is in `rc2k_core::net::screens` (`LIST_ROWS`, `listed`, `blink_lit`).
    for row in 0..screens::LIST_ROWS {
        let Some(item) = screens::listed(row, list_state.read().choice_before, count.get()) else {
            continue;
        };
        let font = if Some(item) == list_state.read().choice
            && screens::blink_lit(list_state.read().frame_clock, list_state.read().move_clock)
        {
            LIT
        } else {
            FONT
        };
        let mut text = crate::net::tables::name_text(&name(item)?)?;
        text.push(0);
        let at = y;
        y = y.wrapping_add(font.object(&gfx.fonts.typefaces).line_height());
        crate::text::draw_text::draw_text_at(
            font,
            &text,
            0x190,
            at as i32,
            &mut crate::text::draw_text::GameCanvas::new(gfx),
        )?;
    }
    if let Some(note) = note {
        let below =
            0x6F + 0x2C + screens::LIST_ROWS * FONT.object(&gfx.fonts.typefaces).line_height();
        crate::text::draw_text::draw_text_at(
            FONT,
            note,
            0x190,
            below as i32,
            &mut crate::text::draw_text::GameCanvas::new(gfx),
        )?;
    }
    drop(locked);
    crate::shell::frame::show_frame_now(o);
    Ok(())
}
pub(super) fn connections_frame(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let net = o.net;
    let note = steam_note();
    list_frame(
        o,
        screens::CONNECTIONS_TITLE,
        net.link.connections(),
        |n| crate::net::tables::with_connection(&net.link, n, |c| c.name),
        note.as_deref(),
    )
}

/// The line under the connection list that says why Steam is not listed: none once it is, or in
/// a build without Steam.
fn steam_note() -> Option<Vec<u8>> {
    use crate::net::steam::Missing;
    use crate::notices::text_with;
    use rc2k_core::strings::own::id;
    let text = match crate::net::steam::missing()? {
        Missing::NotRunning => text_with(id::STEAM_NOT_RUNNING, ""),
        Missing::NoLibrary(file) => text_with(id::STEAM_NO_LIBRARY, &file),
        Missing::Failed(why) => text_with(
            id::STEAM_FAILED,
            &why.chars().take(STEAM_REASON_MOST).collect::<String>(),
        ),
    };
    let mut line = rc2k_core::strings::letters::bytes_of(&text);
    line.push(0);
    Some(line)
}
