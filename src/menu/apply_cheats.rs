//! `menu::apply_cheats`: acts on the cheats that are switched on. Each set bit of the cheats
//! writes "Cheat n (...)" to the game's log (`CHEATS` below):
//! - bits 0, 1, 13 .. 16 stay set and do nothing more here (unlock arcade, unlock cars, no
//!   damage, damage timer, 16, arcade timer: other code looks at them);
//! - bits 2 .. 9, 11 and 12 are cleared and each adds one secret car to the second car list,
//!   unless it is there already; those of an A8 car (bits 2, 4, 5, 6 and 11) also
//!   add it to the A8 championship car list;
//! - bit 10 is cleared and does nothing; bits 17 and 18 (the A8 game, the reversed tracks)
//!   stay set and store 1 in the leader-found flag.
//!
//! Refuses a list without its end, or without room for one more car.

use crate::errors::BadInput;
use crate::menu::remove_secret_cars::{
    List, first as first_list, read_list, second as second_list, write_list,
};
use rc2k_core::menu::car_lists;
use rc2k_core::menu::stage_screens::SimulationSwitch;

/// By bit (what each does: `rc2k_core::menu::car_lists::CHEATS`): the log line's text and
/// the cheat's car (an index into `CarTable.descriptions`), if any.
const CHEATS: [(&std::ffi::CStr, Option<usize>); 19] = [
    (c"Cheat 1 (Unlock Arcade)", None),
    (c"Cheat 2 (Unlock Cars)", None),
    (c"Cheat 3 (Spud)", Some(27)),
    (c"Cheat 4 (Sheep)", Some(29)),
    (c"Cheat 5 (Cow)", Some(28)),
    (c"Cheat 6 (MF Sports)", Some(23)),
    (c"Cheat 7 (Max Power)", Some(6)),
    (c"Cheat 8 (Local Shop)", Some(32)),
    (c"Cheat 9 (Bolt's Pug)", Some(25)),
    (c"Cheat 10 (Skip)", Some(26)),
    (c"Cheat 11", None),
    (c"Cheat 12 (MF Hatchback)", Some(24)),
    (c"Cheat 13 (Sheep Wagon)", Some(31)),
    (c"Cheat 14 (No Damage)", None),
    (c"Cheat 15 (Damage Timer)", None),
    (c"Cheat 16", None),
    (c"Cheat 17 (Arcade Timer)", None),
    (c"Cheat 18 (Enable A8 Game)", None),
    (c"Cheat 19 (Reverse Sim Tracks)", None),
];

/// `log` gets each line's text.
pub fn apply_cheats(
    log: &mut dyn FnMut(&[u8]),
    race: &crate::race::owner::Race,
    data: &crate::game_data::owner::GameData,
) -> Result<(), BadInput> {
    {
        let cheats: u32 = data.cheats.read().cheats;
        let list = |l: List<'_>| -> Result<car_lists::List, BadInput> {
            Ok(car_lists::List {
                cars: read_list(l)?,
                room: l.1,
                changed: false,
            })
        };
        let (mut first, mut second) = (
            list(first_list(&data.cars.lists))?,
            list(second_list(&data.cars.lists))?,
        );
        let a = car_lists::apply_cheats(cheats, &mut first, &mut second, |bit| {
            CHEATS[bit]
                .1
                .map_or(0, crate::game_data::cars_store::car_handle)
        })?;
        // Nothing has been written or logged up to here.
        data.cheats.write().cheats = a.cheats;
        if first.changed {
            write_list(first_list(&data.cars.lists), &first.cars);
        }
        if second.changed {
            write_list(second_list(&data.cars.lists), &second.cars);
        }
        if a.stores {
            race.shared.state.data_mut().settings.a8_game = SimulationSwitch::Unlocked;
        }
        for bit in a.logged {
            log(CHEATS[bit].0.to_bytes());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::race::car_class;

    /// A cheat adds its car to the A8 championship's list exactly when the car is an A8 one.
    #[test]
    fn the_a8_championship_gets_the_a8_cheat_cars() {
        for (does, (name, car)) in car_lists::CHEATS.into_iter().zip(CHEATS) {
            let car_lists::Cheat::Car(both) = does else {
                continue;
            };
            let class = crate::game_data::cars_store::class_of(car.unwrap());
            assert_eq!(both, class == Some(car_class::A8), "{name:?}");
        }
    }
}
