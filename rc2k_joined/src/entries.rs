//! The texture entries of a connected course. A face names its texture by a byte, an entry of its
//! stage's table, and the stages' tables are not one, so the builder works with the stages' own
//! tables as banks, one a stage: the faces of a stage keep their numbers (the stage's table is the
//! one they are read in), and the generated roads' faces name entries that the banks of both stages
//! they join hold alike (`Planner`): for each road a few entries that neither of its two stages'
//! faces use, which the two banks (and the other road's, where it leaves the stage) hold as copies
//! of the entries the road's textures are in the stages.
//!
//! The finished course has one table instead (`unify`): every entry any face reads, each once
//! whatever stage's table or road it came from, the faces' numbers changed to the table's.

use super::BuildError;
use super::course::{
    FaceBytes, MOST_TEXTURES, dword, is_geometry, second_texture_of, set_dword, set_textures,
    texture_of,
};
use super::prefs::{FRAMES, FRAMES_AT, SPEEDS_AT, TEXTURES, TEXTURES_AT, TINTS_AT, Table};
use crate::game::PREFS_SIZE;
use std::collections::HashMap;
use std::ops::Range;

/// A texture entry copied into a road's entries.
#[derive(Clone, Copy, Debug)]
struct EntryCopy {
    stage: usize,
    from: usize,
    to: usize,
    frames: [u8; FRAMES],
}

/// A texture entry of a road's own: a texture number and tint that no stage's table has.
#[derive(Clone, Copy, Debug)]
struct OwnEntry {
    to: usize,
    number: u32,
    tint: u32,
}

/// Plans the road entries: the entries of each road's textures, the same in the banks of the two
/// stages it joins.
#[derive(Clone)]
pub struct Planner {
    prefs: Vec<Vec<u8>>,
    /// The entries each stage's faces use.
    used: Vec<Vec<bool>>,
    /// The entries each road holds.
    taken: Vec<Vec<bool>>,
    copies: Vec<Vec<EntryCopy>>,
    owns: Vec<Vec<OwnEntry>>,
    memo: Vec<HashMap<(usize, usize), usize>>,
}

impl Planner {
    /// A planner for the stages with these preferences and used entries (`prefs::plan`).
    pub fn new(prefs: &[Vec<u8>], used: Vec<Vec<bool>>) -> Self {
        let roads = prefs.len().saturating_sub(1);
        Self {
            prefs: prefs.to_vec(),
            used,
            taken: vec![vec![false; TEXTURES]; roads],
            copies: vec![Vec::new(); roads],
            owns: vec![Vec::new(); roads],
            memo: vec![HashMap::new(); roads],
        }
    }

    /// The entry that road `road` (between stages `road` and `road + 1`) names for entry `from` of
    /// stage `stage`'s table (0 for none): a free place in both stages' tables, with the entry
    /// copied there, and its frames. Refused: no free place.
    pub fn entry(&mut self, road: usize, stage: usize, from: u8) -> Result<u8, BuildError> {
        if from == 0 {
            return Ok(0);
        }
        let from = usize::from(from);
        if let Some(&to) = self.memo[road].get(&(stage, from)) {
            return Ok(to as u8);
        }
        let to = self.free_entry(road)?;
        self.memo[road].insert((stage, from), to);
        let table = Table {
            bytes: &self.prefs[stage],
        };
        let source_frames = table.frames(from);
        let mut frames = [0u8; FRAMES];
        for (slot, &frame) in frames.iter_mut().zip(&source_frames) {
            *slot = self.entry(road, stage, frame)?;
        }
        self.copies[road].push(EntryCopy {
            stage,
            from,
            to,
            frames,
        });
        Ok(to as u8)
    }

    /// A free place in both stages' tables of road `road` (not one of the stages' faces' and not
    /// one of the neighbouring roads', those before it and those after it: a road asked for
    /// another entry once the roads after it are planned must not take theirs), taken for the road.
    fn free_entry(&mut self, road: usize) -> Result<usize, BuildError> {
        let before = road.checked_sub(1);
        let after = (road + 1 < self.taken.len()).then_some(road + 1);
        let to = (1..TEXTURES)
            .find(|&t| {
                !self.used[road][t]
                    && !self.used[road + 1][t]
                    && !self.taken[road][t]
                    && before.is_none_or(|b| !self.taken[b][t])
                    && after.is_none_or(|a| !self.taken[a][t])
            })
            .ok_or_else(|| BuildError::new("no free texture entry for a road"))?;
        self.taken[road][to] = true;
        Ok(to)
    }

    /// An entry of road `road`'s own, held in both stages' banks: it names texture `number`, with
    /// the tint given, and is not animated (the fade's textures, `blend`).
    pub fn own_entry(&mut self, road: usize, number: u32, tint: u32) -> Result<u8, BuildError> {
        let to = self.free_entry(road)?;
        self.owns[road].push(OwnEntry { to, number, tint });
        Ok(to as u8)
    }

    /// How many entries road `road` holds, the copies of its stages' and its own.
    pub fn entries(&self, road: usize) -> usize {
        self.copies[road].len() + self.owns[road].len()
    }

    /// Each stage's bank: its preferences with the entries of the roads on each side written in.
    pub fn banks(&self) -> Vec<Vec<u8>> {
        let roads = self.copies.len();
        (0..self.prefs.len())
            .map(|stage| {
                let mut bytes = self.prefs[stage].clone();
                debug_assert_eq!(bytes.len(), PREFS_SIZE);
                let beside = stage.checked_sub(1).into_iter().chain(Some(stage));
                for road in beside.filter(|&r| r < roads) {
                    for copy in &self.copies[road] {
                        write_entry(&mut bytes, &self.prefs[copy.stage], copy);
                    }
                    for own in &self.owns[road] {
                        write_own(&mut bytes, own);
                    }
                }
                bytes
            })
            .collect()
    }
}

/// Entry `copy.to` of `into`, the entry `copy.from` of `source`, its frames as given.
fn write_entry(into: &mut [u8], source: &[u8], copy: &EntryCopy) {
    let (from, to) = (copy.from, copy.to);
    into[TEXTURES_AT + 4 * to..TEXTURES_AT + 4 * to + 4]
        .copy_from_slice(&dword(source, TEXTURES_AT + 4 * from).to_le_bytes());
    into[TINTS_AT + 4 * to..TINTS_AT + 4 * to + 4]
        .copy_from_slice(&dword(source, TINTS_AT + 4 * from).to_le_bytes());
    into[SPEEDS_AT + to] = source[SPEEDS_AT + from];
    into[FRAMES_AT + FRAMES * to..FRAMES_AT + FRAMES * (to + 1)].copy_from_slice(&copy.frames);
}

/// Entry `own.to` of `into`, a texture of its own.
fn write_own(into: &mut [u8], own: &OwnEntry) {
    let to = own.to;
    into[TEXTURES_AT + 4 * to..TEXTURES_AT + 4 * to + 4].copy_from_slice(&own.number.to_le_bytes());
    into[TINTS_AT + 4 * to..TINTS_AT + 4 * to + 4].copy_from_slice(&own.tint.to_le_bytes());
    into[SPEEDS_AT + to] = 0;
    into[FRAMES_AT + FRAMES * to..FRAMES_AT + FRAMES * (to + 1)].fill(0);
}

/// A texture of the course's one table: its number (picture and place), tint and animation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureEntry {
    pub number: u32,
    pub tint: u32,
    /// How fast the texture animates (an index of the game's table of speeds); 0 for none.
    pub speed: u16,
    /// The entries of the table the animation shows in turn (0 past the last).
    pub frames: [u16; FRAMES],
}

/// A course's faces that are read in one bank: the bank's number and the faces' places.
#[derive(Clone, Debug)]
pub struct Owner {
    pub bank: usize,
    pub faces: Range<usize>,
}

/// What makes two entries the same texture: its number and tint, its speed, and the number and tint
/// of each frame (the frames' own frames do not count: a frame is a picture).
type Key = (u32, u32, u8, [Option<(u32, u32)>; FRAMES]);

/// Puts the textures of every owner's faces in one table and changes the faces' numbers to the
/// table's. The table's first entry is the empty one (0), and the others follow in the order the
/// owners' faces first need them (an owner's entries by number, with the frames of its animated
/// ones), the same texture of two banks once. A face that names entry 0 keeps it. Refused: more
/// than `MOST_TEXTURES` entries in all.
pub fn unify(
    banks: &[Vec<u8>],
    owners: &[Owner],
    faces: &mut [FaceBytes],
) -> Result<Vec<TextureEntry>, BuildError> {
    let mut table = vec![TextureEntry::default()];
    // Where each entry of the table was first read: its bank and byte.
    let mut sources: Vec<(usize, usize)> = vec![(0, 0)];
    let mut ids: HashMap<Key, u16> = HashMap::new();
    let mut map: HashMap<(usize, usize), u16> = HashMap::new();
    for owner in owners {
        let bank = Table {
            bytes: &banks[owner.bank],
        };
        let mut used = vec![false; TEXTURES];
        for face in faces[owner.faces.clone()].iter().filter(|f| is_geometry(f)) {
            used[usize::from(face[1])] = true;
            used[usize::from(face[0x21])] = true;
        }
        used[0] = false;
        // The frames of the entries, and theirs in turn.
        let mut pending: Vec<usize> = (1..TEXTURES).filter(|&t| used[t]).collect();
        while let Some(t) = pending.pop() {
            for frame in bank.frames(t).map(usize::from) {
                if frame != 0 && !used[frame] {
                    used[frame] = true;
                    pending.push(frame);
                }
            }
        }
        for t in (1..TEXTURES).filter(|&t| used[t]) {
            let frame_key = |frame: u8| {
                (frame != 0).then(|| {
                    (
                        bank.number(usize::from(frame)),
                        bank.tint(usize::from(frame)),
                    )
                })
            };
            let key: Key = (
                bank.number(t),
                bank.tint(t),
                bank.speed(t),
                bank.frames(t).map(frame_key),
            );
            let id = match ids.get(&key) {
                Some(&id) => id,
                None => {
                    let id = u16::try_from(table.len())
                        .ok()
                        .filter(|&id| usize::from(id) < MOST_TEXTURES)
                        .ok_or_else(|| {
                            BuildError::new(format!(
                                "the course needs more than {MOST_TEXTURES} textures"
                            ))
                        })?;
                    ids.insert(key, id);
                    table.push(TextureEntry {
                        number: key.0,
                        tint: key.1,
                        speed: u16::from(key.2),
                        frames: [0; FRAMES],
                    });
                    sources.push((owner.bank, t));
                    id
                }
            };
            map.insert((owner.bank, t), id);
        }
    }
    // The frames, in the table's numbers (every frame of an entry was read with it).
    for (id, &(bank, t)) in sources.iter().enumerate().skip(1) {
        let frames = Table {
            bytes: &banks[bank],
        }
        .frames(t);
        for (to, frame) in table[id].frames.iter_mut().zip(frames) {
            if frame != 0 {
                *to = map[&(bank, usize::from(frame))];
            }
        }
    }
    for owner in owners {
        let one = |t: u8| {
            if t == 0 {
                0
            } else {
                map[&(owner.bank, usize::from(t))]
            }
        };
        for face in faces[owner.faces.clone()]
            .iter_mut()
            .filter(|f| is_geometry(f))
        {
            debug_assert_eq!(texture_of(face), u16::from(face[1]));
            debug_assert_eq!(second_texture_of(face), u16::from(face[0x21]));
            let (first, second) = (one(face[1]), one(face[0x21]));
            set_textures(face, first, second);
        }
    }
    Ok(table)
}

/// Writes the table's first 256 entries in the preferences `into` (its texture table is made empty
/// first): the rest are the table's `TEXTURES ..`. Refused: an animation among the first that shows
/// an entry past 255.
pub fn write_table(into: &mut [u8], table: &[TextureEntry]) -> Result<(), BuildError> {
    into[TEXTURES_AT..TEXTURES_AT + 4 * TEXTURES].fill(0);
    into[TINTS_AT..TINTS_AT + 4 * TEXTURES].fill(0);
    into[SPEEDS_AT..SPEEDS_AT + TEXTURES].fill(0);
    into[FRAMES_AT..FRAMES_AT + FRAMES * TEXTURES].fill(0);
    for (t, entry) in table.iter().enumerate().take(TEXTURES) {
        set_dword(into, TEXTURES_AT + 4 * t, entry.number);
        set_dword(into, TINTS_AT + 4 * t, entry.tint);
        into[SPEEDS_AT + t] = u8::try_from(entry.speed)
            .map_err(|_| BuildError::new(format!("texture {t}'s speed is past a byte")))?;
        for (k, &frame) in entry.frames.iter().enumerate() {
            into[FRAMES_AT + FRAMES * t + k] = u8::try_from(frame).map_err(|_| {
                BuildError::new(format!(
                    "texture {t} is animated with texture {frame}, past the first {TEXTURES}"
                ))
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::set_dword;

    fn stage_prefs(entries: &[(usize, u32)]) -> Vec<u8> {
        let mut p = vec![0u8; PREFS_SIZE];
        for &(t, number) in entries {
            set_dword(&mut p, TEXTURES_AT + 4 * t, number);
        }
        p
    }

    fn used(entries: &[usize]) -> Vec<bool> {
        let mut u = vec![false; TEXTURES];
        for &t in entries {
            u[t] = true;
        }
        u
    }

    #[test]
    fn a_roads_entries_are_free_in_both_stages_and_alike_in_both_banks() {
        // Stage 0 uses entries 1 and 2, stage 1 uses 1 and 3; the road names stage 0's entry 2 and
        // stage 1's entry 3.
        let prefs = vec![
            stage_prefs(&[(1, 0x100), (2, 0x200)]),
            stage_prefs(&[(1, 0x110), (3, 0x300)]),
        ];
        let mut planner = Planner::new(&prefs, vec![used(&[1, 2]), used(&[1, 3])]);
        let a = planner.entry(0, 0, 2).unwrap();
        let b = planner.entry(0, 1, 3).unwrap();
        assert_ne!(a, b);
        assert!(![1, 2, 3].contains(&usize::from(a)) && ![1, 2, 3].contains(&usize::from(b)));
        assert_eq!(planner.entry(0, 0, 2).unwrap(), a);
        assert_eq!(planner.entry(0, 0, 0).unwrap(), 0);
        let banks = planner.banks();
        for bank in &banks {
            assert_eq!(dword(bank, TEXTURES_AT + 4 * usize::from(a)), 0x200);
            assert_eq!(dword(bank, TEXTURES_AT + 4 * usize::from(b)), 0x300);
        }
        // The stages' own entries are as they were.
        assert_eq!(dword(&banks[0], TEXTURES_AT + 4), 0x100);
        assert_eq!(dword(&banks[1], TEXTURES_AT + 4), 0x110);
    }

    #[test]
    fn the_neighbouring_roads_keep_their_entries_apart() {
        let prefs = vec![
            stage_prefs(&[(1, 0x100)]),
            stage_prefs(&[(1, 0x110)]),
            stage_prefs(&[(1, 0x120)]),
        ];
        let mut planner = Planner::new(&prefs, vec![used(&[1]), used(&[1]), used(&[1])]);
        let first = planner.entry(0, 1, 1).unwrap();
        let second = planner.entry(1, 1, 1).unwrap();
        // The middle stage's bank holds both roads' entries.
        assert_ne!(first, second);
        let banks = planner.banks();
        assert_eq!(
            dword(&banks[1], TEXTURES_AT + 4 * usize::from(first)),
            0x110
        );
        assert_eq!(
            dword(&banks[1], TEXTURES_AT + 4 * usize::from(second)),
            0x110
        );
    }

    #[test]
    fn a_road_asked_again_after_the_next_one_is_planned_keeps_off_its_entries() {
        let prefs = vec![
            stage_prefs(&[(1, 0x100), (2, 0x101)]),
            stage_prefs(&[(1, 0x110), (2, 0x111)]),
            stage_prefs(&[(1, 0x120), (2, 0x121)]),
        ];
        let mut planner = Planner::new(&prefs, vec![used(&[1]), used(&[1]), used(&[1])]);
        let first = planner.entry(0, 1, 1).unwrap();
        let second = planner.entry(1, 1, 1).unwrap();
        // Road 0 asks for another place after road 1 took its own: not road 1's.
        let later = planner.entry(0, 1, 2).unwrap();
        assert!(
            later != first && later != second,
            "{first} {second} {later}"
        );
    }

    #[test]
    fn an_animated_entry_takes_its_frames_along() {
        let mut p0 = stage_prefs(&[(1, 0x100), (5, 0x500), (6, 0x600)]);
        p0[SPEEDS_AT + 5] = 3;
        p0[FRAMES_AT + FRAMES * 5] = 5;
        p0[FRAMES_AT + FRAMES * 5 + 1] = 6;
        let prefs = vec![p0, stage_prefs(&[(1, 0x110)])];
        let mut planner = Planner::new(&prefs, vec![used(&[1, 5, 6]), used(&[1])]);
        let to = usize::from(planner.entry(0, 0, 5).unwrap());
        let banks = planner.banks();
        assert_eq!(planner.entries(0), 2);
        let frames = &banks[1][FRAMES_AT + FRAMES * to..FRAMES_AT + FRAMES * (to + 1)];
        assert_eq!(banks[1][SPEEDS_AT + to], 3);
        let frame_numbers: Vec<u32> = frames[..2]
            .iter()
            .map(|&f| dword(&banks[1], TEXTURES_AT + 4 * usize::from(f)))
            .collect();
        assert_eq!(frame_numbers, [0x500, 0x600]);
    }

    #[test]
    fn a_road_with_no_free_entry_is_refused() {
        let prefs = vec![stage_prefs(&[(1, 0x100)]), stage_prefs(&[(1, 0x110)])];
        let all: Vec<bool> = (0..TEXTURES).map(|t| t != 0).collect();
        let mut planner = Planner::new(&prefs, vec![all.clone(), all]);
        assert!(planner.entry(0, 0, 1).is_err());
    }

    fn drawn(first: u8, second: u8) -> FaceBytes {
        let mut face = [0u8; crate::course::FACE];
        face[1] = first;
        face[0x21] = second;
        face
    }

    #[test]
    fn a_texture_two_banks_name_is_one_entry_and_the_faces_follow() {
        // Bank 0's entry 3 and bank 1's entry 9 are the same picture; bank 1's entry 3 is not.
        let banks = vec![
            stage_prefs(&[(3, 0x100), (4, 0x200)]),
            stage_prefs(&[(3, 0x300), (9, 0x100)]),
        ];
        let mut faces = vec![drawn(3, 4), drawn(3, 9), drawn(9, 0)];
        let owners = [
            Owner {
                bank: 0,
                faces: 0..1,
            },
            Owner {
                bank: 1,
                faces: 1..3,
            },
        ];
        let table = unify(&banks, &owners, &mut faces).unwrap();
        let numbers: Vec<u32> = table.iter().map(|t| t.number).collect();
        assert_eq!(numbers, [0, 0x100, 0x200, 0x300]);
        let named = |f: &FaceBytes| (texture_of(f), second_texture_of(f));
        assert_eq!(named(&faces[0]), (1, 2));
        assert_eq!(named(&faces[1]), (3, 1));
        assert_eq!(named(&faces[2]), (1, 0));
    }

    #[test]
    fn an_animation_keeps_its_frames_in_the_tables_numbers() {
        let mut p0 = stage_prefs(&[(1, 0x100), (5, 0x500), (6, 0x600)]);
        p0[SPEEDS_AT + 5] = 3;
        p0[FRAMES_AT + FRAMES * 5] = 6;
        p0[FRAMES_AT + FRAMES * 5 + 1] = 1;
        let mut faces = vec![drawn(5, 0)];
        let owners = [Owner {
            bank: 0,
            faces: 0..1,
        }];
        let table = unify(&[p0], &owners, &mut faces).unwrap();
        let id = usize::from(texture_of(&faces[0]));
        assert_eq!((table[id].number, table[id].speed), (0x500, 3));
        let frame = |k: usize| table[usize::from(table[id].frames[k])].number;
        assert_eq!((frame(0), frame(1)), (0x600, 0x100));
        assert_eq!(table[id].frames[2], 0);
    }

    #[test]
    fn a_table_past_255_names_its_entries_in_the_high_bits() {
        // 300 different textures in one bank's faces (two banks of 150 each).
        let banks: Vec<Vec<u8>> = (0..2)
            .map(|b| {
                let entries: Vec<(usize, u32)> = (1..=150)
                    .map(|t| (t, 0x1000 + (b * 150 + t) as u32))
                    .collect();
                stage_prefs(&entries)
            })
            .collect();
        let mut faces: Vec<FaceBytes> = (0..2)
            .flat_map(|_| (1..=150).map(|t| drawn(t as u8, 0)))
            .collect();
        let owners = [
            Owner {
                bank: 0,
                faces: 0..150,
            },
            Owner {
                bank: 1,
                faces: 150..300,
            },
        ];
        let table = unify(&banks, &owners, &mut faces).unwrap();
        assert_eq!(table.len(), 301);
        let last = &faces[299];
        assert_eq!(texture_of(last), 300);
        assert_eq!(usize::from(last[1]), 300 - 256);
        assert_eq!(last[crate::course::HIGH_TEXTURES_AT] & 0xF, 1);
        assert_eq!(table[300].number, 0x1000 + 300);
        // The preferences hold the first 256, and no animation may point past them.
        let mut prefs = vec![0u8; PREFS_SIZE];
        write_table(&mut prefs, &table).unwrap();
        assert_eq!(dword(&prefs, TEXTURES_AT + 4 * 255), 0x1000 + 255);
        let mut odd = table.clone();
        odd[1].frames[0] = 300;
        assert!(write_table(&mut prefs, &odd).is_err());
    }

    #[test]
    fn more_textures_than_the_table_holds_are_refused() {
        let banks: Vec<Vec<u8>> = (0..5)
            .map(|b| {
                let entries: Vec<(usize, u32)> = (1..TEXTURES)
                    .map(|t| (t, 0x1000 + (b * 256 + t) as u32))
                    .collect();
                stage_prefs(&entries)
            })
            .collect();
        let mut faces: Vec<FaceBytes> = (0..5)
            .flat_map(|_| (1..TEXTURES).map(|t| drawn(t as u8, 0)))
            .collect();
        let owners: Vec<Owner> = (0..5)
            .map(|b| Owner {
                bank: b,
                faces: b * 255..(b + 1) * 255,
            })
            .collect();
        let why = unify(&banks, &owners, &mut faces).unwrap_err();
        assert!(why.0.contains("1024"), "{why}");
    }
}
