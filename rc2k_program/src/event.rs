//! The events the game calls a program for. The list is closed and the game's: each event has its
//! class, its kind of program, what it takes and what it may return.
//!
//! The class decides what a handler can do. A presentation handler runs on the one instance of the
//! session, may keep state and need not give the same answer twice; what it returns can only be
//! presentation (entries, pages, drawings, a verb the player picked). A play handler runs on a
//! fresh instance for each call and is deterministic; it is the only code a replay depends on.

use crate::kind::Kind;

/// Whether an event is part of play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Class {
    /// Menus, pages, the HUD, notices about progress.
    Presentation,
    /// Building a course (and later the rules): reproduced by every replay.
    Play,
}

/// What an event's output may hold of verbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ActionRights {
    /// No verb.
    None,
    /// A message or a page (a notice after a race, say), no more.
    Notices,
    /// Every verb of a player's pick, but not the page-only ones.
    Pick,
    /// Every verb: the event of a page's widget.
    Page,
}

/// What an event's output holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Reply {
    /// Entries to add.
    Entries,
    /// One verb: required (a pick must say what it does) or not (nothing means no verb).
    Action { required: bool },
    /// A page.
    Page,
    /// A draw list.
    Draw,
    /// A section of the debug window.
    Debug,
    /// A course (the course builder's own record set).
    Course,
    /// Nothing: an empty block.
    Nothing,
}

/// What a registration of an event carries besides the handler (`Event::param`, `Event::takes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ParamKind {
    /// Nothing.
    None,
    /// The place whose entries the handler gives.
    Place,
    /// The HUD piece the handler draws.
    Piece,
    /// A race event told of every race, not only of the races the program started.
    AllRaces,
}

/// An event. The codes are part of the API and never change or come back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Event {
    /// A menu is built: the program adds entries to a place.
    MenuEntries = 1,
    /// The player picks an entry the program owns: one verb.
    MenuPick = 2,
    /// A page of the program's is opened: the page.
    PageBuild = 3,
    /// The player changes a widget of a page: one verb.
    PageEvent = 4,
    /// A frame of a view: a draw list.
    HudFrame = 5,
    /// The debug window's section of the mod is shown (in the builds that have the debug
    /// window): its buttons and marks.
    DebugSection = 6,
    /// A race the program started has started.
    RaceStarted = 18,
    /// A stage was finished.
    StageFinished = 19,
    /// A race, a time trial or an arcade level ended.
    RaceFinished = 20,
    /// A rally ended.
    RallyFinished = 21,
    /// The service between the stages of a program's rally: the program shows a page of its own
    /// where the game's service area would be.
    RallyService = 23,
    /// The car choice screen a program opened (`PickCar`) is left: the program is told which car
    /// the player chose, or that none was, and answers with one verb like a pick.
    CarPicked = 24,
    /// A race the program asked to start (`StartRace`) cannot be started: the program is told
    /// why and answers with one verb like a pick (a notice, a page). It goes on running; only a
    /// start in answer to this is refused.
    RaceRefused = 25,
    /// A course is built (the course builder's job).
    CourseBuild = 64,
}

impl Event {
    /// Every event.
    pub const ALL: [Event; 14] = [
        Event::MenuEntries,
        Event::MenuPick,
        Event::PageBuild,
        Event::PageEvent,
        Event::HudFrame,
        Event::DebugSection,
        Event::RaceStarted,
        Event::StageFinished,
        Event::RaceFinished,
        Event::RallyFinished,
        Event::RallyService,
        Event::CarPicked,
        Event::RaceRefused,
        Event::CourseBuild,
    ];

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<Event> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }

    /// The event's name, as the manifest and the logs say it.
    pub const fn name(self) -> &'static str {
        match self {
            Event::MenuEntries => "menu.entries",
            Event::MenuPick => "menu.pick",
            Event::PageBuild => "page.build",
            Event::PageEvent => "page.event",
            Event::HudFrame => "hud.frame",
            Event::DebugSection => "debug.section",
            Event::RaceStarted => "race.started",
            Event::StageFinished => "stage.finished",
            Event::RaceFinished => "race.finished",
            Event::RallyFinished => "rally.finished",
            Event::RallyService => "rally.service",
            Event::CarPicked => "car.picked",
            Event::RaceRefused => "race.refused",
            Event::CourseBuild => "course.build",
        }
    }

    pub const fn class(self) -> Class {
        match self {
            Event::CourseBuild => Class::Play,
            _ => Class::Presentation,
        }
    }

    /// The kind of program that handles the event.
    pub const fn kind(self) -> Kind {
        match self {
            Event::CourseBuild => Kind::CourseBuilder,
            _ => Kind::Interface,
        }
    }

    /// Which verbs the event's output may carry.
    pub const fn rights(self) -> ActionRights {
        match self {
            Event::PageEvent => ActionRights::Page,
            Event::MenuPick | Event::CarPicked | Event::RaceRefused => ActionRights::Pick,
            Event::StageFinished
            | Event::RaceFinished
            | Event::RallyFinished
            | Event::RallyService => ActionRights::Notices,
            _ => ActionRights::None,
        }
    }

    /// What the event's output holds.
    pub const fn reply(self) -> Reply {
        match self {
            Event::MenuEntries => Reply::Entries,
            Event::MenuPick | Event::PageEvent | Event::CarPicked | Event::RaceRefused => {
                Reply::Action { required: true }
            }
            Event::PageBuild => Reply::Page,
            Event::HudFrame => Reply::Draw,
            Event::DebugSection => Reply::Debug,
            Event::CourseBuild => Reply::Course,
            Event::RaceStarted => Reply::Nothing,
            _ => Reply::Action { required: false },
        }
    }

    /// What a registration of the event carries: a place for `MenuEntries`, a HUD piece for
    /// `HudFrame`, nothing for the others. A race event (`is_race_event`) may carry
    /// `Param::AllRaces` in place of nothing (`takes`).
    pub const fn param(self) -> ParamKind {
        match self {
            Event::MenuEntries => ParamKind::Place,
            Event::HudFrame => ParamKind::Piece,
            _ => ParamKind::None,
        }
    }

    /// Whether a registration of the event may carry a parameter of `kind`: the event's own kind
    /// (`param`), or `AllRaces` for a race event. The game refuses a program that registers an
    /// event with any other.
    pub const fn takes(self, kind: ParamKind) -> bool {
        match kind {
            ParamKind::AllRaces => self.is_race_event(),
            ParamKind::None => matches!(self.param(), ParamKind::None),
            ParamKind::Place => matches!(self.param(), ParamKind::Place),
            ParamKind::Piece => matches!(self.param(), ParamKind::Piece),
        }
    }

    /// Whether the event is told of a race (`race.started`, `stage.finished`, `race.finished`,
    /// `rally.finished`, `rally.service`): by default only of the races the program started;
    /// registered with `Param::AllRaces`, of every race.
    pub const fn is_race_event(self) -> bool {
        matches!(
            self,
            Event::RaceStarted
                | Event::StageFinished
                | Event::RaceFinished
                | Event::RallyFinished
                | Event::RallyService
        )
    }

    /// Whether a program of `kind` handles the event. The game refuses a program that registers
    /// an event of another kind.
    pub const fn belongs_to(self, kind: Kind) -> bool {
        self.kind() as u32 == kind as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_names_are_unique_and_round_trip() {
        for (n, e) in Event::ALL.into_iter().enumerate() {
            assert_eq!(Event::from_code(e.code()), Some(e));
            for other in &Event::ALL[..n] {
                assert_ne!(other.code(), e.code());
                assert_ne!(other.name(), e.name());
            }
        }
        assert_eq!(Event::from_code(0), None);
        assert_eq!(Event::from_code(7), None);
        for retired in [16, 17, 22] {
            assert_eq!(Event::from_code(retired), None);
        }
    }

    #[test]
    fn only_the_course_build_is_play_and_it_alone_is_the_builders() {
        for e in Event::ALL {
            assert_eq!(e.class() == Class::Play, e == Event::CourseBuild);
            assert_eq!(e.kind() == Kind::CourseBuilder, e == Event::CourseBuild);
            assert!(e.belongs_to(e.kind()));
        }
    }

    #[test]
    fn an_event_takes_its_own_parameter_and_a_race_event_all_races_too() {
        const KINDS: [ParamKind; 4] = [
            ParamKind::None,
            ParamKind::Place,
            ParamKind::Piece,
            ParamKind::AllRaces,
        ];
        for e in Event::ALL {
            for kind in KINDS {
                let fits = kind == e.param() || (kind == ParamKind::AllRaces && e.is_race_event());
                assert_eq!(e.takes(kind), fits, "{} {kind:?}", e.name());
            }
            if e.is_race_event() {
                assert_eq!(e.param(), ParamKind::None, "{}", e.name());
            }
        }
        assert!(!Event::MenuEntries.takes(ParamKind::None));
        assert!(!Event::HudFrame.takes(ParamKind::Place));
        assert!(Event::RallyService.takes(ParamKind::AllRaces));
    }

    #[test]
    fn a_play_event_has_no_verbs_and_a_pick_is_required_to_say_one() {
        for e in Event::ALL {
            if e.class() == Class::Play {
                assert_eq!(e.rights(), ActionRights::None);
            }
            let required = matches!(e.reply(), Reply::Action { required: true });
            assert_eq!(
                required,
                matches!(e.rights(), ActionRights::Pick | ActionRights::Page)
            );
            if matches!(e.reply(), Reply::Action { .. }) {
                assert_ne!(e.rights(), ActionRights::None, "{}", e.name());
            }
        }
    }
}
