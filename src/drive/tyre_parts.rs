//! The tyre-change screen's drawing: `drive::tyre_change_screen`, `drive::tyre_screen`,
//! `drive::tyre_screen_parts`, `drive::tyre_turned_quad`, `drive::tyre_quad`. This file: the
//! places, the quads' shared steps and the tests' frame.

use crate::draw_calls::fans::vertices_store::{PolygonVertices, Vertex};
use crate::errors::Refused;
use std::cell::Cell;

use crate::math::x87_float::{int, ld, st, stf};
use crate::race::viewer_screen_store::QuadScales;
pub use rc2k_core::hud::anchor::Spread;

/// `draw_calls::states::set_texture` on `part`.
pub fn set_texture(part: &crate::scene::scratch_store::PartScratch, texture: u32) {
    crate::draw_calls::states::set_texture::set_texture(part, texture);
}

/// `draw_calls::states::set_render_state` on `part`.
pub fn set_render_state(part: &crate::scene::scratch_store::PartScratch, value: u32, state: u32) {
    crate::draw_calls::states::set_render_state::set_render_state(part, value, state);
}

/// The quads' fixed words: z 0, rhw 1.0, the colour, the specular 0.
pub(super) fn quad_words(buffer: &PolygonVertices, colour: u32) {
    for v in buffer.write().iter_mut().take(4) {
        v.z = 0.0;
        v.rhw = 1.0;
        v.colour = colour;
        v.specular = 0;
    }
}

/// The quads' shared tail: the texture places from the rectangle `uv` (x, y, w, h, whole
/// numbers) times the texel scale, and the corners scaled to the screen (width and
/// height times the two reciprocal scales, through the machine's scratch float).
pub(super) fn quad_tail(
    buffer: &PolygonVertices,
    uv: [u32; 4],
    scales: QuadScales,
    system: &crate::system::owner::System,
    spread: Spread,
) {
    let session = &system.session;
    quad_tail_math_in(
        scales,
        uv,
        &mut buffer.write()[..4],
        [
            session.screen.copied().width,
            session.screen.copied().height,
        ],
        &system.machine().scratch,
        spread,
    );
}

/// The tail's arithmetic: `rect` the texture rectangle (x, y, width, height, whole numbers),
/// `vertices` the four corners (left top, right top, left bottom, right bottom), `screen` the
/// screen size (whole numbers), `scratch` the float the screen scales pass through (stored as
/// a single).
fn quad_tail_math_in(
    scales: QuadScales,
    rect: [u32; 4],
    vertices: &mut [Vertex],
    screen: [u32; 2],
    scratch: &Cell<u32>,
    spread: Spread,
) {
    let [x, y, width, height] = rect.map(|n| int(n as i32));
    let texel = ld(scales.texel);
    let (left, right) = (x * texel, (x + width) * texel);
    let (top, bottom) = (y * texel, (y + height) * texel);
    for (corner, vertex) in vertices[..4].iter_mut().enumerate() {
        let at_right = corner % 2 == 1;
        let at_bottom = corner >= 2;
        vertex.u = stf(if at_right { right } else { left });
        vertex.v = stf(if at_bottom { bottom } else { top });
    }
    scratch.set(st(int(screen[0] as i32) * ld(scales.reciprocal_width)));
    if spread != Spread::Fill && rc2k_core::hud::anchor::is_wide(screen[0], screen[1]) {
        // A screen wider than 4:3: the quad keeps its shape and lies by its spread.
        let xs = vertices[..4].iter().map(|v| f64::from(v.x));
        let (left, right) = xs.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        let (factor, shift) = spread.across_quad(screen[0], screen[1], left, right);
        for vertex in &mut vertices[..4] {
            vertex.x = (f64::from(vertex.x) * factor + shift) as f32;
        }
    } else {
        for vertex in &mut vertices[..4] {
            vertex.x = stf(ld(vertex.x) * ld(scratch.get()));
        }
    }
    scratch.set(st(int(screen[1] as i32) * ld(scales.reciprocal_height)));
    for vertex in &mut vertices[..4] {
        vertex.y = stf(ld(vertex.y) * ld(scratch.get()));
    }
}

/// The tail's arithmetic on the game's scales (the tests').
#[cfg(test)]
fn quad_tail_math(rect: [u32; 4], vertices: &mut [Vertex], screen: [u32; 2], scratch: &Cell<u32>) {
    quad_tail_math_in(
        crate::test_support::own::race()
            .viewer_panel()
            .quad_scales(),
        rect,
        vertices,
        screen,
        scratch,
        Spread::Fill,
    );
}

/// The draw (`draw_calls::fans::draw_vertex_strip`) of 4 vertices.
pub fn draw(part: &crate::scene::scratch_store::PartScratch) -> Result<(), Refused> {
    crate::draw_calls::fans::draw_vertex_strip::draw_vertex_strip(
        part,
        &part.vertices.read()[..],
        4,
    )?;
    Ok(())
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    #[test]
    fn quad_tail_matches_the_assembly() {
        let blocks = vec![Block {
            name: "quad_tail",
            operands: vec![
                Operand::Buffer {
                    reads: &[(0, In::I), (4, In::I), (8, In::I), (0xC, In::I)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[
                        (0, In::F),
                        (0x20, In::F),
                        (0x40, In::F),
                        (0x60, In::F),
                        (4, In::F),
                        (0x24, In::F),
                        (0x44, In::F),
                        (0x64, In::F),
                    ],
                    writes: &[
                        (0, Out::F),
                        (0x20, Out::F),
                        (0x40, Out::F),
                        (0x60, Out::F),
                        (4, Out::F),
                        (0x24, Out::F),
                        (0x44, Out::F),
                        (0x64, Out::F),
                        (0x18, Out::F),
                        (0x58, Out::F),
                        (0x38, Out::F),
                        (0x78, Out::F),
                        (0x1C, Out::F),
                        (0x3C, Out::F),
                        (0x5C, Out::F),
                        (0x7C, Out::F),
                    ],
                },
                Operand::Buffer {
                    reads: &[(0, In::I), (4, In::I)],
                    writes: &[],
                },
                Operand::Buffer {
                    reads: &[],
                    writes: &[(0, Out::F)],
                },
                Operand::RaceBlock {
                    reads: &[(0x1C2C64, In::F), (0x1C2C68, In::F), (0x1C2C6C, In::F)],
                    writes: &[],
                },
            ],
            ulps: 0,
            plain: |a| {
                let words = crate::test_support::vectors::block_vectors::at(a[1]).cast::<u32>();
                // SAFETY: the buffers are the operands' (a rectangle's four dwords, four
                // vertices of eight dwords, the screen's two, the scratch dword), lent and aligned.
                let (rect, mut verts, screen, scratch) = unsafe {
                    (
                        *(crate::test_support::vectors::block_vectors::at(a[0]) as *const [u32; 4]),
                        std::array::from_fn::<Vertex, 4, _>(|k| {
                            Vertex::from_words(std::array::from_fn(|w| words.add(8 * k + w).read()))
                        }),
                        *(crate::test_support::vectors::block_vectors::at(a[2]) as *const [u32; 2]),
                        &*(crate::test_support::vectors::block_vectors::at(a[3])
                            as *const Cell<u32>),
                    )
                };
                quad_tail_math(rect, &mut verts, screen, scratch);
                for (k, vertex) in verts.iter().enumerate() {
                    for (w, word) in vertex.words().into_iter().enumerate() {
                        // SAFETY: as above; the operand's vertices are written.
                        unsafe { words.add(8 * k + w).write(word) };
                    }
                }
            },
        }];
        sparse("drive.tyre_parts", &blocks, 1500, 205);
    }
}
