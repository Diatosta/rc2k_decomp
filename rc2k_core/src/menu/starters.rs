//! The championships' starters: the start menus' items that set a championship up for one to four
//! players and run it, on the game's variables and callees through `Event`.

use super::event::{EventKind, EventType};
use super::leaving::Switch;

/// The two championships.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Championship {
    /// Event type 4, `menu::run_championship`.
    First,
    /// Event type 5, `menu::run_a8_championship`.
    A8,
}

/// The seats: how many players, and the split screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Seats {
    One,
    Split,
    Two,
    Three,
    Four,
    /// Three players on one split screen, all racing together.
    SplitThree,
    /// Four players on one split screen, all racing together.
    SplitFour,
}

impl Seats {
    /// The seats of `players` (1 to 4) taking turns (`in_turn`) or sharing one split screen; none
    /// for another number. One player is alone either way.
    pub fn of(players: u32, in_turn: bool) -> Option<Seats> {
        Some(match (players, in_turn) {
            (1, _) => Seats::One,
            (2, true) => Seats::Two,
            (3, true) => Seats::Three,
            (4, true) => Seats::Four,
            (2, false) => Seats::Split,
            (3, false) => Seats::SplitThree,
            (4, false) => Seats::SplitFour,
            _ => return None,
        })
    }
}

/// A starter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Starter {
    pub championship: Championship,
    pub seats: Seats,
}

impl Starter {
    /// The kind of event the starter runs.
    pub fn event_type(self) -> EventType {
        match self.championship {
            Championship::First => EventType::Championship,
            Championship::A8 => EventType::A8Championship,
        }
    }

    pub fn players(self) -> u32 {
        match self.seats {
            Seats::One => 1,
            Seats::Split | Seats::Two => 2,
            Seats::Three | Seats::SplitThree => 3,
            Seats::Four | Seats::SplitFour => 4,
        }
    }

    /// How the event's players take part (`menu::run_event_races`): a split screen of two (the
    /// game's own), three or four (a program's series) is one race of all the players' cars.
    pub fn mode(self) -> EventKind {
        match self.seats {
            Seats::One => EventKind::ChampionshipOne,
            Seats::Split | Seats::SplitThree | Seats::SplitFour => EventKind::ChampionshipSplit,
            Seats::Two => EventKind::ChampionshipTwo,
            Seats::Three => EventKind::ChampionshipThree,
            Seats::Four => EventKind::ChampionshipFour,
        }
    }

    /// The one-player starters, whose steps differ (see `start`).
    pub fn first(self) -> bool {
        self.seats == Seats::One
    }

    fn a8(self) -> bool {
        self.championship == Championship::A8
    }
}

/// The game's variables a starter writes or reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Var {
    /// `CarTable.last_car`.
    RepairSet,
    /// `Event.player_count`.
    PlayerCount,
    /// `index`, `section`.
    Index,
    Section,
    /// `Event.stages_done`.
    StagesDone,
    /// `Event.continuing_save`: 1 when a saved game goes on.
    Continuing,
    /// The current player.
    Current,
}

pub use super::car_lists::CarList;

/// The callees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// `service::repair_car`: the current player's car.
    RepairCar,
    BeginEvent,
    ResetDrivers,
    ResetDriverCondition,
    /// `menu::select_car_loop` with the list.
    SelectCar(CarList),
    TakeShownCar,
    HideAllInGameOptions,
    RunA8Championship,
    ShowInGameOptions,
    RunChampionship,
}

/// The game a starter runs on.
pub trait Event {
    type Error;
    fn get(&mut self, v: Var) -> u32;
    fn set(&mut self, v: Var, value: u32);
    /// Sets the kind of event.
    fn set_event_type(&mut self, kind: EventType);
    /// Sets how the event's players take part.
    fn set_event_kind(&mut self, kind: EventKind);
    fn flag(&mut self, s: Switch) -> bool;
    fn set_flag(&mut self, s: Switch, on: bool);
    fn call(&mut self, c: Call) -> Result<(), Self::Error>;
}

/// The repairs' set.
pub(crate) const ALL_REPAIRS: u32 = 0xF;

/// A starter's steps: the set-up (the one-player ones in their own order; the A8's
/// first begins the event unless a saved game goes on), each player's repairs and car
/// choice (leaving it ends everything), the event mode, the championship, its ending.
pub fn start<E: Event>(s: Starter, e: &mut E) -> Result<(), E::Error> {
    let list = if s.a8() {
        CarList::A8
    } else {
        CarList::Championship
    };
    let zero_round = |e: &mut E| {
        e.set(Var::Index, 0);
        e.set(Var::Section, 0);
        e.set(Var::StagesDone, 0);
    };
    match (s.first(), s.a8()) {
        (true, false) => {
            e.call(Call::RepairCar)?;
            e.set_flag(Switch::LeftByKey, false);
            e.set_event_type(s.event_type());
            e.set(Var::RepairSet, ALL_REPAIRS);
            e.set(Var::PlayerCount, 1);
            zero_round(e);
        }
        (true, true) => {
            e.set_event_type(s.event_type());
            e.set_flag(Switch::LeftByKey, false);
            e.set(Var::PlayerCount, 1);
            if e.get(Var::Continuing) != 1 {
                e.call(Call::BeginEvent)?;
                e.call(Call::ResetDrivers)?;
                e.call(Call::ResetDriverCondition)?;
            }
            e.set(Var::Continuing, 0);
            zero_round(e);
        }
        (false, _) => {
            e.set_event_type(s.event_type());
            e.set_flag(Switch::LeftByKey, false);
            e.set(Var::RepairSet, ALL_REPAIRS);
            e.call(Call::ResetDriverCondition)?;
            zero_round(e);
            e.set(Var::PlayerCount, s.players());
        }
    }
    for k in 0..s.players() {
        e.set(Var::Current, k);
        e.call(Call::RepairCar)?;
        e.call(Call::SelectCar(list))?;
        if e.flag(Switch::LeftByKey) {
            return Ok(());
        }
        e.call(Call::TakeShownCar)?;
    }
    e.set_event_kind(s.mode());
    if s.a8() {
        if s.first() {
            e.call(Call::HideAllInGameOptions)?;
        }
        e.call(Call::RunA8Championship)?;
        if s.first() {
            e.call(Call::ShowInGameOptions)?;
        }
    } else {
        e.call(Call::RunChampionship)?;
        e.set_flag(Switch::EventLeft, false);
        e.set_flag(Switch::AskLeave, false);
        e.set_flag(Switch::LeftWithCarry, false);
    }
    e.set_flag(Switch::EventOver, true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log {
        steps: Vec<String>,
        continuing: u32,
        leave_at: Option<u32>,
        chosen: u32,
    }

    impl Event for Log {
        type Error = ();
        fn get(&mut self, v: Var) -> u32 {
            match v {
                Var::Continuing => self.continuing,
                _ => unreachable!(),
            }
        }
        fn set(&mut self, v: Var, value: u32) {
            self.steps.push(format!("{v:?}={value}"));
        }
        fn set_event_type(&mut self, kind: EventType) {
            self.steps.push(format!("EventType={kind:?}"));
        }
        fn set_event_kind(&mut self, kind: EventKind) {
            self.steps.push(format!("EventMode={}", kind.word()));
        }
        fn flag(&mut self, s: Switch) -> bool {
            match s {
                Switch::LeftByKey => self.leave_at == Some(self.chosen - 1),
                _ => unreachable!(),
            }
        }
        fn set_flag(&mut self, s: Switch, on: bool) {
            self.steps.push(format!("{s:?}={}", u32::from(on)));
        }
        fn call(&mut self, c: Call) -> Result<(), ()> {
            if let Call::SelectCar(_) = c {
                self.chosen += 1;
            }
            self.steps.push(format!("{c:?}"));
            Ok(())
        }
    }

    #[test]
    fn starters() {
        let two = Starter {
            championship: Championship::First,
            seats: Seats::Two,
        };
        assert_eq!(
            (two.event_type(), two.players(), two.mode()),
            (EventType::Championship, 2, EventKind::ChampionshipTwo)
        );
        let mut log = Log::default();
        start(two, &mut log).unwrap();
        assert_eq!(log.steps.first().unwrap(), "EventType=Championship");
        assert_eq!(log.steps.iter().filter(|s| *s == "TakeShownCar").count(), 2);
        assert_eq!(log.steps.last().unwrap(), "EventOver=1");
        assert!(log.steps.contains(&"RunChampionship".to_string()));

        let a8 = Starter {
            championship: Championship::A8,
            seats: Seats::One,
        };
        let mut log = Log {
            continuing: 1,
            ..Log::default()
        };
        start(a8, &mut log).unwrap();
        assert!(!log.steps.contains(&"BeginEvent".to_string()));
        assert!(log.steps.contains(&"ShowInGameOptions".to_string()));
        assert!(log.steps.contains(&"SelectCar(A8)".to_string()));

        let mut log = Log {
            leave_at: Some(1),
            ..Log::default()
        };
        let four = Starter {
            championship: Championship::First,
            seats: Seats::Four,
        };
        start(four, &mut log).unwrap();
        assert_eq!(log.steps.iter().filter(|s| *s == "TakeShownCar").count(), 1);
        assert!(!log.steps.contains(&"EventOver=1".to_string()));
    }

    #[test]
    fn four_players_on_one_split_screen_choose_four_cars_and_race_one_split_race() {
        let four = Starter {
            championship: Championship::First,
            seats: Seats::of(4, false).unwrap(),
        };
        assert_eq!(four.seats, Seats::SplitFour);
        assert_eq!(
            (four.players(), four.mode()),
            (4, EventKind::ChampionshipSplit)
        );
        let mut log = Log::default();
        start(four, &mut log).unwrap();
        assert!(log.steps.contains(&"PlayerCount=4".to_string()));
        assert_eq!(log.steps.iter().filter(|s| *s == "TakeShownCar").count(), 4);
        assert!(log.steps.contains(&"EventMode=10".to_string()));
    }

    #[test]
    fn the_seats_of_one_to_four_players_in_turn_or_on_a_split_screen() {
        assert_eq!(Seats::of(1, false), Some(Seats::One));
        assert_eq!(Seats::of(1, true), Some(Seats::One));
        assert_eq!(Seats::of(2, false), Some(Seats::Split));
        assert_eq!(Seats::of(3, true), Some(Seats::Three));
        assert_eq!(Seats::of(3, false), Some(Seats::SplitThree));
        assert_eq!(Seats::of(0, true), None);
        assert_eq!(Seats::of(5, false), None);
    }
}
