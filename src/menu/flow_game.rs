//! The game for `rc2k_core::menu::flow`: the event flows' variables at their
//! addresses, their callees, the record the last search found and the car
//! list handed on to the car choice.

use crate::errors::{BadInput, FatalError, Fault, Refused};
use crate::menu::event_flow::*;
use crate::menu::event_store::EventWord;
use crate::menu::lists_store::CarList;
use crate::menu::owner::Menus;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};
use crate::menu::standings::Which;
use crate::records::stages_store::RecordRef;
use rc2k_core::menu::event::{EventKind, EventType};
use rc2k_core::menu::flow::{self, Picture, PictureRead, Var};
use rc2k_core::menu::leaving::Switch;
use rc2k_core::menu::modes::{ClassMode, EventMode};
use rc2k_core::menu::player::Participation;
use rc2k_core::race::outcome::RaceOutcome;

pub struct Game<'a> {
    /// The menus' owner.
    menus: &'a Menus,
    /// The game's owners, for the screens the flows enter.
    owners: crate::owners::Owners<'static>,
    /// The record `Call::FindRecord` found, read through `Var::Record`.
    record: Option<RecordRef>,
    /// The car list the next car choice shows (`Game::hand_cars`, `Call::CheatCarList`).
    cars: Option<CarList>,
    /// A refused read or write of the core's variables (checked at each call and at the end).
    fault: Fault,
}

impl<'a> Game<'a> {
    pub fn new(o: crate::owners::Owners<'static>) -> Self {
        Self {
            menus: o.menus,
            owners: o,
            record: None,
            cars: None,
            fault: Fault::default(),
        }
    }

    /// Runs a flow on this game; a refused read or write of its variables ends it.
    pub fn run<T>(
        mut self,
        flow: impl FnOnce(&mut Game<'a>) -> Result<T, Refused>,
    ) -> Result<T, Refused> {
        let done = flow(&mut self);
        self.fault.check()?;
        done
    }

    /// The car list the next car choice shows, if one was handed.
    pub(super) fn handed_cars(&self) -> Option<CarList> {
        self.cars
    }
}

/// The player's fields the flows read and write.
#[derive(Clone, Copy)]
enum PlayerField {
    Time,
}

impl PlayerField {
    fn of(self, p: &mut rc2k_core::menu::player::Player) -> &mut u32 {
        match self {
            PlayerField::Time => &mut p.time,
        }
    }
}

/// The variables kept as plain fields.
#[derive(Clone, Copy)]
enum PlainField {
    Cheats,
    Answer,
    CarListKind,
    StartSection,
    StartSectionA8,
    Event(EventWord),
    ClassMode,
    ReviewKind,
    ChampMode,
    ChampResetTimes,
    ChampServices,
    SpeechChannel,
    Round,
    /// Player `n`'s total before the stage.
    ClearedBefore(usize),
    /// Player `n`'s total.
    ClearedTotal(usize),
}

impl PlainField {
    fn get(self, menus: &Menus, data: &crate::game_data::owner::GameData) -> u32 {
        let flow = menus.screens.flow.read();
        match self {
            PlainField::Cheats => data.cheats.read().cheats,
            PlainField::Answer => u32::from(menus.tables.pages.read().said_yes),
            PlainField::CarListKind => u32::from(flow.first_car_list),
            PlainField::StartSection => flow.start_section,
            PlainField::StartSectionA8 => flow.start_section_a8,
            PlainField::Event(word) => word.get(&menus.screens.event),
            PlainField::ClassMode => menus.screens.state.read().menus.class_mode.word(),
            PlainField::ReviewKind => menus.screens.state.read().menus.review_kind,
            PlainField::ChampMode => menus.play.champ_view.read().event_mode.word(),
            PlainField::ChampResetTimes => u32::from(menus.play.champ_view.read().reset_times),
            PlainField::ChampServices => menus.play.champ_view.read().services,
            PlainField::SpeechChannel => menus.options.read().menu_voices_volume,
            PlainField::Round => menus.play.results.read().round,
            PlainField::ClearedBefore(k) => menus.play.results.read().players[k].before,
            PlainField::ClearedTotal(k) => menus.play.results.read().players[k].total,
        }
    }

    fn set(
        self,
        menus: &Menus,
        value: u32,
        data: &crate::game_data::owner::GameData,
    ) -> Result<(), BadInput> {
        match self {
            PlainField::Cheats => data.cheats.write().cheats = value,
            PlainField::Answer => {
                menus.tables.pages.write().said_yes = rc2k_core::menu::flow::flag_of(value);
            }
            PlainField::CarListKind => {
                menus.screens.flow.write().first_car_list = rc2k_core::menu::flow::flag_of(value);
            }
            PlainField::StartSection => menus.screens.flow.write().start_section = value,
            PlainField::StartSectionA8 => menus.screens.flow.write().start_section_a8 = value,
            PlainField::Event(word) => word.set(&menus.screens.event, value),
            PlainField::ClassMode => {
                menus.screens.state.write().menus.class_mode = ClassMode::from_word(value)?;
            }
            PlainField::ReviewKind => menus.screens.state.write().menus.review_kind = value,
            PlainField::ChampMode => {
                menus.play.champ_view.write().event_mode = EventMode::from_word(value)?;
            }
            PlainField::ChampResetTimes => {
                menus.play.champ_view.write().reset_times = rc2k_core::menu::flow::flag_of(value);
            }
            PlainField::ChampServices => menus.play.champ_view.write().services = value,
            PlainField::SpeechChannel => menus.options.write().menu_voices_volume = value,
            PlainField::Round => menus.play.results.write().round = value,
            PlainField::ClearedBefore(k) => menus.play.results.write().players[k].before = value,
            PlainField::ClearedTotal(k) => menus.play.results.write().players[k].total = value,
        }
        Ok(())
    }
}

/// Where a variable is.
enum Place {
    /// A field of a store of plain values.
    Plain(PlainField),
    /// Player n's field.
    Player(u32, PlayerField),
    /// The found record's field.
    Record(u32),
    /// A variable that names nothing.
    Refused(&'static str),
}

fn place(v: Var) -> Place {
    match v {
        Var::Answer => Place::Plain(PlainField::Answer),
        Var::PlayerCount => Place::Plain(PlainField::Event(EventWord::PlayerCount)),
        Var::Mode => Place::Plain(PlainField::ChampMode),
        Var::Current => Place::Plain(PlainField::Event(EventWord::CurrentPlayer)),
        Var::Round => Place::Plain(PlainField::Round),
        Var::Qualifies => Place::Plain(PlainField::Event(EventWord::TrialQualifies)),
        Var::ServiceDue => Place::Plain(PlainField::Event(EventWord::ServiceDue)),
        Var::CarListKind => Place::Plain(PlainField::CarListKind),
        Var::Cheats => Place::Plain(PlainField::Cheats),
        // The eight cleared figures are the four totals before the stage, then the four totals.
        Var::Cleared(k @ 0..4) => Place::Plain(PlainField::ClearedBefore(k as usize)),
        Var::Cleared(k @ 4..8) => Place::Plain(PlainField::ClearedTotal(k as usize - 4)),
        Var::Cleared(_) => Place::Refused("a cleared figure past the eight"),
        Var::PlayerTime(n) => Place::Player(n, PlayerField::Time),
        Var::Continuing => Place::Plain(PlainField::Event(EventWord::ContinuingSave)),
        Var::StagesDone => Place::Plain(PlainField::Event(EventWord::StagesDone)),
        Var::ResetTimes => Place::Plain(PlainField::ChampResetTimes),
        Var::Services => Place::Plain(PlainField::ChampServices),
        Var::ModeAB40 => Place::Plain(PlainField::ClassMode),
        Var::StartSection { a8: false } => Place::Plain(PlainField::StartSection),
        Var::StartSection { a8: true } => Place::Plain(PlainField::StartSectionA8),
        Var::ServiceTime => Place::Plain(PlainField::Event(EventWord::ServiceMinutes)),
        Var::CpuSpreadFirst => Place::Plain(PlainField::Event(EventWord::SpreadFirst)),
        Var::ServiceNext => Place::Plain(PlainField::Event(EventWord::ServiceNext)),
        Var::TheEnd => Place::Plain(PlainField::Event(EventWord::ChampionshipEnd)),
        Var::GoesOn => Place::Plain(PlainField::Event(EventWord::EventGoesOn)),
        Var::Section => Place::Plain(PlainField::Event(EventWord::Section)),
        Var::Index => Place::Plain(PlainField::Event(EventWord::StageInSection)),
        Var::ReviewKind => Place::Plain(PlainField::ReviewKind),
        Var::Record(offset) => Place::Record(offset),
        Var::SpeechChannel => Place::Plain(PlainField::SpeechChannel),
    }
}

impl Game<'_> {
    /// A screen, entered with the car list handed (the only value a screen reads from its
    /// caller).
    fn screen(&self, screen: ScreenId) -> Result<(), Refused> {
        run_screen(screen, &Entry::with_cars(self.owners, self.cars))?;
        Ok(())
    }
}

/// A key's code, none for 0 (`input::take_key`'s and `system::wait_or_key`'s).
fn key(code: u8) -> Option<u8> {
    (code != 0).then_some(code)
}

impl Game<'_> {
    /// Whether the rally being run is a program's and not a mod's own: its times are for nobody's
    /// records in the game. A mod's rally enters its times in the mod's own table, whatever
    /// field and cars the program gave it; a rally made of the program's list of stages is no
    /// mod's, and has no table that is kept.
    fn times_stay_with_the_program(&self) -> bool {
        use crate::programs::race_setup as setup;
        setup::rally_section().is_some()
            && (setup::rally_of_mod().is_none() || setup::rally_is_made())
    }
}

impl flow::Game for Game<'_> {
    type Error = Refused;

    fn get(&mut self, v: Var) -> u32 {
        match place(v) {
            Place::Plain(field) => field.get(self.menus, self.owners.data),
            Place::Player(n, field) => {
                *field.of(&mut crate::menu::standings::player(&self.owners.data.slots, n).get())
            }
            Place::Refused(why) => {
                self.fault.ok::<()>(Err(BadInput(why)));
                0
            }
            Place::Record(offset) => self.fault.ok(self
                .record
                .ok_or(BadInput("a record field read before a record was found"))
                .and_then(|r| r.word_at(&self.owners.system.records().stage_tables(), offset))),
        }
    }

    fn set(&mut self, v: Var, value: u32) {
        match place(v) {
            Place::Plain(field) => {
                self.fault
                    .ok(field.set(self.menus, value, self.owners.data));
            }
            Place::Player(n, field) => crate::menu::standings::player(&self.owners.data.slots, n)
                .update(|q| *field.of(q) = value),
            Place::Refused(why) => {
                self.fault.ok::<()>(Err(BadInput(why)));
            }
            // The flows only read the record.
            Place::Record(_) => {
                self.fault
                    .ok::<()>(Err(BadInput("a write to a stage record")));
            }
        }
    }

    fn set_event_type(&mut self, kind: EventType) {
        self.menus.screens.event.write().event_type = kind;
    }

    fn set_event_kind(&mut self, kind: EventKind) {
        self.menus.screens.event.write().event_kind = kind;
    }

    fn set_participation(&mut self, player: u32, to: Participation) {
        crate::menu::standings::player(&self.owners.data.slots, player)
            .update(|q| q.set_participation(to));
    }

    fn flag(&mut self, s: Switch) -> bool {
        switch_is_set(self.owners.menus, self.owners.system, s)
    }

    fn set_flag(&mut self, s: Switch, on: bool) {
        set_switch(self.owners.menus, self.owners.system, s, on);
    }

    fn run(&mut self, c: flow::Call) -> Result<(), Refused> {
        self.fault.check()?;
        let menus = self.menus;
        let entry = &Entry::new(self.owners);
        let tables = &self.owners.saves.best_tables;
        use crate::menu as m;
        use flow::Call as C;
        match c {
            C::BeginEvent => {
                m::begin_event::begin_event(self.owners.data, &menus.play, &menus.screens)?;
                // The cars are set up: a program's rally gives its own set-up values now.
                crate::programs::race_setup::event_begun(&self.owners.data.slots);
            }
            C::ShuffleDrivers => {
                m::shuffle_drivers::shuffle_drivers(
                    &self.owners.race.shared.random,
                    self.owners.data,
                )?;
            }
            C::ClearResultSlots => m::clear_result_slots::clear_result_slots(self.owners.data)?,
            C::ResetDrivers => m::reset_drivers::reset_drivers(self.owners.data)?,
            C::ResetDriverCondition => {
                m::reset_driver_condition::reset_driver_condition(self.owners.data)?;
            }
            C::BorrowDrivers => m::categories::borrow(menus, self.owners.data)?,
            C::InstallField => crate::programs::rally::install(self.owners)?,
            C::RallyOver => {
                if crate::programs::series::runs() {
                    crate::programs::series::over(self.owners);
                } else {
                    crate::programs::rally::over(self.owners);
                }
            }
            C::SeriesSection => crate::programs::series::section(self.owners)?,
            C::SeriesRallyOver => crate::programs::series::rally_over(self.owners),
            C::SeriesBestScores => crate::programs::series_scores::enter_end(entry)?,
            C::SeriesOverallScores => crate::programs::series_scores::overall_end(entry)?,
            C::ClearHudBits => m::clear_hud_bits::clear_hud_bits(self.owners.data)?,
            C::TakePlayer1Units => {
                m::take_player1_units::take_player1_units(self.owners.strings, self.owners.data)?;
            }
            C::HideAllInGameOptions => {
                m::hide_all_in_game_options::hide_all_in_game_options(menus)?;
            }
            C::ClearEventState => m::clear_event_state::clear_event_state(menus)?,
            C::ReadyPlayers => m::ready_players::ready_players(menus, self.owners.data)?,
            C::ResetSingleEvent => {
                m::reset_single_event::reset_single_event(
                    self.owners.data,
                    &menus.play,
                    &menus.screens,
                )?;
            }
            // A series without a welcome picture has no welcome.
            C::ChampionshipWelcome if crate::programs::series::has_welcome() == Some(false) => {
                menus.tables.pages.write().said_yes = false;
            }
            C::ChampionshipWelcome => m::championship_welcome::championship_welcome(self.owners)?,
            C::A8Welcome => m::a8_welcome::a8_welcome(self.owners)?,
            C::FindRecord { section, index } => {
                use crate::records::find_record::{find_record_in, has_section};
                let stages = &self.owners.system.records().stage_tables();
                let table = stages.championship();
                // A section past the table's end is refused.
                if !has_section(stages, table, section, 600)? {
                    return Err(BadInput("a record section past the table").into());
                }
                self.record = Some(find_record_in(stages, table, index as i32, section)?);
            }
            C::WelcomeLoop => {
                let section = menus.screens.event.read().section;
                if let Some(has) = crate::programs::series::rally_has_picture(section) {
                    // A rally of a series has its welcome when the series gives it a picture.
                    if has {
                        self.screen(ScreenId::Welcome)?;
                    } else {
                        menus.tables.pages.write().said_yes = false;
                    }
                } else if crate::programs::race_setup::rally_of_mod().is_some() {
                    // A mod's rally has no welcome picture, as the Single rally page shows none
                    // for it: the rally goes straight on.
                    menus.tables.pages.write().said_yes = false;
                } else {
                    self.screen(ScreenId::Welcome)?;
                }
            }
            C::RallyStagesLoop => self.screen(ScreenId::RallyStages)?,
            C::NextStageLoop => self.screen(ScreenId::NextStage)?,
            C::ServicePass => m::service_pass::service_pass(menus, entry)?,
            C::StandingsBFromAll => m::standings_b_from_all::standings_b_from_all(
                entry.owners.string_owners(),
                menus,
                tables,
                self.owners.data,
            )?,
            C::SortBByFigure => {
                m::sort_standings_b_by_figure::sort_standings_b_by_figure(
                    menus,
                    tables,
                    self.owners.data,
                )?;
            }
            C::AwardStagePoints => {
                m::award_stage_points::award_stage_points(menus, tables, self.owners.data)?;
            }
            C::SortBByPoints => {
                m::sort_standings_b_by_points::sort_standings_b_by_points(
                    menus,
                    tables,
                    self.owners.data,
                )?;
            }
            C::ClassChampionshipPass => {
                m::class_championship_pass::class_championship_pass(menus, entry, tables)?;
            }
            C::AwardOverallPoints => {
                m::award_overall_points::award_overall_points(menus, tables, self.owners.data)?;
            }
            C::ClearStandingsB => m::standings_steps::clear_standings(Which::B, tables)?,
            C::SortBByScore => {
                m::sort_standings_b_by_score::sort_standings_b_by_score(
                    menus,
                    tables,
                    self.owners.data,
                )?;
            }
            C::NumberAllB => {
                m::standings_steps::number_all(
                    &menus.screens,
                    &self.owners.data.slots,
                    Which::B,
                    tables,
                )?;
            }
            C::ShowChampionshipStandings => {
                m::show_championship_standings::show_championship_standings(
                    &menus.play.champ_view,
                    entry,
                    tables,
                )?;
            }
            C::SectionFinish => m::section_finish::section_finish(self.owners)?,
            C::ChampionshipStandingsReview => {
                self.screen(ScreenId::ChampionshipStandingsReview)?;
            }
            C::WalkSectionRecords => m::walk_section_records::walk_section_records(
                menus,
                self.owners.system,
                self.owners.race,
                tables,
                self.owners.data,
            )?,
            C::StandingsAFromAll => m::standings_a_from_all::standings_a_from_all(
                entry.owners.string_owners(),
                &self.owners.data.cars,
                &menus.screens,
                &self.owners.data.slots,
                tables,
            )?,
            C::ClassRallyResultsPass => {
                m::class_rally_results_pass::class_rally_results_pass(
                    &menus.screens,
                    &self.owners.data.slots,
                    &menus.play,
                    &menus.tables.pages,
                    entry,
                    tables,
                )?;
            }
            C::ClearStandingsA => m::standings_steps::clear_standings(Which::A, tables)?,
            C::NumberAllA => {
                m::standings_steps::number_all(
                    &menus.screens,
                    &self.owners.data.slots,
                    Which::A,
                    tables,
                )?;
            }
            C::ShowOverallRallyResults => {
                m::show_overall_rally_results::show_overall_rally_results(
                    &menus.play.champ_view,
                    entry,
                    tables,
                )?;
            }
            C::RunEventRaces => m::run_event_races::run_event_races(self.owners)?,
            C::AddPlayerTimes => m::add_player_times::add_player_times(menus, self.owners.data)?,
            C::ClassStageResultsPass => {
                m::class_stage_results_pass::class_stage_results_pass(
                    &menus.screens,
                    &self.owners.data.slots,
                    &menus.play,
                    &menus.tables.pages,
                    entry,
                    tables,
                )?;
            }
            C::ShowOverallStageResults => {
                m::show_overall_stage_results::show_overall_stage_results(
                    &menus.play.champ_view,
                    entry,
                    tables,
                )?;
            }
            // A program's rally keeps its times out of the game's records: only a mod's own
            // rally enters them, in the mod's own table.
            C::KeepRecordBest | C::RecordEntriesPass if self.times_stay_with_the_program() => {
                crate::program_log::log(
                    "menu: a program's rally time is not entered in the game's records",
                );
            }
            C::KeepRecordBest => {
                m::keep_record_best::keep_record_best(menus, self.owners.system, self.owners.data)?;
            }
            C::RecordEntriesPass => m::record_entries_pass::record_entries_pass(
                menus,
                self.owners.system,
                self.owners.race,
                tables,
                self.owners.data,
            )?,
            C::BestTimesLoop => {
                self.screen(ScreenId::BestTimes)?;
                crate::saves::save_game_data::save_records_now(self.owners)?;
            }
            C::InspectionPass => m::inspection_pass::inspection_pass(menus, entry)?,
            C::AutoSaveProgress => crate::saves::auto_save::save_progress(self.owners)?,
            C::ChampionshipServiceReview => {
                self.screen(ScreenId::ChampionshipServiceReview)?;
            }
            C::ChampionshipRacesReview => {
                self.screen(ScreenId::ChampionshipRacesReview)?;
            }
            C::ChampionshipFinish => m::championship_finish::championship_finish(self.owners)?,
            C::ClearScoreMarks => m::clear_score_marks::clear_score_marks(tables)?,
            C::BestClassScores => m::best_class_scores::best_class_scores(
                menus,
                &self.owners.saves.best_tables,
                entry,
            )?,
            C::BestOverallScores => {
                m::best_overall_scores::best_overall_scores(menus, entry, tables)?;
            }
            C::ChampionshipEndReview => self.screen(ScreenId::ChampionshipEndReview)?,
            C::ShowInGameOptions => m::in_game_options_items::show_in_game_options(menus)?,
            C::HideInGameOptions { players } => {
                m::in_game_options_items::hide_in_game_options(menus, players)?;
            }
            C::ResetPlayerTimes => {
                m::reset_player_times::reset_player_times(&menus.screens, &self.owners.data.slots)?;
            }
            C::ReloadFrontEnd => m::reload_front_end::reload_front_end(self.owners)?,
            C::RepairCar => crate::service::repair_parts::repair_car_in(menus, self.owners.data)?,
            C::CheatCarList => {
                let own = self
                    .cars
                    .ok_or(BadInput("no list of cars for the cheat to stand in for"))?;
                if let Some(list) = m::cheat_car_list::cheat_car_list(self.owners.data, own) {
                    self.cars = Some(list);
                }
            }
            C::SelectCarLoop => self.screen(ScreenId::SelectCar)?,
            C::TakeShownCar => {
                m::take_shown_car::take_shown_car(menus, self.cars, self.owners.data)?;
            }
            C::SelectStageLoop => self.screen(ScreenId::SelectStage)?,
            C::TimeTrialSelectStage => self.screen(ScreenId::TimeTrialSelectStage)?,
            C::TimeTrialService => m::time_trial_service::time_trial_service(menus, entry)?,
            C::Race { next, kind } => {
                // The stage choice's course is chosen as the race starts, as an arcade level's is.
                if matches!(
                    kind,
                    rc2k_core::menu::flow::RaceKind::SingleRally
                        | rc2k_core::menu::flow::RaceKind::TimeTrial
                ) {
                    crate::menu::stage_choice::choose_course(self.owners)?;
                }
                crate::race::single_rally_race::single_rally_race(
                    self.owners,
                    u32::from(next),
                    kind.word(),
                )?;
            }
            C::StageResultLoop => self.screen(ScreenId::StageResult)?,
            C::TimeTrialResultsLoop => self.screen(ScreenId::TimeTrialResults)?,
            C::SingleRallyTwoResults => self.screen(ScreenId::SingleRallyTwoResults)?,
            C::SingleRallyThreeFourResults => {
                self.screen(ScreenId::SingleRallyThreeFourResults)?;
            }
            C::SingleRallyOverallResults => {
                self.screen(ScreenId::SingleRallyOverallResults)?;
            }
            // A race a program changed the cars or the field of is not a time for the game's
            // best times (the program has it in the race's results).
            C::KeepStageBest if crate::programs::race_setup::records_apart() => {
                crate::program_log::log("menu: a changed race's time is not kept as a stage best");
            }
            C::KeepStageBest => {
                m::keep_stage_best::keep_stage_best(menus, self.owners.system, self.owners.data)?;
            }
            // Its time enters no list, so nothing qualifies and the best-times page is not shown.
            C::TimeTrialQualifies if crate::programs::race_setup::records_apart() => {
                menus.screens.event.write().trial.qualifies = false;
                crate::program_log::log(
                    "menu: a changed race's time does not qualify for the best times",
                );
            }
            C::TimeTrialQualifies => {
                m::time_trial_qualifies::time_trial_qualifies(
                    menus,
                    self.owners.system,
                    tables,
                    self.owners.data,
                )?;
            }
            C::ClearTimeTrialMarks => {
                m::clear_time_trial_marks::clear_time_trial_marks(
                    menus,
                    self.owners.system,
                    tables,
                )?;
            }
            C::EnterTimeTrialBest if crate::programs::race_setup::records_apart() => {
                crate::program_log::log(
                    "menu: a changed race's time is not entered in the best times",
                );
            }
            C::EnterTimeTrialBest => {
                m::enter_time_trial_best::enter_time_trial_best(
                    self.owners.race,
                    menus,
                    self.owners.system,
                    tables,
                    self.owners.data,
                )?;
            }
            C::TimeTrialBestTimesLoop => {
                self.screen(ScreenId::TimeTrialBestTimes)?;
                crate::saves::save_game_data::save_records_now(self.owners)?;
            }
            C::SingleRallyReview => self.screen(ScreenId::SingleRallyReview)?,
            // A series' welcome plays the program's speech, if any: the game's names its own
            // championship.
            C::StartStream { channel } if crate::programs::series::runs() => {
                if let Some(key) = crate::programs::series::welcome_speech() {
                    crate::programs::speech::play(self.owners, key, channel);
                }
            }
            C::StartStream { channel } => {
                // ";3files\%speech\rally\rally0.wav"
                let name = crate::audio::names_store::NameList::RallySpeech.first_key();
                crate::sound::start_stream::start_stream(self.owners, name, channel);
            }
            C::WaitForCommands => {
                crate::sound::wait_for_commands::wait_for_sound_commands(self.owners);
            }
            C::StopStream => {
                crate::sound::stop_stream::stop_stream(self.owners);
            }
            C::ConvertPicture => {
                // Whether it worked is not looked at.
                crate::gfx::convert_picture::convert_picture_now_in(self.owners.gfx)?;
            }
            C::RunFrame => {
                // `screens::run_frame` with `menu::picture_frame` (whether the frame was
                // made is not looked at).
                if let Some(made) = crate::shell::frame::run_frame_now(self.owners, || {
                    m::picture_frame::picture_frame(self.owners)
                }) {
                    made?;
                }
            }
            C::ConfirmLeaving => {
                // The answer is read through `Var::Answer`.
                crate::menu::screen_loop::confirm_leaving(self.owners)?;
            }
        }
        Ok(())
    }

    fn next_record_kind(&mut self) -> Result<u32, Refused> {
        self.fault.check()?;
        crate::menu::next_record_kind::next_record_kind(self.menus, self.owners.system)
    }

    fn load_picture(&mut self, p: Picture) -> Result<PictureRead, Refused> {
        self.fault.check()?;
        let texts = &self.menus.texts;
        let picture: &dyn crate::memory::session::TextPlace = match p {
            Picture::Championship => &texts.mob_welc_png,
            Picture::A8 => &texts.a8_welc_png,
        };
        let failed = crate::gfx::load_picture_with_overlay::load_picture_under_overlay_in(
            picture,
            &texts.titlebar_png,
            // A series lays its own welcome picture over the game's.
            &crate::programs::series::lay_welcome,
            self.owners.gfx,
            self.owners.system,
            self.owners.strings,
        )?;
        Ok(if failed {
            PictureRead::Unreadable
        } else {
            PictureRead::Loaded
        })
    }

    fn take_key(&mut self) -> Result<Option<u8>, Refused> {
        self.fault.check()?;
        Ok(key(crate::input::take_key::take_key(self.owners.input)))
    }

    fn wait_or_key(&mut self, ms: u32) -> Result<Option<u8>, Refused> {
        self.fault.check()?;
        Ok(key(crate::system::wait_or_key::wait_or_key(
            self.owners,
            ms,
        )))
    }

    fn stream_playing(&mut self) -> Result<bool, Refused> {
        self.fault.check()?;
        // The welcome polls this until a key comes: the window goes on meanwhile.
        crate::clock::sleep::sleep(10);
        crate::shell::frame::pump_messages_now(self.owners);
        let playing = crate::sound::stream_playing::stream_playing(self.owners.audio);
        Ok(playing)
    }

    fn hand_cars(&mut self, list: CarList) {
        self.cars = Some(list);
    }

    fn race_outcome(&mut self, car: u32) -> RaceOutcome {
        self.owners.race.shared.state.data().outcome(car as usize)
    }

    fn fatal(&mut self, code: u32, message: &'static str) -> Refused {
        FatalError { code, message }.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cleared_figures_are_the_totals_before_the_stage_then_the_totals() {
        let data = crate::test_support::own::data();
        let _lock = crate::test_support::test_lock();
        let menus = crate::test_support::own::menus();
        let figures = || -> Vec<(u32, u32)> {
            let results = menus.play.results.read();
            results
                .players
                .iter()
                .map(|p| (p.before, p.total))
                .collect()
        };
        let kept = menus.play.results.read().players;
        for k in 0..8u32 {
            match place(Var::Cleared(k)) {
                Place::Plain(field) => field.set(menus, 0x100 + k, data).unwrap(),
                _ => panic!("cleared figure {k} is not a plain field"),
            }
        }
        let read = figures();
        menus.play.results.write().players = kept;
        assert_eq!(
            read,
            vec![
                (0x100, 0x104),
                (0x101, 0x105),
                (0x102, 0x106),
                (0x103, 0x107)
            ]
        );
        assert!(matches!(place(Var::Cleared(8)), Place::Refused(_)));
    }
}
