//! A course program's result kept as files: the format of the two files a build is kept in, and
//! which of a folder's files to let go.
//!
//! A build is kept as a **list of reads** (`<inputs key>.deps`: every game file the program read in
//! the run, with the hash of what it got) and the **result** (`<build key>.bin`: the output block
//! the program returned). A later start whose inputs key is the same reads the list, hashes the
//! files again and, if each is what it was, takes the result named by the build key those
//! hashes make (`key::cache_key`). A run is deterministic, so a kept result is the one a new run
//! would give.
//!
//! Every read is bounded. A short, damaged, altered or other-version file is refused with its
//! reason (`CacheError`) and the caller runs the program instead; nothing is trusted but a file
//! whose own hash holds and whose key is the one asked for.

use super::host::FileError;
use super::key::{CacheKey, Digest, InputsKey, ReadFile};
use super::limits::{MAX_OUTPUT_BYTES, MAX_PATH_BYTES};
use sha2::{Digest as _, Sha256};
use std::fmt;

/// The files' format number: bumped when a layout here changes.
pub const FORMAT: u32 = 1;

/// The extension of a list of reads.
pub const DEPS_EXTENSION: &str = "deps";
/// The extension of a kept result.
pub const BUILD_EXTENSION: &str = "bin";

const DEPS_MAGIC: &[u8; 8] = b"RC2KPDEP";
const BUILD_MAGIC: &[u8; 8] = b"RC2KPBLD";

/// The most files a list of reads may name.
pub const MOST_READS: usize = 100_000;

/// The most results kept.
pub const MOST_BUILDS: usize = 8;
/// The most bytes the kept results may take together (the newest result is kept whatever its size).
pub const MOST_BYTES: u64 = 1 << 30;
/// The most lists of reads kept (they are small; one is kept for each inputs key that has been
/// built, and one whose result is gone is of no use).
pub const MOST_DEPS: usize = 64;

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

/// The list of reads of a build, as a file: it names the inputs key it is for and the build key
/// of the result it goes with.
pub fn encode_deps(inputs: &InputsKey, build: &CacheKey, reads: &[ReadFile]) -> Vec<u8> {
    let mut body = DEPS_MAGIC.to_vec();
    body.extend(FORMAT.to_le_bytes());
    body.extend(inputs.0.0);
    body.extend(build.0.0);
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
    pub reads: Vec<ReadFile>,
}

/// The list of reads in `bytes`, when it is a list made for `inputs`.
pub fn decode_deps(bytes: &[u8], inputs: &InputsKey) -> Result<Deps, CacheError> {
    let mut at = Cursor(unsealed(bytes)?);
    at.header(DEPS_MAGIC)?;
    if at.digest()? != inputs.0 {
        return Err(CacheError::new("is for other inputs"));
    }
    let kept = CacheKey(at.digest()?);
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
    Ok(Deps { kept, reads })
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
    /// When the file was written or last used, in seconds since a fixed time: a larger number
    /// is newer.
    pub modified: u64,
}

/// The names of the files to remove from a folder holding `files`: the results past the newest
/// `MOST_BUILDS` or past `MOST_BYTES` together (the newest is always kept), the lists of reads past
/// `MOST_DEPS`, and every file that is not one of the cache's (a half-written one).
pub fn to_remove(files: &[Kept]) -> Vec<String> {
    let mut out = Vec::new();
    let mut builds: Vec<&Kept> = Vec::new();
    let mut deps: Vec<&Kept> = Vec::new();
    for file in files {
        if !is_cache_name(&file.name) {
            out.push(file.name.clone());
        } else if file.name.ends_with(BUILD_EXTENSION) {
            builds.push(file);
        } else {
            deps.push(file);
        }
    }
    let newest_first = |a: &&Kept, b: &&Kept| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name));
    builds.sort_by(newest_first);
    deps.sort_by(newest_first);
    let mut total = 0u64;
    for (n, build) in builds.iter().enumerate() {
        total = total.saturating_add(build.bytes);
        if n >= MOST_BUILDS || (n > 0 && total > MOST_BYTES) {
            out.push(build.name.clone());
        }
    }
    out.extend(deps.iter().skip(MOST_DEPS).map(|d| d.name.clone()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::key::{cache_key, inputs_key};
    use rc2k_program::kind::Kind;

    fn inputs() -> InputsKey {
        inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"m"), b"input")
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
        let bytes = encode_deps(&inputs(), &key, &reads());
        let deps = decode_deps(&bytes, &inputs()).unwrap();
        assert_eq!(deps.kept, key);
        assert_eq!(deps.reads, reads());
    }

    #[test]
    fn a_list_for_other_inputs_is_refused() {
        let key = cache_key(&inputs(), &reads());
        let bytes = encode_deps(&inputs(), &key, &reads());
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
        body.extend(inputs().0.0);
        body.extend([0; 32]);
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

    fn kept(name: &str, bytes: u64, modified: u64) -> Kept {
        Kept {
            name: name.into(),
            bytes,
            modified,
        }
    }

    fn name(n: u8, extension: &str) -> String {
        format!("{n:02x}{}.{extension}", "0".repeat(62))
    }

    #[test]
    fn the_oldest_results_past_the_count_go_and_the_newest_stays() {
        let files: Vec<Kept> = (0..10)
            .map(|n| kept(&name(n, "bin"), 10, u64::from(n)))
            .collect();
        let gone = to_remove(&files);
        assert_eq!(gone.len(), 2);
        assert!(gone.contains(&name(0, "bin")) && gone.contains(&name(1, "bin")));
    }

    #[test]
    fn results_past_the_size_go_but_one_too_big_alone_stays() {
        let files = vec![
            kept(&name(1, "bin"), MOST_BYTES, 1),
            kept(&name(2, "bin"), MOST_BYTES, 2),
        ];
        assert_eq!(to_remove(&files), vec![name(1, "bin")]);
        let alone = vec![kept(&name(1, "bin"), MOST_BYTES * 2, 1)];
        assert!(to_remove(&alone).is_empty());
    }

    #[test]
    fn a_half_written_file_and_strangers_go() {
        let files = vec![
            kept(&format!("{}.bin.tmp", "a".repeat(64)), 5, 1),
            kept("notes.txt", 5, 1),
            kept(&name(1, "deps"), 5, 1),
        ];
        let gone = to_remove(&files);
        assert_eq!(gone.len(), 2);
        assert!(!gone.contains(&name(1, "deps")));
    }
}
