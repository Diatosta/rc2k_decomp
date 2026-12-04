//! The banks of a connected course: each stage keeps its own texture table and its own look
//! (light, fog, sky), as it has them in its preferences, and the race reads the bank of the
//! stretch of route the player is on.
//!
//! A face names its texture by a byte, an entry of its stage's table, so the stages' tables cannot
//! be one: the faces of the stage keep their numbers and the table in force is the stage's own.
//! The switch from one bank to the next is made on the generated road between two stages, where
//! neither stage's own faces are in view. The road's own faces must read right under both banks (the
//! half of the road ahead of the switch is in view before it, the half behind it after it), so
//! their textures are entries that both banks hold alike: for each road a few entries that neither
//! of its two stages' faces use, which the two stages' banks (and the other road's, where it
//! leaves the stage) hold as copies of the entries the road's textures are in the stages.
//!
//! Which bank is in force is a pure function of the route progress (`bank_at`), the player's
//! checkpoint, so that the same drive always reads the same tables.

use super::BuildError;
use super::course::dword;
use super::prefs::{FRAMES, FRAMES_AT, SPEEDS_AT, TEXTURES, TEXTURES_AT, TINTS_AT, Table};
use crate::game::PREFS_SIZE;
use std::collections::HashMap;

/// The parts of a stage's preferences a bank owns, as byte ranges: the texture table (numbers,
/// frames, speeds, tints), and the look: the light and fog colours and figures, whether the cars'
/// lights are on, the sky's and the sun's, the lamps' colours and the draw distance's tables. These
/// are the parts a later change may blend over the road (with the weather and the time of day)
/// instead of switching them at once.
pub const REGIONS: [(usize, usize); 10] = [
    // The textures' numbers.
    (0x100, 0x500),
    // The dark, lit and fog colours.
    (0x600, 0x624),
    // The light's level and strength.
    (0x630, 0x638),
    // The fog's low, end and near figures.
    (0x654, 0x660),
    // The sky's height, the lighting switch, the fog's high figure, the shine and the shadow, the
    // flat-depth and shown switches, the sky's and the sun's turns and the sun's height.
    (0x664, 0x690),
    // The flags of the cars' lights and the marks' and lamps' masks, the fog's start, the
    // objects' light strength and the fog's far figure.
    (0x69C, 0x6B0),
    // The textures' frames and speeds.
    (0x6D0, 0x1898),
    // The lamps', the car's light and the glare's colours.
    (0x1898, 0x18C8),
    // The textures' tints.
    (0x1BCC, 0x1FCC),
    // The tables the draw distance picks its figures from.
    (0x1FD4, 0x204C),
];

/// Copies a bank's parts from the stage preferences `from` into the preferences `into`.
pub fn apply(into: &mut [u8], from: &[u8]) {
    for (start, end) in REGIONS {
        into[start..end].copy_from_slice(&from[start..end]);
    }
}

/// The bank in force at a checkpoint: `switches` are the checkpoints at which the banks after the
/// first begin, in order.
pub fn bank_at(switches: &[u32], checkpoint: u32) -> usize {
    switches.partition_point(|&at| at <= checkpoint)
}

/// Whether a car's lights are on after the bank changes. Each stage's preferences say whether the
/// cars' lights start on; the stage's own race sets that at its start, and the player's switch
/// then rules. A connected race changes the default half way along a road, so the lights follow
/// the new default only when it differs from the old one (dusk falls: they go on), and keep the
/// car's own state, the player's switch included, when it does not. `was_default`: the default of
/// the bank before (`None` before the first bank: the race's start takes the default).
pub fn lights_after_switch(on: bool, was_default: Option<bool>, now_default: bool) -> bool {
    if was_default == Some(now_default) {
        on
    } else {
        now_default
    }
}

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

#[cfg(test)]
mod tests {
    #[test]
    fn lights_follow_a_changed_default_and_keep_the_players_choice() {
        // The race's start: the default.
        assert!(lights_after_switch(false, None, true));
        assert!(!lights_after_switch(true, None, false));
        // The same default either side: the car's own state stays.
        assert!(lights_after_switch(true, Some(false), false));
        assert!(!lights_after_switch(false, Some(true), true));
        // A changed default: the new one, whatever the car had.
        assert!(lights_after_switch(false, Some(false), true));
        assert!(!lights_after_switch(true, Some(true), false));
    }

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
    fn the_regions_are_ordered_and_inside_the_preferences() {
        let mut end = 0;
        for (a, b) in REGIONS {
            assert!(a >= end && b > a && b <= PREFS_SIZE);
            end = b;
        }
    }

    #[test]
    fn a_bank_is_in_force_by_the_checkpoint() {
        let switches = [100, 250, 900];
        assert_eq!(bank_at(&switches, 0), 0);
        assert_eq!(bank_at(&switches, 99), 0);
        assert_eq!(bank_at(&switches, 100), 1);
        assert_eq!(bank_at(&switches, 899), 2);
        assert_eq!(bank_at(&switches, 5000), 3);
        assert_eq!(bank_at(&[], 7), 0);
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
}
