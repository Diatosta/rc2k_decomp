//! What a built result is cached by: SHA-256 over everything the build depends on, so a hit is
//! the same bytes a rebuild would give (a run is deterministic: no clock, no random, no threads).
//!
//! The key has two steps. The inputs' key stands for what is known before running: the kind, the
//! API, the module, the game's host revision and the input block (stages, settings). The full key
//! adds the files the module read last time, each with its hash: a cached build is used only if
//! every one of them still hashes the same.

use rc2k_program::kind::Kind;
use sha2::{Digest as _, Sha256};
use std::fmt;

/// Bumped whenever the game's side changes what a run produces from the same inputs (a new `read`
/// allow-list, another way of answering): older cached builds are then not found.
pub const HOST_REVISION: u32 = 1;

/// A SHA-256 hash.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Digest(pub [u8; 32]);

impl Digest {
    /// The hash of `bytes`.
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// The hash as 64 lower-case hexadecimal digits.
    pub fn hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The first `n` hexadecimal digits (what the player is shown of a module).
    pub fn prefix(&self, n: usize) -> String {
        let mut hex = self.hex();
        hex.truncate(n);
        hex
    }

    /// The hash 64 hexadecimal digits spell (either case), or `None`.
    pub fn from_hex(text: &str) -> Option<Self> {
        rc2k_program::hex::hex_to_array(text).map(Self)
    }
}

impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Digest({})", self.prefix(12))
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.hex())
    }
}

/// The hash of a program's module.
pub type ModuleHash = Digest;

/// What a build is known by before it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InputsKey(pub Digest);

/// What a cached build is found by: the inputs and the files the module read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CacheKey(pub Digest);

/// What a kept build is a build of, whatever the program's version and the files were when it
/// was made: the mod and the request (the stages with their ways, the arguments and rules that
/// change the build, the document's name). The builds of one route are versions of one course.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RouteKey(pub Digest);

/// A file the module read in a run, by its game path, with the hash of what it got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFile {
    pub path: String,
    pub hash: Digest,
}

/// Feeds fields into a hash so that no two different field lists give the same bytes: each is
/// preceded by its length.
struct Fields(Sha256);

impl Fields {
    fn new(domain: &str) -> Self {
        let mut f = Self(Sha256::new());
        f.bytes(domain.as_bytes());
        f
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
    }

    fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    fn finish(self) -> Digest {
        Digest(self.0.finalize().into())
    }
}

/// The key of a build before it runs: the kind, the API version the module was built for, the
/// module, the game's `HOST_REVISION` and the input block's bytes.
pub fn inputs_key(kind: Kind, api: u32, module: &ModuleHash, input_block: &[u8]) -> InputsKey {
    let mut f = Fields::new("rc2k program inputs");
    f.u32(kind.code());
    f.u32(api);
    f.bytes(&module.0);
    f.u32(HOST_REVISION);
    f.bytes(input_block);
    InputsKey(f.finish())
}

/// The route a build of the mod `mod_id` is of: `request` is the input block with what changes
/// from one version of the course to the next left out (an editor's entries).
pub fn route_key(mod_id: &str, request: &[u8]) -> RouteKey {
    let mut f = Fields::new("rc2k program route");
    f.bytes(mod_id.as_bytes());
    f.bytes(request);
    RouteKey(f.finish())
}

/// The key of a build with the files its module read: the inputs' key and every file's path and
/// hash, in the order of the paths (the order they were read in does not matter).
pub fn cache_key(inputs: &InputsKey, reads: &[ReadFile]) -> CacheKey {
    let mut sorted: Vec<&ReadFile> = reads.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path).then(a.hash.cmp(&b.hash)));
    let mut f = Fields::new("rc2k program build");
    f.bytes(&inputs.0.0);
    f.u32(u32::try_from(sorted.len()).unwrap_or(u32::MAX));
    for read in sorted {
        f.bytes(read.path.as_bytes());
        f.bytes(&read.hash.0);
    }
    CacheKey(f.finish())
}

/// Whether the files a cached build was made from still hash as they did: `now` gives the hash of
/// the game file at a path, `None` when there is no such file.
pub fn reads_still_match(reads: &[ReadFile], mut now: impl FnMut(&str) -> Option<Digest>) -> bool {
    reads.iter().all(|r| now(&r.path) == Some(r.hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module() -> ModuleHash {
        Digest::of(b"module")
    }

    #[test]
    fn sha256_gives_the_standard_answers() {
        assert_eq!(
            Digest::of(b"").hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            Digest::of(b"abc").hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_hash_reads_back_from_its_hex() {
        let d = Digest::of(b"x");
        assert_eq!(Digest::from_hex(&d.hex()), Some(d));
        assert_eq!(Digest::from_hex(&d.hex().to_uppercase()), Some(d));
        assert_eq!(Digest::from_hex(&d.hex()[1..]), None);
        assert_eq!(Digest::from_hex(&format!("{}g", &d.hex()[1..])), None);
        assert_eq!(Digest::from_hex(&format!("é{}", &d.hex()[2..])), None);
        assert_eq!(d.prefix(8).len(), 8);
    }

    #[test]
    fn changing_any_input_changes_the_inputs_key() {
        let base = inputs_key(Kind::CourseBuilder, 1, &module(), b"block");
        assert_eq!(
            base,
            inputs_key(Kind::CourseBuilder, 1, &module(), b"block")
        );
        assert_ne!(
            base,
            inputs_key(Kind::CourseBuilder, 2, &module(), b"block")
        );
        assert_ne!(
            base,
            inputs_key(Kind::CourseBuilder, 1, &Digest::of(b"other"), b"block")
        );
        assert_ne!(
            base,
            inputs_key(Kind::CourseBuilder, 1, &module(), b"blocl")
        );
        assert_ne!(base, inputs_key(Kind::CourseBuilder, 1, &module(), b""));
    }

    #[test]
    fn the_fields_cannot_run_into_each_other() {
        let mut a = Fields::new("d");
        a.bytes(b"ab");
        a.bytes(b"c");
        let mut b = Fields::new("d");
        b.bytes(b"a");
        b.bytes(b"bc");
        assert_ne!(a.finish(), b.finish());
    }

    fn read(path: &str, content: &[u8]) -> ReadFile {
        ReadFile {
            path: path.into(),
            hash: Digest::of(content),
        }
    }

    #[test]
    fn the_full_key_follows_the_files_read_but_not_their_order() {
        let inputs = inputs_key(Kind::CourseBuilder, 1, &module(), b"block");
        let (a, b) = (read("levels\\a", b"1"), read("levels\\b", b"2"));
        let key = cache_key(&inputs, &[a.clone(), b.clone()]);
        assert_eq!(key, cache_key(&inputs, &[b.clone(), a.clone()]));
        assert_ne!(key, cache_key(&inputs, std::slice::from_ref(&a)));
        assert_ne!(key, cache_key(&inputs, &[]));
        assert_ne!(
            key,
            cache_key(&inputs, &[a.clone(), read("levels\\b", b"3")])
        );
        assert_ne!(key, cache_key(&inputs, &[a, read("levels\\c", b"2")]));
        let other = inputs_key(Kind::CourseBuilder, 1, &module(), b"blocl");
        assert_ne!(key, cache_key(&other, &[read("levels\\a", b"1"), b]));
    }

    #[test]
    fn a_cached_build_is_used_only_while_every_file_hashes_the_same() {
        let reads = [read("a", b"1"), read("b", b"2")];
        let files = |content: &'static [u8]| {
            move |path: &str| match path {
                "a" => Some(Digest::of(b"1")),
                "b" => Some(Digest::of(content)),
                _ => None,
            }
        };
        assert!(reads_still_match(&reads, files(b"2")));
        assert!(!reads_still_match(&reads, files(b"changed")));
        assert!(!reads_still_match(&reads, |_| None));
        assert!(reads_still_match(&[], |_| None));
    }
}
