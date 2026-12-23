//! A car's dents measured in its own step, before its broken parts are looked at
//! (`physics::drop_broken_parts`): the effects' record of the car takes the car's eight impact
//! marks as its factors, `effects::morph_object_points` reshapes and measures every record whose
//! factors changed, and the car's damage figures (`part_damage_limits` and the figure after them)
//! take the record's slot sums.
//!
//! The drawing does the same once a drawn frame (`drive::share_car_state`, then
//! `effects::frame_marks`); with that alone, a part broke off at the first step after a frame had
//! measured the dent, so when it came off hung on how many steps fell between two drawn frames:
//! a race and its replay, played at another frame rate, broke it at other steps. Measured here,
//! from the marks the car has at the step, the parts break by the steps alone. The frame's own
//! measuring then finds the factors unchanged and its sums the same.
//!
//! With the view's marks off (`view_marks_on`), or no marks set up, nothing is measured: the
//! drawing measures nothing then either.
//!
//! Refuses a car with no effects record, and what `morph_object_points` refuses.

use crate::drive::share_car_state::slot_cells;
use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use crate::scene::owner::Scene;

/// The current car's dents and damage figures, from its impact marks.
pub(super) fn measure_dents(race: &Race, scene: &Scene) -> Result<(), Refused> {
    if !race.shared.switches.borrow().view_marks_on {
        return Ok(());
    }
    let effects = race.effects.get();
    if !effects.setup.settings.is_set.get() {
        return Ok(());
    }
    let record = race.car_record_index(race.shared.work().current_car as usize)?;
    {
        let marks = race.shared.car().impact_octant_marks;
        let mut settings = effects.settings_mut()?;
        let block = settings
            .cars
            .get_mut(record)
            .ok_or(BadInput("a car's effects record past the eight"))?;
        block.factors = marks;
    }
    crate::effects::morph_object_points::morph_object_points(
        &race.course,
        race.faces(),
        &effects.paths,
        scene,
        effects,
    )?;
    let sums = effects.settings()?.cars[record].slot_sums;
    for (to, sum) in slot_cells(&mut race.shared.car_mut()).zip(sums) {
        *to = sum;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::measure_dents;
    use crate::test_support::own;

    /// A dent the car took breaks its part at the next step of its own, with no frame drawn
    /// between: the step measures it (here the measured sums stand in place: no record is
    /// reshaped) and `drop_broken_parts` then finds the damage figure at its limit.
    #[test]
    fn a_dent_breaks_its_part_with_no_frame_drawn() {
        let _lock = crate::test_support::test_lock();
        let race = own::race();
        let effects = race.effects.get();
        effects.setup.marks.set(Some(race.effects_settings_cell()));
        effects.setup.settings.is_set.set(true);
        race.shared.switches.borrow_mut().view_marks_on = true;
        race.shared.work_mut().current_car = 0;
        let record = race.car_record_index(0).unwrap();
        let marks = [0.5f32, 0.0, 0.25, 0.0, 0.0, 1.0, 0.0, 0.0];
        // The fourth figure (bit 0x10 of the parts) past its limit, the others below theirs.
        let limits = race.shared.work().part_break_limits;
        let sums = [0, 0, 0, limits[3], 0, 0, 0, 7];
        {
            let mut settings = race.effects_settings_mut();
            settings.cars_copy = 0;
            settings.cars[record].slot_sums = sums;
        }
        {
            let mut car = race.shared.car_mut();
            car.impact_octant_marks = marks;
            car.part_damage_limits = [0; 7];
            car.parts_present = u32::MAX;
            car.car_kind = 0;
        }
        measure_dents(race, own::scene()).unwrap();
        assert_eq!(race.effects_settings().cars[record].factors, marks);
        assert_eq!(race.shared.car().part_damage_limits, sums[..7]);
        assert_eq!(race.shared.car().saved_point_figures[0], sums[7]);
        crate::physics::drop_broken_parts::drop_broken_parts(
            &race.course.numbers,
            &mut race.shared.work_mut(),
            &mut race.shared.car_mut(),
            &own::scene().physics_reads(),
        )
        .unwrap();
        assert_eq!(race.shared.car().parts_present, !(1 << 0x10));
        assert_eq!(race.shared.work().race_slots[0].part, 0x60);
    }

    /// With the view's marks off nothing is measured: the drawing measures nothing then either.
    #[test]
    fn nothing_is_measured_with_the_marks_off() {
        let _lock = crate::test_support::test_lock();
        let race = own::race();
        let effects = race.effects.get();
        effects.setup.marks.set(Some(race.effects_settings_cell()));
        effects.setup.settings.is_set.set(true);
        race.shared.switches.borrow_mut().view_marks_on = false;
        race.shared.work_mut().current_car = 0;
        let record = race.car_record_index(0).unwrap();
        race.effects_settings_mut().cars[record].slot_sums = [9; 8];
        race.shared.car_mut().part_damage_limits = [0; 7];
        measure_dents(race, own::scene()).unwrap();
        assert_eq!(race.shared.car().part_damage_limits, [0; 7]);
    }
}
