//! The current car's input words: 0, then, for a car with a device, its readings
//! (`drive::device_axes`), without the keys still held from a question or a pause
//! (`rc2k_core::drive::controls::HeldOver`). In a network game the car's block gives them, or, for the car
//! recorded, takes them.
//!
//! Refuses (before anything) a current car past 7, and what `device_axes` refuses.

use crate::errors::Refused;
use crate::race::owner::Race;

/// Set while a paused machine's race goes on for the others (`drive::race_loop::
/// step_while_paused`): the own car's words are then full brake and the handbrake, so that it
/// stays where it was paused.
pub static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The words of a held car: no throttle, the handbrake's key bit, no steering, full brake.
const HELD_WORDS: [u32; 4] = [0, 4, 0, 0x100];

/// The input device car `car` (below eight) is driven by, if it has one.
pub fn device_of(race: &Race, net: &crate::net::owner::Net, car: u32) -> Option<u32> {
    // A replay that hears every car lists each by its own number, which names no device.
    let listed = if crate::race::heard_cars::is_on(&race.shared) {
        None
    } else {
        race.frame.frame_work.borrow().listed_car_sounds[car as usize]
    };
    // The third and fourth players of a larger split screen have no sound object or view
    // to list them by: their devices are their own numbers.
    listed.or_else(|| {
        let further = !net.race_slot.is_on() && (2..race.shared.view().players).contains(&car);
        further.then_some(car)
    })
}

pub fn car_input_words(
    race: &Race,
    input: &crate::input::owner::Input,
    net: &crate::net::owner::Net,
) -> Result<(), Refused> {
    let race_owner = race;
    use rc2k_core::drive::inputs::{ReplayWords, check_car, device_words, replay_words};
    let car = race_owner.shared.work().current_car;
    check_car(car)?;
    let device = device_of(race, net, car);
    let readings = match device {
        Some(device) => {
            let mut words = crate::drive::device_axes::device_axes(device, input)?;
            words[1] = input.heard_keys(device, words[1]);
            Some(words)
        }
        None => None,
    };
    let words = device_words(readings);
    for (k, v) in words.iter().enumerate() {
        race_owner.shared.run_mut().input_words[k] = *v;
    }
    if HELD.load(std::sync::atomic::Ordering::Relaxed)
        && net.race_slot.get().is_some_and(|n| n.player == car)
    {
        race_owner.shared.run_mut().input_words = HELD_WORDS;
    }
    if let Some(net_race) = net.race_slot.get() {
        let mut block = race_owner
            .shared
            .race_car_or_mut(car as usize, "a car's block")?;
        // The kept throttle, key bits, steering and brake words.
        let block = &mut *block;
        let kept = [
            &mut block.kept_throttle_word,
            &mut block.kept_keys_word,
            &mut block.kept_steering_word,
            &mut block.kept_brake_word,
        ];
        for (k, at) in kept.into_iter().enumerate() {
            match replay_words(car, net_race.player) {
                ReplayWords::FromBlock => {
                    race_owner.shared.run_mut().input_words[k] = *at;
                }
                ReplayWords::IntoBlock => {
                    *at = race_owner.shared.run().input_words[k];
                }
            }
        }
    }
    Ok(())
}
