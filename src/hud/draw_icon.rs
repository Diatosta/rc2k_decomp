//! A square icon of a view's start lights (`Panel::lights`; none while `lit` is -1): its width
//! and drop times the icon scale (rounded into `icon_size`), centred on 0x320 / 2 plus the icon
//! shift, its top the row plus the drop, as tall as wide; texture places 0 / 1; colour white
//! under its alpha; `hud::add_polygon` on four.

use crate::errors::Refused;
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::race::owner_frame::Frame;
use crate::race::panel_store::Lights;

use rc2k_core::hud::icons;

/// The icon of `lights`, `bottom` its row.
pub fn draw_icon(
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
    lights: Lights,
    bottom: u32,
) -> Result<(), Refused> {
    if !icons::shown(lights.lit) {
        return Ok(());
    }
    let scale = hud.block.icon_scale;
    let width = lights.width;
    hud.block.icon_size[0] = icons::scaled(width, scale);
    let drop = lights.drop;
    hud.block.icon_size[1] = icons::scaled(drop, scale);
    let i = icons::icon(
        width,
        lights.alpha,
        drop,
        scale,
        hud.block.icon_shift,
        bottom,
    );
    for (n, u, v, x, y) in icons::corners(&i) {
        {
            let at = &mut pen.vertices.write()[n];
            at.u = u as i32 as f32;
            at.v = v as i32 as f32;
            at.x = x as i32 as f32;
            at.y = y as i32 as f32;
            at.colour = i.colour;
            at.specular = 0;
        }
        // The scratch cell keeps the last value stored.
        hud.block.fistp_scratch = y;
    }
    pen.polygons.scalars.borrow_mut().polygon_vertex_count = 4u32;
    crate::hud::add_polygon::add_polygon(frame, hud, pen)
}
