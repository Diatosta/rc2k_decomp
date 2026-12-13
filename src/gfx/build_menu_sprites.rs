//! Builds the menus' sprite table: `begin_glyph_tables`, the builder's flags = 1 (run-length
//! coded), a new table on the fonts' list `glyph_tables.memory`, `build_glyphs` on
//! `files\g\graphics\sprites\mbuts00.pcx` (that sheet and `mbuts01.pcx`), the table to the sprite
//! table variable, `end_glyph_tables`. The list is not rewound: every call takes new memory after
//! what is there.

use crate::errors::Refused;
use crate::gfx::build_glyphs::build_glyphs;
use crate::gfx::glyph_builder::RUN_LENGTHS;
use crate::gfx::glyph_tables::{begin_glyph_table, begin_glyph_tables, end_glyph_tables};

/// The table's address goes to the menus' sprite table variable.
pub fn build_menu_sprites(
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
    menus: &crate::menu::owner::Menus,
    strings: &crate::strings::owner::Strings,
) -> Result<(), Refused> {
    let vars = &gfx.sheet;
    let list = &gfx.fonts.glyph_tables.memory;
    begin_glyph_tables(vars, gfx, system, strings)?;
    gfx.pictures.decoder.builder_flags.set(RUN_LENGTHS);
    begin_glyph_table(&gfx.fonts, vars, list)?;
    build_glyphs(vars, &crate::gfx::texts::MBUTS, list, gfx, system, strings)?;
    append_results_pictures(gfx, system, strings)?;
    menus.screens.loop_flags.write().sprite_table = vars.table.get();
    end_glyph_tables(strings)?;
    all_direct_colour(vars.table.get(), gfx)
}

/// Refuses a sprite table with a record whose pixels go through a palette: the sprites are drawn
/// with none (`gfx::blit_glyph::BlitCall::sprite`).
fn all_direct_colour(table: u32, gfx: &crate::gfx::owner::Gfx) -> Result<(), Refused> {
    use rc2k_core::strings::bytes::Bytes as _;
    let surface = crate::gfx::surface::surface(gfx);
    let records = crate::gfx::glyph_store::bytes(&gfx.fonts, table, "the menus' sprite table")?;
    let count = records.u32_le(0).unwrap_or(0) / 4;
    for glyph in 0..count {
        let record = crate::gfx::blit_glyph::glyph_record(&gfx.fonts, &surface, table, glyph)?;
        if !rc2k_core::gfx::blit::direct_colour(record.u32_le(0).unwrap_or(0)) {
            return Err(
                crate::errors::BadInput("a menu sprite whose pixels need a palette").into(),
            );
        }
    }
    Ok(())
}

/// How many glyphs a sprite table holds.
fn glyph_count(table: u32, gfx: &crate::gfx::owner::Gfx) -> Result<u32, Refused> {
    use rc2k_core::strings::bytes::Bytes as _;
    let records = crate::gfx::glyph_store::bytes(&gfx.fonts, table, "the menus' sprite table")?;
    Ok(records.u32_le(0).unwrap_or(0) / 4)
}

/// The small pictures the cars of the mods in force gave for the results rows (`[pictures] results`) added
/// to the table, each a sheet of its own with the one glyph; a picture that is not exactly one glyph is
/// left out (the car's row shows its model's), with a line in the log.
fn append_results_pictures(
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
    strings: &crate::strings::owner::Strings,
) -> Result<(), Refused> {
    let vars = &gfx.sheet;
    let list = &gfx.fonts.glyph_tables.memory;
    let mut found = Vec::new();
    for car in 0..crate::race::active_cars::count() as u32 {
        let Some(path) =
            crate::race::active_cars::media_path(car, rc2k_core::race::car_media::Slot::Results)
        else {
            continue;
        };
        let before = glyph_count(vars.table.get(), gfx)?;
        gfx.pictures
            .decoder
            .builder_flags
            .set(RUN_LENGTHS | crate::gfx::glyph_builder::ONE_FILE);
        build_glyphs(vars, &path, list, gfx, system, strings)?;
        let after = glyph_count(vars.table.get(), gfx)?;
        if after == before + 1 {
            found.push((car, before));
        } else {
            crate::program_log::log(&format!(
                "car {car}: its results picture holds {} pictures instead of one: the model's is shown",
                after - before
            ));
        }
    }
    gfx.pictures.decoder.builder_flags.set(RUN_LENGTHS);
    crate::gfx::results_glyphs::set(found);
    Ok(())
}
