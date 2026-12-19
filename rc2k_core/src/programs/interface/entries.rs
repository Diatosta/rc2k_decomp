//! The answer to `menu.entries`: entries to add to a place.

use super::text::{check_id, check_text};
use super::{open_block, read_record, too_many};
use crate::programs::Refusal;
use rc2k_program::limits::{
    MAX_ENTRIES_PER_CALL, MAX_ID_BYTES, MAX_INTERFACE_OUTPUT_BYTES, MAX_KEY_BYTES, MAX_LABEL_CHARS,
    MAX_PLAYERS, MAX_REASON_CHARS,
};
use rc2k_program::menu::{
    EntriesOut, Entry, MAX_PLAYER_NAME_CHARS, MENU_OBJECTS, MenuObject, Order, Place, Visibility,
};
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

/// Checks the object an entry chose for the ring of `place`, as the items of a page's carousel
/// are checked: what can be told from the answer alone. The game then looks for the car among
/// the cars in force and reads the picture (`src/programs/menus.rs`).
fn check_object(entry: &Entry, place: Place) -> Result<(), Refusal> {
    let Some(object) = &entry.object else {
        return Ok(());
    };
    if place != Place::RallyModes {
        return Err(Refusal::new(format!(
            "gives entry {} an object in {}, a menu that has no ring of objects",
            entry.key,
            place.name()
        )));
    }
    check_ring_object(&format!("entry {}", entry.key), object)
}

/// Checks an object of a ring of the rally modes menu's kind (`owner` names whose it is: an entry,
/// an item of a program's ring), from the answer alone.
pub(super) fn check_ring_object(owner: &str, object: &MenuObject) -> Result<(), Refusal> {
    match object {
        MenuObject::Game(number) if *number >= MENU_OBJECTS => Err(Refusal::new(format!(
            "gives {owner} the game's menu object {number}, and the game has 0 to {}",
            MENU_OBJECTS - 1
        ))),
        MenuObject::Game(_) | MenuObject::Car(_) => Ok(()),
        MenuObject::Picture(file) => super::page::check_own_picture(file),
        MenuObject::Model(id) => check_model_id(id),
    }
}

/// A model's id: `modid/name`, or a bare `name` of the program's own mod. Whether a mod in force
/// holds the model is for the game to find (`src/programs/menus.rs`).
fn check_model_id(id: &str) -> Result<(), Refusal> {
    let named = match id.split_once('/') {
        Some(_) => crate::mods::added::check_id(id),
        None => crate::mods::id::check_name(id),
    };
    named.map_err(|why| {
        Refusal::new(format!(
            "has a model \"{id}\", which is not the id of a model (`modid/name` or the `name` of its own mod's): {}",
            why.0
        ))
    })
}

/// Checks the saved state an entry of the load screen's Mods pages shows: a title line, at most
/// a game's players with names and car ids, a date. Whether the car is in force is for the game
/// to find when it draws the panel (a car that is not shows none).
fn check_saved(entry: &Entry, place: Place) -> Result<(), Refusal> {
    let Some(saved) = &entry.saved else {
        return Ok(());
    };
    if place != Place::SavedGames {
        return Err(Refusal::new(format!(
            "gives entry {} a saved state in {}, a menu that is not the load screen's",
            entry.key,
            place.name()
        )));
    }
    check_text(
        "saved state's title",
        &saved.title,
        MAX_LABEL_CHARS,
        false,
        false,
    )?;
    if saved.players.len() > MAX_PLAYERS {
        return Err(too_many("players in a saved state", MAX_PLAYERS));
    }
    for player in &saved.players {
        check_text(
            "saved state's player name",
            &player.name,
            MAX_PLAYER_NAME_CHARS,
            false,
            false,
        )?;
        if !player.car.is_empty() {
            check_id("a car id", &player.car, MAX_ID_BYTES)?;
        }
        if player.nation >= crate::net::record::NATIONALITIES {
            return Err(Refusal::new(format!(
                "gives {} the nationality {}, and the game's are 0 to {}",
                player.name,
                player.nation,
                crate::net::record::NATIONALITIES - 1
            )));
        }
    }
    if let Some(kept) = &saved.kept
        && !kept.is_date()
    {
        return Err(Refusal::new(format!(
            "gives entry {} the date {}, which is no date",
            entry.key,
            kept.text()
        )));
    }
    Ok(())
}

fn check_entry(entry: &Entry, place: Place) -> Result<(), Refusal> {
    check_object(entry, place)?;
    check_saved(entry, place)?;
    check_id("an entry key", &entry.key, MAX_KEY_BYTES)?;
    check_text("entry label", &entry.label, MAX_LABEL_CHARS, false, false)?;
    match &entry.order {
        Order::Last => {}
        Order::Before(key) | Order::After(key) => {
            check_id("an ordering key", key, MAX_ID_BYTES)?;
            if *key == entry.key {
                return Err(Refusal::new(format!(
                    "puts entry {} before or after itself",
                    entry.key
                )));
            }
        }
    }
    if let Visibility::Locked(reason) = &entry.visibility {
        check_text("lock reason", reason, MAX_REASON_CHARS, false, false)?;
    }
    Ok(())
}

/// Checks a program's answer to `menu.entries`. Refused: more than the limits, odd keys or
/// labels, an entry key twice, an entry ordered against itself.
pub fn decode_entries(bytes: &[u8], place: Place) -> Result<EntriesOut, Refusal> {
    let block = open_block(bytes, MAX_INTERFACE_OUTPUT_BYTES, tag::ENTRIES_TAGS)?;
    let mut out = EntriesOut::default();
    let mut keys = HashSet::new();
    for data in block.all(tag::OUT_ENTRY_ADD) {
        if out.add.len() == MAX_ENTRIES_PER_CALL {
            return Err(too_many("entries to add", MAX_ENTRIES_PER_CALL));
        }
        let entry = read_record(tag::OUT_ENTRY_ADD, data, 1, Entry::read)?;
        check_entry(&entry, place)?;
        if !keys.insert(entry.key.clone()) {
            return Err(Refusal::new(format!(
                "has the entry key {} twice",
                entry.key
            )));
        }
        out.add.push(entry);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::block::BlockWriter;
    use rc2k_program::wire::Out;

    fn entry(key: &str) -> Entry {
        Entry {
            key: key.into(),
            label: "A rally".into(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
            object: None,
            saved: None,
        }
    }

    fn build(out: &EntriesOut) -> Vec<u8> {
        out.block().unwrap()
    }

    fn open(bytes: &[u8]) -> Result<EntriesOut, Refusal> {
        decode_entries(bytes, Place::RallyModes)
    }

    #[test]
    fn a_saved_state_is_only_for_the_load_screen_and_its_fields_are_checked() {
        use rc2k_program::menu::SavedGame;
        use rc2k_program::results::{SeriesPlayer, Stamp};
        let with = |saved: SavedGame| EntriesOut {
            add: vec![Entry {
                saved: Some(saved),
                ..entry("continue.0")
            }],
        };
        let good = || {
            let mut saved = SavedGame::new("Moor Rally 2/3");
            saved.players = vec![
                SeriesPlayer::new("Ana", "game:3"),
                SeriesPlayer::new("Rui", ""),
            ];
            saved.kept = Some(Stamp::new(2026, 12, 19, 21, 4));
            saved
        };
        let load = |saved| decode_entries(&build(&with(saved)), Place::SavedGames);
        assert!(load(good()).is_ok());
        let why = open(&build(&with(good()))).unwrap_err();
        assert!(why.0.contains("not the load screen's"), "{why}");
        let bad = [
            SavedGame {
                title: String::new(),
                ..good()
            },
            SavedGame {
                title: "x".repeat(MAX_LABEL_CHARS + 1),
                ..good()
            },
            SavedGame {
                players: vec![SeriesPlayer::new("", "game:3")],
                ..good()
            },
            SavedGame {
                players: vec![SeriesPlayer::new("x".repeat(32), "game:3")],
                ..good()
            },
            SavedGame {
                players: vec![SeriesPlayer::new("Ana", "Game 3")],
                ..good()
            },
            SavedGame {
                kept: Some(Stamp::new(2026, 13, 1, 0, 0)),
                ..good()
            },
            SavedGame {
                players: vec![SeriesPlayer {
                    nation: crate::net::record::NATIONALITIES,
                    ..SeriesPlayer::new("Ana", "game:3")
                }],
                ..good()
            },
        ];
        for saved in bad {
            assert!(load(saved.clone()).is_err(), "{saved:?}");
        }
    }

    #[test]
    fn an_entrys_object_is_checked_as_a_carousels_item_is() {
        let with = |object| EntriesOut {
            add: vec![Entry {
                object: Some(object),
                ..entry("cup")
            }],
        };
        for good in [
            MenuObject::Game(0),
            MenuObject::Game(MENU_OBJECTS - 1),
            MenuObject::Car(255),
            MenuObject::Picture("programs/cup.png".into()),
            MenuObject::Model("post".into()),
            MenuObject::Model("assets/post".into()),
        ] {
            assert!(open(&build(&with(good.clone()))).is_ok(), "{good:?}");
        }
        let why = open(&build(&with(MenuObject::Game(MENU_OBJECTS)))).unwrap_err();
        assert!(why.0.contains("menu object 40"), "{why}");
        for file in ["cup.png", "programs/cup.bmp", "programs/../cup.png", ""] {
            let why = open(&build(&with(MenuObject::Picture(file.into())))).unwrap_err();
            assert!(why.0.contains("programs/ folder"), "{file}: {why}");
        }
        for id in ["", "Post", "a/b/c", "/post", "post/", "../post", "a b"] {
            let why = open(&build(&with(MenuObject::Model(id.into())))).unwrap_err();
            assert!(why.0.contains("not the id of a model"), "{id}: {why}");
        }
        // The mods' pages are a list: no entry there has an object.
        let why = decode_entries(&build(&with(MenuObject::Car(1))), Place::ModsPages).unwrap_err();
        assert!(why.0.contains("no ring of objects"), "{why}");
        assert!(
            decode_entries(
                &build(&EntriesOut {
                    add: vec![entry("a")]
                }),
                Place::ModsPages
            )
            .is_ok()
        );
    }

    #[test]
    fn a_good_answer_passes_in_full() {
        let out = EntriesOut {
            add: vec![
                entry("joined:game:1"),
                Entry {
                    order: Order::Before("game:2".into()),
                    visibility: Visibility::Locked("Win Wales".into()),
                    ..entry("joined:game:2")
                },
            ],
        };
        assert_eq!(open(&build(&out)).unwrap(), out);
        assert_eq!(
            open(&build(&EntriesOut::default())).unwrap(),
            EntriesOut::default()
        );
    }

    #[test]
    fn repeats_and_odd_entries_are_refused() {
        let twice = EntriesOut {
            add: vec![entry("a"), entry("a")],
        };
        assert!(open(&build(&twice)).is_err());
        let against_itself = EntriesOut {
            add: vec![Entry {
                order: Order::After("a".into()),
                ..entry("a")
            }],
        };
        assert!(open(&build(&against_itself)).is_err());
        for bad in [
            Entry {
                label: "a\u{202E}b".into(),
                ..entry("a")
            },
            Entry {
                label: String::new(),
                ..entry("a")
            },
            Entry {
                key: "Bad Key".into(),
                ..entry("a")
            },
            Entry {
                visibility: Visibility::Locked("x".repeat(MAX_REASON_CHARS + 1)),
                ..entry("a")
            },
        ] {
            let out = EntriesOut { add: vec![bad] };
            assert!(open(&build(&out)).is_err());
        }
    }

    #[test]
    fn counts_are_limited_and_foreign_tags_refused() {
        let many = EntriesOut {
            add: (0..=MAX_ENTRIES_PER_CALL)
                .map(|n| entry(&format!("k{n}")))
                .collect(),
        };
        assert!(open(&build(&many)).is_err());
        let mut block = BlockWriter::new();
        block.record(tag::OUT_ACTION, &[1, 0, 0]).unwrap();
        assert!(open(&block.finish()).is_err());
        let mut block = BlockWriter::new();
        block.record(tag::OUT_ENTRY_ADD, &[1, 0, 1]).unwrap();
        assert!(open(&block.finish()).is_err());
        let mut o = Out::new(1);
        entry("a").write(&mut o);
        let mut bytes = o.finish().unwrap();
        bytes.push(0);
        let mut block = BlockWriter::new();
        block.record(tag::OUT_ENTRY_ADD, &bytes).unwrap();
        assert!(open(&block.finish()).is_err(), "trailing byte");
    }

    /// A fixed-seed stand-in for the fuzz target: bytes cut and flipped from valid answers are
    /// refused or give entries inside the limits and what is
    /// let through puts on a list without a panic.
    #[test]
    fn mutated_answers_are_refused_or_safe_to_put_on_a_list() {
        use crate::menu::places::{Contribution, base_list, resolve};
        let valid = EntriesOut {
            add: vec![entry("a"), entry("b")],
        };
        let seed_bytes = build(&valid);
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut accepted = 0;
        for round in 0..20_000 {
            let mut bytes = seed_bytes.clone();
            for _ in 0..1 + next() % 4 {
                let at = (next() as usize) % bytes.len();
                match next() % 3 {
                    0 => bytes[at] ^= 1 << (next() % 8),
                    1 => bytes[at] = next() as u8,
                    _ => bytes.truncate(at.max(1)),
                }
            }
            let place = Place::ALL[round % Place::ALL.len()];
            let Ok(out) = decode_entries(&bytes, place) else {
                continue;
            };
            accepted += 1;
            assert!(out.add.len() <= MAX_ENTRIES_PER_CALL);
            let base = base_list(place, str::to_owned);
            let contribution = Contribution {
                mod_id: "m".into(),
                mod_name: "M".into(),
                out,
            };
            let resolved = resolve(place, &base, &[contribution]);
            assert!(resolved.rows.len() <= base.len() + MAX_ENTRIES_PER_CALL);
        }
        assert!(
            accepted > 0,
            "no mutation was accepted: the test tests nothing"
        );
    }
}
