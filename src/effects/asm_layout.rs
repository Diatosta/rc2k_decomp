//! The recorded layout of the marks' stores, as the differential tests of the kept x87
//! assembly need it. The stores hold their fields in a natural order with nothing between
//! them; the assembly was recorded against a layout with unnamed bytes between the
//! fields. Here each store's runs of fields are listed with the address (`START` plus `at`)
//! the assembly reads them at, so a test copies the fields in from the buffer standing for
//! the marks' block, runs the Rust version on them, and copies them back. The bytes between
//! the runs stay as the buffer had them: nothing typed reads them. The stores are read as
//! bytes through the field lists below (`asm_fields`), which this file owns. Test code only.

use crate::effects::asm_fields::{Fields, PlainLeaf, field_start, image, plain_fields, put_image};
use crate::effects::asm_test::Operand;
use crate::effects::asm_test::START as BLOCK;

/// A run of fields that were next to each other in the recorded layout.
pub struct Run {
    /// Its offset from the store's first byte in the recorded layout.
    pub at: usize,
    /// The path of the field it begins with in the typed store; the run takes this field's
    /// cells and the next fields' until `len` bytes of cells are covered.
    pub field: &'static str,
    /// Its length in bytes of cells.
    pub len: usize,
}

/// A store with a recorded layout.
pub trait Laid: Fields {
    /// The address of the store's first byte in the recorded layout.
    const START: usize;
    /// The runs of fields, in order.
    const RUNS: &'static [Run];
}

use crate::effects::blocks_store::{CornerSlopes, Slope};
use crate::effects::frame_state_store::{DrawWork, ViewVars};
use crate::effects::kind_store::QuadWork;
use crate::effects::mask_store::{MaskBlocks, PictureCopy};
use crate::effects::pong_store::{PongRules, PongState};
use crate::effects::rain_store::RainState;
use crate::effects::ring_store::RingWork;
use crate::effects::setup_store::MarksClock;
use crate::effects::snow_store::{SnowCurveVars, SnowLight, SnowState, SnowTables};
use crate::effects::tilt_shape_store::ShapeTilt;
use crate::effects::tuning_store::{MarksFloats, MarksKindFloats};
use crate::effects::view_vectors_store::{KeptView, VectorSource};
use crate::effects::windscreen_drop_state_store::{WindscreenDropState, WindscreenDropWork};
use crate::effects::windscreen_drop_vars_store::WindscreenDropVars;
use crate::effects::windscreen_flakes_store::{
    WindscreenFlakeState, WindscreenFlakeTables, WindscreenFlakeTiming,
};

/// Where each run of `T` begins in the store's image.
fn run_starts<T: Laid>(store: &T) -> Vec<usize> {
    T::RUNS
        .iter()
        .map(|r| field_start(store, r.field).unwrap_or_else(|| panic!("{}", r.field)))
        .collect()
}

/// Runs `f` on a copy of the store `T` made from the bytes the test buffer `mk` (standing
/// for the marks' block) holds at the recorded places of its fields, and puts the copy's fields
/// back into the buffer afterwards. Cells no run covers are 0.
pub fn with_laid<T: Laid, R>(mk: Operand, f: impl FnOnce(&T) -> R) -> R {
    with_laid_at(mk, T::START, f)
}

/// `with_laid` for a store that has several copies in the recorded layout, the one at `start`.
pub(super) fn with_laid_at<T: Laid, R>(mk: Operand, start: usize, f: impl FnOnce(&T) -> R) -> R {
    let place = |r: &Run| (start + r.at).wrapping_sub(BLOCK);
    let local = T::zeroed();
    let starts = run_starts(&*local);
    let mut bytes = image(&*local);
    for (r, &at) in T::RUNS.iter().zip(&starts) {
        // `read` checks that the run lies in the buffer.
        bytes[at..at + r.len].copy_from_slice(&mk.read(place(r), r.len));
    }
    put_image(&*local, &bytes);
    let out = f(&local);
    let after = image(&*local);
    for (r, &at) in T::RUNS.iter().zip(&starts) {
        mk.put(place(r), &after[at..at + r.len]);
    }
    out
}

/// A copy of the store `T` made from the buffer as `with_laid` does, but zero where the buffer
/// does not reach (a block reads only the fields it uses), and never put back.
pub(super) fn copy_of<T: Laid>(mk: Operand) -> &'static T {
    let local = T::zeroed();
    let starts = run_starts(&*local);
    let mut bytes = image(&*local);
    for (r, &at) in T::RUNS.iter().zip(&starts) {
        bytes[at..at + r.len]
            .copy_from_slice(&mk.bytes_or_zero((T::START + r.at).wrapping_sub(BLOCK), r.len));
    }
    put_image(&*local, &bytes);
    Box::leak(local)
}

impl Laid for std::cell::RefCell<CornerSlopes> {
    const START: usize = 0x920734;
    const RUNS: &'static [Run] = &[Run {
        at: 0x0,
        field: ".slopes",
        len: 0x2400,
    }];
}

/// The first of the three quads; the others are reached by `with_laid_at`.
impl Laid for std::cell::RefCell<QuadWork> {
    const START: usize = 0x9331B4;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".place",
            len: 0xC,
        },
        Run {
            at: 0x10,
            field: ".light_turned",
            len: 0x30,
        },
        Run {
            at: 0x4C,
            field: ".sides",
            len: 0x18,
        },
        Run {
            at: 0x70,
            field: ".frame",
            len: 0x88,
        },
    ];
}

impl Laid for std::cell::RefCell<DrawWork> {
    const START: usize = 0x8EB871;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".profile_work",
            len: 0x2C,
        },
        Run {
            at: 0x44,
            field: ".half",
            len: 0x38,
        },
        Run {
            at: 0xD0,
            field: ".sides",
            len: 0x8,
        },
        Run {
            at: 0xE0,
            field: ".step",
            len: 0xC,
        },
        Run {
            at: 0xF0,
            field: ".near",
            len: 0x4,
        },
        Run {
            at: 0xF8,
            field: ".uv_k",
            len: 0x8,
        },
    ];
}

impl Laid for std::cell::RefCell<ViewVars> {
    const START: usize = 0x8F3975;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".heading",
            len: 0x18,
        },
        Run {
            at: 0x1C,
            field: ".first_end_half_width",
            len: 0x8,
        },
        Run {
            at: 0x28,
            field: ".second_end_half_width",
            len: 0x8,
        },
        Run {
            at: 0x34,
            field: ".turned_points",
            len: 0x24,
        },
    ];
}

impl Laid for std::cell::RefCell<MaskBlocks> {
    const START: usize = 0x934D6E;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".seen",
            len: 0x4,
        },
        Run {
            at: 0x8,
            field: ".list_a",
            len: 0x10,
        },
        Run {
            at: 0x48,
            field: ".mask",
            len: 0x14,
        },
        Run {
            at: 0x8C,
            field: ".bmask",
            len: 0x30,
        },
    ];
}

impl Laid for std::cell::RefCell<PictureCopy> {
    const START: usize = 0x934E29;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".list",
            len: 0x10,
        },
        Run {
            at: 0x40,
            field: ".copy",
            len: 0x40,
        },
    ];
}

impl Laid for std::cell::RefCell<PongState> {
    const START: usize = 0x768658;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".box_sides",
            len: 0x38,
        },
        Run {
            at: 0x3C,
            field: ".ball_way",
            len: 0x8,
        },
        Run {
            at: 0x48,
            field: ".ball_size",
            len: 0x8,
        },
        Run {
            at: 0x54,
            field: ".saved_bat",
            len: 0x8,
        },
        Run {
            at: 0x60,
            field: ".bat",
            len: 0x8,
        },
        Run {
            at: 0x78,
            field: ".bat_size",
            len: 0x8,
        },
        Run {
            at: 0x84,
            field: ".ball_centre",
            len: 0x8,
        },
        Run {
            at: 0x90,
            field: ".bat_centre",
            len: 0x8,
        },
        Run {
            at: 0x9C,
            field: ".difference",
            len: 0x8,
        },
        Run {
            at: 0xA8,
            field: ".steps",
            len: 0xDC,
        },
    ];
}

impl Laid for std::cell::RefCell<PongRules> {
    const START: usize = 0x769182;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".start",
            len: 0x20,
        },
        Run {
            at: 0x24,
            field: ".walls",
            len: 0x3C,
        },
        Run {
            at: 0x78,
            field: ".cell_step",
            len: 0x24,
        },
        Run {
            at: 0xA0,
            field: ".setup_places",
            len: 0x10,
        },
    ];
}

impl Laid for std::cell::RefCell<RainState> {
    const START: usize = 0x8BC405;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".drawn",
            len: 0x60,
        },
        Run {
            at: 0x78,
            field: ".motion",
            len: 0x84,
        },
        Run {
            at: 0x100,
            field: ".drift",
            len: 0x4,
        },
        Run {
            at: 0x108,
            field: ".drops",
            len: 0x1804,
        },
        Run {
            at: 0x1924,
            field: ".edge_a",
            len: 0x8,
        },
        Run {
            at: 0x1930,
            field: ".edge_b",
            len: 0x8,
        },
        Run {
            at: 0x193C,
            field: ".ends",
            len: 0x18,
        },
        Run {
            at: 0x1958,
            field: ".depth",
            len: 0x50,
        },
        Run {
            at: 0x1A38,
            field: ".turned",
            len: 0x18,
        },
    ];
}

impl Laid for std::cell::RefCell<RingWork> {
    const START: usize = 0x935620;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".list",
            len: 0x10,
        },
        Run {
            at: 0x40,
            field: ".cursor",
            len: 0x4,
        },
        Run {
            at: 0x48,
            field: ".block",
            len: 0x4,
        },
        Run {
            at: 0x50,
            field: ".top",
            len: 0x4,
        },
        Run {
            at: 0x58,
            field: ".fade",
            len: 0x24,
        },
        Run {
            at: 0x90,
            field: ".rate",
            len: 0x8,
        },
        Run {
            at: 0x9C,
            field: ".near",
            len: 0x8,
        },
        Run {
            at: 0xA8,
            field: ".count",
            len: 0x4,
        },
        Run {
            at: 0xF8,
            field: ".away",
            len: 0x18,
        },
    ];
}

impl Laid for std::cell::RefCell<MarksClock> {
    const START: usize = 0x764FC8;
    const RUNS: &'static [Run] = &[Run {
        at: 0x0,
        field: ".started",
        len: 0x30,
    }];
}

impl Laid for std::cell::RefCell<SnowTables> {
    const START: usize = 0x8C6000;
    const RUNS: &'static [Run] = &[Run {
        at: 0x0,
        field: ".randoms",
        len: 0xC000,
    }];
}

impl Laid for std::cell::RefCell<SnowState> {
    const START: usize = 0x8D2000;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x30,
            field: ".wide_turn",
            len: 0x124,
        },
        Run {
            at: 0x160,
            field: ".view_place",
            len: 0x30,
        },
        Run {
            at: 0x194,
            field: ".fall",
            len: 0x4,
        },
        Run {
            at: 0x19C,
            field: ".drawn",
            len: 0xC,
        },
        Run {
            at: 0x1F4,
            field: ".depth",
            len: 0x8,
        },
        Run {
            at: 0x208,
            field: ".point",
            len: 0x3C,
        },
        Run {
            at: 0x2D4,
            field: ".turned",
            len: 0xC,
        },
    ];
}

impl Laid for std::cell::RefCell<SnowCurveVars> {
    const START: usize = 0x8DA410;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".curve_vars",
            len: 0x1C,
        },
        Run {
            at: 0x20,
            field: ".records",
            len: 0x1000,
        },
    ];
}

impl Laid for std::cell::RefCell<SnowLight> {
    const START: usize = 0x8DB430;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".light_place",
            len: 0x110,
        },
        Run {
            at: 0x118,
            field: ".side",
            len: 0x10,
        },
    ];
}

impl Laid for std::cell::RefCell<ShapeTilt> {
    const START: usize = 0x811BC3;
    const RUNS: &'static [Run] = &[Run {
        at: 0x0,
        field: ".tilt",
        len: 0x28,
    }];
}

impl Laid for std::cell::RefCell<MarksFloats> {
    const START: usize = 0x765140;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".pull_limit",
            len: 0x4,
        },
        Run {
            at: 0xC,
            field: ".burst_direction_k",
            len: 0x8,
        },
        Run {
            at: 0x18,
            field: ".half",
            len: 0x8,
        },
        Run {
            at: 0x24,
            field: ".fifth",
            len: 0xC,
        },
        Run {
            at: 0x34,
            field: ".three",
            len: 0x4,
        },
        Run {
            at: 0x4C,
            field: ".sixteen",
            len: 0x8,
        },
        Run {
            at: 0x58,
            field: ".hundred_twenty_eight",
            len: 0x10,
        },
        Run {
            at: 0x7C,
            field: ".quarter",
            len: 0x1C,
        },
        Run {
            at: 0x9C,
            field: ".fixed_16_scale",
            len: 0x4,
        },
        Run {
            at: 0xA4,
            field: ".seven_hundred",
            len: 0x8,
        },
        Run {
            at: 0xB0,
            field: ".two_thousand",
            len: 0x4,
        },
        Run {
            at: 0xD4,
            field: ".over_65536",
            len: 0x4,
        },
        Run {
            at: 0xDC,
            field: ".spread_scale",
            len: 0x8,
        },
    ];
}

impl Laid for std::cell::RefCell<MarksKindFloats> {
    const START: usize = 0x765238;
    const RUNS: &'static [Run] = &[Run {
        at: 0x0,
        field: ".other",
        len: 0x6C,
    }];
}

impl Laid for std::cell::RefCell<KeptView> {
    const START: usize = 0x769236;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".first_sine_cosine",
            len: 0x28,
        },
        Run {
            at: 0x34,
            field: ".kept_a",
            len: 0x1C,
        },
        Run {
            at: 0x60,
            field: ".last",
            len: 0x44,
        },
        Run {
            at: 0xB4,
            field: ".step",
            len: 0x28,
        },
    ];
}

impl Laid for std::cell::RefCell<WindscreenDropState> {
    const START: usize = 0x814710;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".live",
            len: 0x20,
        },
        Run {
            at: 0x24,
            field: ".depth",
            len: 0x4,
        },
    ];
}

impl Laid for std::cell::RefCell<WindscreenDropWork> {
    const START: usize = 0x814772;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".drift",
            len: 0x8,
        },
        Run {
            at: 0x50,
            field: ".curve",
            len: 0x47C,
        },
        Run {
            at: 0x4FC,
            field: ".setup_axes",
            len: 0x38,
        },
        Run {
            at: 0x538,
            field: ".cell",
            len: 0x4E0,
        },
    ];
}

impl Laid for std::cell::RefCell<WindscreenDropVars> {
    const START: usize = 0x816192;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".scale",
            len: 0x2C,
        },
        Run {
            at: 0x44,
            field: ".kept_place",
            len: 0x30,
        },
        Run {
            at: 0x8C,
            field: ".drift",
            len: 0x18,
        },
        Run {
            at: 0xA8,
            field: ".windscreen_flakes_cleared",
            len: 0x18044,
        },
        Run {
            at: 0x180F4,
            field: ".axes_k",
            len: 0x18,
        },
        Run {
            at: 0x18110,
            field: ".side",
            len: 0x18,
        },
        Run {
            at: 0x18134,
            field: ".turn",
            len: 0x24,
        },
        Run {
            at: 0x18164,
            field: ".adjugate",
            len: 0x24,
        },
        Run {
            at: 0x18194,
            field: ".decay",
            len: 0x1C,
        },
    ];
}

impl Laid for std::cell::RefCell<WindscreenFlakeTiming> {
    const START: usize = 0x89CA30;
    const RUNS: &'static [Run] = &[Run {
        at: 0x0,
        field: ".frames",
        len: 0xC,
    }];
}

impl Laid for std::cell::RefCell<WindscreenFlakeTables> {
    const START: usize = 0x89CACA;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".curve",
            len: 0x438,
        },
        Run {
            at: 0x450,
            field: ".axes",
            len: 0x6C,
        },
        Run {
            at: 0x4C8,
            field: ".corners",
            len: 0x30,
        },
        Run {
            at: 0x51C,
            field: ".points",
            len: 0x184,
        },
    ];
}

impl Laid for std::cell::RefCell<WindscreenFlakeState> {
    const START: usize = 0x8BC18A;
    const RUNS: &'static [Run] = &[
        Run {
            at: 0x0,
            field: ".unused_done",
            len: 0xD0,
        },
        Run {
            at: 0xD4,
            field: ".scaled_setting",
            len: 0x8,
        },
    ];
}

// The stores' fields in order, each once: what the runs above name, and what the tests'
// byte images are made of.
plain_fields!(CornerSlopes { slopes });

impl PlainLeaf for crate::memory::MemoryList {
    fn byte_len(&self) -> usize {
        16
    }
    fn dump(&self, out: &mut Vec<u8>) {
        for word in [self.head, self.total, self.cursor, self.remaining] {
            word.dump(out);
        }
    }
    fn load(&mut self, from: &mut &[u8]) {
        for word in [
            &mut self.head,
            &mut self.total,
            &mut self.cursor,
            &mut self.remaining,
        ] {
            word.load(from);
        }
    }
}

impl PlainLeaf for Slope {
    fn byte_len(&self) -> usize {
        4 + self.values.byte_len()
    }
    fn dump(&self, out: &mut Vec<u8>) {
        self.slope.dump(out);
        self.values.dump(out);
    }
    fn load(&mut self, from: &mut &[u8]) {
        self.slope.load(from);
        self.values.load(from);
    }
}
plain_fields!(QuadWork {
    place,
    light_turned,
    matrix,
    sides,
    frame,
    corner,
    ratio,
    size,
    start,
    step,
    low,
    high,
    middle,
    slope,
    spread,
    way,
    corners
});
plain_fields!(DrawWork {
    profile_work,
    half,
    sprite_half,
    ends_scale,
    turned,
    second,
    sides,
    step,
    near,
    uv_k,
    z_k
});
plain_fields!(ViewVars {
    heading,
    step,
    facing,
    cleared,
    ribbon_way,
    first_end_half_width,
    second_end_half_width,
    turned_points
});
plain_fields!(MaskBlocks {
    seen,
    list_a,
    mask,
    list_b,
    bmask,
    junk
});
plain_fields!(PictureCopy { list, copy, paths });
plain_fields!(PongState {
    box_sides,
    ball,
    ball_way,
    ball_size,
    saved_bat,
    bat,
    bat_size,
    ball_centre,
    bat_centre,
    difference,
    steps,
    digit_patterns,
    best,
    hits,
    digit_at
});
plain_fields!(PongRules {
    start,
    walls,
    centre,
    nudge,
    way_scale,
    cell_step,
    cell_size,
    box_places,
    near,
    setup_places
});
plain_fields!(RainState {
    drawn,
    drift_since,
    drift_wait,
    drift_target,
    drift_pace,
    drift_halves,
    view_place,
    view_matrix,
    motion,
    moves,
    last_views,
    drift,
    drops,
    noise,
    kept,
    edge_a,
    edge_b,
    ends,
    depth,
    depth_scale,
    point_scale,
    point,
    view,
    matrix_copy,
    turned,
    second
});
plain_fields!(RingWork {
    list,
    cursor,
    block,
    top,
    fade,
    life,
    extent,
    direction,
    strength,
    rate,
    facing,
    near,
    whole,
    count,
    away,
    turned
});
plain_fields!(MarksClock {
    started,
    last,
    frame_ticks,
    ticks_scaled,
    sixteenth,
    quarter,
    reciprocal,
    reciprocal_scaled,
    now,
    before,
    settings_copies
});
plain_fields!(SnowTables {
    randoms,
    remainders,
    spreads
});
plain_fields!(SnowState {
    wide_turn,
    cleared,
    filled,
    wide_focal,
    quad_a,
    inverses,
    quad_b,
    quad_c,
    minus_ones,
    last_clock,
    view_place,
    view_matrix,
    fall,
    drawn,
    count_copy,
    flakes,
    depth,
    inverse,
    point,
    view,
    matrix_copy,
    turned
});
plain_fields!(SnowCurveVars {
    curve_vars,
    first,
    records
});
plain_fields!(SnowLight {
    light_place,
    light_way,
    fade_delta,
    fade_unit,
    fade_index,
    fade_colours,
    fade_step,
    fade_inverses,
    fade_scaled,
    kept,
    dot,
    curve_scale,
    curve_damp,
    smooth_weights,
    ramp_by,
    spread_scale,
    spread_base,
    divisors,
    record_values,
    quad_first,
    light_source,
    light_source_way,
    rhw,
    uv,
    fall_k,
    height,
    side,
    u_offset,
    v
});
plain_fields!(ShapeTilt {
    tilt,
    sine,
    cosine,
    length,
    unit,
    point
});
plain_fields!(MarksFloats {
    pull_limit,
    burst_direction_k,
    minus_eighth,
    half,
    twentieth,
    fifth,
    three_tenths,
    one,
    three,
    sixteen,
    thirty_two,
    hundred_twenty_eight,
    two_fifty_five,
    two_fifty_six,
    two_fifty_seven,
    quarter,
    eighth,
    sixteenth,
    surface_edge,
    surface_pixel,
    thirty_second,
    particle_13_place_k,
    fixed_16_scale,
    seven_hundred,
    hundred,
    two_thousand,
    over_65536,
    spread_scale
});
plain_fields!(MarksKindFloats {
    other,
    fading,
    kind_floats,
    kind_float,
    running
});
plain_fields!(KeptView {
    first_sine_cosine,
    first_angle,
    second_sine_cosine,
    second_angle,
    pushed,
    kept_a,
    last,
    kept_b,
    kept_c,
    step,
    length,
    unit,
    vector
});
impl PlainLeaf for VectorSource {
    fn byte_len(&self) -> usize {
        4 + self.vector.byte_len() + self.scaled.byte_len()
    }
    fn dump(&self, out: &mut Vec<u8>) {
        self.factor.dump(out);
        self.vector.dump(out);
        self.scaled.dump(out);
    }
    fn load(&mut self, from: &mut &[u8]) {
        self.factor.load(from);
        self.vector.load(from);
        self.scaled.load(from);
    }
}
plain_fields!(WindscreenDropState {
    live,
    clock,
    facing,
    cell,
    frames,
    rate,
    spawn_rate,
    depth
});
plain_fields!(WindscreenDropWork {
    drift,
    curve,
    radii,
    inverse,
    shares,
    place,
    axes,
    setup_axes,
    screen,
    cell,
    corners,
    scaled,
    points,
    cursor,
    whole
});
plain_fields!(WindscreenDropVars {
    scale,
    place,
    started,
    moved,
    spare,
    kept_place,
    kept_move,
    view_move,
    move_change,
    drift,
    ease,
    steps,
    buffer,
    windscreen_flakes_cleared,
    items,
    done,
    factors,
    curve_a,
    curve_b,
    step_c,
    step_d,
    top_k,
    per_vertex,
    axes_k,
    side,
    frame_k,
    spawn_k,
    share_k,
    random,
    turn,
    adjugate,
    decay,
    angle,
    result_k
});
plain_fields!(WindscreenFlakeTiming {
    frames,
    rate,
    spawn_rate
});
plain_fields!(WindscreenFlakeTables {
    curve,
    radii,
    inverse,
    lengths,
    place,
    axes,
    scaled_by_radius,
    half_axes,
    scaled_axes,
    corners,
    points,
    cursor
});
plain_fields!(WindscreenFlakeState {
    unused_done,
    curve_ends,
    steps,
    step_angle,
    rate_share,
    length_divisors,
    share,
    places,
    unread_floats,
    unread_dwords,
    axis_factors,
    halves,
    unread_rhw,
    setup_places,
    run_places,
    fade,
    far,
    tile_offset_k,
    rate_constants,
    share_k,
    spawn_random,
    pick_random,
    scaled_setting,
    unread_limit
});

#[cfg(test)]
mod tests {
    use super::*;

    /// The runs are the whole store, in order, with nothing between them: each begins where
    /// the last ended, at its field, and the last ends where the store does.
    fn covered<T: Laid>() {
        let name = std::any::type_name::<T>();
        let store = T::zeroed();
        let mut next = 0;
        for r in T::RUNS {
            assert_eq!(
                field_start(&*store, r.field),
                Some(next),
                "{name} {}",
                r.field
            );
            next += r.len;
        }
        assert_eq!(next, image(&*store).len(), "{name}");
    }

    #[test]
    fn runs_cover_the_stores() {
        covered::<std::cell::RefCell<CornerSlopes>>();
        covered::<std::cell::RefCell<QuadWork>>();
        covered::<std::cell::RefCell<DrawWork>>();
        covered::<std::cell::RefCell<ViewVars>>();
        covered::<std::cell::RefCell<MaskBlocks>>();
        covered::<std::cell::RefCell<PictureCopy>>();
        covered::<std::cell::RefCell<PongState>>();
        covered::<std::cell::RefCell<PongRules>>();
        covered::<std::cell::RefCell<RainState>>();
        covered::<std::cell::RefCell<RingWork>>();
        covered::<std::cell::RefCell<MarksClock>>();
        covered::<std::cell::RefCell<SnowTables>>();
        covered::<std::cell::RefCell<SnowState>>();
        covered::<std::cell::RefCell<SnowCurveVars>>();
        covered::<std::cell::RefCell<SnowLight>>();
        covered::<std::cell::RefCell<ShapeTilt>>();
        covered::<std::cell::RefCell<MarksFloats>>();
        covered::<std::cell::RefCell<MarksKindFloats>>();
        covered::<std::cell::RefCell<KeptView>>();
        covered::<std::cell::RefCell<WindscreenDropState>>();
        covered::<std::cell::RefCell<WindscreenDropWork>>();
        covered::<std::cell::RefCell<WindscreenDropVars>>();
        covered::<std::cell::RefCell<WindscreenFlakeTiming>>();
        covered::<std::cell::RefCell<WindscreenFlakeTables>>();
        covered::<std::cell::RefCell<WindscreenFlakeState>>();
    }
}

/// The marks' settings as the recorded assembly laid them: one run from the block's first byte,
/// the fields in order with nothing between them. The record is a plain record walked by its own
/// field walk (`PlainRecord::visit` for the bytes out, `fill` for the bytes in).
mod settings {
    use super::{Laid, Run};
    use crate::effects::asm_fields::{Fields, Leaf};
    use crate::memory::cells::{CellVisitor, ZeroCells};
    use crate::memory::plain_record::PlainRecord;
    use crate::race::effects_settings_store::EffectsSettings;
    use std::cell::RefCell;

    /// Collects the bytes of every run the walk reports.
    struct Bytes(Vec<u8>);

    impl CellVisitor for Bytes {
        fn enter(&mut self, _: &'static str) {}
        fn index(&mut self, _: usize) {}
        fn leave(&mut self) {}
        fn leaf(&mut self, bytes: &[u8]) {
            self.0.extend_from_slice(bytes);
        }
    }

    impl Leaf for RefCell<EffectsSettings> {
        fn byte_len(&self) -> usize {
            size_of::<EffectsSettings>()
        }
        fn dump(&self, out: &mut Vec<u8>) {
            let mut bytes = Bytes(Vec::new());
            self.borrow().visit(&mut bytes);
            out.extend_from_slice(&bytes.0);
        }
        fn load(&self, from: &mut &[u8]) {
            let mut at = 0;
            self.borrow_mut().fill(from, &mut at);
            *from = &from[at..];
        }
    }

    impl Fields for RefCell<EffectsSettings> {
        fn starts(&self) -> Vec<(&'static str, usize)> {
            vec![(".settings_text", 0)]
        }
        fn zeroed() -> Box<Self> {
            Box::new(RefCell::new(ZeroCells::ZERO))
        }
    }

    impl Laid for RefCell<EffectsSettings> {
        const START: usize = crate::effects::asm_test::START;
        const RUNS: &'static [Run] = &[Run {
            at: 0,
            field: ".settings_text",
            len: size_of::<EffectsSettings>(),
        }];
    }
}
