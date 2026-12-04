//! The cars as the race's drawing sees them: a snapshot of what the physics owns in each car
//! block, taken once at the start of a frame's drawing (`take`, from `draw_race_scene`). The
//! physics does not run while a frame is drawn, so the values are the blocks' own; what the
//! drawing keeps in the blocks itself (the parts' matrices, the lights' states, the map's
//! scroll, the skid slots, ...) and the values the two hand to each other (the notices, the
//! parts' damage limits) are not here and are still read from the blocks.
//!
//! The game's thread holds the snapshot as a plain record (`FrameCars`); a drawing scope lends the
//! parts a copy of it (`LentCars`), and `FrameCarsRef` is what a reader holds of either.
//!
//! With `RC2K_FRAME_VIEW_CHECK` the snapshot is compared with the blocks at the end of the
//! drawing: a field the drawing changed is logged (it would not belong here).

use crate::errors::BadInput;
use crate::memory::session::GameThread;
use crate::physics::car_store::Car;
use crate::race::blocks_store::BLOCK_COUNT;
use crate::race::owner::Race;
use std::cell::{Ref, RefCell};
use std::ops::Deref;

/// Whether a field of a car block and the snapshot's copy of it hold the same bits.
trait SameBits {
    fn same_bits(&self, other: &Self) -> bool;
}

macro_rules! same_bits_by_value {
    ($($word:ty),*) => {$(
        impl SameBits for $word {
            fn same_bits(&self, other: &Self) -> bool {
                self == other
            }
        }
    )*};
}
same_bits_by_value!(u32, i32, bool, rc2k_core::race::cars::DriverKind);

impl SameBits for f32 {
    fn same_bits(&self, other: &Self) -> bool {
        self.to_bits() == other.to_bits()
    }
}

impl<T: SameBits, const N: usize> SameBits for [T; N] {
    fn same_bits(&self, other: &Self) -> bool {
        self.iter().zip(other).all(|(a, b)| a.same_bits(b))
    }
}

/// `car_view! { plain { fields of the car block's own types } flags { fields of the block that
/// the snapshot keeps as bools } places { fields of three floats that the snapshot keeps as the
/// integer places they are } }`: the snapshot's record and its two operations, from the one
/// list.
macro_rules! car_view {
    (plain {$($field:ident: $t:ty,)*} flags {$($flag:ident,)*} places {$($place:ident,)*}) => {
        /// One car's physics-owned fields (named and typed as in `physics::car_store::Car`; the
        /// words the drawing only tests are bools).
        #[derive(Clone, Copy)]
        pub struct CarView {
            $(pub $field: $t,)*
            $(pub $flag: bool,)*
            $(pub $place: [u32; 3],)*
        }

        impl CarView {
            /// The fields of `car`.
            fn of(car: &Car) -> Self {
                CarView {
                    $($field: car.$field,)*
                    $($flag: car.$flag != 0,)*
                    $($place: car.$place.map(f32::to_bits),)*
                }
            }

            /// The fields that differ from `car`'s.
            fn changed(&self, car: &Car) -> Vec<&'static str> {
                let mut out = Vec::new();
                $(if !self.$field.same_bits(&car.$field) {
                    out.push(stringify!($field));
                })*
                $(if self.$flag != (car.$flag != 0) {
                    out.push(stringify!($flag));
                })*
                $(if self.$place != car.$place.map(f32::to_bits) {
                    out.push(stringify!($place));
                })*
                out
            }
        }
    };
}

car_view! {
    plain {
    car_kind: u32,
    crash_matrix: [f32; 16],
    car_inverse_matrix: [f32; 16],
    camera_view: u32,
    camera_switch_share: f32,
    option_bits: u32,
    parts_present: u32,
    driver_kind: rc2k_core::race::cars::DriverKind,
    lights_on: bool,
    camera_mode_is_2_or_3: bool,
    view_covered: bool,
    electrics_damage: f32,
    engine_speed: f32,
    engine_sound_speed_int: u32,
    gear: i32,
    checkpoint: u32,
    car_heading: u32,
    stage_time: u32,
    time_left: u32,
    run_ticks: u32,
    splits_passed: u32,
    split_times: [u32; 16],
    split_gaps: [u32; 7],
    pace_gaps_eased: [u32; 2],
    mode2_place: u32,
    false_start_count: u32,
    car_event_position: u32,
    car_event_count: u32,
    car_event_codes: [u32; 8],
    two_car_place: u32,
    eased_value: u32,
    step_clock: u32,
    tyre_change_state: u32,
    light_colour: u32,
    start_slot_value: u32,
    drive_speed_a: f32,
    drive_speed_b: f32,
    brake: u32,
    electrical_failures: [bool; 7],
    steer_angle_visual: u32,
    driven_wheel_turns: [u32; 2],
    wheel_spring_force: [u32; 4],
    wheel_squeeze: [f32; 4],
    skid_grip: [f32; 2],
    wheel_ground_x: [u32; 4],
    wheel_ground_height: [u32; 4],
    wheel_ground_z: [u32; 4],
    surface_noise_a: u32,
    surface_noise_b: u32,
    }
    flags {
    }
    places {
        position,
    }
}

/// The snapshot of every car, as held between `take` and `release`.
#[derive(Clone)]
struct CarViews([CarView; BLOCK_COUNT]);

const NONE_HELD: BadInput = BadInput("a car's snapshot read outside the race's drawing");
const PAST_THE_BLOCKS: BadInput = BadInput("a car past the blocks");

/// The snapshot as the game's thread holds it, kept by the frame owner (`Frame::cars`): none
/// outside a frame's drawing. Borrowed for one statement at a time.
pub struct FrameCars(GameThread<RefCell<Option<CarViews>>>);

impl FrameCars {
    pub const fn new() -> Self {
        FrameCars(GameThread::new(RefCell::new(None)))
    }

    /// Car `n`'s snapshot. Refused outside a frame's drawing (no snapshot held) or past the
    /// blocks.
    pub fn car(&self, n: usize) -> Result<CarRef<'_>, BadInput> {
        FrameCarsRef::from(self).car(n)
    }

    /// A copy of the snapshot for a drawing scope's parts.
    pub fn lend(&self) -> LentCars {
        LentCars(self.0.get().borrow().clone())
    }
}

/// A copy of the snapshot lent to the parts of one drawing scope, as it stood when the scope
/// opened.
pub struct LentCars(Option<CarViews>);

/// The snapshot as one reader finds it: the game's thread's own, or a drawing part's copy.
#[derive(Clone, Copy)]
pub enum FrameCarsRef<'a> {
    Store(&'a FrameCars),
    Copy(&'a LentCars),
}

impl<'a> FrameCarsRef<'a> {
    /// Car `n`'s snapshot. Refused outside a frame's drawing (no snapshot held) or past the
    /// blocks.
    pub fn car(self, n: usize) -> Result<CarRef<'a>, BadInput> {
        match self {
            Self::Store(store) => Ref::filter_map(store.0.get().borrow(), |held| {
                held.as_ref().and_then(|views| views.0.get(n))
            })
            .map(CarRef::Store)
            .map_err(|held| {
                if held.is_none() {
                    NONE_HELD
                } else {
                    PAST_THE_BLOCKS
                }
            }),
            Self::Copy(lent) => lent
                .0
                .as_ref()
                .ok_or(NONE_HELD)?
                .0
                .get(n)
                .map(CarRef::Copy)
                .ok_or(PAST_THE_BLOCKS),
        }
    }
}

impl<'a> From<&'a FrameCars> for FrameCarsRef<'a> {
    fn from(store: &'a FrameCars) -> Self {
        Self::Store(store)
    }
}

impl<'a> From<&'a LentCars> for FrameCarsRef<'a> {
    fn from(copy: &'a LentCars) -> Self {
        Self::Copy(copy)
    }
}

/// A car's snapshot held while it is read: a borrow of the store's, or a part's copy.
pub enum CarRef<'a> {
    Store(Ref<'a, CarView>),
    Copy(&'a CarView),
}

impl Deref for CarRef<'_> {
    type Target = CarView;

    fn deref(&self) -> &CarView {
        match self {
            Self::Store(view) => view,
            Self::Copy(view) => view,
        }
    }
}

/// The snapshot held while it lives: `take` at its making, `release` when dropped (on every
/// way out of the drawing).
pub struct Held<'a>(&'a Race);

impl<'a> Held<'a> {
    pub fn take(race: &'a Race) -> Self {
        take(race);
        Held(race)
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        release(self.0);
    }
}

/// The snapshot of every car block (on the game's thread, before any view is drawn).
fn take(race: &Race) {
    let blocks = &race.car_blocks().cars;
    let views = CarViews(std::array::from_fn(|n| CarView::of(&blocks[n])));
    *race.frame.cars.0.get().borrow_mut() = Some(views);
}

/// The drawing is over: the snapshot no longer read (and, with `RC2K_FRAME_VIEW_CHECK`, compared
/// with the blocks).
fn release(race: &Race) {
    let held = race.frame.cars.0.get().borrow_mut().take();
    static CHECK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*CHECK.get_or_init(|| std::env::var_os("RC2K_FRAME_VIEW_CHECK").is_some()) {
        return;
    }
    let Some(held) = held else {
        return;
    };
    let blocks = &race.car_blocks().cars;
    for (n, (view, car)) in held.0.iter().zip(blocks).enumerate() {
        let changed = view.changed(car);
        if !changed.is_empty() {
            crate::program_log::log(&format!(
                "frame_view: the drawing changed car {n}'s {}",
                changed.join(", ")
            ));
        }
    }
}
