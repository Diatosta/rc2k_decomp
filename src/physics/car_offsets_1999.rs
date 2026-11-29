//! The 1999 byte layout of the work car record, for the tests whose subject is where a field sat
//! in the 1999 game (`(field, offset, length)`, a field named by its hash path; places no code read are not in it). The record
//! itself keeps no layout: the offsets of the 1999 code, the replay file's and the recorded
//! vectors' are mapped to fields here, and nowhere else.

use crate::physics::car_store::Car;
use crate::test_support::plain_paths::{flat_bytes, flat_offset, get_u32, set_flat_bytes, set_u32};

/// The size of the 1999 record.
pub(super) const SIZE_1999: usize = 0xFE0;

const FIELDS: [(&str, usize, usize); 253] = [
    ("frame_head", 0x0, 8),
    ("step_clock", 0x8, 4),
    ("noise_word", 0xc, 4),
    ("car_flags", 0x10, 4),
    ("run_ticks", 0x14, 4),
    ("start_in_gear", 0x18, 4),
    ("false_start_count", 0x1c, 4),
    ("brake_balance", 0x20, 4),
    ("car_kind", 0x24, 4),
    ("gear_ratio_setting", 0x28, 4),
    ("tyre_kind", 0x2c, 4),
    ("ride_height", 0x30, 4),
    ("suspension_stiffness", 0x34, 4),
    ("gearbox_kind", 0x38, 4),
    ("steering_sensitivity", 0x3c, 4),
    ("drive_kind", 0x40, 4),
    ("reserved_44", 0x44, 4),
    ("part_woken", 0x48, 24),
    ("ground_bump_scale", 0x60, 4),
    ("impact_octant_marks", 0x64, 32),
    ("lights_on", 0x84, 4),
    ("stage_time", 0x88, 4),
    ("time_left", 0x8c, 4),
    ("splits_passed", 0x90, 4),
    ("reset_checkpoint", 0x94, 4),
    ("checkpoint", 0x98, 4),
    ("last_pace_call", 0x9c, 4),
    ("started_stand_timer", 0xa0, 4),
    ("go_stand_timer", 0xa4, 4),
    ("finish_flag", 0xa8, 4),
    ("splits_recorded", 0xac, 4),
    ("stop_state", 0xb0, 4),
    ("crash_matrix", 0xb4, 64),
    ("position", 0x134, 12),
    ("split_times", 0x140, 64),
    ("drive_slip_speed", 0x180, 4),
    ("spin", 0x184, 12),
    ("spin_length", 0x194, 4),
    ("velocity", 0x198, 12),
    ("local_velocity", 0x1a4, 12),
    ("drive_speed_a", 0x1b8, 4),
    ("drive_speed_b", 0x1bc, 4),
    ("mean_drive_speed", 0x1c0, 4),
    ("speed", 0x1c4, 4),
    ("side_speed_held", 0x1c8, 4),
    ("gear_change_hold", 0x1cc, 4),
    ("drive_cut_steps", 0x1d0, 4),
    ("gear", 0x1d4, 4),
    ("engine_speed", 0x1d8, 4),
    ("engine_speed_limit", 0x1dc, 4),
    ("spec_scale_copy", 0x1e0, 4),
    ("engine_sound_revs", 0x1e4, 4),
    ("stuck_count", 0x1e8, 4),
    ("position_message_word", 0x1ec, 4),
    ("rev_cut_count", 0x1f0, 4),
    ("wall_hit_timer", 0x1f4, 4),
    ("driven_wheel_turns", 0x1f8, 8),
    ("eased_yaw_spin", 0x200, 4),
    ("grip_force_sum", 0x204, 4),
    ("steer_trim", 0x208, 4),
    ("reserved_20c", 0x20c, 4),
    ("grip_forces", 0x210, 16),
    ("option_bits", 0x220, 4),
    ("contact_point", 0x224, 12),
    ("contact_depth", 0x230, 4),
    ("contact_flag", 0x234, 4),
    ("gear_changed", 0x238, 4),
    ("gear_change_pending", 0x23c, 4),
    ("light_colour", 0x240, 4),
    ("light_level", 0x244, 4),
    ("front_wheels_off", 0x248, 4),
    ("rear_wheels_off", 0x24c, 4),
    ("driven_wheels_off", 0x250, 4),
    ("all_wheels_off", 0x254, 4),
    ("hard_ground_count", 0x258, 4),
    ("driver_kind", 0x25c, 4),
    ("probe_count", 0x260, 4),
    ("reset_key_count", 0x264, 4),
    ("stopped_steps", 0x268, 4),
    ("tyre_change_state", 0x26c, 4),
    ("off_line_steps", 0x270, 4),
    ("turned_steps", 0x274, 4),
    ("off_line_cue_time", 0x278, 4),
    ("turned_cue_time", 0x27c, 4),
    ("surface_blend", 0x280, 4),
    ("parts_state", 0x284, 4),
    ("slip_speed", 0x288, 4),
    ("sound_slip_share", 0x28c, 4),
    ("sound_level", 0x290, 4),
    ("sound_speed", 0x294, 4),
    ("parts_present", 0x298, 4),
    ("damage_failed", 0x29c, 4),
    ("brake_fade", 0x2a0, 4),
    ("damper_wear", 0x2a4, 8),
    ("brake_heat", 0x2ac, 8),
    ("engine_heat", 0x2b4, 4),
    ("engine_damage", 0x2b8, 4),
    ("exhaust_damage", 0x2bc, 4),
    ("turbo_damage", 0x2c0, 4),
    ("cooling_damage", 0x2c4, 4),
    ("clutch_damage", 0x2c8, 4),
    ("differential_damage", 0x2cc, 4),
    ("gear_wear", 0x2d0, 36),
    ("gearbox_damage", 0x2f4, 4),
    ("wheel_hit_damage", 0x2f8, 16),
    ("body_hit_damage", 0x308, 4),
    ("body_damage", 0x30c, 4),
    ("electrics_damage", 0x310, 4),
    ("light_damage", 0x314, 24),
    ("lights_damage", 0x32c, 4),
    ("steering_damage", 0x330, 4),
    ("suspension_damage", 0x334, 16),
    ("overall_suspension_damage", 0x344, 4),
    ("brake_wear_a", 0x348, 4),
    ("brake_wear_b", 0x34c, 4),
    ("brake_damage", 0x350, 4),
    ("tyre_wears", 0x354, 16),
    ("tyre_wear", 0x364, 4),
    ("damage_levels", 0x368, 140),
    ("engine_power_factor", 0x3f4, 4),
    ("brake_efficiency", 0x3f8, 8),
    ("drive_efficiency", 0x400, 8),
    ("steering_efficiency", 0x408, 4),
    ("electrical_failures", 0x40c, 28),
    ("handbrake_failed", 0x428, 4),
    ("gear_change_blocked", 0x42c, 4),
    ("forced_neutral", 0x430, 4),
    ("lost_gear_bits", 0x434, 4),
    ("wheel_ride_height", 0x438, 16),
    ("wheel_stiffness", 0x448, 16),
    ("stiffness_mean", 0x458, 4),
    ("ride_height_mean", 0x45c, 4),
    ("hit_cooldown", 0x460, 4),
    ("input_throttle", 0x464, 4),
    ("input_keys", 0x468, 4),
    ("input_steering", 0x46c, 4),
    ("input_brake", 0x470, 4),
    ("keys_pressed", 0x474, 4),
    ("notice_count", 0x478, 4),
    ("notice_ids", 0x47c, 128),
    ("notice_values", 0x4fc, 128),
    ("notice_ranks", 0x57c, 128),
    ("top_speed", 0x5fc, 4),
    ("wheel_squeeze", 0x600, 16),
    ("wheel_squeeze_last", 0x610, 16),
    ("checkpoint_offset", 0x620, 8),
    ("pace_gaps", 0x628, 8),
    ("pace_gaps_eased", 0x630, 8),
    ("throttle", 0x638, 4),
    ("brake", 0x63c, 4),
    ("handbrake", 0x640, 4),
    ("steering", 0x644, 4),
    ("steering_raw", 0x648, 4),
    ("steer_angle", 0x64c, 4),
    ("steer_angle_visual", 0x650, 4),
    ("mode2_place", 0x654, 4),
    ("mode2_behind", 0x658, 4),
    ("pace_cars", 0x65c, 8),
    ("pace_starts", 0x664, 8),
    ("pace_placed", 0x66c, 4),
    ("pace_apart", 0x670, 4),
    ("pace_push", 0x674, 4),
    ("start_share", 0x678, 4),
    ("start_blend_share", 0x67c, 4),
    ("start_blend", 0x680, 4),
    ("camera_view", 0x684, 4),
    ("camera_blend_view", 0x688, 4),
    ("camera_view_return", 0x68c, 4),
    ("camera_switch_clock", 0x690, 4),
    ("camera_switch_active", 0x694, 4),
    ("camera_switch_length", 0x698, 4),
    ("camera_switch_share", 0x69c, 4),
    ("camera_roll", 0x6a0, 4),
    ("camera_position", 0x6a4, 12),
    ("camera_heading", 0x6b0, 4),
    ("camera_roll_turn", 0x6b4, 4),
    ("camera_pitch", 0x6b8, 4),
    ("camera_offset_turns", 0x6bc, 12),
    ("camera_zoom", 0x6c8, 4),
    ("kept_focus_point", 0x6cc, 36),
    ("camera_mode_is_2_or_3", 0x6f0, 4),
    ("part_wake_counts", 0x700, 24),
    ("notice_id", 0x71c, 4),
    ("notice_counter", 0x720, 4),
    ("notice_last", 0x724, 4),
    ("notice_shown", 0x728, 4),
    ("notice_time", 0x72c, 4),
    ("notice_time_b", 0x730, 4),
    ("kept_view_place", 0x734, 12),
    ("surface_noise_a", 0x900, 4),
    ("surface_noise_b", 0x904, 4),
    ("surface_noise_second", 0x908, 4),
    ("vertical_speed_change", 0x90c, 4),
    ("wheel_spring_force", 0x910, 16),
    ("wheel_surface_a", 0x920, 20),
    ("wheel_surface_b", 0x934, 20),
    ("point_wear_factor", 0x948, 20),
    ("wheel_cell_a_byte18", 0x95c, 20),
    ("wheel_cell_b_byte18", 0x970, 20),
    ("wheel_cell_a_byte14", 0x984, 20),
    ("wheel_cell_b_byte14", 0x998, 20),
    ("wheel_surface_blend", 0x9ac, 20),
    ("car_heading", 0x9c0, 4),
    ("car_pitch", 0x9c4, 4),
    ("car_roll", 0x9c8, 4),
    ("car_inverse_matrix", 0x9cc, 64),
    ("split_gaps", 0xa0c, 28),
    ("contact_point_x", 0xa28, 4),
    ("contact_point_ground", 0xa2c, 4),
    ("contact_point_z", 0xa30, 4),
    ("contact_found", 0xa34, 4),
    ("contact_value", 0xa38, 4),
    ("part_damage_limits", 0xa3c, 28),
    ("saved_point_figures", 0xa58, 80),
    ("start_slot_value", 0xaa8, 4),
    ("shown_steering", 0xaac, 4),
    ("engine_sound_speed_int", 0xab0, 4),
    ("marks_on", 0xab4, 4),
    ("map_corner", 0xad4, 8),
    ("map_redrawn", 0xadc, 4),
    ("map_place", 0xae0, 8),
    ("map_picture_place", 0xae8, 8),
    ("probe_point_x", 0xaf0, 256),
    ("probe_point_y", 0xbf0, 256),
    ("probe_point_z", 0xcf0, 256),
    ("probe_point_face", 0xdf0, 256),
    ("camera_ground_faces", 0xef0, 20),
    ("group_mask", 0xf04, 4),
    ("engine_speed_scaled", 0xf08, 4),
    ("previous_step_clock", 0xf0c, 4),
    ("wheel_ground_x", 0xf10, 16),
    ("wheel_ground_height", 0xf20, 16),
    ("wheel_ground_z", 0xf30, 16),
    ("skid_grip", 0xf40, 8),
    ("skid_slots", 0xf48, 16),
    ("car_event_times", 0xf58, 32),
    ("car_event_codes", 0xf78, 32),
    ("car_event_count", 0xf98, 4),
    ("car_event_limit", 0xf9c, 4),
    ("car_event_position", 0xfa0, 4),
    ("two_car_place", 0xfa4, 4),
    ("view_covered", 0xfa8, 4),
    ("reset_marker", 0xfac, 4),
    ("value_jump_steps", 0xfb0, 4),
    ("light_hold_steps", 0xfb4, 4),
    ("eased_target", 0xfb8, 4),
    ("eased_value", 0xfbc, 4),
    ("glide_target", 0xfc0, 12),
    ("glide_steps_left", 0xfcc, 4),
    ("kept_throttle_word", 0xfd0, 4),
    ("kept_keys_word", 0xfd4, 4),
    ("kept_steering_word", 0xfd8, 4),
    ("kept_brake_word", 0xfdc, 4),
];

/// The fields the record holds as flags, each with its number of words: a word of 0 or 1 in the
/// 1999 layout.
pub(crate) const FLAG_FIELDS: [(&str, usize); 21] = [
    ("start_in_gear", 1),
    ("part_woken", 6),
    ("lights_on", 1),
    ("contact_flag", 1),
    ("gear_change_pending", 1),
    ("front_wheels_off", 1),
    ("rear_wheels_off", 1),
    ("driven_wheels_off", 1),
    ("all_wheels_off", 1),
    ("damage_failed", 1),
    ("electrical_failures", 7),
    ("handbrake_failed", 1),
    ("gear_change_blocked", 1),
    ("forced_neutral", 1),
    ("camera_switch_active", 1),
    ("pace_placed", 1),
    ("camera_mode_is_2_or_3", 1),
    ("notice_shown", 1),
    ("contact_found", 1),
    ("map_redrawn", 1),
    ("view_covered", 1),
];

/// The fields the record holds as states, each with how many words the game writes there (the
/// words 0 up to this many less one): who drives (0 .. 3), the last gear change (0 and 1 here:
/// -1 is a word of 0xFF bytes, which a byte-wise fill cannot give), the gearbox (0 .. 3)
/// and the parts left (0 and 1 here, as the gear change).
pub(crate) const STATE_FIELDS: [(&str, u8); 4] = [
    ("parts_state", 2),
    ("driver_kind", 3),
    ("gear_changed", 2),
    ("gearbox_kind", 3),
];

/// The byte `byte` at the 1999 offset `offset` as the record can hold it: a flag word's first
/// byte is 0 or 1, a state word's one of its words and the other three bytes 0 (what the game
/// wrote there), any other byte stays.
pub fn as_held(offset: usize, byte: u8) -> u8 {
    let word_of = |name: &str| {
        FIELDS
            .iter()
            .find(|(field, _, _)| *field == name)
            .map(|(_, start, len)| (*start, *len))
    };
    let in_flag = FIELDS
        .iter()
        .filter(|(name, _, _)| FLAG_FIELDS.iter().any(|(flag, _)| flag == name))
        .find(|(_, start, len)| (*start..start + len).contains(&offset));
    match in_flag {
        Some((_, start, _)) if (offset - start).is_multiple_of(4) => return byte & 1,
        Some(_) => return 0,
        None => {}
    }
    for (name, words) in STATE_FIELDS {
        let (start, len) = word_of(name).expect("a field of the car");
        if (start..start + len).contains(&offset) {
            return if offset == start { byte % words } else { 0 };
        }
    }
    byte
}

/// Where each field of `FIELDS` starts in the flat bytes of a car's walk, found once (every car
/// walks its fields in the same order).
fn field_places() -> &'static [usize; FIELDS.len()] {
    static PLACES: std::sync::OnceLock<[usize; FIELDS.len()]> = std::sync::OnceLock::new();
    PLACES.get_or_init(|| {
        let car = Car::new();
        FIELDS
            .map(|(name, _, _)| flat_offset(&car, &format!(".{name}")).expect("a field of the car"))
    })
}

/// The 1999 offset of the byte at the flat offset `flat` of a car's walk.
fn offset_of_flat(flat: usize) -> usize {
    for ((_, start, len), place) in FIELDS.iter().zip(field_places()) {
        if (*place..place + len).contains(&flat) {
            return start + flat - place;
        }
    }
    panic!("flat byte {flat} is in no field of the car");
}

/// The 1999 offset of the first dword `change` alters in a zeroed car: how the tests find where
/// a table of fields (a selector that puts a marker into the word it names) points.
pub fn offset_changed_by(change: impl FnOnce(&mut Car)) -> usize {
    let mut car = Car::new();
    let before = flat_bytes(&car);
    change(&mut car);
    let after = flat_bytes(&car);
    let flat = before
        .iter()
        .zip(&after)
        .position(|(a, b)| a != b)
        .expect("the change altered no byte");
    offset_of_flat(flat)
}

/// The path of the dword cell the 1999 offset `offset` names.
fn cell_path(offset: usize) -> String {
    for (name, start, len) in FIELDS {
        if (start..start + len).contains(&offset) {
            assert!(
                (offset - start).is_multiple_of(4),
                "{offset:#x} is inside a dword"
            );
            return if len == 4 {
                format!(".{name}")
            } else {
                format!(".{name}[{}]", (offset - start) / 4)
            };
        }
    }
    panic!("{offset:#x} was an unused place");
}

/// The dword at the 1999 offset `offset`.
pub fn load_1999(car: &Car, offset: usize) -> u32 {
    {
        let path = cell_path(offset);
        get_u32(car, &path).unwrap_or_else(|| panic!("no word at {path}"))
    }
}

/// Sets the dword at the 1999 offset `offset`.
pub fn store_1999(car: &mut Car, offset: usize, value: u32) {
    let path = cell_path(offset);
    assert!(set_u32(car, &path, value), "no word at {path}");
}

/// Whether each dword of the 1999 record (by its offset / 4) lies in a field of `FIELDS`.
fn covered_offsets() -> &'static [bool; SIZE_1999 / 4] {
    static COVERED: std::sync::OnceLock<[bool; SIZE_1999 / 4]> = std::sync::OnceLock::new();
    COVERED.get_or_init(|| {
        let mut covered = [false; SIZE_1999 / 4];
        for (_, start, len) in FIELDS {
            for offset in (start..start + len).step_by(4) {
                covered[offset / 4] = true;
            }
        }
        covered
    })
}

/// The 1999 offset of word `n` of the table that starts at the field `field` (by name), running on
/// past the table's end into what followed it, as the record's fields do now: the places no code
/// read (not in `FIELDS`) are stepped over, as the closed-up record has no bytes there.
fn run_on(field: &str, n: usize) -> usize {
    let covered = |offset: usize| covered_offsets()[offset / 4];
    let (_, start, _) = FIELDS
        .iter()
        .copied()
        .find(|(name, _, _)| *name == field)
        .expect("a field of the car");
    let mut offset = start;
    for _ in 0..n {
        offset += 4;
        while offset < SIZE_1999 && !covered(offset) {
            offset += 4;
        }
    }
    offset
}

/// Sets word `n` of the table starting at the field `field` as the 1999 layout writes it, running
/// on past the table's end into the fields that follow it (`run_on`).
pub(super) fn write_on_1999(car: &mut Car, field: &str, n: usize, value: u32) {
    store_1999(car, run_on(field, n), value);
}

/// The record as the 1999 bytes (`SIZE_1999` of them; the unused places are zero).
pub fn bytes_1999(car: &Car) -> Vec<u8> {
    let flat = flat_bytes(car);
    let mut out = vec![0; SIZE_1999];
    for ((_, start, len), place) in FIELDS.iter().zip(field_places()) {
        out[*start..start + len].copy_from_slice(&flat[*place..place + len]);
    }
    out
}

/// A car whose byte at the 1999 offset `n` is `fill(n)` (the unused places have no byte).
pub fn car_with_1999_bytes(fill: impl Fn(usize) -> u8) -> Car {
    let mut car = Car::new();
    let mut flat = flat_bytes(&car);
    for ((_, start, len), place) in FIELDS.iter().zip(field_places()) {
        for k in 0..*len {
            flat[place + k] = as_held(start + k, fill(start + k));
        }
    }
    set_flat_bytes(&mut car, &flat);
    car
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table tiles the record apart from the unused places, in the fields' own order.
    #[test]
    fn the_table_covers_the_record_but_for_the_unused_places() {
        let mut covered = vec![false; SIZE_1999];
        for (_, start, len) in FIELDS {
            for b in &mut covered[start..start + len] {
                assert!(!*b);
                *b = true;
            }
        }
        let missing: usize = covered.iter().filter(|&&b| !b).count();
        assert_eq!(missing, 64 + 4 + 8 + 8 + 4 + 480);
        let flat = crate::test_support::plain_paths::flat_bytes(&Car::new()).len();
        assert_eq!(flat, SIZE_1999 - missing);
    }
}
