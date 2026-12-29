//! What a program's queries are answered from: the game's tables and the mods' rows, put together
//! as the registry (`rc2k_core::content::registry`), and the player's own settings and menus' place.
//!
//! The registry reads nothing a race holds: the stage table, the car table and the mods in force
//! in the menus. The texts (names) are the game's own, in the language the game loaded.

use crate::errors::BadInput;
use crate::game_data::cars_store::CarTables;
use crate::owners::Owners;
use crate::records::stages_store::{StageTables, TrackField};
use crate::strings::append_string_by_id::push_string;
use rc2k_core::content::registry::{
    GAME_RALLIES, GAME_STAGES, GameCar, GameContent, GameStage, ModRows, Registry,
};
use rc2k_core::mods::rally::STAGES;
use rc2k_core::race::car_def::{CARS, original_cars};
use rc2k_core::strings::letters::text_of;

/// A game text's words: the bytes in the game's code page, without the line ends and spaces the
/// tables' strings carry.
fn clean(bytes: &[u8]) -> String {
    text_of(bytes).trim().to_owned()
}

/// The names of the game's six rallies, in the game's order.
pub(crate) fn game_rally_names(o: Owners<'static>) -> Result<Vec<String>, BadInput> {
    let strings = o.string_owners();
    let stages = o.system.records().stage_tables();
    (0..GAME_RALLIES)
        .map(|n| {
            let mut bytes = Vec::new();
            push_string(
                strings,
                &mut bytes,
                stages.events[GAME_RALLIES + n].records[0].name(),
            )?;
            Ok(clean(&bytes))
        })
        .collect()
}

/// The game's own rows, from its stage and car tables; `text` gives the text of a string id.
pub(crate) fn game_content(
    stages: &StageTables,
    cars: &CarTables,
    mut text: impl FnMut(u32) -> Result<String, BadInput>,
) -> Result<GameContent, BadInput> {
    let rally_names = (0..GAME_RALLIES)
        // A rally is the forward set's event `6 + n` (its first record is the rally's own).
        .map(|n| text(stages.events[GAME_RALLIES + n].records[0].name()))
        .collect::<Result<Vec<_>, _>>()?;
    let stage_rows = stages
        .trak_pak
        .tracks
        .iter()
        .take(GAME_STAGES)
        .map(|track| {
            Ok(GameStage {
                name: text(track.get(TrackField::Name))?,
                length_hundredth_miles: track.get(TrackField::Length),
            })
        })
        .collect::<Result<Vec<_>, BadInput>>()?;
    let defs = original_cars();
    let car_rows = cars
        .descriptions
        .iter()
        .take(CARS)
        .zip(&defs)
        .map(|(d, def)| {
            Ok(GameCar {
                name: text(d.name)?,
                class: d.class,
                drive_kind: def.spec[0],
                power_tenths_bhp: d.power,
                weight_tenths_lb: d.weight,
            })
        })
        .collect::<Result<Vec<_>, BadInput>>()?;
    debug_assert_eq!(STAGES * GAME_RALLIES, GAME_STAGES);
    Ok(GameContent {
        rally_names,
        stages: stage_rows,
        cars: car_rows,
    })
}

/// The rows the mods in force in the menus add.
pub(crate) fn mod_rows() -> ModRows {
    ModRows {
        stages: crate::mods::menu_stages()
            .into_iter()
            .map(|s| (s.content_id.mod_id.clone(), s.def))
            .collect(),
        rallies: crate::mods::rallies()
            .into_iter()
            .map(|r| (r.id.mod_id.clone(), r.rally))
            .collect(),
        cars: (0..crate::mods::menu_new_car_count())
            .filter_map(crate::mods::menu_new_car)
            .collect(),
    }
}

/// The registry of what the game holds now: its tables and the mods in force in the menus.
///
/// Refused, in words: a string of the tables the game cannot make, or rows that are not the game's
/// (`Registry::build`).
pub(crate) fn registry(o: Owners<'static>) -> Result<Registry, String> {
    let strings = o.string_owners();
    let content = game_content(
        &o.system.records().stage_tables(),
        &o.data.cars.table.read(),
        |id| {
            let mut bytes = Vec::new();
            push_string(strings, &mut bytes, id)?;
            Ok(clean(&bytes))
        },
    )
    .map_err(|e| e.0.to_owned())?;
    Registry::build(&content, &mod_rows()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_data::cars_store::CarTable;
    use rc2k_core::mods::rally::COURSES;

    /// The registry with no mod is the game's tables: the rallies' stages, the stages' track
    /// numbers, the cars' figures, each row where the table has it.
    #[test]
    fn without_mods_the_registry_is_the_tables() {
        let stages = Box::new(StageTables::new());
        let table = CarTable::new();
        let game = game_content(&stages, &table.read(), |id| Ok(format!("text {id}"))).unwrap();
        let registry = Registry::build(&game, &ModRows::default()).unwrap();
        assert_eq!(registry.rallies().len(), 6);
        assert_eq!(registry.stages().len(), 36);
        assert_eq!(registry.cars().len(), 34);
        for (n, rally) in registry.rallies().iter().enumerate() {
            let record = &stages.events[6 + n].records[0];
            assert_eq!(rally.name, format!("text {}", record.name()));
            for (k, stage) in rally.stages.iter().enumerate() {
                let track = n * 6 + k;
                assert_eq!(stage.place, COURSES[track]);
                assert_eq!(stage.place, stages.trak_pak.tracks[track].stage);
                // The forward set's stage k of the rally is the track's.
                assert_eq!(stages.events[6 + n].records[1 + k].track() as usize, track);
            }
        }
        for (track, row) in registry.stages().iter().enumerate() {
            let entry = &stages.trak_pak.tracks[track];
            assert_eq!(
                row.record.name,
                format!("text {}", entry.get(TrackField::Name))
            );
            assert_eq!(
                row.record.length_m,
                rc2k_core::content::registry::metres_of(entry.get(TrackField::Length))
            );
        }
        let cars = table.read();
        let defs = original_cars();
        for (n, row) in registry.cars().iter().enumerate() {
            let d = &cars.descriptions[n];
            assert_eq!(row.record.name, format!("text {}", d.name));
            assert_eq!(row.record.class, format!("class{}", d.class));
            assert_eq!(row.record.power_hp, (d.power + 5) / 10);
            assert_eq!(
                row.record.drive,
                match defs[n].spec[0] {
                    0 => 0,
                    1 => 2,
                    _ => 1,
                }
            );
        }
        // The game's two-wheel drive cars are the front drive ones, the four wheel drive the cars of
        // class 0 (the kit cars).
        assert!(registry.cars().iter().any(|c| c.record.drive == 2));
        assert!(registry.cars().iter().all(|c| c.record.drive != 1));
    }
}
