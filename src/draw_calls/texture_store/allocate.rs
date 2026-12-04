//! The textures made and released: `gfx::allocate_textures` and `gfx::release_all_textures`.

use super::formats::format_at;
use super::levels::{
    LEVELS_MEMORY, Level, SURFACES, levels_changed, new_level_id, object, surface_number,
};
use super::{LEVELS, MOST};
use crate::draw_calls::fans::noted::flush;
use crate::errors::FatalError;
use crate::gfx::texture_upload::Textures;
use rc2k_core::fatal::Context;

fn fatal(code: u32) -> FatalError {
    FatalError { code, message: "" }
}

/// A size by its number in the card's sizes table (five pairs of a number and the size).
fn size_of(tables: &Textures, code: u32) -> Option<u32> {
    let sizes = &tables.sizes;
    (0..sizes.len() / 2)
        .find(|&n| sizes[2 * n].get() == code)
        .map(|n| sizes[2 * n + 1].get())
}

/// One texture more in a pool: its record made and its levels' memory.
fn make_texture(
    tables: &Textures,
    pool: usize,
    description: u32,
    width: u32,
    height: u32,
    levels: u32,
) -> Result<u32, FatalError> {
    let full = if pool == 0 { 0x80D1_8501 } else { 0x80D1_8601 };
    let pool_vars = tables.pool(pool);
    let number: u32 = pool_vars.count.get();
    if number >= MOST {
        return Err(fatal(full));
    }
    pool_vars.count.set(number + 1);
    let record_cell = &pool_vars.records[number as usize];
    let mut record = record_cell.get();
    record.kind = if pool == 0 { 1 } else { 2 };
    record.width = width;
    record.height = height;
    record.format = description;
    record.levels = levels;
    let bytes = format_at(description).bytes_per_pixel;
    // The drawing reads every texture as 32-bit texels (`render::TEXEL_BYTES`).
    if bytes as usize != crate::render::TEXEL_BYTES {
        crate::fatal::raise::end(
            "a texture's format",
            crate::errors::BadInput("a texture that is not 32-bit"),
        );
    }
    let mut memory = LEVELS_MEMORY.lock().unwrap();
    levels_changed();
    if memory.is_empty() {
        memory.resize_with(SURFACES, || None);
    }
    for level in 0..LEVELS {
        let surface = surface_number(pool, number, level);
        if level < levels {
            let (w, h) = ((width >> level).max(1), (height >> level).max(1));
            if let Some(old) = &memory[surface] {
                crate::render::texture_gone(old.id);
            }
            memory[surface] = Some(Level::new(
                new_level_id(surface),
                surface,
                w * bytes,
                vec![0; (w * h * bytes) as usize],
            ));
            record.surfaces[level as usize] = object(surface);
        } else {
            if let Some(old) = &memory[surface] {
                crate::render::texture_gone(old.id);
            }
            memory[surface] = None;
            record.surfaces[level as usize] = 0;
        }
    }
    if pool == 1 {
        record.holds = u32::MAX;
        record.texture = 1;
        record.handle = number + 1;
    }
    record_cell.set(record);
    Ok(number)
}

fn allocate_textures(
    video: u32,
    system: u32,
    sizes: u32,
    kind: u32,
    mips: u32,
    gfx: &crate::gfx::owner::Gfx,
    draw_calls: &crate::draw_calls::owner::DrawCalls,
) -> Result<(), FatalError> {
    let card = &gfx.card;
    let width = size_of(&card.texture_tables, sizes & 0xFF).ok_or(fatal(0x80A1_8641))?;
    let height = if sizes & 0x1000 != 0 {
        size_of(&card.texture_tables, (sizes >> 8) & 0xFF).ok_or(fatal(0x80A1_8642))?
    } else {
        width
    };
    let description: u32 = card.texture_tables.kind_entry(kind as usize & 0xFF);
    card.texture_tables.alpha_kind.set((kind == 3) as u32);
    let levels = if draw_calls.settings.get().mips.get() == 1 {
        mips
    } else {
        0
    }
    .wrapping_add(1);
    if levels > LEVELS {
        return Err(fatal(0x80A1_8643));
    }
    card.texture_tables
        .first_video
        .set(card.texture_tables.video.count.get());
    card.texture_tables
        .first_system
        .set(card.texture_tables.system.count.get());
    for _ in 0..video {
        make_texture(&card.texture_tables, 1, description, width, height, levels)?;
    }
    let alpha: u32 = card.texture_tables.alpha_kind.get();
    for _ in 0..system {
        let number = make_texture(&card.texture_tables, 0, description, width, height, levels)?;
        card.texture_tables.system.records[number as usize].update(|r| r.keeps_alpha = alpha);
    }
    Ok(())
}

/// `gfx::allocate_textures` for Rust callers: the first new video and system textures' numbers; a
/// failure raises its fatal error (a fatal error that returns leaves the two counts as they were
/// handed in).
pub fn allocate_textures_for(
    video: u32,
    system: u32,
    sizes: u32,
    kind: u32,
    mips: u32,
    gfx: &crate::gfx::owner::Gfx,
    draw_calls: &crate::draw_calls::owner::DrawCalls,
) -> (u32, u32) {
    match allocate_textures_now(video, system, sizes, kind, mips, gfx, draw_calls) {
        Ok(first) => first,
        Err(e) => {
            // What the report shows: the counts as they were at the call.
            let r = Context {
                eax: video,
                ebx: system,
                ecx: sizes,
                edx: kind,
                ebp: mips,
                ..Context::default()
            };
            crate::fatal::raise::refused_in("gfx::allocate_textures", e, &r);
            (video, system)
        }
    }
}

/// `gfx::allocate_textures`: `video` textures more in the video pool and `system` in the
/// system one, of the sizes (`sizes`: the width's number in the low byte, with 0x1000 the
/// height's in the next), pixel kind (`kind`) and, with mipmaps on, `mips` levels more;
/// the first new video and system textures' numbers.
pub fn allocate_textures_now(
    video: u32,
    system: u32,
    sizes: u32,
    kind: u32,
    mips: u32,
    gfx: &crate::gfx::owner::Gfx,
    draw_calls: &crate::draw_calls::owner::DrawCalls,
) -> Result<(u32, u32), FatalError> {
    flush();
    let done = gfx
        .reports
        .silenced(|| allocate_textures(video, system, sizes, kind, mips, gfx, draw_calls));
    done?;
    Ok((
        gfx.card.texture_tables.first_video.get(),
        gfx.card.texture_tables.first_system.get(),
    ))
}

// ---- gfx::release_all_textures ----

/// Every texture of a pool released, and the count 0.
fn release_pool(pool: usize, gfx: &crate::gfx::owner::Gfx) {
    let pool_vars = gfx.card.texture_tables.pool(pool);
    let count: u32 = pool_vars.count.get();
    let mut memory = LEVELS_MEMORY.lock().unwrap();
    levels_changed();
    for number in 0..count.min(MOST) {
        for level in 0..LEVELS {
            if let Some(slot) = memory.get_mut(surface_number(pool, number, level)) {
                if let Some(gone) = slot {
                    crate::render::texture_gone(gone.id);
                }
                *slot = None;
            }
        }
        pool_vars.records[number as usize].update(|record| {
            record.surfaces = [0; 9];
            record.textures = [0; 9];
            record.texture = 0;
            record.material = 0;
            record.kind = 0;
            record.levels = 0;
            record.holds = u32::MAX;
        });
    }
    pool_vars.count.set(0);
}

/// `gfx::release_all_textures`: the drawing noted flushed, both pools emptied (also what
/// `gfx::set_screen_mode` does first).
pub fn release_all_textures(gfx: &crate::gfx::owner::Gfx) {
    flush();
    crate::logfile::write_line::log_text(b"SVM: Release all textures", true, 2);
    release_pool(1, gfx);
    release_pool(0, gfx);
    crate::render::mirror::forget();
}
