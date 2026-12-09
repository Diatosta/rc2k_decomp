//! Creates a file (replacing one that exists), writes a buffer to it, closes it. It fails if the
//! open fails, if the write fails or writes less than asked, or if the close fails. It does not
//! create missing folders.

use crate::errors::BadInput;

use crate::files::handle::GameFiles;
pub use rc2k_core::files::io::WriteResult;

/// Whether a file was written whole (a write that fails is not a refusal: the caller goes on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    Whole,
    Failed,
}

impl From<WriteResult> for Written {
    fn from(result: WriteResult) -> Self {
        if result.ok {
            Written::Whole
        } else {
            Written::Failed
        }
    }
}

/// The file written from `data`. Refuses what `resolve_path` refuses.
pub fn write_file_from(path: &[u8], data: &[u8]) -> Result<WriteResult, BadInput> {
    Ok(rc2k_core::files::io::write_file(
        &mut GameFiles::new(),
        path,
        data,
    )?)
}

/// `write_file` from the first `count` bytes of a buffer.
pub fn write_file_from_buffer<const N: usize>(
    path: &[u8],
    from: &crate::memory::plain_buffer::PlainBuffer<N>,
    count: u32,
) -> Result<WriteResult, BadInput> {
    let data = from.read_at(0, count as usize, "a file's buffer")?;
    write_file_from(path, &data)
}

/// How many names are tried for the temporary file of one write before it is given up: each
/// name taken is another writer's, or what one that was killed left behind.
const TEMPORARY_NAMES: u32 = 64;

/// Counts the temporary files this run made, so that two writes of one file never share a name.
static TEMPORARY_COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A new, empty file beside `path` for its next contents, with its path. The name is this run's
/// own and the file is made only if none has it, so a write never goes through a file (or a link)
/// that something else put there.
fn temporary_beside(
    path: &std::path::Path,
) -> std::io::Result<(std::fs::File, std::path::PathBuf)> {
    let name = path.file_name().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "the file to write has no name",
        )
    })?;
    let mut taken = None;
    for _ in 0..TEMPORARY_NAMES {
        let count = TEMPORARY_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut temporary = name.to_os_string();
        temporary.push(format!(".{}-{count}.tmp", std::process::id()));
        let temporary = path.with_file_name(temporary);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((file, temporary)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => taken = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(taken.unwrap_or_else(|| std::io::Error::other("no name for the temporary file")))
}

/// A host file written whole or not at all: the bytes go to a new file beside it, are made sure
/// to be on the disk, and that file then takes the file's place, so neither a reader nor a power
/// cut ever sees half of them. When any step fails the old file is as it was and the new one is
/// taken away again. The folder must be there.
pub fn write_whole_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let (mut file, temporary) = temporary_beside(path)?;
    let written = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            drop(file);
            std::fs::rename(&temporary, path)
        });
    if written.is_err() {
        // The failure told is the write's; a temporary file that cannot be removed either adds
        // nothing the player can act on.
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k_write_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_is_written_and_replaced_and_nothing_else_is_left() {
        let dir = folder("whole");
        let path = dir.join("list.toml");
        write_whole_atomic(&path, b"one").unwrap();
        write_whole_atomic(&path, b"two, longer").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two, longer");
        assert_eq!(names(&dir), ["list.toml"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// What an older build or a killed run left under the old fixed name is in nobody's way.
    #[test]
    fn a_left_over_temporary_file_does_not_stop_a_write() {
        let dir = folder("left");
        let path = dir.join("list.toml");
        std::fs::write(dir.join("list.toml.tmp"), b"half").unwrap();
        write_whole_atomic(&path, b"whole").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"whole");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A write that cannot take the file's place (a folder is there) fails, leaves what was there
    /// and takes its temporary file away.
    #[test]
    fn a_failed_write_leaves_the_old_and_no_temporary_file() {
        let dir = folder("failed");
        let path = dir.join("list.toml");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("kept"), b"old").unwrap();
        assert!(write_whole_atomic(&path, b"new").is_err());
        assert_eq!(names(&dir), ["list.toml"]);
        assert_eq!(std::fs::read(path.join("kept")).unwrap(), b"old");
        // A folder that is not there is not made.
        assert!(write_whole_atomic(&dir.join("none/list.toml"), b"new").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
