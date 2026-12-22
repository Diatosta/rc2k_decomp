//! Every course the mods of the repository build, built on both engines (the interpreter and the
//! compiled one): the two outputs must be the same bytes. A network race starts only when every
//! machine built the host's course, and the machines of one race may run different engines (a
//! 32-bit Windows machine, a phone and a handheld interpret; the 64-bit desktops compile).
//!
//! The same must hold between kinds of processor. The test prints each course's hash and, when
//! `RC2K_COURSE_HASHES` names a file, compares with the hashes the file holds (a file that is not
//! there is written): run it on an x86 machine, copy the file to an ARM one (a Mac, a handheld)
//! and run it there. A machine with the interpreter alone builds on it and compares with the file.
//! Needs a game install and the built programs (`tools/programs/build_mods.sh`), so it is ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install RC2K_COURSE_HASHES=course_hashes.txt \
//! cargo test --release --lib every_shipped_course -- --ignored --nocapture
//! ```
//!
//! `RC2K_MODS` names the mods folder the programs are read from (the repository's `mods`, when it
//! is not set). `RC2K_COURSE_ENGINE` (`interpreter` or `compiled`) builds on that engine alone,
//! where the other's time is not wanted: the hashes file then does the comparing.

use crate::programs::course_build;
use crate::programs::game_files::GameFiles;
use crate::programs::runtime::{Limits, ProgramRuntime};
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::key::Digest;
use rc2k_core::programs::output::{StageInput, course_builder_input};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The game's files, with the building mod's own `programs/` files before them.
struct ModAndGame {
    mod_folder: PathBuf,
}

impl Files for ModAndGame {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        if key.starts_with("programs/") {
            return match std::fs::read(self.mod_folder.join(key)) {
                Ok(bytes) => Ok(bytes),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(FileError::NotFound),
                Err(e) => Err(FileError::Failed(e.to_string())),
            };
        }
        GameFiles.load(key, most)
    }
}

/// A course to build: its name in the hashes, its mod, the program's file and the stages.
struct Course {
    name: String,
    mod_id: &'static str,
    program: &'static str,
    stages: Vec<StageInput>,
}

/// The courses of the repository's mods: the connected rally's twelve drives (each of the game's
/// six rallies, both ways) and the one drive of each sample builder's rally.
fn courses() -> Vec<Course> {
    let mut courses = Vec::new();
    for rally in 2..=7u32 {
        for backwards in [false, true] {
            courses.push(Course {
                name: format!(
                    "connected rally {rally} {}",
                    if backwards { "backwards" } else { "forwards" }
                ),
                mod_id: "connected",
                program: "programs/connected_builder.wasm",
                stages: (1..=6)
                    .map(|n| StageInput::game(rally * 10 + n, backwards))
                    .collect(),
            });
        }
    }
    for (mod_id, program, stages) in [
        ("markers", "programs/markers_builder.wasm", [71, 34]),
        ("rebuild_test", "programs/rebuild_builder.wasm", [34, 71]),
    ] {
        courses.push(Course {
            name: mod_id.to_owned(),
            mod_id,
            program,
            stages: stages
                .into_iter()
                .map(|place| StageInput::game(place, false))
                .collect(),
        });
    }
    courses
}

/// The hashes a file of `name = hash` lines holds.
fn read_hashes(path: &Path) -> Option<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(
        text.lines()
            .filter_map(|line| line.split_once(" = "))
            .map(|(name, hash)| (name.to_owned(), hash.to_owned()))
            .collect(),
    )
}

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL) and the mods' built programs"]
fn every_shipped_course_is_the_same_bytes_on_both_engines() {
    let _lock = crate::test_support::test_lock();
    let install = std::env::var("RC2K_GOLDEN_INSTALL").expect("RC2K_GOLDEN_INSTALL is not set");
    let mods = std::env::var("RC2K_MODS").map_or_else(
        |_| Path::new(env!("CARGO_MANIFEST_DIR")).join("mods"),
        PathBuf::from,
    );
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    let mut engines: Vec<(&str, Arc<dyn ProgramRuntime + Send + Sync>)> = vec![(
        "interpreter",
        Arc::new(crate::programs::interpreter::Interpreter::new()),
    )];
    #[cfg(compiled_programs)]
    engines.push((
        "compiled",
        Arc::new(crate::programs::compiled::Compiled::new(
            crate::programs::compiled::Metering::Engine,
        )),
    ));
    if let Ok(only) = std::env::var("RC2K_COURSE_ENGINE") {
        engines.retain(|(name, _)| *name == only);
        assert!(!engines.is_empty(), "this build has no engine {only}");
    }
    let mut failures = Vec::new();
    let mut hashes = BTreeMap::new();
    for course in courses() {
        let mod_folder = mods.join(course.mod_id);
        let module = std::fs::read(mod_folder.join(course.program))
            .unwrap_or_else(|e| panic!("{}/{}: {e}", course.mod_id, course.program));
        let input = course_builder_input(1, &course.stages, &[]).unwrap();
        let mut outputs = Vec::new();
        for (engine_name, engine) in &engines {
            let begun = std::time::Instant::now();
            let built = course_build::run_on(
                engine.clone(),
                course.mod_id,
                module.clone(),
                1,
                input.clone(),
                Box::new(ModAndGame {
                    mod_folder: mod_folder.clone(),
                }),
                Limits::standard(),
            );
            match built {
                Ok(built) => {
                    // The clock's time holds the module's making and other programs' load; the
                    // processor's time of the call is what two runs are compared by.
                    println!(
                        "{}: {engine_name} {:.2} s ({:.2} s of the processor in the call), {} bytes, hash {}",
                        course.name,
                        begun.elapsed().as_secs_f64(),
                        built.stats.cpu_millis as f64 / 1000.0,
                        built.output.len(),
                        Digest::of(&built.output).prefix(16)
                    );
                    outputs.push(built.output);
                }
                Err(why) => failures.push(format!("{} on the {engine_name}: {why}", course.name)),
            }
        }
        if outputs.len() != engines.len() {
            continue;
        }
        if outputs.windows(2).any(|pair| pair[0] != pair[1]) {
            failures.push(format!("{}: the engines differ", course.name));
        }
        hashes.insert(course.name, Digest::of(&outputs[0]).hex());
    }
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
    if let Ok(path) = std::env::var("RC2K_COURSE_HASHES") {
        let path = PathBuf::from(path);
        match read_hashes(&path) {
            Some(kept) => {
                for (name, hash) in &hashes {
                    if kept.get(name) != Some(hash) {
                        failures.push(format!("{name}: not the hash {} holds", path.display()));
                    }
                }
            }
            None => {
                let text: String = hashes
                    .iter()
                    .map(|(name, hash)| format!("{name} = {hash}\n"))
                    .collect();
                std::fs::write(&path, text).unwrap();
                println!("the hashes are written to {}", path.display());
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
