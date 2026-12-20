//! `menu::run_event_races`: an event's races. The computer drivers' times are made
//! (`menu::calc_cpu_times`); eight drivers picked by lot among the event's drivers (the first
//! 178) have a fixed amount plus a random number under 3000 added to both their time fields, and
//! one to four drivers by lot that are still running drop out (their state set to dropped out and
//! both time fields to the drop-out time). With `reset_times` set the players' times are reset;
//! otherwise standings table A is built from the drivers, sorted by time, and the summary kept.
//! Then by the event mode (`event_kind`): modes 9 and 14 run one race, 10 and 15 the same with
//! the kept value, 11 to 18 have each player taking part race in turn; a result of -1 ends
//! the event, -2 resets the players' times and sets the front end up again. Last, each player's
//! service time spent is cleared (`menu::clear_service_spent`).
//!
//! Refuses fewer than 178 drivers or fewer than four still running among them (the drop-out draw
//! would never end), a missing player for the mode, and what the steps refuse, before anything.

use crate::errors::Fault;
use crate::errors::{BadInput, Refused};

use crate::game_data::drivers_store::IN_EVENT;
use crate::game_data::owner::Cars;
use crate::menu::owner::{Play, Screens};
use crate::menu::standings::*;
use crate::owners::Owners;
use crate::race::state_store::{Word, state_word};
use rc2k_core::menu::event_races::{self as races, PICKED, Step, Var};
use rc2k_core::race::outcome::RaceOutcome;

/// The game for `rc2k_core::menu::event_races`: the variables at their addresses, the
/// steps, the race and the front end.
struct Game<'a> {
    cars: &'a Cars,
    screens: &'a Screens,
    play: &'a Play,
    owners: Owners<'static>,
    /// How many drivers are walked.
    walked: usize,
    /// The stage's track pack entry.
    pack: crate::records::trakpak_entry::Track,
    /// The driver `running` last asked about (the one `drop_out` drops).
    asked: Option<usize>,
    /// A refused read or write of the core's variables (checked at each step and at the end).
    fault: Fault,
}

impl<'a> Game<'a> {
    /// Driver `k` of the walked ones; past them a refusal kept for the next check (the core
    /// picks under `PICKED`, which `run_event_races` checks the walk reaches).
    fn driver(&self, k: u32) -> Option<usize> {
        let d = ((k as usize) < self.walked).then_some(k as usize);
        if d.is_none() {
            self.fault
                .ok::<()>(Err(BadInput("a driver past the walked ones")));
        }
        d
    }
}

/// The variables that are words of the race's state.
fn word(v: Var) -> Word {
    match v {
        Var::CheatSwitch => state_word!(settings.direction),
        Var::RaceKept => state_word!(settings.kept),
        Var::Cheats => unreachable!("the cheats are plain fields, `get` and `set` handle them"),
        Var::Kept => unreachable!("the kept word is a plain field, `get` and `set` handle it"),
        Var::GoesOn | Var::Current => {
            unreachable!("the event's words are plain fields, `get` and `set` handle them")
        }
    }
}

impl races::EventRaces for Game<'_> {
    type Error = Refused;

    fn get(&mut self, v: Var) -> u32 {
        match v {
            Var::Cheats => return self.owners.data.cheats.read().cheats,
            Var::Kept => return self.screens.flow.read().kept,
            Var::GoesOn => return u32::from(self.screens.event.read().event_goes_on),
            Var::Current => return self.screens.event.read().current_player,
            _ => {}
        }
        self.owners.race.shared.state.word(word(v))
    }

    fn outcome(&mut self, car: u32) -> RaceOutcome {
        self.owners.race.shared.state.data().outcome(car as usize)
    }

    fn clear_outcome(&mut self, car: u32) {
        self.owners
            .race
            .shared
            .state
            .data_mut()
            .set_outcome(car as usize, RaceOutcome::NoResult);
    }

    fn set(&mut self, v: Var, value: u32) {
        match v {
            Var::Cheats => self.owners.data.cheats.write().cheats = value,
            Var::Kept => self.screens.flow.write().kept = value,
            Var::GoesOn => {
                self.screens.event.write().event_goes_on = rc2k_core::menu::flow::flag_of(value);
            }
            Var::Current => self.screens.event.write().current_player = value,
            _ => self.owners.race.shared.state.set_word(word(v), value),
        }
    }

    fn step(&mut self, s: Step) -> Result<(), Refused> {
        let race = self.owners.race;
        let (screens, play) = (self.screens, self.play);
        let tables = &self.owners.saves.best_tables;
        self.fault.check()?;
        match s {
            Step::CpuTimes => {
                crate::menu::calc_cpu_times::calc_cpu_times(
                    self.cars,
                    screens,
                    self.owners.system,
                    self.owners.race,
                    tables,
                )?;
                // A program's rally: the field's own times in place of the drawn ones.
                crate::programs::rally::set_times(self.cars, screens, self.owners.system, tables)?;
            }
            Step::ResetPlayerTimes => {
                crate::menu::reset_player_times::reset_player_times(
                    screens,
                    &self.owners.data.slots,
                )?;
            }
            Step::StandingsFromDrivers => {
                crate::menu::standings_from_drivers::standings_from_drivers(
                    self.owners.string_owners(),
                    self.cars,
                    tables,
                )?;
            }
            Step::SortByTime => {
                crate::menu::sort_standings_by_time::sort_standings_by_time(
                    screens,
                    &self.owners.data.slots,
                    tables,
                )?;
            }
            Step::CopySummary => {
                crate::menu::copy_standings_summary::copy_standings_summary(screens, tables)?;
            }
            Step::RaceInfo => {
                // An event's stage is the game's own, whatever the stage choice last showed; a
                // mod's rally run whole drives the stages the mod adds.
                let stages = self.owners.system.records().stage_tables();
                let record =
                    crate::menu::calc_cpu_times::record(screens, self.owners.system, tables)?;
                stages.select_race_stage(record);
                // And each stage the way the rally lists it (the game's own go the one way the
                // championship has).
                if record.table.mod_rally().is_some() {
                    race.shared.state.data_mut().settings.direction =
                        stages.direction_of(record, 0);
                }
                crate::race::program_course::finish();
                // The summary's block, 0 for none (the race reads it:
                // `RACE_STATE.settings.rivals`).
                race.shared.state.data_mut().settings.rivals =
                    play.champ_view.read().summary_word();
                let stage = self
                    .pack
                    .stage(&self.owners.system.records().stage_tables())?;
                race.shared.state.data_mut().settings.stage = stage;
            }
            Step::Race { next } => {
                crate::race::single_rally_race::single_rally_race(
                    self.owners,
                    u32::from(next),
                    rc2k_core::menu::flow::RaceKind::Championship.word(),
                )?;
            }
            Step::ReloadFrontEnd => crate::menu::reload_front_end::reload_front_end(self.owners)?,
            Step::ClearServiceSpent => {
                crate::menu::clear_service_spent::clear_service_spent(&self.owners.data.slots)?;
            }
        }

        Ok(())
    }

    fn below(&mut self, n: u32) -> Result<u32, Refused> {
        Ok(self.owners.race.shared.random.random_below(n)?)
    }

    fn slow(&mut self, k: u32, added: u32) {
        if let Some(k) = self.driver(k) {
            let d = &mut self.cars.drivers.write().drivers[k];
            d.time = d.time.wrapping_add(added);
            d.total = d.total.wrapping_add(added);
        }
    }

    fn running(&mut self, k: u32) -> bool {
        self.asked = self.driver(k);
        self.asked
            .is_some_and(|d| self.cars.drivers.read().drivers[d].in_event == races::RUNNING)
    }

    fn drop_out(&mut self) {
        if let Some(d) = self.asked {
            let d = &mut self.cars.drivers.write().drivers[d];
            d.in_event = races::DROPPED;
            d.time = races::DROPPED_TIME;
            d.total = races::DROPPED_TIME;
        }
    }

    fn takes_part(&mut self, i: u32) -> bool {
        player(&self.owners.data.slots, i).get().participation()
            == rc2k_core::menu::player::Participation::TakesPart
    }

    fn fourth_out(&mut self) {
        player(&self.owners.data.slots, 3).update(|q| {
            q.time = rc2k_core::menu::event::NO_TIME;
            q.set_participation(rc2k_core::menu::player::Participation::Out);
        });
    }
}

pub fn run_event_races(o: Owners<'static>) -> Result<(), Refused> {
    let (cars, screens, play) = (&o.data.cars, &o.menus.screens, &o.menus.play);
    let walked = walked(cars)?;
    // A program's rally has its field, not the championship's drivers (nobody is shaken by lot).
    let field = crate::programs::race_setup::rally_field().is_some();
    let few_running = !field
        && (walked < PICKED as usize
            || cars.drivers.read().drivers[..PICKED as usize]
                .iter()
                .filter(|d| d.in_event == IN_EVENT)
                .count()
                < 4);
    if few_running {
        return Err(BadInput("fewer than 178 drivers, or fewer than four still running").into());
    }
    let mode = {
        let event = screens.event.read();
        races::RacesMode::of_event_mode(event.event_kind, event.player_count)
    };
    let reset_only = play.champ_view.read().reset_times;
    let rec = crate::menu::calc_cpu_times::record(screens, o.system, &o.saves.best_tables)?;
    crate::menu::calc_cpu_times::check(cars, screens, o.system, o.race, rec)?;
    let pack = crate::records::trakpak_entry::track_of(&o.system.records().stage_tables(), rec)?;
    let mut game = Game {
        cars,
        screens,
        play,
        owners: o,
        walked,
        pack,
        asked: None,
        fault: Fault::default(),
    };
    let done = races::run_event_races(&mut game, mode, reset_only, !field);
    game.fault.check()?;
    done
}
