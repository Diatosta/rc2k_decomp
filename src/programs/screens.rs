//! A game screen a program shows (`ShowScreen`): what it names is read now (a picture of the mod's
//! or of the game's, a ring's objects, a stage choice's rallies, a stage page's stages, a results
//! table's, a result page's, the players' results', the best times' or the best scores' cars;
//! whether the last race driven is the program's, for a review), the game's own screen runs with
//! it (`menu::program_screen`), and the program is
//! told how the player closed it (`screen.closed`); what it answers to that is run as the answer
//! to any pick.
//!
//! A screen is never shown while a network game is set up or a race is driven: the player is told
//! why, and the program goes on without being called back.

use super::interface::{CallResult, EventCall};
use super::menus::{Picked, context};
use crate::errors::Refused;
use crate::menu::program_screen::{
    BestScoresOffer, BestTimesOffer, PageStage, PlayerResultOffer, PlayersOffer, ResultsOffer,
    ReviewOffer, Shown, StageOffer, StagePageOffer,
};
use crate::owners::Owners;
use rc2k_core::menu::places::{Origin, Row, entry_id};
use rc2k_core::menu::program_choices::{ChoiceRally, choice_sub};
use rc2k_core::programs::interface::reply::Decoded;
use rc2k_core::programs::interface::screen::answer;
use rc2k_program::event::Event;
use rc2k_program::registration::Param;
use rc2k_program::screen::{GameScreen, RingScreen, ScreenClosedIn, ScreenSpec};

fn log(text: &str) {
    crate::program_log::log(&format!("mods: screens: {text}"));
}

/// Why no screen can be shown now, if none can.
fn not_now(o: Owners<'static>) -> Option<&'static str> {
    if o.net.link.has_transport() {
        Some("a game screen is not shown while a network game is set up")
    } else if o.race.course.in_race() {
        Some("a game screen is not shown while a race is driven")
    } else {
        None
    }
}

/// The game's side of the spec: the screen with what it shows, read; or why it cannot be shown.
fn shown_of(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    screen: &GameScreen,
) -> Result<(String, Shown), String> {
    match screen {
        GameScreen::Question(question) => Ok((
            question.title.clone(),
            Shown::Question {
                text: question.text.clone(),
            },
        )),
        GameScreen::Picture(picture) => {
            crate::menu::page_pictures::read(mod_id, &picture.picture)?;
            let read = crate::menu::page_pictures::kept(mod_id, &picture.picture)
                .ok_or_else(|| "its picture was not kept".to_owned())?;
            let speech = picture
                .speech
                .as_deref()
                .map(|file| super::speech::key_of(mod_id, file))
                .transpose()?;
            Ok((
                picture.title.clone(),
                Shown::Picture {
                    picture: read,
                    speech,
                },
            ))
        }
        GameScreen::Players(players) => Ok((
            players.title.clone(),
            Shown::Players {
                fewest: players.fewest,
                most: players.most,
                split: players.split_screen,
            },
        )),
        GameScreen::Ring(ring) => {
            let rows = ring_rows(mod_id, mod_name, ring);
            let models = crate::menu::ring_models::keep();
            if let Some(why) = super::menus::ring_problem(o, &rows) {
                crate::menu::ring_models::put_back_checks(&models);
                return Err(why);
            }
            Ok((
                ring.title.clone(),
                Shown::Ring {
                    rows,
                    start: ring.start as usize,
                    models,
                },
            ))
        }
        GameScreen::ChooseStage(choice) => {
            let registry = super::content::registry(o)?;
            let rallies = choice
                .rallies
                .iter()
                .map(|id| {
                    registry
                        .choice_rally(id, rc2k_program::action::Mode::SingleRally)
                        .map(|(at, stages)| ChoiceRally { at, stages })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((
                choice.title.clone(),
                Shown::Stage(StageOffer {
                    rallies,
                    backwards: choice.backwards,
                }),
            ))
        }
        GameScreen::StageDetails(page) => {
            let registry = super::content::registry(o)?;
            let stages = page
                .stages
                .iter()
                .map(|stage| {
                    registry
                        .stage_place(*stage, rc2k_program::action::Mode::SingleRally)
                        .map(|place| PageStage {
                            group: place.set,
                            sub: choice_sub(place.rally, place.set),
                            number: place.stage,
                        })
                        .ok_or_else(|| {
                            format!(
                                "the stage {} is not one the stage choice offers",
                                stage.place
                            )
                        })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((
                page.title.clone(),
                Shown::StagePage(StagePageOffer {
                    stages,
                    heading: page.heading.clone(),
                    start: page.start,
                    weather: page.weather.clone(),
                    note: page.note.clone(),
                    records: page.records,
                }),
            ))
        }
        GameScreen::Itinerary(itinerary) => {
            Ok((itinerary.title.clone(), Shown::Itinerary(itinerary.clone())))
        }
        GameScreen::Results(table) => {
            let cars = table
                .rows
                .iter()
                .map(|row| {
                    super::game_tables::car_number(o, &row.car)
                        .map(crate::gfx::results_glyphs::row_car)
                        .ok_or_else(|| {
                            format!("the car {} of its results is not in force", row.car)
                        })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((
                table.title.clone(),
                Shown::Results(ResultsOffer {
                    table: table.clone(),
                    cars,
                }),
            ))
        }
        GameScreen::PlayerResult(result) => {
            let car = super::game_tables::car_number(o, &result.car)
                .map(crate::gfx::results_glyphs::row_car)
                .ok_or_else(|| {
                    format!("the car {} of its result page is not in force", result.car)
                })?;
            Ok((
                result.title.clone(),
                Shown::PlayerResult(PlayerResultOffer {
                    result: result.clone(),
                    car,
                }),
            ))
        }
        GameScreen::PlayersResults(table) => {
            let cars = table
                .rows
                .iter()
                .map(|row| {
                    super::game_tables::car_number(o, &row.car)
                        .map(crate::gfx::results_glyphs::row_car)
                        .ok_or_else(|| {
                            format!(
                                "the car {} of its players' results is not in force",
                                row.car
                            )
                        })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((
                table.title.clone(),
                Shown::PlayersResults(PlayersOffer {
                    table: table.clone(),
                    cars,
                }),
            ))
        }
        GameScreen::BestTimes(table) => {
            let cars = table
                .rows
                .iter()
                .map(|row| {
                    super::game_tables::car_number(o, &row.car)
                        .map(crate::gfx::results_glyphs::row_car)
                        .ok_or_else(|| {
                            format!("the car {} of its best times is not in force", row.car)
                        })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((
                table.title.clone(),
                Shown::BestTimes(BestTimesOffer {
                    table: table.clone(),
                    cars,
                }),
            ))
        }
        GameScreen::BestScores(table) => {
            let cars = table
                .rows
                .iter()
                .map(|row| {
                    super::game_tables::car_number(o, &row.car)
                        .map(crate::gfx::results_glyphs::row_car)
                        .ok_or_else(|| {
                            format!("the car {} of its best scores is not in force", row.car)
                        })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((
                table.title.clone(),
                Shown::BestScores(BestScoresOffer {
                    table: table.clone(),
                    cars,
                }),
            ))
        }
        GameScreen::Banner(banner) => Ok((
            banner.title.clone(),
            Shown::Banner {
                text: banner.text.clone(),
                second_line: banner.second_line.clone(),
            },
        )),
        GameScreen::Review(review) => {
            // A text key's words may be longer than the program's own may be: they are cut.
            let cut = |words: &str| {
                words
                    .chars()
                    .take(rc2k_program::limits::MAX_REVIEW_ITEM_CHARS)
                    .collect::<String>()
            };
            Ok((
                review.title.clone(),
                Shown::Review(ReviewOffer {
                    next: review.next.as_deref().map(cut),
                    leave: cut(&review.leave),
                    // The replay items act on the last race only when this program started it.
                    own_race: super::race_setup::last_race_owner().as_deref() == Some(mod_id),
                }),
            ))
        }
        // A screen of a later version of the API than this game's.
        #[allow(unreachable_patterns, reason = "the list is closed for the game")]
        _ => Err("a screen this game does not know".to_owned()),
    }
}

/// The items of a program's ring as rows of the rally modes menu, each the program's own.
fn ring_rows(mod_id: &str, mod_name: &str, ring: &RingScreen) -> Vec<Row> {
    ring.items
        .iter()
        .enumerate()
        .map(|(n, item)| {
            let key = format!("ring.{n}");
            Row {
                id: entry_id(mod_id, &key),
                label: item.label.clone(),
                origin: Origin::Mod {
                    mod_id: mod_id.to_owned(),
                    mod_name: mod_name.to_owned(),
                    key,
                },
                enabled: true,
                locked: item.locked.clone(),
                object: item.object.clone(),
                saved: None,
            }
        })
        .collect()
}

/// The name of a screen, for the log.
fn name(screen: &GameScreen) -> &'static str {
    match screen {
        GameScreen::Question(_) => "question",
        GameScreen::Picture(_) => "picture",
        GameScreen::Players(_) => "players",
        GameScreen::Ring(_) => "ring",
        GameScreen::ChooseStage(_) => "stage choice",
        GameScreen::StageDetails(_) => "stage page",
        GameScreen::Itinerary(_) => "itinerary",
        GameScreen::Results(_) => "results",
        GameScreen::PlayerResult(_) => "result page",
        GameScreen::Banner(_) => "banner",
        GameScreen::PlayersResults(_) => "players' results",
        GameScreen::BestTimes(_) => "best times",
        GameScreen::BestScores(_) => "best scores",
        GameScreen::Review(_) => "review",
        #[allow(unreachable_patterns, reason = "the list is closed for the game")]
        _ => "unknown",
    }
}

/// Runs the screen the mod's program asked for and what the program answers to its closing.
pub(super) fn run(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    spec: &ScreenSpec,
) -> Result<Picked, Refused> {
    if let Some(why) = not_now(o) {
        log(&format!("{mod_id}: not shown: {why}"));
        crate::notices::notice(&format!("{mod_name}: {why}"));
        return Ok(Picked::Done);
    }
    let (title, shown) = match shown_of(o, mod_id, mod_name, &spec.screen) {
        Ok(found) => found,
        Err(why) => {
            let why = format!("asked for a game screen the game cannot show: {why}");
            log(&format!("{mod_id}: {why}"));
            super::session::refuse(mod_id, &why);
            return Ok(Picked::Done);
        }
    };
    log(&format!(
        "{mod_id}: shows the {} screen ({})",
        name(&spec.screen),
        spec.token
    ));
    let left = crate::menu::program_screen::show(o, mod_name, &title, shown)?;
    let answer = answer(&spec.screen, left.by_escape, left.said_yes, left.taken);
    log(&format!(
        "{mod_id}: the {} screen ({}) closed with {answer:?}",
        name(&spec.screen),
        spec.token
    ));
    let Ok(input) = ScreenClosedIn::new(spec.token, answer).block() else {
        return Ok(Picked::Done);
    };
    let result = super::session::call(
        o,
        mod_id,
        &EventCall {
            event: Event::ScreenClosed,
            param: Param::None,
            input: &input,
            context: context(),
        },
    );
    match result {
        CallResult::Reply(Decoded::Action(action)) => {
            super::menus::run(o, mod_id, mod_name, action)
        }
        other => {
            if matches!(other, CallResult::NoHandler) {
                let why = "showed a game screen but registered no screen.closed handler";
                log(&format!("{mod_id}: {why}"));
                super::session::refuse(mod_id, why);
            }
            Ok(Picked::Done)
        }
    }
}
