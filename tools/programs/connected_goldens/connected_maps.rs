//! Every drive of the connected rally, each way, has a map of its own: the stage page's route map
//! and the race's map are made from it, and a drive whose stages' maps cannot be joined has none
//! (the page then shows its first stage's picture and the race's map is black). Each drive is built
//! natively with the mod's joins file and the hand work of its document that comes before the
//! build, as the first phase the map is made in; its map must place the route's first and last
//! checkpoints, and the stage page's picture of it must be made, with both markers. Needs a game
//! install and the mod's folder, so the test is ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install RC2K_MOD=/path/to/mods/connected \
//! cargo test --release --lib connected_maps -- --ignored --nocapture
//! ```

use crate::programs::course_build::RESULT_CONTEXT;
use crate::programs::game_files::GameFiles;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::programs::output::decode_course_result;
use rc2k_core::programs::route_picture::render;
use rc2k_joined::Direction;
use rc2k_joined::doc_entries;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};

/// The game's files and the mod's joins file.
struct Mod {
    joins: Vec<u8>,
}

impl Source for Mod {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        if key == JOINS_FILE {
            return Ok(self.joins.clone());
        }
        GameFiles.load(key, MAX_FILE_BYTES).map_err(|e| match e {
            FileError::NotFound => ReadError::NotFound,
            FileError::TooBig => ReadError::Failed("too large".into()),
            FileError::Failed(why) => ReadError::Failed(why),
        })
    }

    fn progress(&mut self, _done: u32, _total: u32) -> Result<(), String> {
        Ok(())
    }
}

/// What is wrong with the map of the drive `target` (none: it has its map, placed from the first
/// checkpoint to the last, and the stage page's picture of it).
fn map_problem(target: &str, mod_dir: &str, joins: &[u8]) -> Option<String> {
    let (places, direction) = match doc_entries::legacy_stages_of(target) {
        Ok(found) => found,
        Err(why) => return Some(format!("no stages: {why}")),
    };
    let backward = direction == Direction::Backward;
    let text = match std::fs::read(format!("{mod_dir}/programs/joins/{target}.toml")) {
        Ok(bytes) => {
            let entries = match std::str::from_utf8(&bytes)
                .map_err(|e| e.to_string())
                .and_then(doc_entries::parse_document)
            {
                Ok(entries) => entries,
                Err(why) => return Some(format!("its document does not read: {why}")),
            };
            doc_entries::joins_text(&entries, &places, backward, |k| {
                !doc_entries::is_after_build(k)
            })
        }
        Err(_) => String::new(),
    };
    let request = Request::game(places, direction);
    let output = match program::build(
        &mut Mod {
            joins: joins.to_vec(),
        },
        &request,
        &text,
    )
    .and_then(|built| program::output(&built))
    {
        Ok(output) => output,
        Err(why) => return Some(format!("the build failed: {why}")),
    };
    let result = match decode_course_result(&output, &RESULT_CONTEXT) {
        Ok(result) => result,
        Err(refusal) => return Some(format!("the game refuses the result: it {}", refusal.0)),
    };
    let Some(map) = result.parts.map.as_ref() else {
        let why = result
            .report
            .lines()
            .find(|line| line.contains("no map of its own"))
            .unwrap_or("no reason in the report");
        return Some(format!("no map: {}", why.trim()));
    };
    let Some(last) = u32::try_from(result.summary.checks_forward)
        .ok()
        .and_then(|n| n.checked_sub(1))
    else {
        return Some("a course with no checkpoints".to_owned());
    };
    let (first, final_place) = (map.places.first(), map.places.last());
    if first.map(|p| p.checkpoint) != Some(0) || final_place.map(|p| p.checkpoint) != Some(last) {
        return Some(format!(
            "the map places checkpoints {:?} ..= {:?}, the route has 0 ..= {last}",
            first.map(|p| p.checkpoint),
            final_place.map(|p| p.checkpoint)
        ));
    }
    let room = crate::menu::route_page::ROOM;
    match render(map, room) {
        Some(picture) if picture.markers.is_some() => {
            println!(
                "{target}: map {} x {} tiles, {} places, checkpoints 0 ..= {last}",
                map.width,
                map.height,
                map.places.len()
            );
            None
        }
        Some(_) => Some("the stage page's picture has no markers".to_owned()),
        None => Some("the stage page's picture cannot be made".to_owned()),
    }
}

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL) and the mod (RC2K_MOD)"]
fn every_connected_drive_has_its_map() {
    let _lock = crate::test_support::test_lock();
    let install = std::env::var("RC2K_GOLDEN_INSTALL").expect("RC2K_GOLDEN_INSTALL is not set");
    let mod_dir = std::env::var("RC2K_MOD").expect("RC2K_MOD is not set");
    let joins = std::fs::read(format!("{mod_dir}/programs/joins.toml")).unwrap();
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let failures: Vec<String> = doc_entries::legacy_targets()
        .into_iter()
        .filter_map(|target| {
            map_problem(&target, &mod_dir, &joins).map(|why| format!("{target}: {why}"))
        })
        .collect();
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
    assert!(
        failures.is_empty(),
        "drives without their map: {failures:#?}"
    );
}
