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

/// The ready-made looks the editor reads from the game's stages, by region, with their names (the
/// stages named as the editor's lists name them, not by the game's text, which a test has not
/// loaded):
///
/// ```text
/// RC2K_GOLDEN_INSTALL=/path/to/install cargo test --release --lib game_road_looks_by_region -- --ignored --nocapture
/// ```
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn the_game_road_looks_by_region() {
    let _lock = crate::test_support::test_lock();
    let install = std::env::var("RC2K_GOLDEN_INSTALL").expect("RC2K_GOLDEN_INSTALL is not set");
    let base = format!("{}/", install.trim_end_matches('/'));
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let started = std::time::Instant::now();
    let looks = super::game_road_looks::scan().unwrap();
    println!(
        "{} looks read in {} ms",
        looks.len(),
        started.elapsed().as_millis()
    );
    let favourites: Vec<_> = rc2k_core::stage_edit::road_preset::built_in()
        .into_iter()
        .map(|b| b.preset)
        .collect();
    let groups = rc2k_core::stage_edit::game_road_looks::grouped(
        &looks,
        &|course| rc2k_core::stage_edit::rally_draft::stage_label(course),
        &favourites,
    );
    let listed: usize = groups.iter().map(|g| g.looks.len()).sum();
    for look in looks.iter().filter(|l| l.not_a_road) {
        println!(
            "left out: {:?} in {:?} ({:?})",
            look.kinds, look.courses, look.surfaces
        );
    }
    println!(
        "{listed} listed in {} regions (and {} favourites)",
        groups.len(),
        favourites.len()
    );
    for group in &groups {
        println!(
            "{}: {} looks, {} left out (see-through or water)",
            group.region,
            group.looks.len(),
            group.left_out
        );
        for look in &group.looks {
            println!("  {}: {}", look.preset.name, look.describe());
        }
    }
    assert!(listed > favourites.len());
}
