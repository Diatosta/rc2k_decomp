//! The numbers of the saved games' list for the page shown (`pages.save_page`): the caption
//! is "n-n+9" for n the page times 10 (the last page is "Auto" and numbered 00 to 09), and the ten four-byte texts are n to n + 9, each at least
//! two digits. The pages after it, the mods' saved states', are "Mods" (with the page's number when
//! there are more) and number their rows on from 00. Refuses a page whose numbers would not fit
//! their four bytes (100 or more).

use crate::errors::Refused;
use crate::menu::pages_store::MenuPages;

// ---- game data ----

/// A number with a 0 before it under 10.
pub fn savegame_page_numbers(
    pages: &MenuPages,
    text: &crate::screens::text_buffers_store::TextBuffers,
    strings: &crate::strings::owner::Strings,
) -> Result<(), Refused> {
    // The logic is in `rc2k_core::screens::captions::savegame_numbers`, and for the mods' saved
    // states' pages `rc2k_core::saves::mods_pages::numbers`.
    let page = pages.read().save_page;
    let own = |id| crate::strings::append_string_by_id::own_text(strings, id);
    let mods = rc2k_core::saves::mods_pages::numbers(
        page,
        crate::programs::saved_games::count(),
        &own(rc2k_core::strings::own::id::MODS_SAVES_PAGE),
    );
    let (caption, numbers) = match mods {
        Some(mods) => mods,
        None => rc2k_core::screens::captions::savegame_numbers(
            page,
            &own(rc2k_core::strings::own::id::AUTO_PAGE),
        )?,
    };
    let buffers = text;
    buffers.caption.write_at(0, &caption, "the caption")?;
    for (n, text) in numbers.iter().enumerate() {
        let mut cell = text.to_vec();
        cell.push(0);
        buffers
            .page_numbers
            .write_at(4 * n, &cell, "a page number")?;
    }
    Ok(())
}
