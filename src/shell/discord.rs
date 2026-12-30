//! The Discord status from the game's state: read at the end of each frame into a small key,
//! and only when the key changed made into a status and handed to `platform::discord`.
//!
//! - Racing: `Course::in_race`. The event: a network race (`race_slot`), a replay being played
//!   (`replay_mode` 2), the arcade (race kind 2, its level from `Arcade`), else by the event's
//!   kind (`event_kind`: the time trial's one, two, three and four players, a championship's,
//!   the single rally's one player and in turn) and, for the races of a split screen, its type
//!   (`event_type`).
//! - The stage: of a course a mod's program builds, its rally's and its drive's names; a mod's
//!   stage, the name its file gives; else the track entry whose stage number is the race's
//!   (`stage_number`), its name's text number in English.
//! - The car: the first player's car number's: a car a mod adds, the name its file gives; else its
//!   description's name's text number in English (left out in a network race and a replay, which do
//!   not run on the player's own choice).

use crate::owners::Owners;
use rc2k_core::discord::{Car, Event, Situation, activity, car_name, course_name, stage_name};
use rc2k_core::menu::event::{EventKind, EventType};
use rc2k_core::menu::flow::RaceKind;
use std::sync::Mutex;

/// What the status is made from.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    racing: bool,
    replay: bool,
    /// The players of a network race, none outside one.
    network: Option<u32>,
    run_kind: u32,
    event_type: EventType,
    event_kind: EventKind,
    stage: u32,
    /// How often a mod's stage and a program's course were chosen: two of them may be made from one
    /// stage of the game's and have its number.
    choices: [u32; 2],
    /// The first player's car number, none without a player.
    car: Option<u32>,
    level: u32,
}

/// The key last seen and the second its race began.
static LAST: Mutex<Option<(Key, u64)>> = Mutex::new(None);

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn key_of(o: Owners<'static>) -> Key {
    let race = o.race;
    if !race.course.in_race() {
        return Key {
            racing: false,
            replay: false,
            network: None,
            run_kind: 0,
            event_type: EventType::SingleRally,
            event_kind: EventKind::SingleRallyOne,
            stage: 0,
            choices: [0; 2],
            car: None,
            level: 0,
        };
    }
    let event = o.menus.screens.event.read();
    Key {
        racing: true,
        replay: race.course.replay_mode() == 2,
        network: o
            .net
            .race_slot
            .is_on()
            .then(|| o.net.race_slot.players().max(1)),
        run_kind: race.shared.vars().run_kind,
        event_type: event.event_type,
        event_kind: event.event_kind,
        stage: race.shared.vars().stage_number,
        choices: [
            crate::mods::stage_redirect::changes(),
            crate::race::program_course::changes(),
        ],
        car: crate::game_data::player::player(&o.data.slots, 0).map(|p| p.get().car_number),
        level: o.menus.play.arcade.read().level,
    }
}

fn event_of(key: &Key) -> Event {
    if let Some(players) = key.network {
        return Event::Network { players };
    }
    if key.replay {
        return Event::Replay;
    }
    if key.run_kind == RaceKind::Arcade.word() {
        return Event::Arcade {
            level: key.level + 1,
        };
    }
    let by_type = || match key.event_type {
        EventType::TimeTrial => Event::TimeTrial,
        EventType::Championship => Event::Championship,
        EventType::A8Championship => Event::A8Championship,
        EventType::SingleRally => Event::SingleRally,
    };
    match key.event_kind {
        EventKind::TimeTrialOne
        | EventKind::TimeTrialTwo
        | EventKind::TimeTrialThree
        | EventKind::TimeTrialFour => Event::TimeTrial,
        kind if kind.is_championship() && key.event_type == EventType::A8Championship => {
            Event::A8Championship
        }
        kind if kind.is_championship() => Event::Championship,
        EventKind::SingleRallyOne | EventKind::SingleRallyInTurn => Event::SingleRally,
        _ => by_type(),
    }
}

/// The name of the stage raced on, when it is known. A mod's stage and a course a program builds
/// have the number of the game's stage they are made from: that one's name is not theirs.
fn stage_of(o: Owners<'static>, number: u32) -> Option<String> {
    if let Some((id, drive)) = crate::race::program_course::rally_id() {
        let id: rc2k_core::mods::id::ContentId = id.parse().ok()?;
        let rallies = crate::mods::rallies();
        let rally = &rallies.iter().find(|r| r.id == id)?.rally;
        let drive = rally.drives.get(drive).and_then(|d| d.name.as_deref());
        return Some(course_name(&rally.name, drive));
    }
    if let Some(stage) = crate::mods::stage_redirect::current() {
        return Some(stage.def.name);
    }
    o.system
        .records()
        .stage_tables()
        .trak_pak
        .tracks
        .iter()
        .find(|track| track.stage == number)
        .and_then(|track| stage_name(track.name))
        .map(str::to_owned)
}

/// The car numbered `number`, when it is known.
fn car_of(o: Owners<'static>, number: u32) -> Option<Car> {
    if let Some(added) = crate::race::active_cars::active().added_car(number) {
        return Some(Car::of_a_mod(&added.car.name));
    }
    o.data
        .cars
        .table
        .read()
        .descriptions
        .iter()
        .find(|d| d.car == number)
        .and_then(|d| car_name(d.name))
        .map(Car::of_the_game)
}

fn situation_of(o: Owners<'static>, key: &Key) -> Situation {
    if !key.racing {
        return Situation::Menus;
    }
    let car = key
        .car
        .filter(|_| key.network.is_none() && !key.replay)
        .and_then(|number| car_of(o, number));
    Situation::Racing {
        event: event_of(key),
        car,
        stage: stage_of(o, key.stage),
    }
}

/// A run with no window the player sees (the checks' copies, `SDL_VIDEODRIVER=offscreen`) or the
/// child that renders a replay to a video or draws a car's picture: it leaves the player's Discord status alone.
fn unseen_run() -> bool {
    static UNSEEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *UNSEEN.get_or_init(|| {
        std::env::var("SDL_VIDEODRIVER")
            .is_ok_and(|driver| driver.eq_ignore_ascii_case("offscreen"))
    }) || crate::video::active()
        || crate::race::service_picture::active()
}

/// Called at the end of every frame: hands the status over when what it is made from changed.
pub fn tick(o: Owners<'static>) {
    if !crate::platform::discord::wanted() || unseen_run() {
        return;
    }
    let key = key_of(o);
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let start = match *last {
        Some((seen, _)) if seen == key => return,
        // The race's time runs on through what changes inside it (the arcade's next stage
        // starts a new one).
        Some((seen, began))
            if seen.racing
                && key.racing
                && (seen.stage, seen.choices) == (key.stage, key.choices) =>
        {
            began
        }
        _ => now(),
    };
    *last = Some((key, start));
    drop(last);
    let situation = situation_of(o, &key);
    crate::platform::discord::post(Some(activity(&situation, start)));
}
