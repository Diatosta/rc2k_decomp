//! The installer's buffers taken and its backdrop drawn: the folder names (0x10100 bytes), the file
//! names (0x40100) and the progress glyphs (0x3000, from `files\d\gfx\install.bun`) are taken on
//! the installer memory list; `install.pal` becomes the blended palette; `backdrop.pcx` is loaded
//! and made the surface; three strings are drawn and the frame shown. A failed allocation or read
//! is fatal error 0x80AF7121/7122/7022/7444/7445. `close_installer` frees the installer's
//! memory list and gives back its folder- and file-name tables.

use crate::errors::Refused;
use crate::install::installer::{components_to_pixels, copy_picture, draw_string, fatal};
use crate::install::vars::fixed;
use crate::shell::frame::show_frame_now;

const FONT_94: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::HEAD;
const FONT_1000: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::NOTICE;
const FONT_1002: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::LABEL;

/// The installer's palette (0x300 bytes) from the file `path`; the fatal error `code` when it
/// cannot be read.
fn read_palette(path: &[u8], code: u32) -> Result<[u8; 0x300], Refused> {
    let mut palette = [0u8; 0x300];
    let read = crate::files::read_file::read_file_into(path, &mut palette, 0)?;
    if !read.ok {
        return Err(fatal(code));
    }
    Ok(palette)
}

pub(super) fn open_installer(
    install: &crate::install::owner::Install,
    o: crate::owners::Owners<'static>,
) -> Result<(), Refused> {
    let (so, gfx, system) = (o.string_owners(), o.gfx, o.system);
    use crate::install::name_tables::NameTable;
    let list = &install.run.buffers;
    install.folders.take(list, 0x10100, NameTable::default())?;
    install.files.take(list, 0x40100, NameTable::default())?;
    // The progress glyphs: a glyph table in `gfx::glyph_store`, counted on the list (fatal
    // error 0x80AF7022, for no memory, cannot come).
    let mut bytes = crate::memory::owned::counted(list, 0x3000)?;
    let glyphs = crate::gfx::glyph_store::new_table(&gfx.fonts, list)?;
    install.run.bar_glyphs.set(glyphs);
    if !crate::files::read_file::read_file_into(fixed::INSTALLER_DATA, &mut bytes[..0x3000], 0)?.ok
    {
        return Err(fatal(0x80AF_7444));
    }
    crate::gfx::glyph_store::write_bytes(&gfx.fonts, glyphs, 0, &bytes, "the progress glyphs")?;
    let palette = read_palette(fixed::INSTALL_PAL, 0x80AF_7445)?;
    crate::gfx::palette_to_dwords::palette_bytes_to_dwords(&palette, &gfx.fonts.blended_palette)?;
    components_to_pixels(
        &gfx.fonts.blended_palette,
        &gfx.fonts.blended_palette,
        gfx,
        system,
    );
    // Whether `gfx::load_picture` worked is not looked at.
    crate::gfx::load_picture::load_picture_with(&fixed::BACKDROP, gfx, system)?;
    crate::gfx::convert_picture::convert_picture_now_in(gfx)?;
    gfx.pictures
        .picture
        .flags
        .set(gfx.display.mode.mode_flags.get() & 0xFFF);
    crate::gfx::picture_as_surface::picture_as_surface(gfx)?;
    draw_string(so, 0x94, FONT_94, 0x316, 0x2F, gfx)?;
    draw_string(so, 0x1000, FONT_1000, 0x320, 0x24B, gfx)?;
    draw_string(so, 0x1002, FONT_1002, 0, 0x24B, gfx)?;
    copy_picture(gfx, system)?;
    show_frame_now(o);
    Ok(())
}

pub(super) fn close_installer(
    install: &crate::install::owner::Install,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<(), Refused> {
    { crate::gfx::glyph_store::free_list(&gfx.fonts, &install.run.buffers) }?;
    install.folders.give_back();
    install.files.give_back();
    Ok(())
}
