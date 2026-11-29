//! The service's owner: the car set-ups' stores in one struct, a field of `GameData`.

use crate::service::read_setup_slot::SetUps;
use crate::service::repair_tables::{RepairTable, RepairTimeHandles};
use std::cell::Cell;

/// One of the service area's four setup items (gear ratio, tyre, ride height, suspension
/// stiffness).
pub struct SetupItem {
    /// The value being chosen (`service::step_*_up` / `_down`).
    pub chosen: Cell<u32>,
    /// The value installed on the car (put back when the change is toggled off).
    pub installed: Cell<u32>,
    /// The value at the start of the item's edit page (`service::begin_edits`).
    pub start: Cell<u32>,
}

impl SetupItem {
    const fn new(value: u32) -> Self {
        SetupItem {
            chosen: Cell::new(value),
            installed: Cell::new(value),
            start: Cell::new(0),
        }
    }
}

/// The service's state.
pub struct Service {
    /// The set-ups' buffers (file head, names, a kept value).
    pub set_ups: SetUps,
    /// The four setup items: [0] gear ratio, [1] tyre (0 .. 5, its name is string 0x4B0 + it),
    /// [2] ride height (a percentage), [3] suspension stiffness (a percentage).
    pub setups: [SetupItem; 4],
    /// The repair times; 14 values for `menu::driver_stats`, 16 in two columns of eight for
    /// `screens::draw_repair_times` (items 12 .. 15 are `begin_edits`' times).
    pub repair_times: Cell<[u32; 16]>,
    /// The time of the chosen repairs.
    pub repair_time: Cell<i32>,
    /// `elapsed` at the last repair step (`service::apply_repairs`).
    pub repair_last_step: Cell<u32>,
    /// The service boxes' flags, the first set: the items chosen.
    pub repair_flags: RepairTable,
    /// The service boxes' flags, the second set: the items marked.
    pub repair_marks: RepairTable,
    /// Which repair time each repair item's is (`service::state`).
    pub repair_time_handles: RepairTimeHandles,
}

impl Service {
    pub const fn new() -> Self {
        Service {
            set_ups: SetUps::new(),
            setups: [
                SetupItem::new(2),
                SetupItem::new(3),
                SetupItem::new(0x32),
                SetupItem::new(0x32),
            ],
            repair_times: Cell::new([0; 16]),
            repair_time: Cell::new(0),
            repair_last_step: Cell::new(0),
            repair_flags: RepairTable::new(),
            repair_marks: RepairTable::new(),
            repair_time_handles: RepairTimeHandles,
        }
    }
}
