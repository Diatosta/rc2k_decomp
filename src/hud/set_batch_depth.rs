//! The four polygon vertices given the HUD's rhw (`HudBlock.rhw`), depth (`HudBlock.depth`) and
//! specular 0.

use crate::draw_calls::fans::vertices_store::PolygonVertices;
use crate::hud::owner::Hud;

use crate::math::x87;

pub(super) fn set_batch_depth(hud: &Hud, buffer: &PolygonVertices) {
    {
        let rhw = x87::loaded(hud.block.rhw);
        let depth = x87::loaded(hud.block.depth);
        for v in buffer.write().iter_mut().take(4) {
            v.rhw = rhw;
            v.specular = 0;
            v.z = depth;
        }
    }
}
