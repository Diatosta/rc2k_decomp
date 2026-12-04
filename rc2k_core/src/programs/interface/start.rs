//! A race a program asks for (`Action::StartRace`), turned into the launch the game's own menus
//! run (`menu::launch`), after every id and number in it is looked up again against the game's
//! content now. What the engine cannot apply yet is refused with its reason, never left out: a
//! race that starts is the race the program described.

use crate::content::registry::Registry;
use crate::menu::launch::{Choice, Launch, MOST_PLAYERS, Mode as LaunchMode, Stage, Then, Tune};
use rc2k_program::action::{CourseRef, Environment, Mode, Modifiers, Rules, StartSpec};

/// The most players a race started by a spec has (the single rally's split screen).
fn most_players(mode: Mode) -> u32 {
    match mode {
        Mode::SingleRally => MOST_PLAYERS,
        Mode::TimeTrial => 2,
        Mode::Arcade => 1,
    }
}

/// The launch that starts `spec`. Refused, in words: an id the game has not, a mode the course may
/// not be raced in, more players than the mode has, and every part of the description the engine
/// does not apply yet (the course as a stage or a list of stages or a source, the cars' set-up,
/// modifiers and start state, the conditions, the opponents, the rules).
pub fn launch_of(spec: &StartSpec, registry: &Registry) -> Result<Launch, String> {
    let mode = match spec.mode {
        Mode::SingleRally => LaunchMode::Single,
        Mode::TimeTrial => LaunchMode::TimeTrial,
        Mode::Arcade => {
            return Err("the arcade is started from its levels, not by a description".into());
        }
    };
    let CourseRef::Rally(id) = &spec.course else {
        return Err("only a rally can be started by its id so far (not a stage, a list of stages or a course source)".into());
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
    let place = registry
        .rallies()
        .iter()
        .position(|r| r.id == *id)
        .map(|n| n as u32 + 1)
        .ok_or("the rally has no place in the stage choice")?;
    if !spec.records_key.is_empty() && spec.records_key != rally.records_key {
        return Err(format!(
            "the records key {:?} is not the rally's own ({:?})",
            spec.records_key, rally.records_key
        ));
    }
    let players = spec.players.len() as u32;
    if players == 0 || players > most_players(spec.mode) {
        return Err(format!(
            "{players} players: the mode has 1 to {}",
            most_players(spec.mode)
        ));
    }
    let mut cars: [Option<Choice>; MOST_PLAYERS as usize] = Default::default();
    for (n, player) in spec.players.iter().enumerate() {
        if !player.car.is_empty() {
            let car = registry
                .car(&player.car)
                .ok_or_else(|| format!("the car {:?} is not there", player.car))?;
            cars[n] = Some(Choice::Name(car.record.name.clone()));
        }
        if !player.setup.is_empty() {
            return Err("a car's set-up is not applied yet".into());
        }
        if player.modifiers != Modifiers::NEUTRAL {
            return Err("a car's modifiers are not applied yet".into());
        }
        if player.start_state.is_some() {
            return Err("a car's start state is not applied yet".into());
        }
    }
    if spec.environment != Environment::default() {
        return Err("the weather, time of day, surface and laps are not applied yet".into());
    }
    if spec.opponents.is_some() {
        return Err("the opponents are not applied yet".into());
    }
    if spec.rules != Rules::default() {
        return Err("the rules are not applied yet".into());
    }
    Ok(Launch {
        mode,
        stage: Some(Stage::Place {
            rally: place,
            stage: 1,
        }),
        level: None,
        tune: Tune::default(),
        stage_set: None,
        cars,
        gearbox: None,
        players,
        seed: None,
        then: Then::Menus,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::registry::{GameCar, GameContent, GameStage, ModRows};
    use rc2k_program::action::{Opponents, PlayerSpec, StartState};

    fn registry() -> Registry {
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
        Registry::build(&game, &ModRows::default()).unwrap()
    }

    fn spec() -> StartSpec {
        StartSpec {
            mode: Mode::SingleRally,
            course: CourseRef::Rally("game:2".into()),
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
    fn a_plain_description_is_the_launch_of_that_rally_and_car() {
        let registry = registry();
        let mut spec = spec();
        spec.players[0].car = id_of_car(&registry, 5);
        let launch = launch_of(&spec, &registry).unwrap();
        assert_eq!(launch.mode, LaunchMode::Single);
        assert_eq!(launch.stage, Some(Stage::Place { rally: 3, stage: 1 }));
        assert_eq!(launch.players, 1);
        assert_eq!(launch.cars[0], Some(Choice::Name("Car 5".into())));
        assert_eq!(launch.cars[1], None);
        assert_eq!(launch.then, Then::Menus);
        // No car named: the player's own.
        spec.players[0].car.clear();
        assert_eq!(launch_of(&spec, &registry).unwrap().cars[0], None);
        // Its own records key is allowed.
        spec.records_key = "game:2".into();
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
                "opponents",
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
        for change in [
            |p: &mut PlayerSpec| p.setup.push((1, 2)),
            |p: &mut PlayerSpec| p.modifiers.power = 1100,
            |p: &mut PlayerSpec| {
                p.start_state = Some(StartState {
                    damage: vec![],
                    tyre_wear: None,
                });
            },
        ] {
            let mut with = ok(spec());
            change(&mut with.players[0]);
            assert!(
                launch_of(&with, &registry)
                    .unwrap_err()
                    .contains("not applied")
            );
        }
    }
}
