//! A course program's results kept on disk (`var/cache/programs`): a start whose program, inputs
//! and files read are those of a kept build takes the result from its file instead of running the
//! program again. The format, the keys and the choice of files to let go are
//! `rc2k_core::programs::cache`; this reads and writes the files, says in the log what it did,
//! and records which files a run reads.
//!
//! A file that cannot be used is a miss (its reason is logged), never an error: the program runs
//! and the files are written again. Nothing is written for a run that failed. A build that cannot
//! be written (a full disk) is not kept: the player is told once, and the game goes on.
//!
//! The folder is tidied when the mods have been read at the start and after each build that is
//! kept: the build used last of every route stays while its mod is installed.

pub use rc2k_core::programs::cache::Route;
use rc2k_core::programs::cache::{self, Kept, Listed};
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

/// The output block of a kept build whose result is the course `course` (`Digest::of` the
/// block), whatever inputs and files it was built from: a replay's course found here though the
/// program or its files changed since. The lists name each result's hash, so only the one build
/// found is read; it is then used (the folder keeps it as its route's newest).
pub fn kept_course(course: &Digest) -> Option<Vec<u8>> {
    let started = std::time::Instant::now();
    let found = kept_course_in(&folder(), course);
    crate::program_log::log(&format!(
        "programs::cache: a kept build of the course {} {} ({} ms)",
        course.prefix(8),
        if found.is_some() {
            "is here"
        } else {
            "is not here"
        },
        started.elapsed().as_millis()
    ));
    found
}

fn kept_course_in(dir: &Path, course: &Digest) -> Option<Vec<u8>> {
    let _one = FOLDER_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        if !(cache::is_cache_name(&name) && name.ends_with(cache::DEPS_EXTENSION)) {
            return None;
        }
        let (_, deps) = cache::read_deps(&read_file(&entry.path())?).ok()?;
        if deps.course != *course {
            return None;
        }
        let build_path = dir.join(cache::build_name(&deps.kept));
        let output = cache::decode_build(&read_file(&build_path)?, &deps.kept).ok()?;
        // The hash in the list is checked against the result itself.
        if Digest::of(&output) != *course {
            return None;
        }
        mark_used(&entry.path());
        mark_used(&build_path);
        Some(output)
    })
}

/// The route of a build of the mod `mod_id`: `request` is the build's input block with what
/// changes from one version of the course to the next left out (`key::route_key`).
pub fn route(mod_id: &str, request: &[u8]) -> Route {
    Route {
        mod_id: mod_id.to_owned(),
        key: key::route_key(mod_id, request),
    }
}

/// One at a time writes to the folder or tidies it: a tidy between the two files of a build
/// being kept would take the first for a result no list leads to.
static FOLDER_LOCK: Mutex<()> = Mutex::new(());

/// Keeps a build of `route`: its result, then the list of reads that leads to it, and tidies the
/// folder. A failure to write is logged and told to the player once: the build is not kept, and
/// the game goes on.
pub fn store(route: &Route, inputs: &InputsKey, reads: &[ReadFile], output: &[u8]) {
    let installed = crate::mods::installed_ids();
    if let Err(why) = store_in(
        &folder(),
        route,
        inputs,
        reads,
        output,
        installed.as_deref(),
    ) {
        crate::notices::notice_own_later(
            "programs::cache: not kept",
            rc2k_core::strings::own::id::BUILD_NOT_KEPT,
            &why,
        );
    }
}

/// The folder tidied by the mods installed now (`cache::to_remove`): at the start, once the mods
/// have been read.
pub fn tidy() {
    let _one = FOLDER_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    tidy_in(&folder(), crate::mods::installed_ids().as_deref());
}

fn store_in(
    dir: &Path,
    route: &Route,
    inputs: &InputsKey,
    reads: &[ReadFile],
    output: &[u8],
    installed: Option<&[String]>,
) -> Result<(), String> {
    let _one = FOLDER_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let key: CacheKey = key::cache_key(inputs, reads);
    let build_path = dir.join(cache::build_name(&key));
    let write = |path: &Path, bytes: Vec<u8>| {
        crate::files::write_file::write_whole_atomic(path, &bytes)
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let kept = std::fs::create_dir_all(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))
        .and_then(|()| write(&build_path, cache::encode_build(&key, output)))
        .and_then(|()| {
            write(
                &dir.join(cache::deps_name(inputs)),
                cache::encode_deps(inputs, &key, route, &Digest::of(output), reads),
            )
        });
    if let Err(why) = &kept {
        crate::program_log::log(&format!(
            "programs::cache: the build could not be kept: {why}"
        ));
        // A result with no list is of no use, and the room it takes may be what is short.
        let _ = std::fs::remove_file(&build_path);
    }
    tidy_in(dir, installed);
    kept
}

/// When a file of the folder was written or last used, as the rule compares them.
fn modified_millis(meta: &std::fs::Metadata) -> Option<u64> {
    let since = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    Some(u64::try_from(since).unwrap_or(u64::MAX))
}

/// Removes from `dir` what `cache::to_remove` lets go of, `installed` being the mods' ids when
/// they are known. A folder that cannot be listed is left as it is.
fn tidy_in(dir: &Path, installed: Option<&[String]>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let files: Vec<Kept> = entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some(Kept {
                name: entry.file_name().into_string().ok()?,
                bytes: meta.len(),
                modified: modified_millis(&meta)?,
            })
        })
        .collect();
    // A list that cannot be read (damaged, of another format or host revision) is no list.
    let lists: Vec<Listed> = files
        .iter()
        .filter(|file| {
            cache::is_cache_name(&file.name) && file.name.ends_with(cache::DEPS_EXTENSION)
        })
        .filter_map(|file| {
            let bytes = std::fs::read(dir.join(&file.name)).ok()?;
            let (inputs, deps) = cache::read_deps(&bytes).ok()?;
            cache::listed(&file.name, &inputs, &deps)
        })
        .collect();
    for name in cache::to_remove(&files, &lists, installed) {
        match std::fs::remove_file(dir.join(&name)) {
            Ok(()) => crate::program_log::log(&format!("programs::cache: {name} let go")),
            Err(e) => crate::program_log::log(&format!(
                "programs::cache: {name} could not be removed: {e}"
            )),
        }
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
        store_in(
            &dir,
            &route("m", b"r"),
            &inputs(),
            &reads,
            b"the output",
            None,
        )
        .unwrap();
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

    /// The build of `input` for the route `route_of` of the mod `m`, kept in `dir`.
    fn keep(dir: &Path, route_of: u8, input: u8, installed: Option<&[String]>) -> InputsKey {
        let inputs = key::inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"module"), &[input]);
        store_in(
            dir,
            &route("m", &[route_of]),
            &inputs,
            &reads(),
            b"x",
            installed,
        )
        .unwrap();
        inputs
    }

    fn reads() -> Vec<ReadFile> {
        vec![ReadFile {
            path: "programs/data".into(),
            hash: Digest::of(b"v1"),
        }]
    }

    /// Makes the files of the build of `inputs` in `dir` `hours` old.
    fn age(dir: &Path, inputs: &InputsKey, hours: u64) {
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(3600 * hours);
        for name in [
            cache::deps_name(inputs),
            cache::build_name(&key::cache_key(inputs, &reads())),
        ] {
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(dir.join(name))
                .unwrap();
            file.set_modified(then).unwrap();
        }
    }

    fn is_kept(dir: &Path, inputs: &InputsKey) -> bool {
        lookup_in(dir, inputs, &mut files(b"v1")).is_some()
    }

    #[test]
    fn every_routes_build_is_kept_and_a_routes_older_builds_only_as_extras() {
        let dir = scratch("routes");
        let ids = ["m".to_owned()];
        // Twenty routes built once each, long ago.
        let routes: Vec<InputsKey> = (0..20u8)
            .map(|n| {
                let inputs = keep(&dir, n, n, Some(&ids));
                age(&dir, &inputs, 100 + u64::from(n));
                inputs
            })
            .collect();
        // One more route built again and again (an editor's edits), each an hour after the last.
        let edits: Vec<InputsKey> = (0..8u8)
            .map(|n| {
                let inputs = keep(&dir, 99, 100 + n, Some(&ids));
                age(&dir, &inputs, u64::from(8 - n));
                inputs
            })
            .collect();
        tidy_in(&dir, Some(&ids));
        assert!(routes.iter().all(|inputs| is_kept(&dir, inputs)));
        let kept_edits = edits.iter().filter(|inputs| is_kept(&dir, inputs)).count();
        assert_eq!(kept_edits, 1 + cache::MOST_EXTRAS);
        assert!(is_kept(&dir, &edits[7]), "the last edit's build");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_older_build_that_is_used_again_is_its_routes_newest() {
        let dir = scratch("used");
        let first = keep(&dir, 1, 1, None);
        age(&dir, &first, 50);
        let later: Vec<InputsKey> = (0..=cache::MOST_EXTRAS as u8)
            .map(|n| {
                let inputs = keep(&dir, 1, 10 + n, None);
                age(&dir, &inputs, 40 - u64::from(n));
                inputs
            })
            .collect();
        // The first was pushed out as the extra used longest ago; the rest are there.
        assert!(!is_kept(&dir, &first));
        // An undo asks for the oldest of them: the hit makes it the newest, and it outlives
        // the builds that follow.
        assert!(is_kept(&dir, &later[0]));
        for n in 0..cache::MOST_EXTRAS as u8 + 2 {
            let inputs = keep(&dir, 1, 50 + n, None);
            age(&dir, &inputs, 30 - u64::from(n));
        }
        assert!(!is_kept(&dir, &later[1]));
        assert!(is_kept(&dir, &later[0]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_replays_course_is_found_by_its_hash_and_counts_as_a_use() {
        let dir = scratch("course");
        let inputs = keep(&dir, 1, 1, None);
        age(&dir, &inputs, 50);
        assert_eq!(kept_course_in(&dir, &Digest::of(b"x")), Some(b"x".to_vec()));
        assert_eq!(kept_course_in(&dir, &Digest::of(b"y")), None);
        // Found, the build is as new as its use: the route's newer builds do not push it out.
        for n in 0..=cache::MOST_EXTRAS as u8 {
            let later = keep(&dir, 1, 10 + n, None);
            age(&dir, &later, 40 - u64::from(n));
        }
        assert!(is_kept(&dir, &inputs));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_build_goes_with_its_mod_but_not_while_the_mods_are_unknown() {
        let dir = scratch("gone");
        let inputs = keep(&dir, 1, 1, None);
        tidy_in(&dir, None);
        assert!(is_kept(&dir, &inputs));
        tidy_in(&dir, Some(&["other".to_owned()]));
        assert!(!is_kept(&dir, &inputs));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_build_that_cannot_be_written_is_told_and_leaves_nothing() {
        // The folder's place is taken by a file: nothing can be written under it.
        let parent = scratch("full");
        std::fs::create_dir_all(&parent).unwrap();
        let dir = parent.join("taken");
        std::fs::write(&dir, b"").unwrap();
        let inputs = key::inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"module"), b"i");
        let why = store_in(&dir, &route("m", b"r"), &inputs, &reads(), b"x", None).unwrap_err();
        assert!(why.contains("taken"), "{why}");
        assert!(!is_kept(&dir, &inputs));
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn a_damaged_file_is_a_miss_and_goes_at_the_next_tidy() {
        let dir = scratch("damage");
        let inputs = keep(&dir, 1, 1, None);
        let build = dir.join(cache::build_name(&key::cache_key(&inputs, &reads())));
        let mut bytes = std::fs::read(&build).unwrap();
        bytes[30] ^= 0xFF;
        std::fs::write(&build, bytes).unwrap();
        assert!(!is_kept(&dir, &inputs));
        // A list that is damaged is no list: it and its result go.
        let list = dir.join(cache::deps_name(&inputs));
        let mut bytes = std::fs::read(&list).unwrap();
        bytes[30] ^= 0xFF;
        std::fs::write(&list, bytes).unwrap();
        tidy_in(&dir, None);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
