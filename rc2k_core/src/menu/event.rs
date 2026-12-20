//! An event's set-ups of the drivers and players and its pages' numbers. The drivers and the
//! players' records are written by offset, as far as their fields are worked out: each step's
//! stores, (offset, value).

use super::points::NOT_SCORED;
use crate::files::records::RecordKind;
use crate::strings::format::{Pad, decimal};

/// A player's time that is none yet (3 600 000: ten hours of hundredths of a second, past any
/// race).
pub const NO_TIME: u32 = 3_600_000;

/// Whether a time is the "no time" value, or any of the marks past it (the not-timed and
/// dropped values): a race the computer drove, left or never run. No real race lasts ten hours,
/// so every time from `NO_TIME` on stands for none, and the pages show a marker, not a clock.
pub const fn is_no_time(time: u32) -> bool {
    time >= NO_TIME
}

/// The result slots that hold a group of six sections' points total: the seventh and the last.
const TOTAL_SLOTS: [usize; 2] = [6, 13];

/// Result slot `k` emptied (`menu::clear_result_slots`): a section not scored, but 0 in a total
/// (two groups of six sections' points and their total).
pub fn empty_result_slot(k: usize) -> u32 {
    if TOTAL_SLOTS.contains(&k) {
        0
    } else {
        NOT_SCORED
    }
}

/// The kind of event the menus are in the middle of. The game starts in the single rally's; no
/// other kind is ever set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EventType {
    #[default]
    SingleRally,
    TimeTrial,
    /// The championship (`Championship::First`).
    Championship,
    /// The A8 championship.
    A8Championship,
}

impl EventType {
    /// Whether the event is one of the championships.
    pub fn is_championship(self) -> bool {
        matches!(self, EventType::Championship | EventType::A8Championship)
    }
}

/// The fewest and the most players on one split screen.
pub const MIN_SPLIT_PLAYERS: u32 = 2;
pub const MAX_SPLIT_PLAYERS: u32 = 4;

/// The kind of event the races are run for (the menus' "event mode"): the event and how its
/// players take part. A saved game holds the word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// The single rally, one player.
    SingleRallyOne,
    /// The single rally, two to four players on one split screen.
    SingleRallySplit,
    /// The single rally, two to four players in turn.
    SingleRallyInTurn,
    /// The time trial, one player.
    TimeTrialOne,
    /// The time trial, two players on a split screen.
    TimeTrialSplit,
    /// The time trial, two players in turn.
    TimeTrialTwo,
    /// The time trial, three players in turn.
    TimeTrialThree,
    /// The time trial, four players in turn.
    TimeTrialFour,
    /// A championship (either), one player.
    ChampionshipOne,
    /// A championship, two players on a split screen (three or four in a program's series).
    ChampionshipSplit,
    /// A championship, two players in turn.
    ChampionshipTwo,
    /// A championship, three players.
    ChampionshipThree,
    /// A championship, four players.
    ChampionshipFour,
    /// The arcade.
    Arcade,
    /// Any other word (a saved game can hold one; the game never sets 0xE ..= 0x12, which the
    /// event races look at).
    Other(u32),
}

impl EventKind {
    const SINGLE_RALLY_ONE: u32 = 0x18;
    const SINGLE_RALLY_SPLIT: u32 = 5;
    const SINGLE_RALLY_IN_TURN: u32 = 8;
    const TIME_TRIAL_ONE: u32 = 0x14;
    const TIME_TRIAL_SPLIT: u32 = 4;
    const TIME_TRIAL_TWO: u32 = 0x15;
    const TIME_TRIAL_THREE: u32 = 0x16;
    const TIME_TRIAL_FOUR: u32 = 0x17;
    const CHAMPIONSHIP_ONE: u32 = 9;
    const CHAMPIONSHIP_SPLIT: u32 = 0xA;
    const CHAMPIONSHIP_TWO: u32 = 0xB;
    const CHAMPIONSHIP_THREE: u32 = 0xC;
    const CHAMPIONSHIP_FOUR: u32 = 0xD;
    const ARCADE: u32 = 0x1D;
    /// The word the race's one-car test looks at besides the split screens' own.
    const UNSET_SPLIT: u32 = 0xF;

    /// The kind a word stands for.
    pub const fn from_word(word: u32) -> Self {
        match word {
            Self::SINGLE_RALLY_ONE => EventKind::SingleRallyOne,
            Self::SINGLE_RALLY_SPLIT => EventKind::SingleRallySplit,
            Self::SINGLE_RALLY_IN_TURN => EventKind::SingleRallyInTurn,
            Self::TIME_TRIAL_ONE => EventKind::TimeTrialOne,
            Self::TIME_TRIAL_SPLIT => EventKind::TimeTrialSplit,
            Self::TIME_TRIAL_TWO => EventKind::TimeTrialTwo,
            Self::TIME_TRIAL_THREE => EventKind::TimeTrialThree,
            Self::TIME_TRIAL_FOUR => EventKind::TimeTrialFour,
            Self::CHAMPIONSHIP_ONE => EventKind::ChampionshipOne,
            Self::CHAMPIONSHIP_SPLIT => EventKind::ChampionshipSplit,
            Self::CHAMPIONSHIP_TWO => EventKind::ChampionshipTwo,
            Self::CHAMPIONSHIP_THREE => EventKind::ChampionshipThree,
            Self::CHAMPIONSHIP_FOUR => EventKind::ChampionshipFour,
            Self::ARCADE => EventKind::Arcade,
            other => EventKind::Other(other),
        }
    }

    /// The word a saved game holds for the kind.
    pub const fn word(self) -> u32 {
        match self {
            EventKind::SingleRallyOne => Self::SINGLE_RALLY_ONE,
            EventKind::SingleRallySplit => Self::SINGLE_RALLY_SPLIT,
            EventKind::SingleRallyInTurn => Self::SINGLE_RALLY_IN_TURN,
            EventKind::TimeTrialOne => Self::TIME_TRIAL_ONE,
            EventKind::TimeTrialSplit => Self::TIME_TRIAL_SPLIT,
            EventKind::TimeTrialTwo => Self::TIME_TRIAL_TWO,
            EventKind::TimeTrialThree => Self::TIME_TRIAL_THREE,
            EventKind::TimeTrialFour => Self::TIME_TRIAL_FOUR,
            EventKind::ChampionshipOne => Self::CHAMPIONSHIP_ONE,
            EventKind::ChampionshipSplit => Self::CHAMPIONSHIP_SPLIT,
            EventKind::ChampionshipTwo => Self::CHAMPIONSHIP_TWO,
            EventKind::ChampionshipThree => Self::CHAMPIONSHIP_THREE,
            EventKind::ChampionshipFour => Self::CHAMPIONSHIP_FOUR,
            EventKind::Arcade => Self::ARCADE,
            EventKind::Other(word) => word,
        }
    }

    /// Whether the race puts the players on one split screen (and takes the first two players'
    /// records together).
    pub fn splits_screen(self) -> bool {
        matches!(
            self,
            EventKind::SingleRallySplit
                | EventKind::TimeTrialSplit
                | EventKind::ChampionshipSplit
                | EventKind::Other(Self::UNSET_SPLIT)
        )
    }

    /// How many players share the split screen of an event of this kind with `player_count`
    /// players: the single rally's and a championship's take two to four (the game's own
    /// championship has two; a program's series has up to four), the others two. None: the kind
    /// puts each player alone on the screen.
    pub fn split_players(self, player_count: u32) -> Option<u32> {
        match self {
            EventKind::SingleRallySplit | EventKind::ChampionshipSplit => {
                Some(player_count.clamp(MIN_SPLIT_PLAYERS, MAX_SPLIT_PLAYERS))
            }
            kind if kind.splits_screen() => Some(MIN_SPLIT_PLAYERS),
            _ => None,
        }
    }

    /// Whether the kind is a championship's: the five the game sets, and the words after them up
    /// to the A8 championship's event mode (0x13).
    pub fn is_championship(self) -> bool {
        matches!(
            self,
            EventKind::ChampionshipOne
                | EventKind::ChampionshipSplit
                | EventKind::ChampionshipTwo
                | EventKind::ChampionshipThree
                | EventKind::ChampionshipFour
                | EventKind::Other(0xE..=0x13)
        )
    }
}

/// Which stage the stage screens' map shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapStage {
    /// The stage the player is choosing (group, sub and number).
    Choice,
    /// The arcade level's stage.
    ArcadeLevel,
    /// The championship's stage: the record of its section and index.
    Championship,
}

/// The most pages `count_stage_pages` takes.
pub(crate) const MOST_PAGES: u32 = 256;

/// `menu::count_stage_pages`: how many records after the stage's (`kind(n)` the kind of the
/// n-th after it) are stages too, in a row. None past `MOST_PAGES`.
pub fn stage_pages(mut kind: impl FnMut(u32) -> RecordKind) -> Option<u32> {
    let mut n = 0u32;
    while kind(n + 1) == RecordKind::Stage {
        n += 1;
        if n > MOST_PAGES {
            return None;
        }
    }
    Some(n)
}

/// The stages' last page, ten a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastPage {
    /// Its first stage.
    pub first: u32,
    /// The stages past the last whole ten.
    pub rest: u32,
}

/// `menu::first_page_stage`: the last page of `count` stages: None up to ten (signed: the
/// first page, stage 1); else from (count / 10) x 10 + 1, less ten for a multiple of ten.
pub fn last_page(count: u32) -> Option<LastPage> {
    if count as i32 <= 10 {
        return None;
    }
    let rest = count % 10;
    let first = (count / 10) * 10 + 1;
    Some(LastPage {
        first: if rest == 0 { first - 10 } else { first },
        rest,
    })
}

/// `menu::stage_range_caption`: "first-last" for a page from `first` (it plus 9), no NUL.
pub fn stage_range(first: u32) -> Vec<u8> {
    let mut text = decimal(first, Pad::None);
    text.push(b'-');
    text.extend(decimal(first.wrapping_add(9), Pad::None));
    text
}

/// The computer drivers' spread (`menu::calc_cpu_times`): whether the next is the first
/// (`EventState.service.spread_first`) and the step (`EventState.service.spread_step`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spread {
    pub first: bool,
    pub step: u32,
}

impl Spread {
    /// The next driver's spread: a random number under 3000, plus (unless the first) one under 1000
    /// times the step, which then goes up by one and the first is past; for the first the step 0.
    /// `random(limit)` draws the numbers.
    pub fn next<E>(&mut self, mut random: impl FnMut(u32) -> Result<u32, E>) -> Result<u32, E> {
        let spread = random(3000)?;
        if self.first {
            self.step = 0;
            return Ok(spread);
        }
        let more = random(1000)?;
        self.first = false;
        let spread = spread.wrapping_add(more.wrapping_mul(self.step));
        self.step = self.step.wrapping_add(1);
        Ok(spread)
    }
}

/// The gap between a class's computer drivers: half the class's time over its drivers (`count`
/// must not be 0).
pub fn cpu_gap(class_time: u32, count: u32) -> u32 {
    (class_time >> 1) / count
}

/// A computer driver's time: its spread, the gaps of the class's drivers before it and the
/// class's time.
pub fn cpu_time(spread: u32, gaps: u32, class_time: u32) -> u32 {
    spread.wrapping_add(gaps).wrapping_add(class_time)
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_time_and_the_marks_past_it_are_none() {
        assert!(is_no_time(NO_TIME));
        assert!(is_no_time(super::super::event_races::DROPPED_TIME));
        assert!(is_no_time(u32::MAX));
        assert!(!is_no_time(NO_TIME - 1));
        assert!(!is_no_time(0));
    }

    use super::*;

    #[test]
    fn event_kinds_are_their_words() {
        for word in 0..0x30 {
            assert_eq!(EventKind::from_word(word).word(), word);
        }
        assert_eq!(EventKind::from_word(9), EventKind::ChampionshipOne);
        assert_eq!(EventKind::from_word(0x15), EventKind::TimeTrialTwo);
        assert_eq!(EventKind::from_word(0x10), EventKind::Other(0x10));
        assert!(EventKind::TimeTrialSplit.splits_screen());
        assert!(EventKind::from_word(0xF).splits_screen());
        assert!(!EventKind::SingleRallyInTurn.splits_screen());
        assert!(EventKind::ChampionshipFour.is_championship());
        assert!(EventKind::from_word(0x13).is_championship());
        assert!(!EventKind::from_word(0x14).is_championship());
        assert!(!EventKind::from_word(8).is_championship());
    }

    #[test]
    fn a_championships_split_screen_takes_its_players_and_the_time_trials_two() {
        assert_eq!(EventKind::ChampionshipSplit.split_players(2), Some(2));
        assert_eq!(EventKind::ChampionshipSplit.split_players(4), Some(4));
        assert_eq!(EventKind::SingleRallySplit.split_players(3), Some(3));
        assert_eq!(EventKind::TimeTrialSplit.split_players(4), Some(2));
        assert_eq!(EventKind::from_word(0xF).split_players(3), Some(2));
        assert_eq!(EventKind::ChampionshipFour.split_players(4), None);
        assert_eq!(EventKind::ChampionshipOne.split_players(1), None);
    }

    #[test]
    fn stores() {
        assert_eq!(
            (
                empty_result_slot(0),
                empty_result_slot(6),
                empty_result_slot(13)
            ),
            (NOT_SCORED, 0, 0)
        );
    }

    #[test]
    fn computer_times() {
        let mut draws = [7u32, 3, 5, 2].into_iter();
        let mut random = |_| Ok::<u32, ()>(draws.next().unwrap());
        let mut s = Spread {
            first: true,
            step: 9,
        };
        assert_eq!(s.next(&mut random), Ok(7));
        assert_eq!(
            s,
            Spread {
                first: true,
                step: 0
            }
        );
        s.first = false;
        s.step = 4;
        assert_eq!(s.next(&mut random), Ok(3 + 5 * 4));
        assert_eq!(
            s,
            Spread {
                first: false,
                step: 5
            }
        );
        assert_eq!((cpu_gap(101, 5), cpu_time(1, 2, 3)), (10, 6));
    }

    #[test]
    fn pages() {
        let kinds = [
            RecordKind::Welcome,
            RecordKind::Stage,
            RecordKind::Stage,
            RecordKind::Stage,
            RecordKind::ServiceArea,
        ];
        assert_eq!(stage_pages(|n| kinds[n as usize]), Some(3));
        assert_eq!(stage_pages(|_| RecordKind::Stage), None);
        assert_eq!(last_page(10), None);
        assert_eq!(last_page(0xFFFF_FFF0), None);
        assert_eq!(last_page(11), Some(LastPage { first: 11, rest: 1 }));
        assert_eq!(last_page(20), Some(LastPage { first: 11, rest: 0 }));
        assert_eq!(last_page(37), Some(LastPage { first: 31, rest: 7 }));
        assert_eq!(stage_range(11), b"11-20");
    }
}
