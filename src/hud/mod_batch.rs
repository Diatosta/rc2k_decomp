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

/// One polygon of three or four corners into the batch, all of one place of the texture.
fn polygon(
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
    corners: &[[f32; 2]],
    rgba: [u8; 4],
    texel: [f32; 2],
) -> Result<(), Refused> {
    let textured: Vec<[f32; 4]> = corners
        .iter()
        .map(|c| [c[0], c[1], texel[0], texel[1]])
        .collect();
    textured_polygon(frame, hud, pen, &textured, rgba)
}

/// One polygon of three or four corners into the batch: each corner the screen's pixel and its
/// place in the batch's texture (u, v).
fn textured_polygon(
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
    corners: &[[f32; 4]],
    rgba: [u8; 4],
) -> Result<(), Refused> {
    crate::hud::set_batch_depth::set_batch_depth(hud, pen.vertices);
    {
        let mut vertices = pen.vertices.write();
        for (n, corner) in corners.iter().enumerate() {
            let at = &mut vertices[n];
            at.x = corner[0];
            at.y = corner[1];
            at.colour = colour(rgba);
            at.u = corner[2];
            at.v = corner[3];
        }
    }
    pen.polygons.scalars.borrow_mut().polygon_vertex_count = corners.len() as u32;
    crate::hud::add_polygon::add_polygon(frame, hud, pen)
}

/// The size in pixels of the game's texture the HUD numbers `texture`, as its record has it; none
/// while the texture is not made.
fn texture_size(pen: Pen, texture: u32) -> Option<(u32, u32)> {
    let kind = rc2k_core::hud::batch::texture_slot(texture).ok()?;
    let slot = pen.scene.textures.kinds.borrow().kind_first_slots[kind];
    if slot >= crate::draw_calls::texture_store::MOST {
        return None;
    }
    let record = crate::draw_calls::handles::record_at(1, slot).get();
    // A record not made yet holds no format and no size.
    (record.format != 0 && record.width != 0 && record.height != 0)
        .then_some((record.width, record.height))
}

/// Draws a part of one of the game's own HUD textures for a mod's piece: `sheet` is the texture's
/// number in the HUD and the picture's rectangle there (left, top, width, height in pixels; a
/// width held as a negative number is read right to left), `picture` where it goes on the screen
/// with the places of the picture's part shown at each corner.
pub(crate) fn draw_game_picture(
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
    sheet: (u32, [u32; 4]),
    picture: &rc2k_core::programs::hud::geometry::Picture,
) -> Result<(), Refused> {
    let (texture, [left, top, width, height]) = sheet;
    let Some(size) = texture_size(pen, texture) else {
        return Ok(());
    };
    // The picture's own rectangle in its sheet, and in it the part the piece shows.
    let (across, down) = (width as i32 as f32, height as f32);
    let part = picture.part.unwrap_or(rc2k_program::draw::RectF {
        x: 0.0,
        y: 0.0,
        w: across.abs(),
        h: down,
    });
    let way = across.signum();
    let corners: Vec<[f32; 4]> = picture
        .corners
        .iter()
        .map(|c| {
            [
                c[0],
                c[1],
                (left as f32 + way * (part.x + c[2] * part.w)) / size.0 as f32,
                (top as f32 + part.y + c[3] * part.h) / size.1 as f32,
            ]
        })
        .collect();
    start_keep(hud, Keep::Pixels);
    hud.block.texture = texture;
    if picture.blend != Blend::Alpha {
        set_blend(pen, hud, picture.blend);
    }
    let result = match corners.len() {
        3 | 4 => textured_polygon(frame, hud, pen, &corners, picture.colour),
        // A fan of triangles from the first corner.
        _ => corners[1..].windows(2).try_for_each(|pair| {
            textured_polygon(
                frame,
                hud,
                pen,
                &[corners[0], pair[0], pair[1]],
                picture.colour,
            )
        }),
    };
    if picture.blend != Blend::Alpha {
        set_blend(pen, hud, Blend::Alpha);
    }
    crate::hud::flush_batch::flush_batch(pen.part, hud);
    result
}

/// Lays a picture of the program's own (`texture_store::levels::make_picture_level`, noted as
/// `note`) on the screen for a mod's piece, as a fan: each corner the screen's pixel and its place
/// in the picture (shares of its width and height). What the batch holds is under the picture and
/// is drawn first.
pub(crate) fn draw_picture_fan(
    hud: &mut Hud,
    pen: Pen,
    note: crate::render::TextureNote,
    corners: &[[f32; 4]],
    rgba: [u8; 4],
    blend: Blend,
) {
    crate::hud::flush_batch::flush_batch(pen.part, hud);
    let colour = colour(rgba);
    let vertices: Vec<crate::render::rasteriser::Vertex> = corners
        .iter()
        .map(|c| {
            [
                c[0].to_bits(),
                c[1].to_bits(),
                hud.block.depth.to_bits(),
                hud.block.rhw.to_bits(),
                colour,
                0,
                c[2].to_bits(),
                c[3].to_bits(),
            ]
        })
        .collect();
    let changes: &[(u32, u32)] = match blend {
        Blend::Alpha => &[(
            rc2k_core::scene::render_states::DEST_BLEND,
            DEST_BLEND_ALPHA,
        )],
        Blend::Add => &[(rc2k_core::scene::render_states::DEST_BLEND, DEST_BLEND_ADD)],
    };
    crate::draw_calls::fans::note_fan::draw_picture_fan(pen.part, &vertices, note, changes);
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
