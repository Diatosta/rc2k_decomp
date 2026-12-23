//! The game's answers to a program's calls (`rc2k_program::api`): `read`, `size`, `log`, `progress`,
//! `fail`, `query`, the store's `store_get`, `store_put` and `store_delete`, `set_handlers`, and the pictures'
//! `picture_read`, `text_pixels`, `text_box`, `picture_put` and `picture_drop`. The program's memory is a byte slice the runtime lends; every pointer and length the
//! program gives is checked against it (no sum wraps), every path against the overlay's rules and the
//! kind of job's folders, every count against the limits. A call never panics and never
//! touches anything but the slice it is lent, the files by the allow-list, and these counters; what
//! it cannot do it answers with an error code (`HostError`).
//!
//! The counts of a call (reads, bytes copied, log lines) start again at each call of the program
//! (`begin_call`); the host's small cache of files lasts as long as the instance does.

use super::control::Control;
use super::interface::draw::{FONT_ENDINGS, PICTURE_ENDINGS, is_own_file};
use super::key::{Digest, ReadFile};
use super::limits::{
    MAX_FILE_BYTES, MAX_HELD_FILE_BYTES, MAX_LOG_LINE_BYTES, MAX_LOG_LINES, MAX_PATH_BYTES,
    MAX_READ_BYTES, MAX_READ_CALLS, MAX_TOTAL_READ_BYTES,
};
use super::pictures::{self, PictureFailure, SharedPictures};
use super::reads::may_read;
use super::store::SharedStore;
use crate::gfx::mod_font::ModFont;
use crate::mods::overlay::checked_key;
use rc2k_program::api::{HostError, log_level};
use rc2k_program::kind::Kind;
use rc2k_program::limits::{
    MAX_FONT_FILE_BYTES, MAX_FONT_FILES, MAX_INTERFACE_OUTPUT_BYTES, MAX_PICTURE_FILE_BYTES,
};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// Why a game file could not be given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileError {
    /// No file answers to the path.
    NotFound,
    /// The file is longer than the most the host loads.
    TooBig,
    /// The file is there and could not be read (the reason). The program is never told "not
    /// found" for it: the call ends with the reason (`Host::take_unreadable`).
    Failed(String),
}

/// Where the game's files come from (the overlay: a mod's file first, then the game's own). The
/// key is a checked overlay key, lower case with `/`.
pub trait Files: Send {
    /// The whole file, at most `most` bytes.
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError>;
}

/// Why a query is not answered: the code the program sees, and the reason for the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryFailure {
    pub error: HostError,
    pub why: String,
}

/// What answers a program's `query` calls (`programs::answers::QueryService`). The host checks
/// the memory ranges and copies; the answerer checks the topic, the version, the arguments, the
/// class of the call and the call's budget.
pub trait Queries: Send {
    /// A call starts: the set-up (`setup`, with the larger budget) or a handler's.
    fn begin_call(&mut self, setup: bool);
    /// The answer to a query: a block of records.
    fn query(&mut self, topic: u32, version: u32, args: &[u8]) -> Result<Vec<u8>, QueryFailure>;
}

/// A line the program wrote to the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    pub level: u32,
    pub text: String,
}

/// A file the host holds.
struct Held {
    bytes: Arc<[u8]>,
    hash: Digest,
}

/// The state behind the calls of one instance of a program.
pub struct Host {
    files: Box<dyn Files>,
    control: Arc<Control>,
    queries: Option<Box<dyn Queries>>,
    /// The mod's own store (interface programs only; without one the `store_*` calls are not
    /// allowed).
    store: Option<SharedStore>,
    /// The job the current call is for: what its reads may reach (none: nothing).
    kind: Option<Kind>,
    held: HashMap<String, Held>,
    held_bytes: u64,
    read_calls: u32,
    copied: u64,
    log_lines: u32,
    log: Vec<LogLine>,
    failure: Option<String>,
    /// The file of this call that is there and could not be read, with the reason.
    unreadable: Option<String>,
    reads: Vec<ReadFile>,
    /// The list of registrations the program gave in this call with `set_handlers` (the last
    /// one, if it gave several), for the game to check when the call has returned.
    handlers: Option<Vec<u8>>,
    /// The pictures the program made (interface programs only; without the store the pictures'
    /// calls are not allowed).
    made: Option<SharedPictures>,
    /// The fonts of the mod the program has asked text pictures in, by their keys.
    fonts: HashMap<String, Arc<ModFont>>,
    /// The last picture answered (a file read or a text drawn) and what it was asked by: a program
    /// asks twice, for the size and then for the bytes.
    last_picture: Option<(PictureAsked, Arc<[u8]>)>,
}

/// What a picture answer was asked by: a picture file's key, or a font's key with the text and
/// the line's height.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PictureAsked {
    File(String),
    Text(String, String, u32),
}

/// The number a program gives `picture_put` in place of an id for a picture that is new.
const NEW_PICTURE: i32 = -1;

/// The place `range` names in a memory of `memory_len` bytes: the start and the length are checked
/// as 64-bit numbers, so their sum cannot wrap.
pub fn guest_range(memory_len: usize, ptr: u32, len: u32) -> Result<Range<usize>, HostError> {
    let end = u64::from(ptr) + u64::from(len);
    if end > memory_len as u64 {
        return Err(HostError::BadRange);
    }
    Ok(ptr as usize..end as usize)
}

/// The text a program gave for the log or as a reason: lossy UTF-8, control characters turned into
/// `?`, at most `MAX_LOG_LINE_BYTES` (cut at a character).
pub fn printable(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().min(MAX_LOG_LINE_BYTES));
    for c in String::from_utf8_lossy(bytes).chars() {
        let c = if c.is_control() { '?' } else { c };
        if text.len() + c.len_utf8() > MAX_LOG_LINE_BYTES {
            break;
        }
        text.push(c);
    }
    text
}

impl Host {
    pub fn new(files: Box<dyn Files>, control: Arc<Control>) -> Self {
        Self {
            files,
            control,
            queries: None,
            store: None,
            kind: None,
            held: HashMap::new(),
            held_bytes: 0,
            read_calls: 0,
            copied: 0,
            log_lines: 0,
            log: Vec::new(),
            failure: None,
            unreadable: None,
            reads: Vec::new(),
            handlers: None,
            made: None,
            fonts: HashMap::new(),
            last_picture: None,
        }
    }

    pub fn control(&self) -> &Control {
        &self.control
    }

    /// What answers the program's `query` calls. Without one every query is not allowed.
    pub fn set_queries(&mut self, queries: Box<dyn Queries>) {
        self.queries = Some(queries);
    }

    /// The store the program's `store_*` calls reach.
    pub fn set_store(&mut self, store: SharedStore) {
        self.store = Some(store);
    }

    /// The store of the pictures the program makes (`picture_put`, `picture_drop`); with it the
    /// program may also read its mod's pictures and draw text in its fonts.
    pub fn set_pictures(&mut self, made: SharedPictures) {
        self.made = Some(made);
    }

    /// A call of the program starts, for the job `kind` (none for the program's set-up): the counts
    /// start again, the failure text and the list of files read are cleared.
    pub fn begin_call(&mut self, kind: Option<Kind>) {
        self.kind = kind;
        if let Some(queries) = &mut self.queries {
            queries.begin_call(kind.is_none());
        }
        if let Some(store) = &self.store {
            store.lock().begin_call();
        }
        self.read_calls = 0;
        self.copied = 0;
        self.log_lines = 0;
        self.failure = None;
        self.unreadable = None;
        self.reads.clear();
        self.handlers = None;
    }

    /// The list of registrations the program gave in this call (`set_handlers`), if it gave one.
    pub fn take_handlers(&mut self) -> Option<Vec<u8>> {
        self.handlers.take()
    }

    /// The reason the program gave with `fail` in this call, if it did.
    pub fn take_failure(&mut self) -> Option<String> {
        self.failure.take()
    }

    /// Whether a file this call asked for is there and could not be read. The call must then end
    /// at once and be refused with `take_unreadable`'s reason: the code the program was answered
    /// with says "not found", which is not true and must not be acted on.
    pub fn met_unreadable(&self) -> bool {
        self.unreadable.is_some()
    }

    /// The file of this call that could not be read, with the reason, if there was one.
    pub fn take_unreadable(&mut self) -> Option<String> {
        self.unreadable.take()
    }

    /// The lines written since the last time, oldest first.
    pub fn take_log(&mut self) -> Vec<LogLine> {
        std::mem::take(&mut self.log)
    }

    /// Puts lines back that were taken too early, before the ones written since.
    pub fn keep_log(&mut self, mut lines: Vec<LogLine>) {
        lines.append(&mut self.log);
        self.log = lines;
    }

    /// The files read in this call, each once with the hash of what was read, in the order first
    /// read.
    pub fn reads(&self) -> &[ReadFile] {
        &self.reads
    }

    /// How many `read` and `size` calls this call made, and how many bytes the reads copied.
    pub fn read_counts(&self) -> (u32, u64) {
        (self.read_calls, self.copied)
    }

    /// The key of the path at `range` of the memory, when it is one the call may read.
    fn key_at(&self, memory: &[u8], ptr: u32, len: u32) -> Result<String, HostError> {
        let range = guest_range(memory.len(), ptr, len)?;
        if range.len() > MAX_PATH_BYTES {
            return Err(HostError::BadPath);
        }
        let text = std::str::from_utf8(&memory[range]).map_err(|_| HostError::BadPath)?;
        let key = checked_key(text).map_err(|_| HostError::BadPath)?;
        match self.kind {
            Some(kind) if may_read(kind, &key) => Ok(key),
            _ => Err(HostError::NotAllowed),
        }
    }

    /// Counts one more `read` or `size` call.
    fn count_call(&mut self) -> Result<(), HostError> {
        if self.read_calls >= MAX_READ_CALLS {
            return Err(HostError::QuotaUsed);
        }
        self.read_calls += 1;
        Ok(())
    }

    /// The file `key`, from the host's own hold or loaded; noted in the call's reads.
    fn file(&mut self, key: &str) -> Result<Arc<[u8]>, HostError> {
        if let Some(held) = self.held.get(key) {
            let (bytes, hash) = (held.bytes.clone(), held.hash);
            self.note_read(key, hash);
            return Ok(bytes);
        }
        let loaded = match self.files.load(key, MAX_FILE_BYTES) {
            Ok(loaded) => loaded,
            Err(FileError::NotFound) => return Err(HostError::NotFound),
            Err(FileError::TooBig) => return Err(HostError::TooBig),
            Err(FileError::Failed(why)) => {
                self.unreadable
                    .get_or_insert_with(|| format!("{key} could not be read: {why}"));
                return Err(HostError::NotFound);
            }
        };
        if loaded.len() as u64 > MAX_FILE_BYTES {
            return Err(HostError::TooBig);
        }
        let hash = Digest::of(&loaded);
        let bytes: Arc<[u8]> = loaded.into();
        let len = bytes.len() as u64;
        if len <= MAX_HELD_FILE_BYTES {
            if self.held_bytes + len > MAX_HELD_FILE_BYTES {
                self.held.clear();
                self.held_bytes = 0;
            }
            self.held_bytes += len;
            self.held.insert(
                key.to_owned(),
                Held {
                    bytes: bytes.clone(),
                    hash,
                },
            );
        }
        self.note_read(key, hash);
        Ok(bytes)
    }

    fn note_read(&mut self, key: &str, hash: Digest) {
        if !self.reads.iter().any(|r| r.path == key) {
            self.reads.push(ReadFile {
                path: key.to_owned(),
                hash,
            });
        }
    }

    /// `read(path_ptr, path_len, offset, dst_ptr, dst_len)`: the bytes copied, or an error's code.
    pub fn read(
        &mut self,
        memory: &mut [u8],
        path: (u32, u32),
        offset: u64,
        dst: (u32, u32),
    ) -> i32 {
        match self.try_read(memory, path, offset, dst) {
            Ok(copied) => i32::try_from(copied).unwrap_or(HostError::TooBig.code()),
            Err(e) => e.code(),
        }
    }

    fn try_read(
        &mut self,
        memory: &mut [u8],
        path: (u32, u32),
        offset: u64,
        dst: (u32, u32),
    ) -> Result<usize, HostError> {
        self.count_call()?;
        let dst = guest_range(memory.len(), dst.0, dst.1)?;
        let key = self.key_at(memory, path.0, path.1)?;
        if dst.len() as u64 > MAX_READ_BYTES {
            return Err(HostError::TooBig);
        }
        let file = self.file(&key)?;
        let from = usize::try_from(offset).map_or(file.len(), |o| o.min(file.len()));
        let n = dst.len().min(file.len() - from);
        if self.copied + n as u64 > MAX_TOTAL_READ_BYTES {
            return Err(HostError::TooBig);
        }
        memory[dst.start..dst.start + n].copy_from_slice(&file[from..from + n]);
        self.copied += n as u64;
        Ok(n)
    }

    /// `size(path_ptr, path_len)`: the file's size, or an error's code.
    pub fn size(&mut self, memory: &[u8], path: (u32, u32)) -> i64 {
        let answer = self
            .count_call()
            .and_then(|()| self.key_at(memory, path.0, path.1))
            .and_then(|key| self.file(&key));
        match answer {
            Ok(file) => file.len() as i64,
            Err(e) => i64::from(e.code()),
        }
    }

    /// `log(level, ptr, len)`: 0, or an error's code. A line past the call's limit is not kept.
    pub fn log(&mut self, memory: &[u8], level: u32, text: (u32, u32)) -> i32 {
        let answer = (|| {
            if level > log_level::DEBUG {
                return Err(HostError::BadArgument);
            }
            let range = guest_range(memory.len(), text.0, text.1)?;
            if self.log_lines >= MAX_LOG_LINES {
                return Err(HostError::QuotaUsed);
            }
            self.log_lines += 1;
            // Only the start of a long line is looked at.
            let shown = &memory[range.start..range.end.min(range.start + 4 * MAX_LOG_LINE_BYTES)];
            self.log.push(LogLine {
                level,
                text: printable(shown),
            });
            Ok(())
        })();
        answer.map_or_else(HostError::code, |()| 0)
    }

    /// A line for the log from the game on the program's behalf; it counts as one of the call's lines.
    fn note(&mut self, level: u32, text: String) {
        if self.log_lines < MAX_LOG_LINES {
            self.log_lines += 1;
            self.log.push(LogLine {
                level,
                text: printable(text.as_bytes()),
            });
        }
    }

    /// `query(topic, version, args_ptr, args_len, dst_ptr, dst_len)`: the answer's length, copied to
    /// `dst`, or an error's code. The answer is made whole first and refused when it does not fit.
    pub fn query(
        &mut self,
        memory: &mut [u8],
        topic: u32,
        version: u32,
        args: (u32, u32),
        dst: (u32, u32),
    ) -> i32 {
        match self.try_query(memory, topic, version, args, dst) {
            Ok(n) => i32::try_from(n).unwrap_or(HostError::TooBig.code()),
            Err(e) => e.code(),
        }
    }

    fn try_query(
        &mut self,
        memory: &mut [u8],
        topic: u32,
        version: u32,
        args: (u32, u32),
        dst: (u32, u32),
    ) -> Result<usize, HostError> {
        let args = guest_range(memory.len(), args.0, args.1)?;
        let dst = guest_range(memory.len(), dst.0, dst.1)?;
        let Some(queries) = &mut self.queries else {
            return Err(HostError::NotAllowed);
        };
        // The arguments are read where they lie: the program chooses their length (up to its whole
        // memory), and the answerer refuses a long one by its length alone.
        let answer = match queries.query(topic, version, &memory[args]) {
            Ok(answer) => answer,
            Err(QueryFailure { error, why }) => {
                self.note(log_level::WARN, format!("the game refused a query: {why}"));
                return Err(error);
            }
        };
        if answer.len() > dst.len() {
            self.note(
                log_level::WARN,
                format!(
                    "the answer to a query is {} bytes, which does not fit the {} the program gave room for",
                    answer.len(),
                    dst.len()
                ),
            );
            return Err(HostError::TooBig);
        }
        memory[dst.start..dst.start + answer.len()].copy_from_slice(&answer);
        Ok(answer.len())
    }

    /// `store_get(key_ptr, key_len, dst_ptr, dst_len)`: the value's length, copied to `dst`, or an
    /// error's code.
    pub fn store_get(&mut self, memory: &mut [u8], key: (u32, u32), dst: (u32, u32)) -> i32 {
        let answer = (|| {
            let key = guest_range(memory.len(), key.0, key.1)?;
            let dst = guest_range(memory.len(), dst.0, dst.1)?;
            let store = self.store.as_ref().ok_or(HostError::NotAllowed)?.lock();
            let value = store.get(&memory[key])?;
            if value.len() > dst.len() {
                return Err(HostError::TooBig);
            }
            let len = value.len();
            memory[dst.start..dst.start + len].copy_from_slice(value);
            Ok(len as i32)
        })();
        answer.unwrap_or_else(HostError::code)
    }

    /// `store_put(key_ptr, key_len, value_ptr, value_len)`: 0 or an error's code.
    pub fn store_put(&mut self, memory: &[u8], key: (u32, u32), value: (u32, u32)) -> i32 {
        let answer = (|| {
            let key = guest_range(memory.len(), key.0, key.1)?;
            let value = guest_range(memory.len(), value.0, value.1)?;
            let mut store = self.store.as_ref().ok_or(HostError::NotAllowed)?.lock();
            store.put(&memory[key], &memory[value])
        })();
        answer.map_or_else(HostError::code, |()| 0)
    }

    /// `store_delete(key_ptr, key_len)`: 0 or an error's code.
    pub fn store_delete(&mut self, memory: &[u8], key: (u32, u32)) -> i32 {
        let answer = (|| {
            let key = guest_range(memory.len(), key.0, key.1)?;
            let mut store = self.store.as_ref().ok_or(HostError::NotAllowed)?.lock();
            store.delete(&memory[key])
        })();
        answer.map_or_else(HostError::code, |()| 0)
    }

    /// `set_handlers(block_ptr, block_len)`: 0 or an error's code. Only a handler of an interface
    /// program may give a new list (not its set-up, whose answer is the list, nor a course
    /// builder, whose one job is fixed); the block is kept as it is and checked when the call
    /// has returned.
    pub fn set_handlers(&mut self, memory: &[u8], block: (u32, u32)) -> i32 {
        let answer = (|| {
            let block = guest_range(memory.len(), block.0, block.1)?;
            if self.kind != Some(Kind::Interface) {
                return Err(HostError::NotAllowed);
            }
            if block.len() > MAX_INTERFACE_OUTPUT_BYTES {
                return Err(HostError::TooBig);
            }
            self.handlers = Some(memory[block].to_vec());
            Ok(())
        })();
        answer.map_or_else(HostError::code, |()| 0)
    }

    /// The key of the mod's own file at `path` of the memory, when it is one with one of
    /// `endings` and the program is one that has pictures.
    fn own_key(
        &self,
        memory: &[u8],
        path: (u32, u32),
        endings: &[&str],
    ) -> Result<String, HostError> {
        let range = guest_range(memory.len(), path.0, path.1)?;
        if self.made.is_none() {
            return Err(HostError::NotAllowed);
        }
        if range.len() > MAX_PATH_BYTES {
            return Err(HostError::BadPath);
        }
        let text = std::str::from_utf8(&memory[range]).map_err(|_| HostError::BadPath)?;
        if !is_own_file(text, endings) {
            return Err(HostError::BadPath);
        }
        Ok(text.to_owned())
    }

    /// The mod's own file `key`, at most `most` bytes; not kept (what is made of it is).
    fn own_file(&mut self, key: &str, most: u64) -> Result<Vec<u8>, HostError> {
        match self.files.load(key, most) {
            Ok(loaded) if loaded.len() as u64 > most => Err(HostError::TooBig),
            Ok(loaded) => Ok(loaded),
            Err(FileError::NotFound) => Err(HostError::NotFound),
            Err(FileError::TooBig) => Err(HostError::TooBig),
            Err(FileError::Failed(why)) => {
                self.unreadable
                    .get_or_insert_with(|| format!("{key} could not be read: {why}"));
                Err(HostError::NotFound)
            }
        }
    }

    /// Says in the log why a picture was refused, and gives the code.
    fn refuse_picture(&mut self, failure: PictureFailure) -> HostError {
        self.note(
            log_level::WARN,
            format!("the game refused a picture: {}", failure.why),
        );
        failure.error
    }

    /// Says in the log that a file of the mod could not be had, and gives the code.
    fn refuse_file(&mut self, key: &str, error: HostError, most: u64) -> HostError {
        let why = match error {
            HostError::TooBig => format!("{key} is more than {most} bytes"),
            _ => format!("{key} is not in the mod"),
        };
        self.note(
            log_level::WARN,
            format!("the game refused a picture: {why}"),
        );
        error
    }

    /// Copies a picture answer to `dst` when it fits, and says how many bytes it is: a program
    /// asks with no room for the size.
    fn give_picture(
        &mut self,
        memory: &mut [u8],
        dst: Range<usize>,
        answer: &[u8],
    ) -> Result<usize, HostError> {
        if answer.len() <= dst.len() {
            if self.copied + answer.len() as u64 > MAX_TOTAL_READ_BYTES {
                return Err(HostError::TooBig);
            }
            memory[dst.start..dst.start + answer.len()].copy_from_slice(answer);
            self.copied += answer.len() as u64;
        }
        Ok(answer.len())
    }

    /// `picture_read(path_ptr, path_len, dst_ptr, dst_len)`: the bytes of the answer (the
    /// picture's pixels, then its width and height), copied to `dst` when it has the room, or an error's
    /// code.
    pub fn picture_read(&mut self, memory: &mut [u8], path: (u32, u32), dst: (u32, u32)) -> i32 {
        let answer = (|| {
            let dst = guest_range(memory.len(), dst.0, dst.1)?;
            let key = self.own_key(memory, path, PICTURE_ENDINGS)?;
            self.count_call()?;
            let asked = PictureAsked::File(key.clone());
            let bytes = match &self.last_picture {
                Some((last, bytes)) if *last == asked => bytes.clone(),
                _ => {
                    let file = self
                        .own_file(&key, MAX_PICTURE_FILE_BYTES)
                        .map_err(|e| self.refuse_file(&key, e, MAX_PICTURE_FILE_BYTES))?;
                    let picture = pictures::read_png(&key, &file)
                        .map_err(|failure| self.refuse_picture(failure))?;
                    let bytes: Arc<[u8]> = pictures::answer_bytes(&picture).into();
                    self.last_picture = Some((asked, bytes.clone()));
                    bytes
                }
            };
            self.give_picture(memory, dst, &bytes)
        })();
        match answer {
            Ok(n) => i32::try_from(n).unwrap_or(HostError::TooBig.code()),
            Err(e) => e.code(),
        }
    }

    /// The mod's font `key`, read and checked the first time it is asked for.
    fn font(&mut self, key: &str) -> Result<Arc<ModFont>, HostError> {
        if let Some(font) = self.fonts.get(key) {
            return Ok(font.clone());
        }
        if self.fonts.len() >= MAX_FONT_FILES {
            return Err(self.refuse_picture(PictureFailure {
                error: HostError::QuotaUsed,
                why: format!(
                    "the font {key}: the program uses {MAX_FONT_FILES} font files already"
                ),
            }));
        }
        let file = self
            .own_file(key, MAX_FONT_FILE_BYTES)
            .map_err(|e| self.refuse_file(key, e, MAX_FONT_FILE_BYTES))?;
        let font =
            pictures::read_font(key, file).map_err(|failure| self.refuse_picture(failure))?;
        let font = Arc::new(font);
        self.fonts.insert(key.to_owned(), font.clone());
        Ok(font)
    }

    /// `text_pixels(font_ptr, font_len, text_ptr, text_len, height, dst_ptr, dst_len)`: the bytes
    /// of the answer (the picture of the line of text: its pixels, then its width and height), copied to
    /// `dst` when it has the room, or an error's code.
    pub fn text_pixels(
        &mut self,
        memory: &mut [u8],
        font: (u32, u32),
        text: (u32, u32),
        height: u32,
        dst: (u32, u32),
    ) -> i32 {
        let answer = (|| {
            let dst = guest_range(memory.len(), dst.0, dst.1)?;
            let text = guest_range(memory.len(), text.0, text.1)?;
            let key = self.own_key(memory, font, FONT_ENDINGS)?;
            self.count_call()?;
            // Only the start of a long text is looked at: it is refused by its length.
            let shown = &memory[text.start..text.end.min(text.start + MAX_LOG_LINE_BYTES)];
            let Ok(text) = std::str::from_utf8(shown) else {
                return Err(HostError::BadArgument);
            };
            let asked = PictureAsked::Text(key.clone(), text.to_owned(), height);
            let bytes = match &self.last_picture {
                Some((last, bytes)) if *last == asked => bytes.clone(),
                _ => {
                    pictures::check_text_picture(text, height)
                        .map_err(|failure| self.refuse_picture(failure))?;
                    let font = self.font(&key)?;
                    let picture = pictures::text_picture(&key, &font, text, height)
                        .map_err(|failure| self.refuse_picture(failure))?;
                    let bytes: Arc<[u8]> = pictures::answer_bytes(&picture).into();
                    self.last_picture = Some((asked, bytes.clone()));
                    bytes
                }
            };
            self.give_picture(memory, dst, &bytes)
        })();
        match answer {
            Ok(n) => i32::try_from(n).unwrap_or(HostError::TooBig.code()),
            Err(e) => e.code(),
        }
    }

    /// `text_box(font_ptr, font_len, text_ptr, text_len, dst_ptr, dst_len)`: the bytes of the
    /// answer (where the line of text lies and what its letters cover: `TextBox::BYTES` bytes),
    /// copied to `dst` when it has the room, or an error's code.
    pub fn text_box(
        &mut self,
        memory: &mut [u8],
        font: (u32, u32),
        text: (u32, u32),
        dst: (u32, u32),
    ) -> i32 {
        let answer = (|| {
            let dst = guest_range(memory.len(), dst.0, dst.1)?;
            let text = guest_range(memory.len(), text.0, text.1)?;
            let key = self.own_key(memory, font, FONT_ENDINGS)?;
            self.count_call()?;
            // Only the start of a long text is looked at: it is refused by its length.
            let shown = &memory[text.start..text.end.min(text.start + MAX_LOG_LINE_BYTES)];
            let Ok(text) = std::str::from_utf8(shown) else {
                return Err(HostError::BadArgument);
            };
            pictures::check_measured_text(text).map_err(|failure| self.refuse_picture(failure))?;
            let font = self.font(&key)?;
            let measured = pictures::text_box(&key, &font, text)
                .map_err(|failure| self.refuse_picture(failure))?;
            let bytes = measured.to_bytes();
            if bytes.len() <= dst.len() {
                memory[dst.start..dst.start + bytes.len()].copy_from_slice(&bytes);
            }
            Ok(bytes.len())
        })();
        match answer {
            Ok(n) => i32::try_from(n).unwrap_or(HostError::TooBig.code()),
            Err(e) => e.code(),
        }
    }

    /// `picture_put(id, width, height, ptr, len)`: the picture's id, or an error's code.
    pub fn picture_put(
        &mut self,
        memory: &[u8],
        id: i32,
        size: (u32, u32),
        pixels: (u32, u32),
    ) -> i32 {
        let answer = (|| {
            let pixels = guest_range(memory.len(), pixels.0, pixels.1)?;
            let made = self.made.clone().ok_or(HostError::NotAllowed)?;
            let id = match id {
                NEW_PICTURE => None,
                id => Some(u32::try_from(id).map_err(|_| HostError::BadArgument)?),
            };
            let put = made
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .put(id, size.0, size.1, &memory[pixels]);
            put.map_err(|failure| self.refuse_picture(failure))
        })();
        match answer {
            Ok(id) => i32::try_from(id).unwrap_or(HostError::BadArgument.code()),
            Err(e) => e.code(),
        }
    }

    /// `picture_drop(id)`: 0, or an error's code.
    pub fn picture_drop(&mut self, id: i32) -> i32 {
        let answer = (|| {
            let made = self.made.clone().ok_or(HostError::NotAllowed)?;
            let id = u32::try_from(id).map_err(|_| HostError::NotKept)?;
            let dropped = made
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .drop_picture(id);
            dropped.map_err(|failure| self.refuse_picture(failure))
        })();
        answer.map_or_else(HostError::code, |()| 0)
    }

    /// `progress(done, total)`: 1 when the player cancelled, else 0, or an error's code.
    pub fn progress(&mut self, done: u32, total: u32) -> i32 {
        if done > total {
            return HostError::BadArgument.code();
        }
        self.control.set_progress(done, total);
        i32::from(self.control.is_cancelled())
    }

    /// `fail(ptr, len)`: 0, or an error's code. The reason is kept for the call's end.
    pub fn fail(&mut self, memory: &[u8], text: (u32, u32)) -> i32 {
        match guest_range(memory.len(), text.0, text.1) {
            Ok(range) => {
                let shown =
                    &memory[range.start..range.end.min(range.start + 4 * MAX_LOG_LINE_BYTES)];
                self.failure = Some(printable(shown));
                0
            }
            Err(e) => e.code(),
        }
    }
}

/// Why the output a program gave cannot be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputError {
    /// The place the pointer and length were written is not inside the memory.
    NoAnswer,
    /// The output's range is not inside the memory.
    OutsideMemory,
    /// The output is longer than the most a call may give.
    TooLong(u64),
}

/// The output a call gave: the pointer and length (two little-endian `u32`) written at `at`, checked
/// against the memory and `most`. The range is of the output's bytes and the pair is what to give
/// back to the program to free.
pub fn output_at(
    memory: &[u8],
    at: u32,
    most: usize,
) -> Result<(Range<usize>, (u32, u32)), OutputError> {
    let place = guest_range(memory.len(), at, 8).map_err(|_| OutputError::NoAnswer)?;
    let (ptr, len) = {
        let pair = &memory[place];
        let word = |i: usize| u32::from_le_bytes([pair[i], pair[i + 1], pair[i + 2], pair[i + 3]]);
        (word(0), word(4))
    };
    if len as usize > most || (len as u64) > most as u64 {
        return Err(OutputError::TooLong(u64::from(len)));
    }
    let range = guest_range(memory.len(), ptr, len).map_err(|_| OutputError::OutsideMemory)?;
    Ok((range, (ptr, len)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Files in a table.
    struct Table(Vec<(&'static str, Vec<u8>)>, u32);

    impl Files for Table {
        fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
            self.1 += 1;
            let (_, bytes) = self
                .0
                .iter()
                .find(|(k, _)| *k == key)
                .ok_or(FileError::NotFound)?;
            if bytes.len() as u64 > most {
                return Err(FileError::TooBig);
            }
            Ok(bytes.clone())
        }
    }

    const LEVEL: &str = "files/levels/level41/localdat";

    fn host(kind: Option<Kind>) -> Host {
        let files = Table(vec![(LEVEL, (0..=255u8).collect())], 0);
        let mut host = Host::new(Box::new(files), Arc::new(Control::new()));
        host.begin_call(kind);
        host
    }

    fn memory_with(path: &str) -> Vec<u8> {
        let mut m = vec![0u8; 4096];
        m[..path.len()].copy_from_slice(path.as_bytes());
        m
    }

    fn read(h: &mut Host, m: &mut [u8], path_len: usize, offset: u64, dst_len: u32) -> i32 {
        h.read(m, (0, path_len as u32), offset, (1024, dst_len))
    }

    /// A host of an interface program whose mod holds a picture of 2 by 1 pixels, a file that
    /// is no picture, one that is no font and a font (the sample mod Dash HUD's, which the
    /// repository makes itself: a line 12 parts high, each glyph 8 parts wide).
    fn picture_host() -> (Host, SharedPictures) {
        let font = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mods/dash_hud/programs/digits.ttf"
        ));
        let png = crate::gfx::png_write::encode_rgba(2, 1, &[1, 2, 3, 4, 5, 6, 7, 255]).unwrap();
        let files = Table(
            vec![
                ("programs/dial.png", png),
                ("programs/bad.png", b"not a picture".to_vec()),
                ("programs/bad.ttf", b"not a font".to_vec()),
                ("programs/digits.ttf", font.to_vec()),
            ],
            0,
        );
        let mut host = Host::new(Box::new(files), Arc::new(Control::new()));
        let made = SharedPictures::default();
        host.set_pictures(made.clone());
        host.begin_call(Some(Kind::Interface));
        (host, made)
    }

    #[test]
    fn a_picture_of_the_mod_is_asked_for_its_size_and_then_read_as_pixels() {
        let (mut h, _) = picture_host();
        let path = "programs/dial.png";
        let mut m = memory_with(path);
        let len = path.len() as u32;
        // With no room the answer is only its size: 8 bytes of pixels, 8 of width and height.
        assert_eq!(h.picture_read(&mut m, (0, len), (1024, 0)), 16);
        assert_eq!(m[1024..1040], [0; 16]);
        assert_eq!(h.picture_read(&mut m, (0, len), (1024, 16)), 16);
        assert_eq!(m[1024..1032], [1, 2, 3, 4, 5, 6, 7, 255]);
        assert_eq!(m[1032..1040], [2, 0, 0, 0, 1, 0, 0, 0]);
        // The file was read and decoded once for the two calls.
        assert!(h.take_log().is_empty());
    }

    #[test]
    fn a_file_that_is_no_picture_is_refused_with_a_code_and_words_in_the_log() {
        let (mut h, _) = picture_host();
        let ask = |h: &mut Host, path: &str| {
            let mut m = memory_with(path);
            h.picture_read(&mut m, (0, path.len() as u32), (1024, 64))
        };
        assert_eq!(
            ask(&mut h, "programs/bad.png"),
            HostError::BadArgument.code()
        );
        assert_eq!(ask(&mut h, "programs/none.png"), HostError::NotFound.code());
        for path in [
            "dial.png",
            "programs/../dial.png",
            "programs/dial.jpg",
            "files/a/x.png",
        ] {
            assert_eq!(ask(&mut h, path), HostError::BadPath.code(), "{path}");
        }
        let log = h.take_log();
        assert!(log[0].text.contains("programs/bad.png") && log[0].text.contains("not a PNG"));
        assert!(log[1].text.contains("programs/none.png is not in the mod"));
        // A range outside the memory, and a program with no pictures (a course builder).
        let mut m = memory_with("programs/dial.png");
        assert_eq!(
            h.picture_read(&mut m, (0, 17), (4090, 64)),
            HostError::BadRange.code()
        );
        let mut plain = host(Some(Kind::CourseBuilder));
        assert_eq!(
            plain.picture_read(&mut m, (0, 17), (1024, 64)),
            HostError::NotAllowed.code()
        );
        assert_eq!(
            plain.picture_put(&m, -1, (1, 1), (0, 4)),
            HostError::NotAllowed.code()
        );
        assert_eq!(plain.picture_drop(0), HostError::NotAllowed.code());
    }

    #[test]
    fn a_text_picture_needs_a_font_of_the_mod_that_reads() {
        let (mut h, _) = picture_host();
        let ask = |h: &mut Host, font: &str, text: &str, height: u32| {
            let mut m = memory_with(font);
            m[512..512 + text.len()].copy_from_slice(text.as_bytes());
            h.text_pixels(
                &mut m,
                (0, font.len() as u32),
                (512, text.len() as u32),
                height,
                (1024, 0),
            )
        };
        assert_eq!(
            ask(&mut h, "programs/bad.ttf", "8", 24),
            HostError::BadArgument.code()
        );
        assert_eq!(
            ask(&mut h, "programs/none.otf", "8", 24),
            HostError::NotFound.code()
        );
        assert_eq!(
            ask(&mut h, "programs/dial.png", "8", 24),
            HostError::BadPath.code()
        );
        // The text and the height are checked before any file is read.
        assert_eq!(
            ask(&mut h, "programs/none.ttf", "", 24),
            HostError::BadArgument.code()
        );
        assert_eq!(
            ask(&mut h, "programs/none.ttf", "8", 9000),
            HostError::BadArgument.code()
        );
        let log = h.take_log();
        assert!(
            log.iter()
                .any(|l| l.text.contains("the font programs/bad.ttf")),
            "{log:?}"
        );
    }

    #[test]
    fn a_text_is_measured_in_a_font_of_the_mod_and_refused_as_a_text_picture_is() {
        use rc2k_program::draw::TextBox;
        let (mut h, _) = picture_host();
        let ask = |h: &mut Host, font: &str, text: &str, room: u32| {
            let mut m = memory_with(font);
            m[512..512 + text.len()].copy_from_slice(text.as_bytes());
            let answer = h.text_box(
                &mut m,
                (0, font.len() as u32),
                (512, text.len() as u32),
                (1024, room),
            );
            (answer, m[1024..1024 + TextBox::BYTES].to_vec())
        };
        // The answer is the box's bytes: the line of "88" is two glyphs wide, and the ink
        // starts inside the first and ends inside the second.
        let (answer, bytes) = ask(&mut h, "programs/digits.ttf", "88", TextBox::BYTES as u32);
        assert_eq!(answer, TextBox::BYTES as i32);
        let measured = TextBox::from_bytes(&bytes).unwrap();
        assert!((measured.width - 16.0 / 12.0).abs() < 1e-4, "{measured:?}");
        assert!(measured.left > 0.0 && measured.right < measured.width);
        assert!(measured.top > 0.0 && measured.bottom < 1.0);
        // With too little room nothing is written, and the count says what is needed.
        let (answer, bytes) = ask(&mut h, "programs/digits.ttf", "88", 8);
        assert_eq!(answer, TextBox::BYTES as i32);
        assert!(bytes.iter().all(|&b| b == 0));
        // Refused as a text picture is.
        let code = |h: &mut Host, font: &str, text: &str| ask(h, font, text, 20).0;
        assert_eq!(
            code(&mut h, "programs/bad.ttf", "8"),
            HostError::BadArgument.code()
        );
        assert_eq!(
            code(&mut h, "programs/none.otf", "8"),
            HostError::NotFound.code()
        );
        assert_eq!(
            code(&mut h, "programs/dial.png", "8"),
            HostError::BadPath.code()
        );
        assert_eq!(
            code(&mut h, "programs/digits.ttf", ""),
            HostError::BadArgument.code()
        );
        assert_eq!(
            code(&mut h, "programs/digits.ttf", "a\nb"),
            HostError::BadArgument.code()
        );
        // A course builder has no pictures and no fonts.
        let mut plain = host(Some(Kind::CourseBuilder));
        let mut m = memory_with("programs/digits.ttf");
        assert_eq!(
            plain.text_box(&mut m, (0, 19), (512, 1), (1024, 20)),
            HostError::NotAllowed.code()
        );
    }

    #[test]
    fn a_made_picture_is_put_replaced_and_dropped_by_its_id() {
        let (mut h, made) = picture_host();
        let mut m = vec![9u8; 4096];
        let id = h.picture_put(&m, -1, (2, 2), (0, 16));
        assert!(id >= 0);
        assert_eq!(made.lock().unwrap().held(), (1, 16));
        // New pixels under the same id.
        m[0] = 1;
        assert_eq!(h.picture_put(&m, id, (2, 2), (0, 16)), id);
        assert_eq!(
            made.lock().unwrap().get(id as u32).unwrap().picture.bytes[0],
            1
        );
        // Refused: a length that is not the picture's, an id not held, a range past the memory.
        assert_eq!(
            h.picture_put(&m, -1, (2, 2), (0, 15)),
            HostError::BadArgument.code()
        );
        assert_eq!(
            h.picture_put(&m, id + 7, (2, 2), (0, 16)),
            HostError::NotKept.code()
        );
        assert_eq!(
            h.picture_put(&m, -2, (2, 2), (0, 16)),
            HostError::BadArgument.code()
        );
        assert_eq!(
            h.picture_put(&m, -1, (2, 2), (4090, 16)),
            HostError::BadRange.code()
        );
        assert_eq!(h.picture_drop(id), 0);
        assert_eq!(h.picture_drop(id), HostError::NotKept.code());
        assert_eq!(made.lock().unwrap().held(), (0, 0));
        assert!(
            h.take_log()
                .iter()
                .all(|l| l.text.contains("refused a picture"))
        );
    }

    #[test]
    fn a_file_of_the_game_is_read_through_the_path_and_the_allow_list() {
        let mut h = host(Some(Kind::CourseBuilder));
        let mut m = memory_with("files\\LEVELS\\level41\\localdat");
        let n = "files\\LEVELS\\level41\\localdat".len();
        assert_eq!(read(&mut h, &mut m, n, 10, 4), 4);
        assert_eq!(&m[1024..1028], &[10, 11, 12, 13]);
        assert_eq!(h.size(&m, (0, n as u32)), 256);
        // Past the end: nothing, not an error.
        assert_eq!(read(&mut h, &mut m, n, 300, 4), 0);
        assert_eq!(read(&mut h, &mut m, n, u64::MAX, 4), 0);
        assert_eq!(read(&mut h, &mut m, n, 250, 100), 6);
        assert_eq!(h.reads().len(), 1);
        assert_eq!(h.reads()[0].path, LEVEL);
        assert_eq!(
            h.reads()[0].hash,
            Digest::of(&(0..=255u8).collect::<Vec<_>>())
        );
    }

    #[test]
    fn a_file_is_loaded_once_however_often_it_is_read() {
        let files = Table(vec![(LEVEL, vec![1, 2, 3])], 0);
        let mut h = Host::new(Box::new(files), Arc::new(Control::new()));
        h.begin_call(Some(Kind::CourseBuilder));
        let mut m = memory_with(LEVEL);
        for _ in 0..5 {
            assert_eq!(read(&mut h, &mut m, LEVEL.len(), 0, 3), 3);
        }
        h.begin_call(Some(Kind::CourseBuilder));
        assert_eq!(read(&mut h, &mut m, LEVEL.len(), 0, 3), 3);
        // The new call lists the file again though the host still holds it.
        assert_eq!(h.reads().len(), 1);
    }

    #[test]
    fn paths_that_are_not_game_paths_are_bad_paths() {
        let mut h = host(Some(Kind::CourseBuilder));
        for path in [
            "",
            "..\\var\\rc2k.toml",
            "files/levels/../../var/rc2k.toml",
            "/etc/passwd",
            "C:\\windows\\win.ini",
            "files//levels",
            "files/levels/level41/localdat\0",
            "files/levels/%/x",
            ";3files/x",
        ] {
            let mut m = memory_with(path);
            assert_eq!(
                read(&mut h, &mut m, path.len(), 0, 4),
                HostError::BadPath.code(),
                "{path:?}"
            );
        }
        let long = "a/".repeat(200);
        let mut m = memory_with(&long);
        assert_eq!(
            read(&mut h, &mut m, long.len(), 0, 4),
            HostError::BadPath.code()
        );
        // Not text.
        let mut m = vec![0xFFu8; 64];
        assert_eq!(h.read(&mut m, (0, 4), 0, (8, 4)), HostError::BadPath.code());
    }

    #[test]
    fn a_path_outside_the_allow_list_is_not_allowed() {
        let mut h = host(Some(Kind::CourseBuilder));
        for path in ["files\\music\\a.wav", "rc2k.toml", "mods\\other\\mod.toml"] {
            let mut m = memory_with(path);
            assert_eq!(
                read(&mut h, &mut m, path.len(), 0, 4),
                HostError::NotAllowed.code(),
                "{path}"
            );
        }
        // The player's own folders are not even game paths.
        for path in ["var\\rc2k.toml", "savedata\\slot1.sav"] {
            let mut m = memory_with(path);
            assert_eq!(
                read(&mut h, &mut m, path.len(), 0, 4),
                HostError::BadPath.code(),
                "{path}"
            );
        }
        // Outside any call's job (the set-up): nothing is allowed.
        let mut h = host(None);
        let mut m = memory_with(LEVEL);
        assert_eq!(
            read(&mut h, &mut m, LEVEL.len(), 0, 4),
            HostError::NotAllowed.code()
        );
    }

    #[test]
    fn a_missing_file_is_not_found() {
        let mut h = host(Some(Kind::CourseBuilder));
        let path = "files/levels/level99/localdat";
        let mut m = memory_with(path);
        assert_eq!(
            read(&mut h, &mut m, path.len(), 0, 4),
            HostError::NotFound.code()
        );
        assert_eq!(
            h.size(&m, (0, path.len() as u32)),
            i64::from(HostError::NotFound.code())
        );
    }

    /// A file that answers with a failure, whatever is asked.
    struct Broken;

    impl Files for Broken {
        fn load(&mut self, _: &str, _: u64) -> Result<Vec<u8>, FileError> {
            Err(FileError::Failed("permission denied".into()))
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_is_kept_apart_from_a_missing_one() {
        let mut h = host(Some(Kind::CourseBuilder));
        let path = "files/levels/level99/localdat";
        let mut m = memory_with(path);
        read(&mut h, &mut m, path.len(), 0, 4);
        assert!(!h.met_unreadable(), "a missing file is no failure");

        let mut h = Host::new(Box::new(Broken), Arc::new(Control::new()));
        h.begin_call(Some(Kind::CourseBuilder));
        let path = "programs/joins.toml";
        let mut m = memory_with(path);
        read(&mut h, &mut m, path.len(), 0, 4);
        assert!(h.met_unreadable());
        assert!(h.reads().is_empty(), "a failed read is no input of a build");
        assert_eq!(
            h.take_unreadable().as_deref(),
            Some("programs/joins.toml could not be read: permission denied")
        );
        // The size of such a file is a failure too, and the next call starts clean.
        h.size(&m, (0, path.len() as u32));
        assert!(h.met_unreadable());
        h.begin_call(Some(Kind::CourseBuilder));
        assert!(!h.met_unreadable());
    }

    #[test]
    fn pointers_and_lengths_outside_the_memory_are_refused_without_wrapping() {
        let mut h = host(Some(Kind::CourseBuilder));
        let mut m = memory_with(LEVEL);
        let n = LEVEL.len() as u32;
        let bad = HostError::BadRange.code();
        assert_eq!(h.read(&mut m, (u32::MAX, 2), 0, (1024, 4)), bad);
        assert_eq!(h.read(&mut m, (0, n), 0, (u32::MAX, 2)), bad);
        assert_eq!(h.read(&mut m, (0, n), 0, (u32::MAX - 1, 4)), bad);
        assert_eq!(h.read(&mut m, (4000, 200), 0, (1024, 4)), bad);
        assert_eq!(h.read(&mut m, (0, n), 0, (4000, 200)), bad);
        assert_eq!(h.size(&m, (u32::MAX, u32::MAX)), i64::from(bad));
        assert_eq!(h.log(&m, 2, (u32::MAX, 1)), bad);
        assert_eq!(h.fail(&m, (4096, 1)), bad);
        // A range that ends exactly at the end is inside.
        assert_eq!(h.log(&m, 2, (4090, 6)), 0);
        assert_eq!(h.log(&m, 2, (4096, 0)), 0);
    }

    #[test]
    fn a_read_is_bounded_by_the_calls_quotas() {
        let mut h = host(Some(Kind::CourseBuilder));
        let mut m = memory_with(LEVEL);
        for _ in 0..MAX_READ_CALLS {
            assert!(read(&mut h, &mut m, LEVEL.len(), 0, 1) >= 0);
        }
        assert_eq!(
            read(&mut h, &mut m, LEVEL.len(), 0, 1),
            HostError::QuotaUsed.code()
        );
        assert_eq!(
            h.size(&m, (0, LEVEL.len() as u32)),
            i64::from(HostError::QuotaUsed.code())
        );
        // The next call starts again.
        h.begin_call(Some(Kind::CourseBuilder));
        assert_eq!(read(&mut h, &mut m, LEVEL.len(), 0, 1), 1);
        assert_eq!(h.read_counts(), (1, 1));
    }

    #[test]
    fn the_bytes_a_call_may_copy_are_bounded() {
        let big = vec![7u8; (MAX_READ_BYTES / 2) as usize];
        let files = Table(vec![(LEVEL, big)], 0);
        let mut h = Host::new(Box::new(files), Arc::new(Control::new()));
        h.begin_call(Some(Kind::CourseBuilder));
        let mut m = vec![0u8; 1 << 20];
        m[..LEVEL.len()].copy_from_slice(LEVEL.as_bytes());
        // Past the memory (and over the most one read may take).
        let over = (MAX_READ_BYTES + 1) as u32;
        assert_eq!(
            h.read(&mut m, (0, LEVEL.len() as u32), 0, (0, over)),
            HostError::BadRange.code()
        );
        // Reads up to the file's size, many times: the total runs out.
        let mut total = 0u64;
        let mut last = 0;
        for _ in 0..4096 {
            last = h.read(&mut m, (0, LEVEL.len() as u32), 0, (4096, 1 << 19));
            if last < 0 {
                break;
            }
            total += last as u64;
        }
        assert_eq!(last, HostError::TooBig.code());
        assert!(total <= MAX_TOTAL_READ_BYTES && total + (1 << 19) > MAX_TOTAL_READ_BYTES);
    }

    #[test]
    fn log_lines_are_made_printable_and_limited() {
        let mut h = host(Some(Kind::CourseBuilder));
        let mut m = vec![0u8; 8192];
        let text = b"hi\x1b[31m\nthere \xFF";
        m[..text.len()].copy_from_slice(text);
        assert_eq!(h.log(&m, 1, (0, text.len() as u32)), 0);
        assert_eq!(h.log(&m, 4, (0, 1)), HostError::BadArgument.code());
        let lines = h.take_log();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].level, 1);
        assert_eq!(lines[0].text, "hi?[31m?there \u{FFFD}");
        // A long line is cut.
        let long = vec![b'x'; 6000];
        let mut m = long.clone();
        m.resize(8192, 0);
        assert_eq!(h.log(&m, 2, (0, 6000)), 0);
        assert_eq!(h.take_log()[0].text.len(), MAX_LOG_LINE_BYTES);
        // Too many.
        let mut last = 0;
        for _ in 0..=MAX_LOG_LINES {
            last = h.log(&m, 2, (0, 1));
        }
        assert_eq!(last, HostError::QuotaUsed.code());
        assert_eq!(h.take_log().len(), MAX_LOG_LINES as usize - 2);
    }

    #[test]
    fn progress_tells_the_bar_and_the_cancel() {
        let control = Arc::new(Control::new());
        let mut h = Host::new(Box::new(Table(vec![], 0)), control.clone());
        assert_eq!(h.progress(1, 4), 0);
        assert_eq!(control.progress(), (1, 4));
        assert_eq!(h.progress(5, 4), HostError::BadArgument.code());
        control.cancel();
        assert_eq!(h.progress(2, 4), 1);
    }

    #[test]
    fn fail_keeps_a_printable_reason_for_the_call() {
        let mut h = host(None);
        let m = b"no \x07 way".to_vec();
        assert_eq!(h.fail(&m, (0, m.len() as u32)), 0);
        assert_eq!(h.take_failure().as_deref(), Some("no ? way"));
        assert_eq!(h.take_failure(), None);
    }

    /// An answerer that gives the topic's number as many bytes and refuses topic 9.
    struct Echo(bool);

    impl Queries for Echo {
        fn begin_call(&mut self, setup: bool) {
            self.0 = setup;
        }
        fn query(
            &mut self,
            topic: u32,
            version: u32,
            args: &[u8],
        ) -> Result<Vec<u8>, QueryFailure> {
            if topic == 9 {
                return Err(QueryFailure {
                    error: HostError::NotKept,
                    why: "topic 9 is not kept".into(),
                });
            }
            let mut answer = vec![version as u8; topic as usize];
            answer.extend_from_slice(args);
            answer.push(u8::from(self.0));
            Ok(answer)
        }
    }

    #[test]
    fn a_query_is_answered_into_the_memory_and_refused_with_a_code_and_a_log_line() {
        let mut h = host(Some(Kind::Interface));
        // Without an answerer nothing is allowed.
        let mut m = vec![0u8; 256];
        assert_eq!(
            h.query(&mut m, 1, 1, (0, 0), (100, 10)),
            HostError::NotAllowed.code()
        );
        h.set_queries(Box::new(Echo(false)));
        h.begin_call(None);
        m[..3].copy_from_slice(b"abc");
        // The answer: 2 bytes of the version, the arguments, the "set-up" flag.
        assert_eq!(h.query(&mut m, 2, 7, (0, 3), (100, 10)), 6);
        assert_eq!(&m[100..106], &[7, 7, b'a', b'b', b'c', 1]);
        h.begin_call(Some(Kind::Interface));
        assert_eq!(h.query(&mut m, 0, 1, (0, 0), (100, 10)), 1);
        assert_eq!(m[100], 0);
        // Too long for the room given, and a refusal: codes and log lines, nothing written.
        let before = m.clone();
        assert_eq!(
            h.query(&mut m, 5, 1, (0, 0), (100, 3)),
            HostError::TooBig.code()
        );
        assert_eq!(
            h.query(&mut m, 9, 1, (0, 0), (100, 3)),
            HostError::NotKept.code()
        );
        assert_eq!(m, before);
        let lines = h.take_log();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].text.contains("does not fit"), "{lines:?}");
        assert!(lines[1].text.contains("topic 9"), "{lines:?}");
        // Ranges outside the memory.
        let bad = HostError::BadRange.code();
        assert_eq!(h.query(&mut m, 1, 1, (255, 2), (0, 1)), bad);
        assert_eq!(h.query(&mut m, 1, 1, (0, 0), (u32::MAX, 2)), bad);
        assert_eq!(h.query(&mut m, 1, 1, (u32::MAX, u32::MAX), (0, 1)), bad);
    }

    #[test]
    fn a_new_list_of_handlers_is_kept_for_the_calls_end_and_only_a_handler_may_give_one() {
        let memory: Vec<u8> = (0..=255).collect();
        let bad = HostError::BadRange.code();
        // A program's set-up and a course builder's job may not.
        for kind in [None, Some(Kind::CourseBuilder)] {
            let mut h = host(kind);
            h.begin_call(kind);
            assert_eq!(
                h.set_handlers(&memory, (0, 4)),
                HostError::NotAllowed.code()
            );
            assert_eq!(h.take_handlers(), None);
        }
        let mut h = host(Some(Kind::Interface));
        h.begin_call(Some(Kind::Interface));
        assert_eq!(h.take_handlers(), None);
        assert_eq!(h.set_handlers(&memory, (250, 7)), bad);
        assert_eq!(h.set_handlers(&memory, (u32::MAX, 2)), bad);
        assert_eq!(h.take_handlers(), None);
        // The last list of a call is the one kept, and it is taken once.
        assert_eq!(h.set_handlers(&memory, (0, 4)), 0);
        assert_eq!(h.set_handlers(&memory, (8, 2)), 0);
        assert_eq!(h.take_handlers(), Some(vec![8, 9]));
        assert_eq!(h.take_handlers(), None);
        // A list left untaken does not reach the next call.
        assert_eq!(h.set_handlers(&memory, (0, 4)), 0);
        h.begin_call(Some(Kind::Interface));
        assert_eq!(h.take_handlers(), None);
        // More than an answer may be is refused.
        let big = vec![0u8; MAX_INTERFACE_OUTPUT_BYTES + 1];
        assert_eq!(
            h.set_handlers(&big, (0, big.len() as u32)),
            HostError::TooBig.code()
        );
    }

    #[test]
    fn the_store_calls_are_bounded_by_the_memory_and_need_a_store() {
        use crate::programs::store::{ModStore, SharedStore};
        let mut h = host(Some(Kind::Interface));
        let mut memory = vec![0u8; 256];
        memory[..5].copy_from_slice(b"score");
        memory[8..13].copy_from_slice(b"20000");
        memory[20..23].copy_from_slice(b"car");
        assert_eq!(
            h.store_put(&memory, (0, 5), (8, 5)),
            HostError::NotAllowed.code()
        );
        assert_eq!(
            h.store_get(&mut memory, (0, 5), (64, 16)),
            HostError::NotAllowed.code()
        );
        let shared = SharedStore::new(ModStore::new());
        h.set_store(shared.clone());
        h.begin_call(Some(Kind::Interface));
        assert_eq!(h.store_put(&memory, (0, 5), (8, 5)), 0);
        assert_eq!(h.store_get(&mut memory, (0, 5), (64, 16)), 5);
        assert_eq!(&memory[64..69], b"20000");
        assert_eq!(
            h.store_get(&mut memory, (0, 5), (64, 4)),
            HostError::TooBig.code()
        );
        assert_eq!(
            h.store_get(&mut memory, (20, 3), (64, 4)),
            HostError::NotFound.code()
        );
        assert_eq!(
            h.store_get(&mut memory, (250, 20), (64, 4)),
            HostError::BadRange.code()
        );
        assert_eq!(
            h.store_put(&memory, (0, 5), (250, 20)),
            HostError::BadRange.code()
        );
        assert_eq!(h.store_put(&memory, (8, 3), (0, 1)), 0);
        assert_eq!(h.store_delete(&memory, (0, 5)), 0);
        // Not a key (capital, NUL).
        assert_eq!(
            h.store_delete(&memory, (100, 1)),
            HostError::BadArgument.code()
        );
        shared.lock().rollback();
        assert_eq!(shared.lock().len(), 0);
    }

    #[test]
    fn the_output_is_found_where_the_program_says_and_nowhere_else() {
        let mut m = vec![0u8; 64];
        m[0..4].copy_from_slice(&16u32.to_le_bytes());
        m[4..8].copy_from_slice(&8u32.to_le_bytes());
        assert_eq!(output_at(&m, 0, 100), Ok((16..24, (16, 8))));
        assert_eq!(output_at(&m, 0, 4), Err(OutputError::TooLong(8)));
        assert_eq!(output_at(&m, 60, 100), Err(OutputError::NoAnswer));
        assert_eq!(output_at(&m, u32::MAX, 100), Err(OutputError::NoAnswer));
        m[0..4].copy_from_slice(&60u32.to_le_bytes());
        assert_eq!(output_at(&m, 0, 100), Err(OutputError::OutsideMemory));
        m[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(output_at(&m, 0, 100), Err(OutputError::OutsideMemory));
        // An empty output is an empty range.
        m[4..8].copy_from_slice(&0u32.to_le_bytes());
        m[0..4].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(output_at(&m, 0, 100), Ok((0..0, (0, 0))));
    }
}
