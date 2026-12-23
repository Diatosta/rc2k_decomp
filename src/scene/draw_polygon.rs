//! `scene::draw_polygon`: shades one polygon and draws it, in one or two passes by its
//! material.
//!
//! The polygon is `polygon_vertex_count` entries of the work table (0x44 bytes each), picked
//! through the entry list. An entry: `record` the projected vertex (its screen x and y
//! and depth), `u`, `v` and `u2`, `v2` two pairs of texture coordinates, `light` the vertex's
//! light as a colour, `fog` and `amount` two bytes (fog or alpha by the pass), and then two
//! pairs of colour and specular that this function fills.
//!
//! What it does, in order:
//! 1. While the sun's `on_screen` switch is set and the polygon has three vertices or more,
//!    tests whether the sun's hit point lies inside it (each edge by a 64-bit cross product of
//!    whole numbers) and clears the switch if it does.
//! 2. Keeps the two material switches and the mode, put back at the end.
//! 3. With `view_mirrored` set: the list's entries after the first are reversed, and after 4
//!    every x is mirrored.
//! 4. The positions into the vertex buffer: x and y plus an offset, the depth times a factor,
//!    and 1/w as 0.01 / that.
//! 5. With `faded` set: a first pass in a colour faded from `fade_from` towards 0x10 by each
//!    entry's `fog` byte (`gfx::fade_colour`), with texture 0xC0.
//! 6. The pass or two of the polygon mode (0, 2 .. 6, 8, 9, 0xA; anything else draws nothing):
//!    the entries' colours (`Shade`), which texture and coordinates, five or six render
//!    states, `scene::submit_polygon`. `passes` has the table. Modes 3, 4 and 5 fall back to 2,
//!    and to 8, 9 and 0xA, when one of the two material switches is 0; mode 3 first lets
//!    `clear_a_switch` clear a switch by the entries' `amount` bytes.
//!
//! The x87's arithmetic is used with its own rounding. Refuses a polygon of no
//! vertices or of more than 256, a list entry past the work table and an entry without its
//! vertex.

use crate::draw_calls::fans::vertices_store::PolygonVertices;
use crate::draw_calls::texture_store::NO_TEXTURE;
use crate::errors::BadInput;
use crate::math::x87;
use crate::math::x87_float;
use crate::scene::polygon_store::PolygonEntry;
use crate::scene::polygon_work_store::Kept;
use crate::scene::submit_polygon::{self, submit_polygon};
use rc2k_core::scene::polygon_mode::{FADE_PASS_WORD, PolygonMode};
use rc2k_core::scene::textures::Page;

// ---- game data ----

pub const ENTRIES: u32 = 0x80;
/// The 1/w of every vertex of an orthographic view.
const ORTHOGRAPHIC_RHW: f32 = 0.02;
pub const MOST: u32 = 0x100;
const FADE_TEXTURE: u32 = 0xC0;

// ---- what the modes do ----

/// How the entries' colours are filled before a mode's passes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shade {
    /// The first colour the material's colour, the first specular nothing.
    Plain,
    /// The first colour the material's colour with its alpha, the first specular nothing.
    WithAlpha,
    /// The first colour the light times the colour, the first specular the `fog` byte as its alpha.
    Lit,
    /// `Lit`, and the second colour a grey of the two bytes' product, the second specular opaque
    /// black.
    LitAndGrey,
    /// `Lit`, and the second colour the first colour with the `amount` byte as its alpha, the
    /// second specular as the first (`true`) or opaque black.
    LitAndSecond(bool),
}

/// Which of the two textures and sets of coordinates and colours a pass takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Set {
    A,
    B,
}

/// One pass: the mode stored while its texture is looked up (if another than the
/// mode's own), the set, render state 0x0E cleared around it, the states set before
/// it, and those after it.
struct Pass {
    as_mode: Option<PolygonMode>,
    set: Set,
    no_depth: bool,
    states: &'static [(u32, u32)],
    after: &'static [(u32, u32)],
}

const BLENDED: &[(u32, u32)] = &[(0x15, 4), (0x1C, 1), (0x13, 5), (0x14, 6), (0x1B, 1)];
const ADDED: &[(u32, u32)] = &[(0x15, 4), (0x1C, 1), (0x13, 5), (0x14, 2), (0x1B, 1)];
const GLOSS: &[(u32, u32)] = &[(0x15, 2), (0x13, 1), (0x14, 4), (0x1C, 0), (0x1B, 1)];

const fn pass(set: Set, states: &'static [(u32, u32)]) -> Pass {
    Pass {
        as_mode: None,
        set,
        no_depth: false,
        states,
        after: &[],
    }
}

/// The shading and the passes of a mode, once its fallbacks are taken.
fn passes(mode: PolygonMode) -> (Shade, smallvec::SmallVec<[Pass; 2]>) {
    let first_of_two = |mode: PolygonMode| Pass {
        as_mode: Some(mode),
        ..pass(Set::A, BLENDED)
    };
    let second = |states| Pass {
        no_depth: true,
        ..pass(Set::B, states)
    };
    match mode {
        PolygonMode::Plain => (
            Shade::Plain,
            smallvec::smallvec![Pass {
                states: &[(0x15, 2), (0x1B, 0), (0x1C, 0), (0x0F, 0)],
                after: &[(0x0F, 1)],
                ..pass(Set::A, &[])
            }],
        ),
        PolygonMode::Lit => (Shade::Lit, smallvec::smallvec![pass(Set::A, BLENDED)]),
        PolygonMode::Blended => (
            Shade::LitAndSecond(true),
            smallvec::smallvec![first_of_two(PolygonMode::Lit), second(BLENDED)],
        ),
        PolygonMode::Added => (
            Shade::LitAndSecond(false),
            smallvec::smallvec![first_of_two(PolygonMode::Lit), second(ADDED)],
        ),
        PolygonMode::Glossed => (
            Shade::LitAndGrey,
            smallvec::smallvec![first_of_two(PolygonMode::Lit), pass(Set::B, GLOSS)],
        ),
        PolygonMode::Translucent => (
            Shade::WithAlpha,
            smallvec::smallvec![pass(
                Set::A,
                &[(0x15, 4), (0x1B, 1), (0x13, 5), (0x14, 6), (0x1C, 0)],
            )],
        ),
        PolygonMode::BlendedAlone => (
            Shade::LitAndSecond(true),
            smallvec::smallvec![pass(Set::B, BLENDED)],
        ),
        PolygonMode::AddedAlone => (
            Shade::LitAndSecond(false),
            smallvec::smallvec![pass(Set::B, ADDED)],
        ),
        PolygonMode::GlossedAlone => (
            Shade::LitAndGrey,
            smallvec::smallvec![Pass {
                after: BLENDED,
                ..pass(Set::B, GLOSS)
            }],
        ),
    }
}

/// What the function asks of the code around it.
pub trait Outside: submit_polygon::Outside {
    /// `draw_calls::states::set_render_state`.
    fn state(&mut self, state: u32, value: u32);
}

/// An entry of the polygon: its number in the work table and the entry.
type Listed<'w> = (u32, &'w PolygonEntry);

/// The three low bytes of `a` each times the same byte of `b`, over 256.
fn times(a: u32, b: u32) -> u32 {
    [0, 8, 16].into_iter().fold(0, |out, at| {
        out | (((a >> at & 0xFF) * (b >> at & 0xFF)) >> 8) << at
    })
}

/// `gfx::fade_colour`: the three low bytes of `from` each moved towards the same byte of
/// `to` by `by` over 256, held to a byte; the top byte is `from`'s.
fn faded(from: u32, to: u32, by: u32) -> u32 {
    [0, 8, 16].into_iter().fold(from, |out, at| {
        let (a, b) = ((from >> at & 0xFF) as i32, (to >> at & 0xFF) as i32);
        let moved = ((b - a).wrapping_mul(by as i32) >> 8) + a;
        out & !(0xFF << at) | (moved.clamp(0, 0xFF) as u32) << at
    })
}

/// A polygon's entries, each with its number in the work table.
type Numbered<'w> = smallvec::SmallVec<[Listed<'w>; 32]>;

/// The polygon's entries, in the list's order, pushed on `entries` (empty): the caller's list,
/// as with `polygon::list_into`.
fn list_numbered_into<'w>(
    polygon_work: &'w crate::scene::polygon_store::PolygonWork,
    count: u32,
    entries: &mut Numbered<'w>,
) -> Result<(), BadInput> {
    for n in 0..count as usize {
        let number: u32 = crate::scene::polygon::list_cell(polygon_work, n).get();
        if number >= ENTRIES {
            return Err(BadInput("a list entry past the work table"));
        }
        let entry = crate::scene::polygon::entry(polygon_work, number as usize)?;
        if !entry.has_record() {
            return Err(BadInput("an entry without its vertex"));
        }
        entries.push((number, entry));
    }
    Ok(())
}

/// The sun's hit test.
fn hit_test(
    part: &crate::scene::scratch_store::PartScratch,
    quad: &crate::scene::polygon_work_store::QuadSlot,
    sun: &crate::scene::polygon_work_store::ViewSun,
    entries: &[Listed],
) {
    let (on_screen, hit) = {
        let sun = sun.borrow();
        (sun.on_screen, sun.hit)
    };
    if !on_screen {
        return;
    }
    let point = hit.map(|v| v as i32);
    if entries.len() < 3 {
        return;
    }
    for n in 0..entries.len() {
        let corner = |(_, entry): Listed| {
            let vertex = entry.record.get();
            [
                x87::to_int(crate::scene::point_records::vertex(
                    part, quad, vertex, 0x0C,
                )),
                x87::to_int(crate::scene::point_records::vertex(
                    part, quad, vertex, 0x1C,
                )),
            ]
        };
        let (from, to) = (corner(entries[n]), corner(entries[(n + 1) % entries.len()]));
        let along = point[1].wrapping_sub(from[1]) as i64 * to[0].wrapping_sub(from[0]) as i64;
        let across = point[0].wrapping_sub(from[0]) as i64 * to[1].wrapping_sub(from[1]) as i64;
        // Not on the inner side of this edge: the switch stays.
        if across.wrapping_sub(along) >= 0 {
            return;
        }
    }
    sun.borrow_mut().on_screen = false;
}

/// The positions into the vertex buffer, mirrored for a mirrored view.
fn place(
    part: &crate::scene::scratch_store::PartScratch,
    quad: &crate::scene::polygon_work_store::QuadSlot,
    entries: &[Listed],
    mirrored: bool,
    window: &crate::scene::view_window::ViewWindow,
) {
    x87_float::at_rounding!(|r| place_with(r, part, quad, entries, mirrored, window));
}

/// `place` at the rounding `r`.
fn place_with<R: x87_float::Rounds>(
    r: R,
    part: &crate::scene::scratch_store::PartScratch,
    quad: &crate::scene::polygon_work_store::QuadSlot,
    entries: &[Listed],
    mirrored: bool,
    window: &crate::scene::view_window::ViewWindow,
) {
    let buffer = &part.vertices;
    let (x_offset, y_offset) = (
        window.borrow().view_offset_float[0],
        window.borrow().view_offset_float[1],
    );
    let depth_factor = window.borrow().one_over_farthest;
    let mirror_at = window.borrow().view_centre[0];
    let orthographic = window.borrow().ortho_divisor > 0.0;
    for (n, &(_, entry)) in entries.iter().enumerate() {
        let vertex = entry.record.get();
        let field = |offset: u32| crate::scene::point_records::vertex(part, quad, vertex, offset);
        let mut x = x87::add_with(r, field(0x0C), x_offset);
        let depth = x87::mul_with(r, field(0x18), depth_factor);
        let y = x87::add_with(r, field(0x1C), y_offset);
        // An orthographic view has the same scale at every depth: the textures are not
        // foreshortened (a constant 1/w).
        let rhw = if orthographic {
            ORTHOGRAPHIC_RHW
        } else {
            x87::reciprocal_times_with(r, depth, crate::race::overlay_store::W_FACTOR)
        };
        if mirrored && entries.len() > 2 {
            x = x87::mirrored_with(r, x, mirror_at, x_offset);
        }
        // The polygon has at most as many vertices as the buffer: checked.
        let out = &mut buffer.write()[n];
        out.y = y;
        out.z = depth;
        out.rhw = rhw;
        out.x = x;
    }
}

/// A set's texture coordinates, colour and specular into the buffer.
fn copy_set(buffer: &PolygonVertices, entries: &[Listed], set: Set) {
    let (uv, colour) = match set {
        Set::A => (0x08, 0x24),
        Set::B => (0x10, 0x2C),
    };
    for (n, &(_, entry)) in entries.iter().enumerate() {
        let out = &mut buffer.write()[n];
        out.u = x87::loaded(entry.word(uv));
        out.v = x87::loaded(entry.word(uv + 4));
        out.colour = entry.word(colour);
        out.specular = entry.word(colour + 4);
    }
}

/// `scene::choose_texture` with `scene::look_up_texture`: the texture filter's state, and the
/// polygon's texture from the number in `texture_page`.
fn choose_texture(
    poly: &crate::scene::polygon_work_store::PolygonWork,
    outside: &mut dyn Outside,
    reads: &crate::scene::workers::DrawReads<'_>,
) {
    let smooth = poly.scalars.borrow().filter.smooth;
    outside.state(3, if smooth { 3 } else { 1 });
    let number: u32 = poly.scalars.borrow().texture_page;
    let loaded: u32 = reads.place_slots.video_textures();
    let texture = match Page::of(number) {
        Page::Nothing => None,
        Page::Place(place) if place < Page::PLACES => reads.place_slots.place_slot(place as usize),
        Page::Place(_) => None,
        Page::Kind(kind) => {
            (kind < Page::KINDS).then(|| reads.kind_textures.first_slot(kind as usize))
        }
    };
    let texture = texture.filter(|&texture: &u32| texture < loaded);
    poly.scalars.borrow_mut().polygon_texture = texture.unwrap_or(NO_TEXTURE);
}

/// The place the picture of the pass's texture wraps in, when it has one of its own: the window the
/// face's coordinates were made with, while the texture word is still the face's.
fn pass_window(
    poly: &crate::scene::polygon_work_store::PolygonWork,
    set: Set,
) -> Option<rc2k_core::race::faces::Window> {
    let scalars = poly.scalars.borrow();
    let index = match set {
        Set::A => 0,
        Set::B => 1,
    };
    scalars.texture_windows[index]
        .filter(|&(texture, _)| texture == scalars.polygon_textures[index])
        .map(|(_, window)| window)
}

/// The draw's texture window states set to `window` (`None`: the whole page repeats).
fn set_window(outside: &mut dyn Outside, window: Option<rc2k_core::race::faces::Window>) {
    let words = window.map_or([0; 4], |window| window.0);
    for (state, word) in rc2k_core::scene::render_states::TEXTURE_WINDOW
        .into_iter()
        .zip(words)
    {
        outside.state(state, word);
    }
}

/// Clears a switch by what the entries' `amount` bytes hold.
fn clear_a_switch(
    tables: crate::scene::polygon_store::PolygonTablesRef,
    poly: &crate::scene::polygon_work_store::PolygonWork,
    face: &crate::race::face_work::FaceWork,
    entries: &[Listed],
) -> Result<(), BadInput> {
    let sides = poly.scalars.borrow().polygon_sides;
    if !sides.first || !sides.second {
        return Ok(());
    }
    let bytes = entries.iter().map(|&(_, entry)| entry.amount.get());
    let (all, any) = bytes.fold((0xFFu8, 0u8), |(all, any), b| (all & b, any | b));
    if all == 0xFF {
        let texture_b = face.borrow().texture_b as usize;
        let word = tables
            .read(|t| t.texture_info(texture_b).map(|info| info.words[0xB]))
            .ok_or(BadInput("a texture past the records"))?;
        // the third byte of the record's word 0xB
        if word.to_le_bytes()[2] == 0 {
            poly.scalars.borrow_mut().polygon_sides.first = false;
        }
    } else if any == 0 {
        poly.scalars.borrow_mut().polygon_sides.second = false;
    }
    Ok(())
}

fn shade(
    poly: &crate::scene::polygon_work_store::PolygonWork,
    draw: &crate::scene::draw_store::SceneDraw,
    entries: &[Listed],
    how: Shade,
) {
    let colour: u32 = poly.scalars.borrow().polygon_colour;
    for &(_, entry) in entries {
        let (fog, other) = (entry.fog.get() as u32, entry.amount.get() as u32);
        let put = |offset: usize, value: u32| entry.set_word(offset, value);
        match how {
            Shade::Plain => {
                put(0x24, colour);
                put(0x28, 0);
                continue;
            }
            Shade::WithAlpha => {
                put(0x24, draw.polygon_alpha << 24 | colour);
                put(0x28, 0);
                continue;
            }
            _ => {}
        }
        let lit = times(entry.light.get(), colour) | 0xFF00_0000;
        put(0x24, lit);
        put(0x28, fog << 24);
        match how {
            Shade::LitAndGrey => {
                put(0x2C, ((other * fog) >> 8) * 0x01_0101);
                put(0x30, 0xFF00_0000);
            }
            Shade::LitAndSecond(fogged) => {
                put(0x2C, lit & rc2k_core::scene::lamps::RGB_MASK | other << 24);
                put(0x30, if fogged { fog << 24 } else { 0xFF00_0000 });
            }
            _ => {}
        }
    }
}

pub fn draw_polygon(
    poly: &crate::scene::polygon_work_store::PolygonWork,
    part: &crate::scene::scratch_store::PartScratch,
    face: &crate::race::face_work::FaceWork,
    outside: &mut dyn Outside,
    reads: &crate::scene::workers::DrawReads<'_>,
    screen: &crate::memory::session::Screen,
) -> Result<(), BadInput> {
    let count: u32 = poly.scalars.borrow().polygon_vertex_count;
    if count == 0 || count > MOST {
        return Err(BadInput("a polygon of no vertices, or of too many"));
    }
    let buffer = &part.vertices;
    if count as usize > buffer.read().len() {
        return Err(BadInput(
            "a polygon of more vertices than the vertex buffer holds",
        ));
    }
    let mut entries = Numbered::new();
    list_numbered_into(&part.polygon, count, &mut entries)?;
    // Nothing has been written up to here.
    hit_test(part, &poly.quads, &poly.sun, &entries);
    let kept = Kept {
        sides: poly.scalars.borrow().polygon_sides,
        mode: face.borrow().polygon_mode,
    };
    poly.scalars.borrow_mut().polygon_kept = kept;
    let mirrored = poly.scalars.borrow().view_mirrored;
    if mirrored && count > 2 {
        // The list's entries after the first, turned round.
        entries[1..].reverse();
        for (n, &(number, _)) in entries.iter().enumerate().skip(1) {
            crate::scene::polygon::list_cell(&part.polygon, n).set(number);
        }
    }
    place(part, &poly.quads, &entries, mirrored, &poly.window);

    if face.borrow().faded {
        let (mode, texture): (u32, u32) = (
            face.borrow().polygon_mode,
            poly.scalars.borrow().texture_page,
        );
        // The faded first pass: each vertex fades by its own fog byte.
        let (from, alpha): (u32, u32) = (poly.scalars.borrow().fade_from, face.borrow().fade_alpha);
        let uv = crate::race::vars_store::FADE_UV;
        for (n, &(_, entry)) in entries.iter().enumerate() {
            let out = &mut buffer.write()[n];
            let by = entry.fog.get() as u32;
            out.colour = faded(from, 0x10, by) & rc2k_core::scene::lamps::RGB_MASK | alpha << 24;
            out.specular = 0xFF00_0000;
            out.u = f32::from_bits(uv[0]);
            out.v = f32::from_bits(uv[1]);
        }
        poly.scalars.borrow_mut().texture_page = FADE_TEXTURE;
        face.borrow_mut().polygon_mode = FADE_PASS_WORD;
        choose_texture(poly, outside, reads);
        for (state, value) in [(0x15, 4), (0x13, 5), (0x14, 6), (0x1B, 1), (0x1C, 0)] {
            outside.state(state, value);
        }
        submit_polygon(
            poly,
            buffer,
            outside,
            reads.object_tables.d3d_drawing_on() != 0,
            screen,
        );
        poly.scalars.borrow_mut().texture_page = texture;
        face.borrow_mut().polygon_mode = mode;
    }

    // The mode, with its fallbacks.
    let mut mode_word: u32 = face.borrow().polygon_mode;
    let mut mode = PolygonMode::from_word(mode_word);
    if mode == Some(PolygonMode::Blended) {
        clear_a_switch(reads.polygon_tables, poly, face, &entries)?;
    }
    let sides = poly.scalars.borrow().polygon_sides;
    if let Some(fallback) =
        mode.and_then(|mode| mode.without_missing_texture(sides.first, sides.second))
    {
        mode = Some(fallback);
        mode_word = fallback.word();
        face.borrow_mut().polygon_mode = mode_word;
    }
    if let Some((how, passes)) = mode.map(passes) {
        shade(poly, &reads.scene_draw, &entries, how);
        for pass in passes {
            {
                let mut scalars = poly.scalars.borrow_mut();
                let (texture, smooth) = match pass.set {
                    Set::A => (scalars.polygon_textures[0], scalars.filter.first_plain),
                    Set::B => (scalars.polygon_textures[1], scalars.filter.second_plain),
                };
                scalars.texture_page = texture;
                scalars.filter.smooth = smooth;
            }
            copy_set(buffer, &entries, pass.set);
            if let Some(as_mode) = pass.as_mode {
                face.borrow_mut().polygon_mode = as_mode.word();
            }
            if pass.no_depth {
                outside.state(0x0E, 0);
            }
            choose_texture(poly, outside, reads);
            for &(state, value) in pass.states {
                outside.state(state, value);
            }
            let window = pass_window(poly, pass.set);
            if window.is_some() {
                set_window(outside, window);
            }
            submit_polygon(
                poly,
                buffer,
                outside,
                reads.object_tables.d3d_drawing_on() != 0,
                screen,
            );
            if window.is_some() {
                set_window(outside, None);
            }
            if pass.as_mode.is_some() {
                face.borrow_mut().polygon_mode = mode_word;
            }
            if pass.no_depth {
                outside.state(0x0E, 1);
            }
            for &(state, value) in pass.after {
                outside.state(state, value);
            }
        }
    }
    // The switches and the mode as they were.
    poly.scalars.borrow_mut().polygon_sides = kept.sides;
    face.borrow_mut().polygon_mode = kept.mode;
    Ok(())
}

/// The game's Direct3D layer and log, for drawing part `.0` and its view `.1`.
pub struct Game<'a>(
    pub &'a crate::scene::scratch_store::PartScratch,
    pub &'a crate::race::view_scratch::ViewScratch,
);

impl submit_polygon::Outside for Game<'_> {
    fn texture(&self) -> u32 {
        submit_polygon::Game(self.0, self.1).texture()
    }
    fn set_texture(&mut self, texture: u32) {
        submit_polygon::Game(self.0, self.1).set_texture(texture);
    }
    fn draw_fan(&mut self, vertices: &[crate::draw_calls::fans::Vertex]) {
        submit_polygon::Game(self.0, self.1).draw_fan(vertices);
    }
    fn bad_vertex(&mut self, buffer: &PolygonVertices, screen: &crate::memory::session::Screen) {
        submit_polygon::Game(self.0, self.1).bad_vertex(buffer, screen);
    }
}

impl Outside for Game<'_> {
    fn state(&mut self, state: u32, value: u32) {
        crate::draw_calls::states::set_render_state::set_render_state(self.0, value, state);
    }
}

/// `draw_polygon` with the game's Direct3D layer (`scene::submit_polygon`'s), for Rust
/// callers.
pub fn draw_polygon_with_steps(
    view: &crate::race::view_scratch::ViewScratch,
    part: &crate::scene::scratch_store::PartScratch,
    reads: &crate::scene::workers::DrawReads<'_>,
    screen: &crate::memory::session::Screen,
) -> Result<(), BadInput> {
    draw_polygon(
        &view.polygon,
        part,
        &view.face,
        &mut Game(part, view),
        reads,
        screen,
    )
}
