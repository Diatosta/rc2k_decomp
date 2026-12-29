//! The registry of what the game holds: its rallies, stages, cars and modes, the game's own and the
//! mods' in one list each, in the order the menus show them.
//!
//! The game's rows come from its own tables (`GameContent`, filled by the program, which reads the
//! texts); the mods' rows are the TOML rows the mods hold (`ModRows`). With no mod the registry is
//! the game's tables and nothing else. The records are the ones a program is answered with
//! (`rc2k_program::query`), so a query is a read of the registry.
//!
//! Ids: the game's content is `game:N` (a rally's, a stage's and a car's place in its table, from
//! 0); a mod's is `modid:name`. A stage's `place` is the game's course number, or, for a mod's
//! stage, `MOD_STAGE_FIRST` plus its place among the mods' stages.

use crate::mods::id::{ContentId, ModId};
use crate::mods::rally::{Direction, Place, Rally, STAGES, track_of_course};
use crate::mods::stage::StageDef;
use crate::race::car_def::{CARS, ModCar};
use rc2k_program::action::{Mode, StageRef};
use rc2k_program::limits::{
    MAX_ID_BYTES, MAX_OPPONENTS, MAX_RECORDS_KEY_BYTES, MODIFIER_MAX, MODIFIER_MIN,
};
use rc2k_program::query::{CarRecord, ModeRecord, RallyRecord, StageRecord};
use std::fmt;

/// The `source` of the game's own rows.
pub const GAME_SOURCE: &str = "game";

/// The version of the game's content as a program is told it at its start: the shape of the
/// registry's ids and rows. It changes only when what the topics answer does.
pub const CONTENT_VERSION: u32 = 1;
/// The place of the first stage of a mod; the game's courses are below it.
pub const MOD_STAGE_FIRST: u32 = rc2k_program::limits::FIRST_MOD_STAGE_PLACE;
/// How many stages the game has, and how many rallies they make.
pub const GAME_STAGES: usize = 36;
pub const GAME_RALLIES: usize = GAME_STAGES / STAGES;

/// A game stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameStage {
    pub name: String,
    /// The length in hundredths of a mile, as the stage table holds it.
    pub length_hundredth_miles: u32,
}

/// A game car, as its description holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameCar {
    pub name: String,
    /// The description's class (0 to 3).
    pub class: u32,
    /// The spec's drive kind.
    pub drive_kind: u32,
    /// Tenths of a bhp.
    pub power_tenths_bhp: u32,
    /// Tenths of a pound.
    pub weight_tenths_lb: u32,
}

/// What the game's own tables hold: the 36 stages in the order of the stage table (a rally is six
/// of them, from `6 k`), the six rallies' names and the 34 cars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameContent {
    pub rally_names: Vec<String>,
    pub stages: Vec<GameStage>,
    pub cars: Vec<GameCar>,
}

/// What the mods in force add, in their order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModRows {
    pub stages: Vec<(ModId, StageDef)>,
    pub rallies: Vec<(ModId, Rally)>,
    pub cars: Vec<ModCar>,
}

/// Why a registry is not made: the tables or the rows are not what the game holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryError(pub String);

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn refuse<T>(why: impl Into<String>) -> Result<T, RegistryError> {
    Err(RegistryError(why.into()))
}

/// A stage with its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageRow {
    pub id: String,
    pub record: StageRecord,
}

/// A car with its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarRow {
    pub id: String,
    /// The name a race finds the car by: a game's car's as the menus show it, a mod's as its file
    /// gives it (the record's has the class's mark after it).
    pub name: String,
    pub record: CarRecord,
}

/// A rally with its id (the record holds it too).
pub type RallyRow = RallyRecord;

/// What the stage choice shows of a rally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// The stages the rally lists, each a race of its own.
    Stages,
    /// One drive: the course a program builds from the stages the rally lists.
    Course,
    /// A drive for each stage listed, each a course a program builds.
    Drives,
}

/// Where the stage choice has a stage driven one way: what a race of that stage alone is
/// started from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StagePlace {
    /// The rally's place among `Registry::rallies`, from 0.
    pub rally: usize,
    /// The stage's number in the rally, from 1.
    pub stage: u32,
    /// The stage choice's set the stage is driven that way in: 0 the first (each stage the way
    /// its rally lists it), 1 the second (each the other way).
    pub set: u32,
}

/// The game's rallies, stages, cars and modes, and the mods'.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registry {
    rallies: Vec<RallyRow>,
    /// What the stage choice shows of each rally, in the rallies' order.
    shown: Vec<Shown>,
    stages: Vec<StageRow>,
    cars: Vec<CarRow>,
    modes: Vec<ModeRecord>,
}

/// A length of hundredths of a mile in whole metres.
pub fn metres_of(hundredth_miles: u32) -> u32 {
    ((u64::from(hundredth_miles) * 1_609_344 + 50_000) / 100_000) as u32
}

/// Tenths of a bhp in whole bhp.
pub fn bhp_of(tenths: u32) -> u32 {
    (tenths + 5) / 10
}

/// Tenths of a pound in whole kilograms.
pub fn kilograms_of(tenths_lb: u32) -> u32 {
    ((u64::from(tenths_lb) * 4536 + 50_000) / 100_000) as u32
}

/// The drive of a spec's drive kind, in a `CarRecord`: 0 two wheels (every two-wheel drive car of
/// the game drives the front), 2 all four wheels, 1 any other kind a mod may give a car.
pub fn drive_of(kind: u32) -> u8 {
    match kind {
        0 => 0,
        1 => 2,
        _ => 1,
    }
}

/// The class's name in a `CarRecord`.
pub fn class_name(class: u32) -> String {
    format!("class{class}")
}

fn checked_id(id: String) -> Result<String, RegistryError> {
    if id.len() > MAX_ID_BYTES {
        return refuse(format!(
            "the id {id} is {} bytes, more than the {MAX_ID_BYTES} the interface allows",
            id.len()
        ));
    }
    Ok(id)
}

fn game_id(n: usize) -> String {
    format!("{GAME_SOURCE}:{n}")
}

/// The most players a race of `mode` has when a program starts it: the single rally's split
/// screen, the time trial's two, the arcade's one.
pub fn most_players(mode: Mode) -> u32 {
    match mode {
        Mode::SingleRally => crate::menu::launch::MOST_PLAYERS,
        Mode::TimeTrial => 2,
        Mode::Arcade => 1,
    }
}

/// The modes, with what a start may set in each: the modifiers' bounds are the interface's
/// (`rc2k_program::limits`), the players and the opponents the mode's own (the arcade has its
/// own field), and no mode starts a list of stages yet.
fn modes() -> Vec<ModeRecord> {
    Mode::ALL
        .into_iter()
        .map(|mode| {
            let (name, opponents) = match mode {
                Mode::SingleRally => ("Single rally", MAX_OPPONENTS),
                Mode::TimeTrial => ("Time trial", MAX_OPPONENTS),
                Mode::Arcade => ("Arcade", 0),
            };
            ModeRecord {
                mode,
                name: name.to_owned(),
                modifier_min: MODIFIER_MIN,
                modifier_max: MODIFIER_MAX,
                max_players: most_players(mode) as u8,
                max_opponents: opponents as u8,
                allows_stage_lists: mode == Mode::SingleRally,
            }
        })
        .collect()
}

impl Registry {
    /// The registry of the game's tables with the mods' rows after them.
    pub fn build(game: &GameContent, mods: &ModRows) -> Result<Registry, RegistryError> {
        if game.stages.len() != GAME_STAGES {
            return refuse(format!(
                "the game has {GAME_STAGES} stages; its tables give {}",
                game.stages.len()
            ));
        }
        if game.rally_names.len() != GAME_RALLIES {
            return refuse(format!(
                "the game has {GAME_RALLIES} rallies; its tables give {}",
                game.rally_names.len()
            ));
        }
        if game.cars.len() != CARS {
            return refuse(format!(
                "the game has {CARS} cars; its tables give {}",
                game.cars.len()
            ));
        }
        let mut registry = Registry {
            rallies: Vec::new(),
            shown: Vec::new(),
            stages: Vec::new(),
            cars: Vec::new(),
            modes: modes(),
        };
        registry.add_game(game);
        registry.add_mod_stages(game, mods)?;
        registry.add_mod_rallies(mods)?;
        registry.add_mod_cars(game, mods)?;
        registry.check_unique()?;
        Ok(registry)
    }

    fn add_game(&mut self, game: &GameContent) {
        for (track, stage) in game.stages.iter().enumerate() {
            let course = crate::mods::rally::COURSES[track];
            self.stages.push(StageRow {
                id: game_id(track),
                record: StageRecord {
                    id: game_id(track),
                    place: course,
                    name: stage.name.clone(),
                    length_m: metres_of(stage.length_hundredth_miles),
                    country: game.rally_names[track / STAGES].clone(),
                    map_picture: format!("files/maps/map{course}.sq"),
                    forwards: true,
                    backwards: true,
                },
            });
        }
        for (n, name) in game.rally_names.iter().enumerate() {
            self.rallies.push(RallyRecord {
                id: game_id(n),
                name: name.clone(),
                stages: (0..STAGES)
                    .map(|k| StageRef {
                        place: crate::mods::rally::COURSES[n * STAGES + k],
                        backwards: false,
                    })
                    .collect(),
                tags: Vec::new(),
                records_key: game_id(n),
                source: GAME_SOURCE.to_owned(),
                playable_in: Mode::ALL.iter().fold(0, |mask, m| mask | m.bit()),
            });
            self.shown.push(Shown::Stages);
        }
        for (n, car) in game.cars.iter().enumerate() {
            self.cars.push(CarRow {
                id: game_id(n),
                name: car.name.clone(),
                record: car_record(game_id(n), car.name.clone(), car, is_secret_car(n)),
            });
        }
    }

    fn add_mod_stages(&mut self, game: &GameContent, mods: &ModRows) -> Result<(), RegistryError> {
        for (n, (mod_id, def)) in mods.stages.iter().enumerate() {
            let id = checked_id(def.content_id(mod_id).to_string())?;
            let base = game.stages.get(def.base_track as usize).ok_or_else(|| {
                RegistryError(format!(
                    "the stage {id} is made from track {}, which the game does not have",
                    def.base_track
                ))
            })?;
            let course = crate::mods::rally::COURSES[def.base_track as usize];
            self.stages.push(StageRow {
                id: id.clone(),
                record: StageRecord {
                    id,
                    place: MOD_STAGE_FIRST + n as u32,
                    name: def.name.clone(),
                    length_m: metres_of(base.length_hundredth_miles),
                    country: game.rally_names[def.base_track as usize / STAGES].clone(),
                    map_picture: format!("files/maps/map{course}.sq"),
                    forwards: true,
                    backwards: true,
                },
            });
        }
        Ok(())
    }

    fn add_mod_rallies(&mut self, mods: &ModRows) -> Result<(), RegistryError> {
        for (mod_id, rally) in &mods.rallies {
            let content = ContentId::new(mod_id.clone(), &rally.id)
                .map_err(|e| RegistryError(format!("the rally {}: {e}", rally.id)))?;
            let id = checked_id(content.to_string())?;
            let mut stages = Vec::with_capacity(STAGES);
            for stage in &rally.stages {
                let place = match &stage.place {
                    Place::Game { course, .. } => {
                        if track_of_course(*course).is_none() {
                            return refuse(format!(
                                "the rally {id} has course {course}, which is not a stage of the game"
                            ));
                        }
                        *course
                    }
                    Place::Mod(named) => {
                        let found = mods
                            .stages
                            .iter()
                            .position(|(m, def)| def.content_id(m) == *named)
                            .ok_or_else(|| {
                                RegistryError(format!(
                                    "the rally {id} has the stage {named}, which no mod in force adds"
                                ))
                            })?;
                        MOD_STAGE_FIRST + found as u32
                    }
                };
                stages.push(StageRef {
                    place,
                    backwards: stage.direction == Direction::Reverse,
                });
            }
            if id.len() > MAX_RECORDS_KEY_BYTES {
                return refuse(format!(
                    "the rally {id}'s records key is {} bytes, more than the {MAX_RECORDS_KEY_BYTES} the interface allows",
                    id.len()
                ));
            }
            self.rallies.push(RallyRecord {
                records_key: id.clone(),
                id,
                name: rally.name.clone(),
                stages,
                tags: Vec::new(),
                source: mod_id.to_string(),
                playable_in: Mode::ALL.iter().fold(0, |mask, m| mask | m.bit()),
            });
            self.shown.push(if rally.follows_set() {
                Shown::Drives
            } else if rally.course.is_some() {
                Shown::Course
            } else {
                Shown::Stages
            });
        }
        Ok(())
    }

    fn add_mod_cars(&mut self, game: &GameContent, mods: &ModRows) -> Result<(), RegistryError> {
        for added in &mods.cars {
            let id = checked_id(added.id.to_string())?;
            let base = game.cars.get(added.car.model).ok_or_else(|| {
                RegistryError(format!(
                    "the car {id} is made from car {}, which the game does not have",
                    added.car.model
                ))
            })?;
            self.cars.push(CarRow {
                name: added.car.name.clone(),
                record: car_record(
                    id.clone(),
                    added.car.group(base.class).mark(&added.car.name),
                    &GameCar {
                        class: added.car.class(base.class),
                        ..base.clone()
                    },
                    false,
                ),
                id,
            });
        }
        Ok(())
    }

    fn check_unique(&self) -> Result<(), RegistryError> {
        fn twice<'a>(ids: impl Iterator<Item = &'a str>) -> Option<&'a str> {
            let mut seen = std::collections::HashSet::new();
            ids.into_iter().find(|id| !seen.insert(*id))
        }
        if let Some(id) = twice(self.rallies.iter().map(|r| r.id.as_str())) {
            return refuse(format!("two rallies have the id {id}"));
        }
        if let Some(id) = twice(self.stages.iter().map(|s| s.id.as_str())) {
            return refuse(format!("two stages have the id {id}"));
        }
        if let Some(id) = twice(self.cars.iter().map(|c| c.id.as_str())) {
            return refuse(format!("two cars have the id {id}"));
        }
        Ok(())
    }

    pub fn rallies(&self) -> &[RallyRow] {
        &self.rallies
    }

    pub fn stages(&self) -> &[StageRow] {
        &self.stages
    }

    pub fn cars(&self) -> &[CarRow] {
        &self.cars
    }

    pub fn modes(&self) -> &[ModeRecord] {
        &self.modes
    }

    pub fn rally(&self, id: &str) -> Option<&RallyRow> {
        self.rallies.iter().find(|r| r.id == id)
    }

    pub fn stage(&self, id: &str) -> Option<&StageRow> {
        self.stages.iter().find(|s| s.id == id)
    }

    pub fn car(&self, id: &str) -> Option<&CarRow> {
        self.cars.iter().find(|c| c.id == id)
    }

    pub fn mode(&self, mode: Mode) -> Option<&ModeRecord> {
        self.modes.iter().find(|m| m.mode == mode)
    }

    /// How many stages the stage choice shows of the rally at `rally` (its place among
    /// `rallies`): the stages it lists, or the one drive of a rally whose course a program builds
    /// from them. 0 for a place past the rallies.
    pub fn shown_stages(&self, rally: usize) -> usize {
        match (self.shown.get(rally), self.rallies.get(rally)) {
            (Some(Shown::Course), Some(_)) => crate::mods::rally::COURSE_STAGES,
            (Some(_), Some(row)) => row.stages.len(),
            _ => 0,
        }
    }

    /// The rally `id` as a stage choice of `mode` offers it: its place among `rallies` and its
    /// stages as the choice's first set drives them. Refused, in words: a rally that is not
    /// there, one that cannot be raced in `mode`, and one whose stages are not each a race of its
    /// own (a rally of drives, or of a course a program builds).
    pub fn choice_rally(&self, id: &str, mode: Mode) -> Result<(usize, Vec<StageRef>), String> {
        let at = self
            .rallies
            .iter()
            .position(|r| r.id == id)
            .ok_or_else(|| format!("the rally {id:?} is not there"))?;
        let row = &self.rallies[at];
        if row.playable_in & mode.bit() == 0 {
            return Err(format!("the rally {id} cannot be raced in this mode"));
        }
        if self.shown[at] != Shown::Stages {
            return Err(format!(
                "the rally {id} is driven as courses a program builds, not as stages to choose"
            ));
        }
        Ok((at, row.stages.clone()))
    }

    /// Where the stage choice has `stage` driven the way it names: in the first rally that
    /// lists the stage, among those that can be raced in `mode`, and in the set that drives it
    /// that way (the first set drives each stage as its rally lists it, the second the other way
    /// round). So a stage of the game is always found in the game's own rally, whatever rallies
    /// the mods add. A rally whose stages are parts of courses a program builds is not looked
    /// in: none of its stages is driven alone. None: no such rally lists the stage.
    pub fn stage_place(&self, stage: StageRef, mode: Mode) -> Option<StagePlace> {
        self.rallies
            .iter()
            .zip(&self.shown)
            .enumerate()
            .filter(|(_, (row, shown))| {
                **shown == Shown::Stages && row.playable_in & mode.bit() != 0
            })
            .find_map(|(rally, (row, _))| {
                let at = row.stages.iter().position(|l| l.place == stage.place)?;
                Some(StagePlace {
                    rally,
                    stage: at as u32 + 1,
                    set: u32::from(row.stages[at].backwards != stage.backwards),
                })
            })
    }
}

/// Whether the game's car `n` is one of its secret cars.
fn is_secret_car(n: usize) -> bool {
    u32::try_from(n).is_ok_and(|n| crate::menu::car_lists::SECRET_CARS.contains(&n))
}

fn car_record(id: String, name: String, figures: &GameCar, secret: bool) -> CarRecord {
    CarRecord {
        id,
        name,
        class: class_name(figures.class),
        drive: drive_of(figures.drive_kind),
        image: String::new(),
        power_hp: bhp_of(figures.power_tenths_bhp),
        mass_kg: kilograms_of(figures.weight_tenths_lb),
        secret,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::rally::COURSES;
    use crate::race::car_def::{CarFile, NewCar};

    /// A mode's record tells what a race of that mode may have, not the widest of all modes.
    #[test]
    fn each_mode_is_told_with_its_own_players_and_opponents() {
        let told: Vec<(Mode, u8, u8, bool)> = modes()
            .iter()
            .map(|m| (m.mode, m.max_players, m.max_opponents, m.allows_stage_lists))
            .collect();
        assert_eq!(
            told,
            [
                (Mode::SingleRally, 4, MAX_OPPONENTS as u8, true),
                (Mode::TimeTrial, 2, MAX_OPPONENTS as u8, false),
                (Mode::Arcade, 1, 0, false),
            ]
        );
    }

    fn game() -> GameContent {
        GameContent {
            rally_names: (0..GAME_RALLIES).map(|n| format!("Rally {n}")).collect(),
            stages: (0..GAME_STAGES)
                .map(|n| GameStage {
                    name: format!("Stage {n}"),
                    length_hundredth_miles: 100 + n as u32,
                })
                .collect(),
            cars: (0..CARS)
                .map(|n| GameCar {
                    name: format!("Car {n}"),
                    class: (n % 4) as u32,
                    drive_kind: (n % 2) as u32,
                    power_tenths_bhp: 2000 + n as u32,
                    weight_tenths_lb: 20_000,
                })
                .collect(),
        }
    }

    fn mod_id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    fn rally_text(first: &str) -> String {
        let mut text = String::from("name = \"Tour\"\n");
        text += &format!("[[stage]]\nstage = \"{first}\"\n");
        for course in &COURSES[1..STAGES] {
            text += &format!("[[stage]]\ncourse = {course}\ndirection = \"reverse\"\n");
        }
        text
    }

    fn stage_def(id: &str, base: u32) -> StageDef {
        StageDef::parse(
            &mod_id("pack"),
            id,
            &StageDef::manifest_text("Flat", COURSES[base as usize]),
        )
        .unwrap()
    }

    #[test]
    fn without_mods_the_registry_is_the_games_tables() {
        let registry = Registry::build(&game(), &ModRows::default()).unwrap();
        assert_eq!(registry.rallies().len(), 6);
        assert_eq!(registry.stages().len(), 36);
        assert_eq!(registry.cars().len(), 34);
        assert_eq!(registry.modes().len(), 3);
        for (n, rally) in registry.rallies().iter().enumerate() {
            assert_eq!(rally.id, format!("game:{n}"));
            assert_eq!(rally.source, "game");
            assert_eq!(rally.stages.len(), 6);
            let courses: Vec<u32> = rally.stages.iter().map(|s| s.place).collect();
            assert_eq!(courses, COURSES[n * 6..n * 6 + 6]);
            assert!(rally.stages.iter().all(|s| !s.backwards));
        }
        for (track, stage) in registry.stages().iter().enumerate() {
            assert_eq!(stage.id, format!("game:{track}"));
            assert_eq!(stage.record.place, COURSES[track]);
            assert_eq!(stage.record.country, format!("Rally {}", track / 6));
        }
        assert_eq!(registry.car("game:3").unwrap().record.name, "Car 3");
        assert_eq!(registry.car("game:3").unwrap().record.class, "class3");
        assert_eq!(registry.car("game:3").unwrap().record.drive, 2);
    }

    #[test]
    fn the_figures_are_in_metric_units() {
        // Two miles are 3219 m, 300 bhp 300, 2200 lb 998 kg.
        assert_eq!(metres_of(200), 3219);
        assert_eq!(bhp_of(3004), 300);
        assert_eq!(kilograms_of(22_000), 998);
        assert_eq!(drive_of(0), 0);
        assert_eq!(drive_of(1), 2);
        assert_eq!(drive_of(3), 1);
    }

    #[test]
    fn a_mods_rows_come_after_the_games() {
        let stage = stage_def("flat", 2);
        let rally = Rally::parse(&mod_id("pack"), "tour", &rally_text("flat")).unwrap();
        let car = ModCar {
            id: ContentId::new(mod_id("pack"), "racer").unwrap(),
            car: match CarFile::parse("racer", "[car]\nname = \"Racer\"\nmodel = 7\n").unwrap() {
                CarFile::New(car) => car,
                CarFile::Patch(_) => unreachable!(),
            },
            own: None,
            icon: None,
        };
        let rows = ModRows {
            stages: vec![(mod_id("pack"), stage)],
            rallies: vec![(mod_id("pack"), rally)],
            cars: vec![car],
        };
        let registry = Registry::build(&game(), &rows).unwrap();
        assert_eq!(registry.rallies().len(), 7);
        let tour = registry.rally("pack:tour").unwrap();
        assert_eq!(tour.source, "pack");
        assert_eq!(tour.records_key, "pack:tour");
        assert_eq!(
            tour.stages[0],
            StageRef {
                place: MOD_STAGE_FIRST,
                backwards: false
            }
        );
        assert_eq!(
            tour.stages[1],
            StageRef {
                place: COURSES[1],
                backwards: true
            }
        );
        let flat = registry.stage("pack:flat").unwrap();
        assert_eq!(flat.record.place, MOD_STAGE_FIRST);
        assert_eq!(
            flat.record.length_m,
            registry.stage("game:2").unwrap().record.length_m
        );
        assert_eq!(flat.record.country, "Rally 0");
        // Each stage's record holds the id it is asked by.
        assert_eq!(flat.record.id, "pack:flat");
        assert_eq!(registry.stage("game:2").unwrap().record.id, "game:2");
        let racer = registry.car("pack:racer").unwrap();
        assert_eq!(racer.name, "Racer");
        assert_eq!(
            racer.record.name,
            crate::race::car_class::with_mark("Racer", game().cars[7].class)
        );
        assert_eq!(
            racer.record.power_hp,
            registry.car("game:7").unwrap().record.power_hp
        );
        assert_eq!(registry.cars().len(), 35);
        // The game's secret cars are marked; a mod's car made from one is not.
        assert!(registry.car("game:6").unwrap().record.secret);
        assert!(registry.car("game:23").unwrap().record.secret);
        assert!(!registry.car("game:7").unwrap().record.secret);
        assert!(!racer.record.secret);
        // A new car of the mod is the 35th.
        let _: &NewCar = &rows.cars[0].car;
    }

    /// A rally whose one drive is a course a program builds from six of the game's stages.
    fn course_rally_text() -> String {
        let mut text = String::from("name = \"Loop\"\n");
        for course in &COURSES[..STAGES] {
            text += &format!("[[stage]]\ncourse = {course}\n");
        }
        text + "[course]\nprogram = \"pack:course_builder\"\n"
    }

    #[test]
    fn a_stage_is_found_in_the_first_rally_that_lists_it_and_the_set_that_drives_it_that_way() {
        let rows = ModRows {
            stages: vec![
                (mod_id("pack"), stage_def("flat", 2)),
                (mod_id("pack"), stage_def("lone", 3)),
            ],
            rallies: vec![
                (
                    mod_id("pack"),
                    Rally::parse(&mod_id("pack"), "loop", &course_rally_text()).unwrap(),
                ),
                (
                    mod_id("pack"),
                    Rally::parse(&mod_id("pack"), "tour", &rally_text("flat")).unwrap(),
                ),
            ],
            cars: Vec::new(),
        };
        let registry = Registry::build(&game(), &rows).unwrap();
        let place = |place: u32, backwards: bool| {
            registry.stage_place(StageRef { place, backwards }, Mode::SingleRally)
        };
        let found = |rally, stage, set| Some(StagePlace { rally, stage, set });
        // A stage of the game: its own rally, forwards in the first set and backwards in the
        // second.
        assert_eq!(place(COURSES[8], false), found(1, 3, 0));
        assert_eq!(place(COURSES[8], true), found(1, 3, 1));
        // The game's rally comes before a mod's that lists the stage, even the way the mod's
        // rally has it in its first set: what a stage of the game is found as does not change
        // with the mods in force.
        assert_eq!(place(COURSES[1], false), found(0, 2, 0));
        assert_eq!(place(COURSES[1], true), found(0, 2, 1));
        // A mod's stage is in the mod's rally alone: as listed in the first set, the other
        // way in the second.
        assert_eq!(place(MOD_STAGE_FIRST, false), found(7, 1, 0));
        assert_eq!(place(MOD_STAGE_FIRST, true), found(7, 1, 1));
        // A stage no rally lists, and a number no stage has, are found nowhere; the rally whose
        // course a program builds (place 6) is never looked in.
        assert_eq!(place(MOD_STAGE_FIRST + 1, false), None);
        assert_eq!(place(7, false), None);
        assert_eq!(registry.shown_stages(6), 1);
        assert_eq!(registry.shown_stages(7), STAGES);
        assert_eq!(registry.shown_stages(0), STAGES);
        assert_eq!(registry.shown_stages(8), 0);
        // A stage choice offers the game's rallies and a mod's rally of stages, not one of
        // courses.
        let (at, stages) = registry.choice_rally("game:1", Mode::SingleRally).unwrap();
        assert_eq!((at, stages.len(), stages[2].place), (1, STAGES, COURSES[8]));
        let (at, stages) = registry
            .choice_rally("pack:tour", Mode::SingleRally)
            .unwrap();
        assert_eq!((at, stages[0].place), (7, MOD_STAGE_FIRST));
        assert!(
            registry
                .choice_rally("pack:loop", Mode::SingleRally)
                .unwrap_err()
                .contains("courses")
        );
        assert!(
            registry
                .choice_rally("pack:none", Mode::SingleRally)
                .unwrap_err()
                .contains("not there")
        );
    }

    #[test]
    fn rows_the_game_does_not_hold_are_refused() {
        let missing = Rally::parse(&mod_id("pack"), "tour", &rally_text("flat")).unwrap();
        let rows = ModRows {
            rallies: vec![(mod_id("pack"), missing)],
            ..ModRows::default()
        };
        let why = Registry::build(&game(), &rows).unwrap_err().to_string();
        assert!(why.contains("pack:flat"), "{why}");

        let twice = ModRows {
            stages: vec![
                (mod_id("pack"), stage_def("flat", 0)),
                (mod_id("pack"), stage_def("flat", 1)),
            ],
            ..ModRows::default()
        };
        assert!(
            Registry::build(&game(), &twice)
                .unwrap_err()
                .to_string()
                .contains("two stages")
        );

        let mut short = game();
        short.cars.pop();
        assert!(Registry::build(&short, &ModRows::default()).is_err());
        let mut short = game();
        short.stages.pop();
        assert!(Registry::build(&short, &ModRows::default()).is_err());
    }
}
