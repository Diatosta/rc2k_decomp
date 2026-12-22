//! A course program's results kept on disk (`var/cache/programs`): a start whose program, inputs
//! and files read are those of a kept build takes the result from its file instead of running the
//! program again. The format, the keys and the choice of files to let go are
//! `rc2k_core::programs::cache`; this reads and writes the files, says in the log what it did,
//! and records which files a run reads.
//!
//! A file that cannot be used is a miss (its reason is logged), never an error: the program runs
//! and the files are written again. Nothing is written for a run that failed.

use rc2k_core::programs::cache::{self, Kept};
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::key::{self, CacheKey, Digest, InputsKey, ReadFile};
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The folder of the cache's files, as the game's path to it.
const FOLDER: &str = "var\\cache\\programs";

fn folder() -> PathBuf {
    crate::files::host_path(FOLDER.as_bytes())
}

/// The files a run read, each with the hash of what it got, shared between the files given to the
/// program and whoever keeps the build.
#[derive(Clone, Default)]
pub struct ReadLog(Arc<Mutex<BTreeMap<String, Digest>>>);

impl ReadLog {
    /// The reads, in the order of their paths.
    pub fn reads(&self) -> Vec<ReadFile> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(path, hash)| ReadFile {
                path: path.clone(),
                hash: *hash,
            })
            .collect()
    }
}

/// Files that note what is read from them.
pub struct Recording {
    inner: Box<dyn Files>,
    log: ReadLog,
}

impl Recording {
    pub fn new(inner: Box<dyn Files>) -> (Self, ReadLog) {
        let log = ReadLog::default();
        (
            Self {
                inner,
                log: log.clone(),
            },
            log,
        )
    }
}

impl Files for Recording {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        let read = self.inner.load(key, most);
        self.log
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), cache::read_digest(&read));
        read
    }
}

fn read_file(path: &Path) -> Option<Vec<u8>> {
    match std::fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            crate::program_log::log(&format!(
                "programs::cache: {} could not be read: {e}",
                path.display()
            ));
            None
        }
    }
}

/// The output block kept for a build of `inputs`, when every file the program read is what it was.
/// `None` is a miss (the reason is logged, unless there is no kept build at all).
pub fn lookup(inputs: &InputsKey, files: &mut dyn Files) -> Option<Vec<u8>> {
    lookup_in(&folder(), inputs, files).map(|(output, _)| output)
}

/// `lookup`, with the files the kept build read (what a build made from this one has read too).
pub fn lookup_with_reads(
    inputs: &InputsKey,
    files: &mut dyn Files,
) -> Option<(Vec<u8>, Vec<ReadFile>)> {
    lookup_in(&folder(), inputs, files)
}

fn lookup_in(
    dir: &Path,
    inputs: &InputsKey,
    files: &mut dyn Files,
) -> Option<(Vec<u8>, Vec<ReadFile>)> {
    let deps_path = dir.join(cache::deps_name(inputs));
    let miss = |what: &Path, why: &dyn std::fmt::Display| {
        crate::program_log::log(&format!(
            "programs::cache: {} is not used: {why}",
            what.display()
        ));
    };
    let bytes = read_file(&deps_path)?;
    let deps = match cache::decode_deps(&bytes, inputs) {
        Ok(deps) => deps,
        Err(e) => {
            miss(&deps_path, &e);
            return None;
        }
    };
    for read in &deps.reads {
        let now = cache::read_digest(&files.load(&read.path, MAX_FILE_BYTES));
        if now != read.hash {
            crate::program_log::log(&format!(
                "programs::cache: the kept build is not used: {} is not what it was",
                read.path
            ));
            return None;
        }
    }
    let key = key::cache_key(inputs, &deps.reads);
    if key != deps.kept {
        miss(&deps_path, &"its list of reads does not make its key");
        return None;
    }
    let build_path = dir.join(cache::build_name(&key));
    let Some(bytes) = read_file(&build_path) else {
        crate::program_log::log("programs::cache: the kept build's result is gone");
        return None;
    };
    match cache::decode_build(&bytes, &key) {
        Ok(output) => {
            // The folder lets go of its oldest files: a build that is used is as new as its use.
            mark_used(&deps_path);
            mark_used(&build_path);
            Some((output, deps.reads))
        }
        Err(e) => {
            miss(&build_path, &e);
            None
        }
    }
}

/// Makes the kept file `path` as new as now, so that the files used last are the ones kept. A
/// failure is logged: the file then goes as early as when it was written says.
fn mark_used(path: &Path) {
    let marked = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(std::time::SystemTime::now()));
    if let Err(e) = marked {
        crate::program_log::log(&format!(
            "programs::cache: {} could not be marked as used: {e}",
            path.display()
        ));
    }
}

/// Keeps a build: its result, then the list of reads that leads to it, and lets go of the files
/// past the cache's limits. A failure to write is logged and the build is not kept.
pub fn store(inputs: &InputsKey, reads: &[ReadFile], output: &[u8]) {
    store_in(&folder(), inputs, reads, output);
}

fn store_in(dir: &Path, inputs: &InputsKey, reads: &[ReadFile], output: &[u8]) {
    let key: CacheKey = key::cache_key(inputs, reads);
    let write = |name: String, bytes: Vec<u8>| {
        crate::files::write_file::write_whole_atomic(&dir.join(&name), &bytes)
            .map_err(|e| format!("{name}: {e}"))
    };
    let kept = std::fs::create_dir_all(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))
        .and_then(|()| write(cache::build_name(&key), cache::encode_build(&key, output)))
        .and_then(|()| {
            write(
                cache::deps_name(inputs),
                cache::encode_deps(inputs, &key, reads),
            )
        });
    match kept {
        Ok(()) => prune(dir),
        Err(e) => crate::program_log::log(&format!(
            "programs::cache: the build could not be kept: {e}"
        )),
    }
}

fn prune(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let files: Vec<Kept> = entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            let modified = meta
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            Some(Kept {
                name: entry.file_name().into_string().ok()?,
                bytes: meta.len(),
                modified,
            })
        })
        .collect();
    for name in cache::to_remove(&files) {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::kind::Kind;
    use std::collections::HashMap;

    struct Map(HashMap<String, Vec<u8>>);

    impl Files for Map {
        fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
            match self.0.get(key) {
                None => Err(FileError::NotFound),
                Some(b) if b.len() as u64 > most => Err(FileError::TooBig),
                Some(b) => Ok(b.clone()),
            }
        }
    }

    fn files(content: &[u8]) -> Map {
        Map(HashMap::from([(
            "programs/data".to_owned(),
            content.to_vec(),
        )]))
    }

    fn scratch(name: &str) -> PathBuf {
        crate::test_support::scratch_dir("rc2k_programs_cache", name)
    }

    fn inputs() -> InputsKey {
        key::inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"module"), b"input")
    }

    #[test]
    fn a_run_is_read_back_while_its_files_are_unchanged() {
        let dir = scratch("hit");
        let (mut recording, log) = Recording::new(Box::new(files(b"v1")));
        recording.load("programs/data", MAX_FILE_BYTES).unwrap();
        let _ = recording.load("files/a/obj0001.ro3", MAX_FILE_BYTES);
        let reads = log.reads();
        assert_eq!(reads.len(), 2);
        store_in(&dir, &inputs(), &reads, b"the output");
        assert_eq!(
            lookup_in(&dir, &inputs(), &mut files(b"v1"))
                .as_ref()
                .map(|(output, _)| output.as_slice()),
            Some(&b"the output"[..])
        );
        // A file that changed, or a missing file that appeared, is a miss.
        assert!(lookup_in(&dir, &inputs(), &mut files(b"v2")).is_none());
        let mut with_model = files(b"v1");
        with_model.0.insert("files/a/obj0001.ro3".into(), vec![1]);
        assert!(lookup_in(&dir, &inputs(), &mut with_model).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_build_that_is_used_outlives_newer_ones_that_are_not() {
        let dir = scratch("used");
        let reads = vec![ReadFile {
            path: "programs/data".into(),
            hash: Digest::of(b"v1"),
        }];
        let input_of =
            |n: usize| key::inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"module"), &[n as u8]);
        // Each build is written an hour after the one before, the last an hour ago.
        let builds = cache::MOST_BUILDS;
        let age = |path: &Path, hours: usize| {
            let then =
                std::time::SystemTime::now() - std::time::Duration::from_secs(3600 * hours as u64);
            let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
            file.set_modified(then).unwrap();
        };
        for n in 0..builds {
            store_in(&dir, &input_of(n), &reads, b"x");
            age(&dir.join(cache::deps_name(&input_of(n))), builds - n);
            age(
                &dir.join(cache::build_name(&key::cache_key(&input_of(n), &reads))),
                builds - n,
            );
        }
        // The oldest is used; then one more build than the folder keeps is made.
        assert!(lookup_in(&dir, &input_of(0), &mut files(b"v1")).is_some());
        store_in(&dir, &input_of(builds), &reads, b"x");
        assert!(
            lookup_in(&dir, &input_of(0), &mut files(b"v1")).is_some(),
            "the build used last is kept"
        );
        assert!(
            lookup_in(&dir, &input_of(1), &mut files(b"v1")).is_none(),
            "the one used longest ago went"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_file_is_a_miss_and_the_folder_is_kept_to_its_limit() {
        let dir = scratch("damage");
        let reads = vec![ReadFile {
            path: "programs/data".into(),
            hash: Digest::of(b"v1"),
        }];
        store_in(&dir, &inputs(), &reads, b"the output");
        let build = dir.join(cache::build_name(&key::cache_key(&inputs(), &reads)));
        let mut bytes = std::fs::read(&build).unwrap();
        bytes[30] ^= 0xFF;
        std::fs::write(&build, bytes).unwrap();
        assert!(lookup_in(&dir, &inputs(), &mut files(b"v1")).is_none());
        // More builds than the cache keeps: the folder holds no more than its limit.
        for n in 0..cache::MOST_BUILDS + 3 {
            let other = key::inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"module"), &[n as u8]);
            store_in(&dir, &other, &reads, b"x");
        }
        let builds = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".bin"))
            .count();
        assert!(builds <= cache::MOST_BUILDS);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
