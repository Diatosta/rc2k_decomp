//! A survey, not a check: the runs of pictures the game's stages repeat along their roads (what the
//! road presets' ready-made looks come from). Needs a game install, so it is ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install cargo test --release --lib road_scan_survey -- --ignored --nocapture
//! ```

use crate::programs::game_files::GameFiles;
use rc2k_core::programs::host::Files;
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::road_scan::{find_runs, route_steps};

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn the_runs_the_games_roads_repeat() {
    let _lock = crate::test_support::test_lock();
    let install = std::env::var("RC2K_GOLDEN_INSTALL").expect("RC2K_GOLDEN_INSTALL is not set");
    let base = format!("{}/", install.trim_end_matches('/'));
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let rounds: usize = std::env::var("RC2K_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    for stage in rc2k_core::mods::rally::COURSES {
        let Ok(bytes) = GameFiles.load(&format!("srclvls/level{stage:02}/cdat00c"), MAX_FILE_BYTES)
        else {
            println!("stage {stage}: no file");
            continue;
        };
        let Ok(table) = super::load::texture_table(stage) else {
            println!("stage {stage}: no table");
            continue;
        };
        let Ok((image, _)) = CourseImage::parse_file(&bytes) else {
            println!("stage {stage}: not parsed");
            continue;
        };
        let steps = route_steps(&image, &table);
        println!("stage {stage}: {} route faces", steps.len());
        if std::env::var("RC2K_SEQ").is_ok() {
            let seq: Vec<(u32, Option<u8>)> = steps.iter().map(|s| (s.kind, s.order)).collect();
            println!("seq {stage}: {seq:?}");
        }
        for found in find_runs(&steps, rounds) {
            println!(
                "RUN stage {stage}: {:?} over {} faces order {:?}",
                found.kinds, found.faces, found.order
            );
        }
    }
}
