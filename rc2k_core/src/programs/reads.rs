//! Which game files a program may read. The path is checked as the overlay checks every path (no
//! absolute path, drive, `..`, empty part, odd character), and then the kind of job it is for may
//! look only in the folders that job needs: never the player's own saves or settings (the overlay
//! refuses `var` and `savedata` as well), nor sounds, music or films.

use rc2k_program::kind::Kind;

/// The folder of the files kept beside a program: the mod's own data, which every kind of
/// program may read.
pub const OWN_FOLDER: &str = "programs/";

/// The folders of the object models a course builder reads (their files are `obj` and four digits).
const MODEL_FOLDERS: [&str; 4] = ["files/a/", "files/b/", "files/g/frnt/", "files/s/extr/"];

/// The files of the game that hold the texture info.
const INFO_FILES: [&str; 3] = ["files/a/textinfo", "files/m/markinfo", "files/b/textinfo"];

/// The files of a stage that has a number of two digits (`level41`, `map41.sq`).
fn is_level_file(key: &str) -> bool {
    let two_digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(rest) = key.strip_prefix("files/maps/map") {
        return rest.strip_suffix(".sq").is_some_and(two_digits);
    }
    let Some((folder, file)) = key.rsplit_once('/') else {
        return false;
    };
    match folder.rsplit_once("/level") {
        Some(("srclvls", number)) => two_digits(number) && ["cdat00c", "localdat"].contains(&file),
        Some(("files/levels", number)) => two_digits(number) && file == "localdat",
        _ => false,
    }
}

/// A mod's stage's files (`stages/<name>/cdat00c`, `stages/<name>/localdat`, `stages/<name>/map.sq`,
/// `stages/<name>/pacenotes.toml`).
fn is_mod_stage_file(key: &str) -> bool {
    key.strip_prefix("stages/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(name, file)| {
            !name.is_empty()
                && !name.contains('/')
                && ["cdat00c", "localdat", "map.sq", "pacenotes.toml"].contains(&file)
        })
}

/// An object model's file: `obj`, four digits and `.ro3` in one of the model folders.
fn is_model_file(key: &str) -> bool {
    MODEL_FOLDERS.iter().any(|folder| {
        key.strip_prefix(folder)
            .and_then(|file| file.strip_prefix("obj"))
            .and_then(|file| file.strip_suffix(".ro3"))
            .is_some_and(|digits| digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Whether a job of `kind` may read the file with this overlay key (`mods::overlay::checked_key`).
///
/// A course builder reads exactly what a build of a rally's stages needs: the stages' courses,
/// preferences and maps of the game's own stages and of the mods' stages (and a mod stage's pace
/// notes), the texture info, the
/// object models and the mod's own data. The key is already checked, so `..` and the like cannot
/// be in it.
pub fn may_read(kind: Kind, key: &str) -> bool {
    // What saving leaves beside a file is never a program's: it stays out of the fingerprints.
    if crate::mods::fingerprint::is_save_leftover(key) {
        return false;
    }
    if key.starts_with(OWN_FOLDER) {
        return true;
    }
    match kind {
        Kind::Interface => false,
        Kind::CourseBuilder => {
            is_level_file(key)
                || is_mod_stage_file(key)
                || is_model_file(key)
                || INFO_FILES.contains(&key)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_course_builder_reads_stage_files_and_its_mods_own() {
        for key in [
            "files/levels/level41/localdat",
            "srclvls/level41/cdat00c",
            "srclvls/level41/localdat",
            "files/maps/map41.sq",
            "files/a/obj0001.ro3",
            "files/b/obj0400.ro3",
            "files/g/frnt/obj0600.ro3",
            "files/s/extr/obj0800.ro3",
            "files/a/textinfo",
            "files/m/markinfo",
            "files/b/textinfo",
            "stages/flat/cdat00c",
            "stages/flat/localdat",
            "stages/flat/map.sq",
            "stages/flat/pacenotes.toml",
            "programs/data.bin",
            "programs/joins.toml",
        ] {
            assert!(may_read(Kind::CourseBuilder, key), "{key}");
        }
    }

    #[test]
    fn nothing_else_is_readable() {
        for key in [
            "var/rc2k.toml",
            "savedata/slot1",
            "files/music/track1.wav",
            "files/speech/a.wav",
            "files/levelsx/a",
            "rallies/wales.toml",
            "files/levels/level41/cdat00c",
            "files/levels/level4/localdat",
            "files/levels/level411/localdat",
            "files/levels/level4a/localdat",
            "srclvls/level41/other",
            "srclvls/level41/sub/cdat00c",
            "files/maps/map41.pcx",
            "files/maps/map4.sq",
            "files/a/obj001.ro3",
            "files/a/obj00001.ro3",
            "files/a/obj0001.lwo",
            "files/a/tx0001.pcx",
            "files/d/obj0001.ro3",
            "stages/cdat00c",
            "stages//cdat00c",
            "stages/flat/other",
            "stages/a/b/cdat00c",
            "files/a/textinfo2",
            "mods/other/mod.toml",
            "programs/joins.toml.bak",
            "programs/joins.toml.4242-7.tmp",
            "rc2k.toml",
            "",
        ] {
            assert!(!may_read(Kind::CourseBuilder, key), "{key}");
        }
    }

    /// The stage editor's lists of reference pictures are read by no program, which is why the
    /// mods' fingerprints leave them out (`mods::fingerprint`).
    #[test]
    fn no_program_reads_the_editors_reference_pictures() {
        for key in [
            "stages/hill/views.toml",
            "srclvls/level41/cdat00c.views.toml",
            "editor/joins/wales.views.toml",
        ] {
            assert!(!may_read(Kind::CourseBuilder, key), "{key}");
            assert!(!may_read(Kind::Interface, key), "{key}");
        }
    }
}
