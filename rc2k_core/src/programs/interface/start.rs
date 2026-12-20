//! A race a program asks for (`Action::StartRace`), turned into the launch the game's own menus
//! run (`menu::launch`), after every id and number in it is looked up again against the game's
//! content now. What the engine cannot apply yet is refused with its reason, never left out: a
//! race that starts is the race the program described.

use crate::content::registry::{GAME_RALLIES, Registry, most_players};
use crate::menu::event::MIN_SPLIT_PLAYERS;
use crate::menu::launch::{
    Choice, LAUNCH_LEVELS, Launch, MOST_PLAYERS, Mode as LaunchMode, Stage, Then, Tune,
};
use crate::programs::race_setup::{
    CarSetup, ClassMask, Conditions, FallRecord, MadeCourse, MadeRally, RaceSetup, SeriesPlan,
    SeriesRallyPlan, boosts_of, field_of, made_rally_plan, rally_plan, setup_values, start_gauges,
};
use rc2k_program::action::{CourseRef, Environment, Look, Mode, StageRef, StartSpec};

/// One choice for each player of a race.
type PerPlayer = [Option<Choice>; MOST_PLAYERS as usize];

/// What a description's course is raced on.
enum Course {
    /// A rally of the registry.
    Listed {
        /// The rally's place among the registry's, from 0.
        rally: usize,
        /// The one stage raced, from 1, and the stage choice's set (from 0) it is driven in;
        /// none: the whole rally.
        stage: Option<(u32, u32)>,
    },
    /// A rally made for the race from the description's own stages.
    Made {
        stages: Vec<StageRef>,
        /// Whether its one stage is raced alone, as a stage of the stage choice is; else the
        /// rally is run whole.
        alone: bool,
        /// Set when the rally is one drive whose course a mod's course builder makes of the
        /// stages: its one stage is then that course, raced alone.
        course: Option<MadeCourse>,
    },
    /// A series of rallies, each made of its own stages, run on the championship's flow.
    Series(rc2k_program::action::Series),
}

/// The launch that starts `spec`, and what the race asks of its cars and its field. Refused, in
/// words: an id the game has not, a stage that is not there, a mode the course may not be raced
/// in, more players than the mode has, a records key that is not the course's, a set-up, a
/// modifier, a start state or a field outside the game's limits (`race_setup`), and a look of a
/// stage that is not there.
pub fn launch_of(spec: &StartSpec, registry: &Registry) -> Result<(Launch, RaceSetup), String> {
    let mode = match spec.mode {
        Mode::SingleRally => LaunchMode::Single,
        Mode::TimeTrial => LaunchMode::TimeTrial,
        Mode::Arcade => return arcade_launch(spec, registry),
    };
    let course = course_of(spec, registry)?;
    let whole_rally_rules = || {
        if spec.mode != Mode::SingleRally {
            return Err("a whole rally is run in the rally mode only".to_owned());
        }
        if spec.opponents.is_none() {
            return Err("a whole rally needs its field of opponents".to_owned());
        }
        Ok(())
    };
    let mut series = None;
    // The place of the stage raced alone, as the launch names it (the rally from 1), the stage
    // choice's set, the whole rally's plan and the rally made for the race.
    let (stage, set, plan, made) = match course {
        Course::Series(asked) => {
            if spec.mode != Mode::SingleRally {
                return Err("a series is run in the rally mode only".to_owned());
            }
            if spec.opponents.is_some() {
                return Err(
                    "a series races the game's own drivers: it takes no opponents".to_owned(),
                );
            }
            if !spec.records_key.is_empty() {
                return Err(format!(
                    "the records key {:?}: a series has no records, so its key is the empty one",
                    spec.records_key
                ));
            }
            let classes = ClassMask::of(&asked.classes);
            for player in &spec.players {
                if let Some(car) = registry.car(&player.car) {
                    let class = class_number(&car.record.class);
                    if !class.is_some_and(|c| classes.has(c)) {
                        return Err(format!(
                            "the car {:?} is of the class {}, which the series does not race",
                            player.car, car.record.class
                        ));
                    }
                }
            }
            let plan = SeriesPlan {
                rallies: asked
                    .rallies
                    .iter()
                    .map(|rally| SeriesRallyPlan {
                        name: rally.name.clone(),
                        picture: rally.picture.clone(),
                        speech: rally.speech.clone(),
                        logo: rally.logo.clone(),
                        finish_scene: rally.finish_scene,
                        legs: rally.legs.clone(),
                    })
                    .collect(),
                points: asked.points.clone(),
                classes,
                welcome: asked.welcome.clone(),
                welcome_speech: asked.welcome_speech.clone(),
                best_scores: asked.best_scores.clone(),
                split_screen: asked.split_screen,
                resume: asked.resume.clone(),
            };
            // The first rally's stages make the rally the flow starts with; each next rally's
            // take its place as the series goes on.
            let first = plan.rallies[0].stages();
            let made = MadeRally {
                table: made_table(registry),
                stages: first,
                course: None,
            };
            let rally = made_rally_plan(made.table, made.stages.len())
                .ok_or("a rally of a series has one to six stages")?;
            series = Some(plan);
            (None, 0, Some(rally), Some(made))
        }
        Course::Listed { rally: at, stage } => {
            let rally = &registry.rallies()[at];
            let id = &rally.id;
            if rally.playable_in & spec.mode.bit() == 0 {
                return Err(format!(
                    "the rally {id:?} cannot be raced in that mode ({})",
                    registry.mode(spec.mode).map_or("?", |m| m.name.as_str())
                ));
            }
            let plan = match stage {
                None => {
                    whole_rally_rules()?;
                    Some(rally_plan(at, rally.stages.len()).ok_or_else(|| {
                        format!(
                            "the rally {id:?} has {} stages: a whole rally has one to six",
                            rally.stages.len()
                        )
                    })?)
                }
                Some((stage, _)) => {
                    let shown = registry.shown_stages(at);
                    if stage as usize > shown {
                        return Err(format!(
                            "the stage {stage} of the rally {id:?}, of which the stage choice shows {shown}"
                        ));
                    }
                    None
                }
            };
            if !spec.records_key.is_empty() && spec.records_key != rally.records_key {
                return Err(format!(
                    "the records key {:?} is not the rally's own ({:?})",
                    spec.records_key, rally.records_key
                ));
            }
            let place = stage.map(|(stage, set)| (rally_in_set(at, set), stage));
            (place, stage.map_or(0, |(_, set)| set), plan, None)
        }
        Course::Made {
            stages,
            alone,
            course,
        } => {
            if !spec.records_key.is_empty() {
                return Err(format!(
                    "the records key {:?}: {} has no records, so its key is the empty one",
                    spec.records_key,
                    if course.is_some() {
                        "a course a program builds for the race"
                    } else {
                        "a rally made of a list of stages"
                    }
                ));
            }
            let made = MadeRally {
                table: made_table(registry),
                stages,
                course,
            };
            if alone {
                // The made rally's one stage, raced as a stage of the stage choice is.
                let place = (made_launch_rally(registry), 1);
                (Some(place), 0, None, Some(made))
            } else {
                whole_rally_rules()?;
                let plan = made_rally_plan(made.table, made.stages.len()).ok_or_else(|| {
                    format!(
                        "a list of {} stages: a rally made of a list has one to six",
                        made.stages.len()
                    )
                })?;
                (None, 0, Some(plan), Some(made))
            }
        }
    };
    let players = spec.players.len() as u32;
    // A series' players take turns, as in the game's championship; a whole rally has one.
    if plan.is_some() && series.is_none() && players != 1 {
        return Err(format!(
            "{players} players: a whole rally has one player so far"
        ));
    }
    if players == 0 || players > most_players(spec.mode) {
        return Err(format!(
            "{players} players: the mode has 1 to {}",
            most_players(spec.mode)
        ));
    }
    // A series on one split screen has its players racing together, as the game's championship
    // of two on a split screen; without it they take turns, as in its championship in turn.
    let split_screen = series.as_ref().is_some_and(|s| s.split_screen);
    if split_screen && players < MIN_SPLIT_PLAYERS {
        return Err(format!(
            "{players} player: a series on one split screen has {MIN_SPLIT_PLAYERS} to {} players",
            most_players(spec.mode)
        ));
    }
    let (cars, gearboxes, setups) = players_of(spec, registry)?;
    let conditions = conditions_of(spec, registry)?;
    let field = spec
        .opponents
        .as_ref()
        .map(|o| field_of(o, |id| registry.cars().iter().position(|c| c.id == id)))
        .transpose()?;
    let launch = Launch {
        // A whole rally is the championship's flow on one section; its stage is the record's.
        mode: if plan.is_some() {
            LaunchMode::Championship
        } else {
            mode
        },
        stage: stage.map(|(rally, stage)| Stage::Place { rally, stage }),
        level: None,
        // The cars' set-up is the race's own (`RaceSetup`), installed once the event has set
        // its own: the launch's tune is the command line's.
        tune: Tune::default(),
        // The stage choice's sets by number, the first unless the stage is driven in the other.
        stage_set: (set != 0).then_some(Choice::Number(set + 1)),
        cars,
        gearboxes,
        players,
        in_turn: series.is_some() && !split_screen,
        seed: None,
        then: Then::Page,
    };
    Ok((
        launch,
        RaceSetup {
            token: spec.token,
            cars: setups,
            field,
            rally: plan,
            time_trial: spec.mode == Mode::TimeTrial,
            conditions,
            made,
            series,
        },
    ))
}

/// The number of a car's class (`class0` to `class3`), none for any other text.
fn class_number(class: &str) -> Option<u32> {
    class.strip_prefix("class")?.parse().ok().filter(|&c| c < 4)
}

/// The number (from 1) the stage choice's set `set` (from 0) lists the registry's rally `at`
/// under, which is how a launch names a rally. The first set lists the game's rallies in the
/// registry's order; the second lists them in the reverse order (its first rally is the game's
/// last). The mods' rallies follow the game's, in the same order in both sets.
fn rally_in_set(at: usize, set: u32) -> u32 {
    if set != 0 && at < GAME_RALLIES {
        (GAME_RALLIES - at) as u32
    } else {
        at as u32 + 1
    }
}

/// The place a rally made for a race has among the mods' rallies' tables, from 0: after the
/// rallies of the mods in force, which follow the game's own in the registry.
fn made_table(registry: &Registry) -> u32 {
    registry.rallies().len().saturating_sub(GAME_RALLIES) as u32
}

/// The number a launch names the made rally by: the one after the registry's rallies, from 1.
fn made_launch_rally(registry: &Registry) -> u32 {
    registry.rallies().len() as u32 + 1
}

/// What the course `spec` names is raced on. A stage by its number is raced in the rally of the
/// stage choice that lists it; one that no such rally lists (a mod's stage that is in none, or
/// only a part of a course a program builds) is raced as the one stage of a rally made for it, and
/// so is a course a program builds (`CourseRef::Source`). Refused: a rally or a stage that is not
/// there, a list that names one, and the arcade's levels.
fn course_of(spec: &StartSpec, registry: &Registry) -> Result<Course, String> {
    let rally_at = |id: &str| {
        registry
            .rallies()
            .iter()
            .position(|r| r.id == id)
            .ok_or_else(|| format!("the rally {id:?} is not there"))
    };
    let is_there = |stage: &StageRef| {
        registry
            .stages()
            .iter()
            .any(|s| s.record.place == stage.place)
    };
    let all_there = |stages: &[StageRef]| match stages.iter().position(|stage| !is_there(stage)) {
        Some(n) => Err(format!(
            "the stage {} (the list's stage {}) is not there",
            stages[n].place,
            n + 1
        )),
        None => Ok(()),
    };
    match &spec.course {
        CourseRef::Rally(id) => Ok(Course::Listed {
            rally: rally_at(id)?,
            stage: None,
        }),
        CourseRef::RallyStage { rally, stage } => Ok(Course::Listed {
            rally: rally_at(rally)?,
            stage: Some((*stage, 0)),
        }),
        CourseRef::Stage(stage) => match registry.stage_place(*stage, spec.mode) {
            Some(found) => Ok(Course::Listed {
                rally: found.rally,
                stage: Some((found.stage, found.set)),
            }),
            None if is_there(stage) => Ok(Course::Made {
                stages: vec![*stage],
                alone: true,
                course: None,
            }),
            None => Err(format!("the stage {} is not there", stage.place)),
        },
        CourseRef::Stages(stages) => {
            all_there(stages)?;
            Ok(Course::Made {
                stages: stages.clone(),
                alone: false,
                course: None,
            })
        }
        // The course is the one drive of a rally made for the race, raced alone as a stage of
        // the stage choice is; which builder it is, and whether it is in force, is the game's to
        // find when it makes the rally.
        CourseRef::Source {
            program,
            stages,
            args,
        } => {
            all_there(stages)?;
            Ok(Course::Made {
                stages: stages.clone(),
                alone: true,
                course: Some(MadeCourse {
                    program: program.clone(),
                    args: args.clone(),
                }),
            })
        }
        CourseRef::ArcadeLevel(_) => {
            Err("an arcade level is the arcade's course: no other mode starts one".into())
        }
        CourseRef::Series(series) => {
            for rally in &series.rallies {
                let stages: Vec<StageRef> = rally
                    .legs
                    .iter()
                    .filter_map(|leg| match leg {
                        rc2k_program::action::Leg::Stage(stage) => Some(*stage),
                        rc2k_program::action::Leg::Service { .. } => None,
                    })
                    .collect();
                all_there(&stages)?;
            }
            Ok(Course::Series((**series).clone()))
        }
    }
}

/// The conditions `spec` asks for, checked against the content now. Refused: a look of a stage
/// that is not there. A look file's path was checked with the answer; the file is read when the
/// race is asked for.
fn conditions_of(spec: &StartSpec, registry: &Registry) -> Result<Conditions, String> {
    let Environment { look, fall } = &spec.environment;
    if let Some(Look::OfStage(place)) = look
        && !registry.stages().iter().any(|s| s.record.place == *place)
    {
        return Err(format!(
            "the stage {place}, whose look the race asks for, is not there"
        ));
    }
    Ok(Conditions {
        look: look.clone(),
        fall: fall.map(|fall| FallRecord {
            kind: fall.kind,
            amount: fall.amount,
        }),
    })
}

/// What the players of `spec` choose and ask of their cars: the car each names (by its name, as a
/// race finds a car), the gearbox each names (by its number on the car choice) and what is done
/// to each car. Refused: a car that is not there or cannot be told apart by its name, a set-up, a
/// modifier or a start state outside the limits.
fn players_of(
    spec: &StartSpec,
    registry: &Registry,
) -> Result<(PerPlayer, PerPlayer, Vec<CarSetup>), String> {
    let mut cars: PerPlayer = Default::default();
    let mut gearboxes: PerPlayer = Default::default();
    let mut setups = Vec::new();
    for (n, player) in spec.players.iter().enumerate() {
        if !player.car.is_empty() {
            let car = registry
                .car(&player.car)
                .ok_or_else(|| format!("the car {:?} is not there", player.car))?;
            // A race finds the car by its name, so the name must be this car's alone.
            let alike: Vec<&str> = registry
                .cars()
                .iter()
                .filter(|c| Choice::names_alike(&c.record.name, &car.record.name))
                .map(|c| c.id.as_str())
                .collect();
            if alike.len() != 1 {
                return Err(format!(
                    "the car {:?} is named {:?}, as are {}: a race picks a car by its name, so it cannot tell them apart",
                    player.car,
                    car.record.name,
                    alike.join(", ")
                ));
            }
            cars[n] = Some(Choice::Name(plain_letters(&car.record.name)));
        }
        gearboxes[n] = player
            .gearbox
            .map(|gearbox| Choice::Number(u32::from(gearbox.code()) + 1));
        let who = |why: String| format!("player {}: {why}", n + 1);
        setups.push(CarSetup {
            setup: setup_values(&player.setup).map_err(who)?,
            boosts: boosts_of(&player.modifiers).map_err(who)?,
            start: match &player.start_state {
                Some(state) => start_gauges(state).map_err(who)?,
                None => Vec::new(),
            },
        });
    }
    Ok((cars, gearboxes, setups))
}

/// The records key of an arcade level: the level's number in the level choice's counting.
pub fn arcade_records_key(level: u32) -> String {
    format!("arcade:{level}")
}

/// The launch of a level of the arcade, as its item of the level choice starts it. Whether the
/// level is open is the game's to say when it runs (`menu::launch::arcade_problem`): it depends on
/// what the player has won. Refused: a description that sets what the arcade fixes (a field, a
/// set-up, more than one player), and a look of a stage that is not there.
fn arcade_launch(spec: &StartSpec, registry: &Registry) -> Result<(Launch, RaceSetup), String> {
    let CourseRef::ArcadeLevel(level) = spec.course else {
        return Err(
            "the arcade is started from one of its levels (an arcade level as the course)".into(),
        );
    };
    if !(1..=LAUNCH_LEVELS).contains(&level) {
        return Err(format!(
            "the arcade level {level}, which is not 1 to {LAUNCH_LEVELS}"
        ));
    }
    let players = spec.players.len() as u32;
    if players != 1 {
        return Err(format!("{players} players: the arcade has 1"));
    }
    let key = arcade_records_key(level);
    if !spec.records_key.is_empty() && spec.records_key != key {
        return Err(format!(
            "the records key {:?} is not the arcade level's own ({key:?})",
            spec.records_key
        ));
    }
    if spec.opponents.is_some() {
        return Err("the arcade's levels have their own field: no opponents".into());
    }
    let conditions = conditions_of(spec, registry)?;
    let (cars, gearboxes, setups) = players_of(spec, registry)?;
    if setups.iter().any(|car| car.setup.is_given()) {
        return Err("the arcade sets every car up itself: it takes no set-up".into());
    }
    let launch = Launch {
        mode: LaunchMode::Arcade,
        stage: None,
        level: Some(level),
        tune: Tune::default(),
        stage_set: None,
        cars,
        gearboxes,
        players,
        in_turn: false,
        seed: None,
        then: Then::Page,
    };
    Ok((
        launch,
        RaceSetup {
            token: spec.token,
            cars: setups,
            field: None,
            rally: None,
            time_trial: false,
            conditions,
            made: None,
            series: None,
        },
    ))
}

/// `name` with its accented Latin-1 letters as the plain letters the race's car list spells them
/// with ("Mégane" is "Megane" there), since a choice by name compares only ASCII letters and digits.
fn plain_letters(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'à'..='å' => 'a',
            'À'..='Å' => 'A',
            'ç' => 'c',
            'Ç' => 'C',
            'è'..='ë' => 'e',
            'È'..='Ë' => 'E',
            'ì'..='ï' => 'i',
            'Ì'..='Ï' => 'I',
            'ñ' => 'n',
            'Ñ' => 'N',
            'ò'..='ö' | 'ø' => 'o',
            'Ò'..='Ö' | 'Ø' => 'O',
            'ù'..='ü' => 'u',
            'Ù'..='Ü' => 'U',
            'ý' | 'ÿ' => 'y',
            'Ý' => 'Y',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::registry::{GameCar, GameContent, GameStage, ModRows};
    use crate::programs::race_setup::{MOD_SECTION, MadeRally, RallyPlan};
    use rc2k_program::action::{
        Fall, FallKind, Gearbox, Look, Modifiers, Opponents, PlayerSpec, StartState,
    };

    fn registry() -> Registry {
        registry_with(&ModRows::default())
    }

    fn registry_with(rows: &ModRows) -> Registry {
        let game = GameContent {
            rally_names: (0..6).map(|n| format!("Rally {n}")).collect(),
            stages: (0..36)
                .map(|n| GameStage {
                    name: format!("Stage {n}"),
                    length_hundredth_miles: 500,
                })
                .collect(),
            cars: (0..34)
                .map(|n| GameCar {
                    name: format!("Car {n}"),
                    class: 1,
                    drive_kind: 0,
                    power_tenths_bhp: 3000,
                    weight_tenths_lb: 22_000,
                })
                .collect(),
        };
        Registry::build(&game, rows).unwrap()
    }

    fn spec() -> StartSpec {
        StartSpec {
            mode: Mode::SingleRally,
            course: CourseRef::RallyStage {
                rally: "game:2".into(),
                stage: 1,
            },
            players: vec![PlayerSpec {
                car: "game:5".into(),
                setup: Vec::new(),
                gearbox: None,
                modifiers: Modifiers::NEUTRAL,
                start_state: None,
            }],
            environment: Environment::default(),
            opponents: None,
            records_key: String::new(),
            token: 7,
        }
    }

    fn id_of_car(registry: &Registry, n: usize) -> String {
        registry.cars()[n].id.clone()
    }

    #[test]
    fn a_name_with_accents_is_asked_by_its_plain_letters() {
        assert_eq!(plain_letters("Renault Mégane (A7)"), "Renault Megane (A7)");
        assert_eq!(plain_letters("Citroën Saxo"), "Citroen Saxo");
        assert_eq!(plain_letters("Ford Puma"), "Ford Puma");
    }

    #[test]
    fn a_plain_description_is_the_launch_of_that_rally_and_car() {
        let registry = registry();
        let mut spec = spec();
        spec.players[0].car = id_of_car(&registry, 5);
        let (launch, setup) = launch_of(&spec, &registry).unwrap();
        assert!(setup.is_plain());
        assert_eq!(setup.token, 7);
        assert_eq!(launch.mode, LaunchMode::Single);
        assert_eq!(launch.stage, Some(Stage::Place { rally: 3, stage: 1 }));
        assert_eq!(launch.players, 1);
        assert_eq!(launch.cars[0], Some(Choice::Name("Car 5".into())));
        assert_eq!(launch.cars[1], None);
        assert_eq!(launch.then, Then::Page);
        // No car named: the player's own.
        spec.players[0].car.clear();
        assert_eq!(launch_of(&spec, &registry).unwrap().0.cars[0], None);
        // Its own records key is allowed.
        spec.records_key = "game:2".into();
        assert!(launch_of(&spec, &registry).is_ok());
    }

    #[test]
    fn a_whole_rally_is_the_championship_s_section_with_the_field_and_a_stage_is_a_race_of_its_own()
    {
        let registry = registry();
        let mut whole = spec();
        whole.course = CourseRef::Rally("game:4".into());
        whole.opponents = Some(Opponents {
            cars: vec![id_of_car(&registry, 2), id_of_car(&registry, 9)],
            skill: 40,
        });
        let (launch, setup) = launch_of(&whole, &registry).unwrap();
        assert_eq!(launch.mode, LaunchMode::Championship);
        assert_eq!(launch.stage, None);
        assert_eq!(
            setup.rally,
            Some(RallyPlan {
                section: 4,
                stages: 6,
                mod_rally: None
            })
        );
        assert!(!setup.is_plain());
        // It is the rally mode's, has a field, one player and one of the game's six.
        let mut bad = whole.clone();
        bad.mode = Mode::TimeTrial;
        assert!(
            launch_of(&bad, &registry)
                .unwrap_err()
                .contains("rally mode")
        );
        let mut bad = whole.clone();
        bad.opponents = None;
        assert!(
            launch_of(&bad, &registry)
                .unwrap_err()
                .contains("opponents")
        );
        let mut bad = whole.clone();
        bad.players = vec![whole.players[0].clone(); 2];
        assert!(
            launch_of(&bad, &registry)
                .unwrap_err()
                .contains("one player")
        );
        // A stage of a rally is the old single stage, by its number.
        let mut stage = spec();
        stage.course = CourseRef::RallyStage {
            rally: "game:1".into(),
            stage: 4,
        };
        let (launch, setup) = launch_of(&stage, &registry).unwrap();
        assert_eq!(launch.stage, Some(Stage::Place { rally: 2, stage: 4 }));
        assert_eq!(setup.rally, None);
        stage.course = CourseRef::RallyStage {
            rally: "game:1".into(),
            stage: 7,
        };
        assert!(
            launch_of(&stage, &registry)
                .unwrap_err()
                .contains("shows 6")
        );
    }

    #[test]
    fn a_list_of_stages_is_a_rally_made_for_the_race_and_run_whole() {
        use crate::mods::id::ModId;
        use crate::mods::rally::{COURSES, Rally};
        use crate::mods::stage::StageDef;
        let pack = ModId::new("pack").unwrap();
        let flat = StageDef::manifest_text("Flat", COURSES[2]);
        let tour = "name = \"Tour\"\n[[stage]]\ncourse = 41\n";
        let registry = registry_with(&ModRows {
            stages: vec![(pack.clone(), StageDef::parse(&pack, "flat", &flat).unwrap())],
            rallies: vec![(pack.clone(), Rally::parse(&pack, "tour", tour).unwrap())],
            ..ModRows::default()
        });
        let list = vec![
            StageRef::new(41, false),
            StageRef::new(1000, true),
            StageRef::new(26, true),
        ];
        let mut whole = spec();
        whole.course = CourseRef::Stages(list.clone());
        whole.opponents = Some(Opponents {
            cars: vec![id_of_car(&registry, 2)],
            skill: 40,
        });
        let (launch, setup) = launch_of(&whole, &registry).unwrap();
        // The championship's flow on a section made of the list, in the table after the one
        // rally the mods add; no stage is chosen, and the times are no records'.
        assert_eq!(launch.mode, LaunchMode::Championship);
        assert_eq!((launch.stage, launch.stage_set), (None, None));
        assert_eq!(
            setup.rally,
            Some(RallyPlan {
                section: MOD_SECTION,
                stages: 3,
                mod_rally: Some(1)
            })
        );
        assert_eq!(
            setup.made,
            Some(MadeRally {
                stages: list,
                table: 1,
                course: None
            })
        );
        assert!(!setup.is_plain());
        // A list of one stage is a rally of one stage, run whole all the same.
        let mut one = whole.clone();
        one.course = CourseRef::Stages(vec![StageRef::new(41, true)]);
        let (launch, setup) = launch_of(&one, &registry).unwrap();
        assert_eq!(launch.mode, LaunchMode::Championship);
        assert_eq!(setup.rally.map(|plan| plan.stages), Some(1));
        // The whole rally's rules: the rally mode, a field, one player.
        let refused = |change: &dyn Fn(&mut StartSpec), word: &str| {
            let mut spec = whole.clone();
            change(&mut spec);
            let why = launch_of(&spec, &registry).unwrap_err();
            assert!(why.contains(word), "{why}");
        };
        refused(&|s| s.mode = Mode::TimeTrial, "rally mode only");
        refused(&|s| s.opponents = None, "opponents");
        refused(&|s| s.players = vec![s.players[0].clone(); 2], "one player");
        // It has no records: any key is refused. A number no stage has is named by its place
        // in the list, and a list longer than a rally holds by its length.
        refused(&|s| s.records_key = "pack:tour".into(), "has no records");
        refused(
            &|s| {
                s.course =
                    CourseRef::Stages(vec![StageRef::new(41, false), StageRef::new(1001, false)]);
            },
            "the stage 1001 (the list's stage 2) is not there",
        );
        refused(
            &|s| s.course = CourseRef::Stages(vec![StageRef::new(41, false); 7]),
            "a list of 7 stages",
        );
    }

    #[test]
    fn a_mods_rally_is_run_whole_in_a_section_made_of_its_stages() {
        use crate::mods::id::ModId;
        use crate::mods::rally::Rally;
        let pack = ModId::new("pack").unwrap();
        let text = (41..=43).fold(String::from("name = \"Tour\"\n"), |text, course| {
            format!("{text}[[stage]]\ncourse = {course}\n")
        });
        let tour = Rally::parse(&pack, "tour", &text).unwrap();
        let registry = registry_with(&ModRows {
            rallies: vec![(pack, tour)],
            ..ModRows::default()
        });
        let mut whole = spec();
        whole.course = CourseRef::Rally("pack:tour".into());
        whole.opponents = Some(Opponents {
            cars: vec![id_of_car(&registry, 2)],
            skill: 40,
        });
        let (launch, setup) = launch_of(&whole, &registry).unwrap();
        assert_eq!(launch.mode, LaunchMode::Championship);
        assert_eq!(launch.stage, None);
        assert_eq!(
            setup.rally,
            Some(RallyPlan {
                section: MOD_SECTION,
                stages: 3,
                mod_rally: Some(0)
            })
        );
        // It needs its field as the game's rallies do; only an id that is not there is refused.
        whole.opponents = None;
        assert!(
            launch_of(&whole, &registry)
                .unwrap_err()
                .contains("opponents")
        );
        whole.course = CourseRef::Rally("pack:other".into());
        whole.opponents = Some(Opponents {
            cars: vec![id_of_car(&registry, 2)],
            skill: 40,
        });
        assert!(
            launch_of(&whole, &registry)
                .unwrap_err()
                .contains("not there")
        );
        // One of its stages is a race of its own, in the place the rally has in the stage choice.
        whole.course = CourseRef::RallyStage {
            rally: "pack:tour".into(),
            stage: 1,
        };
        whole.opponents = None;
        let (launch, setup) = launch_of(&whole, &registry).unwrap();
        assert_eq!(launch.stage, Some(Stage::Place { rally: 7, stage: 1 }));
        assert_eq!(setup.rally, None);
    }

    #[test]
    fn a_car_named_as_another_is_refused_not_raced_as_the_other() {
        use crate::mods::id::{ContentId, ModId};
        use crate::race::car_def::CarFile;
        use crate::race::car_def::ModCar;
        let mod_id = ModId::new("pack").unwrap();
        let twin = ModCar {
            id: ContentId::new(mod_id, "twin").unwrap(),
            car: match CarFile::parse("twin", "[car]\nname = \"car 3\"\nmodel = 7\n").unwrap() {
                CarFile::New(car) => car,
                CarFile::Patch(_) => unreachable!(),
            },
            own: None,
            icon: None,
        };
        let registry = registry_with(&ModRows {
            cars: vec![twin],
            ..ModRows::default()
        });
        let mut spec = spec();
        spec.players[0].car = "pack:twin".into();
        let why = launch_of(&spec, &registry).unwrap_err();
        assert!(why.contains("pack:twin") && why.contains("game:3"), "{why}");
        spec.players[0].car = "game:3".into();
        assert!(
            launch_of(&spec, &registry)
                .unwrap_err()
                .contains("pack:twin")
        );
        spec.players[0].car = "game:4".into();
        assert!(launch_of(&spec, &registry).is_ok());
    }

    #[test]
    fn what_the_game_has_not_or_cannot_apply_is_refused_with_the_reason() {
        let registry = registry();
        let car = id_of_car(&registry, 1);
        let ok = |mut s: StartSpec| {
            s.players[0].car = car.clone();
            s
        };
        let cases: Vec<(StartSpec, &str)> = vec![
            (
                StartSpec {
                    course: CourseRef::Rally("nobody:nothing".into()),
                    ..ok(spec())
                },
                "not there",
            ),
            (
                StartSpec {
                    mode: Mode::Arcade,
                    ..ok(spec())
                },
                "arcade",
            ),
            (
                StartSpec {
                    course: CourseRef::ArcadeLevel(2),
                    ..ok(spec())
                },
                "no other mode",
            ),
            (
                StartSpec {
                    records_key: "elsewhere".into(),
                    ..ok(spec())
                },
                "records key",
            ),
            (
                StartSpec {
                    players: vec![],
                    ..ok(spec())
                },
                "0 players",
            ),
            (
                StartSpec {
                    mode: Mode::TimeTrial,
                    players: vec![ok(spec()).players[0].clone(); 3],
                    ..ok(spec())
                },
                "3 players",
            ),
            (
                StartSpec {
                    environment: Environment {
                        look: Some(Look::OfStage(40)),
                        fall: None,
                    },
                    ..ok(spec())
                },
                "the stage 40, whose look",
            ),
            (
                StartSpec {
                    opponents: Some(Opponents {
                        cars: vec![],
                        skill: 1,
                    }),
                    ..ok(spec())
                },
                "1 to 7",
            ),
        ];
        for (spec, want) in cases {
            let why = launch_of(&spec, &registry).unwrap_err();
            assert!(why.contains(want), "{want}: {why}");
        }
        let mut with = ok(spec());
        with.players[0].car = "game:no".into();
        assert!(launch_of(&with, &registry).unwrap_err().contains("car"));
        let mut with = ok(spec());
        with.players[0].setup.push((1, 6));
        let why = launch_of(&with, &registry).unwrap_err();
        assert!(why.contains("player 1") && why.contains("tyre"), "{why}");
    }

    #[test]
    fn a_stage_by_its_number_is_the_launch_of_its_rallys_stage_in_the_set_that_drives_it_that_way()
    {
        use crate::mods::id::ModId;
        use crate::mods::rally::{COURSES, Rally};
        use crate::mods::stage::StageDef;
        let pack = ModId::new("pack").unwrap();
        let stage = |id: &str| {
            let text = StageDef::manifest_text("Flat", COURSES[2]);
            (pack.clone(), StageDef::parse(&pack, id, &text).unwrap())
        };
        // The mod's rally lists its own stage backwards, then one of the game's.
        let tour = "name = \"Tour\"\n[[stage]]\nstage = \"flat\"\ndirection = \"reverse\"\n[[stage]]\ncourse = 41\n";
        let registry = registry_with(&ModRows {
            stages: vec![stage("flat"), stage("lone")],
            rallies: vec![(pack.clone(), Rally::parse(&pack, "tour", tour).unwrap())],
            ..ModRows::default()
        });
        let started = |place: u32, backwards: bool, mode: Mode| {
            let mut spec = spec();
            spec.mode = mode;
            spec.course = CourseRef::Stage(StageRef::new(place, backwards));
            launch_of(&spec, &registry).map(|(launch, setup)| {
                assert!(setup.is_plain() && setup.rally.is_none() && setup.made.is_none());
                assert_eq!(
                    launch.mode == LaunchMode::TimeTrial,
                    mode == Mode::TimeTrial
                );
                (launch.stage, launch.stage_set)
            })
        };
        let at = |rally, stage| Some(Stage::Place { rally, stage });
        // The game's stage 4 of its third rally (course 34), each way, in both modes. The second
        // set lists the game's six rallies in the reverse order: the third is its fourth.
        for mode in [Mode::SingleRally, Mode::TimeTrial] {
            assert_eq!(started(34, false, mode), Ok((at(3, 4), None)));
            assert_eq!(
                started(34, true, mode),
                Ok((at(4, 4), Some(Choice::Number(2))))
            );
        }
        // The game's first and last stages backwards: the second set's last and first rallies.
        assert_eq!(
            started(41, true, Mode::SingleRally),
            Ok((at(6, 1), Some(Choice::Number(2))))
        );
        assert_eq!(
            started(26, true, Mode::SingleRally),
            Ok((at(1, 6), Some(Choice::Number(2))))
        );
        // A stage of the game the mod's rally lists too is the game's own.
        assert_eq!(started(41, false, Mode::SingleRally), Ok((at(1, 1), None)));
        // The mod's stage, listed backwards: backwards in the first set, forwards in the second.
        assert_eq!(started(1000, true, Mode::SingleRally), Ok((at(7, 1), None)));
        assert_eq!(
            started(1000, false, Mode::SingleRally),
            Ok((at(7, 1), Some(Choice::Number(2))))
        );
        // A number no stage has is refused.
        let why = started(7, false, Mode::SingleRally).unwrap_err();
        assert!(why.contains("the stage 7 is not there"), "{why}");
        // A stage no rally lists is the one stage of a rally made for the race, raced alone in
        // the place after the registry's rallies, the way asked, and out of the records.
        for (backwards, mode) in [(false, Mode::SingleRally), (true, Mode::TimeTrial)] {
            let mut lone = spec();
            lone.mode = mode;
            lone.course = CourseRef::Stage(StageRef::new(1001, backwards));
            let (launch, setup) = launch_of(&lone, &registry).unwrap();
            assert_eq!((launch.stage, launch.stage_set), (at(8, 1), None));
            assert_eq!(
                launch.mode == LaunchMode::TimeTrial,
                mode == Mode::TimeTrial
            );
            assert_eq!(
                setup.made,
                Some(MadeRally {
                    stages: vec![StageRef::new(1001, backwards)],
                    table: 1,
                    course: None
                })
            );
            assert!(setup.rally.is_none() && !setup.is_plain());
            // It has no records, so no key but the empty one.
            lone.records_key = "pack:tour".into();
            let why = launch_of(&lone, &registry).unwrap_err();
            assert!(why.contains("has no records"), "{why}");
        }
        // The records are the rally's the stage was found in: its key or none.
        let mut keyed = spec();
        keyed.course = CourseRef::Stage(StageRef::new(1000, true));
        keyed.records_key = "pack:tour".into();
        assert!(launch_of(&keyed, &registry).is_ok());
        keyed.records_key = "game:0".into();
        assert!(
            launch_of(&keyed, &registry)
                .unwrap_err()
                .contains("records key")
        );
    }

    #[test]
    fn a_course_a_program_builds_is_the_one_drive_of_a_made_rally_raced_alone() {
        use crate::mods::id::ModId;
        use crate::mods::rally::{COURSES, Rally};
        use crate::mods::stage::StageDef;
        let pack = ModId::new("pack").unwrap();
        let flat =
            StageDef::parse(&pack, "flat", &StageDef::manifest_text("Flat", COURSES[2])).unwrap();
        let tour = "name = \"Tour\"\n[[stage]]\ncourse = 41\n";
        let registry = registry_with(&ModRows {
            stages: vec![(pack.clone(), flat)],
            rallies: vec![(pack.clone(), Rally::parse(&pack, "tour", tour).unwrap())],
            ..ModRows::default()
        });
        let stages = vec![
            StageRef::new(41, false),
            StageRef::new(1000, true),
            StageRef::new(26, true),
        ];
        let args = vec![("steps".to_owned(), 4), ("seed".to_owned(), -7)];
        let source = |program: &str, stages: Vec<StageRef>| CourseRef::Source {
            program: program.into(),
            stages,
            args: args.clone(),
        };
        for mode in [Mode::SingleRally, Mode::TimeTrial] {
            let mut built = spec();
            built.mode = mode;
            built.course = source("roads:course_builder", stages.clone());
            let (launch, setup) = launch_of(&built, &registry).unwrap();
            // The made rally's one stage, after the registry's seven rallies, in the first set.
            assert_eq!(
                (launch.stage, launch.stage_set),
                (Some(Stage::Place { rally: 8, stage: 1 }), None)
            );
            assert_eq!(
                launch.mode == LaunchMode::TimeTrial,
                mode == Mode::TimeTrial
            );
            assert_eq!(
                setup.made,
                Some(MadeRally {
                    stages: stages.clone(),
                    table: 1,
                    course: Some(MadeCourse {
                        program: "roads:course_builder".into(),
                        args: args.clone(),
                    }),
                })
            );
            // Raced alone, not run whole, and out of the records.
            assert!(setup.rally.is_none() && setup.field.is_none() && !setup.is_plain());
            built.records_key = "pack:tour".into();
            let why = launch_of(&built, &registry).unwrap_err();
            assert!(
                why.contains("a course a program builds for the race has no records"),
                "{why}"
            );
        }
        // A stage that is not there is refused by its place in the list.
        let mut missing = spec();
        missing.course = source(
            "course_builder",
            vec![StageRef::new(41, false), StageRef::new(1009, false)],
        );
        let why = launch_of(&missing, &registry).unwrap_err();
        assert!(
            why.contains("the stage 1009 (the list's stage 2) is not there"),
            "{why}"
        );
        // The arcade has its own courses only.
        let mut arcade = spec();
        arcade.mode = Mode::Arcade;
        arcade.course = source("course_builder", stages.clone());
        assert!(launch_of(&arcade, &registry).is_err());
    }

    #[test]
    fn a_stage_of_a_rally_past_what_the_stage_choice_shows_of_it_is_refused() {
        use crate::mods::id::ModId;
        use crate::mods::rally::Rally;
        let pack = ModId::new("pack").unwrap();
        // Six stages a program builds one course from: the stage choice shows one drive.
        let text = (41..=46).fold(String::from("name = \"Loop\"\n"), |text, course| {
            format!("{text}[[stage]]\ncourse = {course}\n")
        }) + "[course]\nprogram = \"pack:course_builder\"\n";
        let registry = registry_with(&ModRows {
            rallies: vec![(pack.clone(), Rally::parse(&pack, "loop", &text).unwrap())],
            ..ModRows::default()
        });
        let mut drive = spec();
        drive.course = CourseRef::RallyStage {
            rally: "pack:loop".into(),
            stage: 1,
        };
        assert_eq!(
            launch_of(&drive, &registry).unwrap().0.stage,
            Some(Stage::Place { rally: 7, stage: 1 })
        );
        drive.course = CourseRef::RallyStage {
            rally: "pack:loop".into(),
            stage: 2,
        };
        assert!(
            launch_of(&drive, &registry)
                .unwrap_err()
                .contains("shows 1")
        );
    }

    #[test]
    fn each_players_gearbox_and_set_up_are_the_launchs_and_the_races() {
        let registry = registry();
        let mut two = spec();
        two.players = vec![two.players[0].clone(); 2];
        two.players[0].gearbox = Some(Gearbox::Automatic);
        two.players[1].setup = vec![(1, 2), (4, 60)];
        let (launch, setup) = launch_of(&two, &registry).unwrap();
        // The car choice counts its gearboxes from 1.
        assert_eq!(
            launch.gearboxes,
            [Some(Choice::Number(3)), None, None, None]
        );
        assert_eq!(launch.tune, Tune::default());
        assert!(!setup.cars[0].setup.is_given());
        assert_eq!(
            setup.cars[1].setup.0,
            [None, Some(2), None, None, Some(60), None]
        );
        // A gearbox is a choice of the menus: the race is the game's own. A set-up is the
        // menus' in a time trial alone.
        let mut geared = spec();
        geared.players[0].gearbox = Some(Gearbox::Manual);
        let (launch, setup) = launch_of(&geared, &registry).unwrap();
        assert_eq!(launch.gearboxes[0], Some(Choice::Number(1)));
        assert!(setup.is_plain());
        let mut tuned = spec();
        tuned.players[0].setup = vec![(1, 2)];
        assert!(!launch_of(&tuned, &registry).unwrap().1.is_plain());
        tuned.mode = Mode::TimeTrial;
        assert!(launch_of(&tuned, &registry).unwrap().1.is_plain());
    }

    #[test]
    fn a_look_and_a_fall_are_the_races_own_and_put_it_out_of_the_records() {
        let registry = registry();
        let mut asked = spec();
        asked.environment = Environment {
            look: Some(Look::OfStage(45)),
            fall: Some(Fall::new(FallKind::Snow, 180)),
        };
        let (_, setup) = launch_of(&asked, &registry).unwrap();
        assert_eq!(setup.conditions.look, Some(Look::OfStage(45)));
        assert_eq!(
            setup.conditions.fall,
            Some(FallRecord {
                kind: FallKind::Snow,
                amount: 180
            })
        );
        assert!(!setup.is_plain());
        // A file's look is taken as named; the game reads it when the race is asked for.
        asked.environment.look = Some(Look::File("programs/dusk.look".into()));
        let (_, setup) = launch_of(&asked, &registry).unwrap();
        assert_eq!(
            setup.conditions.look,
            Some(Look::File("programs/dusk.look".into()))
        );
        // A look of a mod's stage is the stage's number among the mods'; one past them is not there.
        asked.environment.look = Some(Look::OfStage(crate::content::registry::MOD_STAGE_FIRST));
        let why = launch_of(&asked, &registry).unwrap_err();
        assert!(why.contains("whose look the race asks for"), "{why}");
        // The arcade takes them too.
        let mut arcade = spec();
        arcade.mode = Mode::Arcade;
        arcade.course = CourseRef::ArcadeLevel(1);
        arcade.environment.fall = Some(Fall::new(FallKind::Rain, 0));
        let (_, setup) = launch_of(&arcade, &registry).unwrap();
        assert!(setup.conditions.is_given() && !setup.is_plain());
        // None: the stage's own, a plain race.
        let (_, setup) = launch_of(&spec(), &registry).unwrap();
        assert!(!setup.conditions.is_given() && setup.is_plain());
    }

    #[test]
    fn a_start_state_modifiers_and_opponents_make_the_setup_and_a_bad_one_is_refused() {
        let registry = registry();
        let mut full = spec();
        full.players[0].car = id_of_car(&registry, 5);
        full.players[0].modifiers.power = 1100;
        full.players[0].start_state = Some(StartState {
            damage: vec![],
            tyre_wear: Some([10, 20, 30, 40]),
        });
        full.opponents = Some(Opponents {
            cars: vec![id_of_car(&registry, 2), id_of_car(&registry, 9)],
            skill: 70,
        });
        let (_, setup) = launch_of(&full, &registry).unwrap();
        assert!(!setup.is_plain());
        assert_eq!(setup.cars[0].boosts.power, 1100);
        assert_eq!(setup.cars[0].start.len(), 5);
        assert_eq!(setup.field.as_ref().unwrap().cars, [2, 9]);
        assert_eq!(setup.play_record(None).boosts.len(), 1);
        // Each part alone makes the race another one.
        for change in [
            |s: &mut StartSpec| s.players[0].modifiers.grip = 900,
            |s: &mut StartSpec| {
                s.players[0].start_state = Some(StartState {
                    damage: vec![],
                    tyre_wear: Some([1, 0, 0, 0]),
                });
            },
            |s: &mut StartSpec| {
                s.opponents = Some(Opponents {
                    cars: vec!["game:1".into()],
                    skill: 0,
                });
            },
        ] {
            let mut one = spec();
            one.players[0].car = id_of_car(&registry, 5);
            change(&mut one);
            assert!(!launch_of(&one, &registry).unwrap().1.is_plain());
        }
        // A modifier is any figure the interface carries: a car with none of its brakes, or many
        // times them, starts.
        for brakes in [0, 2000, u16::MAX] {
            let mut wild = full.clone();
            wild.players[0].modifiers.brakes = brakes;
            assert_eq!(
                launch_of(&wild, &registry).unwrap().1.cars[0].boosts.brakes,
                brakes
            );
        }
        // A durability alone makes the race another one, kept in its replay's record.
        let mut durable = spec();
        durable.players[0].car = id_of_car(&registry, 5);
        durable.players[0].modifiers.durability = 900;
        let (_, setup) = launch_of(&durable, &registry).unwrap();
        assert_eq!(setup.cars[0].boosts.durability, 900);
        assert!(!setup.is_plain() && setup.play_record(None).changes_play());
        // A car that stands nothing is refused, named by player and by what.
        let mut bad = full.clone();
        bad.players[0].modifiers.durability = 0;
        let why = launch_of(&bad, &registry).unwrap_err();
        assert!(
            why.contains("player 1") && why.contains("durability modifier of 0"),
            "{why}"
        );
        let mut bad = full.clone();
        bad.players[0].start_state = Some(StartState {
            damage: vec![101; 51],
            tyre_wear: None,
        });
        assert!(launch_of(&bad, &registry).unwrap_err().contains("0 to 100"));
        let mut bad = full;
        bad.opponents.as_mut().unwrap().skill = 101;
        assert!(launch_of(&bad, &registry).unwrap_err().contains("skill"));
    }

    fn arcade_spec(level: u32) -> StartSpec {
        let mut s = spec();
        s.mode = Mode::Arcade;
        s.course = CourseRef::ArcadeLevel(level);
        s
    }

    #[test]
    fn an_arcade_level_is_the_launch_of_that_level_with_the_car_named() {
        let registry = registry();
        let mut spec = arcade_spec(3);
        spec.players[0].car = id_of_car(&registry, 7);
        let (launch, setup) = launch_of(&spec, &registry).unwrap();
        assert_eq!(launch.mode, LaunchMode::Arcade);
        assert_eq!((launch.level, launch.stage), (Some(3), None));
        assert_eq!(launch.players, 1);
        assert_eq!(launch.then, Then::Page);
        assert_eq!(launch.cars[0], Some(Choice::Name("Car 7".into())));
        assert!(setup.is_plain());
        // The level's own key is allowed, and the last level a mod can make.
        spec.records_key = "arcade:3".into();
        assert!(launch_of(&spec, &registry).is_ok());
        let last = arcade_spec(LAUNCH_LEVELS);
        assert!(launch_of(&last, &registry).is_ok());
    }

    #[test]
    fn an_arcade_description_that_sets_what_the_arcade_fixes_is_refused_with_its_reason() {
        let registry = registry();
        let refuses = |change: &dyn Fn(&mut StartSpec), word: &str| {
            let mut s = arcade_spec(2);
            change(&mut s);
            let why = launch_of(&s, &registry).unwrap_err();
            assert!(why.contains(word), "{why}");
        };
        refuses(&|s| s.course = CourseRef::ArcadeLevel(0), "not 1 to");
        refuses(
            &|s| s.course = CourseRef::ArcadeLevel(LAUNCH_LEVELS + 1),
            "not 1 to",
        );
        refuses(
            &|s| s.course = CourseRef::Rally("game:1".into()),
            "arcade level",
        );
        refuses(&|s| s.players = vec![s.players[0].clone(); 2], "1");
        refuses(&|s| s.players.clear(), "0 players");
        refuses(&|s| s.records_key = "game:2".into(), "arcade level's own");
        refuses(
            &|s| {
                s.opponents = Some(Opponents {
                    cars: vec!["game:1".into()],
                    skill: 10,
                });
            },
            "own field",
        );
        refuses(
            &|s| s.environment.look = Some(Look::OfStage(7)),
            "not there",
        );
        refuses(&|s| s.players[0].setup = vec![(1, 5)], "no set-up");
        refuses(&|s| s.players[0].car = "nobody:nothing".into(), "not there");
        // Another mode takes no arcade level.
        let mut other = spec();
        other.course = CourseRef::ArcadeLevel(2);
        assert!(launch_of(&other, &registry).is_err());
    }

    #[test]
    fn a_series_takes_one_to_four_players_in_turn_each_in_a_car_of_its_classes() {
        use rc2k_program::action::{Leg, Series, SeriesRally, StageRef};
        let registry = registry();
        let mut rally = SeriesRally::new("Forest");
        rally.legs.push(Leg::Stage(StageRef::new(41, false)));
        let mut series = spec();
        series.course = CourseRef::Series(Box::new(Series::new(vec![rally])));
        series.players[0].car = id_of_car(&registry, 5);
        let (launch, setup) = launch_of(&series, &registry).unwrap();
        assert_eq!(launch.mode, LaunchMode::Championship);
        assert_eq!((launch.players, launch.in_turn), (1, true));
        assert!(setup.series.is_some());
        let mut four = series.clone();
        four.players = vec![series.players[0].clone(); 4];
        four.players[3].car = id_of_car(&registry, 9);
        let (launch, _) = launch_of(&four, &registry).unwrap();
        assert_eq!((launch.players, launch.in_turn), (4, true));
        assert_eq!(launch.cars[3], Some(Choice::Name("Car 9".into())));
        let mut five = four.clone();
        five.players.push(four.players[0].clone());
        assert!(
            launch_of(&five, &registry)
                .unwrap_err()
                .contains("5 players")
        );
        // Every player's car is of a class the series races (the test's cars are all class1).
        let mut classes = four.clone();
        if let CourseRef::Series(series) = &mut classes.course {
            series.classes = vec![0, 2];
        }
        classes.players.truncate(2);
        assert!(
            launch_of(&classes, &registry)
                .unwrap_err()
                .contains("class1")
        );
    }

    #[test]
    fn a_series_on_one_split_screen_takes_two_to_four_players_racing_together() {
        use rc2k_program::action::{Leg, Series, SeriesRally, StageRef};
        let registry = registry();
        let mut rally = SeriesRally::new("Forest");
        rally.legs.push(Leg::Stage(StageRef::new(41, false)));
        let mut series = Series::new(vec![rally]);
        series.split_screen = true;
        let mut split = spec();
        split.course = CourseRef::Series(Box::new(series));
        split.players[0].car = id_of_car(&registry, 5);
        // One player cannot share a split screen.
        assert!(
            launch_of(&split, &registry)
                .unwrap_err()
                .contains("split screen")
        );
        for n in 2..=4 {
            let mut many = split.clone();
            many.players = vec![split.players[0].clone(); n];
            let (launch, setup) = launch_of(&many, &registry).unwrap();
            assert_eq!(
                (launch.mode, launch.players, launch.in_turn),
                (LaunchMode::Championship, n as u32, false)
            );
            assert!(setup.series.is_some_and(|plan| plan.split_screen));
        }
    }
}
