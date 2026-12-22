//! A course program's result kept as files: the format of the two files a build is kept in, and
//! which of a folder's files to let go.
//!
//! A build is kept as a **list of reads** (`<inputs key>.deps`: the mod and the route the build is
//! of, and every game file the program read in the run, with the hash of what it got) and the
//! **result** (`<build key>.bin`: the output block the program returned). A later start whose
//! inputs key is the same reads the list, hashes the files again and, if each is what it was,
//! takes the result named by the build key those hashes make (`key::cache_key`). A run is
//! deterministic, so a kept result is the one a new run would give.
//!
//! Every read is bounded. A short, damaged, altered or other-version file is refused with its
//! reason (`CacheError`) and the caller runs the program instead; nothing is trusted but a file
//! whose own hash holds and whose key is the one asked for.
//!
//! What is kept (`to_remove`): the build used last of every route, for as long as its mod is
//! installed, however many routes there are; the older builds of a route (made before a file, the
//! program or an editor's entries changed) only as extras, a few for each route and while the
//! whole folder stays under `MOST_BYTES`, so that they never cost a route its newest.

use super::host::FileError;
use super::key::{CacheKey, Digest, HOST_REVISION, InputsKey, ReadFile, RouteKey};
use super::limits::{MAX_OUTPUT_BYTES, MAX_PATH_BYTES};
use sha2::{Digest as _, Sha256};
use std::collections::{HashMap, HashSet};
use std::fmt;

/// The files' format number: bumped when a layout here changes.
pub const FORMAT: u32 = 3;

/// The extension of a list of reads.
pub const DEPS_EXTENSION: &str = "deps";
/// The extension of a kept result.
pub const BUILD_EXTENSION: &str = "bin";

const DEPS_MAGIC: &[u8; 8] = b"RC2KPDEP";
const BUILD_MAGIC: &[u8; 8] = b"RC2KPBLD";

/// The most files a list of reads may name.
pub const MOST_READS: usize = 100_000;

/// The most bytes the folder may take with the older builds of the routes in it: an older build
/// that would take it past this goes. The newest build of every route stays whatever the sum.
pub const MOST_BYTES: u64 = 2 << 30;
/// The most older builds kept of one route (an editor's undone steps, a replay of the course as
/// it was): the ones used last.
pub const MOST_EXTRAS: usize = 3;
/// The most bytes of a mod's id in a list of reads.
const MAX_MOD_ID_BYTES: usize = 255;

/// What a file read that failed hashes as: the file was not there.
pub const MISSING: Digest = Digest([0; 32]);
/// What a file read that failed hashes as: the file was longer than the host loads.
pub const TOO_BIG: Digest = Digest([0xFF; 32]);

/// What a file read that failed hashes as: the file is there and could not be read. No kept build
/// holds it (a run that meets such a file is refused), so a kept build never agrees with it.
pub const UNREADABLE: Digest = Digest([0xFE; 32]);

/// The hash a game file's read stands for: its bytes' hash, or the mark of why it gave none.
pub fn read_digest(read: &Result<Vec<u8>, FileError>) -> Digest {
    match read {
        Ok(bytes) => Digest::of(bytes),
        Err(FileError::NotFound) => MISSING,
        Err(FileError::TooBig) => TOO_BIG,
        Err(FileError::Failed(_)) => UNREADABLE,
    }
}

/// Why a cache file is not used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheError(pub String);

impl CacheError {
    fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The name of the list of reads of an inputs key.
pub fn deps_name(key: &InputsKey) -> String {
    format!("{}.{DEPS_EXTENSION}", key.0.hex())
}

/// The name of the kept result of a build key.
pub fn build_name(key: &CacheKey) -> String {
    format!("{}.{BUILD_EXTENSION}", key.0.hex())
}

/// Whether `name` is the name of a file this cache writes (`<64 hex digits>.deps` or `.bin`); a
/// half-written file (`.tmp`) or another file of the folder is not.
pub fn is_cache_name(name: &str) -> bool {
    let Some((stem, extension)) = name.split_once('.') else {
        return false;
    };
    stem.len() == 64
        && stem.bytes().all(|b| b.is_ascii_hexdigit())
        && (extension == DEPS_EXTENSION || extension == BUILD_EXTENSION)
}

fn sealed(mut body: Vec<u8>) -> Vec<u8> {
    let hash = Sha256::digest(&body);
    body.extend_from_slice(&hash);
    body
}

/// The body of a sealed file (its last 32 bytes are the hash of the rest), when the hash holds.
fn unsealed(bytes: &[u8]) -> Result<&[u8], CacheError> {
    let at = bytes
        .len()
        .checked_sub(32)
        .ok_or_else(|| CacheError::new("is shorter than its hash"))?;
    let (body, hash) = bytes.split_at(at);
    if Sha256::digest(body).as_slice() != hash {
        return Err(CacheError::new(
            "does not hold its own hash (it is damaged)",
        ));
    }
    Ok(body)
}

/// A reader over a file's body: every read is bounded.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], CacheError> {
        if self.0.len() < n {
            return Err(CacheError::new("is cut short"));
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn u16(&mut self) -> Result<u16, CacheError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().expect("2")))
    }

    fn u32(&mut self) -> Result<u32, CacheError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("4")))
    }

    fn u64(&mut self) -> Result<u64, CacheError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().expect("8")))
    }

    fn digest(&mut self) -> Result<Digest, CacheError> {
        Ok(Digest(self.take(32)?.try_into().expect("32")))
    }

    fn header(&mut self, magic: &[u8; 8]) -> Result<(), CacheError> {
        if self.take(8)? != magic {
            return Err(CacheError::new("is not a file of this kind"));
        }
        let format = self.u32()?;
        if format != FORMAT {
            return Err(CacheError::new(format!(
                "is of format {format}, this game reads {FORMAT}"
            )));
        }
        Ok(())
    }
}

/// The mod and the route a kept build is of.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Route {
    pub mod_id: String,
    pub key: RouteKey,
}

/// The list of reads of a build, as a file: it names the inputs key it is for, the build key of
/// the result it goes with, the mod and the route the build is of, and the hash of the result
/// (`Digest::of` the output block: the course a replay names).
pub fn encode_deps(
    inputs: &InputsKey,
    build: &CacheKey,
    route: &Route,
    course: &Digest,
    reads: &[ReadFile],
) -> Vec<u8> {
    let mut body = DEPS_MAGIC.to_vec();
    body.extend(FORMAT.to_le_bytes());
    body.extend(HOST_REVISION.to_le_bytes());
    body.extend(inputs.0.0);
    body.extend(build.0.0);
    body.extend(route.key.0.0);
    let id = route.mod_id.as_bytes();
    body.extend((id.len() as u16).to_le_bytes());
    body.extend(id);
    body.extend(course.0);
    body.extend((reads.len() as u32).to_le_bytes());
    for read in reads {
        let path = read.path.as_bytes();
        body.extend((path.len() as u16).to_le_bytes());
        body.extend(path);
        body.extend(read.hash.0);
    }
    sealed(body)
}

/// A list of reads read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deps {
    /// The build key the reads, as kept, make: the result is kept under this name. A new key made
    /// from the files as they are now is what decides whether the result still holds.
    pub kept: CacheKey,
    /// What the build is of.
    pub route: Route,
    /// The hash of the kept result (`Digest::of` the output block): a replay's course is found
    /// by it whatever the build was made from.
    pub course: Digest,
    pub reads: Vec<ReadFile>,
}

/// The list of reads in `bytes` and the inputs key it was made for. Refused as well: a list
/// made by another revision of the program host, whose inputs key no start asks for again.
pub fn read_deps(bytes: &[u8]) -> Result<(InputsKey, Deps), CacheError> {
    let mut at = Cursor(unsealed(bytes)?);
    at.header(DEPS_MAGIC)?;
    let revision = at.u32()?;
    if revision != HOST_REVISION {
        return Err(CacheError::new(format!(
            "was made by revision {revision} of the program host, this is {HOST_REVISION}"
        )));
    }
    let inputs = InputsKey(at.digest()?);
    let kept = CacheKey(at.digest()?);
    let route_key = RouteKey(at.digest()?);
    let id_len = usize::from(at.u16()?);
    if id_len > MAX_MOD_ID_BYTES {
        return Err(CacheError::new("names a mod id that is too long"));
    }
    let mod_id = String::from_utf8(at.take(id_len)?.to_vec())
        .map_err(|_| CacheError::new("names a mod id that is not text"))?;
    let course = at.digest()?;
    let count = at.u32()? as usize;
    if count > MOST_READS {
        return Err(CacheError::new(format!("names {count} reads, too many")));
    }
    let mut reads = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        let len = usize::from(at.u16()?);
        if len > MAX_PATH_BYTES {
            return Err(CacheError::new("names a path that is too long"));
        }
        let path = String::from_utf8(at.take(len)?.to_vec())
            .map_err(|_| CacheError::new("names a path that is not text"))?;
        reads.push(ReadFile {
            path,
            hash: at.digest()?,
        });
    }
    if !at.0.is_empty() {
        return Err(CacheError::new("has bytes after its last read"));
    }
    let route = Route {
        mod_id,
        key: route_key,
    };
    Ok((
        inputs,
        Deps {
            kept,
            route,
            course,
            reads,
        },
    ))
}

/// The list of reads in `bytes`, when it is a list made for `inputs`.
pub fn decode_deps(bytes: &[u8], inputs: &InputsKey) -> Result<Deps, CacheError> {
    let (made_for, deps) = read_deps(bytes)?;
    if made_for != *inputs {
        return Err(CacheError::new("is for other inputs"));
    }
    Ok(deps)
}

/// The kept result of a build: the output block the program returned, under its build key.
pub fn encode_build(key: &CacheKey, output: &[u8]) -> Vec<u8> {
    let mut body = BUILD_MAGIC.to_vec();
    body.extend(FORMAT.to_le_bytes());
    body.extend(key.0.0);
    body.extend((output.len() as u64).to_le_bytes());
    body.extend(output);
    sealed(body)
}

/// The output block in `bytes`, when it is the result kept for `key`.
pub fn decode_build(bytes: &[u8], key: &CacheKey) -> Result<Vec<u8>, CacheError> {
    let mut at = Cursor(unsealed(bytes)?);
    at.header(BUILD_MAGIC)?;
    if at.digest()? != key.0 {
        return Err(CacheError::new("is for another build"));
    }
    let len = at.u64()?;
    if len > MAX_OUTPUT_BYTES as u64 {
        return Err(CacheError::new(format!(
            "holds {len} bytes, more than a result may be"
        )));
    }
    let output = at.take(len as usize)?;
    if !at.0.is_empty() {
        return Err(CacheError::new("has bytes after its result"));
    }
    Ok(output.to_vec())
}

/// A file of the cache's folder, for choosing which to let go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    pub bytes: u64,
    /// When the file was written or last used, in milliseconds since a fixed time: a larger
    /// number is newer.
    pub modified: u64,
}

/// A list of reads of the folder that could be read: its file's name, the name of the result it
/// leads to, what the build is of and the hash of its result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub build: String,
    pub route: Route,
    pub course: Digest,
}

/// What `read_deps` gave for the list of reads in the file `name`, as the folder's `Listed`:
/// none for a file that is not named by the inputs key it holds.
pub fn listed(name: &str, inputs: &InputsKey, deps: &Deps) -> Option<Listed> {
    (name == deps_name(inputs)).then(|| Listed {
        name: name.to_owned(),
        build: build_name(&deps.kept),
        route: deps.route.clone(),
        course: deps.course,
    })
}

/// The names of the files to remove from a folder holding `files`, of which `lists` are the lists
/// of reads that could be read. `installed` are the ids of the mods installed, switched on or
/// not; none when that is not known (the mods were not read, or their folder could not be), and
/// then no build goes for its mod.
///
/// Kept: for every route of an installed mod, the build used last (its list and its result),
/// however many routes there are and whatever they take. The older builds of a route are extras:
/// the `MOST_EXTRAS` of each route used last, and of those, from the one used last on, as many
/// as leave the folder under `MOST_BYTES`. Everything else goes: a build of a mod that is not
/// installed, a list that cannot be read or whose result is gone, a result no list leads to, and
/// every file that is not one of the cache's (a half-written one).
pub fn to_remove(files: &[Kept], lists: &[Listed], installed: Option<&[String]>) -> Vec<String> {
    let by_name: HashMap<&str, &Kept> = files.iter().map(|f| (f.name.as_str(), f)).collect();
    // The builds that stand: a readable list, its result there, its mod installed.
    struct Build<'a> {
        list: &'a Kept,
        result: &'a Kept,
        route: &'a Route,
    }
    let mut builds: Vec<Build<'_>> = lists
        .iter()
        .filter_map(|listed| {
            let known = installed.is_none_or(|ids| ids.contains(&listed.route.mod_id));
            Some(Build {
                list: by_name.get(listed.name.as_str()).filter(|_| known)?,
                result: by_name.get(listed.build.as_str())?,
                route: &listed.route,
            })
        })
        .collect();
    // Used last first; the name decides between two of one moment.
    builds.sort_by(|a, b| {
        b.list
            .modified
            .cmp(&a.list.modified)
            .then(a.list.name.cmp(&b.list.name))
    });
    let size = |build: &Build<'_>| build.list.bytes.saturating_add(build.result.bytes);
    let mut seen: HashMap<&Route, usize> = HashMap::new();
    let mut kept: HashSet<&str> = HashSet::new();
    let mut extras: Vec<&Build<'_>> = Vec::new();
    let mut total = 0u64;
    for build in &builds {
        let before = seen.entry(build.route).or_insert(0);
        *before += 1;
        if *before == 1 {
            total = total.saturating_add(size(build));
            kept.extend([build.list.name.as_str(), build.result.name.as_str()]);
        } else if *before <= 1 + MOST_EXTRAS {
            extras.push(build);
        }
    }
    for build in extras {
        total = total.saturating_add(size(build));
        if total > MOST_BYTES {
            break;
        }
        kept.extend([build.list.name.as_str(), build.result.name.as_str()]);
    }
    files
        .iter()
        .filter(|file| !kept.contains(file.name.as_str()))
        .map(|file| file.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::key::{cache_key, inputs_key};
    use rc2k_program::kind::Kind;

    fn inputs() -> InputsKey {
        inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"m"), b"input")
    }

    /// The hash of a kept result, as the lists name it.
    const COURSE: Digest = Digest([7; 32]);

    fn route(mod_id: &str, n: u8) -> Route {
        Route {
            mod_id: mod_id.into(),
            key: crate::programs::key::route_key(mod_id, &[n]),
        }
    }

    fn reads() -> Vec<ReadFile> {
        vec![
            ReadFile {
                path: "files/a/obj0001.ro3".into(),
                hash: Digest::of(b"one"),
            },
            ReadFile {
                path: "programs/data".into(),
                hash: MISSING,
            },
        ]
    }

    #[test]
    fn a_list_of_reads_round_trips() {
        let key = cache_key(&inputs(), &reads());
        let bytes = encode_deps(&inputs(), &key, &route("night", 1), &COURSE, &reads());
        let deps = decode_deps(&bytes, &inputs()).unwrap();
        assert_eq!(deps.kept, key);
        assert_eq!(deps.route, route("night", 1));
        assert_eq!(deps.course, COURSE);
        assert_eq!(deps.reads, reads());
        assert_eq!(read_deps(&bytes).unwrap(), (inputs(), deps));
    }

    #[test]
    fn a_list_made_by_another_revision_of_the_host_is_refused() {
        let key = cache_key(&inputs(), &reads());
        let bytes = encode_deps(&inputs(), &key, &route("night", 1), &COURSE, &reads());
        let mut body = bytes[..bytes.len() - 32].to_vec();
        body[12..16].copy_from_slice(&(HOST_REVISION + 1).to_le_bytes());
        let why = read_deps(&sealed(body)).unwrap_err().0;
        assert!(why.contains("revision"), "{why}");
    }

    #[test]
    fn a_list_for_other_inputs_is_refused() {
        let key = cache_key(&inputs(), &reads());
        let bytes = encode_deps(&inputs(), &key, &route("night", 1), &COURSE, &reads());
        let other = inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"m"), b"other");
        assert!(
            decode_deps(&bytes, &other)
                .unwrap_err()
                .0
                .contains("other inputs")
        );
    }

    #[test]
    fn a_result_round_trips_and_names_its_key() {
        let key = cache_key(&inputs(), &reads());
        let bytes = encode_build(&key, b"output block");
        assert_eq!(decode_build(&bytes, &key).unwrap(), b"output block");
        let other = cache_key(&inputs(), &[]);
        assert!(
            decode_build(&bytes, &other)
                .unwrap_err()
                .0
                .contains("another build")
        );
    }

    #[test]
    fn a_damaged_short_or_other_version_file_is_refused() {
        let key = cache_key(&inputs(), &reads());
        let bytes = encode_build(&key, b"output block");
        let mut flipped = bytes.clone();
        flipped[40] ^= 1;
        assert!(
            decode_build(&flipped, &key)
                .unwrap_err()
                .0
                .contains("damaged")
        );
        for cut in [0, 10, bytes.len() - 1] {
            assert!(decode_build(&bytes[..cut], &key).is_err());
        }
        // Another format number, with its hash made to hold.
        let mut body = bytes[..bytes.len() - 32].to_vec();
        body[8..12].copy_from_slice(&(FORMAT + 1).to_le_bytes());
        let other = sealed(body);
        assert!(decode_build(&other, &key).unwrap_err().0.contains("format"));
        assert!(decode_build(&sealed(vec![0; 40]), &key).is_err());
    }

    #[test]
    fn a_list_that_claims_too_many_reads_is_refused_without_room_made() {
        let mut body = DEPS_MAGIC.to_vec();
        body.extend(FORMAT.to_le_bytes());
        body.extend(HOST_REVISION.to_le_bytes());
        body.extend(inputs().0.0);
        body.extend([0; 64]);
        body.extend(0u16.to_le_bytes());
        body.extend(COURSE.0);
        body.extend(u32::MAX.to_le_bytes());
        assert!(
            decode_deps(&sealed(body), &inputs())
                .unwrap_err()
                .0
                .contains("too many")
        );
    }

    #[test]
    fn a_failed_read_hashes_as_its_mark() {
        assert_eq!(read_digest(&Err(FileError::NotFound)), MISSING);
        assert_eq!(read_digest(&Err(FileError::TooBig)), TOO_BIG);
        assert_eq!(
            read_digest(&Err(FileError::Failed("no leave".into()))),
            UNREADABLE
        );
        assert_eq!(read_digest(&Ok(b"x".to_vec())), Digest::of(b"x"));
    }

    fn name(n: u8, extension: &str) -> String {
        format!("{n:02x}{}.{extension}", "0".repeat(62))
    }

    /// A folder of builds, each given as (number, mod, route, bytes of its result, when used).
    fn folder(builds: &[(u8, &str, u8, u64, u64)]) -> (Vec<Kept>, Vec<Listed>) {
        let mut files = Vec::new();
        let mut lists = Vec::new();
        for &(n, mod_id, r, bytes, modified) in builds {
            for (extension, bytes) in [(DEPS_EXTENSION, 1), (BUILD_EXTENSION, bytes)] {
                files.push(Kept {
                    name: name(n, extension),
                    bytes,
                    modified,
                });
            }
            lists.push(Listed {
                name: name(n, DEPS_EXTENSION),
                build: name(n, BUILD_EXTENSION),
                route: route(mod_id, r),
                course: COURSE,
            });
        }
        (files, lists)
    }

    /// The numbers of the builds `to_remove` lets go of whole (list and result).
    fn gone(builds: &[(u8, &str, u8, u64, u64)], installed: Option<&[&str]>) -> Vec<u8> {
        let (files, lists) = folder(builds);
        let ids: Option<Vec<String>> =
            installed.map(|ids| ids.iter().map(|id| (*id).to_owned()).collect());
        let removed = to_remove(&files, &lists, ids.as_deref());
        let mut numbers: Vec<u8> = builds
            .iter()
            .map(|b| b.0)
            .filter(|&n| {
                let both = [name(n, DEPS_EXTENSION), name(n, BUILD_EXTENSION)];
                let hits = both.iter().filter(|f| removed.contains(f)).count();
                assert!(hits == 0 || hits == 2, "build {n} went in part");
                hits == 2
            })
            .collect();
        numbers.sort_unstable();
        assert_eq!(removed.len(), numbers.len() * 2);
        numbers
    }

    #[test]
    fn the_newest_build_of_every_route_stays_however_many_and_however_large() {
        // Forty routes of a gigabyte each: far past the cap, and none goes.
        let builds: Vec<(u8, &str, u8, u64, u64)> = (0..40)
            .map(|n| (n, "connected", n, 1 << 30, u64::from(n)))
            .collect();
        assert!(gone(&builds, Some(&["connected"])).is_empty());
        assert!(gone(&builds, None).is_empty());
    }

    #[test]
    fn a_build_whose_mod_is_gone_goes_unless_the_mods_are_not_known() {
        let builds = [(1, "connected", 1, 10, 5), (2, "markers", 1, 10, 9)];
        assert_eq!(gone(&builds, Some(&["connected"])), vec![2]);
        // A mod that is installed and switched off is installed.
        assert!(gone(&builds, Some(&["markers", "connected"])).is_empty());
        // The mods folder could not be read: nothing goes for it.
        assert!(gone(&builds, None).is_empty());
        // No mod at all is installed.
        assert_eq!(gone(&builds, Some(&[])), vec![1, 2]);
    }

    #[test]
    fn older_builds_of_a_route_are_extras_kept_by_last_use() {
        // One route rebuilt eight times (an editor's edits), another built once long ago.
        let mut builds: Vec<(u8, &str, u8, u64, u64)> = (0..8)
            .map(|n| (n, "m", 1, 10, 100 + u64::from(n)))
            .collect();
        builds.push((20, "m", 2, 10, 1));
        // The newest and the extras used last stay; the old route's only build is its newest.
        let expect: Vec<u8> = (0..8 - 1 - MOST_EXTRAS as u8).collect();
        assert_eq!(gone(&builds, Some(&["m"])), expect);
        // The build used last is the route's newest, whenever it was first written.
        builds[0].4 = 500;
        let went = gone(&builds, Some(&["m"]));
        assert!(!went.contains(&0) && went.len() == expect.len());
    }

    #[test]
    fn extras_go_before_the_folder_passes_its_cap_and_never_a_newest() {
        let half = MOST_BYTES / 2;
        // Two routes whose newest builds fill the cap, each with an older build.
        let builds = [
            (1, "m", 1, half, 10),
            (2, "m", 1, half, 9),
            (3, "m", 2, half, 8),
            (4, "m", 2, half, 7),
        ];
        assert_eq!(gone(&builds, Some(&["m"])), vec![2, 4]);
        // With room for one extra, the one used last stays.
        let small = [
            (1, "m", 1, half / 4, 10),
            (2, "m", 1, half, 9),
            (3, "m", 2, half / 4, 8),
            (4, "m", 2, half, 7),
        ];
        assert_eq!(gone(&small, Some(&["m"])), vec![4]);
    }

    #[test]
    fn what_no_readable_list_leads_to_and_strangers_go() {
        let (mut files, mut lists) = folder(&[(1, "m", 1, 10, 5), (2, "m", 2, 10, 6)]);
        // A result with no list, a list that could not be read (or of an older format), a list
        // whose result is gone, a half-written file and a stranger.
        files.push(Kept {
            name: name(7, BUILD_EXTENSION),
            bytes: 10,
            modified: 9,
        });
        files.push(Kept {
            name: name(8, DEPS_EXTENSION),
            bytes: 1,
            modified: 9,
        });
        files.retain(|f| f.name != name(2, BUILD_EXTENSION));
        files.push(Kept {
            name: format!("{}.bin.tmp", "a".repeat(64)),
            bytes: 5,
            modified: 9,
        });
        files.push(Kept {
            name: "notes.txt".into(),
            bytes: 5,
            modified: 9,
        });
        lists.retain(|l| l.name != name(8, DEPS_EXTENSION));
        let mut removed = to_remove(&files, &lists, None);
        removed.sort();
        let mut expect = vec![
            name(7, BUILD_EXTENSION),
            name(8, DEPS_EXTENSION),
            name(2, DEPS_EXTENSION),
            format!("{}.bin.tmp", "a".repeat(64)),
            "notes.txt".to_owned(),
        ];
        expect.sort();
        assert_eq!(removed, expect);
    }

    #[test]
    fn a_list_is_the_folders_only_under_the_name_its_inputs_make() {
        let key = cache_key(&inputs(), &reads());
        let bytes = encode_deps(&inputs(), &key, &route("night", 1), &COURSE, &reads());
        let (made_for, deps) = read_deps(&bytes).unwrap();
        let found = listed(&deps_name(&inputs()), &made_for, &deps).unwrap();
        assert_eq!(found.build, build_name(&key));
        assert_eq!(found.route, route("night", 1));
        assert_eq!(found.course, COURSE);
        assert!(listed(&name(1, DEPS_EXTENSION), &made_for, &deps).is_none());
    }
}
