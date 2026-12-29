//! The computer drivers of a network race ("bots"): the host's lobby setting, how it travels
//! with the host's record, how many cars it adds, which cars they are and how fast they drive.
//!
//! The setting (0 = off, 1 ..= 7) is kept in bits 1 ..= 3 of the host's record's direction byte
//! (bit 0 is the stage's direction), so it reaches every machine with the other lobby settings.
//! Bit 4 holds the host's ghost mode: the race's cars pass through each other (set).
//! The bots start spread on the course ahead of and behind the players, as the arcade's
//! opponents are (`arcade_places`).
//! The bots take the car places after the players': with `players` players, bot `k` is car
//! `players + k`. Every machine drives them with the game's own computer driver, from the same
//! start; the host's position and extra messages for them (`Message::BotRace`) keep the
//! machines' copies together as the players' own do.

/// The most bots a setting can ask for.
pub const MOST_SETTING: u32 = 7;
/// The cars a race holds.
pub const MOST_CARS: u32 = 8;

const SHIFT: u32 = 1;
const MASK: u8 = 0b1110;
const GHOST_BIT: u8 = 0b1_0000;

/// The bots' setting held in a record's direction byte.
pub fn setting(direction: u8) -> u32 {
    u32::from((direction & MASK) >> SHIFT)
}

/// The direction byte `direction` with the bots' setting `setting` (held to `MOST_SETTING`).
pub fn with_setting(direction: u8, setting: u32) -> u8 {
    (direction & !MASK) | ((setting.min(MOST_SETTING) as u8) << SHIFT)
}

/// The direction byte with the stage's direction (its bit 0) set to `reversed` and the bots'
/// setting kept.
pub fn with_direction(held: u8, reversed: bool) -> u8 {
    (held & !1) | u8::from(reversed)
}

/// Whether the race is in ghost mode, its cars passing through each other (bit 4 of the host's
/// direction byte).
pub fn ghost(direction: u8) -> bool {
    direction & GHOST_BIT != 0
}

/// The direction byte `direction` with ghost mode set to `ghost`.
pub fn with_ghost(direction: u8, ghost: bool) -> u8 {
    (direction & !GHOST_BIT) | if ghost { GHOST_BIT } else { 0 }
}

/// Players whose checkpoints lie within this many of the group's lowest share their bots.
pub const NEAR: u32 = 40;

/// The checkpoints between one bot and the next, ahead of or behind a group of players: half a
/// sector, a sector being one of the stage bar's `sections` (the stretches between the stage's
/// splits) of `checkpoint_count` checkpoints. At least one.
pub fn spread(checkpoint_count: u32, sections: u32) -> u32 {
    (checkpoint_count / sections.max(1) / 2).max(1)
}

/// Where each of `bots` bots starts in the arcade way, as a checkpoint, given the checkpoint of
/// each player, the stage's `checkpoint_count` and the `sections` of its stage bar. The players
/// are grouped: sorted by checkpoint, a player within `NEAR` of the lowest of the group before
/// joins it, else begins a new group (at the race's start every player is in one group, since
/// the grid is one place). The bots are dealt to the groups one after another; within a group
/// they stand alternately ahead of the group's lowest checkpoint and behind it, `spread` (half a
/// sector) apart, and ahead only where there is no road behind. No bot goes past the stage's
/// last checkpoints: when the bots ahead of a group would not all fit, they stand closer
/// together than half a sector, so that each has a checkpoint of its own where the road allows.
pub fn arcade_places(players: &[u32], bots: u32, checkpoint_count: u32, sections: u32) -> Vec<u32> {
    let step = spread(checkpoint_count, sections);
    let mut sorted = players.to_vec();
    sorted.sort_unstable();
    let mut bases: Vec<u32> = Vec::new();
    for c in sorted {
        if bases.last().is_none_or(|&b| c - b > NEAR) {
            bases.push(c);
        }
    }
    if bases.is_empty() {
        bases.push(0);
    }
    let last = checkpoint_count.saturating_sub(2);
    // Which side of its group each bot stands on, and which one in turn.
    let mut ahead = vec![0u32; bases.len()];
    let mut behind = vec![0u32; bases.len()];
    let sides: Vec<(usize, bool, u32)> = (0..bots as usize)
        .map(|k| {
            let g = k % bases.len();
            let turn = k / bases.len();
            let back = (behind[g] + 1) * step;
            if turn % 2 == 1 && bases[g] >= back {
                behind[g] += 1;
                (g, false, behind[g])
            } else {
                ahead[g] += 1;
                (g, true, ahead[g])
            }
        })
        .collect();
    sides
        .into_iter()
        .map(|(g, is_ahead, n)| {
            let base = bases[g];
            if is_ahead {
                let room = last.saturating_sub(base);
                let each = step.min((room / ahead[g]).max(1));
                (base + n * each).min(last)
            } else {
                base - n * step
            }
        })
        .collect()
}

/// The setting after `setting` when the host presses the button: one more, then off again.
pub fn next_setting(setting: u32) -> u32 {
    if setting >= MOST_SETTING {
        0
    } else {
        setting + 1
    }
}

/// The bots a race has: the setting, held to the places the players leave free.
pub fn count(setting: u32, players: u32) -> u32 {
    setting.min(MOST_CARS.saturating_sub(players))
}

/// Whether car `car` is a bot's in a race of `players` players and `bots` bots.
pub fn is_bot(car: u32, players: u32, bots: u32) -> bool {
    car >= players && car < players + bots
}

/// The kinds of the bots' cars: `different` of the `candidates` (the kinds a bot may drive, in
/// a fixed order the same on every machine; all of them when there are fewer), taken one after
/// another from a place that depends on the host's own car kind, and round again for the bots
/// past them.
pub fn kinds(candidates: &[u32], host_kind: u32, bots: u32, different: u32) -> Vec<u32> {
    let different = (different as usize).min(candidates.len());
    if different == 0 {
        return Vec::new();
    }
    let start = host_kind as usize % candidates.len();
    (0..bots as usize)
        .map(|k| candidates[(start + k % different) % candidates.len()])
        .collect()
}

/// The seed the bots' cars are drawn from when any car may be drawn, from the host's record's
/// random byte, its stage byte and its car: each in bits of its own.
pub fn any_seed(random: u8, stage: u8, car: u32) -> u32 {
    (u32::from(random) << 24) | (u32::from(stage) << 16) | (car & 0xFFFF)
}

/// The share of the computer driver's pace bot `k` has (see `start_blend`): the first bot the
/// fastest, each next a little slower, so that the bots do not all drive alike.
pub fn pace_share(k: u32) -> f32 {
    (0.95 - 0.04 * k as f32).max(0.6)
}

/// The car whose machine sends the bots' messages: the host's while the host is racing (as it
/// always was), then the lowest-numbered human car not done, so the bots have one authority
/// until every human has finished or left. None when every human is done. `is_host` and `done`
/// say of a player's car whether it is the host's and whether it is out of the race.
pub fn authority(
    players: u32,
    is_host: impl Fn(u32) -> bool,
    done: impl Fn(u32) -> bool,
) -> Option<u32> {
    match (0..players).find(|&n| is_host(n)) {
        Some(host) if !done(host) => Some(host),
        _ => (0..players).find(|&n| !done(n)),
    }
}

/// How long, after the bots' authority has changed, the previous authority's messages are still
/// taken (those in flight when it handed over), in milliseconds.
pub const HANDOVER_GRACE_MS: u32 = 1000;

/// Whether a bot message from player `sender` is applied: it is when the sender is the authority
/// this machine works out, or the previous authority within the grace after a handover.
pub fn applies_bot_message(
    sender: u32,
    authority: Option<u32>,
    previous: Option<u32>,
    in_grace: bool,
) -> bool {
    authority == Some(sender) || (in_grace && previous == Some(sender))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_travels_in_the_direction_byte() {
        assert_eq!(setting(0), 0);
        assert_eq!(setting(1), 0);
        assert_eq!(setting(with_setting(1, 5)), 5);
        assert_eq!(with_setting(1, 5) & 1, 1);
        assert_eq!(setting(with_setting(0xFF, 3)), 3);
        assert_eq!(with_setting(0, 9), with_setting(0, 7));
        assert_eq!(with_direction(with_setting(0, 4), true), with_setting(1, 4));
        assert_eq!(
            with_direction(with_setting(1, 4), false),
            with_setting(0, 4)
        );
        assert_eq!(setting(with_direction(with_setting(0, 6), true)), 6);
    }

    #[test]
    fn ghost_mode_rides_beside_the_setting() {
        let d = with_ghost(with_setting(1, 5), true);
        assert!(ghost(d));
        assert_eq!((setting(d), d & 1), (5, 1));
        assert_eq!(with_direction(d, false) & 1, 0);
        assert!(ghost(with_direction(d, false)));
        assert_eq!(setting(with_ghost(d, false)), 5);
        assert!(!ghost(with_ghost(d, false)));
        assert!(!ghost(with_setting(0xF, 7) & !GHOST_BIT));
        assert!(!ghost(0));
    }

    #[test]
    fn the_arcade_places_follow_the_players() {
        // 500 checkpoints in 5 sections: half a sector is 50.
        assert_eq!(spread(500, 5), 50);
        assert_eq!(spread(500, 0), 250);
        assert_eq!(spread(3, 5), 1);
        // Players together at the start: one group, no road behind, all ahead.
        assert_eq!(arcade_places(&[2, 3], 3, 500, 5), vec![52, 102, 152]);
        // Players apart: the bots are dealt to each group, behind where there is road.
        assert_eq!(arcade_places(&[2, 300], 2, 500, 5), vec![52, 350]);
        assert_eq!(arcade_places(&[100], 2, 500, 5), vec![150, 50]);
        assert_eq!(
            arcade_places(&[100, 400], 4, 500, 5),
            vec![150, 450, 50, 350]
        );
        // Near players share; the end of the stage holds the bots.
        assert_eq!(arcade_places(&[100, 130], 1, 500, 5), vec![150]);
        assert_eq!(arcade_places(&[490], 2, 500, 5), vec![498, 440]);
        // Bots that would not all fit ahead stand closer, one checkpoint each where there is room.
        assert_eq!(arcade_places(&[2], 3, 100, 1), vec![34, 66, 98]);
        assert_eq!(arcade_places(&[2], 3, 20, 1), vec![7, 12, 17]);
        assert!(arcade_places(&[], 0, 500, 5).is_empty());
    }

    #[test]
    fn the_button_cycles() {
        let mut n = 0;
        let mut seen = Vec::new();
        for _ in 0..9 {
            n = next_setting(n);
            seen.push(n);
        }
        assert_eq!(seen, [1, 2, 3, 4, 5, 6, 7, 0, 1]);
    }

    #[test]
    fn the_bots_fill_only_free_places() {
        assert_eq!(count(0, 2), 0);
        assert_eq!(count(3, 2), 3);
        assert_eq!(count(7, 2), 6);
        assert_eq!(count(7, 8), 0);
        assert_eq!(count(7, 9), 0);
        assert!(is_bot(2, 2, 3) && is_bot(4, 2, 3));
        assert!(!is_bot(1, 2, 3) && !is_bot(5, 2, 3));
    }

    #[test]
    fn the_kinds_are_the_same_everywhere() {
        let candidates = [4, 9, 12];
        assert_eq!(kinds(&candidates, 0, 2, 3), vec![4, 9]);
        assert_eq!(kinds(&candidates, 7, 4, 3), vec![9, 12, 4, 9]);
        assert!(kinds(&[], 3, 2, 3).is_empty());
        // Seven bots drive as many different cars as the host asks for, round again.
        let many = [1, 2, 3, 4, 5, 7, 8, 9];
        assert_eq!(kinds(&many, 0, 7, 3), vec![1, 2, 3, 1, 2, 3, 1]);
        assert_eq!(kinds(&many, 0, 7, 5), vec![1, 2, 3, 4, 5, 1, 2]);
        assert_eq!(kinds(&many, 6, 4, 3), vec![8, 9, 1, 8]);
        assert_eq!(any_seed(0xAB, 0x29, 0x0001_0203), 0xAB29_0203);
        assert_ne!(any_seed(1, 2, 3), any_seed(1, 3, 3));
        // Fewer candidates than asked for: all of them.
        assert_eq!(kinds(&candidates, 0, 5, 5), vec![4, 9, 12, 4, 9]);
        assert!(pace_share(0) > pace_share(1) && pace_share(7) >= 0.6);
    }

    #[test]
    fn the_host_sends_the_bots_while_it_races() {
        let host = |n: u32| n == 1;
        assert_eq!(authority(3, host, |_| false), Some(1));
        assert_eq!(authority(3, |_| false, |_| false), Some(0));
    }

    #[test]
    fn the_authority_passes_to_the_lowest_player_not_done() {
        let host = |n: u32| n == 0;
        assert_eq!(authority(3, host, |n| n == 0), Some(1));
        assert_eq!(authority(3, host, |n| n < 2), Some(2));
        // A player who left is done: the next one takes over.
        assert_eq!(authority(4, host, |n| n == 0 || n == 1 || n == 2), Some(3));
        // A joiner that finishes first changes nothing while the host races.
        assert_eq!(authority(3, host, |n| n == 1), Some(0));
    }

    #[test]
    fn nobody_is_the_authority_when_everyone_is_done() {
        assert_eq!(authority(3, |n| n == 0, |_| true), None);
        assert_eq!(authority(0, |_| false, |_| false), None);
    }

    #[test]
    fn only_the_authority_and_in_the_grace_the_previous_one_are_heard() {
        assert!(applies_bot_message(0, Some(0), None, false));
        assert!(!applies_bot_message(1, Some(0), None, false));
        // After a handover to player 1: its messages, and for a moment the host's.
        assert!(applies_bot_message(1, Some(1), Some(0), true));
        assert!(applies_bot_message(0, Some(1), Some(0), true));
        assert!(!applies_bot_message(0, Some(1), Some(0), false));
        // Not the previous one's grace for a third player, nor when nobody is the authority.
        assert!(!applies_bot_message(2, Some(1), Some(0), true));
        assert!(!applies_bot_message(0, None, None, false));
    }
}
