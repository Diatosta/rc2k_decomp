//! The sample mod's course builder (`tools/programs/rebuild_test/builder`): the editor's two-phase build
//! (the first phase makes the course of a stage of the game, the second applies entries to it and keeps
//! its numbers) and a race's course. Needs a game install and the built program, so the tests are
//! ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install RC2K_REBUILD_WASM=rebuild_builder.wasm \
//! cargo test --release --lib rebuild_test -- --ignored --nocapture
//! ```

use super::course_build::{self, Built};
use super::game_files::GameFiles;
use super::runtime::Limits;
use rc2k_core::programs::output::{
    EditorInput, EntryInput, Role, StageInput, course_builder_input, course_builder_input_for,
};
use rc2k_core::programs::prepared::Prepared;
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::rebuild::edits_between;
use rc2k_program::editor::entry::{Value, encode_payload};
use std::time::Instant;

/// The kinds and fields of the test mod's entries (`tools/programs/rebuild_test/kinds/src/lib.rs`).
const HIDE: u16 = 10;
const TEXTURE: u16 = 11;
const LIFT: u16 = 12;
const QUAD: u16 = 13;
const F_FACE: u16 = 1;
const F_TEXTURE: u16 = 2;
const F_HEIGHT: u16 = 3;
const F_AT: u16 = 4;

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

fn entry(id: u32, kind: u16, values: &[(u16, Value)]) -> EntryInput {
    EntryInput {
        phase: 1,
        kind,
        id,
        payload: encode_payload(values).unwrap(),
    }
}

fn run(module: &[u8], input: Vec<u8>) -> Built {
    course_build::run(
        "rebuild_test",
        module.to_vec(),
        1,
        input,
        Box::new(GameFiles),
        Limits::standard(),
    )
    .unwrap_or_else(|e| panic!("the program was refused: {e}"))
}

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL) and the built program (RC2K_REBUILD_WASM)"]
fn the_second_phase_keeps_the_first_phases_numbers_and_is_measured() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let module = std::fs::read(env("RC2K_REBUILD_WASM")).unwrap();
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let stage = std::env::var("RC2K_STAGE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(41);
    let stages = [StageInput::game(stage, false)];
    let editor = |base: Option<&[u8]>, entries: &[EntryInput]| {
        course_builder_input_for(
            1,
            &stages,
            &[],
            Some(&EditorInput {
                target: "plain",
                handler: 2,
                base,
                pack: false,
                entries,
            }),
        )
        .unwrap()
    };
    let begun = Instant::now();
    let first = run(&module, editor(None, &[]));
    println!(
        "first phase: {} ms ({} ms of the program, {} instructions), {} faces, {} points, {} bytes",
        begun.elapsed().as_millis(),
        first.stats.millis,
        first.stats.fuel,
        first.result.summary.faces,
        first.result.summary.points,
        first.output.len()
    );
    let origins = first.result.parts.origins.as_ref().expect("origins");
    assert_eq!(origins.faces.len(), first.result.summary.faces);
    let prepared = Prepared::new(first.result.clone()).unwrap();
    let (base_image, _) = CourseImage::parse_file(&prepared.file).unwrap();
    let drawn: Vec<u32> = (0..base_image.faces.len() as u32)
        .filter(|&n| base_image.faces[n as usize][0] < 0x10)
        .take(8)
        .collect();
    let at = base_image.points[base_image.faces[drawn[0] as usize][4] as usize];
    let entries = [
        entry(1, HIDE, &[(F_FACE, Value::Face(drawn[0]))]),
        entry(
            2,
            TEXTURE,
            &[(F_FACE, Value::Face(drawn[1])), (F_TEXTURE, Value::Int(9))],
        ),
        entry(
            3,
            LIFT,
            &[
                (F_FACE, Value::Face(drawn[2])),
                (F_HEIGHT, Value::Milli(1500)),
            ],
        ),
    ];
    let with_quad = [
        entries[0].clone(),
        entries[1].clone(),
        entries[2].clone(),
        entry(4, QUAD, &[(F_AT, Value::Place(at))]),
    ];
    for (name, list) in [
        ("no entries", &[][..]),
        ("hide, texture, lift", &entries[..]),
        ("and a quad", &with_quad[..]),
    ] {
        let begun = Instant::now();
        let second = run(&module, editor(Some(&first.output), list));
        let total = begun.elapsed();
        let prepared = Prepared::new(second.result.clone()).unwrap();
        let (image, _) = CourseImage::parse_file(&prepared.file).unwrap();
        let edits = edits_between(&base_image, &image).unwrap();
        println!(
            "second phase, {name}: {} ms ({} ms of the program, {} instructions): {} hidden, {} moved, {} changed, {} faces and {} points added",
            total.as_millis(),
            second.stats.millis,
            second.stats.fuel,
            edits.removed.len(),
            edits.moved.len(),
            edits.changed.len(),
            edits.added_faces.len(),
            edits.added_points.len()
        );
        assert_eq!(edits.removed.len(), usize::from(!list.is_empty()));
        assert_eq!(edits.changed.len(), usize::from(list.len() >= 2));
        assert_eq!(edits.added_faces.len(), usize::from(list.len() >= 4));
        if list.len() >= 3 {
            assert!(!edits.moved.is_empty());
        }
        let origins = second.result.parts.origins.as_ref().expect("origins");
        assert_eq!(origins.faces.len(), second.result.summary.faces);
    }
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
}

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL) and the built program (RC2K_REBUILD_WASM)"]
fn a_race_gets_the_first_stage_with_its_timed_lines_either_way() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let module = std::fs::read(env("RC2K_REBUILD_WASM")).unwrap();
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let mut courses = Vec::new();
    for backwards in [false, true] {
        // A rally's two stages, as a race asks for them: the builder drives the first.
        let stages = [
            StageInput::game(34, backwards),
            StageInput::game(71, backwards),
        ];
        let race = run(&module, course_builder_input(1, &stages, &[]).unwrap());
        let result = &race.result;
        // One section over the whole road, and the road's timed places in their order.
        let [section] = result.sections.as_slice() else {
            panic!("one section: {:?}", result.sections);
        };
        assert_eq!(section.first, 0);
        let places = &result.places;
        assert!(places.len() >= 2, "{places:?}");
        assert_eq!(places[0].role, Role::Start);
        assert_eq!(places[places.len() - 1].role, Role::Finish);
        assert!(
            places[1..places.len() - 1]
                .iter()
                .all(|p| p.role == Role::Split)
        );
        assert!(places.windows(2).all(|p| p[0].checkpoint < p[1].checkpoint));
        assert!(places[places.len() - 1].checkpoint <= section.last);
        // The first phase of the editor is the same course as the race's, the way the stage goes.
        if !backwards {
            let editor = EditorInput {
                target: "rebuild_test__sample_fwd",
                handler: 2,
                base: None,
                pack: false,
                entries: &[],
            };
            let input = course_builder_input_for(1, &stages, &[], Some(&editor)).unwrap();
            assert_eq!(run(&module, input).result.course, result.course);
        }
        courses.push((result.course.clone(), places.len()));
    }
    // Backwards the road is turned round: another course, with the same timed places.
    assert_ne!(courses[0].0, courses[1].0);
    assert_eq!(courses[0].1, courses[1].1);
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
}
