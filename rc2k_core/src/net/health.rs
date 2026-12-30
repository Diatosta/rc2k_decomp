//! What the debug window's Network tab shows and the log tells of a network race: for each
//! player the messages that came by kind, how long they were apart, the round trip to them, the
//! messages refused and how their positions were met. Pure: the caller gives the time (in ms) and
//! writes the lines this hands back, so what counts as trouble is decided, and tested, here.

use crate::net::race::{Kind, Limit};
use std::collections::{HashMap, VecDeque};

/// The players a race has room for.
pub const PLAYERS: usize = 8;

/// Seconds of history the graphs keep.
pub const HISTORY: usize = 30;

/// A message with nothing from a player for this long is trouble (ms).
pub const SILENCE_MS: u64 = 1000;

/// A round trip over this is trouble (ms).
pub const ROUND_TRIP_LIMIT_MS: u32 = 250;

/// A shown car this far from where its last position message says (metres) is off its place.
pub const OFF_LIMIT_M: f32 = 5.0;

/// It is trouble once it has been off this long (ms).
pub const OFF_FOR_MS: u64 = 2000;

/// A player's rate of the inputs message this far from our own (a share of it) for
/// `DRIFT_SECONDS` in a row says the two machines' game clocks run at different speeds.
pub const DRIFT_LIMIT: f32 = 0.25;

/// How many seconds in a row the rates are apart.
pub const DRIFT_SECONDS: u32 = 3;

/// The first lines of a kind of trouble for a player that are written as they happen (a second
/// apart at least); after them one
/// line each `LINE_PERIOD_MS`, with the count of those left out.
pub const LINES_FIRST: u32 = 3;

/// The period of the lines after the first few (ms).
pub const LINE_PERIOD_MS: u64 = 10_000;

/// The kinds of message that are counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counted {
    /// 'JGSM'.
    Inputs,
    /// 'PGSM'.
    Position,
    /// 'XGSM'.
    Extra,
    /// 'DGSM'.
    Damage,
    /// Anything else a player sends in a race.
    Other,
}

/// How many kinds are counted.
pub const KINDS: usize = 5;

impl Counted {
    /// Every kind, in the order of the counters.
    pub const ALL: [Counted; KINDS] = [
        Counted::Inputs,
        Counted::Position,
        Counted::Extra,
        Counted::Damage,
        Counted::Other,
    ];

    /// The kind's place in the counters.
    pub fn index(self) -> usize {
        self as usize
    }

    /// The kind's name as the game's messages are called.
    pub fn name(self) -> &'static str {
        match self {
            Counted::Inputs => "JGSM",
            Counted::Position => "PGSM",
            Counted::Extra => "XGSM",
            Counted::Damage => "DGSM",
            Counted::Other => "other",
        }
    }
}

/// What a trouble line is about, for the rate limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Trouble {
    Silent,
    RoundTrip,
    Off,
    Refused,
    Jump,
    Clock,
}

/// A round trip: the moving average the host keeps and the last one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trip {
    pub average: u32,
    pub last: u32,
}

/// What one field of one kind of message was refused for: how often, and the last value with
/// the limit it broke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub kind: Kind,
    /// The field's number in its kind's fields.
    pub field: usize,
    pub limit: Limit,
    pub count: u32,
    /// The last refused value, as the message's dword.
    pub last_value: u32,
}

impl Refusal {
    /// The refusal as short text: kind, field, how often, the limit and the last value.
    pub fn describe(&self) -> String {
        format!(
            "{:?} field {}: {} x, past the {:?} limit, last {:#010x}",
            self.kind, self.field, self.count, self.limit, self.last_value
        )
    }
}

/// One player's figures.
#[derive(Clone, Debug, Default)]
pub struct PlayerHealth {
    /// The player's name, for the lines.
    pub name: String,
    /// The messages that came, by kind.
    pub received: [u64; KINDS],
    /// The bytes of them.
    pub bytes: u64,
    /// The messages of the last whole second, by kind.
    pub rate: [u32; KINDS],
    /// When the last message came (ms), none yet.
    pub last_at: Option<u64>,
    /// The longest gap between two messages in each of the last seconds (ms), oldest first.
    pub gaps: VecDeque<u32>,
    /// The round trip in each of the last seconds (ms), oldest first.
    pub trips: VecDeque<u32>,
    /// The latest round trip, the average it is kept as and the longest seen.
    pub trip: Option<Trip>,
    pub trip_max: u32,
    /// Messages refused as no car could hold what they say.
    pub refused: u32,
    /// The same, by kind and field (in the order first refused).
    pub refusals: Vec<Refusal>,
    /// Positions jumped to, and glided to.
    pub jumps: u32,
    pub glides: u32,
    /// How far the shown car was from the place the last position message gave (metres).
    pub off_m: f32,
    /// The longest silence so far (ms).
    pub longest_gap: u32,
    /// Whether the player is counted in (it is not own car, and has come to the race).
    pub active: bool,
    window: [u32; KINDS],
    window_gap: u32,
    silent_since: Option<u64>,
    /// The player's own race is done (finished or given up): it sends no more race messages,
    /// and that is no trouble.
    finished: bool,
    off_since: Option<u64>,
    apart: u32,
    ratio: f32,
}

impl PlayerHealth {
    /// The share by which this player's inputs rate is from ours, signed (zero when unknown).
    pub fn clock_ratio(&self) -> f32 {
        self.ratio
    }
}

/// The figures of every player of a race, and the lines of trouble they make.
#[derive(Debug, Default)]
pub struct Health {
    pub players: [PlayerHealth; PLAYERS],
    /// The messages this machine sent, by kind.
    pub sent: [u64; KINDS],
    /// The messages sent in the last whole second.
    pub sent_rate: [u32; KINDS],
    sent_window: [u32; KINDS],
    /// The start of the second being counted (ms).
    window_start: u64,
    limits: HashMap<(usize, Trouble), (u32, u64, u32)>,
    out: Vec<String>,
}

fn metres(units: f32) -> f32 {
    units / 65536.0
}

impl Health {
    /// A fresh table for a race of the `count` players, `own` being this machine's, at `now`.
    pub fn begin(&mut self, now: u64, count: usize, own: usize) {
        *self = Self::default();
        self.window_start = now;
        for (n, player) in self.players.iter_mut().enumerate() {
            player.active = n < count && n != own;
        }
    }

    /// Whether `player`'s own race is done: it sends no race messages from then on, so its
    /// silence is no longer watched (and one told so far is ended without a line). Messages that
    /// come again put it back to being watched.
    pub fn set_finished(&mut self, player: usize, finished: bool) {
        if let Some(p) = self.players.get_mut(player) {
            p.finished = finished;
            if finished {
                p.silent_since = None;
            }
        }
    }

    /// The name of a player, for the lines.
    pub fn set_name(&mut self, player: usize, name: &str) {
        if let Some(p) = self.players.get_mut(player)
            && p.name != name
        {
            p.name = name.to_string();
        }
    }

    /// A message of `bytes` bytes of `kind` came from `player`.
    pub fn received(&mut self, player: usize, kind: Counted, bytes: usize, now: u64) {
        let Some(p) = self.players.get_mut(player) else {
            return;
        };
        p.received[kind.index()] += 1;
        p.window[kind.index()] += 1;
        p.bytes += bytes as u64;
        // Only the race's own messages say the player's game is going: the others (progress and
        // such) come on a timer of their own.
        if kind == Counted::Other {
            return;
        }
        let gap = p.last_at.map_or(0, |at| now.saturating_sub(at));
        let gap32 = u32::try_from(gap).unwrap_or(u32::MAX);
        p.window_gap = p.window_gap.max(gap32);
        p.longest_gap = p.longest_gap.max(gap32);
        p.last_at = Some(now);
        p.finished = false;
        if let Some(since) = p.silent_since.take() {
            let line = format!(
                "net: player {} ({}) is heard again after {:.1} s",
                player + 1,
                p.name,
                now.saturating_sub(since) as f32 / 1000.0
            );
            self.out.push(line);
        }
    }

    /// This machine sent a message of `kind`.
    pub fn sent(&mut self, kind: Counted) {
        self.sent[kind.index()] += 1;
        self.sent_window[kind.index()] += 1;
    }

    /// A message of `player` that no car could hold was not applied.
    /// `field` of its `kind` held `value`, past `limit`.
    pub fn refused(&mut self, player: usize, refusal: (Kind, usize, Limit, u32), now: u64) {
        let Some(p) = self.players.get_mut(player) else {
            return;
        };
        p.refused += 1;
        let (kind, field, limit, value) = refusal;
        match p
            .refusals
            .iter_mut()
            .find(|r| r.kind == kind && r.field == field)
        {
            Some(r) => {
                r.count += 1;
                r.limit = limit;
                r.last_value = value;
            }
            None => p.refusals.push(Refusal {
                kind,
                field,
                limit,
                count: 1,
                last_value: value,
            }),
        }
        let (number, name) = (p.refused, p.name.clone());
        self.trouble(
            player,
            Trouble::Refused,
            now,
            &format!("net: player {} ({name}): a {kind:?} message no car could hold was refused: field {field} is {value:#010x}, past the {limit:?} limit (refused so far: {number})", player + 1),
        );
    }

    /// A position message of `player` was met: the shown car was `off` units from the place it
    /// gave, and it `jumped` there or glided to it.
    pub fn met_position(&mut self, player: usize, off: f32, jumped: bool, now: u64) {
        let Some(p) = self.players.get_mut(player) else {
            return;
        };
        p.off_m = metres(off);
        let off_m = p.off_m;
        let name = p.name.clone();
        if p.off_m > OFF_LIMIT_M {
            p.off_since.get_or_insert(now);
        } else {
            p.off_since = None;
        }
        if jumped {
            p.jumps += 1;
            let jumps = p.jumps;
            self.trouble(
                player,
                Trouble::Jump,
                now,
                &format!(
                    "net: player {} ({name}): the car was {off_m:.1} m from its place and jumped there (jumps so far: {jumps})",
                    player + 1
                ),
            );
        } else {
            p.glides += 1;
        }
    }

    /// The round trip to `player`'s machine as the host measured it.
    pub fn round_trip(&mut self, player: usize, trip: Option<Trip>) {
        let Some(p) = self.players.get_mut(player) else {
            return;
        };
        p.trip = trip;
        if let Some(t) = trip {
            p.trip_max = p.trip_max.max(t.last);
        }
    }

    /// A player left the race.
    pub fn left(&mut self, player: usize, now: u64) {
        let Some(p) = self.players.get_mut(player) else {
            return;
        };
        if !p.active {
            return;
        }
        p.active = false;
        let ago = p.last_at.map_or("no message ever came".to_string(), |at| {
            format!(
                "its last message came {:.1} s ago",
                now.saturating_sub(at) as f32 / 1000.0
            )
        });
        let line = format!(
            "net: player {} ({}) left the race; {ago}",
            player + 1,
            p.name
        );
        self.out.push(line);
    }

    /// Time passes: once a second the rates, the history and the checks are rolled on.
    /// `racing`: a race is on (a silence in the lobby is not trouble).
    pub fn tick(&mut self, now: u64, racing: bool) {
        // Silence is checked at every call: it must be told while it goes on.
        if racing {
            for n in 0..PLAYERS {
                let p = &mut self.players[n];
                if !p.active || p.finished {
                    continue;
                }
                let quiet = p.last_at.map_or(0, |at| now.saturating_sub(at));
                if quiet > SILENCE_MS && p.last_at.is_some() {
                    p.silent_since.get_or_insert(p.last_at.unwrap_or(now));
                    let line = format!(
                        "net: no message from player {} ({}) for {:.1} s",
                        n + 1,
                        p.name,
                        quiet as f32 / 1000.0
                    );
                    self.trouble(n, Trouble::Silent, now, &line);
                }
            }
        }
        if now.saturating_sub(self.window_start) < 1000 {
            return;
        }
        self.window_start = now;
        self.sent_rate = std::mem::take(&mut self.sent_window);
        let own_inputs = self.sent_rate[Counted::Inputs.index()];
        for n in 0..PLAYERS {
            let p = &mut self.players[n];
            p.rate = std::mem::take(&mut p.window);
            push(&mut p.gaps, std::mem::take(&mut p.window_gap));
            push(&mut p.trips, p.trip.map_or(0, |t| t.last));
            if !p.active || !racing {
                continue;
            }
            let mut lines = Vec::new();
            if let Some(t) = p.trip
                && t.last > ROUND_TRIP_LIMIT_MS
            {
                lines.push((
                    Trouble::RoundTrip,
                    format!(
                        "net: round trip to player {} ({}) is {} ms (average {} ms, over {})",
                        n + 1,
                        p.name,
                        t.last,
                        t.average,
                        ROUND_TRIP_LIMIT_MS
                    ),
                ));
            }
            if let Some(since) = p.off_since
                && now.saturating_sub(since) > OFF_FOR_MS
            {
                lines.push((
                    Trouble::Off,
                    format!(
                        "net: player {} ({}) car is {:.1} m from its received place for {:.1} s",
                        n + 1,
                        p.name,
                        p.off_m,
                        now.saturating_sub(since) as f32 / 1000.0
                    ),
                ));
            }
            // The clocks: this player's inputs rate against ours (both a whole second long).
            let theirs = p.rate[Counted::Inputs.index()];
            if own_inputs > 0 && theirs > 0 {
                p.ratio = theirs as f32 / own_inputs as f32 - 1.0;
                if p.ratio.abs() > DRIFT_LIMIT {
                    p.apart += 1;
                } else {
                    p.apart = 0;
                }
                if p.apart >= DRIFT_SECONDS {
                    lines.push((
                        Trouble::Clock,
                        format!(
                            "net: player {} ({}) sends {theirs} input messages a second against our {own_inputs}: the clocks run {:+.0}% apart",
                            n + 1,
                            p.name,
                            p.ratio * 100.0
                        ),
                    ));
                }
            }
            for (kind, line) in lines {
                self.trouble(n, kind, now, &line);
            }
        }
    }

    /// One line for each player of the race, for the end: what came, the longest silence, the
    /// round trip's worst, and what was refused and jumped.
    pub fn summary(&self) -> Vec<String> {
        self.players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.received.iter().sum::<u64>() > 0 || p.refused > 0)
            .map(|(n, p)| {
                format!(
                    "net: race totals, player {} ({}): {} messages ({} bytes), longest silence {} ms, worst round trip {} ms, {} refused{}, {} jumps, {} glides",
                    n + 1,
                    p.name,
                    p.received.iter().sum::<u64>(),
                    p.bytes,
                    p.longest_gap,
                    p.trip_max,
                    p.refused,
                    refusals_text(&p.refusals),
                    p.jumps,
                    p.glides
                )
            })
            .collect()
    }

    /// The lines to write to the log since the last call.
    pub fn take_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.out)
    }

    /// Writes a line of `kind` for `player`: the first few at once, then one in a period with
    /// the count of those left out.
    fn trouble(&mut self, player: usize, kind: Trouble, now: u64, line: &str) {
        let slot = self.limits.entry((player, kind)).or_insert((0, now, 0));
        // The first lines are at least a second apart: a trouble that lasts is not told in a burst.
        if slot.0 == 0 || (slot.0 < LINES_FIRST && now.saturating_sub(slot.1) >= SILENCE_MS) {
            slot.0 += 1;
            slot.1 = now;
            self.out.push(line.to_string());
        } else if now.saturating_sub(slot.1) >= LINE_PERIOD_MS {
            let left_out = std::mem::take(&mut slot.2);
            slot.1 = now;
            self.out
                .push(format!("{line} ({left_out} more since the last line)"));
        } else {
            slot.2 += 1;
        }
    }
}

/// Adds a second's figure to a history, the oldest dropping out.
fn push(history: &mut VecDeque<u32>, value: u32) {
    if history.len() == HISTORY {
        history.pop_front();
    }
    history.push_back(value);
}

/// The refusals for the totals line: " (Position field 3 x2; ...)", or nothing.
fn refusals_text(refusals: &[Refusal]) -> String {
    if refusals.is_empty() {
        return String::new();
    }
    let list: Vec<String> = refusals
        .iter()
        .map(|r| format!("{:?} field {} x{}", r.kind, r.field, r.count))
        .collect();
    format!(" ({})", list.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn race() -> Health {
        let mut h = Health::default();
        h.begin(0, 2, 0);
        h.set_name(1, "Ann");
        h
    }

    #[test]
    fn counts_and_rates_by_kind_and_the_gaps_between() {
        let mut h = race();
        for t in [100, 200, 1600] {
            h.received(1, Counted::Inputs, 18, t);
        }
        h.received(1, Counted::Position, 170, 1650);
        h.sent(Counted::Inputs);
        h.tick(1700, true);
        let p = &h.players[1];
        assert_eq!(p.received, [3, 1, 0, 0, 0]);
        assert_eq!(p.bytes, 18 * 3 + 170);
        assert_eq!(p.rate, [3, 1, 0, 0, 0]);
        assert_eq!(p.gaps.back(), Some(&1400));
        assert_eq!(h.sent_rate, [1, 0, 0, 0, 0]);
    }

    #[test]
    fn a_silence_is_told_at_once_then_rarely_and_its_end_is_told() {
        let mut h = race();
        h.received(1, Counted::Inputs, 18, 0);
        h.tick(900, true);
        assert!(h.take_lines().is_empty());
        for t in (1100..=40_000).step_by(100) {
            h.tick(t, true);
        }
        let lines = h.take_lines();
        // Three at once, then one in each ten seconds.
        assert_eq!(lines.len(), 3 + 3);
        assert!(lines[0].contains("no message from player 2 (Ann)"));
        assert!(lines[3].contains("more since the last line"));
        h.received(1, Counted::Inputs, 18, 40_100);
        assert!(h.take_lines()[0].contains("heard again after 40.1 s"));
    }

    #[test]
    fn a_player_whose_race_is_done_is_not_told_silent() {
        let mut h = race();
        h.received(1, Counted::Inputs, 18, 0);
        h.tick(1500, true);
        assert!(h.take_lines()[0].contains("no message from player 2"));
        h.set_finished(1, true);
        for t in (2000..=40_000).step_by(100) {
            h.tick(t, true);
        }
        assert!(h.take_lines().is_empty());
        // Messages again (the player races on): the silence is watched afresh.
        h.received(1, Counted::Inputs, 18, 41_000);
        assert!(h.take_lines().is_empty());
        h.tick(42_500, true);
        assert!(h.take_lines()[0].contains("no message from player 2"));
    }

    #[test]
    fn messages_of_other_kinds_do_not_end_a_silence_of_the_race_messages() {
        let mut h = race();
        h.received(1, Counted::Inputs, 18, 0);
        h.received(1, Counted::Other, 3, 1500);
        h.tick(1600, true);
        assert!(h.take_lines()[0].contains("no message from player 2"));
        assert_eq!(h.players[1].received, [1, 0, 0, 0, 1]);
    }

    #[test]
    fn no_silence_is_told_in_a_lobby_or_before_a_first_message() {
        let mut h = race();
        h.tick(5000, true);
        h.received(1, Counted::Inputs, 18, 5000);
        h.tick(9000, false);
        assert!(h.take_lines().is_empty());
    }

    #[test]
    fn a_car_off_its_place_for_long_is_told_and_a_jump_at_once() {
        let mut h = race();
        h.met_position(1, 8.0 * 65536.0, false, 100);
        h.tick(1100, true);
        assert!(h.take_lines().is_empty());
        h.tick(2300, true);
        let lines = h.take_lines();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("8.0 m from its received place"));
        h.met_position(1, 30.0 * 65536.0, true, 3400);
        assert!(h.take_lines()[0].contains("jumped there"));
        assert_eq!((h.players[1].jumps, h.players[1].glides), (1, 1));
        // Back near: no longer off.
        h.met_position(1, 1.0 * 65536.0, false, 3500);
        assert_eq!(h.players[1].off_since, None);
    }

    #[test]
    fn a_long_round_trip_and_the_refusals_are_told_with_numbers() {
        let mut h = race();
        h.round_trip(
            1,
            Some(Trip {
                average: 300,
                last: 400,
            }),
        );
        h.tick(1000, true);
        let lines = h.take_lines();
        assert!(lines[0].contains("round trip to player 2 (Ann) is 400 ms (average 300 ms"));
        assert_eq!(h.players[1].trip_max, 400);
        for t in 0..10 {
            h.refused(1, (Kind::Position, 3, Limit::Gauge, 0x7FC0_0000), t);
        }
        // The first at once; the others are held back for the second, then the period.
        assert_eq!(h.take_lines().len(), 1);
        assert_eq!(h.players[1].refused, 10);
        // Counted by kind and field, with the last value.
        h.refused(1, (Kind::Extra, 0, Limit::Gear, 99), 11);
        h.refused(1, (Kind::Position, 3, Limit::Gauge, 0x4000_0000), 12);
        let r = &h.players[1].refusals;
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].kind, r[0].field, r[0].count), (Kind::Position, 3, 11));
        assert_eq!(r[0].last_value, 0x4000_0000);
        assert_eq!((r[1].kind, r[1].count), (Kind::Extra, 1));
        assert!(h.summary()[0].contains("(Position field 3 x11; Extra field 0 x1)"));
    }

    #[test]
    fn clocks_running_apart_are_told_after_a_few_seconds() {
        let mut h = race();
        for second in 1..=5u64 {
            for _ in 0..25 {
                h.sent(Counted::Inputs);
            }
            for _ in 0..40 {
                h.received(1, Counted::Inputs, 18, second * 1000 - 10);
            }
            h.tick(second * 1000, true);
        }
        let lines = h.take_lines();
        assert!(lines.iter().any(|l| l.contains("clocks run +60% apart")));
    }

    #[test]
    fn a_player_leaving_is_told_and_the_history_is_bounded() {
        let mut h = race();
        h.received(1, Counted::Inputs, 18, 1000);
        h.left(1, 3500);
        assert!(h.take_lines()[0].contains("left the race; its last message came 2.5 s ago"));
        for s in 1..=(HISTORY as u64 + 10) {
            h.tick(s * 1000, true);
        }
        assert_eq!(h.players[1].gaps.len(), HISTORY);
    }
}
