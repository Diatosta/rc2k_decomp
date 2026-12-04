//! The error list loaded from the course's file: the file's 0x2000 bytes
//! (`race::level_init::load_error_list`); the developers' kstar mode keeps its recorded
//! places in it (`debug::kstar`).

/// The error list's size in bytes.
pub const ERROR_LIST_LEN: usize = 0x2000;

/// The bytes of one kept place.
pub const KEPT_ENTRY_LEN: usize = 0x20;

/// How many places the list keeps.
#[cfg_attr(
    not(debug_ui),
    allow(dead_code, reason = "only the debug page lists the kept places")
)]
pub const KEPT_ENTRIES: usize = ERROR_LIST_LEN / KEPT_ENTRY_LEN;

/// A place the developers' kstar mode keeps: an entry of the list, whose other bytes stay as the
/// file has them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptPlace {
    pub camera_view: u32,
    pub position: [f32; 3],
    pub heading: u32,
    pub in_use: bool,
}

/// Where a kept place's fields lie in its entry.
const VIEW_AT: usize = 0;
const POSITION_AT: usize = 4;
const HEADING_AT: usize = 0x10;
const IN_USE_AT: usize = 0x1C;

pub struct ErrorList {
    /// The error list read from the file named in the course (`race::load_error_list`).
    pub list: [u8; ERROR_LIST_LEN],
}

impl ErrorList {
    pub const fn new() -> Self {
        ErrorList {
            list: [0; ERROR_LIST_LEN],
        }
    }

    /// The little-endian dword at byte `offset` (any alignment); past the list ends the program.
    pub fn get_u32(&self, offset: usize) -> u32 {
        u32::from_le_bytes(self.list[offset..offset + 4].try_into().unwrap())
    }

    pub fn set_u32(&mut self, offset: usize, value: u32) {
        self.list[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// Entry `n` as a kept place; past the list ends the program.
    pub fn kept_place(&self, n: usize) -> KeptPlace {
        let at = n * KEPT_ENTRY_LEN;
        KeptPlace {
            camera_view: self.get_u32(at + VIEW_AT),
            position: [0, 1, 2].map(|k| f32::from_bits(self.get_u32(at + POSITION_AT + 4 * k))),
            heading: self.get_u32(at + HEADING_AT),
            in_use: self.get_u32(at + IN_USE_AT) != 0,
        }
    }

    /// Entry `n` set to `place`; the entry's other bytes are kept.
    pub fn keep_place(&mut self, n: usize, place: &KeptPlace) {
        let at = n * KEPT_ENTRY_LEN;
        self.set_u32(at + VIEW_AT, place.camera_view);
        for (k, v) in place.position.into_iter().enumerate() {
            self.set_u32(at + POSITION_AT + 4 * k, v.to_bits());
        }
        self.set_u32(at + HEADING_AT, place.heading);
        self.set_u32(at + IN_USE_AT, u32::from(place.in_use));
    }

    /// Entry `n` marked free.
    pub fn forget_place(&mut self, n: usize) {
        self.set_u32(n * KEPT_ENTRY_LEN + IN_USE_AT, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_place_round_trips_and_leaves_the_other_bytes() {
        let mut list = ErrorList::new();
        list.set_u32(0x20 * 3 + 0x14, 0xABCD);
        let place = KeptPlace {
            camera_view: 2,
            position: [1.5, -2.0, 3.25],
            heading: 0x4000,
            in_use: true,
        };
        list.keep_place(3, &place);
        assert_eq!(list.kept_place(3), place);
        assert_eq!(list.get_u32(0x20 * 3 + 0x1C), 1);
        assert_eq!(list.get_u32(0x20 * 3 + 0x14), 0xABCD);
        list.forget_place(3);
        assert!(!list.kept_place(3).in_use);
        assert_eq!(list.kept_place(3).heading, 0x4000);
    }
}
