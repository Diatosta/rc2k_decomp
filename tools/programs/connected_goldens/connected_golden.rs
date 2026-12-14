//! The connected rally's builder as a program against the same builder run natively: for each of
//! the game's six rallies, both ways, the program's output block must be the bytes the native
//! build gives, and the checked result must be accepted and made ready for a race (the extended
//! course's limits and the picture lists' free places), as the game does. Needs a game install and the built
//! program, so the tests are ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install RC2K_CONNECTED_WASM=connected_builder.wasm \
//! RC2K_JOINS=joins.toml cargo test --release --lib connected_golden -- --ignored --nocapture
//! ```

use crate::programs::course_build;
use crate::programs::game_files::GameFiles;
use crate::programs::runtime::Limits;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::programs::output::{StageInput, course_builder_input};
use rc2k_core::programs::prepared::Prepared;
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Source};
use std::time::Instant;

/// The game's files, and the joins text the mod would hold.
struct Files3 {
    joins: Vec<u8>,
}

impl Files for Files3 {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        if key == JOINS_FILE {
            return Ok(self.joins.clone());
        }
        GameFiles.load(key, most)
    }
}

/// The native side's source: the same files, read whole.
struct Native(Files3);

impl Source for Native {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        self.0.load(key, MAX_FILE_BYTES).map_err(|e| match e {
            FileError::NotFound => ReadError::NotFound,
            FileError::TooBig => ReadError::Failed("too large".into()),
            FileError::Failed(why) => ReadError::Failed(why),
        })
    }

    fn progress(&mut self, _done: u32, _total: u32) -> Result<(), String> {
        Ok(())
    }
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

/// Writes a build's output under `RC2K_GOLDEN_DUMP` (when it is set) and prints its hash, so that
/// two versions of the builder can be compared byte for byte.
fn dump(name: &str, output: &[u8]) {
    let hash = output.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    println!("{name}: hash {hash:016x}");
    if let Ok(dir) = std::env::var("RC2K_GOLDEN_DUMP") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/{}.bin", name.replace(' ', "_")), output).unwrap();
    }
}

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL) and the built program (RC2K_CONNECTED_WASM)"]
fn a_course_that_goes_both_ways_and_comes_again_is_built_alike_natively_and_as_a_program() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let module = std::fs::read(env("RC2K_CONNECTED_WASM")).unwrap();
    let joins = std::fs::read(env("RC2K_JOINS")).unwrap();
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let mut failures = Vec::new();
    // (41, 42, 41 reversed, 42) and the same join twice (41, 42, 41, 42).
    for (name, ways) in [
        ("mixed", [false, false, true, false]),
        ("again", [false, false, false, false]),
    ] {
        let stages: Vec<StageInput> = [41, 42, 41, 42]
            .into_iter()
            .zip(ways)
            .map(|(place, backwards)| StageInput::game(place, backwards))
            .collect();
        let input = course_builder_input(program::REVISION, &stages, &[]).unwrap();
        let begun = Instant::now();
        let native = program::run(
            &mut Native(Files3 {
                joins: joins.clone(),
            }),
            &input,
        );
        let native_time = begun.elapsed();
        let wasm = course_build::run(
            "connected",
            module.clone(),
            1,
            input,
            Box::new(Files3 {
                joins: joins.clone(),
            }),
            Limits::standard(),
        );
        let (Ok(native), Ok(built)) = (native, wasm) else {
            println!("{name}: the build failed");
            failures.push(name.to_owned());
            continue;
        };
        dump(name, &native);
        let same = native == built.output;
        println!(
            "{name}: native {:.2} s, {} instructions, output {} bytes, {}; {} faces, {} timed",
            native_time.as_secs_f64(),
            built.stats.fuel,
            native.len(),
            if same { "SAME" } else { "DIFFERENT" },
            built.result.summary.faces,
            built.result.parts.timed.len(),
        );
        match Prepared::new(built.result.clone()) {
            Ok(_) => println!("{name}: accepted"),
            Err(refusal) => {
                println!("{name}: REFUSED: {refusal}");
                failures.push(format!("{name} (refused)"));
            }
        }
        for line in built.result.report.lines().take(12) {
            println!("{name}: {line}");
        }
        if !same {
            failures.push(name.to_owned());
        }
    }
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
    assert!(failures.is_empty(), "differ or refused: {failures:?}");
}

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL) and the built program (RC2K_CONNECTED_WASM)"]
fn the_program_gives_the_bytes_the_native_build_gives() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let module = std::fs::read(env("RC2K_CONNECTED_WASM")).unwrap();
    let joins = std::fs::read(env("RC2K_JOINS")).unwrap();
    let only: Option<u32> = std::env::var("RC2K_RALLY")
        .ok()
        .and_then(|r| r.parse().ok());
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let mut failures = Vec::new();
    println!("module: {} bytes", module.len());
    for rally in 2..=7u32 {
        if only.is_some_and(|o| o != rally) {
            continue;
        }
        for backwards in [false, true] {
            let stages: Vec<StageInput> = (1..=6)
                .map(|n| StageInput::game(rally * 10 + n, backwards))
                .collect();
            let input = course_builder_input(program::REVISION, &stages, &[]).unwrap();
            let begun = Instant::now();
            let native = program::run(
                &mut Native(Files3 {
                    joins: joins.clone(),
                }),
                &input,
            );
            let native_time = begun.elapsed();
            let begun = Instant::now();
            let wasm = course_build::run(
                "connected",
                module.clone(),
                1,
                input,
                Box::new(Files3 {
                    joins: joins.clone(),
                }),
                Limits::standard(),
            );
            let wasm_time = begun.elapsed();
            let name = format!(
                "rally {rally} {}",
                if backwards { "backwards" } else { "forwards" }
            );
            match (native, wasm) {
                (Ok(native), Ok(built)) => {
                    let same = native == built.output;
                    dump(&name, &native);
                    println!(
                        "{name}: native {:.2} s, program {:.2} s, {} instructions, {} MB, {} reads ({} MB), output {} bytes, {}; {} faces, {} checkpoints, {} sheets, {} timed",
                        native_time.as_secs_f64(),
                        wasm_time.as_secs_f64(),
                        built.stats.fuel,
                        built.stats.memory >> 20,
                        built.stats.reads,
                        built.stats.bytes_read >> 20,
                        native.len(),
                        if same { "SAME" } else { "DIFFERENT" },
                        built.result.summary.faces,
                        built.result.summary.checks_forward,
                        built.result.parts.sheets.len(),
                        built.result.parts.timed.len(),
                    );
                    if let Some(line) = built
                        .result
                        .report
                        .lines()
                        .find(|line| line.contains("replay cameras"))
                    {
                        println!("{name}:{line}");
                    }
                    // The game's own acceptance of the course (the extended course's limits).
                    match Prepared::new(built.result.clone()) {
                        Ok(prepared) => {
                            let (_, extras) = CourseImage::parse_file(&prepared.file).unwrap();
                            println!("{name}: accepted, {} pictures added", extras.pictures.len());
                        }
                        Err(refusal) => {
                            println!("{name}: REFUSED: {refusal}");
                            failures.push(format!("{name} (refused)"));
                        }
                    }
                    if !same {
                        failures.push(name);
                    }
                }
                (native, wasm) => {
                    println!(
                        "{name}: native {:?}, program {:?}",
                        native.map(|b| b.len()),
                        wasm.map(|b| b.output.len())
                    );
                    failures.push(name);
                }
            }
        }
    }
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
    assert!(failures.is_empty(), "differ or refused: {failures:?}");
}

/// The game's files, the mod's joins text and a folder of documents (`<target>.toml`).
struct DocFiles {
    joins: Vec<u8>,
    docs: String,
}

impl Files for DocFiles {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        if key == JOINS_FILE {
            return Ok(self.joins.clone());
        }
        if let Some(name) = key.strip_prefix("programs/joins/") {
            return std::fs::read(format!("{}/{name}", self.docs)).map_err(|_| FileError::NotFound);
        }
        GameFiles.load(key, most)
    }
}

/// The twelve targets of the old documents build, with the documents of a folder
/// (`RC2K_DOCS`: `wales_fwd.toml` ...), to the bytes they always gave: the outputs are dumped
/// (`RC2K_GOLDEN_DUMP`) and their hashes printed, to be compared with another version's.
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL), the mod's joins file (RC2K_JOINS) and a folder of documents (RC2K_DOCS)"]
fn the_old_documents_build_as_they_did() {
    let _lock = crate::test_support::test_lock();
    let install = env("RC2K_GOLDEN_INSTALL");
    let joins = std::fs::read(env("RC2K_JOINS")).unwrap();
    let docs = env("RC2K_DOCS");
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    for target in rc2k_joined::doc_entries::legacy_targets() {
        let (places, direction) = rc2k_joined::doc_entries::legacy_stages_of(&target).unwrap();
        let backwards = direction == rc2k_joined::Direction::Backward;
        let stages: Vec<StageInput> = places
            .iter()
            .map(|&p| StageInput::game(p, backwards))
            .collect();
        let input = rc2k_core::programs::output::course_builder_input_documented(
            program::REVISION,
            &stages,
            &[],
            Some(&target),
            None,
        )
        .unwrap();
        let output = program::run(
            &mut Native2(DocFiles {
                joins: joins.clone(),
                docs: docs.clone(),
            }),
            &input,
        )
        .unwrap();
        dump(&target, &output);
    }
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
}

/// A source over the documents' folder as well.
struct Native2(DocFiles);

impl Source for Native2 {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        self.0.load(key, MAX_FILE_BYTES).map_err(|e| match e {
            FileError::NotFound => ReadError::NotFound,
            FileError::TooBig => ReadError::Failed("too large".into()),
            FileError::Failed(why) => ReadError::Failed(why),
        })
    }

    fn progress(&mut self, _done: u32, _total: u32) -> Result<(), String> {
        Ok(())
    }
}
