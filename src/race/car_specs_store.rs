//! The cars' spec records: 34 records of 0xB0 bytes, one per car kind (`car_specs`, the struct
//! `CarSpec`: "00 renault maxi megane" .. "33 Renault Sport Clio"), read by
//! `physics::load_car_specs` (the work car's handling figures) and `race::race_shell` (the start
//! values). `light_records` follows.
//!

/// One car kind's figures.
#[cfg_attr(test, repr(C))]
pub struct CarSpec {
    /// The car's title, padded with spaces, e.g. "00 renault maxi megane".
    pub name: [u8; 24],
    /// The drive kind, checked 0 ..= 3 (`physics::load_car_specs`); also the start
    /// value (`race::race_shell`).
    pub drive_kind: u32,
    /// The gear count by its sign, held to 3 ..= 7 (`physics::load_car_specs`).
    pub gear_count: u32,
    /// A spec figure the load copies into a figure nothing reads.
    pub unread_copied_figure: u32,
    /// Copied to the physics `grip_scale`, the factor `physics::drive_grip_forces`
    /// multiplies the driving grip force by.
    pub grip_scale: f32,
    /// Copied to the physics `side_grip_scale`, the factor `physics::drive_grip_forces`
    /// multiplies the sideways grip force by.
    pub side_grip_scale: f32,
    /// Copied to the physics `spec_surface` 0, 1, 2.
    pub surface: [f32; 3],
    /// Two figures times `PhysicsTables.gravity` into `PhysicsTables.spec_drive[0]`,
    /// `PhysicsTables.spec_drive[1]`.
    pub weights: [f32; 2],
    /// Three whole figures x 65536 / `Numbers.thousand` into `PhysicsTables.spec_ints[0]` ..
    /// (kinds from 0x17 on; the others take the game's constants).
    pub whole_figures: [u32; 3],
    /// A spec figure the load copies and nothing reads; keeps the spec's byte layout.
    pub unread_spec_figure: u32,
    /// Three spec figures the load copies into the grip figures and then replaces by fixed
    /// defaults, so they have no effect.
    pub replaced_figures: [u32; 3],
    /// Into `SceneDraw.scratch` (`scene::draw_store`'s `scratch`).
    pub scratch_value: u32,
    /// Into the physics `downforce_spec`.
    pub downforce: u32,
    /// Four whole figures as floats into `LightsAndGear.gear.figures[0]` .. (each at least
    /// 8.0).
    pub figures: [u32; 4],
    /// The engine's top, a whole number (8500 for the first); also the start
    /// value's limit (`CarSpecs.cars[0].engine_top`, `race::race_shell`).
    pub engine_top: u32,
    /// A whole figure divided by the top into `LightsAndGear.gear.drive_torque_figure`.
    pub over_top: u32,
    /// The torque curve, copied to the physics `spec_torque`.
    pub torque_curve: [u32; 9],
    /// Into the physics `ride_height_handling_scale` `physics::set_handling`
    /// multiplies the lerped ride-height handling value (`handling[4]`) by it.
    pub ride_height_handling_scale: u32,
    /// The shift points (`LightsAndGear.gear.shift_up_point` ..; the first x
    /// `PhysicsTables.spec_scale_a4`, the others + `Numbers.tenths[0]`).
    pub shift_points: [f32; 3],
}

#[cfg(test)]
const _: () = assert!(core::mem::size_of::<CarSpec>() == 0xB0);

use rc2k_core::race::car_def::MAX_CARS;

/// The car kinds' records.
pub struct CarSpecs {
    pub cars: [CarSpec; MAX_CARS],
}

impl CarSpec {
    /// A record from its title and the 38 dwords after it (floats by their bits).
    const fn from_row(name: &[u8; 24], d: &[u32; 38]) -> Self {
        Self {
            name: *name,
            drive_kind: d[0],
            gear_count: d[1],
            unread_copied_figure: d[2],
            grip_scale: f32::from_bits(d[3]),
            side_grip_scale: f32::from_bits(d[4]),
            surface: [
                f32::from_bits(d[5]),
                f32::from_bits(d[6]),
                f32::from_bits(d[7]),
            ],
            weights: [f32::from_bits(d[8]), f32::from_bits(d[9])],
            whole_figures: [d[10], d[11], d[12]],
            unread_spec_figure: d[13],
            replaced_figures: [d[14], d[15], d[16]],
            scratch_value: d[17],
            downforce: d[18],
            figures: [d[19], d[20], d[21], d[22]],
            engine_top: d[23],
            over_top: d[24],
            torque_curve: [
                d[25], d[26], d[27], d[28], d[29], d[30], d[31], d[32], d[33],
            ],
            ride_height_handling_scale: d[34],
            shift_points: [
                f32::from_bits(d[35]),
                f32::from_bits(d[36]),
                f32::from_bits(d[37]),
            ],
        }
    }
}

impl CarSpecs {
    /// The records of `cars`: the game's 34 and the cars mods add.
    pub fn of(cars: &[rc2k_core::race::car_def::CarDef]) -> Self {
        let mut records = [const { CarSpec::from_row(&[0; 24], &[0; 38]) }; MAX_CARS];
        for (record, car) in records.iter_mut().zip(cars) {
            *record = CarSpec::from_row(&car.name, &car.spec);
        }
        Self { cars: records }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record's bytes in the file's order.
    fn record_bytes(spec: &CarSpec) -> Vec<u8> {
        let mut bytes = spec.name.to_vec();
        let words = [spec.drive_kind, spec.gear_count, spec.unread_copied_figure]
            .into_iter()
            .chain([spec.grip_scale, spec.side_grip_scale].map(f32::to_bits))
            .chain(spec.surface.map(f32::to_bits))
            .chain(spec.weights.map(f32::to_bits))
            .chain(spec.whole_figures)
            .chain([spec.unread_spec_figure])
            .chain(spec.replaced_figures)
            .chain([spec.scratch_value, spec.downforce])
            .chain(spec.figures)
            .chain([spec.engine_top, spec.over_top])
            .chain(spec.torque_curve)
            .chain([spec.ride_height_handling_scale])
            .chain(spec.shift_points.map(f32::to_bits));
        for word in words {
            bytes.extend(word.to_le_bytes());
        }
        bytes
    }

    /// The records' whole bytes, as a checksum: a wrong dword in a row shows here.
    #[test]
    fn the_car_specs_keep_the_bytes_of_the_image() {
        let bytes: Vec<u8> = CarSpecs::of(&rc2k_core::race::car_def::original_cars())
            .cars
            .iter()
            .take(34)
            .flat_map(record_bytes)
            .collect();
        let hash = rc2k_core::checksum::fnv1a(&bytes);
        assert_eq!(bytes.len(), 34 * 0xB0);
        assert_eq!(hash, 0xc73d_3061_7688_2fa8);
    }

    #[test]
    fn the_cars_start_as_the_games() {
        let physics = &crate::test_support::own::race().physics;
        let title = |k: usize| physics.car_specs().cars[k].name[..9].to_vec();
        assert_eq!(title(0), b"00 renaul");
        assert_eq!(title(33), b"33 Renaul");
        assert_eq!(physics.car_specs().cars[0].engine_top, 8500);
    }
}
