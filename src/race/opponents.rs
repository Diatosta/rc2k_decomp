//! The rules of a race that the original game does not have: how many different cars the
//! computer drivers of the arcade and of a network race drive, which cars those may be
//! (`rc2k_core::race::opponents`), and ghost mode (the race's cars pass through each other,
//! `RaceShared::ghost_cars`).
//!
//! The player's settings of the opponents are the advanced page's, kept in `rc2k.toml`. Each
//! race is given its rules where it is set up: a race of this machine the player's settings and
//! no ghost mode, a network race the host's (they travel with its record), a replay those its
//! race was played by. A race set up by none of these (the credits') is played by the original's.

use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use rc2k_core::menu::car_lists::{self, CarList};
use rc2k_core::race::opponents::{Rules, Which, any_candidates};
use rc2k_core::race::replay_v2::RaceRules;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// The player's settings: the count, and the choice as its word.
static CHOSEN_KINDS: AtomicU32 = AtomicU32::new(rc2k_core::race::opponents::LEAST_KINDS);
static CHOSEN_WHICH: AtomicU32 = AtomicU32::new(0);

/// The opponents' settings the player chose on the advanced page.
pub fn chosen() -> Rules {
    Rules::held(
        CHOSEN_KINDS.load(Ordering::Relaxed),
        Which::from_word(CHOSEN_WHICH.load(Ordering::Relaxed)).unwrap_or_default(),
    )
}

pub fn set_chosen(rules: Rules) {
    CHOSEN_KINDS.store(rules.kinds, Ordering::Relaxed);
    CHOSEN_WHICH.store(rules.which.word(), Ordering::Relaxed);
}

/// What the race being set up or played draws its opponents by.
struct InForce {
    rules: Rules,
    /// The cars "any" may draw, the first car's among them (`any_candidates` takes it out).
    listed: Vec<u32>,
    /// What an arcade race's "any" draws from the listed cars by.
    seed: u32,
}

static IN_FORCE: Mutex<InForce> = Mutex::new(InForce {
    rules: Rules {
        kinds: rc2k_core::race::opponents::LEAST_KINDS,
        which: Which::Original,
    },
    listed: Vec::new(),
    seed: 0,
});

/// The number of a level's first stage.
const FIRST_STAGE: u32 = 1;

/// The seed of the arcade level being played, kept from its first stage to its last so that
/// its rivals stay the same cars. None before the program's first level with "any" in force.
static LEVEL_SEED: Mutex<Option<u32>> = Mutex::new(None);

/// The seed for the stage about to be raced: a new one at a level's first stage (each go at a
/// level meets other cars) and when none is kept (a level taken up again after a start).
/// The race's own noise seed does not serve: the arcade's stages count from 1 where the race
/// draws it for stage 0 alone, so it is the same in every arcade race.
fn level_seed(o: Owners<'_>) -> u32 {
    let (_, stage) = o.menus.play.arcade.position();
    let first_stage = stage <= FIRST_STAGE;
    let mut kept = LEVEL_SEED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if first_stage {
        *kept = None;
    }
    *kept.get_or_insert_with(|| o.race.shared.random.next_random())
}

fn lock() -> std::sync::MutexGuard<'static, InForce> {
    IN_FORCE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The opponents' settings of the race in hand. Once an arcade race's cars are drawn, the
/// count is how many different cars were drawn (`set_drawn`).
pub fn in_force() -> Rules {
    lock().rules
}

/// The cars "any" draws from for a first car `first`, the same on every machine that has the
/// same cars: those listed for the race without the first car's own.
pub fn any_cars(first: u32) -> Vec<u32> {
    any_candidates(lock().listed.iter().copied(), first)
}

/// The seed an arcade race's "any" draws by.
pub fn any_seed() -> u32 {
    lock().seed
}

/// The arcade race drew `kinds` different cars for its opponents: the race is set up, and its
/// replay kept, with that many.
pub fn set_drawn(kinds: u32) {
    lock().rules.kinds = kinds;
}

fn put_in_force(race: &crate::race::owner::Race, rules: Rules, listed: Vec<u32>, ghost: bool) {
    *lock() = InForce {
        rules,
        listed,
        seed: 0,
    };
    race.shared.ghost_cars.store(ghost, Ordering::Relaxed);
}

/// The original game's rules, for a race nothing else sets up (the credits') and when a
/// replay is closed.
pub fn clear(race: &crate::race::owner::Race) {
    put_in_force(race, Rules::default(), Vec::new(), false);
}

/// The cars of `list` as the menus hand it out (the mods' cars after the game's), by number.
fn listed_cars(o: Owners<'_>, list: CarList) -> Result<Vec<u32>, BadInput> {
    let mut cars = Vec::new();
    for n in 0..crate::menu::lists_store::most_list_entries() {
        let entry = o.menus.lists.car_entry(
            crate::menu::lists_store::CarListParts::of(o.menus, o.data),
            list,
            n,
        )?;
        if entry == car_lists::END {
            break;
        }
        cars.push(crate::game_data::cars_store::description(&o.data.cars.table, entry)?.car);
    }
    Ok(cars)
}

/// A race of this machine is about to be set up: the player's settings, and no ghost mode
/// (but in a test that asks for it: only a network session's host sets it for players). "Any"
/// draws from the cars the player may choose for the arcade: the game's, a cheat's car while
/// its cheat is on, and the cars of the mods.
pub fn begin_local_race(o: Owners<'_>) -> Result<(), Refused> {
    let rules = chosen();
    let listed = match rules.which {
        Which::Original => Vec::new(),
        Which::Any => listed_cars(
            o,
            crate::menu::cheat_car_list::cheat_car_list(o.data).unwrap_or(CarList::Second),
        )?,
    };
    put_in_force(o.race, rules, listed, crate::remote::local_ghost());
    if rules.which == Which::Any {
        let seed = level_seed(o);
        lock().seed = seed;
    }
    Ok(())
}

/// A network race is about to be set up: the host's settings `rules` and ghost mode `ghost`.
/// "Any" draws from the game's own cars and the cars of the session's mods, which every
/// machine of the session has; a cheat's car is one machine's alone and is not drawn.
pub fn begin_network_race(o: Owners<'_>, rules: Rules, ghost: bool) -> Result<(), Refused> {
    let listed = match rules.which {
        Which::Original => Vec::new(),
        Which::Any => listed_cars(o, CarList::Cheat)?,
    };
    put_in_force(o.race, rules, listed, ghost);
    Ok(())
}

/// A replay's race is about to be set up: the rules its race was played by (the original's for
/// a replay that keeps none). Its cars are the replay's own, so none are listed.
pub fn begin_replay(race: &crate::race::owner::Race, rules: Option<RaceRules>) {
    let rules = rules.unwrap_or_default();
    put_in_force(race, rules.opponents, Vec::new(), rules.ghost);
}

/// The rules the race in hand is played by, for its replay: the opponents' settings only of an
/// arcade race, whose set-up reads them (any other race's replay keeps its cars one by one).
pub fn record(race: &crate::race::owner::Race) -> Option<RaceRules> {
    let arcade = race.shared.vars().run_kind == rc2k_core::menu::flow::RaceKind::Arcade.word();
    let rules = RaceRules {
        opponents: if arcade { in_force() } else { Rules::default() },
        ghost: race.shared.ghost_cars.load(Ordering::Relaxed),
    };
    (!rules.is_original()).then_some(rules)
}
