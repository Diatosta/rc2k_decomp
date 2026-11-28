//! The game's file functions over a file system. The file system is the platform's (`Files`).

use crate::Invalid;

/// The game's file modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// An existing file, to read.
    Read = 0,
    /// Created, or replaced.
    Create = 1,
    /// Created, not replacing one.
    CreateNew = 2,
    /// An existing file, to read and write.
    ReadWrite = 3,
    /// Opened or created, to write.
    Append = 4,
}

impl Mode {
    /// A mode by its number; refused past the table.
    pub fn from_number(n: u32) -> Result<Mode, Invalid> {
        Ok(match n {
            0 => Mode::Read,
            1 => Mode::Create,
            2 => Mode::CreateNew,
            3 => Mode::ReadWrite,
            4 => Mode::Append,
            _ => return Err(Invalid("a file mode past the table")),
        })
    }
}

/// Where a seek counts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Start = 0,
    Here = 1,
    End = 2,
}

/// Why a file call failed: the system's own text for it.
pub type Reason = String;

/// The step of a file job that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A file did not open.
    Open,
    /// The file to read from did not open.
    OpenSource,
    /// The file to write did not open.
    OpenTarget,
    /// A read failed.
    Read,
    /// A write failed or was short.
    Write,
    /// The file did not close.
    Close,
    /// The source's time could not be read.
    ReadTime,
    /// The time could not be put on the copy.
    SetTime,
}

impl Step {
    /// What was being done, as a log line says it.
    pub fn what(self) -> &'static str {
        match self {
            Step::Open => "opening the file",
            Step::OpenSource => "opening the file to read",
            Step::OpenTarget => "opening the file to write",
            Step::Read => "reading",
            Step::Write => "writing",
            Step::Close => "closing",
            Step::ReadTime => "reading the file's time",
            Step::SetTime => "setting the file's time",
        }
    }
}

/// A file job that failed: where, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoFailure {
    pub step: Step,
    pub reason: Reason,
}

impl IoFailure {
    pub fn new(step: Step, reason: Reason) -> Self {
        Self { step, reason }
    }
}

impl std::fmt::Display for IoFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.step.what(), self.reason)
    }
}

/// What a file job gives: its value, or what failed.
pub type Io<T> = Result<T, IoFailure>;

/// A file system as the game's primitives see it.
pub trait Files {
    /// A path as the caller gives it.
    type Path: Copy;
    /// An open file.
    type Handle: Copy;
    /// A path the file system refuses (the game's path resolving), before anything.
    fn check(&mut self, path: Self::Path) -> Result<(), Invalid>;
    /// A file opened, or why it cannot be.
    fn open(
        &mut self,
        path: Self::Path,
        mode: Mode,
    ) -> Result<Result<Self::Handle, Reason>, Invalid>;
    /// Bytes read into `into`: how many (a short read works), or why the read failed.
    fn read(&mut self, file: Self::Handle, into: &mut [u8]) -> Result<u32, Reason>;
    /// Bytes written: how many (fewer than given is a short write), or why the write failed.
    fn write(&mut self, file: Self::Handle, from: &[u8]) -> Result<u32, Reason>;
    /// The new position, or `None`.
    fn seek(&mut self, file: Self::Handle, distance: i32, from: From) -> Option<u32>;
    /// The size, or `None`.
    fn size(&mut self, file: Self::Handle) -> Option<u32>;
    /// It closed, or why it did not.
    fn close(&mut self, file: Self::Handle) -> Result<(), Reason>;
    /// Its last write time as DOS date and time, or why it is not known.
    fn time(&mut self, file: Self::Handle) -> Result<u32, Reason>;
    /// Its last write time set, or why it was not.
    fn set_time(&mut self, file: Self::Handle, dos: u32) -> Result<(), Reason>;
}

/// One read as the whole-file jobs report it: the bytes read and whether it worked (nothing
/// read when it did not).
fn read_counted<F: Files>(f: &mut F, file: F::Handle, into: &mut [u8]) -> (u32, bool) {
    f.read(file, into).map_or((0, false), |n| (n, true))
}

/// One write as the whole-file jobs report it: the bytes written and whether all of them were.
fn write_counted<F: Files>(f: &mut F, file: F::Handle, from: &[u8]) -> (u32, bool) {
    f.write(file, from)
        .map_or((0, false), |n| (n, n as usize >= from.len()))
}

/// All of `from` written, or what stopped it (a short write is a failure).
fn write_whole<F: Files>(f: &mut F, file: F::Handle, from: &[u8]) -> Io<()> {
    match f.write(file, from) {
        Ok(n) if n as usize >= from.len() => Ok(()),
        Ok(n) => Err(IoFailure::new(
            Step::Write,
            format!("only {n} of {} bytes were written", from.len()),
        )),
        Err(reason) => Err(IoFailure::new(Step::Write, reason)),
    }
}

/// What a read of a whole file leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadResult {
    pub ok: bool,
    /// `None` when the read was not reached (the open or the seek failed).
    pub bytes_read: Option<u32>,
}

/// A file read into `into` from `offset` (no seek at 0); ok when the read worked and the
/// file closed.
pub fn read_file<F: Files>(
    f: &mut F,
    path: F::Path,
    into: &mut [u8],
    offset: u32,
) -> Result<ReadResult, Invalid> {
    let Ok(file) = f.open(path, Mode::Read)? else {
        return Ok(ReadResult {
            ok: false,
            bytes_read: None,
        });
    };
    let mut result = ReadResult {
        ok: false,
        bytes_read: None,
    };
    if offset == 0 || f.seek(file, offset as i32, From::Start).is_some() {
        let (n, ok) = read_counted(f, file, into);
        result = ReadResult {
            ok,
            bytes_read: Some(n),
        };
    }
    let closed = f.close(file).is_ok();
    result.ok &= closed;
    Ok(result)
}

/// What a write of a whole file leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteResult {
    pub ok: bool,
    /// `None` when the write was not reached (the open failed).
    pub bytes_written: Option<u32>,
}

/// A file created (or replaced) holding `data`; ok when all was written and it closed.
pub fn write_file<F: Files>(f: &mut F, path: F::Path, data: &[u8]) -> Result<WriteResult, Invalid> {
    let Ok(file) = f.open(path, Mode::Create)? else {
        return Ok(WriteResult {
            ok: false,
            bytes_written: None,
        });
    };
    let (n, all) = write_counted(f, file, data);
    let closed = f.close(file).is_ok();
    Ok(WriteResult {
        ok: closed && all,
        bytes_written: Some(n),
    })
}

/// Whether a file opens to read (and closes again).
pub fn file_exists<F: Files>(f: &mut F, path: F::Path) -> Result<bool, Invalid> {
    Ok(match f.open(path, Mode::Read)? {
        Ok(file) => f.close(file).is_ok(),
        Err(_) => false,
    })
}

/// A file's size (0xFFFFFFFF when not known) and whether it was found and closed.
pub fn file_size<F: Files>(f: &mut F, path: F::Path) -> Result<(u32, bool), Invalid> {
    let Ok(file) = f.open(path, Mode::Read)? else {
        return Ok((u32::MAX, false));
    };
    let size = f.size(file);
    let closed = f.close(file).is_ok();
    Ok((size.unwrap_or(u32::MAX), closed && size.is_some()))
}

/// A file copied through `buffer`, its time with it: done when the whole source was read and
/// the time set; otherwise what stopped it. Both paths are checked first. The files' closing is
/// not looked at.
pub fn copy_file<F: Files>(
    f: &mut F,
    from: F::Path,
    to: F::Path,
    buffer: &mut [u8],
) -> Result<Io<()>, Invalid> {
    f.check(to)?;
    let source = match f.open(from, Mode::Read)? {
        Ok(source) => source,
        Err(reason) => return Ok(Err(IoFailure::new(Step::OpenSource, reason))),
    };
    let target = match f.open(to, Mode::Create)? {
        Ok(target) => target,
        Err(reason) => {
            let _ = f.close(source);
            return Ok(Err(IoFailure::new(Step::OpenTarget, reason)));
        }
    };
    let done = copy_contents(f, source, target, buffer);
    let _ = f.close(target);
    let _ = f.close(source);
    Ok(done)
}

/// The source's bytes written to the target a buffer at a time until a read gives none, then
/// the source's time put on the target.
fn copy_contents<F: Files>(
    f: &mut F,
    source: F::Handle,
    target: F::Handle,
    buffer: &mut [u8],
) -> Io<()> {
    loop {
        let n = f
            .read(source, buffer)
            .map_err(|reason| IoFailure::new(Step::Read, reason))?;
        if n == 0 {
            let time = f
                .time(source)
                .map_err(|reason| IoFailure::new(Step::ReadTime, reason))?;
            return f
                .set_time(target, time)
                .map_err(|reason| IoFailure::new(Step::SetTime, reason));
        }
        write_whole(f, target, &buffer[..n as usize])?;
    }
}

/// What `files::read_whole_file` comes to: whether the file opened, the bytes read, whether
/// that read worked, whether it closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Whole {
    pub opened: bool,
    pub bytes: u32,
    pub read_ok: bool,
    pub closed: bool,
}

/// A file's start read into `into`.
pub fn read_whole_file<F: Files>(
    f: &mut F,
    path: F::Path,
    into: &mut [u8],
) -> Result<Whole, Invalid> {
    let Ok(file) = f.open(path, Mode::Read)? else {
        return Ok(Whole {
            opened: false,
            bytes: 0,
            read_ok: false,
            closed: false,
        });
    };
    let (bytes, read_ok) = read_counted(f, file, into);
    let closed = f.close(file).is_ok();
    Ok(Whole {
        opened: true,
        bytes,
        read_ok,
        closed,
    })
}

/// The path `files::read_first_match` reads: the pattern up to and with its last `/`, `\` or `:`
/// (one at its very start does not count), then the name found; with its NUL.
pub fn match_path(pattern: &[u8], name: &[u8]) -> Vec<u8> {
    let directory = (1..pattern.len())
        .rev()
        .find(|&n| matches!(pattern[n], b'/' | b'\\' | b':'))
        .map_or(0, |n| n + 1);
    let mut out = pattern[..directory].to_vec();
    out.extend_from_slice(name);
    out.push(0);
    out
}

/// A level file's packed copy: the path put at +5, ".sq" after it, then "files\\leve" over the
/// first ten bytes (`srclvls\\` becomes `files\\levels\\`); with its NUL. Refused: a path whose
/// copy ends inside the ten bytes.
pub fn packed_level_path(path: &[u8]) -> Result<Vec<u8>, Invalid> {
    let mut out = vec![0u8; 5];
    out.extend_from_slice(path);
    out.extend_from_slice(b".sq");
    if out.len() < 10 {
        return Err(Invalid(
            "a level path too short for its packed copy's prefix",
        ));
    }
    out[..10].copy_from_slice(b"files\\leve");
    out.push(0);
    Ok(out)
}

/// A stream's buffer size.
pub const BUFFER_LEN: usize = 0x2000;

/// A buffered file, as the game keeps one.
pub struct Stream<H> {
    /// The mode it was opened with (1: written to, closing writes the buffer out).
    pub mode: u32,
    /// The open file; none before the first open, after a failed one and after a close.
    pub file: Option<H>,
    /// The next byte of the buffer to hand out, or to fill.
    pub position: u32,
    /// The bytes in the buffer.
    pub filled: u32,
    pub buffer: [u8; BUFFER_LEN],
}

/// A stream opened: the mode kept (also when the file does not open), the position and
/// fill 0. Why it did not open, if it did not.
pub fn open_stream<F: Files>(
    f: &mut F,
    s: &mut Stream<F::Handle>,
    path: F::Path,
    mode: u32,
) -> Result<Io<()>, Invalid> {
    let m = Mode::from_number(mode)?;
    let file = f.open(path, m)?;
    s.mode = mode;
    let file = match file {
        Ok(file) => file,
        Err(reason) => return Ok(Err(IoFailure::new(Step::Open, reason))),
    };
    s.file = Some(file);
    s.position = 0;
    s.filled = 0;
    Ok(Ok(()))
}

/// What a stream with no open file fails with.
const NO_OPEN_FILE: &str = "the stream has no open file";

/// A stream closed (a written one's buffer written out first, whatever that comes to), its
/// file none after. Why the close failed, if it did; a stream with no open file fails.
pub fn close_stream<F: Files>(f: &mut F, s: &mut Stream<F::Handle>) -> Result<Io<()>, Invalid> {
    let file = s.file.take();
    if s.mode == 1 && s.filled != 0 {
        let filled = buffered(s.filled)?;
        if let Some(file) = file {
            let _ = f.write(file, &s.buffer[..filled]);
        }
    }
    let closed = match file {
        Some(file) => f.close(file),
        None => Err(NO_OPEN_FILE.to_string()),
    };
    Ok(closed.map_err(|reason| IoFailure::new(Step::Close, reason)))
}

fn buffered(n: u32) -> Result<usize, Invalid> {
    if n as usize > BUFFER_LEN {
        return Err(Invalid("a stream's place past its buffer"));
    }
    Ok(n as usize)
}

/// What reading a byte from a stream gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteRead {
    Byte(u8),
    /// The end of the file.
    End,
    /// A read failed. `count_low` is the low byte of the count that read reported; kept because
    /// the picture readers take it as a byte.
    Failed {
        count_low: u8,
    },
}

impl ByteRead {
    /// The byte, if there was one.
    pub fn byte(self) -> Option<u8> {
        match self {
            Self::Byte(byte) => Some(byte),
            Self::End | Self::Failed { .. } => None,
        }
    }
    /// Whether it was a read error and not the end of the file.
    pub fn failed(self) -> bool {
        matches!(self, Self::Failed { .. })
    }
    /// The byte as the picture readers take it, whatever happened: 0 at the end of the file,
    /// `count_low` after a failed read.
    pub fn value(self) -> u8 {
        match self {
            Self::Byte(byte) => byte,
            Self::End => 0,
            Self::Failed { count_low } => count_low,
        }
    }
}

/// The stream's next byte, the buffer filled again when it is used up. Refused: a position
/// past the buffer.
pub fn read_stream_byte<F: Files>(
    f: &mut F,
    s: &mut Stream<F::Handle>,
) -> Result<ByteRead, Invalid> {
    if s.position >= s.filled {
        let (count, ok) = match s.file {
            Some(file) => read_counted(f, file, &mut s.buffer),
            None => (0, false),
        };
        if !ok {
            return Ok(ByteRead::Failed {
                count_low: count as u8,
            });
        }
        s.filled = count;
        s.position = 0;
        if count == 0 {
            return Ok(ByteRead::End);
        }
    }
    let Some(&byte) = s.buffer.get(s.position as usize) else {
        return Err(Invalid("a stream's place past its buffer"));
    };
    s.position = s.position.wrapping_add(1);
    Ok(ByteRead::Byte(byte))
}

/// Bytes read into `into`: how many, and whether a read failed.
pub fn read_stream_block<F: Files>(
    f: &mut F,
    s: &mut Stream<F::Handle>,
    into: &mut [u8],
) -> Result<(u32, bool), Invalid> {
    for (n, b) in into.iter_mut().enumerate() {
        match read_stream_byte(f, s)? {
            ByteRead::Byte(byte) => *b = byte,
            end => return Ok((n as u32, end.failed())),
        }
    }
    Ok((into.len() as u32, false))
}

/// A byte into a stream opened to write, the full buffer written out first; why that write
/// failed, if it did.
pub fn write_stream_byte<F: Files>(
    f: &mut F,
    s: &mut Stream<F::Handle>,
    byte: u8,
) -> Result<Io<()>, Invalid> {
    if s.position as usize >= BUFFER_LEN {
        let filled = buffered(s.filled)?;
        let Some(file) = s.file else {
            return Ok(Err(IoFailure::new(Step::Write, NO_OPEN_FILE.to_string())));
        };
        if let Err(failure) = write_whole(f, file, &s.buffer[..filled]) {
            return Ok(Err(failure));
        }
        s.filled = 0;
        s.position = 0;
    }
    s.buffer[s.position as usize] = byte;
    s.position = s.position.wrapping_add(1);
    s.filled = s.filled.wrapping_add(1);
    Ok(Ok(()))
}

/// Bytes into a stream, one by one until one fails: why it did, if it did.
pub fn write_stream_all<F: Files>(
    f: &mut F,
    s: &mut Stream<F::Handle>,
    bytes: &[u8],
) -> Result<Io<()>, Invalid> {
    for &b in bytes {
        if let Err(failure) = write_stream_byte(f, s, b)? {
            return Ok(Err(failure));
        }
    }
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Files in memory: a handle is a file's name and a position.
    #[derive(Default)]
    struct Memory {
        files: HashMap<u32, Vec<u8>>,
        open: HashMap<u32, (u32, usize)>,
        next: u32,
        chunk: usize,
        /// The most bytes one write takes before it fails.
        write_room: Option<usize>,
    }

    impl Files for Memory {
        type Path = u32;
        type Handle = u32;
        fn check(&mut self, _: u32) -> Result<(), Invalid> {
            Ok(())
        }
        fn open(&mut self, path: u32, mode: Mode) -> Result<Result<u32, Reason>, Invalid> {
            match mode {
                Mode::Read if !self.files.contains_key(&path) => {
                    return Ok(Err("no such file".to_string()));
                }
                Mode::Create => {
                    self.files.insert(path, Vec::new());
                }
                _ => {}
            }
            self.next += 1;
            self.open.insert(self.next, (path, 0));
            Ok(Ok(self.next))
        }
        fn read(&mut self, h: u32, into: &mut [u8]) -> Result<u32, Reason> {
            let (path, at) = self.open[&h];
            let data = &self.files[&path];
            let n = into.len().min(self.chunk).min(data.len() - at);
            into[..n].copy_from_slice(&data[at..at + n]);
            self.open.get_mut(&h).unwrap().1 += n;
            Ok(n as u32)
        }
        fn write(&mut self, h: u32, from: &[u8]) -> Result<u32, Reason> {
            if self.write_room.is_some_and(|room| from.len() > room) {
                return Err("no room".to_string());
            }
            let path = self.open[&h].0;
            self.files.get_mut(&path).unwrap().extend_from_slice(from);
            Ok(from.len() as u32)
        }
        fn seek(&mut self, h: u32, d: i32, _: From) -> Option<u32> {
            self.open.get_mut(&h).unwrap().1 = d as usize;
            Some(d as u32)
        }
        fn size(&mut self, h: u32) -> Option<u32> {
            Some(self.files[&self.open[&h].0].len() as u32)
        }
        fn close(&mut self, h: u32) -> Result<(), Reason> {
            self.open
                .remove(&h)
                .map(|_| ())
                .ok_or_else(|| "not open".to_string())
        }
        fn time(&mut self, _: u32) -> Result<u32, Reason> {
            Ok(7)
        }
        fn set_time(&mut self, _: u32, _: u32) -> Result<(), Reason> {
            Ok(())
        }
    }

    fn stream() -> Box<Stream<u32>> {
        Box::new(Stream {
            mode: 0,
            file: None,
            position: 0,
            filled: 0,
            buffer: [0; BUFFER_LEN],
        })
    }

    #[test]
    fn whole_files_and_streams() {
        let mut f = Memory {
            chunk: usize::MAX,
            ..Memory::default()
        };
        let data: Vec<u8> = (0..0x4567u32)
            .map(|n| ((n * 31) >> 3) as u8 ^ n as u8)
            .collect();
        assert!(write_file(&mut f, 1, &data).unwrap().ok);
        assert_eq!(file_size(&mut f, 1).unwrap(), (0x4567, true));
        assert_eq!(file_size(&mut f, 9).unwrap(), (u32::MAX, false));
        let mut back = vec![0; 0x10];
        let r = read_file(&mut f, 1, &mut back, 0x100).unwrap();
        assert_eq!(
            (r.ok, r.bytes_read, &back[..]),
            (true, Some(0x10), &data[0x100..0x110])
        );
        assert_eq!(copy_file(&mut f, 1, 2, &mut [0; 0x1000]).unwrap(), Ok(()));
        assert_eq!(f.files[&2], data);

        // A stream written byte by byte and in a block, then read back the same ways.
        let mut s = stream();
        assert_eq!(open_stream(&mut f, &mut s, 3, 1).unwrap(), Ok(()));
        for &b in &data[..0x2100] {
            assert_eq!(write_stream_byte(&mut f, &mut s, b).unwrap(), Ok(()));
        }
        assert_eq!(
            write_stream_all(&mut f, &mut s, &data[0x2100..]).unwrap(),
            Ok(())
        );
        assert_eq!(close_stream(&mut f, &mut s).unwrap(), Ok(()));
        assert_eq!(f.files[&3], data);
        // A closed stream has no file: reads fail with no bytes, a second close fails.
        assert_eq!(s.file, None);
        assert_eq!(
            read_stream_byte(&mut f, &mut s).unwrap(),
            ByteRead::Failed { count_low: 0 }
        );
        assert_eq!(
            close_stream(&mut f, &mut s).unwrap().unwrap_err().step,
            Step::Close
        );
        let mut f2 = Memory {
            chunk: 0x1234,
            files: f.files.clone(),
            ..Memory::default()
        };
        let mut s = stream();
        assert_eq!(open_stream(&mut f2, &mut s, 3, 0).unwrap(), Ok(()));
        let mut first = vec![0; 0x3000];
        assert_eq!(
            read_stream_block(&mut f2, &mut s, &mut first).unwrap(),
            (0x3000, false)
        );
        let mut rest = Vec::new();
        loop {
            let r = read_stream_byte(&mut f2, &mut s).unwrap();
            match r.byte() {
                Some(b) => rest.push(b),
                None => break assert!(!r.failed()),
            }
        }
        first.extend(rest);
        assert_eq!(first, data);
        assert!(open_stream(&mut f2, &mut s, 3, 5).is_err());
        let w = read_whole_file(&mut f2, 3, &mut [0; 0x10]).unwrap();
        assert_eq!(
            (w.opened, w.bytes, w.read_ok, w.closed),
            (true, 0x10, true, true)
        );
        assert!(!read_whole_file(&mut f2, 8, &mut [0; 4]).unwrap().opened);
    }

    #[test]
    fn a_failed_job_says_where_and_why() {
        let mut f = Memory {
            chunk: usize::MAX,
            ..Memory::default()
        };
        f.files.insert(1, vec![5; 0x100]);
        let failure = |step, reason: &str| Err(IoFailure::new(step, reason.to_string()));
        // A source that is not there.
        assert_eq!(
            copy_file(&mut f, 9, 2, &mut [0; 0x40]).unwrap(),
            failure(Step::OpenSource, "no such file")
        );
        // A target that takes no more than a buffer's worth.
        f.write_room = Some(0x40);
        assert_eq!(
            copy_file(&mut f, 1, 2, &mut [0; 0x80]).unwrap(),
            failure(Step::Write, "no room")
        );
        // A stream that does not open keeps its mode; one that cannot flush says so.
        let mut s = stream();
        assert_eq!(
            open_stream(&mut f, &mut s, 8, 0).unwrap(),
            failure(Step::Open, "no such file")
        );
        f.write_room = Some(0x10);
        assert_eq!(open_stream(&mut f, &mut s, 3, 1).unwrap(), Ok(()));
        assert_eq!(
            write_stream_all(&mut f, &mut s, &[1; BUFFER_LEN + 1]).unwrap(),
            failure(Step::Write, "no room")
        );
        assert_eq!(
            IoFailure::new(Step::Write, "no room".to_string()).to_string(),
            "writing: no room"
        );
    }

    #[test]
    fn paths() {
        assert_eq!(
            match_path(b"files\\d\\*.loc", b"eng.loc"),
            b"files\\d\\eng.loc\0"
        );
        assert_eq!(match_path(b"\\*.x", b"a.x"), b"a.x\0");
        assert_eq!(
            packed_level_path(b"srclvls\\s1\\x").unwrap(),
            b"files\\levels\\s1\\x.sq\0"
        );
        assert!(packed_level_path(b"a").is_err());
    }
}
