//! A program's car choice (`PickCar`): the cars' ids are looked up again now, the game's own car
//! screen runs with them (`menu::car_picker`), and the program is told what the player chose
//! (`car.picked`); what it answers to that is run as the answer to any pick.

use super::interface::{CallResult, EventCall};
use super::menus::{Picked, context};
use crate::errors::Refused;
use crate::menu::car_picker::{Offer, pick};
use crate::owners::Owners;
use rc2k_core::programs::interface::reply::Decoded;
use rc2k_program::event::Event;
use rc2k_program::picker::{CarPickedIn, CarPicker};
use rc2k_program::query::MenuState;
use rc2k_program::registration::Param;

fn log(text: &str) {
    crate::program_log::log(&format!("mods: car picker: {text}"));
}

/// The game's side of a picker: where each car is in the cars' table, or why one cannot be shown.
fn offers_of(o: Owners<'static>, picker: &CarPicker) -> Result<(Vec<Offer>, usize), String> {
    let registry = super::content::registry(o)?;
    let place = |id: &str| {
        registry
            .cars()
            .iter()
            .position(|car| car.id == id)
            .ok_or_else(|| format!("the car {id:?} is not there"))
    };
    let offers = picker
        .offers
        .iter()
        .map(|offer| {
            Ok(Offer {
                car: place(&offer.car)?,
                note: offer.note.clone(),
                choosable: offer.choosable,
                reason: offer.reason.clone(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let start = match picker.start.as_str() {
        "" => 0,
        id => {
            let car = place(id)?;
            offers
                .iter()
                .position(|offer| offer.car == car)
                .ok_or_else(|| format!("the starting car {id:?} is not one of the cars"))?
        }
    };
    Ok((offers, start))
}

/// Runs the picker the mod's program asked for and what the program answers to its outcome.
pub(super) fn run(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    picker: &CarPicker,
) -> Result<Picked, Refused> {
    let (offers, start) = match offers_of(o, picker) {
        Ok(found) => found,
        Err(why) => {
            let why = format!("asked for a car choice the game cannot show: {why}");
            log(&format!("{mod_id}: {why}"));
            super::session::refuse(mod_id, &why);
            return Ok(Picked::Done);
        }
    };
    let cars: Vec<String> = picker
        .offers
        .iter()
        .map(|offer| offer.car.clone())
        .collect();
    log(&format!(
        "{mod_id}: opens the car choice ({} cars)",
        cars.len()
    ));
    let chosen = pick(o, picker.title.clone(), offers, start)?;
    let car = chosen.map(|at| cars[at].clone());
    log(&format!(
        "{mod_id}: the car choice ends with {}",
        car.as_deref().unwrap_or("none")
    ));
    let Ok(input) = (CarPickedIn {
        token: picker.token,
        car,
    })
    .block() else {
        return Ok(Picked::Done);
    };
    let state = MenuState {
        page: 0,
        entry: String::new(),
        players: 1,
        cars: Vec::new(),
    };
    let result = super::session::call(
        o,
        mod_id,
        &EventCall {
            event: Event::CarPicked,
            param: Param::None,
            input: &input,
            context: context(),
            menu_state: Some(state),
        },
    );
    match result {
        CallResult::Reply(Decoded::Action(action)) => {
            super::menus::run(o, mod_id, mod_name, action)
        }
        other => {
            if matches!(other, CallResult::NoHandler) {
                let why = "opened a car choice but registered no car.picked handler";
                log(&format!("{mod_id}: {why}"));
                super::session::refuse(mod_id, why);
            }
            Ok(Picked::Done)
        }
    }
}
