//! The gearbox figures and the test drive's results: the shift points the car file sets
//! (`physics::load_car_specs`), the figures beside them, and the test drive's marks and samples
//! (`physics::acceleration_run`, `physics::acceleration_figures`). Names are readings unless taken from the
//! game's own.

/// The figures, held by the game's thread (`race::owner_physics::Physics::gear`).
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct GearFigures {
    /// The engine figure above which the gearbox shifts up (`physics::auto_gearbox`,
    /// `physics::manual_gearbox`, `physics::pick_start_gear`).
    pub shift_up_point: f32,
    /// The figure below which it shifts down (`physics::auto_gearbox`,
    /// `physics::manual_gearbox`).
    pub shift_down_point: f32,
    /// The same with the clutch in (`physics::auto_gearbox`,
    /// `physics::manual_gearbox`).
    pub shift_down_clutch_point: f32,
    /// The figure the ratio check compares with (`physics::auto_gearbox`,
    /// `physics::manual_gearbox`).
    pub shift_ratio_figure: f32,
    /// Multiplied into the drive torque (`physics::drive_force`; the car file sets
    /// it, `physics::load_car_specs`).
    pub drive_torque_figure: f32,
    /// The four figures the car file sets, each held to at least 8.0
    /// (`physics::load_car_specs`, `physics::make_gear_ratios`).
    pub figures: [f32; 4],
    /// The test drive's step marks (`physics::acceleration_run`).
    pub test_marks: [u32; 3],
    /// The speeds the marks wait for (`physics::acceleration_run`).
    pub test_limits: [f32; 2],
    /// The test drive's speed samples, one in twenty steps
    /// (`physics::acceleration_run`).
    pub test_speeds: [f32; 256],
    /// The gear at each sample (`physics::acceleration_run`).
    pub test_gears: [i32; 256],
    /// The engine power factor the test drive sets (`physics::acceleration_figures`).
    pub test_power_factor: f32,
}

impl GearFigures {
    /// The gear figures at the start: the test drive's speed limits and power factor.
    pub const fn new() -> Self {
        GearFigures {
            shift_up_point: 0.0,
            shift_down_point: 0.0,
            shift_down_clutch_point: 0.0,
            shift_ratio_figure: 0.0,
            drive_torque_figure: 0.0,
            figures: [0.0; 4],
            test_marks: [0; 3],
            test_limits: [26.822428, 44.70405],
            test_speeds: [0.0; 256],
            test_gears: [0; 256],
            test_power_factor: 1.0,
        }
    }
}
