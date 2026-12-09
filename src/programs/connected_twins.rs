//! Twin faces (two drawn faces with the same corner points) in the connected rally's courses. Needs
//! a game install, so the test is ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install RC2K_MOD=/path/to/mods/connected \
//! cargo test --release --lib connected_twins -- --ignored --nocapture
//! ```

use super::game_files::GameFiles;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::programs::output::{StageInput, course_builder_input};
use rc2k_joined::Direction;
use rc2k_joined::course::{CourseImage, MADE_STAGE};
use rc2k_joined::doc_entries;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};
use rc2k_program::block::Block;
use rc2k_program::tags::course_builder as tag;
use std::collections::HashMap;

struct Mod {
    joins: Vec<u8>,
    docs: HashMap<String, Vec<u8>>,
}

impl Files for Mod {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        if key == JOINS_FILE {
            return Ok(self.joins.clone());
        }
        if let Some(name) = key
            .strip_prefix("programs/joins/")
            .and_then(|k| k.strip_suffix(".toml"))
        {
            return self.docs.get(name).cloned().ok_or(FileError::NotFound);
        }
        GameFiles.load(key, most)
    }
}

impl Source for Mod {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        self.load(key, MAX_FILE_BYTES).map_err(|e| match e {
            FileError::NotFound => ReadError::NotFound,
            FileError::TooBig => ReadError::Failed("too large".into()),
            FileError::Failed(why) => ReadError::Failed(why),
        })
    }

    fn progress(&mut self, _done: u32, _total: u32) -> Result<(), String> {
        Ok(())
    }
}

/// Where a face came from, for counting.
fn source_of(image: &CourseImage, n: usize) -> String {
    match image.origin.get(n).copied().flatten() {
        Some(o) if o.stage != MADE_STAGE => format!("stage {}", o.stage),
        _ => "made".to_owned(),
    }
}

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL) and the mod (RC2K_MOD)"]
fn survey_twins() {
    let _lock = crate::test_support::test_lock();
    let install = std::env::var("RC2K_GOLDEN_INSTALL").unwrap();
    let mod_dir = std::env::var("RC2K_MOD").unwrap();
    let with_document = std::env::var("RC2K_DOCUMENT").is_ok();
    let only: Option<String> = std::env::var("RC2K_TARGET").ok();
    let joins = std::fs::read(format!("{mod_dir}/programs/joins.toml")).unwrap();
    let base = format!("{}/", install.trim_end_matches('/'));
    let before = crate::files::state::directory_text(0, "test").unwrap();
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    for target in doc_entries::targets() {
        if only.as_ref().is_some_and(|o| *o != target) {
            continue;
        }
        let (places, direction) = doc_entries::stages_of(&target).unwrap();
        let backward = direction == Direction::Backward;
        let request = Request {
            places: places.clone(),
            direction,
        };
        let mut docs = HashMap::new();
        let mut text = String::new();
        if with_document
            && let Ok(bytes) = std::fs::read(format!("{mod_dir}/programs/joins/{target}.toml"))
        {
            let entries =
                doc_entries::parse_document(std::str::from_utf8(&bytes).unwrap()).unwrap();
            text = doc_entries::joins_text(&entries, backward, |k| !doc_entries::is_after_build(k));
            docs.insert(target.clone(), bytes);
        }
        let mut native = Mod {
            joins: joins.clone(),
            docs,
        };
        let first =
            program::output(&program::build(&mut native, &request, &text).unwrap()).unwrap();
        let (image, _) = program::course_of(&mut native, &first, &request).unwrap();
        let groups = rc2k_joined::twins::groups(&image);
        let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
        for g in &groups {
            let mut names: Vec<String> = g.iter().map(|&n| source_of(&image, n)).collect();
            names.sort();
            let key = if names.iter().all(|s| s == "made") {
                "made+made".to_owned()
            } else if names.iter().all(|s| s != "made") {
                if names.windows(2).all(|w| w[0] == w[1]) {
                    format!("{}+same stage", names[0])
                } else {
                    format!("stage+other stage ({})", names.join(","))
                }
            } else {
                "stage+made".to_owned()
            };
            *kinds.entry(key).or_default() += 1;
        }
        if std::env::var("RC2K_DUMP").is_ok_and(|d| d == target) {
            for g in &groups {
                let line: Vec<String> = g
                    .iter()
                    .map(|&n| {
                        let f = &image.faces[n];
                        let c = rc2k_joined::inspect::face_corners(&image, f);
                        format!(
                            "#{n} {} corners={} b0={:#04x} sw={:#06x} tex={}/{} at {:.1},{:.1},{:.1}",
                            source_of(&image, n),
                            c.len(),
                            f[0],
                            rc2k_joined::course::switches(f),
                            rc2k_joined::course::texture_of(f),
                            rc2k_joined::course::second_texture_of(f),
                            c[0][0],
                            c[0][1],
                            c[0][2]
                        )
                    })
                    .collect();
                println!("  {}", line.join("  |  "));
            }
        }
        println!(
            "{target}: {} faces, {} twin groups {kinds:?}",
            image.faces.len(),
            groups.len()
        );
        // Only a stage's own twins are in the builder's course.
        let made_twins: usize = groups
            .iter()
            .filter(|g| g.iter().any(|&n| source_of(&image, n) == "made"))
            .count();
        assert_eq!(
            made_twins, 0,
            "{target}: twins with a face the builder made"
        );
        if with_document {
            // The finished course, the document's entries applied: no twin beyond the stage's own.
            let stages: Vec<StageInput> = places
                .iter()
                .map(|&place| StageInput {
                    place,
                    backwards: backward,
                })
                .collect();
            let input = course_builder_input(program::REVISION, &stages, &[]).unwrap();
            let out = program::run(&mut native, &input).unwrap();
            let course = Block::parse(&out)
                .unwrap()
                .required(tag::OUT_COURSE)
                .unwrap()
                .to_vec();
            let finished = CourseImage::parse(&course).unwrap();
            if std::env::var("RC2K_DUMP").is_ok_and(|d| d == target) {
                let own: std::collections::HashSet<_> = groups
                    .iter()
                    .map(|g| rc2k_joined::twins::corners_of(&image, &image.faces[g[0]]))
                    .collect();
                for g in rc2k_joined::twins::groups(&finished) {
                    let key = rc2k_joined::twins::corners_of(&finished, &finished.faces[g[0]]);
                    if own.contains(&key) {
                        continue;
                    }
                    let f = &finished.faces[g[0]];
                    println!(
                        "  new twins {g:?}: {} distinct corners, picture {} sw={:#06x} at {:?}",
                        key.len(),
                        rc2k_joined::course::texture_of(f),
                        rc2k_joined::course::switches(f),
                        key[0].map(|v| f64::from(v) / 65536.0)
                    );
                }
            }
            println!(
                "{target}: finished course {} faces, {} twin groups (the stages' own {})",
                finished.faces.len(),
                rc2k_joined::twins::groups(&finished).len(),
                groups.len()
            );
        }
    }
    crate::files::state::write_directory(0, &before, true, "test").unwrap();
}
