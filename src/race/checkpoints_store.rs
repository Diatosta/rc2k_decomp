//! The checkpoint tables: for each checkpoint of the stage (up to `TABLE_ROOM`) its face, its face count,
//! its angle, its distance, its map place and its nearest replay cameras, then the two replay camera
//! lists. A plain record (`session::DrawArc`): written on the game's thread when the stage's best
//! line is stored and read there and, shared copy-on-write when a drawing scope opens, by the
//! drawing parts (`CheckpointsRef`).
//!
//! The tables lie one after the other in this order (`Checkpoints::record_value`), and a car's own
//! checkpoint number (which a replay frame puts in from the file, plus the look-aheads added to it)
//! is not held to a table's length: the `*_run_on` readers read a number past a table's end on into the
//! tables after it, and past the last one end the program.

use crate::memory::session::{ArcRead, DrawArc};

/// How many checkpoints a table has room for.
const ROOM: usize = rc2k_core::race::checkpoints::TABLE_ROOM;
/// The replay cameras a set's table has room for at least; a course with more has a longer table
/// (`Checkpoints::room_for_cameras`).
const BASE_CAMERAS: usize = rc2k_core::race::best_line::BASE_CAMERAS as usize;
/// The cameras the hash covers: those a game stage's sets were laid out with.
#[cfg(feature = "remote")]
const LEGACY_CAMERAS: usize = rc2k_core::race::best_line::LEGACY_CAMERAS;
/// The words the angle table and the distance table are apart: nothing reads or writes them, but a
/// number read on from the angles or the counts reaches them (they read 0).
const GAP: usize = 5148;

#[derive(Clone)]
pub struct Checkpoints {
    /// Each checkpoint's face number (`race::best_line`, `race::level_init`,
    /// `physics::passed_split_point`, `drive::drive_computer_car`).
    pub checkpoint_faces: [u32; ROOM],
    /// How many faces each checkpoint's kind has (`race::best_line`,
    /// `physics::track_checkpoints`).
    pub check_counts: [u32; ROOM - 2],
    /// Each link's angle, from +4 (the third): `race::best_line`, `race::pace_notes`,
    /// `physics::passed_split_point`.
    pub angles: [u32; ROOM],
    /// Each checkpoint's distance along the line (`race::best_line`, `race::pace_notes`,
    /// `race::frame_draw`, `race::init_overlay`).
    pub distances: [u32; ROOM],
    /// The map's x of each checkpoint (`race::best_line`, `race::map_scroll`).
    pub map_x: [u32; ROOM],
    /// The map's y of each checkpoint (`race::best_line`, `race::map_scroll`).
    pub map_y: [u32; ROOM],
    /// Each checkpoint's nearest replay camera of the first set
    /// (`physics::update_camera`, `race::best_line`).
    pub nearest_camera_1: [u32; ROOM],
    /// Each checkpoint's nearest camera of the second set (stage file section
    /// "replaycam2", entry kind 0x38; used by camera modes 0x2A ..= 0x2D, 9, 10:
    /// `rc2k_core::physics::camera_view::fixed_camera` true). The first set is the section
    /// "replaycam1" (kind 0x3C; modes 0x2E ..= 0x31, 7, 8).
    pub nearest_camera_2: [u32; ROOM],
    /// The line's length (`race::best_line`).
    pub line_length: u32,
    /// The first set's faces (`physics::update_camera`, `race::best_line`): `BASE_CAMERAS` long,
    /// or as many as the course has when it has more.
    pub replay_cameras_1: Vec<u32>,
    /// The second set's faces (section "replaycam2"; see `nearest_camera_2`), as long as the
    /// first.
    pub replay_cameras_2: Vec<u32>,
    /// Each checkpoint's distance along the line without the 32-bit wrap `distances` has, for a
    /// course longer than the engine's distances reach (`race::frame_draw`'s distance figure).
    /// Not one of the tables: nothing reads past it and a replay check does not hash it.
    pub wide_distances: Vec<u64>,
}

impl Checkpoints {
    pub fn new() -> Self {
        Self {
            checkpoint_faces: [0; ROOM],
            check_counts: [0; ROOM - 2],
            angles: [0; ROOM],
            distances: [0; ROOM],
            map_x: [0; ROOM],
            map_y: [0; ROOM],
            nearest_camera_1: [0; ROOM],
            nearest_camera_2: [0; ROOM],
            line_length: 0,
            replay_cameras_1: vec![0; BASE_CAMERAS],
            replay_cameras_2: vec![0; BASE_CAMERAS],
            wide_distances: Vec::new(),
        }
    }

    /// Room in both camera tables for `cameras` faces: they grow, as the course needs, and stay
    /// as long once longer (what an earlier stage left past a shorter list stays, as it did in
    /// the fixed table).
    pub fn room_for_cameras(&mut self, cameras: usize) {
        for table in [&mut self.replay_cameras_1, &mut self.replay_cameras_2] {
            if table.len() < cameras {
                table.resize(cameras, 0);
            }
        }
    }

    /// Takes the line's distances (each as the engine's table holds it, wrapped past 32 bits) and
    /// keeps them unwrapped as well: a step along the line is far below the wrap.
    pub fn set_wide_distances(&mut self, wrapped: &[u32]) {
        let mut sum = 0u64;
        let mut before = 0u32;
        self.wide_distances = wrapped
            .iter()
            .map(|&d| {
                sum += u64::from(d.wrapping_sub(before));
                before = d;
                sum
            })
            .collect();
    }

    /// The tables' words in the order they lie, the gap between the angles and the distances a
    /// run of zeros.
    fn runs(&self) -> [&[u32]; 12] {
        [
            &self.checkpoint_faces,
            &self.check_counts,
            &self.angles,
            &[0; GAP],
            &self.distances,
            &self.map_x,
            &self.map_y,
            &self.nearest_camera_1,
            &self.nearest_camera_2,
            core::slice::from_ref(&self.line_length),
            &self.replay_cameras_1,
            &self.replay_cameras_2,
        ]
    }

    /// The word `index` places from the start of the record, as the tables lie one after the
    /// other: a word past a table's end is the next table's first; none past the last table.
    fn record_value(&self, index: usize) -> Option<u32> {
        let mut left = index;
        for run in self.runs() {
            if let Some(&value) = run.get(left) {
                return Some(value);
            }
            left -= run.len();
        }
        None
    }

    /// Word `n` of a table whose word `first` of the record is its first entry read, run on
    /// through the tables after it. The byte offset is worked out in 32 bits, wrapping. A word past
    /// the record ends the program.
    fn run_on(&self, first: usize, n: usize) -> u32 {
        let offset = (first * 4).wrapping_add((n as u32).wrapping_mul(4) as usize);
        self.record_value(offset / 4).unwrap_or_else(|| {
            crate::memory::host_hooks::end(
                "a word past a table",
                crate::errors::BadInput("a word past the tables of its record"),
            )
        })
    }

    /// The hash lines of the tables: each table one run of dwords under its name, the gap a run of
    /// zeros under the name it was hashed under, `.reserved_f130` (`record_hash`'s way).
    #[cfg(feature = "remote")]
    pub fn hash(&self) -> u64 {
        use crate::drive::sim_hash::dword_run_hash;
        // The entries a game stage's tables had, as the replay check always hashed them.
        let old = rc2k_core::race::checkpoints::LEGACY_ROOM;
        [
            (".checkpoint_faces[0]", &self.checkpoint_faces[..old]),
            (".check_counts[0]", &self.check_counts[..old - 2]),
            (".angles[0]", &self.angles[..old]),
            (".reserved_f130[0]", &[0; GAP]),
            (".distances[0]", &self.distances[..old]),
            (".map_x[0]", &self.map_x[..old]),
            (".map_y[0]", &self.map_y[..old]),
            (".nearest_camera_1[0]", &self.nearest_camera_1[..old]),
            (".nearest_camera_2[0]", &self.nearest_camera_2[..old]),
            (".line_length", core::slice::from_ref(&self.line_length)),
            (
                ".replay_cameras_1[0]",
                &self.replay_cameras_1[..LEGACY_CAMERAS],
            ),
            (
                ".replay_cameras_2[0]",
                &self.replay_cameras_2[..LEGACY_CAMERAS],
            ),
        ]
        .iter()
        .fold(0, |sum, (path, run)| {
            sum.wrapping_add(dword_run_hash(path, run))
        })
    }
}

/// The tables as one reader finds them: the game's thread's own (read through the store when
/// used), or a drawing part's copy.
#[derive(Clone, Copy)]
pub enum CheckpointsRef<'a> {
    Store(&'a DrawArc<Checkpoints>),
    Copy(&'a Checkpoints),
}

impl CheckpointsRef<'_> {
    /// `f` on the tables as they stand (a short read: nothing in `f` may write the store).
    pub fn read<R>(self, f: impl FnOnce(&Checkpoints) -> R) -> R {
        match self {
            Self::Store(store) => f(&store.borrow()),
            Self::Copy(tables) => f(tables),
        }
    }
}

impl<'a> From<&'a ArcRead<Checkpoints>> for CheckpointsRef<'a> {
    fn from(copy: &'a ArcRead<Checkpoints>) -> Self {
        Self::Copy(copy)
    }
}

/// Entry `n` of `table`, which the callers hold below `MOST_CHECKS`: inside every one of
/// the tables. A number past the table ends the program.
fn in_table(table: &[u32], n: usize) -> u32 {
    table.get(n).copied().unwrap_or_else(|| {
        crate::memory::host_hooks::end(
            "a checkpoint number past its table",
            crate::errors::BadInput("a checkpoint number past its table"),
        )
    })
}

/// Where each readable table begins in the record, in words (the tables' lengths, in order).
const FACES_AT: usize = 0;
const COUNTS_AT: usize = ROOM;
const ANGLES_AT: usize = COUNTS_AT + ROOM - 2;
const DISTANCES_AT: usize = ANGLES_AT + ROOM + GAP;
const MAP_X_AT: usize = DISTANCES_AT + ROOM;
const MAP_Y_AT: usize = MAP_X_AT + ROOM;

// Each table has two readers. The plain one is for a checkpoint number the caller has held below
// `MOST_CHECKS` (the line's building, the nearest-checkpoint search, the start places): it stays in
// the table. The `*_run_on` one is for a car's own checkpoint (`Car.checkpoint`, which a replay
// frame puts in from the file, plus the look-aheads added to it): it reads on through the tables
// after the table.

/// Checkpoint `n`'s face (`checkpoint_faces[n]`), `n` below `MOST_CHECKS`.
pub fn face(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| in_table(&t.checkpoint_faces, n))
}

/// Checkpoint `n`'s face, run on past the table.
pub fn face_run_on(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| t.run_on(FACES_AT, n))
}

/// Checkpoint `n`'s angle, as the readers index it: the angles' third entry is checkpoint 0's;
/// `n` below `MOST_CHECKS`.
pub fn angle(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| in_table(&t.angles[2..], n))
}

/// Checkpoint `n`'s angle, run on past the table.
pub fn angle_run_on(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| t.run_on(ANGLES_AT + 2, n))
}

/// Checkpoint `n`'s distance, run on past the table.
pub fn distance_run_on(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| t.run_on(DISTANCES_AT, n))
}

/// Checkpoint `n`'s distance without the table's 32-bit wrap; past the line's last checkpoint the
/// table's own word (run on past the table).
pub fn wide_distance_run_on(table: CheckpointsRef, n: usize) -> u64 {
    table.read(|t| match t.wide_distances.get(n) {
        Some(&wide) => wide,
        None => u64::from(t.run_on(DISTANCES_AT, n)),
    })
}

/// Checkpoint `n`'s map x (`map_x[n]`), run on past the table.
pub fn map_x_run_on(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| t.run_on(MAP_X_AT, n))
}

/// Checkpoint `n`'s map y (`map_y[n]`), run on past the table.
pub fn map_y_run_on(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| t.run_on(MAP_Y_AT, n))
}

/// How many faces checkpoint `n`'s kind has (`check_counts[n]`), `n` below `MOST_CHECKS`.
pub fn check_count(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| in_table(&t.check_counts, n))
}

/// How many faces checkpoint `n`'s kind has, run on past the table.
pub fn check_count_run_on(table: CheckpointsRef, n: usize) -> u32 {
    table.read(|t| t.run_on(COUNTS_AT, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tables in one record of plain words, as they once were: found by byte offset.
    #[repr(C)]
    struct Layout {
        checkpoint_faces: [u32; ROOM],
        check_counts: [u32; ROOM - 2],
        angles: [u32; ROOM],
        padding_after_angles: [u32; GAP],
        distances: [u32; ROOM],
        map_x: [u32; ROOM],
        map_y: [u32; ROOM],
        nearest_camera_1: [u32; ROOM],
        nearest_camera_2: [u32; ROOM],
        line_length: u32,
        replay_cameras_1: [u32; BASE_CAMERAS],
        replay_cameras_2: [u32; BASE_CAMERAS],
    }

    impl Layout {
        /// Every word in field order (no padding: all are words).
        fn words(&self) -> Vec<u32> {
            [
                &self.checkpoint_faces[..],
                &self.check_counts,
                &self.angles,
                &self.padding_after_angles,
                &self.distances,
                &self.map_x,
                &self.map_y,
                &self.nearest_camera_1,
                &self.nearest_camera_2,
                core::slice::from_ref(&self.line_length),
                &self.replay_cameras_1,
                &self.replay_cameras_2,
            ]
            .concat()
        }
    }

    /// Both records with a different nonzero value in every word but the gap's zeros.
    fn filled() -> (Box<Layout>, Box<Checkpoints>) {
        let mut layout = Box::new(Layout {
            checkpoint_faces: [0; ROOM],
            check_counts: [0; ROOM - 2],
            angles: [0; ROOM],
            padding_after_angles: [0; GAP],
            distances: [0; ROOM],
            map_x: [0; ROOM],
            map_y: [0; ROOM],
            nearest_camera_1: [0; ROOM],
            nearest_camera_2: [0; ROOM],
            line_length: 0,
            replay_cameras_1: [0; BASE_CAMERAS],
            replay_cameras_2: [0; BASE_CAMERAS],
        });
        let mut plain = Box::new(Checkpoints::new());
        let mut next = 0u32;
        macro_rules! fill {
            ($($field:ident),*) => {$(
                for (cell, word) in layout.$field.iter_mut().zip(plain.$field.iter_mut()) {
                    next += 1;
                    *cell = next;
                    *word = next;
                }
            )*};
        }
        fill!(checkpoint_faces, check_counts, angles);
        fill!(distances, map_x, map_y, nearest_camera_1, nearest_camera_2);
        next += 1;
        layout.line_length = next;
        plain.line_length = next;
        fill!(replay_cameras_1, replay_cameras_2);
        (layout, plain)
    }

    /// The earlier way: the word found by byte offset in the record.
    fn oracle(words: &[u32], field: usize, n: usize) -> Option<u32> {
        let offset = field.wrapping_add(((n as u32).wrapping_mul(4)) as usize);
        offset
            .is_multiple_of(4)
            .then(|| words.get(offset / 4).copied())
            .flatten()
    }

    /// The new reader's word, or none past the record (where it ends the program).
    fn reach(plain: &Checkpoints, first: usize, n: usize) -> Option<u32> {
        let offset = (first * 4).wrapping_add((n as u32).wrapping_mul(4) as usize);
        plain.record_value(offset / 4)
    }

    #[test]
    fn the_tables_lie_as_the_cell_record_did() {
        let (layout, plain) = filled();
        assert_eq!(
            plain.runs().iter().map(|run| run.len()).sum::<usize>() * 4,
            core::mem::size_of::<Layout>()
        );
        for (name, at, offset) in [
            (
                "faces",
                FACES_AT,
                core::mem::offset_of!(Layout, checkpoint_faces),
            ),
            (
                "counts",
                COUNTS_AT,
                core::mem::offset_of!(Layout, check_counts),
            ),
            ("angles", ANGLES_AT, core::mem::offset_of!(Layout, angles)),
            (
                "distances",
                DISTANCES_AT,
                core::mem::offset_of!(Layout, distances),
            ),
            ("map_x", MAP_X_AT, core::mem::offset_of!(Layout, map_x)),
            ("map_y", MAP_Y_AT, core::mem::offset_of!(Layout, map_y)),
        ] {
            assert_eq!(at * 4, offset, "{name}");
        }
        let _ = layout;
    }

    #[test]
    fn the_run_on_readers_reach_what_the_byte_offset_found() {
        let (layout, plain) = filled();
        let words = layout.words();
        assert_eq!(words.len() * 4, core::mem::size_of::<Layout>());
        let end = words.len() + 3;
        macro_rules! check {
            ($field:ident, $skip:expr, $at:expr, $reader:ident) => {
                for n in 0..end {
                    let field = core::mem::offset_of!(Layout, $field) + 4 * $skip;
                    let new = reach(&plain, field / 4, n);
                    assert_eq!(new, oracle(&words, field, n), "{} {n}", stringify!($field));
                    assert_eq!(field / 4, $at + $skip);
                    if let Some(word) = new {
                        assert_eq!($reader(CheckpointsRef::Copy(&plain), n), word);
                    }
                }
            };
        }
        check!(checkpoint_faces, 0, FACES_AT, face_run_on);
        check!(angles, 2, ANGLES_AT, angle_run_on);
        check!(distances, 0, DISTANCES_AT, distance_run_on);
        check!(map_x, 0, MAP_X_AT, map_x_run_on);
        check!(map_y, 0, MAP_Y_AT, map_y_run_on);
        check!(check_counts, 0, COUNTS_AT, check_count_run_on);
        // Counts that wrap in 32 bits.
        let wide = usize::try_from(0x1_0000_0000u64).ok();
        for n in [0x4000_0000usize, 0x4000_0001, 0xFFFF_FFFF]
            .into_iter()
            .chain(wide)
        {
            let field = core::mem::offset_of!(Layout, map_x);
            assert_eq!(reach(&plain, field / 4, n), oracle(&words, field, n));
        }
    }

    #[test]
    fn a_word_past_a_table_is_the_next_tables_first() {
        let (_, plain) = filled();
        let at = CheckpointsRef::Copy(&plain);
        assert_eq!(distance_run_on(at, ROOM), plain.map_x[0]);
        assert_eq!(map_x_run_on(at, ROOM + 1), plain.map_y[1]);
        assert_eq!(check_count_run_on(at, ROOM - 2), plain.angles[0]);
        assert_eq!(distance_run_on(at, 3), plain.distances[3]);
        // The gap reads zero.
        assert_eq!(angle_run_on(at, ROOM - 2), 0);
    }
}
