//! The HUD's pieces a player switches on and off: the bits of a car's option word (the race's
//! `hud_flags` of each view, `option_bits` of each car, the player record's `hud_bits`).

/// The rev counter.
pub const REV_COUNTER: u32 = 0x01;
/// The driver info.
pub const DRIVER_INFO: u32 = 0x02;
/// The message display.
pub const MESSAGE_DISPLAY: u32 = 0x04;
/// The rear mirror.
pub const REAR_MIRROR: u32 = 0x08;
/// The map area.
pub const MAP_AREA: u32 = 0x10;
/// The car info (the leading time).
pub const CAR_INFO: u32 = 0x20;
/// The progress bar (and the view strips' tail).
pub const PROGRESS_BAR: u32 = 0x40;
/// The pace notes.
pub const PACE_NOTES: u32 = 0x80;
/// Speeds in kilometres rather than miles.
pub const METRIC_UNITS: u32 = 0x100;

/// Whether `bits` has `piece` (one of the constants above) switched on.
pub const fn has(bits: u32, piece: u32) -> bool {
    bits & piece != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_is_its_own_bit() {
        let all = [
            REV_COUNTER,
            DRIVER_INFO,
            MESSAGE_DISPLAY,
            REAR_MIRROR,
            MAP_AREA,
            CAR_INFO,
            PROGRESS_BAR,
            PACE_NOTES,
            METRIC_UNITS,
        ];
        assert_eq!(all.iter().fold(0, |sum, bit| sum | bit), 0x1FF);
        assert!(all.iter().all(|bit| bit.count_ones() == 1));
    }

    #[test]
    fn has_tests_the_piece_alone() {
        assert!(has(MAP_AREA | CAR_INFO, CAR_INFO));
        assert!(!has(MAP_AREA, CAR_INFO));
    }
}
