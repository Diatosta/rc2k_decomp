//! The game's tables a program may read (`Topic::Mods`, `Records`, `Standings`, `Ranking`): copied
//! before a program is called, on the game's own thread, for `rc2k_core::programs::game_tables` to
//! answer from. A table the game has not read now is left out, and a query for it is refused.

use crate::owners::Owners;
use rc2k_core::programs::game_tables::{self, Tables, name_text};
use rc2k_core::saves::rankings::HistoryEntry;
use rc2k_program::query::{
    ArcadeLevelRecord, BindingRecord, ModRecord, RankingRow, RecordRow, StandingRow,
};

/// The car ids of the game's own cars; a car past them is a mod's, named by the registry.
const GAME_CARS: u32 = rc2k_core::race::car_def::CARS as u32;

/// Car number `number` as the queries name it.
fn car_id(o: Owners<'static>, ids: &mut Option<Vec<String>>, number: u32) -> String {
    if number < GAME_CARS {
        return format!("game:{number}");
    }
    let ids = ids.get_or_insert_with(|| {
        super::content::registry(o)
            .map(|r| r.cars().iter().map(|c| c.id.clone()).collect())
            .unwrap_or_default()
    });
    ids.get(number as usize).cloned().unwrap_or_default()
}

/// Car number `number` as the queries name it (empty for a number no car in force has).
pub(crate) fn car_id_of(o: Owners<'static>, number: u32) -> String {
    car_id(o, &mut None, number)
}

/// The number of the car the queries name `id`, while such a car is in force.
pub(crate) fn car_number(o: Owners<'static>, id: &str) -> Option<u32> {
    if let Some(n) = id.strip_prefix("game:").and_then(|n| n.parse::<u32>().ok()) {
        return (n < GAME_CARS).then_some(n);
    }
    let registry = super::content::registry(o).ok()?;
    let at = registry.cars().iter().position(|c| c.id == id)?;
    u32::try_from(at).ok().filter(|&n| n >= GAME_CARS)
}

fn mods() -> Vec<ModRecord> {
    crate::mods::rows()
        .into_iter()
        .map(|row| ModRecord {
            id: row.id,
            name: row.name,
            version: row.version.map(|v| v.to_string()).unwrap_or_default(),
            author: row.author,
            enabled: row.enabled,
            in_force: row.in_force,
        })
        .collect()
}

fn score_rows(
    o: Owners<'static>,
    ids: &mut Option<Vec<String>>,
    ten: impl Iterator<Item = (Option<Vec<u8>>, u32, u32, u32, bool, bool)>,
) -> Vec<RecordRow> {
    ten.take_while(|row| !row.5)
        .map(|(name, figure, nation, car, own, _)| RecordRow {
            name: name.map(|n| name_text(&n)).unwrap_or_default(),
            figure,
            nation,
            car: car_id(o, ids, car),
            own,
        })
        .take(game_tables::RECORD_ROWS)
        .collect()
}

fn standing_of(o: Owners<'static>, ids: &mut Option<Vec<String>>, e: &HistoryEntry) -> StandingRow {
    StandingRow {
        position: e.position,
        name: e.name_text().map(|n| name_text(&n)).unwrap_or_default(),
        nation: e.nation,
        car: car_id(o, ids, e.car),
        class: e.group,
        own: e.player != 0,
        overall: e.overall,
        stages: e.stage,
    }
}

/// The players' rows of the championship's standings as the game holds them now, in the
/// standings' order, at most as many as a race has players; none when the standings cannot be
/// walked.
pub(crate) fn player_standings(o: Owners<'static>) -> Option<Vec<StandingRow>> {
    Some(
        numbered_player_standings(o)?
            .into_iter()
            .map(|(_, row)| row)
            .collect(),
    )
}

/// `player_standings`, each row with its player's number (1 for the first player).
pub(crate) fn numbered_player_standings(o: Owners<'static>) -> Option<Vec<(u32, StandingRow)>> {
    let mut ids = None;
    let walked = crate::menu::standings::walked_entries_b(&o.saves.best_tables).ok()?;
    Some(
        walked
            .iter()
            .take_while(|e| e.first != rc2k_core::saves::rankings::END)
            .filter(|e| e.player != 0)
            .take(rc2k_program::limits::MAX_PLAYERS)
            .map(|e| (e.player, standing_of(o, &mut ids, e)))
            .collect(),
    )
}

/// The arcade's levels as the level choice counts them: its first item and the five after it (the
/// game's six rallies from the last to the first), then the levels the mods make.
fn arcade_levels(o: Owners<'static>) -> Vec<ArcadeLevelRecord> {
    let names = super::content::game_rally_names(o).unwrap_or_default();
    let mod_names = crate::mods::arcade_level_names();
    let stages = o.system.records().stage_tables();
    let game = rc2k_core::menu::launch::ARCADE_LEVELS as usize;
    let mut levels = Vec::new();
    for shown in 1..=(game + mod_names.len()) as u32 {
        let level = shown - 1;
        let name = if shown as usize <= game {
            // The first level is the sixth rally's, the sixth level the first's.
            names
                .get(game - shown as usize)
                .cloned()
                .unwrap_or_default()
        } else {
            mod_names[shown as usize - game - 1].clone()
        };
        levels.push(ArcadeLevelRecord {
            level: shown,
            name,
            stages: stages.stages_in_level(level),
            open: crate::menu::launch::arcade_level_problem(o, shown).is_none(),
            records_key: rc2k_core::programs::interface::start::arcade_records_key(shown),
        });
    }
    levels
}

/// The first player's driving keys, by the name the keys pages show.
fn bindings(o: Owners<'static>) -> Vec<BindingRecord> {
    use rc2k_core::programs::game_options::KEY_ACTIONS;
    let Some(player) = crate::game_data::player::player(&o.data.slots, 0) else {
        return Vec::new();
    };
    let keys = player.get().keys;
    KEY_ACTIONS
        .iter()
        .filter_map(|action| {
            let (name, _) = crate::input::append_key_name::append_key_name(
                o.string_owners(),
                o.input,
                u32::from(keys[action.place]),
            )
            .ok()?;
            Some(BindingRecord {
                action: action.id.to_owned(),
                key: name_text(&name),
            })
        })
        .collect()
}

/// Takes the tables as the game holds them now.
pub(crate) fn refresh(o: Owners<'static>) {
    let mut ids = None;
    let best = &o.saves.best_tables;
    let scores = (0..game_tables::SCORE_GROUPS)
        .map(|group| {
            best.scores
                .with(|s| {
                    s.groups.get(group).map(|ten| {
                        let rows = ten.iter().map(|e| {
                            (
                                e.name_text(),
                                e.score,
                                e.nation,
                                e.car,
                                e.new == 1,
                                e.name_id == rc2k_core::saves::name_id::NameId::LIST_END,
                            )
                        });
                        score_rows(o, &mut ids, rows)
                    })
                })
                .ok()
                .flatten()
        })
        .collect();
    let levels = (0..game_tables::LEVEL_GROUPS)
        .map(|group| {
            best.level_scores
                .with(|s| {
                    s.levels.get(group).map(|ten| {
                        let rows = ten.iter().map(|e| {
                            (
                                e.name_text(),
                                e.key,
                                e.nation,
                                e.car,
                                e.mark == 1,
                                e.first == rc2k_core::saves::rankings::END,
                            )
                        });
                        score_rows(o, &mut ids, rows)
                    })
                })
                .ok()
                .flatten()
        })
        .collect();
    let standings = crate::menu::standings::walked_entries_b(best)
        .ok()
        .map(|walked| {
            walked
                .iter()
                .take_while(|e| e.first != rc2k_core::saves::rankings::END)
                .map(|e| standing_of(o, &mut ids, e))
                .collect()
        });
    let ranking = crate::menu::standings::walked_entries_a(best)
        .ok()
        .map(|walked| {
            walked
                .iter()
                .take_while(|e| e.head.first != rc2k_core::saves::rankings::END)
                .map(|e| RankingRow {
                    position: e.head.figure,
                    name: e.name_text().map(|n| name_text(&n)).unwrap_or_default(),
                    nation: e.head.nation,
                    car: car_id(o, &mut ids, e.head.car),
                    class: e.head.group,
                    own: e.head.player != 0,
                    time: e.head.key,
                    rally_time: e.head.rally_time,
                })
                .collect()
        });
    game_tables::set(Tables {
        mods: mods(),
        scores,
        levels,
        standings,
        ranking,
        arcade_levels: arcade_levels(o),
        options: super::game_options::records(o),
        bindings: bindings(o),
        savegames: super::slots::savegames(o),
        replays: super::slots::replays(o),
    });
}
