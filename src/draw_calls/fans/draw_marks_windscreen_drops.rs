//! `draw_calls::fans::draw_marks_windscreen_drops`: draws the marks' windscreen drops, an indexed list of
//! triangles of transformed and lit vertices with no flags. The vertices are at
//! `WindscreenDrops.records` (six per drop), the indices (16 bits) in the drops' fan table (twelve
//! per drop). The rasteriser draws each triangle (`draw_calls::fans::note_fan::draw_triangles`); the result is 0.

/// Draws the first `drops` drops of the windscreen drops' batch.
pub fn draw_marks_windscreen_drops(
    part: &crate::scene::scratch_store::PartScratch,
    gfx: &crate::gfx::owner::Gfx,
    drops: u32,
) {
    let card = &gfx.card;
    use crate::gfx::windscreen_drop_batch::{
        FANS_LEN, INDICES_PER_DROP, RECORDS_LEN, VERTICES_PER_DROP,
    };
    crate::draw_calls::fans::note_fan::draw_indexed_bytes(
        part,
        &card.windscreen_drop_batch.records,
        RECORDS_LEN,
        drops.wrapping_mul(VERTICES_PER_DROP),
        &card.windscreen_drop_batch.fans,
        FANS_LEN,
        drops.wrapping_mul(INDICES_PER_DROP),
    );
}
