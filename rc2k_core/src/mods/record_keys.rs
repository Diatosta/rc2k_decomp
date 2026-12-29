//! What the records of a mod's rally are kept under (`rally_records`): a key for each of its stages
//! and one for its arcade scores.
//!
//! A new version of a mod must not take the players' times of the stages it leaves alone. So a
//! stage's key is made only of what decides a time on that stage: how the rally's file lists it (its
//! place, its way, its look and its rain or snow; for a course a program builds, the program, what
//! it is given, its rules and its stages), and the files of the mods that reach its race. Those are
//! the files of the pieces (`race_uses::Piece`) every race reads or a car may have, the pieces of
//! the stage's own road, and the builder's for a built course, each with the values of its mod's
//! settings that change play. The rally's other stages, its name, its texts and its order are not
//! in it.
//!
//! When in doubt a file counts: a key that changes for nothing puts a stage's times aside (the
//! records file keeps them), one that does not change when it should would show times that no
//! longer mean the same.

use super::fingerprint::{Area, Fingerprint, combined, race_fingerprint};
use super::id::{ContentId, ModId};
use super::race_uses::Piece;
use super::rally::{CourseProgram, Place, Rally, Stage};
use rc2k_program::action::Look;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Of a stage's manifest, what is only read on its page.
const STAGE_TEXTS: [&str; 2] = ["name", "description"];

/// What a rally's records are kept under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordKeys {
    /// The key the whole rally's records were kept under before each stage had its own: the race
    /// fingerprint of its mod, with those of the other mods that change play. Records of such a
    /// file are known by it.
    pub rally: Fingerprint,
    /// One for each stage the menus show of it (`Rally::menu_stages`), in the rally's order.
    pub stages: Vec<Fingerprint>,
    /// The arcade scores': every stage's and what the rally sets of its arcade levels.
    pub scores: Fingerprint,
}

impl RecordKeys {
    /// The keys of a rally that keeps no records.
    pub fn none() -> RecordKeys {
        RecordKeys {
            rally: Fingerprint(0),
            stages: Vec::new(),
            scores: Fingerprint(0),
        }
    }
}

/// The key of stage `n` of records kept under the whole rally's key `rally`.
pub fn stage_of_whole(rally: Fingerprint, n: usize) -> Fingerprint {
    combined(
        rally,
        [(format!("stage {n}").as_str(), Fingerprint(n as u64))],
    )
}

/// A file of a mod, as the hash of its piece takes it.
pub struct PieceFile<'a> {
    pub piece: Piece,
    /// Its key, or that of the file it stands for (a file of a variant).
    pub key: &'a str,
    /// The variant it is of, in words; empty for a file of the mod's own.
    pub variant: &'a str,
    pub bytes: &'a [u8],
}

/// The hash of each piece of a mod that has files deciding a race's times.
pub fn race_pieces<'a>(
    files: impl IntoIterator<Item = PieceFile<'a>>,
) -> Vec<(Piece, Fingerprint)> {
    // By piece and variant: a piece's own files first (no variant), then each variant's.
    type Files<'a> = Vec<(&'a str, Cow<'a, [u8]>)>;
    let mut by_piece: BTreeMap<Piece, BTreeMap<&str, Files<'a>>> = BTreeMap::new();
    for file in files {
        if !Area::of(file.key).decides_times() {
            continue;
        }
        let bytes = if super::stage::id_of_manifest_key(file.key).is_some() {
            without_texts(file.bytes)
        } else {
            file.bytes.into()
        };
        by_piece
            .entry(file.piece)
            .or_default()
            .entry(file.variant)
            .or_default()
            .push((file.key, bytes));
    }
    by_piece
        .into_iter()
        .map(|(piece, variants)| {
            let prints: Vec<(&str, Fingerprint)> = variants
                .iter()
                .map(|(variant, files)| {
                    let files = files.iter().map(|(k, b)| (*k, b.as_ref()));
                    (*variant, race_fingerprint(files))
                })
                .collect();
            (piece, combined(Fingerprint(0), prints))
        })
        .collect()
}

/// The lines of a stage's manifest without its texts. A manifest with a text of several lines, or
/// one that is not text, is taken whole.
fn without_texts(manifest: &[u8]) -> Cow<'_, [u8]> {
    let Ok(text) = std::str::from_utf8(manifest) else {
        return manifest.into();
    };
    if text.contains("\"\"\"") || text.contains("'''") {
        return manifest.into();
    }
    let mut kept = String::with_capacity(text.len());
    let mut at_head = true;
    for line in text.split_inclusive('\n') {
        at_head &= !line.trim_start().starts_with('[');
        let shown_only = at_head
            && line
                .split_once('=')
                .is_some_and(|(name, _)| STAGE_TEXTS.contains(&name.trim()));
        if !shown_only {
            kept.push_str(line);
        }
    }
    kept.into_bytes().into()
}

/// A mod in force, as the keys see it.
pub struct ModParts<'a> {
    pub id: &'a ModId,
    /// `race_pieces` of its files.
    pub pieces: &'a [(Piece, Fingerprint)],
    /// The values of its settings that change play, hashed.
    pub settings: Fingerprint,
    /// Whether it changes how the game's own stages and cars play (`play_set::alters_game_play`): such
    /// a mod reaches the races of the other mods' rallies too.
    pub alters_game: bool,
}

/// The keys of `rally`, of the mod `own`, with the mods `mods` in force, in their order. `whole` is
/// the key of the whole rally (`RecordKeys::rally`); `base_of` gives the game's stage a stage of a
/// mod is made on, whose files it reads where it has none.
pub fn keys_of(
    rally: &Rally,
    own: &ModId,
    whole: Fingerprint,
    mods: &[ModParts<'_>],
    base_of: impl Fn(&ContentId) -> Option<u32>,
) -> RecordKeys {
    let stages: Vec<Fingerprint> = (0..rally.menu_stages())
        .map(|n| {
            let (course, list) = match rally.drive(n) {
                Some(drive) => (Some(drive.course), drive.stages),
                None => (None, std::slice::from_ref(&rally.stages[n])),
            };
            let mut parts = vec![(list_text(course, list, rally.follows_set()), Fingerprint(0))];
            for m in mods {
                parts.extend(parts_of(m, own, course, list, &base_of));
            }
            combined(
                Fingerprint(0),
                parts.iter().map(|(text, print)| (text.as_str(), *print)),
            )
        })
        .collect();
    let mut levels = format!("rally {:?}", rally.arcade);
    for drive in &rally.drives {
        levels.push_str(&format!(" drive {:?}", drive.arcade));
    }
    let every_stage = stages.iter().map(|print| ("stage", *print));
    let scores = combined(
        Fingerprint(0),
        std::iter::once((levels.as_str(), Fingerprint(0))).chain(every_stage),
    );
    RecordKeys {
        rally: whole,
        stages,
        scores,
    }
}

/// How the rally's file lists a stage, or a course built from `stages`: all that decides its race.
fn list_text(course: Option<&CourseProgram>, stages: &[Stage], follows_set: bool) -> String {
    let mut text = String::new();
    if let Some(course) = course {
        text.push_str(&format!(
            "course {} {:?} {:?} {:?} set {follows_set}\n",
            course.mod_id.as_str(),
            course.args,
            course.rules,
            course.document,
        ));
    }
    for stage in stages {
        let place = match &stage.place {
            Place::Game { course, .. } => format!("game {course}"),
            Place::Mod(id) => format!("mod {id}"),
        };
        let way = stage.direction.group();
        text.push_str(&format!("{place} way {way} {:?}\n", stage.conditions));
    }
    text
}

/// What the mod `m` has in a race on `stages`: nothing, or its pieces that reach it and its settings.
fn parts_of(
    m: &ModParts<'_>,
    own: &ModId,
    course: Option<&CourseProgram>,
    stages: &[Stage],
    base_of: &impl Fn(&ContentId) -> Option<u32>,
) -> Vec<(String, Fingerprint)> {
    let builds = course.is_some_and(|c| c.mod_id == *m.id);
    let gives_a_stage = stages
        .iter()
        .any(|s| matches!(&s.place, Place::Mod(id) if id.mod_id == *m.id));
    // A look file of the rally's mod is in the folder of its builder's files.
    let reads_a_look =
        m.id == own && (stages.iter()).any(|s| matches!(s.conditions.look, Some(Look::File(_))));
    if m.id != own && !m.alters_game && !builds && !gives_a_stage {
        return Vec::new();
    }
    let reaches = |piece: &Piece| match piece {
        Piece::Every | Piece::GameCar(_) | Piece::OtherCar(_) | Piece::AddedCar(_) => true,
        Piece::Rally(_) => false,
        Piece::Builder => builds || reads_a_look,
        Piece::Stage(name) => stages
            .iter()
            .any(|s| matches!(&s.place, Place::Mod(id) if id.mod_id == *m.id && id.name() == name)),
        Piece::GameStage(number) => stages.iter().any(|s| match &s.place {
            Place::Game { course, .. } => course == number,
            Place::Mod(id) => base_of(id) == Some(*number),
        }),
    };
    let mut parts: Vec<(String, Fingerprint)> = m
        .pieces
        .iter()
        .filter(|(piece, _)| reaches(piece))
        .map(|(piece, print)| (piece_text(m.id, piece), *print))
        .collect();
    if m.id == own || !parts.is_empty() {
        parts.push((format!("{} settings", m.id.as_str()), m.settings));
    }
    parts
}

fn piece_text(id: &ModId, piece: &Piece) -> String {
    let what = match piece {
        Piece::Every => "every".to_owned(),
        Piece::Stage(name) => format!("stage {name}"),
        Piece::Rally(name) => format!("rally {name}"),
        Piece::GameStage(number) => format!("game stage {number}"),
        Piece::GameCar(number) => format!("game car {number}"),
        Piece::OtherCar(car) => format!("other car {car}"),
        Piece::AddedCar(name) => format!("added car {name}"),
        Piece::Builder => "builder".to_owned(),
    };
    format!("{} {what}", id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINNED: [&str; 5] = [
        "51e981953be4d01e",
        "a3596629b60d202c",
        "f747326285808263",
        "0d09946f5fb8aa3d",
        "b048d4302e8f2757",
    ];
    const RALLY: &str = "name = \"Tour\"\n[[stage]]\nstage = \"hill\"\n[[stage]]\nstage = \"dale\"\n\
                         [[stage]]\ncourse = 41\ndirection = \"reverse\"\n";

    fn own() -> ModId {
        ModId::new("tours").unwrap()
    }

    fn rally(text: &str) -> Rally {
        Rally::parse(&own(), "tour", text).unwrap()
    }

    fn file<'a>(piece: Piece, key: &'a str, text: &'a str) -> PieceFile<'a> {
        PieceFile {
            piece,
            key,
            variant: "",
            bytes: text.as_bytes(),
        }
    }

    fn pieces(hill: &str, dale: &str, table: &str) -> Vec<(Piece, Fingerprint)> {
        race_pieces([
            file(Piece::Stage("hill".into()), "stages/hill/stage.toml", hill),
            file(Piece::Stage("dale".into()), "stages/dale/stage.toml", dale),
            file(Piece::Every, "files/tyres.txt", table),
            file(Piece::Rally("tour".into()), "rallies/tour.toml", table),
        ])
    }

    fn keys(
        rally: &Rally,
        own_pieces: &[(Piece, Fingerprint)],
        others: &[ModParts<'_>],
    ) -> RecordKeys {
        let own = own();
        let mut mods = vec![ModParts {
            id: &own,
            pieces: own_pieces,
            settings: Fingerprint(0),
            alters_game: false,
        }];
        mods.extend(others.iter().map(|m| ModParts {
            id: m.id,
            pieces: m.pieces,
            settings: m.settings,
            alters_game: m.alters_game,
        }));
        keys_of(rally, &own, Fingerprint(9), &mods, |id| {
            (id.name() == "hill").then_some(7)
        })
    }

    /// The keys are in the players' files: a change of how they are made loses every record.
    #[test]
    fn the_keys_never_change() {
        let files = pieces("base = 7\n", "base = 8\n", "1");
        let given = RALLY.replace(
            "stage = \"hill\"\n",
            "stage = \"hill\"\nlook = 21\nrain = 9\n",
        ) + "[arcade]\nrivals = 20\nclock = 0.9\n";
        let plain = keys(&rally(&given), &files, &[]);
        assert_eq!(plain.rally, Fingerprint(9));
        assert_eq!(plain.stages.len(), 3);
        let built = "name = \"R\"\n[course]\nprogram = \"tours:course_builder\"\n[course.args]\n\
                     steps = 4\n[course.rules]\ndamage = \"half\"\ntyres = true\n\
                     [[stage]]\ncourse = 41\n[[stage]]\ncourse = 42\n";
        let built = keys(&rally(built), &files, &[]);
        assert_eq!(built.stages.len(), 1);
        let all = [
            plain.stages[0],
            plain.stages[2],
            plain.scores,
            built.stages[0],
            stage_of_whole(Fingerprint(9), 2),
        ];
        assert_eq!(all.map(|key| key.to_string()), PINNED);
    }

    /// A stage run in a look file of its mod has the builder's files, where such a file is, in its
    /// key; a stage without one does not.
    #[test]
    fn a_look_file_counts_for_the_stage_run_in_it() {
        let text = RALLY.replacen(
            "stage = \"hill\"\n",
            "stage = \"hill\"\nlook = \"programs/dusk.look\"\n",
            1,
        );
        let with = |print: u64| keys(&rally(&text), &[(Piece::Builder, Fingerprint(print))], &[]);
        let (a, b) = (with(1), with(2));
        assert_ne!(a.stages[0], b.stages[0]);
        assert_eq!(a.stages[1..], b.stages[1..]);
    }

    /// A variant's file counts for the piece of the file it stands for.
    #[test]
    fn a_variants_file_is_of_the_piece_it_stands_for() {
        let of = |text: &'static str| {
            race_pieces([
                file(Piece::GameStage(41), "srclvls/level41/cdat00c", "road"),
                PieceFile {
                    variant: "variant wet yes wet",
                    ..file(Piece::GameStage(41), "srclvls/level41/cdat00c", text)
                },
                file(Piece::Every, "files/a.txt", "1"),
            ])
        };
        let (a, b) = (of("wet"), of("dry"));
        assert_eq!(a.len(), 2);
        assert_eq!(a[0], b[0]);
        assert_ne!(a[1], b[1]);
    }

    #[test]
    fn only_the_changed_stage_gets_another_key() {
        let before = keys(&rally(RALLY), &pieces("base = 7\n", "base = 8\n", "1"), &[]);
        let after = keys(&rally(RALLY), &pieces("base = 7\n", "base = 9\n", "1"), &[]);
        assert_eq!(before.stages[0], after.stages[0]);
        assert_ne!(before.stages[1], after.stages[1]);
        assert_eq!(before.stages[2], after.stages[2]);
        assert_ne!(before.scores, after.scores);
        // A file every race reads reaches all of them.
        let table = keys(&rally(RALLY), &pieces("base = 7\n", "base = 8\n", "2"), &[]);
        assert!((0..3).all(|n| before.stages[n] != table.stages[n]));
    }

    #[test]
    fn a_moved_stage_and_other_texts_keep_the_key() {
        let files = pieces("base = 7\n", "base = 8\n", "1");
        let before = keys(&rally(RALLY), &files, &[]);
        let moved = keys(
            &rally(
                "name = \"Another name\"\n[[stage]]\nstage = \"dale\"\n[[stage]]\nstage = \"hill\"\n",
            ),
            &files,
            &[],
        );
        assert_eq!(moved.stages, [before.stages[1], before.stages[0]]);
        let named = pieces(
            "name = \"Hill\"\ndescription = \"Up\"\nbase = 7\n",
            "base = 8\n",
            "1",
        );
        assert_eq!(keys(&rally(RALLY), &named, &[]), before);
    }

    #[test]
    fn a_stage_driven_another_way_has_another_key() {
        let files = pieces("base = 7\n", "base = 8\n", "1");
        let before = keys(&rally(RALLY), &files, &[]);
        let turned = RALLY.replace("direction = \"reverse\"", "direction = \"forward\"");
        let after = keys(&rally(&turned), &files, &[]);
        assert_eq!(before.stages[..2], after.stages[..2]);
        assert_ne!(before.stages[2], after.stages[2]);
    }

    /// Another mod counts for the stages its files reach, and only while it changes the game.
    #[test]
    fn another_mod_reaches_the_stages_it_changes() {
        let files = pieces("base = 7\n", "base = 8\n", "1");
        let (tuning, before) = (
            ModId::new("tuning").unwrap(),
            keys(&rally(RALLY), &files, &[]),
        );
        let with = |piece: Piece, alters_game: bool| {
            keys(
                &rally(RALLY),
                &files,
                &[ModParts {
                    id: &tuning,
                    pieces: &[(piece, Fingerprint(5))],
                    settings: Fingerprint(0),
                    alters_game,
                }],
            )
        };
        let same = |keys: &RecordKeys| -> Vec<bool> {
            keys.stages
                .iter()
                .zip(&before.stages)
                .map(|(a, b)| a == b)
                .collect()
        };
        // The game's stage 7 is the one the hill is made on; the rally drives the game's stage 41.
        assert_eq!(same(&with(Piece::GameStage(7), true)), [false, true, true]);
        assert_eq!(same(&with(Piece::GameStage(41), true)), [true, true, false]);
        assert_eq!(same(&with(Piece::GameStage(20), true)), [true, true, true]);
        assert_eq!(same(&with(Piece::GameCar(4), true)), [false; 3]);
        assert_eq!(same(&with(Piece::GameCar(4), false)), [true; 3]);
    }

    #[test]
    fn a_setting_that_changes_play_changes_every_key() {
        let (own, files) = (own(), pieces("base = 7\n", "base = 8\n", "1"));
        let with = |settings: u64| {
            let mods = [ModParts {
                id: &own,
                pieces: &files,
                settings: Fingerprint(settings),
                alters_game: false,
            }];
            keys_of(&rally(RALLY), &own, Fingerprint(9), &mods, |_| None)
        };
        let (a, b) = (with(1), with(2));
        assert!(a.stages.iter().zip(&b.stages).all(|(a, b)| a != b));
    }

    #[test]
    fn a_manifests_texts_are_left_out_only_at_its_head() {
        let of =
            |text: &str| String::from_utf8(without_texts(text.as_bytes()).into_owned()).unwrap();
        assert_eq!(of("name = \"A\"\nbase = 3\n"), "base = 3\n");
        assert_eq!(
            of("base = 3\n[times]\nname = 1\n"),
            "base = 3\n[times]\nname = 1\n"
        );
        let long = "description = \"\"\"a\nbase = 4\n\"\"\"\nbase = 3\n";
        assert_eq!(of(long), long);
        // A name written on several lines is one the plain reading cannot follow.
        assert_eq!(of("named = 1\n"), "named = 1\n");
    }
}
