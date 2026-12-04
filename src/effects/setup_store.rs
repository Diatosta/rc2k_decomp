//! The marks' clock, settings flag and clock constants.

/// The marks' clock (`effects::tick_clock`).
pub struct MarksClock {
    /// Clear until `effects::tick_clock` has run once (`init_marks` clears it).
    pub started: bool,
    /// The scene clock at the last tick.
    pub last: u32,
    /// The clock's ticks since the last frame (0 unless the settings' `other_marks_shown` is 1).
    pub frame_ticks: u32,
    /// The ticks' bits taken as a float, times a constant (a game bug, kept as is).
    pub ticks_scaled: f32,
    /// The ticks shifted right 4.
    pub sixteenth: u32,
    /// The ticks shifted right 2.
    pub quarter: u32,
    /// One over the ticks; the first tick's value is a constant.
    pub reciprocal: f32,
    /// `reciprocal` times a constant.
    pub reciprocal_scaled: f32,
    /// The scene clock now.
    pub now: u32,
    /// The clock at the tick before.
    pub before: u32,
    /// A copy of the settings' `fresh_marks_flags[1]` (`effects::frame_marks`), 1 from
    /// `init_marks`; the second is 1 from `init_marks` (nothing reads it).
    pub settings_copies: [u32; 2],
}

impl MarksClock {
    pub const fn new() -> Self {
        Self {
            started: false,
            last: 0,
            frame_ticks: 0,
            ticks_scaled: 0.0,
            sixteenth: 0,
            quarter: 0,
            reciprocal: 0.0,
            reciprocal_scaled: 0.0,
            now: 0,
            before: 0,
            settings_copies: [0, 0],
        }
    }
}

/// The marks' settings flag: set once the game has handed `effects::init_marks` the
/// settings, clear before (nothing runs without them). The settings are the race's one
/// record, `EFFECTS_SETTINGS`.
pub struct SettingsPointer {
    /// Whether the settings are set.
    pub is_set: core::cell::Cell<bool>,
}

impl SettingsPointer {
    pub const fn new() -> Self {
        Self {
            is_set: core::cell::Cell::new(false),
        }
    }
}

/// The reciprocal the marks' clock's first tick starts with.
pub const CLOCK_FIRST_RECIPROCAL: f32 = 1e-6;
/// The ticks' scale.
pub const CLOCK_TICKS_SCALE: f32 = 0.1;
