//! The polygons, strips and triangle lists the game draws: noted per drawing part and handed on
//! to a renderer at a flush.

pub(crate) mod draw_fan;
pub(crate) mod draw_fan_unclipped;
pub(crate) mod draw_hud_batch;
pub(crate) mod draw_marks_windscreen_drops;
pub(crate) mod draw_vertex_strip;
pub(crate) mod note_fan;
pub(crate) mod noted;
mod recorder;
pub(crate) mod vertices_store;

/// A vertex as the game hands it over: x, y, z, 1/w (floats), colour, specular, u, v
/// (floats), as their bits.
pub type Vertex = [u32; 8];
const VERTEX_LEN: usize = 0x20;

/// A vertex in the form the drawing layer takes: the floats turned to their bits here, the
/// one place.
fn wire_vertex(position: [f32; 4], colour: u32, specular: u32, texture: [f32; 2]) -> Vertex {
    [
        position[0].to_bits(),
        position[1].to_bits(),
        position[2].to_bits(),
        position[3].to_bits(),
        colour,
        specular,
        texture[0].to_bits(),
        texture[1].to_bits(),
    ]
}
