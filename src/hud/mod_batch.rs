//! A mod's HUD drawn as the game's own is: the filled shapes (`rc2k_core::programs::hud`, in
//! screen pixels) go into the HUD's batch as solid-colour polygons and are drawn by the same
//! device calls, so the GPU and the software renderer draw them alike. The mod's pieces come after
//! the game's HUD has been drawn and flushed, so no frame of the game depends on them.

use crate::errors::Refused;
use crate::hud::block_store::texture;
use crate::hud::layout_common::{Keep, start_keep};
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::race::owner_frame::Frame;
use rc2k_core::programs::hud::geometry::Fill;
use rc2k_program::draw::Blend;

/// The device's blend states (`rc2k_core::scene::render_states`): the source is its alpha; the
/// destination is what remains of it, or (added) all of it.
const DEST_BLEND_ALPHA: u32 = 6;
const DEST_BLEND_ADD: u32 = 2;

/// The vertex colour of `rgba` (alpha, red, green, blue).
fn colour(rgba: [u8; 4]) -> u32 {
    u32::from(rgba[3]) << 24
        | u32::from(rgba[0]) << 16
        | u32::from(rgba[1]) << 8
        | u32::from(rgba[2])
}

fn set_blend(pen: Pen, hud: &mut Hud, blend: Blend) {
    // What was added to the batch under the other blend is drawn first.
    crate::hud::flush_batch::flush_batch(pen.part, hud);
    let dest = match blend {
        Blend::Alpha => DEST_BLEND_ALPHA,
        Blend::Add => DEST_BLEND_ADD,
    };
    crate::scene::set_render_state::set_render_state(
        pen.part,
        dest,
        rc2k_core::scene::render_states::DEST_BLEND,
    );
}

/// One polygon of three or four corners into the batch.
fn polygon(
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
    corners: &[[f32; 2]],
    rgba: [u8; 4],
    texel: [f32; 2],
) -> Result<(), Refused> {
    crate::hud::set_batch_depth::set_batch_depth(hud, pen.vertices);
    {
        let mut vertices = pen.vertices.write();
        for (n, corner) in corners.iter().enumerate() {
            let at = &mut vertices[n];
            at.x = corner[0];
            at.y = corner[1];
            at.colour = colour(rgba);
            at.u = texel[0];
            at.v = texel[1];
        }
    }
    pen.polygons.scalars.borrow_mut().polygon_vertex_count = corners.len() as u32;
    crate::hud::add_polygon::add_polygon(frame, hud, pen)
}

/// Draws `fills`, in order, over what the HUD has drawn.
pub(crate) fn draw_fills(
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
    fills: &[Fill],
) -> Result<(), Refused> {
    if fills.is_empty() {
        return Ok(());
    }
    // In screen pixels, whole screen: no layout moves them.
    start_keep(hud, Keep::Pixels);
    hud.block.texture = texture::SPRITES;
    hud.block
        .quad
        .set_places([rc2k_core::hud::quads::SOLID_TEXEL; 4]);
    let (a, b) = (hud.block.uv_scale_x, hud.block.uv_scale_y);
    let (solid, _, _) = rc2k_core::hud::quads::quad_vertices(&hud.block.quad.words(), a, b);
    let texel = [solid[0].u, solid[0].v];
    let mut blend = Blend::Alpha;
    let mut result = Ok(());
    for fill in fills {
        if fill.blend != blend {
            blend = fill.blend;
            set_blend(pen, hud, blend);
        }
        result = match fill.points.len() {
            3 | 4 => polygon(frame, hud, pen, &fill.points, fill.colour, texel),
            // A fan of triangles from the first corner.
            _ => fill.points[1..].windows(2).try_for_each(|pair| {
                polygon(
                    frame,
                    hud,
                    pen,
                    &[fill.points[0], pair[0], pair[1]],
                    fill.colour,
                    texel,
                )
            }),
        };
        if result.is_err() {
            break;
        }
    }
    if blend != Blend::Alpha {
        set_blend(pen, hud, Blend::Alpha);
    }
    crate::hud::flush_batch::flush_batch(pen.part, hud);
    result
}
