//! A race a program asks for (`Action::StartRace`), turned into the launch the game's own menus
//! run (`menu::launch`), after every id and number in it is looked up again against the game's
//! content now. What the engine cannot apply yet is refused with its reason, never left out: a
//! race that starts is the race the program described.

use crate::content::registry::Registry;
use crate::menu::launch::{
    Choice, LAUNCH_LEVELS, Launch, MOST_PLAYERS, Mode as LaunchMode, Stage, Then, Tune,
};
use crate::programs::race_setup::{
    CarSetup, RaceSetup, boosts_of, field_of, rally_plan, start_gauges,
};
use rc2k_program::action::{CourseRef, Environment, Mode, Rules, StartSpec};

/// The most players a race started by a spec has (the single rally's split screen).
fn most_players(mode: Mode) -> u32 {
    match mode {
        Mode::SingleRally => MOST_PLAYERS,
        Mode::TimeTrial => 2,
        Mode::Arcade => 1,
    }
}

/// The launch that starts `spec`, and what the race asks of its cars and its field. Refused, in
/// words: an id the game has not, a mode the course may not be raced in, more players than the
/// mode has, a modifier, a start state or a field outside the game's limits (`race_setup`), and
/// every part of the description the engine does not apply yet (the course as a stage or a list
/// of stages or a source, the cars' set-up, the conditions, the rules).
pub fn launch_of(spec: &StartSpec, registry: &Registry) -> Result<(Launch, RaceSetup), String> {
    let mode = match spec.mode {
        Mode::SingleRally => LaunchMode::Single,
        Mode::TimeTrial => LaunchMode::TimeTrial,
        Mode::Arcade => return arcade_launch(spec, registry),
    };
    let (id, wanted_stage) = match &spec.course {
        CourseRef::Rally(id) => (id, None),
        CourseRef::RallyStage { rally, stage } => (rally, Some(*stage)),
        _ => {
            return Err("only a rally or one of its stages can be started by its id so far (not a stage by its course, a list of stages or a course source)".into());
        }
    };
    let rally = registry
        .rally(id)
        .ok_or_else(|| format!("the rally {id:?} is not there"))?;
    if rally.playable_in & spec.mode.bit() == 0 {
        return Err(format!(
            "the rally {id:?} cannot be raced in that mode ({})",
            registry.mode(spec.mode).map_or("?", |m| m.name.as_str())
        ));
    }
    let index = registry
        .rallies()
        .iter()
        .position(|r| r.id == *id)
        .ok_or("the rally has no place in the stage choice")?;
    let place = index as u32 + 1;
    let plan = match wanted_stage {
        None => {
            if spec.mode != Mode::SingleRally {
                return Err("a whole rally is run in the rally mode only".into());
            }
            if spec.opponents.is_none() {
                return Err("a whole rally needs its field of opponents".into());
            }
            Some(rally_plan(index, rally.stages.len()).ok_or_else(|| {
                format!(
                    "the rally {id:?} has {} stages: a whole rally has one to six",
                    rally.stages.len()
                )
            })?)
        }
        Some(stage) => {
            if stage as usize > rally.stages.len() {
                return Err(format!(
                    "the stage {stage} of the rally {id:?}, which has {} stages",
                    rally.stages.len()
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
    let players = spec.players.len() as u32;
    if plan.is_some() && players != 1 {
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
    let (cars, setups) = players_of(spec, registry)?;
    if spec.environment != Environment::default() {
        return Err("the weather, time of day, surface and laps are not applied yet".into());
    }
    let field = spec
        .opponents
        .as_ref()
        .map(|o| field_of(o, |id| registry.cars().iter().position(|c| c.id == id)))
        .transpose()?;
    if spec.rules != Rules::default() {
        return Err("the rules are not applied yet".into());
    }
    let launch = Launch {
        // A whole rally is the championship's flow on one section; its stage is the record's.
        mode: if plan.is_some() {
            LaunchMode::Championship
        } else {
            mode
        },
        stage: plan.is_none().then_some(Stage::Place {
            rally: place,
            stage: wanted_stage.unwrap_or(1),
        }),
        level: None,
        tune: Tune::default(),
        stage_set: None,
        cars,
        gearbox: None,
        players,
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
        },
    ))
}

/// What the players of `spec` choose and ask of their cars: the car each names (by its name, as a
/// race finds a car) and what is done to it. Refused: a car that is not there or cannot be told
/// apart by its name, a set-up (not applied yet), a modifier or a start state outside the limits.
fn players_of(
    spec: &StartSpec,
    registry: &Registry,
) -> Result<([Option<Choice>; MOST_PLAYERS as usize], Vec<CarSetup>), String> {
    let mut cars: [Option<Choice>; MOST_PLAYERS as usize] = Default::default();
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
        if !player.setup.is_empty() {
            return Err("a car's set-up is not applied yet".into());
        }
        let who = |why: String| format!("player {}: {why}", n + 1);
        setups.push(CarSetup {
            boosts: boosts_of(&player.modifiers).map_err(who)?,
            start: match &player.start_state {
                Some(state) => {
                    start_gauges(state).map_err(|why| format!("player {}: {why}", n + 1))?
                }
                None => Vec::new(),
            },
        });
    }
    Ok((cars, setups))
}

/// The records key of an arcade level: the level's number in the level choice's counting.
pub fn arcade_records_key(level: u32) -> String {
    format!("arcade:{level}")
}

/// The launch of a level of the arcade, as its item of the level choice starts it. Whether the
/// level is open is the game's to say when it runs (`menu::launch::arcade_problem`): it depends on
/// what the player has won. Refused: a description that sets what the arcade fixes (a field, the
/// conditions, the rules, a set-up, more than one player).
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
    if spec.environment != Environment::default() {
        return Err("the weather, time of day, surface and laps are not applied yet".into());
    }
    if spec.rules != Rules::default() {
        return Err("the rules are not applied yet".into());
    }
    let (cars, setups) = players_of(spec, registry)?;
    let launch = Launch {
        mode: LaunchMode::Arcade,
        stage: None,
        level: Some(level),
        tune: Tune::default(),
        stage_set: None,
        cars,
        gearbox: None,
        players,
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
    use crate::programs::race_setup::{MOD_SECTION, RallyPlan};
    use rc2k_program::action::{Modifiers, Opponents, PlayerSpec, StartState};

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
                modifiers: Modifiers::NEUTRAL,
                start_state: None,
            }],
            environment: Environment::default(),
            opponents: None,
            rules: Rules::default(),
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
                .contains("6 stages")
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
                    course: CourseRef::Source {
                        handler: 1,
                        args: vec![],
                    },
                    ..ok(spec())
                },
                "only a rally",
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
                        weather: Some(1),
                        ..Environment::default()
                    },
                    ..ok(spec())
                },
                "weather",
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
            (
                StartSpec {
                    rules: Rules {
                        damage_level: Some(1),
                        ..Rules::default()
                    },
                    ..ok(spec())
                },
                "rules",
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
        with.players[0].setup.push((1, 2));
        assert!(
            launch_of(&with, &registry)
                .unwrap_err()
                .contains("not applied")
        );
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
        assert_eq!(setup.play_record().boosts.len(), 1);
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
        // A figure the game has nothing to change for is refused, named by player and by what.
        let mut bad = full.clone();
        bad.players[0].modifiers.mass = 900;
        assert!(launch_of(&bad, &registry).unwrap_err().contains("mass"));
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
        refuses(&|s| s.environment.weather = Some(1), "not applied");
        refuses(&|s| s.rules.difficulty = Some(1), "not applied");
        refuses(&|s| s.players[0].setup = vec![(1, 5)], "set-up");
        refuses(&|s| s.players[0].car = "nobody:nothing".into(), "not there");
        // Another mode takes no arcade level.
        let mut other = spec();
        other.course = CourseRef::ArcadeLevel(2);
        assert!(launch_of(&other, &registry).is_err());
    }
}
