//! The marks' settings: the record the race hands the effects (`effects::init_marks`, flagged in
//! `marks_settings`, `SETTINGS`) and the effects read every frame: a head the race's views and
//! `drive::set_listener` write, the eight cars' records (`effects::init_mark_step` copies them),
//! and a tail of the listener's figures and switches. One record, between the replay viewer's panel
//! and the kind tables.

use crate::errors::BadInput;
use crate::memory::cells::ZeroCells;
use crate::memory::{HeldList, MemoryList};
use crate::race::blocks_store::CarBlocks;
use crate::race::car_parts_store::CarParts;

/// A car's record in the settings (0x4C8 bytes; `effects::blocks`, `effects::cars_particles`,
/// `effects::morph_object_points`, `effects::tidy_marks` work on it). Names are readings from what
/// writes the record (`drive::share_car_state`, from the car block) and what reads it. The five
/// wheel and body records (0x48 bytes each) are `MarkRecord`s; the tail after them is the lines'
/// and the point morphs' part (`CAR_BLOCK`).
#[cfg_attr(test, repr(C))]
#[derive(Clone, rc2k_derive::ZeroCells, rc2k_derive::PlainRecord)]
pub struct CarEffects {
    /// Whether the streaks are drawn (the first car's is the one `effects::run_ribbons`
    /// asks).
    pub streaks_on: u32,
    /// The car's model (`effects::cars_particles` refuses 34 or more); the light record's
    /// number.
    pub model: u32,
    /// The engine speed (a float), the strength of the kind 13 particles.
    pub engine_speed: f32,
    /// The four axles' whole numbers (the light record's `axles`).
    pub axles: [u32; 4],
    /// The car's tag (the light colour; 24 bits of it go on the ring entries).
    pub tag: u32,
    /// Not read.
    pub unread_20: u32,
    /// The car block (handle) whose whole matrix is used; 0 for none.
    pub whole_block: u32,
    /// The car block (handle) whose part matrices are used; 0 for none.
    pub parts_block: u32,
    /// The gear notice (copied from the sound object).
    pub gear_notice: u32,
    /// The countdown after a reset (the emitters wait it out; 8 at the start).
    pub reset_wait: u32,
    /// Where the exhaust ends (`rc2k_core::race::exhausts`; `drive::share_car_state`).
    pub exhaust: [f32; 3],
    /// The car's place (the whole matrix's translation, as of the last frame).
    pub last_place: [f32; 3],
    /// The car's motion (the mean of the four steps).
    pub motion: [f32; 3],
    /// The last four steps (this frame's first), three floats each.
    pub steps: [[f32; 3]; 4],
    /// The car's pace (a whole number after `cars_particles`).
    pub pace: u32,
    /// Not read.
    pub unread_8c: u32,
    /// The rate the emitters' gates add (after `cars_particles`); the body's size.
    pub rate: u32,
    /// The car's inverse matrix (`adjugate_matrix` of the whole one: the turn first, then the
    /// translation).
    pub matrix: [f32; 15],
    /// Not read.
    pub unread_d0: u32,
    /// The four wheels' records, then the body's.
    pub records: [MarkRecord; RECORDS],
    /// The object the lines and morphs work on.
    pub object: u32,
    /// The second object (the morphs' other end).
    pub second_object: u32,
    /// The morph's start (zeroed by `drive::share_car_state`).
    pub morph_start: u32,
    /// The morph's kept figure (`effects::morph_object_points`).
    pub morph_kept: u32,
    /// Three floats `drive::share_car_state` zeroes.
    pub morph_floats: [f32; 3],
    /// The face sums of the kinds 1 to 6 (`effects::lines`); the car block's wake counts.
    pub face_sums: [u32; 6],
    /// The shares made from them.
    pub face_shares: [u32; 6],
    /// The list (16 bytes: a `MemoryList`) the block's point table is counted on
    /// (`effects::lines::BLOCK_POINTS`).
    pub points_list: [u32; 4],
    /// Not read.
    pub unread_298: [u32; 12],
    /// The number of the table taken for the block's points (1 + the car's).
    pub point_block: u32,
    /// The eight factors of the morph (the car block's octant marks).
    pub factors: [f32; 8],
    /// The factors kept by the morph.
    pub kept_factors: [f32; 8],
    /// The eight slots' kinds (the low byte).
    pub slot_kinds: [u32; 8],
    /// The slots' line sums.
    pub slot_sums: [u32; 8],
    /// The slots' shares.
    pub slot_shares: [u32; 8],
    /// The 0x11 kinds (the low byte).
    pub kinds: [u32; 0x11],
    /// Not read.
    pub unread_3b0: [u32; 0x11],
    /// The kinds' line sums.
    pub kind_sums: [u32; 0x11],
    /// The kinds' shares.
    pub kind_shares: [u32; 0x11],
    /// The kinds' point counts.
    pub kind_counts: [u32; 0x11],
    /// The two levels `drive::share_car_state` keeps.
    pub levels: [u32; 2],
}

/// A wheel's or the body's record inside a car's (0x48 bytes): what the emitters keep per wheel.
/// Names are readings.
#[cfg_attr(test, repr(C))]
#[derive(Clone, rc2k_derive::ZeroCells, rc2k_derive::PlainRecord)]
pub struct MarkRecord {
    /// A flag the body's emitter flips each time (bit 0 the side).
    pub flip: u32,
    /// The pace counter the emitters' rate gates keep (an integer count, or a float remainder
    /// after `emit_rolling_dust`).
    pub pace: u32,
    /// Read and written by no code; keeps the record's 0x48 bytes (the size the tests assert).
    #[hash_path = "reserved_8"]
    pub padding_after_pace: u32,
    /// The driven wheels' speed (the block's `drive_speed_a` / `_b` for the front / rear pair
    /// of wheel records; `emit_rolling_dust`, the bursts, kind 6, kind 21); the body's is
    /// cleared.
    pub driven_speed: f32,
    /// The car's local velocity x, sideways (the body's: `velocity[0]`), copied by
    /// `drive::share_car_state`; the emitters' gates test it for 0.
    pub local_velocity_x: f32,
    /// The local velocity y, always written 0 by `drive::share_car_state`; read by nothing.
    pub local_velocity_y: u32,
    /// The car's local velocity z, forward (the body's: `velocity[2]`), copied by
    /// `drive::share_car_state`; the emitters' gates test it for 0.
    pub local_velocity_z: f32,
    /// The surface kind the emitters go by (copied by `drive::share_car_state`).
    pub kind: u32,
    /// The surface flags (copied by `drive::share_car_state`); bits 6 and up count entries.
    pub flags: u32,
    /// The second flags word (copied by `drive::share_car_state`); bits 6 and up count entries.
    pub flags2: u32,
    /// The kind of the surface under the wheel.
    pub under_kind: u32,
    pub under_flags: u32,
    /// The second flags of the surface under the wheel.
    pub under_flags2: u32,
    /// The chance (a float) the surface under the wheel becomes the current one.
    pub chance: f32,
    /// The body's size figure (`emit_body_contact_particles`).
    pub size: f32,
    /// The wheel's place (three floats, turned by `emit_car_particles`).
    pub place: [f32; 3],
}

/// Where the car's records begin.
#[cfg(test)]
const RECORDS_AT: usize = 0xD4;
/// The records a car has: four wheels, then the body.
pub const RECORDS: usize = 5;

#[cfg(test)]
const _: () = assert!(std::mem::size_of::<MarkRecord>() == 0x48);
#[cfg(test)]
const _: () = assert!(std::mem::size_of::<CarEffects>() == CAR_LEN);
#[cfg(test)]
const _: () = assert!(std::mem::offset_of!(CarEffects, records) == RECORDS_AT);

impl MarkRecord {
    /// The surface under the wheel becomes the current one (`under_kind`, `under_flags`,
    /// `under_flags2` into `kind`, `flags`, `flags2`).
    pub fn take_surface(&mut self) {
        self.kind = self.under_kind;
        self.flags = self.under_flags;
        self.flags2 = self.under_flags2;
    }
}

/// A car record's length.
pub const CAR_LEN: usize = 0x4C8;
/// The cars the record has room for.
pub const CARS: usize = 8;

#[derive(Clone, rc2k_derive::ZeroCells, rc2k_derive::PlainRecord)]
pub struct EffectsSettings {
    /// A 2-byte tab text that `effects::init_mark_step` takes a pointer to in place (probably
    /// the settings' text path start).
    pub settings_text: u32,
    /// Set by `drive::finish_timing` when the race ends, cleared twice by
    /// `drive::finish_race`; also read by `effects::run_particles`.
    pub race_done: u32,
    /// The view's marks layout (`race::frame_views`).
    pub marks_layout: u32,
    /// This view's marks show (`race::frame_views`).
    pub own_marks_shown: u32,
    /// The other view's marks show; `drive::race_init` sets it (`race::frame_views`).
    pub other_marks_shown: u32,
    /// [0] read and written by no code; [1] the marks were just set up:
    /// `effects::init_marks` sets it to 1, `effects::frame_marks` copies it into the clock's
    /// `settings_copies[0]` and clears it after the frame's view step.
    pub fresh_marks_flags: [u32; 2],
    /// ..: the view's place negated, three whole numbers (`drive::set_listener`).
    pub listener_place: [u32; 3],
    /// ..: the view's turn matrix, nine floats (`drive::set_listener`).
    pub listener_turn: [f32; 9],
    /// Copied after the loading picture (`race::single_rally`).
    pub after_loading_copy: u32,
    /// The viewed car's `marks_count` is 0x10 or more; starts as 1 (`drive::set_listener`).
    pub listener_near: u32,
    /// [0] read and written by no code; [1] copied into the snow light's `kept` word
    /// by `effects::run_snow` (never written: it keeps its first value).
    pub snow_light_words: [u32; 2],
    /// A copy of the race's cars (`effects::init_mark_step`).
    pub cars_copy: u32,
    /// The cars' records.
    pub cars: [CarEffects; CARS],
    /// The viewed car's `engine_speed` (float), copied by `drive::set_listener`.
    pub engine_speed_copy: f32,
    /// The viewed car's `engine_speed_scaled` (float), copied by `drive::set_listener`.
    pub engine_speed_scaled_copy: f32,
    /// The number of the work car's windscreen files (`effects::init_mark_step`). The effects' marks kind
    /// (`effects::init_marks` refuses 0x22 or more).
    pub mark_car_file_number: u32,
    /// ..: the viewed car's `position` (three whole numbers) as floats
    /// (`drive::set_listener`).
    pub listener_car_place: [f32; 3],
    /// The count of the settings' objects (1 in the mark set-up, `effects::init_mark_step`; the
    /// effects' splines and shapes read that many objects from here on, through the fields after it
    /// for a count past 1).
    pub object_count: i32,
    /// The settings' first object (0x50 in the mark set-up, `effects::init_mark_step`).
    pub first_object: u32,
    /// Objects 1 to 7 of the settings' object list (`object`); nothing sets them.
    #[hash_path = "reserved_20"]
    pub objects_1_to_7: [u32; 7],
    /// The car's visual steering angle / 2^29 plus the listener camera's value
    /// (`drive::set_listener`). The effects: the splines' size (`effects::place_spline`).
    pub listener_scale: f32,
    /// Objects 9 to 15 of the settings' object list (`object`); nothing sets them.
    #[hash_path = "reserved_40"]
    pub objects_9_to_15: [u32; 7],
    /// The car's gear-changed flag kept when set (the car's copy is cleared), 0 while the
    /// replay still frame is shown (`drive::set_listener`). The effects: a spline switch cleared
    /// when used (`effects::run_splines`).
    pub spline_gear_changed: u32,
    /// 1 while the car's handbrake is on, 0 while the replay still frame is shown
    /// (`drive::set_listener`). The effects: a spline switch (`effects::run_splines`).
    pub spline_handbrake: u32,
    /// 1 after the race sound objects are shared, else 0 (`drive::share_all_cars`). The
    /// effects: the mask switch (`effects::swap_mask`).
    pub sound_objects_shown: u32,
    /// ..: the first light point turned, x negated, as whole numbers
    /// (`drive::set_listener`). Written with the next three groups as 12 dwords.
    pub light_point_a_negated: [u32; 3],
    /// ..: the first light point turned (`drive::set_listener`).
    pub light_point_a: [u32; 3],
    /// ..: the second light point turned, x negated (`drive::set_listener`).
    pub light_point_b_negated: [u32; 3],
    /// ..: the second light point turned (`drive::set_listener`).
    pub light_point_b: [u32; 3],
    /// Surface noise a << 2 while the mirror is wanted, else 0 (`drive::set_listener`);
    /// the windscreen drops' rate factor (`effects::windscreen_drops_top`).
    pub windscreen_drops_rate_factor: u32,
    /// Twice the car's surface noise a (`drive::set_listener`). The effects: the
    /// windscreen drops wanted (`effects::windscreen_drops_frame`).
    pub windscreen_drops_wanted: u32,
    /// Surface noise b >> 3 while the mirror is wanted, else 0 (`drive::set_listener`);
    /// the windscreen flakes' rate factor (`effects::windscreen_flakes_frame`,
    /// `effects::draw_plane`).
    pub windscreen_flakes_rate_factor: u32,
    /// Always 1 (`drive::set_listener`). The effects: the windscreen drops and flakes on
    /// (`effects::windscreen_drops_top`, `effects::windscreen_flakes_frame`).
    pub windscreen_wet: u32,
    /// Always 0 (`drive::set_listener`); the mask number `effects::run_shapes` picks with.
    pub mask_number: u32,
    /// 0 while a surface noise sounds and the mirror is wanted, else 1
    /// (`drive::set_listener`); `effects::run_shapes` tests it for 1.
    pub mask_rate_switch: u32,
    /// An unnamed setting; the effects: a number `effects::scale_setting` scales.
    pub setting_to_scale: u32,
    /// ..: the listener's first figures (`drive::set_listener`). The effects: the lens
    /// flare's strength, then its place on the screen (`effects::draw_lens_flare`).
    pub listener_figures: [u32; 3],
    /// The car's surface noise b times 8 (`drive::set_listener`), the snow flakes' count.
    /// The effects: the snow's flakes (`effects::run_snow`).
    pub snow_flakes: u32,
    /// Twice the car's surface noise a (`drive::set_listener`), the rain drops' count. The
    /// effects: the rain's drops (`effects::run_rain`).
    pub rain_drops: u32,
}

impl EffectsSettings {
    /// The marks' settings as the game starts: the listener's figures, the cars' streak switches
    /// and the windscreen defaults.
    pub const fn new() -> Self {
        EffectsSettings {
            settings_text: 9,
            listener_turn: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            listener_near: 1,
            snow_light_words: [1; 2],
            cars_copy: 1,
            cars: [const {
                CarEffects {
                    streaks_on: 1,
                    ..ZeroCells::ZERO
                }
            }; 8],
            light_point_a_negated: [0xFFFF0000, 0x8000, 0x20000],
            light_point_a: [0x10000, 0x8000, 0x20000],
            light_point_b_negated: [0x10000, 0xFFFF8000, 0x20000],
            light_point_b: [0xFFFF0000, 0xFFFF8000, 0x20000],
            windscreen_drops_rate_factor: 0x3C,
            windscreen_drops_wanted: 0x64,
            windscreen_wet: 1,
            mask_number: 4,
            setting_to_scale: 1,
            listener_figures: [1; 3],
            ..ZeroCells::ZERO
        }
    }
}

/// Car `car`'s `points_list` as a held memory list, read and written whole through the settings'
/// cell: the allocator's functions take it, and each call borrows the settings only for the read
/// or the write.
pub struct CarPointsList<'a> {
    settings: &'a std::cell::RefCell<EffectsSettings>,
    car: usize,
}

impl<'a> CarPointsList<'a> {
    /// The list of car `car` of `settings`; the car must be one of the eight.
    pub fn new(settings: &'a std::cell::RefCell<EffectsSettings>, car: usize) -> Self {
        assert!(car < CARS, "a car past the eight");
        Self { settings, car }
    }
}

impl HeldList for CarPointsList<'_> {
    fn get(&self) -> MemoryList {
        self.settings.borrow().cars[self.car].points_list()
    }

    fn set(&self, list: MemoryList) {
        self.settings.borrow_mut().cars[self.car].set_points_list(list);
    }
}

/// The part of each car record the lines, the point morphs and the tidy-up work on: its offset in
/// the car's record, which starts after the settings' leading fields.
pub const CAR_BLOCK: u32 = 0x29C - 0x60;

/// A car record by handle (`effects::emitters`' `car`, a ring entry's car): `CAR_TAG | n` for car
/// `n`; 0 is none.
pub const CAR_TAG: u32 = 0xCC00_0000;

/// Car `n`'s handle.
pub const fn car_handle(n: usize) -> u32 {
    assert!(n < CARS);
    CAR_TAG | n as u32
}

impl EffectsSettings {
    /// The car a handle names. A value that names no car ends the program.
    pub fn car(&self, handle: u32) -> &CarEffects {
        let n = (handle ^ CAR_TAG) as usize;
        match self.cars.get(n) {
            Some(car) if handle & !0xFF == CAR_TAG => car,
            _ => crate::memory::host_hooks::end(
                "race::effects_settings_store::car",
                crate::errors::BadInput("a car record's handle that names none"),
            ),
        }
    }

    /// The car a handle names, to write (see `car`).
    pub fn car_mut(&mut self, handle: u32) -> &mut CarEffects {
        let n = (handle ^ CAR_TAG) as usize;
        match self.cars.get_mut(n) {
            Some(car) if handle & !0xFF == CAR_TAG => car,
            _ => crate::memory::host_hooks::end(
                "race::effects_settings_store::car_mut",
                crate::errors::BadInput("a car record's handle that names none"),
            ),
        }
    }
}

impl CarEffects {
    /// The memory list the block's point table is counted on.
    pub fn points_list(&self) -> MemoryList {
        let [head, total, cursor, remaining] = self.points_list;
        MemoryList {
            head,
            total,
            cursor,
            remaining,
        }
    }

    /// Puts `list` in as the block's memory list.
    pub fn set_points_list(&mut self, list: MemoryList) {
        self.points_list = [list.head, list.total, list.cursor, list.remaining];
    }

    /// A record of zeros (for the tests' stand-in cars).
    #[cfg(test)]
    pub fn zeroed() -> Self {
        ZeroCells::ZERO
    }

    /// The car's whole matrix (the block's `whole_matrix`; the record holds a block handle, set by
    /// `drive::share_car_state`); refused when no block is set.
    pub fn whole(&self, blocks: &CarParts) -> Result<[f32; 16], BadInput> {
        blocks
            .of(self.whole_block)
            .map(|b| b.whole_matrix)
            .ok_or(BadInput("a car record without its block"))
    }

    /// The car's four part matrices (the block's `part_matrices`); refused when no block is set.
    pub fn parts(&self, blocks: &CarParts) -> Result<[f32; 64], BadInput> {
        blocks
            .of(self.parts_block)
            .map(|b| b.part_matrices)
            .ok_or(BadInput("a car record without its block"))
    }

    /// Whether the whole matrix's block is set.
    pub fn has_whole(&self, blocks: &CarBlocks) -> bool {
        blocks.of(self.whole_block).is_some()
    }

    /// Whether the part matrices' block is set.
    pub fn has_parts(&self, blocks: &CarBlocks) -> bool {
        blocks.of(self.parts_block).is_some()
    }

    /// Names block `handle` for `whole` and `parts`.
    pub fn set_block(&mut self, handle: u32) {
        self.whole_block = handle;
        self.parts_block = handle;
    }
}

impl EffectsSettings {
    /// The settings' object number `k`: the list starts at `first_object` and, for a count past 1,
    /// runs on through the fields after it, as far as 19 objects (`sound_objects_shown`); further
    /// is refused.
    pub fn object(&self, k: usize) -> Result<u32, crate::errors::BadInput> {
        match k {
            0 => Ok(self.first_object),
            1..=7 => Ok(self.objects_1_to_7[k - 1]),
            8 => Ok(self.listener_scale.to_bits()),
            9..=15 => Ok(self.objects_9_to_15[k - 9]),
            16 => Ok(self.spline_gear_changed),
            17 => Ok(self.spline_handbrake),
            18 => Ok(self.sound_objects_shown),
            _ => Err(crate::errors::BadInput("a settings object past the 19th")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::offset_of;

    #[test]
    fn the_object_list_runs_through_the_fields_after_it() {
        let first = offset_of!(EffectsSettings, first_object);
        assert_eq!(offset_of!(EffectsSettings, objects_1_to_7), first + 4);
        assert_eq!(offset_of!(EffectsSettings, listener_scale), first + 4 * 8);
        assert_eq!(offset_of!(EffectsSettings, objects_9_to_15), first + 4 * 9);
        assert_eq!(
            offset_of!(EffectsSettings, spline_gear_changed),
            first + 4 * 16
        );
        assert_eq!(
            offset_of!(EffectsSettings, spline_handbrake),
            first + 4 * 17
        );
        assert_eq!(
            offset_of!(EffectsSettings, sound_objects_shown),
            first + 4 * 18
        );
        let settings = EffectsSettings::new();
        assert!(settings.object(18).is_ok());
        assert!(settings.object(19).is_err());
    }
}
