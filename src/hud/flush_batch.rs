//! Unless the batch holds no indices, drawn by the device (`draw_calls::fans::draw_hud_batch`) and emptied.

pub fn flush_batch(part: &crate::scene::scratch_store::PartScratch, hud: &mut Hud) {
    if !rc2k_core::hud::batch::flush_due(hud.block.index_count) {
        return;
    }
    crate::draw_calls::fans::draw_hud_batch::draw_hud_batch(part, hud);
    hud.block.vertex_count = 0;
    hud.block.index_count = 0;
}
use crate::hud::owner::Hud;
