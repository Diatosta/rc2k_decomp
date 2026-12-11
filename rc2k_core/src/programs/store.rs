//! A mod program's own store: keys and values it reads when it starts and writes with the
//! `store_*` calls of the API, kept by the game in a file of its own for each mod. The rules
//! (which keys, how much) and the file's format are here; where the file lies and when it is
//! written is the game's.
//!
//! A program sees only its own store, never a path. The size is bounded (keys, key length, value
//! length, the whole), a key is lower-case letters, digits and `_ . -`, and the file carries a
//! hash of its content: a file that does not read back as written is refused with its reason, and
//! never taken for an empty store.
//!
//! Writes of one call are kept apart until the call ends well (`commit`); a call that fails,
//! runs out of time or gives a reply the game refuses is undone (`rollback`).

use super::key::Digest;
use rc2k_program::api::HostError;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// The most keys a store holds.
pub const MAX_KEYS: usize = 256;
/// The longest key, in bytes.
pub const MAX_KEY_BYTES: usize = 64;
/// The longest value, in bytes.
pub const MAX_VALUE_BYTES: usize = 16 << 10;
/// The most bytes of keys and values in all (the file is a little more).
pub const MAX_TOTAL_BYTES: usize = 64 << 10;
/// The most characters of the writer's name a store keeps (a mod's name is no longer).
pub const MAX_WRITER_CHARS: usize = 200;
/// The most bytes of the writer's name in the file (UTF-8: four bytes a character at most).
const MAX_WRITER_BYTES: usize = MAX_WRITER_CHARS * 4;
/// The longest a store's file can be: the header and the writer's name, a key's and a value's
/// lengths (5 bytes) for each key, the keys and values, and the hash.
pub const MAX_FILE_BYTES: u64 =
    (14 + MAX_WRITER_BYTES + MAX_KEYS * 5 + MAX_TOTAL_BYTES + HASH_BYTES) as u64;
/// The most writes (`put` and `delete`) one call makes.
pub const MAX_WRITES_PER_CALL: u32 = 64;

/// The first bytes of a store file.
const MAGIC: &[u8; 4] = b"RC2M";
/// The format the files are written in: format 1 plus the name of the mod that wrote it, after
/// the count.
const FORMAT: u32 = 2;
/// The first format, with no writer's name; still read, its writer unknown.
const FORMAT_UNNAMED: u32 = 1;
/// The length of the hash that ends the file.
const HASH_BYTES: usize = 32;

/// Whether `key` is one a store takes.
pub fn valid_key(key: &[u8]) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY_BYTES
        && key
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

/// What a store holds, and what the current call has changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModStore {
    entries: BTreeMap<String, Vec<u8>>,
    /// The name of the mod whose program wrote the store last (none: not known).
    writer: Option<String>,
    /// The entries (and whether the file was behind) as they were before the current call's first
    /// write: taken at that write, so a call that only reads copies nothing.
    before: Option<(BTreeMap<String, Vec<u8>>, bool)>,
    /// A call is running (`begin_call` .. `commit` / `rollback`).
    in_call: bool,
    writes: u32,
    /// What the file does not have yet.
    unsaved: bool,
}

/// Whose a store is, against the mod that opens it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Claim {
    /// Written by a mod of this name, or by none yet known (an older file or a new store).
    Own,
    /// Written by a mod of another name (the previous name): a different mod with the same id.
    Foreign(String),
}

impl ModStore {
    /// The mod `name` opens the store: its name is kept as the writer's, and a writer of another
    /// name is reported. A store with no name yet (new, or from the first file format) is the
    /// mod's; the name is then written with the next save, and a store that has nothing to
    /// write is not saved for the name alone, but one whose writer changed is (the clash is
    /// told once).
    pub fn claim(&mut self, name: &str) -> Claim {
        let name: String = name.chars().take(MAX_WRITER_CHARS).collect();
        let claim = match self.writer.as_deref() {
            Some(previous) if previous != name => Claim::Foreign(previous.to_owned()),
            _ => Claim::Own,
        };
        if self.writer.as_deref() != Some(name.as_str()) {
            if matches!(claim, Claim::Foreign(_)) {
                self.unsaved = true;
            }
            self.writer = Some(name);
        }
        claim
    }

    /// The name of the mod that wrote the store, when it is known.
    pub fn writer(&self) -> Option<&str> {
        self.writer.as_deref()
    }

    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// The bytes of the keys and values together.
    fn total(entries: &BTreeMap<String, Vec<u8>>) -> usize {
        entries.iter().map(|(k, v)| k.len() + v.len()).sum()
    }

    /// The value of `key`: `NotFound` when there is none, `BadArgument` for a key that is not one.
    pub fn get(&self, key: &[u8]) -> Result<&[u8], HostError> {
        if !valid_key(key) {
            return Err(HostError::BadArgument);
        }
        let key = std::str::from_utf8(key).map_err(|_| HostError::BadArgument)?;
        self.entries
            .get(key)
            .map(Vec::as_slice)
            .ok_or(HostError::NotFound)
    }

    /// The keys, in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// How many keys there are.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no keys.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// A call starts: its writes are counted from here and can be undone.
    pub fn begin_call(&mut self) {
        self.before = None;
        self.in_call = true;
        self.writes = 0;
    }

    /// The call's first write: the entries are kept as they are, to be given back by `rollback`.
    fn count_write(&mut self) -> Result<(), HostError> {
        if self.in_call && self.before.is_none() {
            self.before = Some((self.entries.clone(), self.unsaved));
        }
        if self.writes >= MAX_WRITES_PER_CALL {
            return Err(HostError::Quota);
        }
        self.writes += 1;
        Ok(())
    }

    /// Sets `key` to `value`. Refused: a key that is not one or a value over its limit
    /// (`BadArgument`, `TooBig`), a new key past the most keys or a total over the most (`TooBig`),
    /// more writes than a call may make (`Quota`).
    pub fn put(&mut self, key: &[u8], value: &[u8]) -> Result<(), HostError> {
        if !valid_key(key) {
            return Err(HostError::BadArgument);
        }
        if value.len() > MAX_VALUE_BYTES {
            return Err(HostError::TooBig);
        }
        let key = std::str::from_utf8(key).map_err(|_| HostError::BadArgument)?;
        self.count_write()?;
        let was = self.entries.get(key).map(|v| key.len() + v.len());
        if was.is_none() && self.entries.len() >= MAX_KEYS {
            return Err(HostError::TooBig);
        }
        if Self::total(&self.entries) - was.unwrap_or(0) + key.len() + value.len() > MAX_TOTAL_BYTES
        {
            return Err(HostError::TooBig);
        }
        if self.entries.get(key).is_none_or(|v| v != value) {
            self.entries.insert(key.to_owned(), value.to_vec());
            self.unsaved = true;
        }
        Ok(())
    }

    /// Takes `key` away (a key that is not there is fine).
    pub fn delete(&mut self, key: &[u8]) -> Result<(), HostError> {
        if !valid_key(key) {
            return Err(HostError::BadArgument);
        }
        let key = std::str::from_utf8(key).map_err(|_| HostError::BadArgument)?;
        self.count_write()?;
        if self.entries.remove(key).is_some() {
            self.unsaved = true;
        }
        Ok(())
    }

    /// The call ended well: its writes stay.
    pub fn commit(&mut self) {
        self.before = None;
        self.in_call = false;
    }

    /// The call did not end well: its writes are undone.
    pub fn rollback(&mut self) {
        if let Some((entries, unsaved)) = self.before.take() {
            self.entries = entries;
            // A write that is undone leaves the file as it was: nothing new to save.
            self.unsaved = unsaved;
        }
        self.in_call = false;
    }

    /// Whether the file is behind the store (there were writes since it was last `saved`).
    pub fn is_unsaved(&self) -> bool {
        self.unsaved && !self.in_call
    }

    /// The file has the store as it is.
    pub fn saved(&mut self) {
        self.unsaved = false;
    }

    /// The file does not have the store as it is (a write of it failed).
    pub fn mark_unsaved(&mut self) {
        self.unsaved = true;
    }

    /// The store as a file: `RC2M`, the format's version, the count, the writer's name (two bytes
    /// of length, the bytes), then each key (a byte of
    /// length, the bytes) and value (four bytes of length, the bytes), and the hash of all that.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + Self::total(&self.entries) + 8 * self.entries.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        let writer = self.writer.as_deref().unwrap_or_default().as_bytes();
        out.extend_from_slice(&(writer.len() as u16).to_le_bytes());
        out.extend_from_slice(writer);
        for (key, value) in &self.entries {
            out.push(key.len() as u8);
            out.extend_from_slice(key.as_bytes());
            out.extend_from_slice(&(value.len() as u32).to_le_bytes());
            out.extend_from_slice(value);
        }
        let hash = Digest::of(&out);
        out.extend_from_slice(&hash_bytes(&hash));
        out
    }

    /// The store a file holds, or why it is not one (the reason is shown to the player).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 + HASH_BYTES {
            return Err("the file is too short to be a store".to_owned());
        }
        if &bytes[..4] != MAGIC {
            return Err("the file is not a store (its first bytes are not RC2M)".to_owned());
        }
        let (body, hash) = bytes.split_at(bytes.len() - HASH_BYTES);
        if hash_bytes(&Digest::of(body)) != hash {
            return Err("the file's hash is not its content's: it is damaged".to_owned());
        }
        let number = |at: usize| -> Result<u32, String> {
            body.get(at..at + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or_else(|| "the file ends in the middle of a number".to_owned())
        };
        let version = number(4)?;
        if version != FORMAT && version != FORMAT_UNNAMED {
            return Err(format!(
                "the file is of format {version}; this game reads formats {FORMAT_UNNAMED} and {FORMAT}"
            ));
        }
        let count = number(8)? as usize;
        if count > MAX_KEYS {
            return Err(format!(
                "the file has {count} keys, more than the {MAX_KEYS} a store holds"
            ));
        }
        let mut at = 12;
        let mut writer = None;
        if version == FORMAT {
            let len = body
                .get(at..at + 2)
                .map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])))
                .ok_or("the file ends in the writer's name")?;
            at += 2;
            if len > MAX_WRITER_BYTES {
                return Err("the file has a writer's name longer than a name can be".to_owned());
            }
            let name = body
                .get(at..at + len)
                .ok_or("the file ends in the writer's name")?;
            at += len;
            let name = std::str::from_utf8(name)
                .map_err(|_| "the file's writer's name is not text".to_owned())?;
            writer = (!name.is_empty()).then(|| name.to_owned());
        }
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let key_len = usize::from(*body.get(at).ok_or("the file ends in a key")?);
            at += 1;
            let key = body.get(at..at + key_len).ok_or("the file ends in a key")?;
            at += key_len;
            if !valid_key(key) {
                return Err("the file has a key that is not a key of a store".to_owned());
            }
            let value_len = number(at)? as usize;
            at += 4;
            if value_len > MAX_VALUE_BYTES {
                return Err("the file has a value longer than a store's value".to_owned());
            }
            let value = body
                .get(at..at + value_len)
                .ok_or("the file ends in a value")?;
            at += value_len;
            let key = String::from_utf8_lossy(key).into_owned();
            if entries.insert(key, value.to_vec()).is_some() {
                return Err("the file has a key twice".to_owned());
            }
        }
        if at != body.len() {
            return Err("the file has bytes after its last entry".to_owned());
        }
        if Self::total(&entries) > MAX_TOTAL_BYTES {
            return Err(format!(
                "the file holds more than the {MAX_TOTAL_BYTES} bytes a store may"
            ));
        }
        Ok(Self {
            entries,
            writer,
            ..Self::default()
        })
    }
}

/// The hash's bytes.
fn hash_bytes(hash: &Digest) -> [u8; HASH_BYTES] {
    hash.0
}

/// A store the instance of a program and the game both reach.
#[derive(Clone, Debug, Default)]
pub struct SharedStore(Arc<Mutex<ModStore>>);

impl SharedStore {
    /// A shared store holding `store`.
    pub fn new(store: ModStore) -> Self {
        Self(Arc::new(Mutex::new(store)))
    }

    /// The store, locked.
    pub fn lock(&self) -> MutexGuard<'_, ModStore> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_plain_lower_case_names() {
        for good in ["money", "car.1", "a-b_c", &"k".repeat(MAX_KEY_BYTES)] {
            assert!(valid_key(good.as_bytes()), "{good}");
        }
        for bad in [
            "",
            "Money",
            "a b",
            "a/b",
            "é",
            &"k".repeat(MAX_KEY_BYTES + 1),
        ] {
            assert!(!valid_key(bad.as_bytes()), "{bad}");
        }
    }

    #[test]
    fn a_value_is_kept_read_back_and_taken_away() {
        let mut s = ModStore::new();
        assert_eq!(s.get(b"money"), Err(HostError::NotFound));
        s.put(b"money", b"20000").unwrap();
        assert_eq!(s.get(b"money"), Ok(&b"20000"[..]));
        assert!(s.is_unsaved());
        s.delete(b"money").unwrap();
        assert_eq!(s.get(b"money"), Err(HostError::NotFound));
        assert_eq!(s.get(b"Bad"), Err(HostError::BadArgument));
        assert_eq!(s.put(b"Bad", b""), Err(HostError::BadArgument));
    }

    #[test]
    fn the_sizes_are_bounded() {
        let mut s = ModStore::new();
        assert_eq!(
            s.put(b"v", &vec![0; MAX_VALUE_BYTES + 1]),
            Err(HostError::TooBig)
        );
        for n in 0..MAX_KEYS {
            s.begin_call();
            s.put(format!("k{n}").as_bytes(), b"x").unwrap();
            s.commit();
        }
        s.begin_call();
        assert_eq!(s.put(b"one-more", b"x"), Err(HostError::TooBig));
        // An old key may still change.
        s.put(b"k0", b"y").unwrap();
        s.rollback();
        let mut t = ModStore::new();
        for n in 0..4 {
            t.begin_call();
            t.put(format!("big{n}").as_bytes(), &vec![0; MAX_VALUE_BYTES - 8])
                .unwrap();
            t.commit();
        }
        t.begin_call();
        assert_eq!(t.put(b"over", &[0; 64]), Err(HostError::TooBig));
    }

    #[test]
    fn a_call_makes_a_bounded_number_of_writes() {
        let mut s = ModStore::new();
        s.begin_call();
        for n in 0..MAX_WRITES_PER_CALL {
            s.put(format!("k{n}").as_bytes(), b"x").unwrap();
        }
        assert_eq!(s.put(b"late", b"x"), Err(HostError::Quota));
        assert_eq!(s.delete(b"k0"), Err(HostError::Quota));
        s.commit();
        s.begin_call();
        s.delete(b"k0").unwrap();
    }

    #[test]
    fn a_call_that_ends_badly_leaves_the_store_as_it_was() {
        let mut s = ModStore::new();
        s.begin_call();
        s.put(b"money", b"1").unwrap();
        s.commit();
        s.begin_call();
        s.put(b"money", b"2").unwrap();
        s.put(b"car", b"x").unwrap();
        s.delete(b"money").unwrap();
        s.rollback();
        assert_eq!(s.get(b"money"), Ok(&b"1"[..]));
        assert_eq!(s.get(b"car"), Err(HostError::NotFound));
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn a_call_that_only_reads_copies_nothing_and_an_undone_write_leaves_the_file_current() {
        let mut s = ModStore::new();
        s.begin_call();
        s.put(b"money", b"1").unwrap();
        s.commit();
        s.saved();
        s.begin_call();
        assert!(s.get(b"money").is_ok());
        assert!(s.before.is_none());
        s.commit();
        assert!(!s.is_unsaved());
        s.begin_call();
        s.put(b"money", b"2").unwrap();
        assert!(s.before.is_some());
        s.rollback();
        assert!(!s.is_unsaved(), "nothing is new to the file");
        assert_eq!(s.get(b"money"), Ok(&b"1"[..]));
    }

    #[test]
    fn the_file_reads_back_as_written() {
        let mut s = ModStore::new();
        s.put(b"money", b"20000").unwrap();
        s.put(b"empty", b"").unwrap();
        let bytes = s.to_bytes();
        let back = ModStore::from_bytes(&bytes).unwrap();
        assert_eq!(back.get(b"money"), Ok(&b"20000"[..]));
        assert_eq!(back.get(b"empty"), Ok(&b""[..]));
        assert_eq!(back.len(), 2);
        assert!(
            ModStore::from_bytes(&ModStore::new().to_bytes())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_damaged_file_is_refused_with_a_reason() {
        let mut s = ModStore::new();
        s.put(b"money", b"20000").unwrap();
        let good = s.to_bytes();
        assert!(
            ModStore::from_bytes(&good[..10])
                .unwrap_err()
                .contains("short")
        );
        let mut flipped = good.clone();
        flipped[14] ^= 1;
        assert!(
            ModStore::from_bytes(&flipped)
                .unwrap_err()
                .contains("damaged")
        );
        let mut other = good.clone();
        other[0] = b'X';
        assert!(
            ModStore::from_bytes(&other)
                .unwrap_err()
                .contains("not a store")
        );
        // A hash that fits a content with a bad key.
        let mut body = good[..good.len() - HASH_BYTES].to_vec();
        body[15] = b'M';
        let hash = hash_bytes(&Digest::of(&body));
        body.extend_from_slice(&hash);
        assert!(ModStore::from_bytes(&body).unwrap_err().contains("key"));
        // A newer format.
        let mut body = good[..good.len() - HASH_BYTES].to_vec();
        body[4] = 9;
        let hash = hash_bytes(&Digest::of(&body));
        body.extend_from_slice(&hash);
        assert!(
            ModStore::from_bytes(&body)
                .unwrap_err()
                .contains("format 9")
        );
    }

    /// A store as the first format wrote it (no writer's name).
    fn unnamed_file(key: &str, value: &str) -> Vec<u8> {
        let mut out = b"RC2M".to_vec();
        out.extend_from_slice(&FORMAT_UNNAMED.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.push(key.len() as u8);
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(&(value.len() as u32).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
        let hash = hash_bytes(&Digest::of(&out));
        out.extend_from_slice(&hash);
        out
    }

    #[test]
    fn a_file_of_the_first_format_is_read_and_the_first_mod_to_open_it_is_its_writer() {
        let mut s = ModStore::from_bytes(&unnamed_file("money", "5")).unwrap();
        assert_eq!(s.get(b"money"), Ok(&b"5"[..]));
        assert_eq!(s.writer(), None);
        assert_eq!(s.claim("Career"), Claim::Own);
        assert_eq!(s.writer(), Some("Career"));
        // Written in the new format, the name with it.
        let back = ModStore::from_bytes(&s.to_bytes()).unwrap();
        assert_eq!(back.writer(), Some("Career"));
        assert_eq!(back.get(b"money"), Ok(&b"5"[..]));
    }

    #[test]
    fn a_store_opened_by_a_mod_of_another_name_is_reported_once_and_then_theirs() {
        let mut s = ModStore::new();
        assert_eq!(s.claim("Career"), Claim::Own);
        assert!(
            !s.is_unsaved(),
            "a new store is not written for its name alone"
        );
        s.put(b"money", b"5").unwrap();
        s.commit();
        let mut back = ModStore::from_bytes(&s.to_bytes()).unwrap();
        assert_eq!(back.claim("Career"), Claim::Own);
        assert!(!back.is_unsaved());
        assert_eq!(back.claim("Other"), Claim::Foreign("Career".into()));
        assert!(back.is_unsaved(), "the new writer is to be written");
        let mut again = ModStore::from_bytes(&back.to_bytes()).unwrap();
        assert_eq!(again.claim("Other"), Claim::Own);
        assert_eq!(again.get(b"money"), Ok(&b"5"[..]), "the data is kept");
    }

    #[test]
    fn a_long_name_is_cut_and_a_writer_name_that_is_not_text_is_refused() {
        let mut s = ModStore::new();
        s.claim(&"\u{20ac}".repeat(MAX_WRITER_CHARS + 50));
        assert_eq!(s.writer().unwrap().chars().count(), MAX_WRITER_CHARS);
        assert!((s.to_bytes().len() as u64) <= MAX_FILE_BYTES);
        let mut body = ModStore::new().to_bytes();
        body.truncate(body.len() - HASH_BYTES);
        body[12] = 1;
        body.insert(14, 0xff);
        let hash = hash_bytes(&Digest::of(&body));
        body.extend_from_slice(&hash);
        assert!(ModStore::from_bytes(&body).unwrap_err().contains("text"));
    }

    #[test]
    fn hostile_files_never_panic() {
        let mut s = ModStore::new();
        s.put(b"a", b"bc").unwrap();
        let good = s.to_bytes();
        for cut in 0..good.len() {
            assert!(ModStore::from_bytes(&good[..cut]).is_err());
        }
        for n in 0..good.len() - HASH_BYTES {
            let mut body = good[..good.len() - HASH_BYTES].to_vec();
            body[n] = body[n].wrapping_add(0x80);
            let hash = hash_bytes(&Digest::of(&body));
            body.extend_from_slice(&hash);
            let _ = ModStore::from_bytes(&body);
        }
    }
}
