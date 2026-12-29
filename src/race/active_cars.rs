//! The cars in force: the game's 34 with the patches of the mods in force written in and the cars
//! those mods add after them (`rc2k_core::race::car_def`), as the spec records (`CarSpecs`) and
//! the kind tables (`KindTables`) the race reads.
//!
//! A car's number is its place in the set: the game's cars keep theirs, a new car has 34 and
//! its place among the new cars. The number is what the menus, a race and a replay name a car by;
//! its model (`model_of`) is the original car whose pictures, sounds and lights it uses. A car may
//! have a model of its own instead (`CarDef::own`): a new car's, or the one a mod gave a car of the
//! game or of another mod.
//!
//! The set changes only between races (`mods::put_in_force`). A set is made once per distinct
//! list of patches and new cars and kept for the rest of the run, so a race holds plain
//! `&'static` tables; a run makes as many as the lists the player switched through, each some
//! 20 KB.

use crate::race::car_specs_store::CarSpecs;
use crate::race::kind_store::KindTables;
use rc2k_core::mods::id::ContentId;
use rc2k_core::physics::camera_view::OutsideView;
use rc2k_core::race::car_def::{
    CARS, CarDef, FIRST_OWN_RECORD, FIRST_REPLACED_RECORD, ModCar, ModPatch, SPEC_WORDS,
    cars_with_new, media_with_new,
};
use rc2k_core::race::car_media::Slot;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, RwLock};

/// The tables made from one list of patches.
pub struct ActiveCars {
    patches: Vec<ModPatch>,
    /// Whether they are those of a game without the Clio's files (`no_clio`).
    without_clio: bool,
    /// The cars the mods add: the car numbered `34 + k` is `added[k]`.
    pub added: Vec<ModCar>,
    /// Every car in force, by number.
    pub cars: Vec<CarDef>,
    /// The files the mods gave each car's sounds and menu pictures, by the names the game asks for.
    media: Vec<Vec<(Slot, String)>>,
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

    /// The place the menus' pictures and objects of car `number` have among the game's 34 models from
    /// the menus' set-up on: its base car's (a car of the game with another model keeps its place).
    /// None for a car a mod adds with a model of its own, which the menus hold only while it is near
    /// the front (`menu::car_bodies`).
    pub fn fixed_front_place_of(&self, number: u32) -> Option<u32> {
        match self.cars.get(number as usize).and_then(|car| car.own) {
            Some(own) if own.record >= FIRST_OWN_RECORD => None,
            Some(own) => own.record.checked_sub(FIRST_REPLACED_RECORD),
            None => Some(self.model_of(number)),
        }
    }

    /// The model of car `number` when it is one a mod adds with a model of its own (not the one a mod
    /// gave its base car).
    pub fn added_own_model(&self, number: u32) -> Option<rc2k_core::race::car_model::OwnModel> {
        let own = self.cars.get(number as usize)?.own?;
        (own.record >= FIRST_OWN_RECORD).then_some(own)
    }

    /// The object kind that stands for `kind` in the menus: another one when `kind` is the body of a
    /// car of the game a mod gave another model.
    pub fn shown_kind(&self, kind: u32) -> u32 {
        let games = rc2k_core::race::car_data::KIND_ROWS.iter();
        games
            .zip(&self.cars)
            .find(|(row, car)| row.object == kind && car.own.is_some())
            .map_or(kind, |(_, car)| car.kinds.object)
    }

    /// The cars with a model of their own: their numbers and models. (The added cars made from a car
    /// of the game with another model have that model too.)
    pub fn own_cars(
        &self,
    ) -> impl Iterator<Item = (u32, rc2k_core::race::car_model::OwnModel)> + '_ {
        self.cars
            .iter()
            .enumerate()
            .filter_map(|(n, car)| car.own.map(|own| (n as u32, own)))
    }

    /// Whether the pictures of car `number` are in the other texture set: those of the Clio's model,
    /// not those of a model a mod gives, whose faces name their pictures themselves.
    pub fn has_other_picture_set(&self, number: u32) -> bool {
        self.cars.get(number as usize).is_some_and(|car| {
            car.own.is_none() && car.model as u32 == rc2k_core::scene::shown::OTHER_SET_CAR
        })
    }

    /// Whether `kind` is an object kind of a car's own model (its body, its dented twin or its hull).
    pub fn is_own_kind(&self, kind: u32) -> bool {
        self.own_cars().any(|(_, own)| own.has_kind(kind))
    }

    /// The number of the new car `id`, when it is in force.
    pub fn number_of(&self, id: &ContentId) -> Option<u32> {
        let place = self.added.iter().position(|a| a.id == *id)?;
        Some((CARS + place) as u32)
    }

    /// The new car numbered `number`, none for one of the game's.
    pub fn added_car(&self, number: u32) -> Option<&ModCar> {
        self.added.get((number as usize).checked_sub(CARS)?)
    }
}

/// Every set made, the game's own (no patches) first.
static MADE: Mutex<Vec<&'static ActiveCars>> = Mutex::new(Vec::new());
/// The set in force; the game's own while nothing was put in force.
static IN_FORCE: RwLock<Option<&'static ActiveCars>> = RwLock::new(None);

/// Whether the Clio's files are not among the game's.
static NO_CLIO: AtomicBool = AtomicBool::new(false);

/// The game has not the Clio's files (an edition without the update disc): from now on, and in the
/// set in force, another car's looks stand for it (`car_def::without_clio`).
pub fn no_clio() {
    NO_CLIO.store(true, Ordering::Relaxed);
    let held = *IN_FORCE
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(set) = held {
        put_in_force(&set.patches, &set.added);
    }
}

fn made() -> MutexGuard<'static, Vec<&'static ActiveCars>> {
    MADE.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The set of `patches` and `added`, made when it was not yet.
fn set_of(patches: &[ModPatch], added: &[ModCar]) -> &'static ActiveCars {
    let without_clio = NO_CLIO.load(Ordering::Relaxed);
    let mut made = made();
    if let Some(found) = made
        .iter()
        .find(|a| a.patches == patches && a.added == added && a.without_clio == without_clio)
    {
        return found;
    }
    // The mods' choice (`mods::choose`) leaves out what has no room.
    let mut cars =
        cars_with_new(patches, added).expect("the mods' cars fit: their room was checked");
    if without_clio {
        rc2k_core::race::car_def::without_clio(&mut cars);
    }
    // Leaked on purpose: see the module's text.
    let set: &'static ActiveCars = Box::leak(Box::new(ActiveCars {
        patches: patches.to_vec(),
        without_clio,
        added: added.to_vec(),
        specs: CarSpecs::of(&cars),
        kinds: KindTables::of(&cars),
        media: media_with_new(patches, added),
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

/// Whether car `number`'s pictures are in the other texture set
/// (`ActiveCars::has_other_picture_set`).
pub fn has_other_picture_set(number: u32) -> bool {
    active().has_other_picture_set(number)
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
pub fn media_path(number: u32, slot: Slot) -> Option<Vec<u8>> {
    let files = active().media.get(number as usize)?;
    let (_, key) = files.iter().find(|(s, _)| *s == slot)?;
    Some(key.replace('/', "\\").into_bytes())
}

/// The model of its own of car `number`, if it has one.
pub fn own_model_of(number: u32) -> Option<rc2k_core::race::car_model::OwnModel> {
    active().cars.get(number as usize)?.own
}

/// The place of the own light record of car `number`, for a car with a model of its own.
pub fn own_record_of(number: u32) -> Option<u32> {
    own_model_of(number).map(|own| own.record)
}

/// The eye of the bumper or the bonnet view (16.16, the height above the ground) of car `number`,
/// where its own model gives it.
pub fn own_outside_eye(number: u32, view: OutsideView) -> Option<[u32; 3]> {
    let own = own_model_of(number)?;
    match view {
        OutsideView::Bumper => own.bumper_eye,
        OutsideView::Bonnet => own.bonnet_eye,
    }
}

/// Whether car `number` gives its lights' places itself (else it has its model's).
pub fn has_own_lights(number: u32) -> bool {
    own_model_of(number).is_some_and(|own| own.lights.is_some())
}

/// Whether hits take parts off car `number` (`rc2k_core::physics::parts::parts_come_off`).
pub fn loses_parts(number: u32) -> bool {
    let car = active().cars.get(number as usize);
    let own_parts_shown = car.is_some_and(|car| car.own.is_some() && car.kinds.shows_parts != 0);
    rc2k_core::physics::parts::parts_come_off(model_of(number), own_parts_shown)
}

/// How many cars are in force.
pub fn count() -> usize {
    active().count()
}

/// The speed index of each spec record it was asked for, worked out once in the run. The figures
/// themselves are the key: a car's number is another car's after a switch of the mods, and a
/// changed car file changes the figures.
static INDICES: Mutex<BTreeMap<[u32; SPEC_WORDS], u32>> = Mutex::new(BTreeMap::new());

/// How fast car `number` is (`rc2k_core::race::car_index`); none for a number that is no car's.
pub fn index_of(number: u32) -> Option<u32> {
    let spec = active().cars.get(number as usize)?.spec;
    let mut indices = INDICES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Some(
        *indices
            .entry(spec)
            .or_insert_with(|| rc2k_core::race::car_index::index(&spec)),
    )
}

/// Puts the cars made with `patches` and the cars `added` in force.
pub fn put_in_force(patches: &[ModPatch], added: &[ModCar]) {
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
        assert_eq!(
            [7, 33, 34, 35, 99].map(|n| set.has_other_picture_set(n)),
            [false, true, false, true, false]
        );
        assert_eq!(set.number_of(&two.id), Some(35));
        assert_eq!(set.added_car(34), Some(&one));
        assert_eq!(set.added_car(7), None);
        assert_eq!(set.specs.cars[34].engine_top, 9000);
        assert_eq!(set.specs.cars[35].engine_top, 9100);
        assert_eq!(&set.specs.cars[34].name[..5], b"34 X ");
        let tables: [fn(&KindTables) -> &Vec<u32>; 4] = [
            |k| &k.known_object_kinds,
            |k| &k.car_file_numbers,
            |k| &k.kind_light_records,
            |k| &k.car_icon_numbers,
        ];
        for table in tables {
            assert_eq!(table(&set.kinds)[34], table(&set.kinds)[5]);
            assert_eq!(table(&set.kinds)[35], table(&set.kinds)[0x21]);
            // A table has a row for each car in force, and none after.
            assert_eq!(table(&set.kinds).len(), 36);
        }
        // The game's cars are the same with or without them.
        let plain = set_of(&[], &[]);
        assert_eq!(plain.count(), 34);
        assert_eq!(plain.specs.cars[7].engine_top, set.specs.cars[7].engine_top);
        // A set is made once.
        assert!(std::ptr::eq(set, set_of(&[], &[one, two])));
    }
}
