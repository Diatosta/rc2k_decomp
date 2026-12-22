//! A file written whole: `write_file_from` puts a game file's new bytes in its place (replacing
//! one that exists), `write_whole_atomic` does the same for a host path. Either way the bytes go
//! to a new file beside the place and that file then takes it, so a write that is cut (the
//! disk fills, the power goes, the program is ended) leaves the file that was there. Missing
//! folders are not made.

use crate::errors::BadInput;

/// Whether a file was written whole (a write that fails is not a refusal: the caller goes on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    Whole,
    Failed,
}

/// The game file `path` holding `data`, or why it could not be written: the file that was there
/// is then as it was. The last file path is the resolved path when the write failed and none
/// when it was done. Refuses what `resolve_path` refuses. A mod never replaces a file the game
/// writes.
pub fn write_file_or_why(path: &[u8], data: &[u8]) -> Result<std::io::Result<()>, BadInput> {
    let resolved = crate::files::resolve_path::resolve_unmodded(path)?;
    crate::files::state::set_last_file_path(Some(&resolved));
    crate::remote::note_open(&resolved);
    let written = write_whole_atomic(&crate::files::host_path(&resolved), data);
    if written.is_ok() {
        crate::files::state::set_last_file_path(None);
    }
    Ok(written)
}

/// `write_file_or_why` for a caller that goes on either way: the reason of a write that failed
/// goes to the log.
pub fn write_file_from(path: &[u8], data: &[u8]) -> Result<Written, BadInput> {
    Ok(match write_file_or_why(path, data)? {
        Ok(()) => Written::Whole,
        Err(why) => {
            crate::program_log::log(&format!(
                "files: {} was not written: {why}",
                crate::files::ansi_text(path)
            ));
            Written::Failed
        }
    })
}

/// `write_file_from` from the first `count` bytes of a buffer.
pub fn write_file_from_buffer<const N: usize>(
    path: &[u8],
    from: &crate::memory::plain_buffer::PlainBuffer<N>,
    count: u32,
) -> Result<Written, BadInput> {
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

/// What happens to one file of a group written together.
#[cfg(debug_ui)]
#[derive(Clone, Copy)]
pub enum GroupStep<'a> {
    /// The file takes these bytes.
    Write(&'a [u8]),
    /// The file is taken away (nothing happens when it is not there).
    Remove,
}

/// Several host files written as one: every new content is first made, and made sure to be on the
/// disk, in a file beside its place; only when all of them are, they take their places, in the
/// order given (put the file that the others depend on first), and the removals follow. A failure
/// while the new contents are made leaves every file as it was; one while they take their places
/// (a rename the system refuses) leaves the files renamed before it new, and the error names the
/// file. The folders must be there.
#[cfg(debug_ui)]
pub fn write_group_atomic(steps: &[(&std::path::Path, GroupStep<'_>)]) -> std::io::Result<()> {
    use std::io::Write;
    let mut made: Vec<(std::path::PathBuf, std::path::PathBuf)> = Vec::new();
    let mut result = Ok(());
    for (path, step) in steps {
        let GroupStep::Write(bytes) = step else {
            continue;
        };
        let wrote = temporary_beside(path).and_then(|(mut file, temporary)| {
            let done = file.write_all(bytes).and_then(|()| file.sync_all());
            drop(file);
            match done {
                Ok(()) => {
                    made.push((temporary, path.to_path_buf()));
                    Ok(())
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&temporary);
                    Err(e)
                }
            }
        });
        if let Err(e) = wrote {
            result = Err(std::io::Error::new(
                e.kind(),
                format!("{}: {e}", path.display()),
            ));
            break;
        }
    }
    if result.is_ok() {
        for (temporary, path) in &made {
            if let Err(e) = std::fs::rename(temporary, path) {
                result = Err(std::io::Error::new(
                    e.kind(),
                    format!("{}: {e}", path.display()),
                ));
                break;
            }
        }
    }
    if result.is_err() {
        // The temporaries still there (all of them, or those after the failed rename) go.
        for (temporary, _) in &made {
            let _ = std::fs::remove_file(temporary);
        }
        return result;
    }
    for (path, step) in steps {
        if matches!(step, GroupStep::Remove) && path.exists() {
            std::fs::remove_file(path)
                .map_err(|e| std::io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
        }
    }
    Ok(())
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

    /// A game file is written through its resolved path, with nothing beside it; one whose place
    /// cannot be taken (a folder is there) is told as failed and what was there stays.
    #[cfg(unix)]
    #[test]
    fn a_game_file_is_written_whole_and_a_failed_write_keeps_what_was_there() {
        let _guard = crate::test_support::test_lock();
        let dir = folder("game");
        std::fs::create_dir_all(dir.join("savegame/taken")).unwrap();
        crate::files::redirect::add("savedata", &dir.to_string_lossy());
        let written = write_file_from(b"savedata\\savegame\\one", b"first").unwrap();
        assert_eq!(written, Written::Whole);
        let written = write_file_from(b"savedata\\savegame\\one", b"second").unwrap();
        assert_eq!(written, Written::Whole);
        assert_eq!(std::fs::read(dir.join("savegame/one")).unwrap(), b"second");
        assert!(crate::files::state::last_file_path().is_none());
        let failed = write_file_from(b"savedata\\savegame\\taken", b"new").unwrap();
        assert_eq!(failed, Written::Failed);
        assert!(crate::files::state::last_file_path().is_some());
        assert_eq!(names(&dir.join("savegame")), ["one", "taken"]);
        crate::files::state::set_last_file_path(None);
        crate::files::redirect::clear();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(debug_ui)]
    #[test]
    fn a_group_takes_its_places_together_or_not_at_all() {
        let dir = folder("group");
        let (a, b, c) = (dir.join("a"), dir.join("b"), dir.join("c"));
        std::fs::write(&a, b"old a").unwrap();
        std::fs::write(&b, b"old b").unwrap();
        std::fs::write(&c, b"old c").unwrap();
        write_group_atomic(&[
            (&a, GroupStep::Write(b"new a")),
            (&b, GroupStep::Write(b"new b")),
            (&c, GroupStep::Remove),
        ])
        .unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), b"new a");
        assert_eq!(std::fs::read(&b).unwrap(), b"new b");
        assert!(!c.exists());
        // A file that cannot be made (its folder is not there) leaves the others as they were.
        let lost = dir.join("none/d");
        assert!(
            write_group_atomic(&[
                (&a, GroupStep::Write(b"newer a")),
                (&lost, GroupStep::Write(b"d")),
            ])
            .is_err()
        );
        assert_eq!(std::fs::read(&a).unwrap(), b"new a");
        assert_eq!(names(&dir), ["a", "b"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
