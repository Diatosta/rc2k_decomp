//! The championship's finish routine played. The car is lifted (`car_lift` x 65536 added to its
//! height); the clock restarted and the sound tick clock set to it; `play_end` -1; the
//! start `start_clock`. Each frame: the lead car's revs 0, `input::update`, the time
//! (`drive::finish_timing`); until the time reaches the length (`finish_lengths[finished]`) or
//! Esc or Enter is down: the car's `camera_view` 6, the first car loaded
//! (`race::load_first_car`), the camera (`drive::finish_camera`, `physics::camera_frame`), the
//! car stored (`drive::store_first_car`), the race's frame (`drive::race_frame`).
//!
//! Refuses a length index past 1 (the table's two), and what its calls refuse.

use crate::drive::race_parts::{input_update, race_frame, restart_clock};
use crate::errors::{BadInput, Refused};
use crate::math::x87_float::int;
use crate::math::x87_float::ld;
use crate::math::x87_float::to_int;
use crate::memory::plain_floats::FloatRow;
use crate::memory::plain_floats::FloatRowMut;
use crate::physics::flow::c0;
use crate::race::owner::Race;
use rc2k_core::input::scan_codes;

/// The car's lift: `CarBlocks.cars[0].position[1]` += `car_lift` x `k65536`.
fn lift_car(race: &Race, k65536: crate::memory::session::ConstFloat) {
    let lifted = to_int(
        ld(race.replay.finish().car_lift) * ld(k65536.get())
            + int(race.car_blocks().cars[0].position.bits_at(1) as i32),
    ) as u32;
    race.car_blocks_mut().cars[0]
        .position
        .set_bits_at(1, lifted);
}

pub fn finish_run(race: &Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let (scene, sound, input) = (o.scene, o.sound, o.input);
    lift_car(race, race.course.numbers.k65536);
    restart_clock(race, &o.system.session.picture_clock);
    race.frame.clock_ticks_mut().sound_tick_last = race.shared.run().scene_clock;
    race.replay.replay_view().play_end.set(u32::MAX);
    restart_clock(race, &o.system.session.picture_clock);
    race.replay.finish_mut().start_clock = race.shared.run().scene_clock;
    let pad_at_start = input.pad_marker();
    loop {
        sound.race.objects.get()[0].borrow_mut().revs = 0;
        input_update(o);
        crate::drive::finish_timing::finish_timing(race, scene, &o.system.session.picture_clock);
        let n = race.shared.state.data().results.finished;
        if n > 1 {
            return Err(BadInput("a finish length past the table's two").into());
        }
        if !c0(
            race.replay.finish().time,
            race.replay.finish().finish_lengths[n as usize],
        ) {
            break;
        }
        let pressed = |key: usize| input.devices.keys_pressed.get(key) != 0;
        if pressed(usize::from(scan_codes::ESCAPE))
            || pressed(usize::from(scan_codes::ENTER))
            || input.pad_pressed_since(pad_at_start)
        {
            break;
        }
        race.car_blocks_mut().cars[0].camera_view = 6;
        crate::race::frame_views::load_first_car(&race.shared)?;
        crate::drive::finish_camera::finish_camera(&race.frame.view_and_records, &race.replay);
        crate::physics::camera_frame::camera_frame(
            &crate::physics::step_inputs::StepInputs::of(race).camera(),
            &mut race.shared.car_mut(),
        )?;
        crate::drive::store_first_car::store_first_car(&race.shared)?;
        race_frame(race, o)?;
    }
    Ok(())
}

#[cfg(test)]
mod reference_vectors {
    use super::*;
    use crate::test_support::own::race;
    use crate::test_support::vectors::block_vectors::{Block, In, Operand, Out, sparse};

    #[test]
    fn finish_run_matches_the_assembly() {
        let blocks = vec![Block {
            name: "finish_run lift",
            operands: vec![Operand::RaceBlock {
                reads: &[(0x24BB38, In::F), (0x1C5D98, In::F), (0x30F524, In::I)],
                writes: &[(0x30F524, Out::I)],
            }],
            ulps: 0,
            plain: |_| {
                lift_car(
                    race(),
                    crate::test_support::race_places::number_constant(".k65536"),
                );
            },
        }];
        sparse("drive.finish_run", &blocks, 4000, 204);
    }
}
