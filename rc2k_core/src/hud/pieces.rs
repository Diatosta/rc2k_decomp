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

/// The pieces the on/off settings switch, in the order the settings are listed (the player's
/// visual preferences page's: map, mirror, rev counter, messages, driver info, units, progress bar,
/// car info, pace notes).
pub const SETTING_PIECES: [u32; 9] = [
    MAP_AREA,
    REAR_MIRROR,
    REV_COUNTER,
    MESSAGE_DISPLAY,
    DRIVER_INFO,
    METRIC_UNITS,
    PROGRESS_BAR,
    CAR_INFO,
    PACE_NOTES,
];

/// The option bits the on/off settings make (listed in the order of `SETTING_PIECES`): each
/// setting not 0 sets its piece.
pub fn bits_from_settings(settings: [u32; 9]) -> u32 {
    settings
        .into_iter()
        .zip(SETTING_PIECES)
        .filter(|&(setting, _)| setting != 0)
        .fold(0, |bits, (_, piece)| bits | piece)
}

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
    fn settings_make_their_pieces_in_order() {
        assert_eq!(
            SETTING_PIECES,
            [0x10, 0x8, 0x1, 0x4, 0x2, 0x100, 0x40, 0x20, 0x80]
        );
        assert_eq!(bits_from_settings([0; 9]), 0);
        assert_eq!(
            bits_from_settings([1, 0, 7, 0, 0, 0, 0, 0, 1]),
            0x10 | 0x1 | 0x80
        );
        assert_eq!(bits_from_settings([1; 9]), 0x1FF);
    }

    #[test]
    fn has_tests_the_piece_alone() {
        assert!(has(MAP_AREA | CAR_INFO, CAR_INFO));
        assert!(!has(MAP_AREA, CAR_INFO));
    }
}
