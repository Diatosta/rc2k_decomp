//! The notes a menu puts up for a choice that is not open yet: a message box, unless a cheat
//! opens everything.

/// The cheat bits that open item 3 (bit 0x11) and the stages (bit 0).
pub(crate) const ITEM_3_CHEAT: u32 = 0x11;
pub(crate) const STAGES_CHEAT: u32 = 0;

/// What a note step decides: whether the box is put up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub show: bool,
}

fn cheat(cheats: u32, bit: u32) -> bool {
    cheats & (1 << bit) != 0
}

/// `note_locked_item_3`: with item 3 chosen and the new simulation not unlocked.
pub fn item_3(cheats: u32, item: u32, unlocked: bool) -> Note {
    if cheat(cheats, ITEM_3_CHEAT) {
        return Note { show: false };
    }
    Note {
        show: item == 3 && !unlocked,
    }
}

/// `note_locked_stage`: item 1 is not a stage, nor are item 7 on (the mods' levels, open from
/// the start, and Back); item n's stage is open when `open(n - 2)` (`Arcade.levels_won`,
/// wrapping) is 1.
pub fn stage(cheats: u32, item: u32, open: impl FnOnce(u32) -> u8) -> Note {
    if cheat(cheats, STAGES_CHEAT) {
        return Note { show: false };
    }
    if item == 1 || item >= 7 {
        return Note { show: false };
    }
    let index = item.wrapping_sub(2);
    Note {
        show: open(index) != 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes() {
        assert_eq!(item_3(1 << 0x11, 3, false), Note { show: false });
        assert_eq!(item_3(0, 3, false), Note { show: true });
        assert!(!item_3(0, 3, true).show);
        assert!(!item_3(0, 2, false).show);
        assert_eq!(stage(1, 4, |_| 0), Note { show: false });
        assert_eq!(stage(0, 7, |_| 0), Note { show: false });
        assert_eq!(stage(0, 12, |_| 0), Note { show: false });
        assert_eq!(stage(0, 13, |_| 0), Note { show: false });
        assert_eq!(stage(0, 4, |i| (i == 2) as u8), Note { show: false });
        assert_eq!(stage(0, 5, |i| (i == 2) as u8), Note { show: true });
    }
}
