use super::*;

use crate::render::{TestCommand, list};
use rc2k_core::draw_calls::render_state::{RenderState, STATES};

fn fan(corners: usize, states: [u32; STATES]) -> TestCommand {
    TestCommand::Fan {
        vertices: vec![[0; 8]; corners],
        state: std::sync::Arc::new(RenderState::new(states)),
        texture: None,
        bounds: (0.0, 0.0, 0.0, 0.0),
    }
}

#[test]
fn fans_become_triangles_and_alike_runs_join() {
    let plain = [0; STATES];
    let mut blended = plain;
    blended[0x1B] = 1;
    let b = Batches::of(
        &list([fan(4, plain), fan(3, plain), fan(3, blended)]),
        640,
        480,
        None,
    );
    assert_eq!(b.vertices.len(), 12);
    assert_eq!(b.batches.len(), 2);
    assert_eq!(b.batches[0].vertices, 9);
    assert_eq!(b.batches[1].first_vertex, 9);
}

#[test]
fn a_switched_off_depth_test_still_writes() {
    let mut states = [0; STATES];
    states[0x0E] = 1;
    states[0x17] = 2;
    let p = pipeline_of(&DrawState::of(&states));
    assert_eq!(
        (p.depth_function, p.depth_write),
        (Comparison::Always, true)
    );
    states[0x07] = 1;
    assert_eq!(
        pipeline_of(&DrawState::of(&states)).depth_function,
        Comparison::Less
    );
}

#[test]
fn a_clear_is_cut_to_the_target_and_only_touches_depth() {
    let b = Batches::of(
        &list([TestCommand::Clear([10, 20, 9999, 30])]),
        640,
        480,
        None,
    );
    assert_eq!(b.batches[0].scissor, Some([10, 20, 640, 30]));
    assert!(!b.batches[0].pipeline.colour);
    assert!(
        Batches::of(&list([TestCommand::Clear([5, 5, 5, 9])]), 640, 480, None)
            .batches
            .is_empty()
    );
}

#[test]
fn a_clear_writes_the_farthest_depth_of_the_form_the_renderers_compare() {
    // (A menu's 3D is drawn after such a clear: written nearest, it hid every object of the pass.)
    let b = Batches::of(&list([TestCommand::Clear([0, 0, 64, 48])]), 640, 480, None);
    assert_eq!(b.batches[0].vertices, 3);
    for v in &b.vertices[..3] {
        assert_eq!(f32::from_bits(v[2]), rc2k_core::draw_calls::depth::CLEAR);
    }
    // Any face of the game's depths is nearer than what the clear wrote.
    assert!(rc2k_core::draw_calls::depth::nearness(1.0) > f32::from_bits(b.vertices[0][2]));
}

/// A triangle over x `left ..= right`, y 0 ..= 10, marked by its first vertex's colour.
fn triangle(left: f32, right: f32, mark: u32, states: [u32; STATES]) -> TestCommand {
    let corner = |x: f32, y: f32| [x.to_bits(), y.to_bits(), 0, 0, mark, 0, 0, 0];
    TestCommand::Fan {
        vertices: vec![corner(left, 0.0), corner(right, 0.0), corner(left, 10.0)],
        state: std::sync::Arc::new(RenderState::new(states)),
        texture: None,
        bounds: (0.0, 0.0, 0.0, 0.0),
    }
}

fn marks(b: &Batches) -> Vec<Vec<u32>> {
    let batch = |x: &Batch| {
        let first = x.first_vertex as usize;
        b.vertices[first..first + x.vertices as usize]
            .iter()
            .step_by(3)
            .map(|v| v[4])
            .collect()
    };
    b.batches.iter().map(batch).collect()
}

#[test]
fn alike_batches_gather_past_others_that_touch_none_of_their_pixels() {
    let plain = [0; STATES];
    let mut blended = plain;
    blended[0x1B] = 1;
    let b = Batches::of(
        &list([
            triangle(0.0, 10.0, 1, plain),
            triangle(20.0, 30.0, 2, blended),
            triangle(40.0, 50.0, 3, plain),
        ]),
        640,
        480,
        None,
    );
    assert_eq!(marks(&b), [vec![1, 3], vec![2]]);
    assert_eq!(b.vertices.len(), 9);
}

#[test]
fn triangles_sharing_only_places_between_whole_ones_keep_their_order() {
    let plain = [0; STATES];
    let mut blended = plain;
    blended[0x1B] = 1;
    // The blended triangle and the last one both cover x from 10.3 to 10.6, where no whole
    // place lies: a target finer than the game's grid has pixel centres there.
    let b = Batches::of(
        &list([
            triangle(0.0, 10.0, 1, plain),
            triangle(10.3, 30.0, 2, blended),
            triangle(9.0, 10.6, 3, plain),
        ]),
        640,
        480,
        None,
    );
    assert_eq!(marks(&b), [vec![1], vec![2], vec![3]]);
}

#[test]
fn batches_that_write_the_depth_alone_gather_past_each_other() {
    use rc2k_core::draw_calls::see_through::depth_only;
    use rc2k_core::scene::render_states::{Z_ENABLE, Z_FUNC, Z_WRITE_ENABLE};
    let mut plain = [0; STATES];
    plain[Z_ENABLE as usize] = 1;
    plain[Z_WRITE_ENABLE as usize] = 1;
    plain[Z_FUNC as usize] = 4;
    let one = depth_only(&plain);
    // Another state of the pipeline, so that the two do not join.
    let mut other = one;
    other[Z_WRITE_ENABLE as usize] = 0;
    let gathered = |between| {
        let commands = [
            triangle(0.0, 20.0, 1, one),
            triangle(0.0, 20.0, 2, between),
            triangle(0.0, 20.0, 3, one),
        ];
        marks(&Batches::of(&list(commands), 640, 480, None))
    };
    assert_eq!(gathered(other), [vec![1, 3], vec![2]]);
    // One that draws a colour on the same pixels is not passed.
    assert_eq!(gathered(plain), [vec![1], vec![2], vec![3]]);
}

#[test]
fn a_batch_between_that_touches_the_same_pixels_keeps_the_order() {
    let plain = [0; STATES];
    let mut blended = plain;
    blended[0x1B] = 1;
    // Pixel column 20 is in all three: the order there is the picture.
    let b = Batches::of(
        &list([
            triangle(0.0, 20.0, 1, plain),
            triangle(20.0, 30.0, 2, blended),
            triangle(20.0, 50.0, 3, plain),
        ]),
        640,
        480,
        None,
    );
    assert_eq!(marks(&b), [vec![1], vec![2], vec![3]]);
    // A column apart, with a margin under a pixel, is apart.
    let b = Batches::of(
        &list([
            triangle(0.0, 19.0, 1, plain),
            triangle(20.0, 30.0, 2, blended),
            triangle(31.0, 50.0, 3, plain),
        ]),
        640,
        480,
        None,
    );
    assert_eq!(marks(&b), [vec![1, 3], vec![2]]);
}

#[test]
fn nothing_gathers_past_a_clear() {
    let plain = [0; STATES];
    let b = Batches::of(
        &list([
            triangle(0.0, 10.0, 1, plain),
            TestCommand::Clear([100, 100, 200, 200]),
            triangle(40.0, 50.0, 3, plain),
        ]),
        640,
        480,
        None,
    );
    assert_eq!(b.batches.len(), 3);
    assert_eq!(b.batches[1].scissor, Some([100, 100, 200, 200]));
}

#[test]
fn a_place_that_is_no_number_touches_everything() {
    let plain = [0; STATES];
    let mut blended = plain;
    blended[0x1B] = 1;
    let b = Batches::of(
        &list([
            triangle(0.0, 10.0, 1, plain),
            triangle(f32::NAN, 30.0, 2, blended),
            triangle(40.0, 50.0, 3, plain),
        ]),
        640,
        480,
        None,
    );
    assert_eq!(b.batches.len(), 3);
}

/// A textured fan of `corners` places (the same each time), its colour `colour`, its
/// texture at `texture` (an identity only).
fn textured(corners: usize, colour: u32, texture: u32, states: [u32; STATES]) -> TestCommand {
    let corner = |n: usize| {
        let (x, y) = (n as f32 * 10.0, (n % 2) as f32 * 10.0);
        [x.to_bits(), y.to_bits(), 0, 0, colour, 0x7F00_0000, 3, 4]
    };
    TestCommand::Fan {
        vertices: (0..corners).map(corner).collect(),
        state: std::sync::Arc::new(RenderState::new(states)),
        texture: Some(TextureNote {
            pixels: crate::render::TextureId {
                surface: texture,
                serial: 0,
            },
            len: 4,
            width: 1,
            height: 1,
            pitch: 4,
            bytes: 4,
            masks: [0xFF_0000, 0xFF00, 0xFF, 0xFF00_0000],
        }),
        bounds: (0.0, 0.0, 0.0, 0.0),
    }
}

/// The ground's passes: the first writes depth, the second does not and blends.
fn passes() -> ([u32; STATES], [u32; STATES]) {
    let mut first = [0; STATES];
    first[0x07] = 1;
    first[0x17] = 4;
    first[0x0E] = 1;
    first[0x1B] = 1;
    first[0x13] = 5;
    first[0x14] = 6;
    let mut second = first;
    second[0x0E] = 0;
    (first, second)
}

const OPAQUE: u32 = 0x1000;
const SEE_THROUGH: u32 = 0x2000;

fn joined(commands: impl IntoIterator<Item = TestCommand>) -> Batches {
    Batches::of(
        &list(commands),
        640,
        480,
        Some(&|t: &TextureNote| t.pixels.surface == OPAQUE),
    )
}

#[test]
fn a_second_pass_over_the_same_places_joins_the_first() {
    let (first, second) = passes();
    let b = joined([
        textured(4, 0xFF00_0000, OPAQUE, first),
        textured(4, 0x8000_0000, SEE_THROUGH, second),
    ]);
    assert_eq!(b.batches.len(), 1);
    let batch = &b.batches[0];
    assert_eq!(batch.vertices, 6);
    assert_eq!(batch.pipeline.blend, None);
    assert!(batch.pipeline.depth_write);
    assert_ne!(batch.values.flags & SECOND, 0);
    let s = batch.second.expect("a second pass");
    assert_eq!(s.texture, Some(1));
    assert_eq!(b.seconds.len(), 6);
    assert!(
        b.seconds
            .iter()
            .all(|v| *v == [0x8000_0000, 0x7F00_0000, 3, 4])
    );
}

#[test]
fn a_second_pass_joins_only_over_an_opaque_full_alpha_first() {
    let (first, second) = passes();
    // A texture with see-through pixels, corners not fully opaque, other places: apart.
    for commands in [
        [
            textured(4, 0xFF00_0000, SEE_THROUGH, first),
            textured(4, 0x8000_0000, OPAQUE, second),
        ],
        [
            textured(4, 0xFE00_0000, OPAQUE, first),
            textured(4, 0x8000_0000, OPAQUE, second),
        ],
        [
            textured(4, 0xFF00_0000, OPAQUE, first),
            textured(5, 0x8000_0000, OPAQUE, second),
        ],
        [
            textured(4, 0xFF00_0000, OPAQUE, first),
            textured(4, 0x8000_0000, OPAQUE, first),
        ],
    ] {
        let b = joined(commands);
        assert!(b.batches.iter().all(|b| b.second.is_none()));
        assert_eq!(b.seconds.len(), b.vertices.len());
    }
}

/// `joined`, layered, the shader reading the target or not.
fn joined_layered(commands: impl IntoIterator<Item = TestCommand>, reads_target: bool) -> Batches {
    Batches::of_layered(
        &list(commands),
        640,
        480,
        &|t: &TextureNote| t.pixels.surface == OPAQUE,
        &|_| ArrayClass::Main,
        Layering {
            fast_path: true,
            reads_target,
        },
    )
}

#[test]
fn a_second_pass_joins_a_first_with_alpha_only_where_the_shader_reads_the_target() {
    let (first, second) = passes();
    // A cut-out first pass, then one with corners that are not opaque, then no texture's say.
    for first_fan in [
        textured(4, 0xFF00_0000, SEE_THROUGH, first),
        textured(4, 0xFE00_0000, OPAQUE, first),
    ] {
        let commands = [first_fan, textured(4, 0x8000_0000, OPAQUE, second)];
        let apart = joined_layered(commands.clone(), false);
        assert!(apart.batches.iter().all(|b| b.second.is_none()));
        assert_eq!(apart.batches.len(), 2);
        let one = joined_layered(commands, true);
        assert_eq!(one.batches.len(), 1);
        let batch = &one.batches[0];
        assert_eq!(batch.vertices, 6);
        // The shader makes the blends and the target is read: the pipeline blends nothing.
        assert_eq!(batch.pipeline.blend, None);
        assert!(batch.pipeline.depth_write);
        let joined = batch.second.expect("a second pass");
        assert_eq!(joined.first_blend, Some(ShaderBlend::ByAlpha));
        assert_eq!(
            ShaderKind::of(batch).first_blend,
            Some(ShaderBlend::ByAlpha)
        );
    }
}

#[test]
fn a_first_pass_that_leaves_its_colour_never_has_the_target_read() {
    let (first, second) = passes();
    let commands = [
        textured(4, 0xFF00_0000, OPAQUE, first),
        textured(4, 0x8000_0000, SEE_THROUGH, second),
    ];
    let plain = joined_layered(commands.clone(), false);
    let reading = joined_layered(commands, true);
    assert_eq!(plain.batches, reading.batches);
    assert_eq!(reading.batches[0].second.unwrap().first_blend, None);
}

#[test]
fn a_second_pass_over_a_first_with_alpha_needs_the_less_or_equal_depth_test_the_shader_repeats() {
    let (mut first, mut second) = passes();
    for (function, joins) in [
        (4, true),
        (7, false),
        (3, false),
        (8, false),
        (2, false),
        (5, false),
    ] {
        first[0x17] = function;
        second[0x17] = function;
        let b = joined_layered(
            [
                textured(4, 0xFF00_0000, SEE_THROUGH, first),
                textured(4, 0x8000_0000, OPAQUE, second),
            ],
            true,
        );
        assert_eq!(b.batches.len() == 1, joins, "depth function {function}");
    }
}

#[test]
fn a_second_pass_that_adds_joins_only_where_the_shader_reads_the_target() {
    let (first, mut second) = passes();
    // Source alpha / one.
    second[0x14] = 2;
    for first_fan in [
        textured(4, 0xFF00_0000, OPAQUE, first),
        textured(4, 0xFF00_0000, SEE_THROUGH, first),
    ] {
        let commands = [first_fan, textured(4, 0x8000_0000, OPAQUE, second)];
        assert_eq!(joined_layered(commands.clone(), false).batches.len(), 2);
        let one = joined_layered(commands, true);
        assert_eq!(one.batches.len(), 1);
        let joined = one.batches[0].second.expect("a second pass");
        assert_eq!(joined.blend, ShaderBlend::Additive);
        assert!(ShaderKind::of(&one.batches[0]).second_adds);
    }
    // The one-pass-at-a-time batching of the desktop does not take it.
    let desktop = joined([
        textured(4, 0xFF00_0000, OPAQUE, first),
        textured(4, 0x8000_0000, OPAQUE, second),
    ]);
    assert_eq!(desktop.batches.len(), 2);
}

#[test]
fn a_second_pass_that_adds_needs_a_depth_test_that_passes_at_the_first_passs_depth() {
    let (mut first, mut second) = passes();
    second[0x14] = 2;
    for (function, joins) in [(4, true), (2, false)] {
        first[0x17] = function;
        second[0x17] = function;
        let b = joined_layered(
            [
                textured(4, 0xFF00_0000, OPAQUE, first),
                textured(4, 0x8000_0000, OPAQUE, second),
            ],
            true,
        );
        assert_eq!(b.batches.len() == 1, joins, "depth function {function}");
    }
}

#[test]
fn a_first_pass_blended_in_no_way_the_shader_makes_takes_no_second_pass() {
    let (mut first, second) = passes();
    // Adding (one, one) is not made by the shader.
    first[0x13] = 2;
    first[0x14] = 2;
    let b = joined_layered(
        [
            textured(4, 0xFF00_0000, SEE_THROUGH, first),
            textured(4, 0x8000_0000, OPAQUE, second),
        ],
        true,
    );
    assert_eq!(b.batches.len(), 2);
}

/// `textured`'s, with a texture of `size` x `size`.
fn sized(texture: u32, size: usize, x: f32, states: [u32; STATES]) -> TestCommand {
    let mut command = textured(3, 0xFF00_0000, texture, states);
    if let TestCommand::Fan {
        vertices,
        texture: Some(note),
        ..
    } = &mut command
    {
        (note.width, note.height) = (size, size);
        for v in vertices.iter_mut() {
            v[0] = (f32::from_bits(v[0]) + x).to_bits();
        }
    }
    command
}

#[test]
fn layered_batches_join_across_textures_of_the_same_arrays() {
    let plain = [0; STATES];
    let same = |t: &TextureNote| match t.width {
        128 | 256 => ArrayClass::Main,
        width => ArrayClass::Sized(width, width),
    };
    let b = Batches::of_layered(
        &list([
            sized(0x10, 128, 0.0, plain),
            sized(0x20, 256, 0.0, plain),
            sized(0x30, 64, 0.0, plain),
            sized(0x40, 128, 100.0, plain),
        ]),
        640,
        480,
        &|_| false,
        &same,
        Layering::with_fast_path(false),
    );
    // The 64 x 64 one apart (it overlaps the first two: the last one, apart from it,
    // gathers back into theirs).
    assert_eq!(b.batches.len(), 2);
    assert_eq!(b.batches[0].vertices, 9);
    let numbers: Vec<u16> = b.vertex_textures.iter().map(|v| v[0]).collect();
    assert_eq!(numbers, [0, 0, 0, 1, 1, 1, 3, 3, 3, 2, 2, 2]);
    assert!(b.vertex_textures.iter().all(|v| v[1] == NO_TEXTURE));
    // Unlayered, one texture a draw.
    let commands = list([sized(0x10, 128, 0.0, plain), sized(0x20, 256, 0.0, plain)]);
    assert_eq!(Batches::of(&commands, 640, 480, None).batches.len(), 2);
    assert!(
        Batches::of(&commands, 640, 480, None)
            .vertex_textures
            .is_empty()
    );
}

#[test]
fn the_first_pass_leaves_the_batch_it_had_joined() {
    let (first, second) = passes();
    let b = joined([
        textured(3, 0xFF00_0000, OPAQUE, first),
        textured(4, 0xFF00_0000, OPAQUE, first),
        textured(4, 0x8000_0000, SEE_THROUGH, second),
    ]);
    // The first fan alone, then the second fan with its pass: their places meet, so in
    // that order.
    assert_eq!(b.batches.len(), 2);
    assert_eq!((b.batches[0].vertices, b.batches[0].second), (3, None));
    assert_eq!(b.batches[1].vertices, 6);
    assert!(b.batches[1].second.is_some());
    assert_eq!(b.seconds[..3], [[0; 4]; 3]);
}

/// A vertex at (`x`, `y`) with 1/w `w`.
fn at(x: f32, y: f32, w: f32) -> Vertex {
    [
        x.to_bits(),
        y.to_bits(),
        0,
        w.to_bits(),
        0xFF00_0000,
        0,
        0,
        0,
    ]
}

const TARGET: (f64, f64) = (640.0, 480.0);

#[test]
fn triangles_on_either_side_of_a_shared_edge_are_apart() {
    let (p, q) = (at(10.0, 10.0, 1.0), at(50.0, 30.0, 1.0));
    let left = [p, q, at(12.0, 40.0, 1.0)];
    let right = [q, p, at(45.0, 5.0, 1.0)];
    assert!(apart(&left, &right, TARGET) && apart(&right, &left, TARGET));
    // The other's third corner on the same side: they overlap.
    assert!(!apart(&left, &[q, p, at(20.0, 35.0, 1.0)], TARGET));
    // The edge's corners the same in x and y but not in w: the GPU may place them apart.
    let right_w = [at(50.0, 30.0, 0.5), at(10.0, 10.0, 1.0), at(45.0, 5.0, 1.0)];
    assert!(!apart(&left, &right_w, TARGET));
    // The shared edge past the target: clipping may make new corners on it.
    assert!(!apart(&left, &right, (40.0, 480.0)));
    // A third corner within the margin of the shared edge's line.
    assert!(!apart(&left, &[q, p, at(30.0, 19.95, 1.0)], TARGET));
}

#[test]
fn triangles_apart_by_more_than_the_margin_are_apart() {
    let a = [at(0.0, 0.0, 1.0), at(10.0, 0.0, 1.0), at(0.0, 10.0, 1.0)];
    let gap = |d: f32| {
        [
            at(10.0 + d, 0.0, 1.0),
            at(10.0 + d, 10.0, 1.0),
            at(d, 10.0, 1.0),
        ]
    };
    assert!(apart(&a, &gap(1.0), TARGET));
    // A corner on the diagonal (no corners the same), or nearly: they may meet.
    let touching = [at(5.0, 5.0, 1.0), at(15.0, 5.0, 1.0), at(5.0, 15.0, 1.0)];
    assert!(!apart(&a, &touching, TARGET));
    assert!(!apart(&a, &gap(0.1), TARGET));
    // The diagonal's corners the same: an edge shared.
    assert!(apart(&a, &gap(0.0), TARGET));
    // No plain place, or no area: they may meet.
    let far = [
        at(f32::NAN, 0.0, 1.0),
        at(100.0, 0.0, 1.0),
        at(100.0, 10.0, 1.0),
    ];
    assert!(!apart(&a, &far, TARGET));
    let tiny_w = [
        at(100.0, 0.0, 1e-31),
        at(110.0, 0.0, 1.0),
        at(100.0, 10.0, 1.0),
    ];
    assert!(!apart(&a, &tiny_w, TARGET));
    let flat = [
        at(100.0, 0.0, 1.0),
        at(110.0, 0.0, 1.0),
        at(120.0, 0.0, 1.0),
    ];
    assert!(!apart(&flat, &flat, TARGET));
}

/// A face's two passes, as a car's: its texture with depth written, then its shine added
/// without (blended source alpha, one), each pass a batch of its own kind.
#[test]
fn layered_faces_drawn_twice_gather_past_neighbours_sharing_an_edge() {
    let mut first = [0; STATES];
    (first[0x07], first[0x17], first[0x0E]) = (1, 4, 1);
    let mut shine = first;
    (shine[0x0E], shine[0x1B], shine[0x13], shine[0x14]) = (0, 1, 5, 2);
    let face = |corners: [Vertex; 3], states: [u32; STATES]| TestCommand::Fan {
        vertices: corners.to_vec(),
        state: std::sync::Arc::new(RenderState::new(states)),
        texture: None,
        bounds: (0.0, 0.0, 0.0, 0.0),
    };
    let (p, q) = (at(10.0, 10.0, 1.0), at(50.0, 30.0, 1.0));
    let one = [p, q, at(12.0, 40.0, 1.0)];
    let two = [q, p, at(45.0, 5.0, 1.0)];
    let commands = list([
        face(one, first),
        face(one, shine),
        face(two, first),
        face(two, shine),
    ]);
    let same = |_: &TextureNote| ArrayClass::Main;
    let layered = Batches::of_layered(
        &commands,
        640,
        480,
        &|_| false,
        &same,
        Layering::with_fast_path(false),
    );
    assert_eq!(layered.batches.len(), 2);
    assert_eq!(layered.batches[0].pipeline.blend, None);
    assert_eq!(
        layered.batches[1].pipeline.blend,
        Some((BlendFactor::SourceAlpha, BlendFactor::One))
    );
    // In each pass's batch, the faces in their order.
    // (Noted with their depths as nearnesses.)
    let noted = |corners: [Vertex; 3]| {
        corners.map(|mut v| {
            v[2] = rc2k_core::draw_calls::depth::nearness(f32::from_bits(v[2])).to_bits();
            v
        })
    };
    assert_eq!(layered.vertices[..3], noted(one));
    assert_eq!(layered.vertices[3..6], noted(two));
    // Unlayered (the PC's GPU), the areas alone are looked at: they meet.
    assert_eq!(Batches::of(&commands, 640, 480, None).batches.len(), 4);
    // A second face over the first's places is not apart from it: the order stays.
    let over = [p, q, at(20.0, 35.0, 1.0)];
    let commands = list([
        face(one, first),
        face(one, shine),
        face(over, first),
        face(over, shine),
    ]);
    let layered = Batches::of_layered(
        &commands,
        640,
        480,
        &|_| false,
        &same,
        Layering::with_fast_path(false),
    );
    assert_eq!(layered.batches.len(), 4);
}

/// States with blending of `source` / `target` on, an alpha test `function` against `reference`
/// (a byte; the test on when `function` is not 0).
fn fast_states(blend: Option<(u32, u32)>, function: u32, reference: u32) -> [u32; STATES] {
    let mut states = [0; STATES];
    if let Some((source, target)) = blend {
        states[0x1B] = 1;
        states[0x13] = source;
        states[0x14] = target;
    }
    if function != 0 {
        states[0x0F] = 1;
        states[0x19] = function;
        states[0x18] = reference;
    }
    states
}

fn corners(alpha: u32, count: usize) -> Vec<Vertex> {
    vec![[0, 0, 0, 0, alpha << 24 | 0x00FF_FFFF, 0, 0, 0]; count]
}

#[test]
fn the_blend_is_off_where_it_keeps_the_source() {
    let full = corners(0xFF, 3);
    let half = corners(0x80, 3);
    let fast = |blend, vertices: &[Vertex], clear| {
        fan_fast_path(&DrawState::of(&fast_states(blend, 0, 0)), vertices, clear).blend_off
    };
    // Source alpha / inverse source alpha: only where the alpha is 1 everywhere.
    assert!(fast(Some((5, 6)), &full, true));
    assert!(!fast(Some((5, 6)), &half, true));
    assert!(!fast(Some((5, 6)), &full, false));
    // One / zero: whatever the alpha.
    assert!(fast(Some((2, 1)), &half, false));
    // Other factors and no blend: not touched.
    assert!(!fast(Some((5, 2)), &full, true));
    assert!(!fast(Some((2, 2)), &full, true));
    assert!(!fast(None, &full, true));
    // One corner under a full alpha spoils the fan.
    let mut mixed = corners(0xFF, 4);
    mixed[2][4] = 0xFE00_0000;
    assert!(!fast(Some((5, 6)), &mixed, true));
}

#[test]
fn the_alpha_test_is_left_out_where_it_cannot_fail() {
    let full = corners(0xFF, 3);
    let half = corners(0x80, 3);
    let free = |function, reference, vertices: &[Vertex], clear| {
        fan_fast_path(
            &DrawState::of(&fast_states(None, function, reference)),
            vertices,
            clear,
        )
        .discard_free
    };
    // Off: for any alpha.
    assert!(free(0, 0, &half, false));
    // Greater, not equal, greater or equal against a reference under 255: where alpha is 1.
    for function in [5, 6, 7] {
        assert!(free(function, 0, &full, true));
        assert!(free(function, 0x80, &full, true));
        assert!(free(function, 254, &full, true));
        assert!(!free(function, 255, &full, true));
        assert!(!free(function, 0x80, &half, true));
        assert!(!free(function, 0x80, &full, false));
    }
    // Never, less, equal, less or equal: can fail at alpha 1.
    for function in [1, 2, 3, 4] {
        assert!(!free(function, 0, &full, true));
    }
    // Always, and a number the shader does not know: pass.
    assert!(free(8, 0, &half, false));
    assert!(free(9, 255, &half, false));
}

#[test]
fn fans_of_the_fast_path_say_so_in_their_batches_and_merge_by_it() {
    let states = fast_states(Some((5, 6)), 7, 0x10);
    let corners = |colour: u32, x: f32| TestCommand::Fan {
        vertices: (0..3)
            .map(|n| {
                let (px, py) = (x + n as f32 * 4.0, (n % 2) as f32 * 4.0);
                [px.to_bits(), py.to_bits(), 0, 0, colour, 0, 0, 0]
            })
            .collect(),
        state: std::sync::Arc::new(RenderState::new(states)),
        texture: None,
        bounds: (0.0, 0.0, 0.0, 0.0),
    };
    let same = |_: &TextureNote| ArrayClass::Main;
    let commands = list([
        corners(0xFF00_0000, 0.0),
        corners(0xFF00_0000, 100.0),
        corners(0x8000_0000, 200.0),
        corners(0xFF00_0000, 300.0),
    ]);
    let with = Batches::of_layered(
        &commands,
        640,
        480,
        &|_| false,
        &same,
        Layering::with_fast_path(true),
    );
    // The full alpha fans leave out the alpha test and the blend and are one batch past the
    // fan between (apart from them); the half alpha one keeps both.
    let kinds: Vec<_> = with
        .batches
        .iter()
        .map(|b| (b.discard_free, b.pipeline.blend, b.vertices))
        .collect();
    assert_eq!(kinds, [(true, None, 9), (false, ALPHA_BLEND, 3)]);
    // Off, nothing differs from the game's states.
    let without = Batches::of_layered(
        &commands,
        640,
        480,
        &|_| false,
        &same,
        Layering::with_fast_path(false),
    );
    assert!(without.batches.iter().all(|b| !b.discard_free));
    assert!(
        without
            .batches
            .iter()
            .all(|b| b.pipeline.blend == ALPHA_BLEND)
    );
    // The same triangles in the same places either way.
    let places = |b: &Batches| {
        let mut v: Vec<_> = b.vertices.iter().map(|v| v[0]).collect();
        v.sort_unstable();
        v
    };
    assert_eq!(places(&with), places(&without));
}

/// Which arrays a texture is read from (`Batches::of_layered`).
type ClassOf = fn(&TextureNote) -> ArrayClass;

/// How many fans each run of the same draw has at most, in `scene`.
const LONGEST_RUN: u32 = 7;

/// A made-up scene as the game notes it: runs of fans drawn alike (flakes, hedges, ground faces
/// with their second passes, cut-outs, fans with no texture) of every few places, with depth
/// clears between, from a fixed seed.
fn scene(seed: u32, count: usize) -> CommandList {
    let mut random = seed;
    let mut next = move || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        random >> 8
    };
    let (ground, shine) = passes();
    // The shine that adds (source alpha / one) instead of blending by alpha.
    let mut glow = shine;
    glow[0x14] = 2;
    let flake = fast_states(Some((5, 6)), 0, 0);
    let mut cutout = fast_states(Some((5, 6)), 7, 0x80);
    cutout[0x0E] = 1;
    let mut solid = [0; STATES];
    solid[0x0E] = 1;
    let kinds = [ground, shine, flake, cutout, solid];
    let mut commands = Vec::new();
    while commands.len() < count {
        match next() % 12 {
            0 => commands.push(TestCommand::Clear([0, 0, 640, 480])),
            1 => {
                let at = next() % 400;
                commands.push(TestCommand::Clear([at as usize, 20, 100 + at as usize, 90]));
            }
            _ => {
                let states = kinds[(next() % kinds.len() as u32) as usize];
                let texture = [0, OPAQUE, SEE_THROUGH, 0x3000][(next() % 4) as usize];
                let size = [64, 128, 256][(next() % 3) as usize];
                let alpha = [0xFF, 0xFF, 0x80][(next() % 3) as usize];
                for _ in 0..=next() % LONGEST_RUN {
                    let corners = 3 + (next() % 3) as usize;
                    let (x, y) = ((next() % 600) as f32, (next() % 440) as f32);
                    let spread = [6.0, 30.0, 200.0][(next() % 3) as usize];
                    let corner = |n: usize| {
                        let (dx, dy) = ([0.0, 1.0, 1.0, 0.0, 0.5][n], [0.0, 0.0, 1.0, 1.0, 1.2][n]);
                        let place = |at: f32, d: f32| (at + d * spread).to_bits();
                        [
                            place(x, dx),
                            place(y, dy),
                            0,
                            0,
                            alpha << 24 | 0xFFFFFF,
                            0,
                            0,
                            0,
                        ]
                    };
                    let mut fan = textured(corners, 0, texture, states);
                    if let TestCommand::Fan {
                        vertices,
                        texture: note,
                        ..
                    } = &mut fan
                    {
                        *vertices = (0..corners).map(corner).collect();
                        match note {
                            Some(note) if texture != 0 => (note.width, note.height) = (size, size),
                            _ => *note = None,
                        }
                    }
                    commands.push(fan);
                    // A second pass: the same places again, depth tested and not written.
                    if states == ground && next() % 2 == 0 {
                        let mut again = commands.last().cloned().unwrap();
                        if let TestCommand::Fan { state, .. } = &mut again {
                            let over = if next() % 3 == 0 { glow } else { shine };
                            *state = std::sync::Arc::new(RenderState::new(over));
                        }
                        commands.push(again);
                    }
                }
            }
        }
    }
    list(commands)
}

/// The commands as `Batches::of_in` batches them, every fan found out afresh (`push_fan`'s
/// general path) when `repeats` is false, and not drawn as the fan before it was.
pub(super) fn batched(
    commands: &CommandList,
    (width, height): (u32, u32),
    layered: Option<ClassOf>,
    layering: Layering,
    opaque: Option<&dyn Fn(&TextureNote) -> bool>,
    repeats: bool,
) -> Batches {
    let mut out = Batches {
        layered: layered.is_some(),
        fast_path: layering.fast_path,
        reads_target: layering.reads_target,
        size: (f64::from(width), f64::from(height)),
        ..spare_batches()
    };
    if let Some(class_of) = layered {
        for note in commands.textures() {
            out.class_by_texture.insert(note.pixels, class_of(note));
        }
    }
    for command in &commands.commands {
        if !repeats {
            out.repeat = None;
        }
        out.push_command(commands, command, (width, height), opaque);
    }
    out.gather();
    out
}

/// What of two batches' make has to be the same (the textures by their ids).
pub(super) fn assert_the_same_batches(a: &Batches, b: &Batches, what: &str) {
    assert_eq!(a.vertices, b.vertices, "{what}: vertices");
    assert_eq!(a.batches, b.batches, "{what}: batches");
    assert_eq!(a.seconds, b.seconds, "{what}: seconds");
    assert_eq!(a.vertex_textures, b.vertex_textures, "{what}: layers");
    let ids = |x: &Batches| -> Vec<_> { x.textures.iter().map(|t| t.pixels).collect() };
    assert_eq!(ids(a), ids(b), "{what}: textures");
}

#[test]
fn a_fan_drawn_like_the_one_before_joins_it_as_if_found_out_afresh() {
    let opaque = |t: &TextureNote| t.pixels.surface == OPAQUE;
    let same = |t: &TextureNote| ArrayClass::Sized(t.width, t.height);
    let ways = [
        (None, Layering::with_fast_path(false)),
        (Some(same as ClassOf), Layering::with_fast_path(false)),
        (Some(same as ClassOf), Layering::with_fast_path(true)),
        (
            Some(same as ClassOf),
            Layering {
                fast_path: true,
                reads_target: true,
            },
        ),
    ];
    for seed in 1..=8 {
        let commands = scene(seed, 600);
        for (layered, layering) in ways {
            for seconds in [None, Some(&opaque as &dyn Fn(&TextureNote) -> bool)] {
                let what = format!(
                    "seed {seed}, layered {}, {layering:?}, seconds {}",
                    layered.is_some(),
                    seconds.is_some()
                );
                let repeated = batched(&commands, (640, 480), layered, layering, seconds, true);
                let afresh = batched(&commands, (640, 480), layered, layering, seconds, false);
                assert_the_same_batches(&repeated, &afresh, &what);
                // The public ways make what the same loop does.
                let made = match layered {
                    Some(same) => {
                        Batches::of_layered(&commands, 640, 480, &opaque, &same, layering)
                    }
                    None => Batches::of(&commands, 640, 480, seconds),
                };
                if layered.is_none() || seconds.is_some() {
                    assert_the_same_batches(&made, &repeated, &what);
                }
            }
        }
    }
}
