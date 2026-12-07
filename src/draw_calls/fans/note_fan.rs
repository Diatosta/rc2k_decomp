//! Noting a fan: its bounds, its texture's level and its shared render states; and the strips and
//! triangle lists drawn as fans.

use super::noted::{NotedLevel, Pending, note};
use crate::draw_calls::handles::record_at;
use crate::draw_calls::texture_store::MOST;
use crate::draw_calls::texture_store::formats::format_at;
use crate::draw_calls::texture_store::levels::{
    LevelFacts, level_facts, levels_changes, surface_number,
};
use crate::render::TextureNote;
use crate::scene::scratch_store::PartScratch;

/// A triangle strip (`D3DPT_TRIANGLESTRIP`): triangle n of vertices n, n + 1, n + 2, every
/// second one's first two swapped so that all keep the strip's winding (as Direct3D does).
pub fn draw_strip(part: &PartScratch, vertices: &[crate::render::rasteriser::Vertex]) {
    for n in 0..vertices.len().saturating_sub(2) {
        let (a, b, c) = (vertices[n], vertices[n + 1], vertices[n + 2]);
        if n % 2 == 0 {
            draw_fan(part, &[a, b, c]);
        } else {
            draw_fan(part, &[b, a, c]);
        }
    }
}

/// The time noting fans (`draw_fan`), in microseconds: counted only while the debug window is
/// open, so it stays 0 otherwise.
pub static NOTE_MICROS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A fan drawn by drawing part `part` (with its render states and texture).
pub fn draw_fan(part: &PartScratch, vertices: &[crate::render::rasteriser::Vertex]) {
    // Timed only while the debug window is open: a look at the clock for every fan shows in a profile.
    if cfg!(debug_ui) && crate::debug::imgui_sdl::is_open() {
        let noting = std::time::Instant::now();
        note_fan(part, vertices);
        NOTE_MICROS.fetch_add(
            noting.elapsed().as_micros() as u64,
            std::sync::atomic::Ordering::Relaxed,
        );
    } else {
        note_fan(part, vertices);
    }
}

fn note_fan(part: &PartScratch, vertices: &[crate::render::rasteriser::Vertex]) {
    if vertices.len() < 3 {
        return;
    }
    let current: u32 = crate::draw_calls::states::render_cache::texture(part);
    let record = (current < MOST)
        .then(|| record_at(1, current).get())
        .filter(|r| r.format != 0);
    let f = |v: &crate::render::rasteriser::Vertex, n: usize| f32::from_bits(v[n]);
    let mut bounds = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for v in vertices {
        let (x, y) = (f(v, 0), f(v, 1));
        bounds = (
            bounds.0.min(x),
            bounds.1.min(y),
            bounds.2.max(x),
            bounds.3.max(y),
        );
    }
    if !(bounds.0.is_finite()
        && bounds.1.is_finite()
        && bounds.2.is_finite()
        && bounds.3.is_finite())
    {
        bounds = (f32::MIN, f32::MIN, f32::MAX, f32::MAX);
    }
    note(part, |pending| {
        let texture = record.and_then(|record| {
            let level = level_of(pending, surface_number(1, current, 0))?;
            let format = format_at(record.format);
            Some(TextureNote {
                pixels: level.id,
                len: level.len,
                width: record.width as usize,
                height: record.height as usize,
                pitch: level.pitch as usize,
                bytes: format.bytes_per_pixel as usize,
                masks: format.format.masks,
            })
        });
        let states = std::sync::Arc::clone(pending.states.get_or_insert_with(|| {
            pending
                .shared_states
                .of(crate::draw_calls::states::render_cache::all_kept(part))
        }));
        pending.noted.push_fan(vertices, states, texture, bounds);
    });
}

#[cfg(debug_ui)]
/// A fan of the program's own drawn with the picture `texture` (`texture_store::levels::make_picture_level`)
/// and the render states `part` has now with `changes` set over them: the states the game's own
/// drawing goes on with are left as they were.
pub fn draw_picture_fan(
    part: &PartScratch,
    vertices: &[crate::render::rasteriser::Vertex],
    texture: TextureNote,
    changes: &[(u32, u32)],
) {
    if vertices.len() < 3 {
        return;
    }
    let mut words = crate::draw_calls::states::render_cache::all_kept(part);
    for &(state, value) in changes {
        words[state as usize] = value;
    }
    let mut bounds = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for v in vertices {
        let (x, y) = (f32::from_bits(v[0]), f32::from_bits(v[1]));
        bounds = (
            bounds.0.min(x),
            bounds.1.min(y),
            bounds.2.max(x),
            bounds.3.max(y),
        );
    }
    note(part, |pending| {
        let states = pending.shared_states.of(words);
        pending
            .noted
            .push_fan(vertices, states, Some(texture), bounds);
    });
}

/// Surface `surface`'s level, as the last fan with it read it while no level has been made or let
/// go since.
fn level_of(pending: &mut Pending, surface: usize) -> Option<LevelFacts> {
    let changes = levels_changes();
    if let Some(noted) = pending.level
        && noted.surface == surface
        && noted.changes == changes
    {
        return noted.level;
    }
    let (level, changes) = level_facts(surface);
    pending.level = Some(NotedLevel {
        surface,
        changes,
        level,
    });
    level
}

/// An indexed triangle list (Direct3D's `DrawIndexedPrimitive` with type 4, as the scene's
/// batches and the HUD hand it): each three indices (16 bits) one triangle of the
/// vertices, drawn as a fan of three; `vertex(n)` the vertex `n` (below `vertex_count`),
/// `index(k)` the `k`-th index. An index past the vertices ends the list (Direct3D would
/// have refused the call).
pub(super) fn draw_triangles(
    part: &PartScratch,
    vertex_count: u32,
    index_count: u32,
    vertex: impl Fn(u16) -> crate::draw_calls::fans::Vertex,
    index: impl Fn(usize) -> u16,
) {
    for t in 0..(index_count / 3) as usize {
        let corners = [index(3 * t), index(3 * t + 1), index(3 * t + 2)];
        if corners.iter().any(|&n| u32::from(n) >= vertex_count) {
            return;
        }
        draw_fan(part, &corners.map(&vertex));
    }
}

/// `draw_triangles` on a batch's own buffers. A count past them ends the game.
pub(super) fn draw_indexed_bytes(
    part: &PartScratch,
    vertices: &impl crate::memory::session::ByteBuffer,
    vertex_room: usize,
    vertex_count: u32,
    indices: &impl crate::memory::session::ByteBuffer,
    index_room: usize,
    index_count: u32,
) {
    use crate::draw_calls::fans::VERTEX_LEN;
    let past = |what: &str| -> ! {
        crate::fatal::raise::end(what, crate::errors::BadInput("past its batch's buffer"))
    };
    draw_triangles(
        part,
        vertex_count,
        index_count,
        |n| {
            let at = n as usize * VERTEX_LEN;
            if at + VERTEX_LEN > vertex_room {
                past("a vertex")
            }
            std::array::from_fn(|k| vertices.get_u32_at(at + 4 * k))
        },
        |k| {
            if 2 * k + 2 > index_room {
                past("an index")
            }
            u16::from_le_bytes([indices.get_byte(2 * k), indices.get_byte(2 * k + 1)])
        },
    );
}
