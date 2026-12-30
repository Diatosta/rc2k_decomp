use crate::errors::Refused;
use crate::menu::event_flow::{set_switch, switch_is_set};
use crate::menu::event_store::EventWord;
use crate::menu::lists_store::CarList;
use crate::menu::owner::Menus;
use crate::menu::results_store::ResultsData;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};
use crate::race::state_store::{Word, state_word};
use rc2k_core::menu::arcade_event::{self as arcade, Step, Var};
use rc2k_core::menu::event::EventKind;
use rc2k_core::menu::leaving::Switch;
use rc2k_core::menu::player::Participation;
use rc2k_core::race::outcome::RaceOutcome;

/// The game for `rc2k_core::menu::arcade_event`: the variables at their addresses, the
/// steps and the car list the car choice was shown.
struct Game<'a> {
    menus: &'a Menus,
    owners: crate::owners::Owners<'static>,
    cars: Option<CarList>,
    /// The list a launch's answer found its car in, until the car is taken.
    answered_in: Option<CarList>,
    player0: crate::menu::standings::PlayerCell<'a>,
    /// A launch's answer to the car choice, until it has given it.
    answer: Option<crate::menu::launch::CarAnswer<'a>>,
}

/// The variables that are words of the race's state.
fn word(v: Var) -> Option<Word> {
    Some(match v {
        Var::RaceStage => state_word!(results.race_stage),
        Var::RaceLevel => state_word!(results.race_level),
        Var::CheatSwitch => state_word!(settings.direction),
        Var::RaceFigureFFC => state_word!(results.figure_ffc),
        Var::RaceFigure000 => state_word!(results.figure_000),
        _ => return None,
    })
}

/// The first player's figure a variable names, in the results.
fn figure(results: &mut ResultsData, v: Var) -> &mut u32 {
    let player = &mut results.players[0];
    match v {
        Var::TotalA8 => &mut player.before,
        Var::Total798 => &mut player.sum,
        Var::TotalB8 => &mut player.total,
        Var::Figure768 => &mut player.position,
        Var::Figure758 => &mut player.time_bonus,
        Var::PlayerCount
        | Var::Current
        | Var::Qualifies
        | Var::Failed
        | Var::Stage
        | Var::Level
        | Var::Cheats
        | Var::Answer
        | Var::RaceStage
        | Var::RaceLevel
        | Var::CheatSwitch
        | Var::RaceFigureFFC
        | Var::RaceFigure000 => unreachable!("a variable of the physics block, `cell`"),
    }
}

impl arcade::Arcade for Game<'_> {
    type Error = Refused;

    fn get(&mut self, v: Var) -> u32 {
        let menus = self.menus;
        let arcade = menus.play.arcade.read();
        match v {
            Var::Failed => return u32::from(arcade.retry),
            Var::Stage => return arcade.stage,
            Var::Level => return arcade.level,
            Var::Cheats => return self.owners.data.cheats.read().cheats,
            Var::Answer => return u32::from(menus.tables.pages.read().said_yes),
            Var::Qualifies => return EventWord::TrialQualifies.get(&menus.screens.event),
            Var::Current => return EventWord::CurrentPlayer.get(&menus.screens.event),
            Var::PlayerCount => return EventWord::PlayerCount.get(&menus.screens.event),
            _ => {}
        }
        match word(v) {
            Some(word) => self.owners.race.shared.state.word(word),
            None => *figure(&mut menus.play.results.write(), v),
        }
    }

    fn set_event_kind(&mut self, kind: EventKind) {
        self.menus.screens.event.write().event_kind = kind;
    }

    fn set_player0_participation(&mut self, to: Participation) {
        self.player0.update(|p| p.set_participation(to));
    }

    fn set(&mut self, v: Var, value: u32) {
        let menus = self.menus;
        match v {
            Var::Failed => menus.play.arcade.write().retry = rc2k_core::menu::flow::flag_of(value),
            Var::Stage => menus.play.arcade.write().stage = value,
            Var::Level => menus.play.arcade.write().level = value,
            Var::Cheats => self.owners.data.cheats.write().cheats = value,
            Var::Answer => {
                menus.tables.pages.write().said_yes = rc2k_core::menu::flow::flag_of(value);
            }
            Var::Qualifies => EventWord::TrialQualifies.set(&menus.screens.event, value),
            Var::Current => EventWord::CurrentPlayer.set(&menus.screens.event, value),
            Var::PlayerCount => EventWord::PlayerCount.set(&menus.screens.event, value),
            // A mod's level races against the rivals of the game's level of its rally.
            Var::RaceLevel => {
                let level = crate::menu::arcade_levels::race_level(self.owners, value);
                self.owners.race.shared.state.data_mut().results.race_level = level;
            }
            // A level of one drive races as the last stage of its level.
            Var::RaceStage => {
                let stage = crate::menu::arcade_levels::race_stage(self.owners, value);
                self.owners.race.shared.state.data_mut().results.race_stage = stage;
            }
            _ => match word(v) {
                Some(word) => self.owners.race.shared.state.set_word(word, value),
                None => *figure(&mut menus.play.results.write(), v) = value,
            },
        }
    }

    fn flag(&mut self, s: Switch) -> bool {
        switch_is_set(self.owners.menus, self.owners.system, s)
    }

    fn set_flag(&mut self, s: Switch, on: bool) {
        set_switch(self.owners.menus, self.owners.system, s, on);
    }

    fn race_outcome(&mut self) -> RaceOutcome {
        self.owners.race.shared.state.data().outcome(0)
    }

    fn stages(&mut self) -> i32 {
        let level = self.menus.play.arcade.read().level;
        self.owners
            .system
            .records()
            .stage_tables()
            .stages_in_level(level) as i32
    }

    fn step(&mut self, s: Step) -> Result<(), Refused> {
        let sound = self.owners.sound;
        let menus = self.menus;
        let play = &menus.play;
        let tables = &self.owners.saves.best_tables;
        use crate::menu as m;
        use crate::menu::arcade_steps as a;
        match s {
            Step::ClearHudBits => m::clear_hud_bits::clear_hud_bits(self.owners.data)?,
            Step::HideAllInGameOptions => {
                m::hide_all_in_game_options::hide_all_in_game_options(menus)?;
            }
            // The step runs before the car choice and again after it: a car chosen by an answer
            // (a launch's car by its name) is in the list the answer found it in.
            Step::SecretCarList => {
                self.cars = Some(self.answered_in.take().unwrap_or_else(|| {
                    m::cheat_car_list::cheat_car_list(self.owners.data, CarList::Second)
                        .unwrap_or(CarList::Second)
                }));
            }
            Step::SelectCarLoop => {
                let handed = self.cars;
                let answered = match (self.answer.as_mut(), handed) {
                    (Some(answer), Some(list)) => answer(list)?,
                    _ => None,
                };
                match answered {
                    Some(list) => {
                        self.answer = None;
                        self.cars = Some(list);
                        self.answered_in = Some(list);
                        arcade::Arcade::set_flag(self, Switch::LeftByKey, false);
                    }
                    None => self.screen(ScreenId::SelectCar)?,
                }
            }
            Step::TakeShownCar => {
                m::take_shown_car::take_shown_car(menus, self.cars, self.owners.data)?;
            }
            Step::NextStageLoop => self.screen(ScreenId::ArcadeNextStage)?,
            Step::TakeStageBest => {
                a::take_arcade_stage_best(play, self.owners.system, self.owners.race, tables)?;
            }
            Step::RepairCar => {
                crate::service::repair_parts::repair_car_in(menus, self.owners.data)?;
            }
            // The repair's result is not used: the race starts from 0.
            Step::Race => {
                crate::mods::stage_redirect::clear();
                crate::race::program_course::finish();
                crate::menu::arcade_levels::set_mod_direction(self.owners)?;
                crate::menu::arcade_levels::choose_course(self.owners)?;
                crate::race::single_rally_race::single_rally_race(
                    self.owners,
                    0,
                    rc2k_core::menu::flow::RaceKind::Arcade.word(),
                )?;
                // The level's rivals, clock and table shift are for this race only.
                crate::race::arcade_shift::clear();
                crate::race::arcade_level::clear();
            }
            Step::ScoreStage => a::score_arcade_stage(menus, self.owners.data)?,
            Step::ResultsLoop => self.screen(ScreenId::ArcadeResults)?,
            Step::KeepStageBest => {
                // The stage's record in the level's table.
                let record = {
                    let stages = self.owners.system.records().stage_tables();
                    let level = stages.level_table(play.arcade.read().level)?;
                    level.row(&stages, play.arcade.read().stage)?
                };
                a::keep_arcade_stage_best(menus, self.owners.system, record, self.owners.data)?;
            }
            Step::CheckStageTime => {
                a::check_arcade_stage_time(menus, self.owners.system, tables, self.owners.data)?;
            }
            Step::ClearTimeMarks => a::clear_arcade_time_marks(play, self.owners.system, tables)?,
            Step::EnterStageTime => {
                a::enter_arcade_stage_time(
                    menus,
                    self.owners.system,
                    self.owners.race,
                    tables,
                    self.owners.data,
                )?;
            }
            Step::BestTimesLoop => {
                self.screen(ScreenId::ArcadeBestTimes)?;
                crate::saves::save_game_data::save_records_now(self.owners)?;
            }
            Step::CheckLevelScore => a::check_arcade_level_score(menus, tables)?,
            Step::ClearScoreMarks => a::clear_arcade_score_marks(play, tables)?,
            Step::EnterLevelScore => a::enter_arcade_level_score(menus, tables, self.owners.data)?,
            Step::BestScoresLoop => self.screen(ScreenId::ArcadeBestScores)?,
            Step::LevelEnd => {
                m::arcade_level_end::arcade_level_end(menus, sound, &Entry::new(self.owners))?;
            }
            Step::NextLevelReview => self.screen(ScreenId::ArcadeNextLevelReview)?,
            Step::RetryReview => self.screen(ScreenId::ArcadeRetryReview)?,
            Step::StageReview => self.screen(ScreenId::ArcadeReviewOptions)?,
            Step::ShowInGameOptions => m::in_game_options_items::show_in_game_options(menus)?,
        }
        Ok(())
    }
}

impl Game<'_> {
    /// A screen, entered with the car list (the only value a screen reads from its caller).
    fn screen(&self, screen: ScreenId) -> Result<(), Refused> {
        run_screen(screen, &Entry::with_cars(self.owners, self.cars))?;
        Ok(())
    }
}

pub fn arcade_event(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    arcade_event_with(o, None)
}

/// The arcade event with a launch's answer to its first car choice.
pub(super) fn arcade_event_with<'a>(
    o: crate::owners::Owners<'static>,
    answer: Option<crate::menu::launch::CarAnswer<'a>>,
) -> Result<(), Refused> {
    let data = o.data;
    let menus = o.menus;
    let player0 = crate::menu::standings::player(&data.slots, 0);
    let mut game = Game {
        menus,
        owners: o,
        cars: None,
        answered_in: None,
        player0,
        answer,
    };
    arcade::arcade_event(&mut game)
}
