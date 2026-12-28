//! What a mod's files are, and which of them change how the game plays. A replay or a saved
//! game made with a mod is played back only with the same behaviour, so the files that decide
//! it are hashed (the fingerprint); the looks (pictures, sounds, music, films, menu models,
//! maps, language texts) are not, so a different texture does not spoil a replay.
//!
//! A file is behaviour unless it is known to be looks: a kind of file this program does not
//! know yet counts, so it can only make a replay refused too soon, never too late.

/// The kind of a mod's file, by where it is and what it is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Area {
    /// Courses and their stage lists (`srclvls`, `files/levels`, the stages a mod adds).
    Courses,
    /// The models of the cars and their parts (`files/b`): the parts' sizes decide how they
    /// fall off.
    CarModels,
    /// The models of the road's scenery and extras (`files/a`, `files/s/extr`): their points
    /// are what a car hits, and their sizes decide how near it must be to hit them.
    SceneryModels,
    /// The menu's models (`files/g/frnt`): only drawn.
    Models,
    /// Files the game never opens (the `.lwo` and `.ro4` copies of models, the stage editor's
    /// lists of reference pictures, a mod's presets for the editor, what saving leaves beside a
    /// file): they change nothing.
    Unread,
    /// Textures, sprites, screens, fonts.
    Pictures,
    Sounds,
    Music,
    Films,
    Maps,
    /// The language's files, and a mod's own texts per language (`lang/`).
    Language,
    /// Record tables, car and stage data, times, effects: anything else.
    Tables,
    /// A mod's programs that build courses (WebAssembly modules): what they build is play, so
    /// they are hashed.
    Programs,
    /// A mod's interface programs (menus, pages, HUD): presentation only, never hashed.
    Interface,
    /// The pictures of a mod's added models and pictures (`pictures/`): drawn only, but a replay is
    /// played with exactly the same ones, so they are hashed.
    AddedPictures,
}

/// The ending of the stage editor's list of reference pictures kept beside a game stage's edit
/// list (`srclvls/level41/cdat00c.views.toml`) or for a mode's course
/// (`editor/<mode>/<target>.views.toml`).
const REFERENCE_LIST_ENDING: &str = ".views.toml";

/// The folder of what the stage editor keeps for the courses a mod's modes build.
const EDITOR_FOLDER: &str = "editor/";

/// Whether `key` is one of the stage editor's older lists of reference pictures (kept in a mod before
/// they were moved to the player's machine, `stage_edit::reference_store`): neither the game nor a
/// mod's program ever reads one (`programs::reads` allows none of these names), and a mod may no
/// longer hold one (`mods::stage::files_problem`); a list still found is left out of the fingerprints. It is named by its exact places, so that no
/// other file of a stage is taken for one.
pub(super) fn is_reference_list(key: &str) -> bool {
    let of_a_stage = key
        .strip_prefix(super::stage::FOLDER)
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(name, file)| !name.is_empty() && file == super::stage::VIEWS);
    of_a_stage
        || (key.ends_with(REFERENCE_LIST_ENDING)
            && (key.starts_with("srclvls/") || key.starts_with(EDITOR_FOLDER)))
}

/// The endings of what saving leaves beside a file: the copy of the old file kept as `.bak`, and the
/// file a whole write is made in before it is moved into place (`<name>.<process>-<count>.tmp`,
/// left behind only by a write that was cut off).
const SAVE_LEFTOVER_ENDINGS: [&str; 2] = [".bak", ".tmp"];

/// Whether `key` is a file saving leaves beside another (`SAVE_LEFTOVER_ENDINGS`): no program may
/// read one (`programs::reads::may_read`) and the game opens none, so it is left out of the
/// fingerprints, as a race never reads it.
pub fn is_save_leftover(key: &str) -> bool {
    let name = key.rsplit('/').next().unwrap_or(key);
    SAVE_LEFTOVER_ENDINGS.iter().any(|ending| {
        name.len() > ending.len()
            && name
                .get(name.len() - ending.len()..)
                .is_some_and(|end| end.eq_ignore_ascii_case(ending))
    })
}

impl Area {
    /// Every area, in the order that numbers them (`bit`): never reordered, replays and saved games
    /// keep the numbers.
    pub const ALL: [Area; 15] = [
        Area::Courses,
        Area::CarModels,
        Area::SceneryModels,
        Area::Models,
        Area::Unread,
        Area::Pictures,
        Area::Sounds,
        Area::Music,
        Area::Films,
        Area::Maps,
        Area::Language,
        Area::Tables,
        Area::Programs,
        Area::Interface,
        Area::AddedPictures,
    ];

    /// The area's bit in a set of areas kept in a file.
    pub fn bit(self) -> u32 {
        1 << Area::ALL.iter().position(|&a| a == self).unwrap_or(0)
    }

    /// The area of the file with this key (`overlay::key`).
    pub fn of(key: &str) -> Area {
        let under = |folder: &str| key.starts_with(folder);
        let ext = key.rsplit_once('.').map_or("", |(_, e)| e);
        if is_reference_list(key)
            || is_save_leftover(key)
            || key == crate::stage_edit::mod_presets::FILE
        {
            Area::Unread
        } else if under("srclvls/") || under("files/levels/") || under(super::stage::FOLDER) {
            Area::Courses
        } else if under("files/music/") {
            Area::Music
        } else if under("files/maps/") {
            Area::Maps
        } else if under("files/locale/") || under(super::texts::FOLDER) {
            Area::Language
        } else if under(super::added::PICTURES_FOLDER) {
            Area::AddedPictures
        } else if matches!(ext, "lwo" | "ro4") {
            Area::Unread
        } else if under("files/b/") && ext == "ro3" {
            Area::CarModels
        } else if (under("files/a/")
            || under("files/s/extr/")
            || under(super::added::MODELS_FOLDER))
            && ext == "ro3"
        {
            Area::SceneryModels
        } else {
            match ext {
                "ro3" => Area::Models,
                "pcx" | "png" | "bun" => Area::Pictures,
                "wav" => Area::Sounds,
                "mpg" | "avi" => Area::Films,
                "wasm" => Area::Programs,
                _ => Area::Tables,
            }
        }
    }

    /// Whether a file of this kind changes how the game plays.
    pub fn changes_play(self) -> bool {
        matches!(
            self,
            Area::Courses
                | Area::CarModels
                | Area::SceneryModels
                | Area::Tables
                | Area::Programs
                | Area::AddedPictures
        )
    }

    /// Whether a file of this kind decides what a time on the road means: the courses, the
    /// models a car hits or loses parts of, the data tables, the programs that build courses. It
    /// is `changes_play` less the pictures a mod adds, which are only drawn: the records of a mod's
    /// rallies are kept under the files of these kinds, so changing a picture leaves the best times
    /// valid. A kind is left out by name only, so a new kind can only reset records, never keep times
    /// that no longer mean the same.
    pub fn decides_times(self) -> bool {
        self.changes_play() && !matches!(self, Area::AddedPictures)
    }

    /// What the mods page calls them, in the plural.
    pub fn plural(self) -> &'static str {
        match self {
            Area::Courses => "course files",
            Area::CarModels => "car models",
            Area::SceneryModels => "scenery models",
            Area::Models => "menu models",
            Area::Unread => "unused files",
            Area::Pictures => "pictures",
            Area::Sounds => "sounds",
            Area::Music => "tunes",
            Area::Films => "films",
            Area::Maps => "maps",
            Area::Language => "language files",
            Area::Tables => "data files",
            Area::Programs => "programs",
            Area::Interface => "interface programs",
            Area::AddedPictures => "added pictures",
        }
    }
}

/// A hash of the behaviour files of a mod: 64-bit FNV-1a over each file's key and bytes in
/// the order of the keys, with their lengths, so neither the order the folder was read in nor
/// where one file ends and the next begins matters. The same on every system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fingerprint(pub u64);

impl std::fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// The running hash.
struct Fnv(u64);

impl Fnv {
    const OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01B3;

    fn put(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(Self::PRIME);
        }
    }

    fn put_length(&mut self, length: usize) {
        self.put(&(length as u64).to_le_bytes());
    }
}

/// `own` mixed with the ids and fingerprints of other mods, in their order: what a mod's rally
/// keeps its records under while the other mods are in force.
pub fn combined<'a>(
    own: Fingerprint,
    others: impl IntoIterator<Item = (&'a str, Fingerprint)>,
) -> Fingerprint {
    let mut hash = Fnv(Fnv::OFFSET);
    hash.put(&own.0.to_le_bytes());
    for (id, fingerprint) in others {
        hash.put_length(id.len());
        hash.put(id.as_bytes());
        hash.put(&fingerprint.0.to_le_bytes());
    }
    Fingerprint(hash.0)
}

/// The fingerprint of one file's bytes (64-bit FNV-1a over its length and its bytes): what a
/// replay keeps of a file it was made with, so that a file changed since is found.
pub fn of_file(bytes: &[u8]) -> Fingerprint {
    let mut hash = Fnv(Fnv::OFFSET);
    hash.put_length(bytes.len());
    hash.put(bytes);
    Fingerprint(hash.0)
}

/// The fingerprint of `files`, each a key and its bytes; only the behaviour files count, in
/// any order. A mod with none has the fingerprint of nothing.
pub fn fingerprint<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Fingerprint {
    hash_of(files, Area::changes_play)
}

/// The fingerprint of the files that decide a race's times only (`Area::decides_times`): what the
/// records of a mod's rallies are kept under. The same hash as `fingerprint`, over fewer files.
pub fn race_fingerprint<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Fingerprint {
    hash_of(files, Area::decides_times)
}

fn hash_of<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    counts: fn(Area) -> bool,
) -> Fingerprint {
    let mut counted: Vec<(&str, &[u8])> = files
        .into_iter()
        .filter(|(key, _)| counts(Area::of(key)))
        .collect();
    counted.sort_by_key(|(key, _)| *key);
    let mut hash = Fnv(Fnv::OFFSET);
    for (key, bytes) in counted {
        // What a car's pages say of it is only shown.
        let bytes = if crate::race::car_def::stem_of_key(key).is_some() {
            crate::race::car_sheet::played_bytes(bytes)
        } else {
            bytes.into()
        };
        hash.put_length(key.len());
        hash.put(key.as_bytes());
        hash.put_length(bytes.len());
        hash.put(&bytes);
    }
    Fingerprint(hash.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cars_sheet_is_no_part_of_the_fingerprint() {
        let of = |key: &str, text: &str| fingerprint([(key, text.as_bytes())]);
        let (plain, with) = (
            "[car]\nmodel = 3\n",
            "[car]\nmodel = 3\n\n[sheet]\npower = 5\n",
        );
        assert_eq!(of("cars/x.toml", plain), of("cars/x.toml", with));
        assert_ne!(
            of("cars/x.toml", plain),
            of("cars/x.toml", "[car]\nmodel = 4\n")
        );
        assert_ne!(of("rallies/x.toml", plain), of("rallies/x.toml", with));
    }

    #[test]
    fn a_files_fingerprint_never_changes_and_tells_bytes_and_lengths_apart() {
        // FNV-1a of the eight bytes of the length 0.
        assert_eq!(of_file(b"").0, 0xA8C7_F832_281A_39C5);
        assert_ne!(of_file(b"a"), of_file(b"b"));
        assert_ne!(of_file(b""), of_file(&[0]));
        assert_eq!(of_file(b"look"), of_file(b"look"));
    }

    #[test]
    fn files_fall_in_their_areas() {
        for (key, area) in [
            ("srclvls/level05/cdat00c", Area::Courses),
            ("srclvls/level05/localdat", Area::Courses),
            ("files/levels/level05/cdat00c.sq", Area::Courses),
            ("files/b/obj0400.ro3", Area::CarModels),
            ("files/b/obj0400.lwo", Area::Unread),
            ("files/g/frnt/obj0619.ro4", Area::Unread),
            ("files/g/frnt/obj0601.ro3", Area::Models),
            ("files/s/extr/obj0800.ro3", Area::SceneryModels),
            ("files/b/mudfile.001", Area::Tables),
            ("files/a/obj0012.ro3", Area::SceneryModels),
            ("files/a/obj0012.lwo", Area::Unread),
            ("files/a/tx0900.pcx", Area::Pictures),
            ("files/g/slides/x.png", Area::Pictures),
            ("files/d/snd/misc/move.wav", Area::Sounds),
            ("files/music/01.wav", Area::Music),
            ("files/fmv/intro.mpg", Area::Films),
            ("files/maps/map05.sq", Area::Maps),
            ("files/locale/english.loc", Area::Language),
            ("files/a/textinfo", Area::Tables),
            ("files/s/data/ldata", Area::Tables),
            ("files/s/time/times.0", Area::Tables),
            ("whatever", Area::Tables),
            ("stages/hill/cdat00c", Area::Courses),
            ("stages/hill/views.toml", Area::Unread),
            ("srclvls/level41/cdat00c.views.toml", Area::Unread),
            ("editor/joins/wales.views.toml", Area::Unread),
            // What saving leaves beside a file.
            ("programs/joins/ireland_back.toml.bak", Area::Unread),
            ("programs/joins/ireland_back.toml.4242-7.tmp", Area::Unread),
            ("README.md.BAK", Area::Unread),
            // A name that is only the ending is no copy of another file.
            ("files/a/.bak", Area::Tables),
            ("programs/joins/bakery.toml", Area::Tables),
            // Only the editor's own places: a file of that name elsewhere is what it is there.
            ("stages/hill/deep/views.toml", Area::Courses),
            ("stages/views.toml", Area::Courses),
            ("files/levels/level41/views.toml", Area::Courses),
            ("programs/joins.views.toml", Area::Tables),
        ] {
            assert_eq!(Area::of(key), area, "{key}");
        }
    }

    /// The reference pictures the stage editor keeps in a mod are no race file: adding one neither
    /// starts the mod's rally records afresh nor refuses its replays.
    #[test]
    fn the_editors_reference_pictures_change_no_fingerprint() {
        for key in [
            "stages/hill/views.toml",
            "srclvls/level01/cdat00c.views.toml",
            "editor/joins/wales.views.toml",
        ] {
            let with = [A, B, (key, b"[[picture]]".as_slice())];
            assert_eq!(fingerprint([A, B]), fingerprint(with), "{key}");
            assert_eq!(race_fingerprint([A, B]), race_fingerprint(with), "{key}");
        }
    }

    #[test]
    fn only_the_files_that_decide_play_are_behaviour() {
        let behaviour = [
            Area::Courses,
            Area::CarModels,
            Area::SceneryModels,
            Area::Tables,
        ];
        for area in [
            Area::Courses,
            Area::CarModels,
            Area::SceneryModels,
            Area::Models,
            Area::Unread,
            Area::Pictures,
            Area::Sounds,
            Area::Music,
            Area::Films,
            Area::Maps,
            Area::Language,
            Area::Tables,
        ] {
            assert_eq!(area.changes_play(), behaviour.contains(&area), "{area:?}");
        }
    }

    const A: (&str, &[u8]) = ("srclvls/level01/cdat00c", b"course");
    const B: (&str, &[u8]) = ("files/a/textinfo", b"table");

    #[test]
    fn the_fingerprint_does_not_depend_on_the_order() {
        assert_eq!(fingerprint([A, B]), fingerprint([B, A]));
    }

    #[test]
    fn looks_do_not_change_it_and_behaviour_does() {
        let base = fingerprint([A, B]);
        assert_eq!(
            base,
            fingerprint([
                A,
                B,
                ("files/a/tx0001.pcx", b"pixels"),
                ("files/d/snd/x.wav", b"s")
            ])
        );
        assert_ne!(base, fingerprint([A]));
        assert_ne!(base, fingerprint([A, ("files/a/textinfo", b"tablf")]));
        assert_ne!(base, fingerprint([A, ("files/a/textinfp", b"table")]));
    }

    /// What a car hits is a scenery model's points, so a replaced one is behaviour; the menu's
    /// models and the copies the game never opens are not.
    #[test]
    fn a_scenery_model_counts_and_a_menu_model_or_an_unread_copy_does_not() {
        let base = fingerprint([A]);
        assert_ne!(base, fingerprint([A, ("files/a/obj0012.ro3", b"shape")]));
        assert_ne!(
            base,
            fingerprint([A, ("files/s/extr/obj0800.ro3", b"shape")])
        );
        assert_ne!(base, fingerprint([A, ("files/b/obj0400.ro3", b"shape")]));
        for key in [
            "files/g/frnt/obj0601.ro3",
            "files/a/obj0012.lwo",
            "files/b/obj0400.lwo",
            "files/g/frnt/obj0619.ro4",
        ] {
            assert_eq!(base, fingerprint([A, (key, b"shape")]), "{key}");
        }
    }

    /// The kinds the records survive a change of, by name: everything else that changes play
    /// resets them.
    #[test]
    fn the_times_are_decided_by_a_named_list_of_kinds() {
        let decide = [
            Area::Courses,
            Area::CarModels,
            Area::SceneryModels,
            Area::Tables,
            Area::Programs,
        ];
        for area in Area::ALL {
            assert_eq!(area.decides_times(), decide.contains(&area), "{area:?}");
            assert!(!area.decides_times() || area.changes_play(), "{area:?}");
        }
    }

    #[test]
    fn the_race_fingerprint_ignores_looks_and_follows_what_decides_times() {
        let base = race_fingerprint([A, B]);
        for (key, bytes) in [
            ("files/a/tx0001.pcx", b"pixels".as_slice()),
            ("files/d/snd/x.wav", b"s"),
            ("files/music/01.wav", b"m"),
            ("files/fmv/intro.mpg", b"f"),
            ("files/locale/english.loc", b"text"),
            ("files/maps/map05.sq", b"map"),
            ("files/g/frnt/obj0601.ro3", b"menu"),
            ("pictures/new.png", b"added"),
        ] {
            assert_eq!(base, race_fingerprint([A, B, (key, bytes)]), "{key}");
        }
        for (key, bytes) in [
            ("srclvls/level01/cdat00c", b"other".as_slice()),
            ("files/a/textinfo", b"tablf"),
            ("files/a/obj0012.ro3", b"shape"),
            ("files/b/obj0400.ro3", b"shape"),
            ("programs/build.wasm", b"code"),
            ("unknown", b"x"),
        ] {
            let changed: Vec<(&str, &[u8])> = [A, B]
                .into_iter()
                .filter(|(k, _)| *k != key)
                .chain([(key, bytes)])
                .collect();
            assert_ne!(base, race_fingerprint(changed), "{key}");
        }
        assert_eq!(race_fingerprint([]), fingerprint([]));
        assert_eq!(race_fingerprint([A, B]), fingerprint([A, B]));
    }

    #[test]
    fn where_a_file_ends_matters() {
        let one = fingerprint([("files/a/textinfo", b"ab".as_slice()), ("files/a/x1", b"c")]);
        let two = fingerprint([("files/a/textinfo", b"a".as_slice()), ("files/a/x1", b"bc")]);
        assert_ne!(one, two);
    }

    /// The value is part of replays and saves: it must never change.
    #[test]
    fn the_fingerprint_is_the_same_value_always() {
        assert_eq!(fingerprint([]).to_string(), "cbf29ce484222325");
        assert_eq!(fingerprint([A, B]).to_string(), "82c48015da828a96");
        // A texture only: nothing counted.
        assert_eq!(
            fingerprint([("files/a/tx1.pcx", b"x".as_slice())]),
            fingerprint([])
        );
    }

    #[test]
    fn the_presets_a_mod_ships_for_the_editor_change_no_play() {
        assert_eq!(Area::of("presets.toml"), Area::Unread);
        assert!(!Area::of("presets.toml").changes_play());
        // Only the file at the mod's root: another file of that name is a table as it was.
        assert_eq!(Area::of("files/presets.toml"), Area::Tables);
    }
}
