//! Which game files a program may read. The path is checked as the overlay checks every path (no
//! absolute path, drive, `..`, empty part, odd character), and then the kind of job it is for may
//! look only in the folders that job needs: never the player's own saves or settings (the overlay
//! refuses `var` and `savedata` as well), nor sounds, music or films.

use rc2k_program::kind::Kind;

/// The folders an interface program reads: the files kept beside it.
const INTERFACE: [&str; 1] = ["programs/"];

/// The folders (as overlay keys) a course builder reads: the stages' files and their maps, the
/// objects and textures, the data tables, the mod's own rally and stage files, and the files kept
/// beside its program.
const COURSE_BUILDER: [&str; 8] = [
    "files/levels/",
    "srclvls/",
    "files/maps/",
    "files/a/",
    "files/s/",
    "rallies/",
    "stages/",
    "programs/",
];

/// The folders a job reads, with a trailing `/`.
pub fn folders(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::CourseBuilder => &COURSE_BUILDER,
        Kind::Interface => &INTERFACE,
    }
}

/// Whether a job of `kind` may read the file with this overlay key (`mods::overlay::checked_key`).
pub fn may_read(kind: Kind, key: &str) -> bool {
    folders(kind).iter().any(|folder| key.starts_with(folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_course_builder_reads_stage_files_and_its_mods_own() {
        for key in [
            "files/levels/level41/localdat",
            "srclvls/level41/cdat00c",
            "files/maps/map41.sq",
            "files/a/obj0001.ro3",
            "rallies/wales.toml",
            "programs/data.bin",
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
            "mods/other/mod.toml",
            "rc2k.toml",
            "",
        ] {
            assert!(!may_read(Kind::CourseBuilder, key), "{key}");
        }
    }
}
