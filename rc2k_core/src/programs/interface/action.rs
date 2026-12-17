//! The answer of an event that takes a verb: one action, checked against what the event allows and
//! against the limits. A race's description (`StartSpec`) is checked field by field here; the game
//! checks it once more, against the mode's allowed set, when it starts the race.

use super::text::{check_id, check_name, check_text};
use super::{open_block, read_record};
use crate::programs::Refusal;
use rc2k_program::action::{Action, CourseRef, Mode, PlayerSpec, StartSpec};
use rc2k_program::event::{Event, Reply};
use rc2k_program::limits::{
    DAMAGE_GAUGES, MAX_ID_BYTES, MAX_INTERFACE_OUTPUT_BYTES, MAX_MESSAGE_CHARS, MAX_OPPONENTS,
    MAX_PLAYERS, MAX_RECORDS_KEY_BYTES, MAX_SETUP_ITEMS, MAX_SKILL, MAX_SOURCE_ARGS_BYTES,
    MAX_STAGE_LIST, MODIFIER_MAX, MODIFIER_MIN,
};
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

/// The highest tyre wear (percent).
const MAX_WEAR: u8 = 100;

/// Checks what a program returned for `event`, which takes a verb. No verb in the output means
/// `Action::Nothing` where the event allows it (a pick must say one). Refused: an event without
/// verbs, a verb the event does not allow, two actions, odd text or values.
pub fn decode_action(bytes: &[u8], event: Event) -> Result<Action, Refusal> {
    let Reply::Action { required } = event.reply() else {
        return Err(Refusal::new(format!(
            "is for {}, which takes no verb",
            event.name()
        )));
    };
    let block = open_block(bytes, MAX_INTERFACE_OUTPUT_BYTES, tag::ACTION_TAGS)?;
    let data = block
        .optional(tag::OUT_ACTION)
        .map_err(super::block_problem)?;
    let Some(data) = data else {
        return if required {
            Err(Refusal::new(format!(
                "has no action, which {} needs",
                event.name()
            )))
        } else {
            Ok(Action::Nothing)
        };
    };
    let action = read_record(tag::OUT_ACTION, data, 1, Action::read)?;
    if !action.verb().allowed(event.rights()) {
        return Err(Refusal::new(format!(
            "asks for {:?}, which {} may not",
            action.verb(),
            event.name()
        )));
    }
    check_action(&action)?;
    Ok(action)
}

fn check_action(action: &Action) -> Result<(), Refusal> {
    match action {
        Action::Nothing | Action::OpenPage(_) | Action::ClosePage | Action::OpenModSettings => {}
        Action::SetSetup { setup, value } => {
            let most = rc2k_program::service::SETUP_MOST.get(usize::from(*setup));
            if most.is_none_or(|most| value > most) {
                return Err(Refusal::new(format!(
                    "sets the setup {setup} to {value}, which is not a setup's value"
                )));
            }
        }
        Action::RepairParts(parts) => {
            if *parts >> rc2k_program::limits::SERVICE_PARTS != 0 {
                return Err(Refusal::new(format!(
                    "repairs the parts {parts:#b}, of which there are {}",
                    rc2k_program::limits::SERVICE_PARTS
                )));
            }
        }
        Action::ShowMessage { text, .. } => {
            check_text("message", text, MAX_MESSAGE_CHARS, true, false)?;
        }
        Action::SetOwnSetting { name, .. } => check_name("a setting name", name)?,
        Action::StartRace(spec) => check_spec(spec)?,
        Action::PickCar(picker) => super::picker::check_picker(picker)?,
        Action::SetGameOption { name, .. } => check_name("a game option's name", name)?,
        Action::CaptureKey { action } => check_name("a key action's name", action)?,
        Action::LoadSlot { slot } => {
            check_slot("loads", *slot, crate::saves::auto_slots::LISTED_SAVEGAMES)?;
        }
        Action::PlayReplay { slot } => {
            check_slot("plays", *slot, crate::saves::auto_slots::LISTED_REPLAYS)?;
        }
        Action::SaveSlot { slot, name, .. } => {
            // The Auto slots hold what the game saved: the player's own are the first hundred.
            check_slot("saves into", *slot, crate::saves::auto_slots::FIRST_LISTED)?;
            check_text(
                "slot name",
                name,
                rc2k_program::limits::MAX_SLOT_NAME_CHARS,
                false,
                false,
            )?;
        }
        Action::OpenEditor { mode, target } => {
            check_id("an editor mode id", mode, MAX_ID_BYTES)?;
            if !is_target_key(target) {
                return Err(Refusal::new(format!(
                    "opens the editor on the target {target:?}, which is not a key of 1 to {} lower-case letters, digits, _ and -",
                    rc2k_program::limits::MAX_EDITOR_TARGET_BYTES
                )));
            }
        }
    }
    Ok(())
}

fn check_slot(what: &str, slot: u32, slots: u32) -> Result<(), Refusal> {
    if slot >= slots {
        return Err(Refusal::new(format!(
            "{what} the slot {slot}, of which the game has {slots}"
        )));
    }
    Ok(())
}

/// Whether `key` can name a target of an editor mode: what its document's file name is made with.
pub fn is_target_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= rc2k_program::limits::MAX_EDITOR_TARGET_BYTES
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Checks a race's description: the counts, the ids, the numbers against the outer bounds. The
/// ranges that depend on the mode (what each weather or rule number is) are the game's to check at
/// the start.
pub fn check_spec(spec: &StartSpec) -> Result<(), Refusal> {
    match &spec.course {
        CourseRef::Rally(id) => check_id("a rally id", id, MAX_ID_BYTES)?,
        CourseRef::RallyStage { rally, stage } => {
            check_id("a rally id", rally, MAX_ID_BYTES)?;
            if *stage == 0 || *stage > MAX_STAGE_LIST as u32 {
                return Err(Refusal::new(format!(
                    "names the stage {stage} of a rally, not 1 to {MAX_STAGE_LIST}"
                )));
            }
        }
        CourseRef::ArcadeLevel(level) => {
            if !(1..=crate::menu::launch::LAUNCH_LEVELS).contains(level) {
                return Err(Refusal::new(format!(
                    "names the arcade level {level}, not 1 to {}",
                    crate::menu::launch::LAUNCH_LEVELS
                )));
            }
        }
        CourseRef::Stage(_) => {}
        CourseRef::Stages(stages) => {
            if stages.is_empty() || stages.len() > MAX_STAGE_LIST {
                return Err(Refusal::new(format!(
                    "lists {} stages, not 1 to {MAX_STAGE_LIST}",
                    stages.len()
                )));
            }
        }
        CourseRef::Source { args, .. } => {
            if args.len() > MAX_SOURCE_ARGS_BYTES {
                return Err(Refusal::new(format!(
                    "gives a course source {} bytes of arguments, more than the {MAX_SOURCE_ARGS_BYTES} allowed",
                    args.len()
                )));
            }
        }
    }
    if (spec.mode == Mode::Arcade) != matches!(spec.course, CourseRef::ArcadeLevel(_)) {
        return Err(Refusal::new(
            "starts the arcade without an arcade level, or an arcade level in another mode",
        ));
    }
    if spec.players.is_empty() || spec.players.len() > MAX_PLAYERS {
        return Err(Refusal::new(format!(
            "starts a race of {} players, not 1 to {MAX_PLAYERS}",
            spec.players.len()
        )));
    }
    for player in &spec.players {
        check_player(player)?;
    }
    if let Some(opponents) = &spec.opponents {
        if opponents.cars.is_empty() || opponents.cars.len() > MAX_OPPONENTS {
            return Err(Refusal::new(format!(
                "starts a race with {} opponents, not 1 to {MAX_OPPONENTS}",
                opponents.cars.len()
            )));
        }
        for car in &opponents.cars {
            check_id("an opponent's car id", car, MAX_ID_BYTES)?;
        }
        if opponents.skill > MAX_SKILL {
            return Err(Refusal::new(format!(
                "gives opponents the skill {}, more than {MAX_SKILL}",
                opponents.skill
            )));
        }
    }
    // No key is the course's own records.
    if spec.records_key.is_empty() {
        return Ok(());
    }
    check_id("a records key", &spec.records_key, MAX_RECORDS_KEY_BYTES)
}

fn check_player(player: &PlayerSpec) -> Result<(), Refusal> {
    // No car is the player's own car.
    if !player.car.is_empty() {
        check_id("a car id", &player.car, MAX_ID_BYTES)?;
    }
    if player.setup.len() > MAX_SETUP_ITEMS {
        return Err(Refusal::new(format!(
            "sets up {} items of a car, more than the {MAX_SETUP_ITEMS} allowed",
            player.setup.len()
        )));
    }
    let mut items = HashSet::new();
    if !player.setup.iter().all(|(item, _)| items.insert(*item)) {
        return Err(Refusal::new("sets up the same item of a car twice"));
    }
    for (name, value) in ["power", "grip", "brakes", "mass", "durability"]
        .into_iter()
        .zip(player.modifiers.all())
    {
        if !(MODIFIER_MIN..=MODIFIER_MAX).contains(&value) {
            return Err(Refusal::new(format!(
                "gives a car a {name} modifier of {value}, not {MODIFIER_MIN} to {MODIFIER_MAX}"
            )));
        }
    }
    if let Some(state) = &player.start_state {
        if !state.damage.is_empty() && state.damage.len() != DAMAGE_GAUGES {
            return Err(Refusal::new(format!(
                "gives a car {} damage gauges, not {DAMAGE_GAUGES}",
                state.damage.len()
            )));
        }
        if state
            .tyre_wear
            .is_some_and(|w| w.iter().any(|w| *w > MAX_WEAR))
        {
            return Err(Refusal::new(format!(
                "gives a tyre a wear of more than {MAX_WEAR}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::action::{
        Environment, MessageKind, Mode, Modifiers, Opponents, Rules, StageRef, StartState,
    };
    use rc2k_program::block::BlockWriter;
    use rc2k_program::picker::{CarOffer, CarPicker};
    use rc2k_program::wire::Out;

    fn spec() -> StartSpec {
        StartSpec {
            mode: Mode::SingleRally,
            course: CourseRef::Rally("game:3".into()),
            players: vec![PlayerSpec {
                car: "game:1".into(),
                setup: vec![(1, 5)],
                modifiers: Modifiers::NEUTRAL,
                start_state: Some(StartState {
                    damage: vec![0; DAMAGE_GAUGES],
                    tyre_wear: Some([0, 10, 20, 100]),
                }),
            }],
            environment: Environment::default(),
            opponents: Some(Opponents {
                cars: vec!["game:2".into()],
                skill: 100,
            }),
            rules: Rules::default(),
            records_key: "mod/key".into(),
            token: 1,
        }
    }

    fn bytes(action: &Action) -> Vec<u8> {
        let mut out = Out::new(1);
        action.write(&mut out);
        let mut block = BlockWriter::new();
        block.record_out(tag::OUT_ACTION, out).unwrap();
        block.finish()
    }

    #[test]
    fn a_pick_may_say_every_verb() {
        for action in [
            Action::Nothing,
            Action::ShowMessage {
                text: "Two\nlines".into(),
                kind: MessageKind::Info,
            },
            Action::OpenPage(3),
            Action::ClosePage,
            Action::OpenModSettings,
            Action::SetOwnSetting {
                name: "tyres".into(),
                value: 1,
            },
            Action::StartRace(Box::new(spec())),
            Action::OpenEditor {
                mode: "markers:place".into(),
                target: "plain-1".into(),
            },
            Action::PickCar(Box::new(CarPicker {
                token: 3,
                title: String::new(),
                start: String::new(),
                offers: vec![CarOffer {
                    car: "game:2".into(),
                    note: "owned".into(),
                    choosable: true,
                    reason: String::new(),
                }],
            })),
        ] {
            assert_eq!(
                decode_action(&bytes(&action), Event::MenuPick),
                Ok(action.clone())
            );
            assert_eq!(decode_action(&bytes(&action), Event::PageEvent), Ok(action));
        }
    }

    #[test]
    fn the_editor_opens_only_from_a_pick_and_only_on_a_plain_target() {
        let open = |target: &str| Action::OpenEditor {
            mode: "markers:place".into(),
            target: target.into(),
        };
        assert!(decode_action(&bytes(&open("plain-1")), Event::MenuPick).is_ok());
        for event in [Event::RaceFinished, Event::MenuEntries] {
            assert!(decode_action(&bytes(&open("plain-1")), event).is_err());
        }
        for target in ["", "Plain", "a b", "../x", "é", &"a".repeat(49)] {
            assert!(
                decode_action(&bytes(&open(target)), Event::MenuPick).is_err(),
                "{target:?}"
            );
        }
    }

    #[test]
    fn a_car_picker_comes_from_a_pick_or_the_answer_to_one_only() {
        let pick = Action::PickCar(Box::new(CarPicker {
            token: 3,
            title: String::new(),
            start: String::new(),
            offers: vec![CarOffer {
                car: "game:2".into(),
                note: String::new(),
                choosable: true,
                reason: String::new(),
            }],
        }));
        for event in [Event::MenuPick, Event::PageEvent, Event::CarPicked] {
            assert_eq!(decode_action(&bytes(&pick), event), Ok(pick.clone()));
        }
        for event in [Event::RaceFinished, Event::RallyService] {
            assert!(decode_action(&bytes(&pick), event).is_err());
        }
        let empty = Action::PickCar(Box::new(CarPicker {
            token: 3,
            title: String::new(),
            start: String::new(),
            offers: Vec::new(),
        }));
        assert!(decode_action(&bytes(&empty), Event::PageEvent).is_err());
    }

    #[test]
    fn a_notice_event_may_not_start_a_race() {
        let race = Action::StartRace(Box::new(spec()));
        for event in [
            Event::RaceFinished,
            Event::RallyFinished,
            Event::StageFinished,
        ] {
            assert!(
                decode_action(&bytes(&race), event).is_err(),
                "{}",
                event.name()
            );
            assert!(decode_action(&bytes(&Action::ClosePage), event).is_err());
            assert!(decode_action(&bytes(&Action::OpenPage(1)), event).is_ok());
            assert_eq!(
                decode_action(&BlockWriter::new().finish(), event),
                Ok(Action::Nothing)
            );
        }
    }

    #[test]
    fn the_service_may_show_a_page_and_only_a_page_may_repair_parts_of_the_14() {
        assert!(decode_action(&bytes(&Action::OpenPage(2)), Event::RallyService).is_ok());
        assert!(decode_action(&bytes(&Action::ClosePage), Event::RallyService).is_err());
        let repair = Action::RepairParts(0b11_1111_1111_1111);
        assert_eq!(
            decode_action(&bytes(&repair), Event::PageEvent),
            Ok(repair.clone())
        );
        assert!(decode_action(&bytes(&repair), Event::RallyService).is_err());
        assert!(decode_action(&bytes(&repair), Event::StageFinished).is_err());
        let set = Action::SetSetup {
            setup: 4,
            value: 100,
        };
        assert_eq!(
            decode_action(&bytes(&set), Event::PageEvent),
            Ok(set.clone())
        );
        assert!(decode_action(&bytes(&set), Event::RallyService).is_err());
        for (setup, value) in [(4, 101), (0, 5), (6, 0)] {
            let bad = Action::SetSetup { setup, value };
            assert!(decode_action(&bytes(&bad), Event::PageEvent).is_err());
        }
        let past = Action::RepairParts(1 << 14);
        assert!(decode_action(&bytes(&past), Event::PageEvent).is_err());
    }

    #[test]
    fn events_without_verbs_and_missing_picks_are_refused() {
        assert!(decode_action(&bytes(&Action::Nothing), Event::HudFrame).is_err());
        assert!(decode_action(&bytes(&Action::Nothing), Event::MenuEntries).is_err());
        assert!(decode_action(&bytes(&Action::Nothing), Event::CourseBuild).is_err());
        assert!(decode_action(&bytes(&Action::Nothing), Event::RaceStarted).is_err());
        assert!(decode_action(&BlockWriter::new().finish(), Event::MenuPick).is_err());
        let mut block = BlockWriter::new();
        for _ in 0..2 {
            let mut out = Out::new(1);
            Action::ClosePage.write(&mut out);
            block.record_out(tag::OUT_ACTION, out).unwrap();
        }
        assert!(
            decode_action(&block.finish(), Event::MenuPick).is_err(),
            "two actions"
        );
    }

    #[test]
    fn odd_messages_and_names_are_refused() {
        for action in [
            Action::ShowMessage {
                text: String::new(),
                kind: MessageKind::Info,
            },
            Action::ShowMessage {
                text: "a\u{202E}".into(),
                kind: MessageKind::Info,
            },
            Action::ShowMessage {
                text: "x".repeat(MAX_MESSAGE_CHARS + 1),
                kind: MessageKind::Info,
            },
            Action::SetOwnSetting {
                name: "a b".into(),
                value: 0,
            },
        ] {
            assert!(decode_action(&bytes(&action), Event::MenuPick).is_err());
        }
    }

    fn refuses(change: impl FnOnce(&mut StartSpec)) {
        let mut s = spec();
        change(&mut s);
        let action = Action::StartRace(Box::new(s));
        assert!(decode_action(&bytes(&action), Event::MenuPick).is_err());
    }

    /// What `StartSpec::new` and `PlayerSpec::new("")` leave unsaid is allowed: the game's start
    /// reads no key as the course's own and no car as the player's own.
    #[test]
    fn no_records_key_is_the_courses_own_and_no_car_is_the_players_own() {
        let mut spec = spec();
        spec.records_key = String::new();
        spec.players[0].car = String::new();
        let action = Action::StartRace(Box::new(spec));
        assert_eq!(decode_action(&bytes(&action), Event::MenuPick), Ok(action));
        // A key or a car that is said must still be a plain name.
        let mut odd = self::spec();
        odd.records_key = "Bad Key".into();
        let odd = Action::StartRace(Box::new(odd));
        assert!(decode_action(&bytes(&odd), Event::MenuPick).is_err());
        let mut odd = self::spec();
        odd.players[0].car = "Bad Car".into();
        let odd = Action::StartRace(Box::new(odd));
        assert!(decode_action(&bytes(&odd), Event::MenuPick).is_err());
    }

    #[test]
    fn a_race_description_is_held_to_its_limits() {
        refuses(|s| s.players.clear());
        refuses(|s| s.players = vec![s.players[0].clone(); MAX_PLAYERS + 1]);
        refuses(|s| s.course = CourseRef::Rally("Bad Id".into()));
        refuses(|s| s.course = CourseRef::Stages(vec![]));
        refuses(|s| {
            s.course = CourseRef::Stages(vec![
                StageRef {
                    place: 1,
                    backwards: false
                };
                MAX_STAGE_LIST + 1
            ]);
        });
        refuses(|s| {
            s.course = CourseRef::Source {
                handler: 1,
                args: vec![0; MAX_SOURCE_ARGS_BYTES + 1],
            }
        });
        refuses(|s| s.players[0].setup = (0..=MAX_SETUP_ITEMS as u8).map(|i| (i, 0)).collect());
        refuses(|s| s.players[0].setup = vec![(1, 1), (1, 2)]);
        refuses(|s| s.players[0].start_state.as_mut().unwrap().damage = vec![0; 5]);
        refuses(|s| s.players[0].start_state.as_mut().unwrap().tyre_wear = Some([0, 0, 0, 101]));
        refuses(|s| s.opponents.as_mut().unwrap().skill = MAX_SKILL + 1);
        refuses(|s| s.opponents.as_mut().unwrap().cars.clear());
        refuses(|s| s.opponents.as_mut().unwrap().cars = vec!["game:1".into(); MAX_OPPONENTS + 1]);
        refuses(|s| s.records_key = "x".repeat(MAX_RECORDS_KEY_BYTES + 1));
        // The arcade is a mode and a level together, and the level is one the level choice has.
        refuses(|s| s.mode = Mode::Arcade);
        refuses(|s| s.course = CourseRef::ArcadeLevel(1));
        refuses(|s| {
            s.mode = Mode::Arcade;
            s.course = CourseRef::ArcadeLevel(0);
        });
        refuses(|s| {
            s.mode = Mode::Arcade;
            s.course = CourseRef::ArcadeLevel(crate::menu::launch::LAUNCH_LEVELS + 1);
        });
        let mut arcade = spec();
        arcade.mode = Mode::Arcade;
        arcade.course = CourseRef::ArcadeLevel(crate::menu::launch::LAUNCH_LEVELS);
        assert!(check_spec(&arcade).is_ok());
        let mut ok = spec();
        ok.course = CourseRef::Source {
            handler: 4,
            args: vec![0; MAX_SOURCE_ARGS_BYTES],
        };
        ok.opponents = None;
        ok.players[0].start_state = None;
        assert!(check_spec(&ok).is_ok());
    }

    fn owned_verbs() -> Vec<Action> {
        vec![
            Action::SetGameOption {
                name: "general_volume".into(),
                value: 10,
            },
            Action::CaptureKey {
                action: "accelerate".into(),
            },
            Action::LoadSlot { slot: 3 },
            Action::SaveSlot {
                kind: rc2k_program::action::SlotKind::Replay,
                slot: 4,
                name: "Fast".into(),
            },
            Action::PlayReplay { slot: 5 },
        ]
    }

    #[test]
    fn the_verbs_that_change_what_the_player_owns_come_only_from_a_pages_widget() {
        for action in owned_verbs() {
            assert!(
                decode_action(&bytes(&action), Event::PageEvent).is_ok(),
                "{action:?}"
            );
            for event in [
                Event::MenuPick,
                Event::CarPicked,
                Event::StageFinished,
                Event::RaceFinished,
                Event::RallyFinished,
                Event::RallyService,
            ] {
                let why = decode_action(&bytes(&action), event).unwrap_err();
                assert!(why.to_string().contains("may not"), "{event:?} {why}");
            }
        }
    }

    #[test]
    fn a_name_or_a_slot_that_is_hostile_is_refused() {
        let page = |action: Action| decode_action(&bytes(&action), Event::PageEvent);
        for name in [
            "",
            "General Volume",
            "a\nb",
            "x".repeat(rc2k_program::limits::MAX_NAME_BYTES + 1)
                .as_str(),
            "\u{202e}rtl",
        ] {
            assert!(
                page(Action::SetGameOption {
                    name: name.into(),
                    value: 0
                })
                .is_err(),
                "{name:?}"
            );
            assert!(
                page(Action::CaptureKey {
                    action: name.into()
                })
                .is_err(),
                "{name:?}"
            );
        }
        let lists = (
            crate::saves::auto_slots::LISTED_SAVEGAMES,
            crate::saves::auto_slots::LISTED_REPLAYS,
            crate::saves::auto_slots::FIRST_LISTED,
        );
        assert!(page(Action::LoadSlot { slot: lists.0 }).is_err());
        assert!(page(Action::LoadSlot { slot: u32::MAX }).is_err());
        assert!(page(Action::LoadSlot { slot: lists.0 - 1 }).is_ok());
        assert!(page(Action::PlayReplay { slot: lists.1 }).is_err());
        assert!(page(Action::PlayReplay { slot: lists.1 - 1 }).is_ok());
        let save = |slot: u32, name: &str| {
            page(Action::SaveSlot {
                kind: rc2k_program::action::SlotKind::SavedGame,
                slot,
                name: name.into(),
            })
        };
        // Only the player's own slots are saved into, under a plain name of the game's length.
        assert!(save(lists.2, "ok").is_err());
        assert!(save(lists.2 - 1, "ok").is_ok());
        assert!(save(0, "").is_err());
        assert!(save(0, &"n".repeat(32)).is_err());
        assert!(save(0, &"n".repeat(31)).is_ok());
        assert!(save(0, "two\nlines").is_err());
        assert!(save(0, "\u{202e}rtl").is_err());
        assert!(save(0, "tab\there").is_err());
    }
}
