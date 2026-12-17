//! A program's whole rally on the championship's flow (`rc2k_core::menu::championship::run_rally`):
//! the championship's drivers are replaced by the program's field for the rally and given back
//! after it, the field's times on each stage are the ones its splits are ranked against
//! (`rc2k_core::programs::race_setup::rival_times`), and the rally's end is told to the programs.

use crate::errors::{BadInput, Refused};
use crate::game_data::drivers_store::{END, IN_EVENT};
use crate::menu::owner::Screens;
use crate::menu::standings::player;
use crate::owners::Owners;
use crate::system::owner::System;
use rc2k_core::menu::player::SetupField;
use rc2k_core::programs::race_setup::rival_times;
use rc2k_core::service::repairs::seconds_available;
use rc2k_program::limits::SERVICE_PARTS;
use rc2k_program::results::{ServiceIn, ServicePart};
use rc2k_program::service::{Account, SETUPS};
use std::sync::Mutex;

/// The rally's field made the championship's drivers: the first of them, one for each rival, in
/// the player's class with the rival's car, and the table ended after them. What they replace is
/// kept (`race_setup::keep_drivers`) to be given back by `restore`.
pub(crate) fn install(o: Owners<'static>) -> Result<(), Refused> {
    let field = super::race_setup::rally_field()
        .ok_or(BadInput("a program's rally has no field of opponents"))?;
    let drivers = &o.data.cars.drivers;
    let own_class = player(&o.data.slots, 0).get().class;
    super::race_setup::keep_drivers(drivers.to_bytes(), own_class);
    // The championship's overall results are of the classes from the first: the lowest class's
    // cars (the 90 drivers of class 0 that no player races against) race in the first class.
    let class = rally_class(own_class);
    player(&o.data.slots, 0).update(|p| p.class = class);
    let mut table = drivers.write();
    let rivals = field.cars.len();
    if rivals == 0 || rivals + 1 >= table.drivers.len() {
        return Err(BadInput("a field of no rivals or more than the table holds").into());
    }
    // One driver more than the rivals: the standings put each player in the place of the last
    // driver of its class, so the player's entry takes this one's.
    let cars = field.cars.iter().copied().chain([0]);
    for (driver, car) in table.drivers.iter_mut().zip(cars) {
        driver.class = class;
        driver.car = car;
        driver.in_event = IN_EVENT;
        driver.time = 0;
        driver.total = 0;
    }
    table.drivers[rivals + 1].name_entry = END;
    Ok(())
}

/// How many entries of a standings table the sorts order: the game's `all`, or in a program's
/// rally the field, the player and no empty entry (which would sort to the front of a table B).
pub(crate) fn sorted_entries(all: usize) -> usize {
    match super::race_setup::rally_field() {
        Some(field) => (field.cars.len() + 1).min(all),
        None => all,
    }
}

/// Where the standings put each class's players: in the place of the last driver of the class, or,
/// in a program's rally, of the driver after its field (all its drivers are of one class).
pub(crate) fn player_places(game: [usize; 4]) -> [usize; 4] {
    match super::race_setup::rally_field() {
        Some(field) => [field.cars.len(); 4],
        None => game,
    }
}

/// The class a player of `class` races in over a rally.
fn rally_class(class: u32) -> u32 {
    class.max(1)
}

/// The drivers as the championship had them before the rally, and the player's class as the car
/// gave it, if the rally changed them.
pub(crate) fn restore(o: Owners<'static>) -> Result<(), Refused> {
    if let Some((bytes, class)) = super::race_setup::end_rally() {
        o.data.cars.drivers.load_bytes(&bytes)?;
        player(&o.data.slots, 0).update(|p| p.class = class);
    }
    Ok(())
}

/// The field's times on the stage whose times the game has just made: each rival's own, as the
/// stage's splits rank against them, and added to its rally total in place of the championship's
/// drawn time.
pub(crate) fn set_times(
    cars: &crate::game_data::owner::Cars,
    screens: &Screens,
    system: &System,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    let Some(field) = super::race_setup::rally_field() else {
        return Ok(());
    };
    let record = crate::menu::calc_cpu_times::record(screens, system, tables)?;
    let classes = record
        .record(&system.records().stage_tables())?
        .class_times();
    let mut table = cars.drivers.write();
    for (driver, time) in table.drivers.iter_mut().zip(rival_times(&field, classes)) {
        // The game's own draw made `driver.time` and added it to the total: the field's replaces it.
        driver.total = driver.total.wrapping_sub(driver.time).wrapping_add(time);
        driver.time = time;
    }
    Ok(())
}

fn log(text: &str) {
    crate::program_log::log(&format!("mods: rally service: {text}"));
}

/// Who did the service between two stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Service {
    /// The game's own service area is to be shown: the program has no `rally.service` handler.
    Game,
    /// The program of the rally did it (its pages, or no service at all).
    Program,
}

/// The service a program's pages run: its mod and the work done so far.
struct Servicing {
    owner: String,
    account: Account,
}

static SERVICING: Mutex<Option<Servicing>> = Mutex::new(None);

fn servicing() -> std::sync::MutexGuard<'static, Option<Servicing>> {
    SERVICING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The setups of a car, in the order of `rc2k_program::service::SETUPS`.
const SETUP_FIELDS: [SetupField; SETUPS] = [
    SetupField::GearRatio,
    SetupField::Tyre,
    SetupField::RideHeight,
    SetupField::Stiffness,
    SetupField::BrakeBalance,
    SetupField::SteeringSensitivity,
];

/// The service between two stages of a program's rally, after the game has worked out what each
/// part would take (`driver_stats`): a program that has a `rally.service` handler is given the
/// car's parts, setups and the time the service allows and answers with the page to show (or none:
/// no service); until the pages end it may repair parts and set setups (`repair_parts`,
/// `set_setup`), and the time it went over the allowed is the next stage's penalty. A program
/// without the handler leaves the game's service area to be shown.
pub(crate) fn service(
    o: Owners<'static>,
    player: crate::menu::standings::PlayerCell,
) -> Result<Service, Refused> {
    use rc2k_program::event::Event;
    let (Some(owner), Some(progress)) = (
        super::race_setup::rally_owner(),
        super::race_setup::rally_progress(),
    ) else {
        return Ok(Service::Game);
    };
    let times = o.data.service.repair_times.get();
    let car = player.get();
    let parts = std::array::from_fn(|k| ServicePart {
        damage: car.damage[k],
        seconds: times[k],
    });
    let setups = SETUP_FIELDS.map(|field| field.get(player.get()));
    let minutes = o.menus.screens.event.read().service.minutes;
    let available = seconds_available(minutes);
    let input = ServiceIn {
        token: super::race_setup::rally_token(),
        stage: u8::try_from(progress.finished).unwrap_or(u8::MAX),
        stages: u8::try_from(progress.stages).unwrap_or(u8::MAX),
        seconds_available: available,
        parts,
        setups,
        flat_seconds: [times[12], times[13], times[14], times[15]],
    }
    .block()
    .map_err(|_| BadInput("the service's input does not fit a block"))?;
    let answer = super::race_events::ask_owner(o, Event::RallyService, &owner, &input);
    // The programs that asked to be told of every race hear of the service too.
    super::race_events::tell_the_others(o, Event::RallyService, &owner, &input);
    let name_of_owner = || {
        super::menus::programs_in_force()
            .into_iter()
            .find_map(|(id, name)| (id == owner).then_some(name))
            .unwrap_or_else(|| owner.clone())
    };
    match after_service(answer) {
        AfterService::Game => Ok(Service::Game),
        AfterService::Page(page) => {
            let name = name_of_owner();
            *servicing() = Some(Servicing {
                owner: owner.clone(),
                account: Account::new(times, available, setups),
            });
            let ran = crate::menu::advanced_loop::run_service_page(o, &owner, &name, page);
            // What went over the time allowed is added to the next stage's time (the service
            // area's own rule: its "money" is the seconds, times 100 into the car's record).
            let penalty = servicing().take().map_or(0, |s| s.account.penalty());
            o.menus.screens.state.write().driver_stats.money = penalty;
            log(&format!(
                "{owner}: the service ends with a penalty of {penalty} s"
            ));
            ran?;
            Ok(Service::Program)
        }
        AfterService::Notice(said) => {
            super::race_events::show_notice(&owner, &name_of_owner(), Event::RallyService, said);
            Ok(Service::Program)
        }
        AfterService::Nothing => Ok(Service::Program),
    }
}

/// What the game does with the answer of a rally's program to `rally.service`.
#[derive(Debug, PartialEq)]
enum AfterService {
    /// The program has no handler: the game's own service area is shown.
    Game,
    /// The program's page is the service.
    Page(u32),
    /// No service; what the program says in its place (a message) is shown as after any race
    /// event.
    Notice(rc2k_program::action::Action),
    /// No service: the program was stopped or its answer refused (it was told off already).
    Nothing,
}

fn after_service(answer: super::interface::CallResult) -> AfterService {
    use super::interface::CallResult;
    use rc2k_core::programs::interface::reply::Decoded;
    use rc2k_program::action::Action;
    match answer {
        CallResult::NoHandler => AfterService::Game,
        CallResult::Reply(Decoded::Action(Action::OpenPage(page))) => AfterService::Page(page),
        CallResult::Reply(Decoded::Action(said)) => AfterService::Notice(said),
        _ => AfterService::Nothing,
    }
}

#[cfg(test)]
mod service_tests {
    use super::super::interface::CallResult;
    use super::*;
    use rc2k_core::programs::interface::reply::Decoded;
    use rc2k_program::action::{Action, MessageKind};

    #[test]
    fn a_service_is_the_programs_page_and_a_message_in_its_place_is_shown() {
        assert_eq!(after_service(CallResult::NoHandler), AfterService::Game);
        assert_eq!(
            after_service(CallResult::Reply(Decoded::Action(Action::OpenPage(4)))),
            AfterService::Page(4)
        );
        let said = Action::ShowMessage {
            text: "No service on this rally".into(),
            kind: MessageKind::Info,
        };
        assert_eq!(
            after_service(CallResult::Reply(Decoded::Action(said.clone()))),
            AfterService::Notice(said)
        );
        assert_eq!(after_service(CallResult::Off), AfterService::Nothing);
    }
}

/// Runs `work` on the service of mod `mod_id`'s program, or refuses the program for asking for
/// work outside one or for work the service does not allow (`why`).
fn at_service(
    mod_id: &str,
    what: &str,
    work: impl FnOnce(&mut Account) -> Result<(), &'static str>,
) -> bool {
    let mut guard = servicing();
    let result = match guard.as_mut().filter(|s| s.owner == mod_id) {
        None => {
            let why = format!("asked to {what}, which only a page of its rally's service may");
            drop(guard);
            super::session::refuse(mod_id, &why);
            return false;
        }
        Some(service) => work(&mut service.account),
    };
    drop(guard);
    match result {
        Ok(()) => true,
        Err(e) => {
            super::session::refuse(mod_id, &format!("asked to {what}: {e}"));
            false
        }
    }
}

/// The program `mod_id` repairs the parts of the player's car in `parts` (a bit for each), from a
/// page of the service it was asked for.
pub(crate) fn repair_parts(o: Owners<'static>, mod_id: &str, parts: u16) {
    if !at_service(mod_id, "repair parts", |account| account.repair(parts)) {
        return;
    }
    let mut repaired = Ok(());
    player(&o.data.slots, 0).update(|p| {
        for part in (0..SERVICE_PARTS).filter(|part| parts >> part & 1 == 1) {
            repaired = repaired.and_then(|()| p.repair_service_part(part));
        }
    });
    match repaired {
        Ok(()) => log(&format!(
            "{mod_id}: repaired parts {parts:#b}, the damage now {:?}",
            player(&o.data.slots, 0).get().damage
        )),
        Err(e) => super::session::refuse(
            mod_id,
            &format!("asked to repair parts {parts:#b}: {}", e.0),
        ),
    }
}

/// The program `mod_id` sets one of the player's car's setups, from a page of the service.
pub(crate) fn set_setup(o: Owners<'static>, mod_id: &str, setup: u8, value: u32) {
    let at = usize::from(setup);
    if !at_service(mod_id, "set a setup", |account| {
        account.set_setup(at, value)
    }) {
        return;
    }
    player(&o.data.slots, 0).update(|p| *SETUP_FIELDS[at].of(p) = value);
    log(&format!("{mod_id}: setup {setup} set to {value}"));
}

/// The rally is over: the programs are told how it ended, by the player's total against the
/// field's totals.
pub(crate) fn over(o: Owners<'static>) {
    let Some(field) = super::race_setup::rally_field() else {
        return;
    };
    let total = player(&o.data.slots, 0).get().total;
    let totals: Vec<u32> = o.data.cars.drivers.read().drivers[..field.cars.len()]
        .iter()
        .map(|d| d.total)
        .collect();
    super::race_events::program_rally_ended(o, total, &totals);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_class_races_in_the_first_the_others_in_their_own() {
        assert_eq!([0, 1, 2, 3].map(rally_class), [1, 1, 2, 3]);
    }
}
