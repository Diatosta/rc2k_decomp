//! A survey, not a check: the routes and class times of the game's 36 stages, written out for
//! fitting the route pace model (`rc2k_core::mods::stage_pace`), and the pace a kilometre of each
//! (what `stage_pace::BASE_PACE` holds, printed). Courses named in `RC2K_PACE_EXTRA` (paths, `:`
//! between) are written after them, with course and track 0. Needs a game install, so it is
//! ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install RC2K_PACE_SURVEY=/path/to/out.txt \
//!     cargo test --release --lib pace_survey -- --ignored --nocapture
//! ```

use crate::programs::game_files::GameFiles;
use rc2k_core::programs::host::Files;
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::stage_edit::check::{CHECK, TIMED, route};
use rc2k_core::stage_edit::image::{CHAIN, CourseImage, UNIT, dword};
use std::fmt::Write;

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn the_routes_and_class_times_of_the_games_stages() {
    let _lock = crate::test_support::test_lock();
    let install = std::env::var("RC2K_GOLDEN_INSTALL").expect("RC2K_GOLDEN_INSTALL is not set");
    let out = std::env::var("RC2K_PACE_SURVEY").expect("RC2K_PACE_SURVEY is not set");
    let base = format!("{}/", install.trim_end_matches('/'));
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let tables = crate::records::stages_store::StageTables::new();
    let mut text = String::new();
    let mut per_km = Vec::new();
    let extra: Vec<Vec<u8>> = std::env::var("RC2K_PACE_EXTRA")
        .map(|v| {
            v.split(':')
                .filter(|p| !p.is_empty())
                .map(|p| std::fs::read(p).expect("an extra course"))
                .collect()
        })
        .unwrap_or_default();
    let games = rc2k_core::mods::rally::COURSES
        .iter()
        .enumerate()
        .map(|(track, course)| {
            let bytes = GameFiles
                .load(&format!("srclvls/level{course:02}/cdat00c"), MAX_FILE_BYTES)
                .expect("a stage's course");
            (track, *course, bytes)
        });
    let extras = extra.into_iter().map(|bytes| (0, 0, bytes));
    for (track, course, bytes) in games.chain(extras) {
        let (image, _) = CourseImage::parse_file(&bytes).expect("a stage's course reads");
        let paced = rc2k_core::mods::stage_pace::Route::of_course(&image).expect("a route");
        if course != 0 {
            per_km.push(rc2k_core::mods::stage_pace::per_km(&paced).expect("a pace"));
        }
        let six = rc2k_core::mods::rally::STAGES;
        let class = |forward: bool| {
            let event = track / six + usize::from(forward) * 6;
            tables.events[event].records[1 + track % six].class_times()
        };
        let (f, r) = (class(true), class(false));
        let shares = rc2k_core::mods::stage_pace::shares(&paced);
        println!(
            "course {course}: {:.0} m, pace times at the timed places {:?}",
            paced.length(),
            shares
                .iter()
                .map(|t| (t * 100.0).round())
                .collect::<Vec<_>>()
        );
        write!(
            text,
            "{course} {track} {} {} {} {} {} {} {} {} {} |",
            tables.track_length(track as u32),
            f[0],
            f[1],
            f[2],
            f[3],
            r[0],
            r[1],
            r[2],
            r[3]
        )
        .unwrap();
        for n in route(&image, CHAIN) {
            let face = &image.faces[n as usize];
            let p = image.points[dword(face, 4) as usize];
            let unit = f64::from(UNIT);
            write!(
                text,
                " {:.2},{:.2},{}",
                f64::from(p[0]) / unit,
                f64::from(p[2]) / unit,
                u8::from(face[CHECK] == TIMED)
            )
            .unwrap();
        }
        text.push('\n');
    }
    std::fs::write(out, text).unwrap();
    println!("BASE_PACE: {per_km:?}");
    assert_eq!(
        per_km,
        rc2k_core::mods::stage_pace::BASE_PACE,
        "the table of the game's stages' pace is not what the routes give now: put the line above in"
    );
}
