//! A screen quad of the tyre-change screen: the screen rectangle (x,
//! y, w, h, whole numbers) as the four vertices' places, z 0, rhw 1, the given
//! colour, the texture rectangle (`drive::tyre_parts`' `quad_tail`, scaled to the screen), drawn
//! (place 5, the device's DrawPrimitive: a call into the game).

use crate::drive::tyre_parts::*;
use crate::errors::Refused;
use crate::race::viewer_screen_store::QuadScales;
use rc2k_core::drive::tyre_screen::quad_corners;

/// The quad of the screen rectangle `rect` (x, y, width, height) textured from the rectangle `uv`
/// of the texture, in the colour `colour`, drawn on `part`.
pub(crate) fn quad_of(
    uv: [u32; 4],
    rect: [u32; 4],
    colour: u32,
    scales: QuadScales,
    system: &crate::system::owner::System,
    part: &crate::scene::scratch_store::PartScratch,
    spread: Spread,
) -> Result<(), Refused> {
    let buffer = &part.vertices;
    let corners = quad_corners(rect);
    for (vertex, [x, y]) in buffer.write().iter_mut().zip(corners) {
        vertex.x = x;
        vertex.y = y;
    }
    quad_words(buffer, colour);
    quad_tail(buffer, uv, scales, system, spread);
    draw(part)
}
