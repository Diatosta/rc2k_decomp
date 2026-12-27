//! The cars in force: the game's 34 with the patches of the mods in force written in and the cars
//! those mods add after them (`rc2k_core::race::car_def`), as the spec records (`CarSpecs`) and
//! the kind tables (`KindTables`) the race reads.
//!
//! A car's number is its place in the set: the game's cars keep theirs, a new car has 34 and
//! its place among the new cars. The number is what the menus, a race and a replay name a car by;
//! its model (`model_of`) is the original car whose pictures, sounds and lights it uses.
//!
//! The set changes only between races (`mods::put_in_force`). A set is made once per distinct
//! list of patches and new cars and kept for the rest of the run, so a race holds plain
//! `&'static` tables; a run makes as many as the lists the player switched through, each some
//! 20 KB.

use crate::race::car_specs_store::CarSpecs;
use crate::race::kind_store::KindTables;
use rc2k_core::mods::id::ContentId;
use rc2k_core::race::car_def::{CarDef, CarPatch, ModCar, cars_with_new};
use std::sync::{Mutex, MutexGuard, RwLock};

/// The tables made from one list of patches.
pub struct ActiveCars {
    patches: Vec<CarPatch>,
    /// The cars the mods add: the car numbered `34 + k` is `added[k]`.
    pub added: Vec<ModCar>,
    /// Every car in force, by number.
    pub cars: Vec<CarDef>,
    pub specs: CarSpecs,
    pub kinds: KindTables,
}

impl ActiveCars {
    /// How many cars there are.
    pub fn count(&self) -> usize {
        self.cars.len()
    }

    /// The original car whose model car `number` has: its own number for the game's cars. A
    /// number that is no car's is returned as it is.
    pub fn model_of(&self, number: u32) -> u32 {
        self.cars
            .get(number as usize)
            .map_or(number, |car| car.model as u32)
    }

    /// The place of the light record of car `number`'s shape: its own base car's number, or the place
    /// of the car's own record. A number that is no car's is returned as it is.
    pub fn shape_of(&self, number: u32) -> u32 {
        self.cars
            .get(number as usize)
            .map_or(number, rc2k_core::race::car_def::CarDef::shape)
    }

    /// The place the menus' pictures and objects of car `number` have among the models: its base
    /// car's, or 34 and the car's place among the cars with a model of their own.
    pub fn front_place_of(&self, number: u32) -> u32 {
        match self.cars.get(number as usize).and_then(|car| car.own) {
            Some(own) => own.record - 1,
            None => self.model_of(number),
        }
    }

    /// The cars with a model of their own: their numbers and models.
    pub fn own_cars(
        &self,
    ) -> impl Iterator<Item = (u32, rc2k_core::race::car_model::OwnModel)> + '_ {
        self.cars
            .iter()
            .enumerate()
            .filter_map(|(n, car)| car.own.map(|own| (n as u32, own)))
    }

    /// Whether `kind` is an object kind of a car's own model (its body, its dented twin or its hull).
    pub fn is_own_kind(&self, kind: u32) -> bool {
        self.own_cars().any(|(_, own)| own.has_kind(kind))
    }

    /// The number of the new car `id`, when it is in force.
    pub fn number_of(&self, id: &ContentId) -> Option<u32> {
        let place = self.added.iter().position(|a| a.id == *id)?;
        Some((rc2k_core::race::car_def::CARS + place) as u32)
    }

    /// The new car numbered `number`, none for one of the game's.
    pub fn added_car(&self, number: u32) -> Option<&ModCar> {
        self.added
            .get((number as usize).checked_sub(rc2k_core::race::car_def::CARS)?)
    }
}

/// Every set made, the game's own (no patches) first.
static MADE: Mutex<Vec<&'static ActiveCars>> = Mutex::new(Vec::new());
/// The set in force; the game's own while nothing was put in force.
static IN_FORCE: RwLock<Option<&'static ActiveCars>> = RwLock::new(None);

fn made() -> MutexGuard<'static, Vec<&'static ActiveCars>> {
    MADE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The set of `patches` and `added`, made when it was not yet.
fn set_of(patches: &[CarPatch], added: &[ModCar]) -> &'static ActiveCars {
    let mut made = made();
    if let Some(found) = made
        .iter()
        .find(|a| a.patches == patches && a.added == added)
    {
        return found;
    }
    // The mods' choice (`mods::choose`) leaves out what has no room.
    let cars = cars_with_new(patches, added).expect("the mods' cars fit: their room was checked");
    // Leaked on purpose: see the module's text.
    let set: &'static ActiveCars = Box::leak(Box::new(ActiveCars {
        patches: patches.to_vec(),
        added: added.to_vec(),
        specs: CarSpecs::of(&cars),
        kinds: KindTables::of(&cars),
        cars,
    }));
    made.push(set);
    set
}

/// The cars in force.
pub fn active() -> &'static ActiveCars {
    let held = *IN_FORCE
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    held.unwrap_or_else(|| set_of(&[], &[]))
}

/// The spec records in force.
pub fn specs() -> &'static CarSpecs {
    &active().specs
}

/// The kind tables in force.
pub fn kinds() -> &'static KindTables {
    &active().kinds
}

/// The original car whose model the car `number` has (`ActiveCars::model_of`).
pub fn model_of(number: u32) -> u32 {
    active().model_of(number)
}

/// The place of car `number`'s pictures and object in the menus (`ActiveCars::front_place_of`).
pub fn front_place_of(number: u32) -> u32 {
    active().front_place_of(number)
}

/// The place of the light record of the shape of car `number` (`ActiveCars::shape_of`).
pub fn shape_of(number: u32) -> u32 {
    active().shape_of(number)
}

/// The icon pictures a mod gave car `number`, when it did (`CarDef::icon`).
pub fn icon_of(number: u32) -> Option<rc2k_core::race::car_def::IconPictures> {
    active().cars.get(number as usize)?.icon
}

/// The game's path of the file a mod gave car `number` for `slot` (backslashes between the parts, as
/// the game writes its paths), when it did.
pub fn media_path(number: u32, slot: rc2k_core::race::car_media::Slot) -> Option<Vec<u8>> {
    let car = active().added_car(number)?;
    let key = car.car.media.game_key(&car.id, slot)?;
    Some(key.replace('/', "\\").into_bytes())
}

/// The place of the own light record of car `number`, for a car with a model of its own.
pub fn own_record_of(number: u32) -> Option<u32> {
    active()
        .cars
        .get(number as usize)?
        .own
        .map(|own| own.record)
}

/// Whether car `number` gives its lights' places itself (else it has its model's).
pub fn has_own_lights(number: u32) -> bool {
    let car = active().cars.get(number as usize);
    car.and_then(|car| car.own)
        .is_some_and(|own| own.lights.is_some())
}

/// How many cars are in force.
pub fn count() -> usize {
    active().count()
}

/// Puts the cars made with `patches` and the cars `added` in force.
pub fn put_in_force(patches: &[CarPatch], added: &[ModCar]) {
    let set = set_of(patches, added);
    *IN_FORCE
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(set);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::race::car_def::NewCar;

    fn added(id: &str, model: usize, top: u32) -> ModCar {
        let text = format!("[car]\nname = \"X\"\nmodel = {model}\n[spec]\nengine_top = {top}\n");
        let car = NewCar::parse(id, &text).unwrap();
        ModCar {
            id: car.content_id(&"m".parse().unwrap()),
            car,
            own: None,
            icon: None,
        }
    }

    #[test]
    fn new_cars_are_numbered_after_the_games_and_take_their_models_rows() {
        let (one, two) = (added("one", 5, 9000), added("two", 0x21, 9100));
        let set = set_of(&[], &[one.clone(), two.clone()]);
        assert_eq!(set.count(), 36);
        // The models: the game's cars their own, a new car its original's; a number that is no
        // car's is left as it is.
        assert_eq!([7, 34, 35, 99].map(|n| set.model_of(n)), [7, 5, 0x21, 99]);
        assert_eq!(set.number_of(&two.id), Some(35));
        assert_eq!(set.added_car(34), Some(&one));
        assert_eq!(set.added_car(7), None);
        assert_eq!(set.specs.cars[34].engine_top, 9000);
        assert_eq!(set.specs.cars[35].engine_top, 9100);
        assert_eq!(&set.specs.cars[34].name[..5], b"34 X ");
        for table in [
            |k: &KindTables| k.known_object_kinds,
            |k: &KindTables| k.car_file_numbers,
            |k: &KindTables| k.kind_light_records,
            |k: &KindTables| k.car_icon_numbers,
        ] {
            assert_eq!(table(&set.kinds)[34], table(&set.kinds)[5]);
            assert_eq!(table(&set.kinds)[35], table(&set.kinds)[0x21]);
            // The rows after the cars there are stay empty.
            assert_eq!(table(&set.kinds)[36], 0);
        }
        // The game's cars are the same with or without them.
        let plain = set_of(&[], &[]);
        assert_eq!(plain.count(), 34);
        assert_eq!(plain.specs.cars[7].engine_top, set.specs.cars[7].engine_top);
        // A set is made once.
        assert!(std::ptr::eq(set, set_of(&[], &[one, two])));
    }
}
