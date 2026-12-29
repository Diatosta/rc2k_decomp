//! The game's file primitives as Rust functions: `files::open_by_mode`, `files::read`,
//! `files::write`, `files::seek`, `files::file_size`, `files::close`, and `files::file_time` /
//! `files::set_file_time` (a file's time read and set, for `files::copy_file`). They go through
//! `std::fs::File` on the game's `FileId` (`with_file`): an id is a key in a table of `File`s,
//! and `close` takes the file out (whether it was there). `read_file` and `write_file` have
//! them written out inline; the buffered streams use these.

use crate::errors::BadInput;
use crate::files::resolve_path::resolve;
use crate::files::state::set_last_file_path;
use rc2k_core::files::io::Reason;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// `CreateFileA`'s access bits and dispositions, as the mode table holds them.
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const CREATE_NEW: u32 = 1;
const CREATE_ALWAYS: u32 = 2;
const OPEN_ALWAYS: u32 = 4;

/// An open file of the game's table (`open_by_mode`), until `close`. A file the game has not
/// open is `None` where one is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileId(NonZeroU32);

/// An open file: on the disk, or the bytes of a file held in memory (one read out of a mod's
/// archive, or one read ahead: `files::read_ahead`), which is only read.
enum Open {
    Disk(std::fs::File),
    Archived(std::io::Cursor<Bytes>),
}

/// A file's bytes in memory: this open's own, or shared with whoever read them ahead.
enum Bytes {
    Own(Vec<u8>),
    Shared(Arc<[u8]>),
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        match self {
            Bytes::Own(bytes) => bytes,
            Bytes::Shared(bytes) => bytes,
        }
    }
}

fn not_on_disk() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "a file inside a mod's archive is only read",
    )
}

impl Read for Open {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Open::Disk(f) => f.read(into),
            Open::Archived(c) => c.read(into),
        }
    }
}

impl Write for Open {
    fn write(&mut self, from: &[u8]) -> std::io::Result<usize> {
        match self {
            Open::Disk(f) => f.write(from),
            Open::Archived(_) => Err(not_on_disk()),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Open::Disk(f) => f.flush(),
            Open::Archived(_) => Ok(()),
        }
    }
}

impl Seek for Open {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        match self {
            Open::Disk(f) => f.seek(to),
            Open::Archived(c) => c.seek(to),
        }
    }
}

impl Open {
    fn len(&self) -> std::io::Result<u64> {
        match self {
            Open::Disk(f) => Ok(f.metadata()?.len()),
            Open::Archived(c) => Ok(c.get_ref().as_ref().len() as u64),
        }
    }

    /// The time of the file's last write; an archived file has none the game could use.
    fn modified(&self) -> std::io::Result<SystemTime> {
        match self {
            Open::Disk(f) => f.metadata()?.modified(),
            Open::Archived(_) => Err(not_on_disk()),
        }
    }

    fn set_times(&self, times: std::fs::FileTimes) -> std::io::Result<()> {
        match self {
            Open::Disk(f) => f.set_times(times),
            Open::Archived(_) => Err(not_on_disk()),
        }
    }
}

type OpenFiles = HashMap<FileId, Arc<Mutex<Open>>>;

/// The open files by id, each under its own lock, so threads' files do not wait on each other.
static FILES: Mutex<Option<OpenFiles>> = Mutex::new(None);
/// The number of the next id.
static NEXT_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn files() -> std::sync::MutexGuard<'static, Option<OpenFiles>> {
    FILES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The file mode table (16 bytes per mode: access, disposition, share, 0):
/// `tests::modes_are_the_games`.
const MODES: [[u32; 4]; MODE_COUNT as usize] = [
    [0x8000_0000, 3, 1, 0],
    [0x4000_0000, 2, 0, 0],
    [0x4000_0000, 1, 0, 0],
    [0xC000_0000, 3, 0, 0],
    [0x4000_0000, 4, 0, 0],
];
/// 0 read an existing file, 1 create or replace, 2 create only, 3 read and write an existing
/// file, 4 open or create for writing.
pub const MODE_COUNT: u32 = 5;
/// The mode that reads an existing file.
const READ_EXISTING: u32 = 0;

/// The file's id, or None if the file could not be opened. The last file path is the resolved
/// path afterwards, either way. Refuses what `resolve_path` refuses and a mode the table does
/// not have.
///
/// Opened through `std::fs::OpenOptions` with the table's access, sharing and disposition
/// (the path's bytes read as Windows-1252, `files::host_path`); the id is the file's key in
/// `FILES`, kept until `close`. One difference: std makes "create or replace" an
/// open-or-create and a truncation, so a hidden or system file is replaced where
/// `CREATE_ALWAYS` with normal attributes would fail. `path` is without its NUL.
pub fn open_by_mode(path: &[u8], mode: u32) -> Result<Option<FileId>, BadInput> {
    Ok(open_with_reason(path, mode)?.ok())
}

/// `open_by_mode` giving the system's error for a file that cannot be opened.
fn open_with_reason(path: &[u8], mode: u32) -> Result<std::io::Result<FileId>, BadInput> {
    let _timed = crate::logfile::load_times::scope(crate::logfile::load_times::Category::FileRead);
    if mode >= MODE_COUNT {
        return Err(BadInput("a file mode past the table"));
    }
    // Only a file opened to read is a mod's to replace.
    let resolved = if mode == READ_EXISTING {
        resolve(path)?
    } else {
        crate::files::resolve_path::resolve_unmodded(path)?
    };
    set_last_file_path(Some(&resolved));
    let [access, disposition, share, _] = MODES[mode as usize];
    let mut options = std::fs::OpenOptions::new();
    options
        .read(access & GENERIC_READ != 0)
        .write(access & GENERIC_WRITE != 0);
    crate::platform::os::share_mode(&mut options, share);
    match disposition {
        CREATE_NEW => options.create_new(true),
        CREATE_ALWAYS => options.create(true).truncate(true),
        OPEN_ALWAYS => options.create(true),
        _ => &mut options, // OPEN_EXISTING
    };
    crate::remote::note_open(&resolved);
    let file = if mode == READ_EXISTING
        && let Some(held) = crate::files::read_ahead::held(&resolved)
    {
        // A file read ahead on another thread: its bytes are here already.
        Open::Archived(std::io::Cursor::new(Bytes::Shared(held)))
    } else if mode == READ_EXISTING
        && let Some(archived) = crate::mods::read_archived(&resolved)
    {
        // A file the game reads out of a mod's archive: the bytes, unpacked now.
        match archived {
            Ok(bytes) => Open::Archived(std::io::Cursor::new(Bytes::Own(bytes))),
            Err(why) => {
                crate::program_log::log(&format!("mods: {why}"));
                return Ok(Err(std::io::Error::other(why)));
            }
        }
    } else {
        match options.open(crate::files::host_path(&resolved)) {
            Ok(file) => Open::Disk(file),
            Err(error) => return Ok(Err(error)),
        }
    };
    let number = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let id = NonZeroU32::new(number)
        .map(FileId)
        .ok_or(BadInput("the file ids ran out"))?;
    files()
        .get_or_insert_default()
        .insert(id, Arc::new(Mutex::new(file)));
    Ok(Ok(id))
}

/// The file `file` names as its `File` for one call; an id that is not open fails the call.
fn with_file<R>(
    file: FileId,
    f: impl FnOnce(&mut Open) -> std::io::Result<R>,
) -> std::io::Result<R> {
    let open = files().get_or_insert_default().get(&file).cloned();
    let Some(open) = open else {
        return Err(std::io::ErrorKind::NotFound.into());
    };
    let mut file = open
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    f(&mut file)
}

/// One `ReadFile` into a Rust buffer: the bytes read (a short read is not a failure), or the
/// system's error.
fn read_into(file: FileId, into: &mut [u8]) -> std::io::Result<usize> {
    let _timed = crate::logfile::load_times::scope(crate::logfile::load_times::Category::FileRead);
    with_file(file, |f| f.read(into))
}

/// (the bytes read, whether the read succeeded): one `ReadFile` into a Rust buffer. A
/// short read is not a failure.
pub fn read_slice(file: FileId, into: &mut [u8]) -> (u32, bool) {
    match read_into(file, into) {
        Ok(n) => (n as u32, true),
        Err(_) => (0, false),
    }
}

/// (the bytes written, whether all of them were): one `WriteFile`, from a Rust buffer.
pub fn write_slice(file: FileId, from: &[u8]) -> (u32, bool) {
    let count = from.len() as u32;
    match with_file(file, |f| f.write(from)) {
        Ok(n) => (n as u32, n as u32 >= count),
        Err(_) => (0, false),
    }
}

/// The new position, or None if the seek failed: a negative distance from the start, a
/// position before the start, one past 32 bits and one of 0xFFFFFFFF fail. Methods: 0 from the
/// start, 1 from where it is, 2 from the end.
pub fn seek(file: FileId, distance: i32, method: u32) -> Option<u32> {
    let to = match method {
        0 => SeekFrom::Start(u64::try_from(distance).ok()?),
        1 => SeekFrom::Current(distance.into()),
        2 => SeekFrom::End(distance.into()),
        _ => return None,
    };
    let position = with_file(file, |f| f.seek(to)).ok()?;
    (position < u32::MAX as u64).then_some(position as u32)
}

/// The file's size (its low dword), or None if it could not be read or is 0xFFFFFFFF.
pub fn open_file_size(file: FileId) -> Option<u32> {
    let size = with_file(file, |f| f.len()).ok()? as u32;
    (size != u32::MAX).then_some(size)
}

/// The file's last write time as DOS date << 16 | time; an error for a time DOS cannot hold.
fn file_time(file: FileId) -> std::io::Result<u32> {
    let modified = with_file(file, |f| f.modified())?;
    ticks_of(modified)
        .and_then(rc2k_core::files::dos_time::from_ticks)
        .ok_or_else(|| std::io::Error::other("a time a DOS date cannot hold"))
}

/// A DOS date << 16 | time put on the file as its last access and write
/// time; an error for fields that are not a time.
fn set_file_time(file: FileId, dos: u32) -> std::io::Result<()> {
    let Some(time) = rc2k_core::files::dos_time::to_ticks(dos).and_then(time_of) else {
        return Err(std::io::Error::other("a DOS date that is not a time"));
    };
    let times = std::fs::FileTimes::new()
        .set_accessed(time)
        .set_modified(time);
    with_file(file, |f| f.set_times(times))
}

/// Ticks (100 ns) from 1601-01-01 to 1970-01-01.
const TICKS_1970: u64 = 116_444_736_000_000_000;

/// A time as a Windows file time's ticks, None before 1601.
fn ticks_of(time: SystemTime) -> Option<u64> {
    let ticks = |d: std::time::Duration| (d.as_nanos() / 100) as u64;
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => TICKS_1970.checked_add(ticks(after)),
        Err(before) => TICKS_1970.checked_sub(ticks(before.duration())),
    }
}

fn time_of(ticks: u64) -> Option<SystemTime> {
    let nanos = |t: u64| std::time::Duration::from_nanos(t * 100);
    if ticks >= TICKS_1970 {
        UNIX_EPOCH.checked_add(nanos(ticks - TICKS_1970))
    } else {
        UNIX_EPOCH.checked_sub(nanos(TICKS_1970 - ticks))
    }
}

/// Whether the file was closed. The last file path is none afterwards.
pub fn close(file: FileId) -> bool {
    close_with_reason(file).is_ok()
}

/// `close` giving an error for a file that is not open.
fn close_with_reason(file: FileId) -> std::io::Result<()> {
    set_last_file_path(None);
    match files().get_or_insert_default().remove(&file) {
        Some(_) => Ok(()),
        None => Err(std::io::ErrorKind::NotFound.into()),
    }
}

/// The game's file primitives as the core's file system: paths resolve as the game's do (a
/// refusal is an error, the last file path is set), files are `FILES`'. A path is its bytes
/// without a NUL.
pub(super) struct GameFiles<'a>(std::marker::PhantomData<&'a [u8]>);

impl GameFiles<'_> {
    pub fn new() -> Self {
        GameFiles(std::marker::PhantomData)
    }
}

impl<'a> rc2k_core::files::io::Files for GameFiles<'a> {
    type Path = &'a [u8];
    type Handle = FileId;

    fn check(&mut self, path: &'a [u8]) -> Result<(), rc2k_core::Invalid> {
        resolve(path)
            .map(|_| ())
            .map_err(|e| rc2k_core::Invalid(e.0))
    }
    fn open(
        &mut self,
        path: &'a [u8],
        mode: rc2k_core::files::io::Mode,
    ) -> Result<Result<FileId, Reason>, rc2k_core::Invalid> {
        open_with_reason(path, mode as u32)
            .map(|opened| opened.map_err(|e| e.to_string()))
            .map_err(|e| rc2k_core::Invalid(e.0))
    }
    fn read(&mut self, file: FileId, into: &mut [u8]) -> Result<u32, Reason> {
        read_into(file, into)
            .map(|n| n as u32)
            .map_err(|e| e.to_string())
    }
    fn write(&mut self, file: FileId, from: &[u8]) -> Result<u32, Reason> {
        with_file(file, |f| f.write(from))
            .map(|n| n as u32)
            .map_err(|e| e.to_string())
    }
    fn seek(
        &mut self,
        file: FileId,
        distance: i32,
        from: rc2k_core::files::io::From,
    ) -> Option<u32> {
        seek(file, distance, from as u32)
    }
    fn size(&mut self, file: FileId) -> Option<u32> {
        open_file_size(file)
    }
    fn close(&mut self, file: FileId) -> Result<(), Reason> {
        close_with_reason(file).map_err(|e| e.to_string())
    }
    fn time(&mut self, file: FileId) -> Result<u32, Reason> {
        file_time(file).map_err(|e| e.to_string())
    }
    fn set_time(&mut self, file: FileId, dos: u32) -> Result<(), Reason> {
        set_file_time(file, dos).map_err(|e| e.to_string())
    }
}
