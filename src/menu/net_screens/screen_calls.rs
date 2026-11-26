//! Calls the network screens make into the rest of the game: the surface, the pictures and glyphs
//! they draw, the strings they build, the keys a list screen takes.

use crate::errors::Refused;

pub const PALETTE: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::MEASURE_23;
pub const FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::HEADING_23;

/// `rep movsb` of `n` bytes, forwards (the places do not overlap).
pub fn movsb(
    to: impl Into<crate::memory::place::BytePlace>,
    from: impl Into<crate::memory::place::BytePlace>,
    n: u32,
) -> Result<(), Refused> {
    let bytes = from.into().read(n as usize, "a network record's bytes")?;
    to.into().write(&bytes, "a network record's bytes")?;
    Ok(())
}

/// `strings::append_string_by_id`: the string `id` added to the text being built.
pub fn push_id(
    o: crate::owners::Owners<'static>,
    text: &mut Vec<u8>,
    id: u32,
) -> Result<(), Refused> {
    crate::strings::append_string_by_id::push_string(o.string_owners(), text, id)?;
    Ok(())
}

/// The text a line is built as (`text` up to its NUL), stored with its NUL at the start of
/// the game's text buffer, to be drawn or measured as a value.
pub fn store_text(
    strings: &crate::strings::owner::Strings,
    mut text: Vec<u8>,
) -> Result<Vec<u8>, Refused> {
    text.push(0);
    strings.text.buffer.text.write_at(0, &text, "a text line")?;
    Ok(text)
}

/// `gfx::blit_glyph` of the sprite `glyph` of the sprite table at (`x`, `y`). The sprites are
/// direct colour and never look at a palette.
pub fn blit(
    glyph: u32,
    x: u32,
    y: u32,
    gfx: &crate::gfx::owner::Gfx,
    menus: &crate::menu::owner::Menus,
) -> Result<(), Refused> {
    crate::gfx::blit_glyph::blit_glyph_on_surface(
        glyph,
        crate::gfx::blit_marker_pair::sprite_table(menus),
        x as i32,
        y as i32,
        None,
        gfx,
    )
}

/// `system::zero_memory`.
pub fn zero(at: impl Into<crate::memory::place::BytePlace>, length: u32) -> Result<(), Refused> {
    at.into()
        .write(&vec![0; length as usize], "memory to zero")?;
    Ok(())
}

/// `menu::list_take_key`: the key.
pub fn list_key(
    list_state: &crate::menu::list_state::ListState,
    input: &crate::input::owner::Input,
) -> Result<u8, Refused> {
    Ok(crate::menu::list_take_key::list_take_key(list_state, input))
}

/// A list screen's other keys: a screenshot (R, when they are on), the lexicon.
pub fn other_key(o: crate::owners::Owners<'static>, key: u8) -> Result<(), Refused> {
    if o.gfx.shots.on.get() != 0 && key == rc2k_core::input::frame::SCREENSHOT_KEY {
        crate::gfx::take_screenshot::take_screenshot(o.gfx, o.system)?;
    }
    crate::language::maybe_compile_lexicon::maybe_compile_lexicon(
        o.input
            .devices
            .keys_down
            .get(usize::from(rc2k_core::input::scan_codes::PAD_PLUS)),
        o.strings,
        &o.system.work().files,
    )
}

/// The surface locked, or `None` when it could not be (see `gfx::with_locked_surface`).
pub fn lock_surface<'a>(
    gfx: &'a crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Option<crate::gfx::with_locked_surface::LockedSurface<'a>> {
    crate::gfx::with_locked_surface::lock(gfx, system)
}

/// `gfx::copy_picture_to_surface`.
pub fn copy_picture(
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<(), Refused> {
    {
        crate::gfx::copy_picture_to_surface::copy_picture_to_surface(
            &mut crate::gfx::copy_picture_to_surface::GameSurface(gfx, system),
        )
    }?;
    Ok(())
}

/// `text::draw_string_by_id` with the given `font`.
pub fn draw_string(
    so: crate::strings::append_string_by_id::StringOwners<'static>,
    id: u32,
    font: crate::gfx::typefaces::FontId,
    x: u32,
    y: u32,
    gfx: &'static crate::gfx::owner::Gfx,
) -> Result<(), Refused> {
    crate::text::draw_string_by_id::draw_string_by_id_at(
        so,
        id,
        font,
        x as i32,
        y as i32,
        &mut crate::text::draw_text::GameCanvas::new(gfx),
    )?;
    Ok(())
}
