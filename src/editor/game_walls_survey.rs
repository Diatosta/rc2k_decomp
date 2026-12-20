//! A survey, not a check: the kinds of wall the game's stages have along their roads and how near a
//! wall preset comes to each (what the wall looks "from the game's stages" are). Needs a game
//! install, so it is ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install cargo test --release --lib game_walls_survey -- --ignored --nocapture
//! ```

use rc2k_core::stage_edit::game_walls::Fit;

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn the_walls_of_the_games_stages() {
    let _lock = crate::test_support::test_lock();
    let install = std::env::var("RC2K_GOLDEN_INSTALL").expect("RC2K_GOLDEN_INSTALL is not set");
    let base = format!("{}/", install.trim_end_matches('/'));
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let started = std::time::Instant::now();
    let stages = super::game_walls::scan().unwrap();
    println!(
        "{} stages read in {} ms",
        stages.len(),
        started.elapsed().as_millis()
    );
    println!("| stage | kinds | exact | near | (by sides only) | none | loose pieces |");
    println!("| --- | --- | --- | --- | --- | --- | --- |");
    let mut total = [0usize; 5];
    let sides_only =
        |fit: &Fit| matches!(fit, Fit::Near(why) if why.iter().all(|w| w.contains("one side")));
    for stage in &stages {
        let [exact, near, none] = stage.counts();
        let sides = stage.walls.iter().filter(|w| sides_only(&w.fit)).count();
        println!(
            "| {} | {} | {exact} | {near} | {sides} | {none} | {} |",
            stage.course,
            stage.walls.len(),
            stage.loose
        );
        total[0] += stage.walls.len();
        total[1] += exact;
        total[2] += near;
        total[3] += sides;
        total[4] += none;
    }
    println!(
        "| all | {} | {} | {} | {} | {} | |",
        total[0], total[1], total[2], total[3], total[4]
    );
    // Where a piece of each kind stands, from the courses again (the entries do not keep it).
    for &course in &rc2k_core::mods::rally::COURSES {
        let Some((image, _)) = super::game_road_looks::stage_course(course).unwrap() else {
            continue;
        };
        for kind in rc2k_core::stage_edit::game_walls::scan(&image).kinds {
            println!(
                "AT {course} {} pieces {:?} at {:.1} {:.1} {:.1}",
                kind.pieces, kind.heights, kind.at[0], kind.at[1], kind.at[2]
            );
        }
    }
    for stage in &stages {
        for wall in &stage.walls {
            let what = match &wall.fit {
                Fit::Exact => "exact".to_owned(),
                Fit::Near(why) => format!("near: {}", why.join("; ")),
                Fit::No(why) => format!("none: {why}"),
            };
            let pictures = wall.preset.as_ref().map(|p| {
                p.layers
                    .iter()
                    .map(|l| {
                        l.columns
                            .iter()
                            .map(|c| format!("{}/{}", c.texture, c.order))
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .collect::<Vec<_>>()
                    .join(" | ")
            });
            println!(
                "WALL {} {}: {} pieces in {} runs, {} [{}]{}",
                stage.course,
                wall.words,
                wall.pieces,
                wall.runs,
                what,
                pictures.unwrap_or_default(),
                wall.preset
                    .as_ref()
                    .map(|p| format!(" {}{}", p.describe(), if p.solid { ", solid" } else { "" }))
                    .unwrap_or_default()
            );
        }
    }
    assert!(total[1] + total[2] > 0);
}
