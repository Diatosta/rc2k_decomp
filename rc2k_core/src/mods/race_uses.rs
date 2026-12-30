//! Which mods a race needs: those whose files or settings decide it, and the mods they need.
//!
//! A replay keeps the mods it is played with (`record`). A mod that only adds content the race
//! does not use (a stage of another rally, a car nobody drove) cannot change how the race plays,
//! so it is not kept: an edit to it, or its being missing, does not stop the replay.
//!
//! Each file of a mod is part of one **piece** (`Piece`): a stage of the mod, a rally of it, a
//! stage of the game it changes (its course, edit list, sections, pictures), a car of the game it
//! patches, a car it adds, its course builder, or **every race** (a replaced table, a model, a
//! sound, any file not known to belong to one piece: when in doubt, every race). A race names
//! what it was set up with (`Uses`: its stage and the stages a built course is made of, its rally,
//! its course builder, its cars, a mod's look a program gave it), all of which its replay keeps.
//! A mod is needed when one of its pieces is used (`is_used`), and so is every mod a needed mod
//! depends on (`needed`).
//!
//! Interface programs, a mod's texts and its manifest are no piece: they decide nothing a replay
//! plays (what an interface program changed of a race is kept in the replay itself).

use super::id::{ContentId, ModId};
use crate::race::car_def::Patched;
use crate::race::replay_v2::{CarEntry, Extension};
use std::collections::BTreeSet;

/// The part of a mod a file is in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Piece {
    /// Read by every race (or not known to belong to one piece).
    Every,
    /// A stage of the mod (`stages/<name>/`), by its folder's name.
    Stage(String),
    /// A rally of the mod (`rallies/<id>.toml`), by its id.
    Rally(String),
    /// A stage of the game the mod changes (`srclvls/levelNN/`), by its course number.
    GameStage(u32),
    /// A car of the game the mod patches, by its number.
    GameCar(u32),
    /// A car another mod adds that the mod patches.
    OtherCar(ContentId),
    /// A car the mod adds, by its id.
    AddedCar(String),
    /// The mod's course builders and the files they read.
    Builder,
}

/// The bits of a replay header's stage word that hold the course number.
pub(crate) const COURSE_BITS: u32 = 0xFF;
/// A mod's manifest.
const MANIFEST: &str = "mod.toml";
/// The folder of the game's stages' files, and what each stage's folder name starts with.
const LEVELS: &str = "srclvls/level";
/// The folder of the stage editor's lines of a stage of a mod, by the stage's name.
const STAGE_LINES: &str = "stage_lines/";
/// The folders a course builder reads besides its module: its own files, and the documents the
/// editor keeps for the courses it builds.
const BUILDER_FOLDERS: [&str; 3] = ["programs/", "documents/", "editor/"];

/// What a mod holds, as the pieces of its files are told from it.
pub struct Holding<'a> {
    /// The keys of its files, and of the files its variants stand for.
    pub keys: &'a [&'a str],
    /// Its interface programs' files (no piece).
    pub interface_files: &'a [&'a str],
    /// Whether it has a course builder.
    pub builds_courses: bool,
    /// Its car files that patch a car: the file's key, the car, and the keys of the sounds and
    /// pictures it gives it.
    pub patches: &'a [(&'a str, Patched, Vec<&'a str>)],
    /// The cars it adds: the car file's key, the car's id, and the keys of its sounds and
    /// pictures.
    pub added_cars: &'a [(&'a str, &'a str, Vec<&'a str>)],
}

/// The piece of the file `key` of a mod that holds `holding`; none for a file no race reads.
pub fn piece_of(key: &str, holding: &Holding<'_>) -> Option<Piece> {
    if holding.interface_files.contains(&key)
        || key == MANIFEST
        || key.starts_with(super::texts::FOLDER)
        || super::fingerprint::Area::of(key) == super::fingerprint::Area::Unread
    {
        return None;
    }
    if let Some((_, car, _)) = holding
        .patches
        .iter()
        .find(|(k, _, media)| *k == key || media.contains(&key))
    {
        return Some(match car {
            Patched::Game(number) => Piece::GameCar(*number as u32),
            Patched::Added(id) => Piece::OtherCar(id.clone()),
        });
    }
    if let Some((_, id, _)) = holding
        .added_cars
        .iter()
        .find(|(k, _, media)| *k == key || media.contains(&key))
    {
        return Some(Piece::AddedCar((*id).to_owned()));
    }
    let folder_name = |folder: &str| -> Option<String> {
        let (name, rest) = key.strip_prefix(folder)?.split_once('/')?;
        (!name.is_empty() && !rest.is_empty()).then(|| name.to_owned())
    };
    if let Some(name) = folder_name(super::stage::FOLDER).or_else(|| folder_name(STAGE_LINES)) {
        return Some(Piece::Stage(name));
    }
    if let Some(id) = key
        .strip_prefix(super::rally::FOLDER)
        .and_then(|rest| rest.strip_suffix(".toml"))
        .filter(|id| !id.is_empty() && !id.contains('/'))
    {
        return Some(Piece::Rally(id.to_owned()));
    }
    if let Some(course) = key
        .strip_prefix(LEVELS)
        .and_then(|rest| rest.split_once('/'))
        .filter(|(digits, file)| {
            digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()) && !file.is_empty()
        })
        .and_then(|(digits, _)| digits.parse().ok())
    {
        return Some(Piece::GameStage(course));
    }
    if holding.builds_courses
        && (BUILDER_FOLDERS.iter().any(|f| key.starts_with(f)) || key.ends_with(".wasm"))
    {
        return Some(Piece::Builder);
    }
    Some(Piece::Every)
}

/// The pieces of the files of a mod that holds `holding`, each once.
pub fn pieces_of(holding: &Holding<'_>) -> Vec<Piece> {
    let set: BTreeSet<Piece> = holding
        .keys
        .iter()
        .filter_map(|key| piece_of(key, holding))
        .collect();
    set.into_iter().collect()
}

/// The pieces of the files with which a mod decides how a race made without it would go, were it in
/// force: those of `pieces_of`, but for the models and pictures it adds for stages, which
/// reach a race only through a stage that has them (a piece of its own).
pub fn deciding_pieces_of(holding: &Holding<'_>) -> Vec<Piece> {
    let added_for_stages = |key: &str| {
        key == super::added::FILE
            || key.starts_with(super::added::MODELS_FOLDER)
            || key.starts_with(super::added::PICTURES_FOLDER)
    };
    let keys: Vec<&str> = holding
        .keys
        .iter()
        .copied()
        .filter(|key| !added_for_stages(key))
        .collect();
    pieces_of(&Holding {
        keys: &keys,
        ..*holding
    })
}

/// What a race was set up with, as its replay names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uses {
    /// The game's stages whose files it read, by course number: its own stage (a stage of a mod
    /// is driven as one of the game's), the stages a built course is made of, a stage whose look
    /// a program gave it.
    pub game_stages: BTreeSet<u32>,
    /// The stages of mods it was driven on.
    pub mod_stages: BTreeSet<ContentId>,
    /// The stages of mods a built course is made of, by folder name only (its record names no
    /// mod): a stage of that name of any mod counts.
    pub stage_names: BTreeSet<String>,
    /// The rally of a mod it was made in.
    pub rally: Option<ContentId>,
    /// The mod whose program built its course.
    pub builder: Option<String>,
    /// The game's cars in it: its cars of the game, and the cars of the game the added ones are
    /// made from.
    pub game_cars: BTreeSet<u32>,
    /// The cars of mods in it.
    pub added_cars: BTreeSet<ContentId>,
    /// Mods it names outright (a look file a program gave it).
    pub whole_mods: BTreeSet<String>,
}

impl Uses {
    /// What the race of the replay extension `ext` was set up with, on the stage its header's
    /// stage word `stage_word` names (its low byte the course number, as the viewer reads it).
    pub fn of(ext: &Extension, stage_word: u32) -> Uses {
        let course = stage_word & COURSE_BITS;
        let mut uses = Uses {
            mod_stages: ext.stage.iter().cloned().collect(),
            rally: ext.rally.clone(),
            ..Uses::default()
        };
        uses.game_stages.insert(course);
        for CarEntry { kind, added, .. } in &ext.cars {
            uses.game_cars.insert(*kind);
            if let Some(id) = added {
                uses.added_cars.insert(id.clone());
            }
        }
        if let Some(program) = &ext.program {
            uses.builder = Some(program.mod_id.clone());
            for stage in &program.stages {
                uses.game_stages.insert(stage.place);
                if let Some(name) = &stage.mod_stage {
                    uses.stage_names.insert(name.clone());
                }
            }
        }
        if let Some(look) = ext.play.as_ref().and_then(|p| p.look.as_ref()) {
            use crate::programs::race_setup::LookRecord;
            match look {
                LookRecord::OfStage(stage) => {
                    uses.game_stages.insert(*stage);
                }
                LookRecord::File { mod_id, .. } => {
                    uses.whole_mods.insert(mod_id.clone());
                }
            }
        }
        uses
    }

    /// Whether the race used the piece `piece` of the mod `id`.
    pub fn uses(&self, id: &ModId, piece: &Piece) -> bool {
        let own = |name: &str| ContentId::new(id.clone(), name).ok();
        match piece {
            Piece::Every => true,
            Piece::Stage(name) => {
                own(name).is_some_and(|c| self.mod_stages.contains(&c))
                    || self.stage_names.contains(name)
            }
            Piece::Rally(name) => own(name).is_some_and(|c| self.rally.as_ref() == Some(&c)),
            Piece::GameStage(course) => self.game_stages.contains(course),
            Piece::GameCar(car) => self.game_cars.contains(car),
            Piece::OtherCar(car) => self.added_cars.contains(car),
            Piece::AddedCar(name) => own(name).is_some_and(|c| self.added_cars.contains(&c)),
            Piece::Builder => self.builder.as_deref() == Some(id.as_str()),
        }
    }

    /// Whether the race used any of `pieces` of the mod `id`, or named the mod outright.
    pub fn is_used(&self, id: &ModId, pieces: &[Piece]) -> bool {
        self.whole_mods.contains(id.as_str()) || pieces.iter().any(|p| self.uses(id, p))
    }

    /// What of the mod `id` the race cannot be played without and `pieces` (its files here)
    /// lack, in words: the stage of it the race was driven on, or a car of it in the race. None
    /// when the race's own stage and cars are all there.
    pub fn gone(&self, id: &ModId, pieces: &[Piece]) -> Option<String> {
        let own = |c: &&ContentId| c.mod_id == *id;
        if let Some(stage) = self.mod_stages.iter().find(own).filter(|c| {
            !pieces
                .iter()
                .any(|p| matches!(p, Piece::Stage(n) if n == c.name()))
        }) {
            return Some(format!(
                "its stage `{}` the race was driven on is gone",
                stage.name()
            ));
        }
        self.added_cars.iter().find(own).and_then(|car| {
            (!pieces
                .iter()
                .any(|p| matches!(p, Piece::AddedCar(n) if n == car.name())))
            .then(|| format!("its car `{}` that was in the race is gone", car.name()))
        })
    }

    /// Whether all the race used of the mod `id` (by `pieces`) is the course its program built
    /// and the rally that course was of: the replay keeps the course's hash and the rules it was
    /// driven under, so a kept build of that course stands for those files.
    pub fn only_for_course(&self, id: &ModId, pieces: &[Piece]) -> bool {
        self.builder.as_deref() == Some(id.as_str())
            && !self.whole_mods.contains(id.as_str())
            && pieces
                .iter()
                .filter(|p| self.uses(id, p))
                .all(|p| matches!(p, Piece::Builder | Piece::Rally(_)))
    }
}

/// A mod as `needed` weighs it.
pub struct Weighed<'a> {
    pub id: &'a ModId,
    pub pieces: &'a [Piece],
    /// The mods it needs (its manifest's `depends`).
    pub depends: &'a [ModId],
}

/// The mods of `mods` that the race of `uses` needs: those it used a piece of, and every mod
/// those need. A setting changes play only through the files that bind it (a rally's `@id`, a
/// variant's files), each a piece of its mod: a race that used none of them is not reached by
/// it (among `mods`), in the order of `mods`.
pub fn needed<'a>(mods: &[Weighed<'a>], uses: &Uses) -> Vec<&'a ModId> {
    let mut kept: BTreeSet<&ModId> = mods
        .iter()
        .filter(|m| uses.is_used(m.id, m.pieces))
        .map(|m| m.id)
        .collect();
    loop {
        let more: Vec<&ModId> = mods
            .iter()
            .filter(|m| kept.contains(m.id))
            .flat_map(|m| m.depends.iter())
            .filter_map(|d| mods.iter().find(|m| m.id == d).map(|m| m.id))
            .filter(|d| !kept.contains(d))
            .collect();
        if more.is_empty() {
            break;
        }
        kept.extend(more);
    }
    mods.iter()
        .filter(|m| kept.contains(m.id))
        .map(|m| m.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::replay_v2::CarEntry;

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    fn holding<'a>(keys: &'a [&'a str]) -> Holding<'a> {
        Holding {
            keys,
            interface_files: &[],
            builds_courses: false,
            patches: &[],
            added_cars: &[],
        }
    }

    #[test]
    fn each_file_is_in_the_piece_it_decides() {
        let keys = [
            "mod.toml",
            "lang/en.toml",
            "stages/mod-track/cdat00c",
            "stages/mod-track/stage.toml",
            "stage_lines/mod-track/lines.toml",
            "rallies/mod_rally.toml",
            "srclvls/level41/cdat00c.edits.toml",
            "srclvls/level41/sections.toml",
            "files/a/textinfo",
            "files/b/car01.ro3",
            "programs/roads.toml",
            "programs/ui.wasm",
            "cars/05.toml",
            "cars/05/engine.wav",
            "cars/other/kart.toml",
            "cars/rocket.toml",
            "cars/rocket/engine.wav",
        ];
        let added = [("cars/rocket.toml", "rocket", vec!["cars/rocket/engine.wav"])];
        let h = Holding {
            keys: &keys,
            interface_files: &["programs/ui.wasm"],
            builds_courses: false,
            patches: &[
                ("cars/05.toml", Patched::Game(5), vec!["cars/05/engine.wav"]),
                (
                    "cars/other/kart.toml",
                    Patched::Added("other:kart".parse().unwrap()),
                    Vec::new(),
                ),
            ],
            added_cars: &added,
        };
        let got: Vec<Option<Piece>> = keys.iter().map(|k| piece_of(k, &h)).collect();
        assert_eq!(
            got,
            [
                None,
                None,
                Some(Piece::Stage("mod-track".into())),
                Some(Piece::Stage("mod-track".into())),
                Some(Piece::Stage("mod-track".into())),
                Some(Piece::Rally("mod_rally".into())),
                Some(Piece::GameStage(41)),
                Some(Piece::GameStage(41)),
                Some(Piece::Every),
                Some(Piece::Every),
                // A mod with no course builder: its programs' data is read by no race but is
                // not known to be the interface's: every race.
                Some(Piece::Every),
                None,
                Some(Piece::GameCar(5)),
                Some(Piece::GameCar(5)),
                Some(Piece::OtherCar("other:kart".parse().unwrap())),
                Some(Piece::AddedCar("rocket".into())),
                Some(Piece::AddedCar("rocket".into())),
            ]
        );
        let builder = Holding {
            builds_courses: true,
            ..holding(&keys)
        };
        assert_eq!(
            piece_of("programs/roads.toml", &builder),
            Some(Piece::Builder)
        );
        assert_eq!(
            piece_of("programs/build.wasm", &builder),
            Some(Piece::Builder)
        );
        // Odd places are every race's.
        for odd in [
            "stages/x",
            "srclvls/level4/cdat00c",
            "srclvls/levelxx/a",
            "rallies/a/b.toml",
        ] {
            assert_eq!(piece_of(odd, &holding(&[])), Some(Piece::Every), "{odd}");
        }
    }

    fn extension() -> Extension {
        Extension {
            cars: vec![
                CarEntry {
                    kind: 3,
                    added: None,
                    flags: 0,
                    name: Vec::new(),
                },
                CarEntry {
                    kind: 7,
                    added: Some("garage:rocket".parse().unwrap()),
                    flags: 0,
                    name: Vec::new(),
                },
            ],
            mods: Vec::new(),
            stage: Some("tracks:glen".parse().unwrap()),
            rally: Some("tracks:summer".parse().unwrap()),
            program: None,
            rivals: None,
            league: None,
            play: None,
            direction: None,
            arcade: None,
            teleports: Vec::new(),
            runs: Vec::new(),
            rules: None,
            needed_only: false,
        }
    }

    #[test]
    fn a_race_uses_its_stage_rally_cars_and_what_it_was_built_from() {
        let uses = Uses::of(&extension(), 21);
        let tracks = id("tracks");
        assert!(uses.uses(&tracks, &Piece::Stage("glen".into())));
        assert!(!uses.uses(&tracks, &Piece::Stage("moor".into())));
        assert!(!uses.uses(&id("other"), &Piece::Stage("glen".into())));
        assert!(uses.uses(&tracks, &Piece::Rally("summer".into())));
        assert!(!uses.uses(&tracks, &Piece::Rally("winter".into())));
        assert!(uses.uses(&tracks, &Piece::GameStage(21)));
        assert!(!uses.uses(&tracks, &Piece::GameStage(41)));
        // The added car's own and the game's car it is made from.
        assert!(uses.uses(&id("garage"), &Piece::AddedCar("rocket".into())));
        assert!(uses.uses(&id("x"), &Piece::OtherCar("garage:rocket".parse().unwrap())));
        assert!(!uses.uses(&id("garage"), &Piece::OtherCar("x:rocket".parse().unwrap())));
        assert!(uses.uses(&id("x"), &Piece::GameCar(7)));
        assert!(uses.uses(&id("x"), &Piece::GameCar(3)));
        assert!(!uses.uses(&id("x"), &Piece::GameCar(4)));
        assert!(uses.uses(&id("x"), &Piece::Every));
        assert!(!uses.uses(&id("x"), &Piece::Builder));
        // A built course: its builder and every stage it is made of.
        let mut built = extension();
        built.stage = None;
        built.program = Some(crate::programs::record::ProgramRecord {
            mod_id: "connected".into(),
            rally: "connected:iom".into(),
            module: crate::programs::key::Digest([0; 32]),
            api: 1,
            host_revision: 1,
            args: Vec::new(),
            stages: vec![
                crate::programs::output::StageInput::game(41, false),
                crate::programs::output::StageInput {
                    place: 21,
                    backwards: true,
                    mod_stage: Some("glen".into()),
                },
            ],
            document: None,
            course: crate::programs::key::Digest([0; 32]),
            rules: crate::mods::rally::ResolvedRules {
                damage: crate::mods::rally::Damage::Third,
                tyres: false,
            },
        });
        let uses = Uses::of(&built, 41);
        assert!(uses.uses(&id("connected"), &Piece::Builder));
        assert!(!uses.uses(&id("tracks"), &Piece::Builder));
        assert!(uses.uses(&id("edits"), &Piece::GameStage(41)));
        assert!(uses.uses(&id("edits"), &Piece::GameStage(21)));
        assert!(uses.uses(&id("tracks"), &Piece::Stage("glen".into())));
    }

    #[test]
    fn a_mod_that_only_adds_what_the_race_does_not_use_is_not_needed_but_what_a_needed_mod_needs_is()
     {
        // The owner's case: a connected rally's race, a stage mod beside it.
        let mut ext = extension();
        ext.stage = None;
        ext.rally = Some("connected:iom".parse().unwrap());
        let uses = Uses::of(&ext, 41);
        let (connected, track, looks, pack) =
            (id("connected"), id("track_mod"), id("looks"), id("pack"));
        let connected_pieces = [Piece::Builder, Piece::Rally("iom".into())];
        let track_pieces = [
            Piece::Stage("mod-track".into()),
            Piece::Rally("mod_rally".into()),
        ];
        let every = [Piece::Every];
        let depends = [pack.clone()];
        let mods = [
            Weighed {
                id: &pack,
                pieces: &[],
                depends: &[],
            },
            Weighed {
                id: &connected,
                pieces: &connected_pieces,
                depends: &depends,
            },
            Weighed {
                id: &track,
                pieces: &track_pieces,
                depends: &[],
            },
            Weighed {
                id: &looks,
                pieces: &every,
                depends: &[],
            },
        ];
        assert_eq!(needed(&mods, &uses), [&pack, &connected, &looks]);
        // A look of a mod a program gave the race names it outright.
        let mut looked = Uses::of(&ext, 41);
        looked.whole_mods.insert("track_mod".into());
        assert!(looked.is_used(&track, &track_pieces));
    }

    #[test]
    fn a_built_course_stands_for_the_builder_and_its_rally_only() {
        let mut ext = extension();
        ext.stage = None;
        ext.rally = Some("connected:connected".parse().unwrap());
        let mut uses = Uses::of(&ext, 41);
        uses.builder = Some("connected".into());
        let connected = id("connected");
        let course_only = [Piece::Builder, Piece::Rally("connected".into())];
        assert!(uses.only_for_course(&connected, &course_only));
        // A file every race reads is not the course's.
        let with_every = [Piece::Builder, Piece::Every];
        assert!(!uses.only_for_course(&connected, &with_every));
        // Nor is a mod whose program did not build the course.
        assert!(!uses.only_for_course(&id("other"), &course_only));
    }

    #[test]
    fn a_stage_or_car_the_race_had_that_is_gone_is_named() {
        let mut uses = Uses::default();
        uses.mod_stages.insert("track:glen".parse().unwrap());
        uses.added_cars.insert("track:buggy".parse().unwrap());
        let track = id("track");
        let all = [Piece::Stage("glen".into()), Piece::AddedCar("buggy".into())];
        assert_eq!(uses.gone(&track, &all), None);
        let why = uses.gone(&track, &all[1..]).unwrap();
        assert!(why.contains("stage `glen`"), "{why}");
        let why = uses.gone(&track, &all[..1]).unwrap();
        assert!(why.contains("car `buggy`"), "{why}");
        // Another mod's stage is not this one's to lack.
        assert_eq!(uses.gone(&id("other"), &[]), None);
    }

    #[test]
    fn models_and_pictures_added_for_stages_decide_no_race_by_themselves() {
        let pack = ["assets.toml", "models/cone.ro3", "pictures/arrow.pcx"];
        assert_eq!(pieces_of(&holding(&pack)), [Piece::Every]);
        assert_eq!(deciding_pieces_of(&holding(&pack)), []);
        let more = [
            "assets.toml",
            "files/tyres.txt",
            "srclvls/level22/cdat00c.edits.toml",
        ];
        assert_eq!(
            deciding_pieces_of(&holding(&more)),
            [Piece::Every, Piece::GameStage(22)]
        );
    }
}
