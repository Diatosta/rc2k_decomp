//! The pace notes' load run over whole course files, outside a race: the game's stages and the
//! connected rallies' joined courses (both need a game install, `RC2K_GOLDEN_INSTALL`).
//!
//! The checkpoints' distances and angles are made as the stage's loading makes them (the route's
//! marker faces chained from the first, each one's first point), so the walk reads what the game's
//! walk reads.

use crate::math::x87;
use rc2k_core::race::pace_file::CourseRoute;
use rc2k_core::race::pace_notes::{Course, IMAGE_LEN, NOTE_ROOM, Notes, ROOM, Room, Stage, Table};
use rc2k_core::stage_edit::check::route;
use rc2k_core::stage_edit::image::{CHAIN, CHAIN_BACK, CourseImage, dword};

/// A course's route as the pace notes' walk asks it.
pub(super) struct OnFile<'a> {
    image: &'a CourseImage,
    /// The route's marker faces in order.
    pub(super) faces: Vec<u32>,
    pub(super) distances: Vec<u32>,
    /// As the game's angle table is read: entry n is link n + 1's angle, the last one repeated.
    pub(super) angles: Vec<u32>,
    words: [u8; 0x1034],
}

impl<'a> OnFile<'a> {
    pub(super) fn new(image: &'a CourseImage, kind: u8) -> Self {
        let faces = route(image, kind);
        let xz = |n: usize| {
            let p = image.points[dword(&image.faces[faces[n] as usize], 4) as usize];
            [p[0], p[2]]
        };
        let count = faces.len() as u32;
        let mut distances = Vec::new();
        let mut angles = Vec::new();
        if count >= 2 {
            distances = rc2k_core::race::best_line::distances(count - 1, |k| {
                let (a, b) = (xz(k as usize + 1), xz(k as usize));
                x87::int_hypot(a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1])) as u32
            });
            let (writes, _) = rc2k_core::race::best_line::link_angles(
                count,
                |b| {
                    let (p, q) = (xz(b as usize - 1), xz(b as usize));
                    let (dx, dz) = (q[0].wrapping_sub(p[0]), q[1].wrapping_sub(p[1]));
                    x87::angle_scaled3_to_int(dx, dz, 0.5f32, 65536.0f32, 65536.0f32) as u32
                },
                || unreachable!("two checkpoints or more"),
            );
            let mut table = vec![0u32; count as usize + 2];
            for (place, angle) in writes {
                table[place as usize] = angle;
            }
            angles = table[2..].to_vec();
        }
        OnFile {
            image,
            faces,
            distances,
            angles,
            words: crate::physics::pace_store::PaceNotes::new().distance_words,
        }
    }

    fn course(&self) -> Course {
        Course {
            faces: 0,
            window: (0, self.image.faces.len() as u32 * 0x40),
            count: self.faces.len() as u32,
        }
    }
}

impl Stage for OnFile<'_> {
    fn checkpoint_face(&self, k: u32) -> u32 {
        self.faces.get(k as usize).copied().unwrap_or(0)
    }
    fn distance(&self, k: u32) -> u32 {
        self.distances.get(k as usize).copied().unwrap_or(0)
    }
    fn angle(&self, k: u32) -> u32 {
        self.angles.get(k as usize).copied().unwrap_or(0)
    }
    fn slot_offset(&self, slot: u32) -> u32 {
        crate::physics::figures::PACE_SLOT_OFFSETS[slot as usize]
    }
    fn word(&self, tens: u32) -> u8 {
        self.words[tens as usize]
    }
    fn face_byte(&self, at: u32) -> u8 {
        self.image.faces[(at / 0x40) as usize][(at % 0x40) as usize]
    }
}

/// The notes a route holds, counted straight from its slots (from two checkpoints after the first
/// timed one, as the load starts).
fn notes_in(stage: &OnFile) -> u32 {
    let codes: Vec<u8> = stage
        .faces
        .iter()
        .flat_map(|&f| {
            crate::physics::figures::PACE_SLOT_OFFSETS
                .map(|at| stage.image.faces[f as usize][at as usize])
        })
        .collect();
    let Some(first) = stage
        .faces
        .iter()
        .position(|&f| stage.image.faces[f as usize][0x26] == 2)
    else {
        return 0;
    };
    let (mut notes, mut open) = (0, false);
    for &c in &codes[(first + 2) * 8 + 1..] {
        let c = u32::from(c);
        if !open && c != 0 && c != 0x62 && c < 0x64 {
            open = true;
        } else if open && (c == 0x62 || c == 0x64) {
            open = false;
            notes += 1;
        }
    }
    notes
}

pub(super) fn unpacked(file: &[u8]) -> Vec<u8> {
    let dwords = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
    let mut buffer = vec![0u8; dwords * 4 + file.len() + 0x10];
    buffer[..file.len()].copy_from_slice(file);
    let written = rc2k_core::files::packed::unpack(&mut buffer, file.len()).unwrap();
    buffer.truncate(written);
    buffer
}

pub(super) fn install() -> std::path::PathBuf {
    std::env::var_os("RC2K_GOLDEN_INSTALL")
        .expect("RC2K_GOLDEN_INSTALL is not set")
        .into()
}

/// The game's install read for the connected builder (names matched without regard to case; a
/// stage's source course is the packed one); the joins from the worktree's connected mod.
struct InstallFiles {
    install: std::path::PathBuf,
    programs: std::path::PathBuf,
}

impl rc2k_joined::program::Source for InstallFiles {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, rc2k_joined::program::ReadError> {
        use rc2k_joined::program::ReadError;
        if key == rc2k_joined::program::JOINS_FILE {
            return std::fs::read(self.programs.join("joins.toml"))
                .map_err(|_| ReadError::NotFound);
        }
        if let Some(name) = key.strip_prefix("programs/joins/") {
            return std::fs::read(self.programs.join("joins").join(name))
                .map_err(|_| ReadError::NotFound);
        }
        let (key, packed) = match key.strip_prefix("srclvls/") {
            Some(rest) => (format!("files/levels/{rest}.sq"), true),
            None => (key.to_owned(), false),
        };
        let mut path = self.install.clone();
        for part in key.split('/') {
            let found = std::fs::read_dir(&path)
                .map_err(|_| ReadError::NotFound)?
                .flatten()
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
                .ok_or(ReadError::NotFound)?;
            path = found.path();
        }
        let bytes = std::fs::read(path).map_err(|_| ReadError::NotFound)?;
        Ok(if packed { unpacked(&bytes) } else { bytes })
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

/// The original's tables: 1024 entries, 0x4000 bytes of text.
const ORIGINAL: Room = Room {
    notes: 1024,
    text: 0x4000,
};

/// Each connected rally of the game's stages, both ways: a joined course holds more notes than
/// the original's tables (which wrote on past their ends), and every one fits the game's room.
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn connected_rallies_fit_the_pace_notes_room() {
    let mut files = InstallFiles {
        install: install(),
        programs: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("mods/connected/programs"),
    };
    let mut most = 0;
    for target in rc2k_joined::doc_entries::legacy_targets() {
        let (places, direction) = rc2k_joined::doc_entries::legacy_stages_of(&target).unwrap();
        let request = rc2k_joined::program::Request::game(places, direction);
        let built = rc2k_joined::program::build(&mut files, &request, "").unwrap();
        let image = CourseImage::parse(&built.course.file()).unwrap();
        for kind in [CHAIN, CHAIN_BACK] {
            let stage = OnFile::new(&image, kind);
            let notes = notes_in(&stage);
            let (made, _) = load(ROOM, &stage, vec![0; IMAGE_LEN]);
            assert_eq!(made.done, Ok(()), "{target} {kind:#x}");
            assert_eq!(made.count, notes + 1, "{target} {kind:#x}");
            let (original, _) = load(ORIGINAL, &stage, vec![0; ORIGINAL.image_len()]);
            if notes + 2 > ORIGINAL.notes {
                assert_eq!(
                    original.done,
                    Err(rc2k_core::Invalid(
                        "more pace notes than the tables have room for"
                    ))
                );
            } else {
                assert_eq!(original, made, "{target} {kind:#x}");
            }
            most = most.max(notes);
            println!(
                "PACE {target} {kind:#x}: {} checkpoints, {notes} notes, {} groups, {} text bytes",
                stage.faces.len(),
                made.groups,
                made.text.len()
            );
        }
    }
    assert!(most > ORIGINAL.notes, "the longest course has {most} notes");
    assert!(most + 2 <= NOTE_ROOM, "the longest course has {most} notes");
}

/// The tables a load made: its outcome, the counts, the entries in use and the text.
#[derive(Debug, PartialEq, Eq)]
struct Made {
    done: Result<(), rc2k_core::Invalid>,
    count: u32,
    groups: u32,
    notes: Vec<[u32; 4]>,
    groups_at: Vec<[u32; 2]>,
    text: Vec<u8>,
}

/// The load of `stage` on tables of `room`, over the image an earlier load left (as the game's
/// tables are, stage after stage), which it hands back.
fn load(room: Room, stage: &OnFile, image: Vec<u8>) -> (Made, Vec<u8>) {
    let mut m = Notes::with_room(room, 0, image, stage.course(), stage);
    let done = m.init();
    let (count, groups) = (m.count().unwrap(), m.groups().unwrap());
    let entry = |t, i| m.entry(t, i).unwrap();
    let notes = (0..=count)
        .map(|i| {
            [
                entry(Table::Starts, i),
                entry(Table::Ends, i),
                entry(Table::Kinds, i),
                entry(Table::Gaps, i),
            ]
        })
        .collect();
    let groups_at = (0..groups)
        .map(|i| {
            [
                entry(Table::GroupCheckpoints, i),
                entry(Table::GroupTexts, i),
            ]
        })
        .collect();
    let made = Made {
        done,
        count,
        groups,
        notes,
        groups_at,
        text: m.text().to_vec(),
    };
    (made, m.image)
}

/// Every stage of the game, both ways, one after the other: the tables the game's room makes are
/// the original's (the same notes, groups and calls).
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn the_game_stages_load_the_same_notes_as_in_the_original_room() {
    let mut levels: Vec<_> = std::fs::read_dir(install().join("files/levels"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    levels.sort();
    let (mut old, mut new) = (vec![0; ORIGINAL.image_len()], vec![0; IMAGE_LEN]);
    let mut routes = 0;
    for level in levels {
        // The 36 stages, levels 21 to 76 (the folders before them hold small courses that are
        // not raced).
        let stage = level
            .file_name()
            .and_then(|n| n.to_str()?.strip_prefix("LEVEL")?.parse::<u32>().ok());
        if stage.is_none_or(|n| n < 21) {
            continue;
        }
        let file = std::fs::read(level.join("CDAT00C.SQ")).unwrap();
        let image = CourseImage::parse(&unpacked(&file)).unwrap();
        for kind in [CHAIN, CHAIN_BACK] {
            let stage = OnFile::new(&image, kind);
            let (was, kept_old) = load(ORIGINAL, &stage, old);
            let (now, kept_new) = load(ROOM, &stage, new);
            assert_eq!(was, now, "{} {kind:#x}", level.display());
            assert_eq!(was.done, Ok(()), "{} {kind:#x}", level.display());
            (old, new) = (kept_old, kept_new);
            routes += 1;
            println!(
                "SAME {} {kind:#x}: {} notes, {} groups, {} text bytes",
                level.display(),
                was.count.saturating_sub(1),
                was.groups,
                was.text.len()
            );
        }
    }
    assert_eq!(routes, 72);
}

/// The pace files' measure of a link (`rc2k_core::race::pace_file::link_length`, whole numbers)
/// is the game's float one, over lengths from nothing to the widest a course holds.
#[test]
fn a_pace_files_link_length_is_the_games() {
    use rc2k_core::race::pace_file::link_length;
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for round in 0..200_000u32 {
        // Short links like the route's (about 8 m), then any coordinates at all.
        let span = if round % 2 == 0 { 1 << 24 } else { u32::MAX };
        let mut coordinate = || (next() as u32 % span) as i32;
        let (a, b) = ([coordinate(), coordinate()], [coordinate(), coordinate()]);
        let game = x87::int_hypot(b[0].wrapping_sub(a[0]), b[1].wrapping_sub(a[1])) as u32;
        assert_eq!(link_length(a, b), game, "{a:?} {b:?}");
    }
}

/// Every stage of the game, both ways: the pace files' route (`rc2k_core::race::pace_file::Route`)
/// has the game's distances and its start line where the game's walk finds it.
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn the_pace_files_routes_are_the_games() {
    use rc2k_core::race::pace_file::{Direction, Route};
    let mut routes = 0;
    for level in std::fs::read_dir(install().join("files/levels"))
        .unwrap()
        .flatten()
    {
        let stage = level
            .file_name()
            .to_str()
            .and_then(|n| n.strip_prefix("LEVEL")?.parse::<u32>().ok());
        if stage.is_none_or(|n| n < 21) {
            continue;
        }
        let file = std::fs::read(level.path().join("CDAT00C.SQ")).unwrap();
        let image = CourseImage::parse(&unpacked(&file)).unwrap();
        for direction in Direction::ALL {
            let game = OnFile::new(&image, direction.marker_kind());
            let route = Route::of_course(&image, direction);
            let at = level.path().display().to_string();
            assert_eq!(route.distances, game.distances, "{at} {direction:?}");
            let start = game
                .faces
                .iter()
                .position(|&f| image.faces[f as usize][0x26] == 2);
            assert_eq!(route.start, start, "{at} {direction:?}");
            routes += 1;
        }
    }
    assert_eq!(routes, 72);
}

/// Every stage of the game, both ways: the calls imported into a pace file
/// (`rc2k_core::race::pace_import`), written, read back and placed on the route again, make the
/// game's own groups and calls, wherever no note had to be left out.
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn imported_calls_placed_again_are_the_games() {
    use rc2k_core::race::pace_file::{Direction, PaceFile, Route, place};
    use rc2k_core::race::pace_import::{notes_of, put_codes};
    let mut levels: Vec<_> = std::fs::read_dir(install().join("files/levels"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    levels.sort();
    let (mut routes, mut same, mut notes, mut left) = (0, 0, 0, 0);
    let mut differ: Vec<String> = Vec::new();
    let mut grades = 0;
    for level in levels {
        let stage = level
            .file_name()
            .and_then(|n| n.to_str()?.strip_prefix("LEVEL")?.parse::<u32>().ok());
        if stage.is_none_or(|n| n < 21) {
            continue;
        }
        let file = std::fs::read(level.join("CDAT00C.SQ")).unwrap();
        let image = CourseImage::parse(&unpacked(&file)).unwrap();
        for direction in Direction::ALL {
            let at = format!("{} {}", level.display(), direction.key());
            let (read, left_out) = notes_of(&image, direction);
            let mut file = PaceFile::default();
            *file.notes_mut(direction) = Some(read);
            let text = file.to_text();
            let again = PaceFile::parse("level", &text).unwrap_or_else(|e| panic!("{at}: {e}"));
            assert_eq!(again, file, "{at}");
            let read = again.notes(direction).unwrap();
            let codes = place(read, &Route::of_course(&image, direction))
                .unwrap_or_else(|e| panic!("{at}: {e}"));
            let mut placed = image.clone();
            put_codes(&mut placed, direction, &codes);
            let kind = direction.marker_kind();
            let (was, _) = load(ROOM, &OnFile::new(&image, kind), vec![0; IMAGE_LEN]);
            let (now, _) = load(ROOM, &OnFile::new(&placed, kind), vec![0; IMAGE_LEN]);
            routes += 1;
            notes += read.len();
            left += left_out.len();
            // What the co-driver says: each group's checkpoint and its words up to the first NUL
            // (a 'b' right after a note's words leaves a hole in the game's text, which ends the
            // call there). The game's stages leave their finish with no end, which its last group
            // reads; read as a note, it has a group of its own and the walk's trailing group
            // follows it, after the finish, where nothing is called.
            let said = |m: &Made| -> Vec<(u32, Vec<u8>)> {
                (0..was.groups as usize)
                    .filter_map(|g| {
                        let [at, from] = *m.groups_at.get(g)?;
                        let words = m.text.get(from as usize..)?;
                        Some((at, words.iter().copied().take_while(|&b| b != 0).collect()))
                    })
                    .collect()
            };
            let graded = |c: u8| matches!(c, 0x01..=0x05 | 0x09..=0x0D | 0x11..=0x15 | 0x19..=0x1D);
            let (game, ours) = (said(&was), said(&now));
            let trailing = now.groups == was.groups || now.groups == was.groups + 1;
            let regraded = trailing
                && game.len() == ours.len()
                && game.iter().zip(&ours).all(|(g, o)| {
                    g.0 == o.0
                        && g.1.len() == o.1.len()
                        && g.1.iter().zip(&o.1).all(|(a, b)| {
                            a == b || (graded(*a) && graded(*b) && (a ^ b) & 0x18 == 0)
                        })
                });
            if left_out.is_empty() {
                if trailing && game == ours {
                    same += 1;
                } else if regraded {
                    // A note the file starts at its checkpoint's first slot where the game's
                    // started further on: the auto corner is graded from the heading one place
                    // before, a checkpoint earlier.
                    grades += 1;
                    println!("GRADE {at}: an auto corner graded otherwise");
                } else {
                    let g = (0..game.len())
                        .find(|&g| game.get(g) != ours.get(g))
                        .unwrap_or(0);
                    println!(
                        "DIFFER {at}: {} / {} groups, group {g}: {:x?} against the game's {:x?}",
                        now.groups,
                        was.groups,
                        ours.get(g),
                        game.get(g)
                    );
                    differ.push(at.clone());
                }
            } else {
                println!(
                    "{at}: {} left out, the calls {}: {}",
                    left_out.len(),
                    if trailing && game == ours {
                        "the same"
                    } else {
                        "differ"
                    },
                    left_out.join(" | ")
                );
            }
        }
    }
    println!(
        "{routes} routes, {same} with every note imported and the same calls, {grades} with an auto corner graded otherwise; {notes} notes imported, {left} left out"
    );
    assert_eq!(routes, 72);
    assert!(differ.is_empty(), "the calls differ on {differ:?}");
}

/// Each connected rally of the game's stages, both ways (one rally a region): what the co-driver
/// says along the joined course (`rc2k_core::race::pace_said`) is, within each stage's stretch,
/// what the stage alone says, note for note in the same order at the same checkpoints (but the
/// finish of a stage a road leads on from, which is taken out, and the distance word or "into"
/// before a stage's first note, which follows the road's last call). The lists are written under
/// `RC2K_PACE_LISTS` when it is set.
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn connected_rallies_say_each_stages_calls() {
    use rc2k_core::race::pace_file::{Corner, CourseRoute, Direction, Route, corner_of};
    use rc2k_core::race::pace_said::{Said, said_of_course};
    use rc2k_joined::program::Source;
    let heading = |dx, dz| x87::angle_scaled3_to_int(dx, dz, 0.5f32, 65536.0f32, 65536.0f32) as u32;
    let lists = std::env::var_os("RC2K_PACE_LISTS").map(std::path::PathBuf::from);
    let mut files = InstallFiles {
        install: install(),
        programs: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("mods/connected/programs"),
    };
    let mut differ: Vec<String> = Vec::new();
    for target in rc2k_joined::doc_entries::legacy_targets() {
        let (places, way) = rc2k_joined::doc_entries::legacy_stages_of(&target).unwrap();
        let request = rc2k_joined::program::Request::game(places.clone(), way);
        let built = rc2k_joined::program::build(&mut files, &request, "").unwrap();
        let joined = CourseImage::parse(&built.course.file()).unwrap();
        let along = said_of_course(&joined, Direction::Forward, heading)
            .unwrap_or_else(|e| panic!("{target}: {e}"));
        let direction = match way {
            rc2k_joined::Direction::Forward => Direction::Forward,
            rc2k_joined::Direction::Backward => Direction::Backward,
        };
        let joined_route = Route::of_course(&joined, Direction::Forward);
        let timed: Vec<usize> = route(&joined, CHAIN)
            .iter()
            .enumerate()
            .filter(|&(_, &f)| joined.faces[f as usize][0x26] == 2)
            .map(|(k, _)| k)
            .collect();
        let mut text = String::new();
        let line = |s: &Said, route: &Route| {
            format!(
                "  {:>5} {:>8.1} m: {}\n",
                s.start,
                route.metres_at(s.start).unwrap_or(f64::NAN),
                s.words()
            )
        };
        let mut in_stages = 0;
        for (n, stage) in built.report.stages.iter().enumerate() {
            let last_stage = n + 1 == built.report.stages.len();
            let file = files
                .read(&format!("srclvls/level{:02}/cdat00c", stage.number))
                .unwrap();
            let own_image = CourseImage::parse(&file).unwrap();
            let own_route = Route::of_course(&own_image, direction);
            let own_start = own_route.start.unwrap();
            let own_said = said_of_course(&own_image, direction, heading)
                .unwrap_or_else(|e| panic!("{target} stage {}: {e}", stage.number));
            let (first, last) = (stage.first_checkpoint, stage.last_checkpoint);
            let joined_start = *timed.iter().find(|&&k| k >= first).unwrap();
            let shift = |k: usize| k + joined_start - own_start;
            // The stage alone: up to its finish line where a road leads on, its finish calls
            // taken out there, else all.
            let own_finish = (shift(own_route.distances.len() - 1)).min(last);
            let own: Vec<Said> = own_said
                .iter()
                .filter(|s| shift(s.start) <= own_finish)
                .map(|s| {
                    let mut s = s.clone();
                    if !last_stage {
                        s.codes.retain(|&c| c != 0x2F);
                    }
                    s
                })
                .filter(|s| !s.codes.is_empty())
                .collect();
            let ours: Vec<&Said> = along
                .iter()
                .filter(|s| (first..=last).contains(&s.start))
                .collect();
            in_stages += ours.len();
            // A note that ends at the finish line, or ended past it (in the run-out the joined
            // course leaves out, where the stage alone leaves its `auto` corner ungraded), is
            // measured to the road's first link instead: its corner may be graded otherwise.
            let at_join = |s: &Said| !last_stage && shift(s.end) >= last;
            let corner = |c: u8| matches!(corner_of(c), Some(Corner::Graded { .. } | Corner::Auto));
            let same_note = |k: usize, a: &Said, b: &Said| {
                let words = |s: &Said| {
                    if k == 0 {
                        (None, false)
                    } else {
                        (s.distance, s.into)
                    }
                };
                if shift(a.start) != b.start || words(a) != words(b) {
                    return false;
                }
                if at_join(a) {
                    a.codes.len() == b.codes.len()
                        && a.codes
                            .iter()
                            .zip(&b.codes)
                            .all(|(x, y)| x == y || (corner(*x) && corner(*y)))
                } else {
                    shift(a.end) == b.end && a.codes == b.codes
                }
            };
            let regraded = own
                .iter()
                .zip(&ours)
                .filter(|(a, b)| at_join(a) && a.codes != b.codes)
                .count();
            let same = own.len() == ours.len()
                && own
                    .iter()
                    .zip(&ours)
                    .enumerate()
                    .all(|(k, (a, b))| same_note(k, a, b));
            let at = format!("{target} stage {}", stage.number);
            println!(
                "PACE {at}: the stage alone says {} notes, the joined course {} in its stretch (checkpoints {first} ..= {last}): {}{}",
                own.len(),
                ours.len(),
                if same { "the same" } else { "DIFFER" },
                if regraded > 0 {
                    format!(" ({regraded} corner at the finish line graded otherwise)")
                } else {
                    String::new()
                }
            );
            if !same {
                let k = (0..own.len().max(ours.len()))
                    .find(|&k| match (own.get(k), ours.get(k)) {
                        (Some(a), Some(b)) => !same_note(k, a, b),
                        _ => true,
                    })
                    .unwrap_or(0);
                let show = |s: Option<&Said>, shifted: bool| {
                    s.map(|s| {
                        let (start, end) = if shifted {
                            (shift(s.start), shift(s.end))
                        } else {
                            (s.start, s.end)
                        };
                        format!("{start}..{end} {:x?} {}", s.codes, s.words())
                    })
                };
                println!(
                    "  first difference, note {k}: alone {:?}, joined {:?}",
                    show(own.get(k), true),
                    show(ours.get(k).copied(), false)
                );
                differ.push(at.clone());
            }
            text.push_str(&format!(
                "stage {} alone ({} notes, checkpoints shifted by {}):\n",
                stage.number,
                own.len(),
                joined_start as i64 - own_start as i64
            ));
            for s in &own {
                text.push_str(&line(s, &own_route));
            }
            text.push_str(&format!("stage {} in the joined course:\n", stage.number));
            for s in &ours {
                text.push_str(&line(s, &joined_route));
            }
        }
        let on_roads = along.len() - in_stages;
        println!(
            "PACE {target}: {} notes along the joined course ({in_stages} in the stages, {on_roads} on the roads); the game's tables hold {}",
            along.len(),
            rc2k_core::race::pace_file::MOST_NOTES
        );
        assert!(along.len() <= rc2k_core::race::pace_file::MOST_NOTES);
        text.push_str("the whole joined course:\n");
        for s in &along {
            text.push_str(&line(s, &joined_route));
        }
        if let Some(dir) = &lists {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("{target}.txt")), text).unwrap();
        }
    }
    assert!(differ.is_empty(), "the calls differ in {differ:?}");
}
