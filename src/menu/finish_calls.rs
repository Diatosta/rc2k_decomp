use crate::errors::Fault;
use crate::errors::{BadInput, Refused};
use crate::menu::owner::Menus;
use crate::owners::Owners;
use crate::race::state_store::{Word, state_word};
use rc2k_core::menu::finish::{self, Racer, Step, Var};
use rc2k_core::menu::modes::EventMode;
use rc2k_core::menu::stage_screens::SimulationSwitch;

/// The game for `rc2k_core::menu::finish`: the variables, the finders and the steps. `racer` is
/// the record the racer fields are read through: a player's.
pub struct Game<'a> {
    menus: &'a Menus,
    owners: Owners<'static>,
    pub racer: RacerAt<'a>,
    /// A refused read or write of the core's variables (checked at each step and at the end).
    fault: Fault,
}

impl<'a> Game<'a> {
    /// Runs a flow on a new game; a refused read or write of its variables ends it.
    pub fn run(
        o: Owners<'static>,
        flow: impl FnOnce(&mut Game<'a>) -> Result<(), Refused>,
    ) -> Result<(), Refused> {
        let mut game = Game {
            menus: o.menus,
            owners: o,
            racer: RacerAt::None,
            fault: Fault::default(),
        };
        let done = flow(&mut game);
        game.fault.check()?;
        done
    }
}

/// The player the racer's fields are read from. The flows read the racer only after choosing a
/// player (`Racer::Leader`) or finding one done (`find_done`): no entry is read as one.
#[derive(Clone, Copy)]
pub enum RacerAt<'a> {
    None,
    Player(crate::menu::standings::PlayerCell<'a>),
}

const NO_RACER: crate::errors::BadInput = BadInput("a racer's field with no player chosen");
const RACER_SET: crate::errors::BadInput = BadInput("a racer's field written");

impl Game<'_> {
    fn racer_get(&self, v: Var) -> u32 {
        let RacerAt::Player(p) = self.racer else {
            self.fault.ok::<u32>(Err(NO_RACER));
            return 0;
        };
        let p = p.get();
        match v {
            Var::RacerNumber => p.race_number,
            _ => crate::race::active_cars::model_of(p.car_number),
        }
    }
}

/// The variables that are words of the race's state.
fn word(v: Var) -> Option<Word> {
    Some(match v {
        Var::On => state_word!(results.finished),
        Var::Kept => state_word!(settings.kept),
        Var::Leader => Word {
            get: |data| data.settings.a8_game.word(),
            set: |data, value| data.settings.a8_game = SimulationSwitch::from_word(value),
        },
        Var::SetUpCar => state_word!(results.finish_player),
        Var::SetUpDriver => state_word!(results.finish_kind),
        Var::SetUpDriver2 => state_word!(settings.car_kind_current),
        Var::SetUpSection => state_word!(results.stage_index),
        _ => return None,
    })
}

impl finish::Finish for Game<'_> {
    type Error = Refused;

    fn get(&mut self, v: Var) -> u32 {
        let menus = self.menus;
        match v {
            Var::RacerNumber | Var::RacerCar => self.racer_get(v),
            // A program's series ends its rallies at the finish scenes it names.
            Var::Section => {
                let section = menus.screens.event.read().section;
                crate::programs::series::finish_scene(section).unwrap_or(section)
            }
            Var::EventMode => menus.play.champ_view.read().event_mode.word(),
            _ => match word(v) {
                Some(word) => self.owners.race.shared.state.word(word),
                None => unreachable!("the racer's fields are not at an address"),
            },
        }
    }

    fn set(&mut self, v: Var, value: u32) {
        let menus = self.menus;
        match v {
            Var::RacerNumber | Var::RacerCar => self.fault.ok(Err(RACER_SET)),
            Var::Section => menus.screens.event.write().section = value,
            Var::EventMode => {
                self.fault.ok(EventMode::from_word(value)
                    .map_err(BadInput::from)
                    .map(|mode| {
                        menus.play.champ_view.write().event_mode = mode;
                    }));
            }
            _ => match word(v) {
                Some(word) => self.owners.race.shared.state.set_word(word, value),
                None => unreachable!("the racer's fields are not at an address"),
            },
        }
    }

    fn find_leader(&mut self, group_b: bool) -> Result<Option<u32>, Refused> {
        let tables = &self.owners.saves.best_tables;
        let found = if group_b {
            crate::menu::first_player_b::first_player_b(0, tables)?
        } else {
            crate::menu::first_player_unplaced::first_player_unplaced(tables)?
        };
        self.racer = RacerAt::None;
        Ok((found.figure == 1).then_some(found.computers))
    }

    fn find_done(&mut self) -> Result<Option<u32>, Refused> {
        let found =
            crate::menu::find_section_player::find_section_player(self.menus, self.owners.data)?;
        self.racer = RacerAt::Player(found.record);
        Ok(found.index)
    }

    fn racer(&mut self, r: Racer) -> Result<(), Refused> {
        use crate::menu::standings::player;
        match r {
            Racer::Leader(n) => {
                if n >= 4 {
                    return Err(BadInput("a leader past the players").into());
                }
                self.racer = RacerAt::Player(player(&self.owners.data.slots, n));
            }
            Racer::Done(n) => self.racer = RacerAt::Player(player(&self.owners.data.slots, n)),
        }
        Ok(())
    }

    /// The value left for the key taken at the end is not read: nothing to keep.
    fn step(&mut self, s: Step) -> Result<(), Refused> {
        let (sound, race) = (self.owners.sound, self.owners.race);
        self.fault.check()?;
        match s {
            Step::RaceSoundObjects => crate::race::sound_tables::set_up_race_sound_objects(
                self.owners,
                &crate::race::sound_tables::ObjectVars::of(sound),
            )?,
            Step::RaceSounds => crate::sound::set_up_race_sounds::set_up_race_sounds(self.owners)?,
            Step::LoadingPicture => {
                crate::menu::show_loading_picture::show_loading_picture_in(self.owners)?;
            }
            Step::Render3dTidy => {
                crate::race::stage_free::render3d_tidy(race, &self.owners.scene.scratch)?;
            }
            Step::ObjectsTidy => {
                crate::race::stage_free::objects_tidy(race, &self.owners.scene.scratch)?;
            }
            Step::Nothing => {}
            Step::ReleaseTextures => {
                crate::race::race_end::release_textures(self.owners.scene, self.owners.gfx);
            }
            Step::FinishRace => {
                crate::drive::finish_race_0::finish_race_0(race, self.owners)?;
            }
            Step::StopMusic => {
                crate::sound::stop_music::stop_music(self.owners);
            }
            Step::MenuScreenMode => {
                crate::shell::screen::set_menu_mode_now(self.owners.gfx, self.owners.system);
            }
            Step::SetUpEngine => {
                crate::scene::set_up_engine::set_up_engine_in(race, self.owners.scene)?;
            }
            Step::FrontEndScene => {
                crate::scene::set_up_front_end_scene::set_up_front_end_scene_in(self.owners)?;
            }
            Step::Tune3 => crate::sound::play_tune_3::play_tune_3(self.owners),
            Step::TakeKey => {
                crate::input::take_key::take_key(self.owners.input);
            }
        }
        Ok(())
    }
}
