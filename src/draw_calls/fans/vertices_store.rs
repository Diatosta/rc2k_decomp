//! The polygon vertex buffer: 64 transformed and lit vertices (`Vertex`, 0x20 bytes), one
//! buffer for each drawing part (`scene::scratch_store::PartScratch::vertices`). The polygon about to be
//! drawn stands in its first vertices (`polygon_vertex_count` says how many).

use std::cell::{Ref, RefCell, RefMut};

/// One vertex: a Direct3D transformed and lit vertex.
#[derive(Clone, Copy)]
pub struct Vertex {
    /// The screen x.
    pub x: f32,
    /// The screen y.
    pub y: f32,
    /// The depth.
    pub z: f32,
    /// The reciprocal of the homogeneous w.
    pub rhw: f32,
    /// The colour (ARGB).
    pub colour: u32,
    /// The specular colour (its top byte the fog).
    pub specular: u32,
    /// The texture u.
    pub u: f32,
    /// The texture v.
    pub v: f32,
}

impl Vertex {
    /// The vertex's eight 32-bit words, in the order Direct3D takes them (x, y, z, rhw, colour,
    /// specular, u, v).
    pub fn words(&self) -> crate::draw_calls::fans::Vertex {
        [
            self.x.to_bits(),
            self.y.to_bits(),
            self.z.to_bits(),
            self.rhw.to_bits(),
            self.colour,
            self.specular,
            self.u.to_bits(),
            self.v.to_bits(),
        ]
    }

    /// The vertex from its eight words (the order of `words`).
    #[cfg(test)]
    pub fn from_words(w: crate::draw_calls::fans::Vertex) -> Self {
        Self {
            x: f32::from_bits(w[0]),
            y: f32::from_bits(w[1]),
            z: f32::from_bits(w[2]),
            rhw: f32::from_bits(w[3]),
            colour: w[4],
            specular: w[5],
            u: f32::from_bits(w[6]),
            v: f32::from_bits(w[7]),
        }
    }

    /// A vertex of zeros.
    pub const fn new() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            rhw: 0.0,
            colour: 0,
            specular: 0,
            u: 0.0,
            v: 0.0,
        }
    }
}

/// The vertices of the polygon being drawn: a drawing part's own (`scene::scratch_store::PartScratch`),
/// reached by the one thread that draws the part. The drawing steps share the part by reference, so the
/// vertices sit in a `RefCell`: `read` and `write` borrow them, and no borrow is held across a call that
/// takes the buffer again.
pub struct PolygonVertices {
    /// The 64 vertices (`draw_calls::fans::draw_fan_unclipped`, `scene::draw_polygon`, `effects::`, `hud::`,
    /// `drive::tyre_parts`).
    vertices: RefCell<[Vertex; 64]>,
}

impl PolygonVertices {
    /// The buffer, zeroed as in the image.
    pub const fn new() -> Self {
        Self {
            vertices: RefCell::new([const { Vertex::new() }; 64]),
        }
    }

    /// The vertices, to read.
    pub fn read(&self) -> Ref<'_, [Vertex; 64]> {
        self.vertices.borrow()
    }

    /// The vertices, to write: no other borrow may be held.
    pub fn write(&self) -> RefMut<'_, [Vertex; 64]> {
        self.vertices.borrow_mut()
    }
}

/// The tests' way to the game's thread's buffer (part 0's of the test thread's scene).
#[cfg(test)]
pub struct GameThreadVertices;

#[cfg(test)]
impl core::ops::Deref for GameThreadVertices {
    type Target = PolygonVertices;
    fn deref(&self) -> &PolygonVertices {
        &crate::owners::Owners::the()
            .scene
            .scratch
            .game_scratch()
            .vertices
    }
}

/// The game's thread's buffer, for the tests.
#[cfg(test)]
pub static VERTICES: GameThreadVertices = GameThreadVertices;
