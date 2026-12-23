//! The player's favourite commands: starred in the command palette, listed at the top of the
//! view's right-click menu when they apply to what was right-clicked. A favourite is a command of
//! the editor's table or a command of a mod's mode; the list is kept in the editor's interface
//! settings (`ui_scale`), by name:
//!
//! - a command of the table by its saved name (`Cmd::saved_name`): `"Grab"`, `"Collapse"`;
//! - a mode's command as `"mode:<mode id>/<command id>"`: `"mode:connected:joins/merge"`.
//!
//! A mode's favourite stays in the list while the mode is not open (or its mod not enabled); it is
//! shown when the mode is open and has the command.

use super::EditError;
use super::commands::Cmd;
use rc2k_program::editor::mode::SelectionRule;

/// The most favourites kept.
pub const MOST_FAVOURITES: usize = 64;

/// The longest name of a favourite, in bytes.
pub const MOST_NAME: usize = 160;

/// What starts a mode's command's name.
const MODE_PREFIX: &str = "mode:";

/// The favourites a first run has: one or two for each kind of thing a right click can be on.
pub const FIRST: [Cmd; 5] = [
    Cmd::Grab,
    Cmd::Duplicate,
    Cmd::MergeCorners,
    Cmd::ApplyLine,
    Cmd::PlaceCar,
];

/// What a right click in the view was on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicked {
    /// A drawn face (a face of the ground, a wall, a fence).
    Face,
    /// An object standing on the course.
    Object,
    /// A corner (picking corners).
    Corner,
    /// A point of a line (the Lines tool).
    LinePoint,
    /// A line's curve away from its points (the Lines tool).
    Line,
    /// Nothing that can be picked: the sky, or ground the tool does not pick.
    Ground,
}

impl Clicked {
    /// What the menu's first line calls it.
    pub const fn name(self) -> &'static str {
        match self {
            Clicked::Face => "face",
            Clicked::Object => "object",
            Clicked::Corner => "corner",
            Clicked::LinePoint => "line point",
            Clicked::Line => "line",
            Clicked::Ground => "nothing picked",
        }
    }
}

/// Whether the table's command `cmd` is about what a right click on `clicked` is on: the
/// commands of the whole stage, the view and the windows are about anything.
pub fn applies(cmd: Cmd, clicked: Clicked) -> bool {
    use Clicked::{Corner, Face, Ground, Line, LinePoint, Object};
    let on: &[Clicked] = match cmd {
        Cmd::TakeAway => &[Face, Object, LinePoint],
        Cmd::Hide | Cmd::Duplicate | Cmd::FrameFace => &[Face, Object],
        Cmd::SelectNone | Cmd::Grab => &[Face, Object, Corner, LinePoint],
        Cmd::TurnScale => &[Face, Object, Corner],
        Cmd::SwitchPicking | Cmd::Darken | Cmd::Lighten => &[Face, Corner],
        Cmd::Knife
        | Cmd::Extrude
        | Cmd::Split
        | Cmd::Collapse
        | Cmd::CopyPicture
        | Cmd::WallLineFromFaces
        | Cmd::PaintMode
        | Cmd::Eyedropper
        | Cmd::LayFromAbove
        | Cmd::LayAlong
        | Cmd::TurnLeft
        | Cmd::TurnRight
        | Cmd::FlipAlong
        | Cmd::FlipAcross
        | Cmd::MirrorAcross
        | Cmd::MirrorUpDown
        | Cmd::RepeatTwice
        | Cmd::RepeatHalf
        | Cmd::ShiftLeft
        | Cmd::ShiftRight
        | Cmd::ShiftUp
        | Cmd::ShiftDown => &[Face],
        Cmd::MergeCorners | Cmd::MergePairs => &[Corner],
        Cmd::ReverseLine | Cmd::JoinLines | Cmd::ApplyLine => &[LinePoint, Line],
        Cmd::PointBox
        | Cmd::PointSplit
        | Cmd::PointStartLine
        | Cmd::PointFinishLine
        | Cmd::JunctionTLeft
        | Cmd::JunctionTRight
        | Cmd::JunctionForkLeft
        | Cmd::JunctionForkRight
        | Cmd::JunctionCrossroads
        | Cmd::JunctionSquareLeft
        | Cmd::JunctionSquareRight
        | Cmd::SideRoadHere
        | Cmd::SectionHere
        | Cmd::BendRadius
        | Cmd::DeletePoints => &[LinePoint],
        Cmd::TakeLineAway
        | Cmd::SelectWholeLine
        | Cmd::WallAlongRoad
        | Cmd::TieStartHere
        | Cmd::TieEndHere => &[Line],
        Cmd::PlaceCar
        | Cmd::AddPaceNote
        | Cmd::StartRoad
        | Cmd::StartWalls
        | Cmd::StartPoles
        | Cmd::StartStream => &[Ground],
        Cmd::Save
        | Cmd::Undo
        | Cmd::Redo
        | Cmd::Help
        | Cmd::CloseEditor
        | Cmd::ToolMove
        | Cmd::ToolFace
        | Cmd::ToolObject
        | Cmd::ToolLines
        | Cmd::ToolSculpt
        | Cmd::ShowHidden
        | Cmd::Wireframe
        | Cmd::Gaps
        | Cmd::Overlaps
        | Cmd::WorkLight
        | Cmd::WholeStage
        | Cmd::MapWindow
        | Cmd::ShowProblem
        | Cmd::NextPlace
        | Cmd::PreviousPlace
        | Cmd::BehindCar
        | Cmd::FasterFlying
        | Cmd::SlowerFlying
        | Cmd::ItemPanel
        | Cmd::Shelf
        | Cmd::Browser
        | Cmd::Rallies
        | Cmd::StageDetails
        | Cmd::SectionsWindow
        | Cmd::OutlinerWindow
        | Cmd::MessagesWindow
        | Cmd::JunctionsWindow
        | Cmd::NewStageWindow
        | Cmd::MakeMap
        | Cmd::BiggerInterface
        | Cmd::SmallerInterface
        | Cmd::ResetInterface
        | Cmd::TestDrive
        | Cmd::NextSteps
        | Cmd::ResetWindows
        | Cmd::ObjectsWindow
        | Cmd::PaceNotesWindow
        | Cmd::PlayPaceNote => return true,
    };
    on.contains(&clicked)
}

/// Whether a mode's command, which runs when `rule` holds, is about what a right click on
/// `clicked` is on: one over faces is about faces and objects, one over corners about corners, and
/// one over the document's entries, or over nothing, about anything.
pub fn mode_applies(rule: SelectionRule, clicked: Clicked) -> bool {
    match rule {
        SelectionRule::Faces(_) => matches!(clicked, Clicked::Face | Clicked::Object),
        SelectionRule::Places(_) => clicked == Clicked::Corner,
        SelectionRule::Entry | SelectionRule::Anything => true,
    }
}

/// One favourite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Favourite {
    /// A command of the editor's table.
    Stage(Cmd),
    /// The command `command` (its id) of the mode `mode` (its id).
    Mode { mode: String, command: String },
}

impl Favourite {
    /// Its name in the settings file.
    pub fn name(&self) -> String {
        match self {
            Favourite::Stage(cmd) => cmd.saved_name(),
            Favourite::Mode { mode, command } => format!("{MODE_PREFIX}{mode}/{command}"),
        }
    }

    /// The favourite a name is, or why it is none.
    pub fn parse(name: &str) -> Result<Favourite, String> {
        if name.len() > MOST_NAME {
            return Err(format!("is longer than {MOST_NAME} bytes"));
        }
        if let Some(rest) = name.strip_prefix(MODE_PREFIX) {
            return match rest.split_once('/') {
                Some((mode, command)) if !mode.is_empty() && !command.is_empty() => {
                    Ok(Favourite::Mode {
                        mode: mode.to_owned(),
                        command: command.to_owned(),
                    })
                }
                _ => Err("is not \"mode:<mode id>/<command id>\"".to_owned()),
            };
        }
        Cmd::by_saved_name(name)
            .map(Favourite::Stage)
            .ok_or_else(|| "is no command of the editor".to_owned())
    }
}

/// The favourites, in the order they were starred.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favourites(Vec<Favourite>);

impl Default for Favourites {
    fn default() -> Self {
        Self(FIRST.iter().map(|&cmd| Favourite::Stage(cmd)).collect())
    }
}

impl Favourites {
    /// Whether `favourite` is one.
    pub fn has(&self, favourite: &Favourite) -> bool {
        self.0.contains(favourite)
    }

    /// The favourites with `favourite` starred (put last) or not any more. Refused, with the
    /// reason, when the list is full.
    pub fn toggled(&self, favourite: &Favourite) -> Result<Favourites, String> {
        let mut list = self.0.clone();
        if let Some(at) = list.iter().position(|f| f == favourite) {
            list.remove(at);
        } else if list.len() >= MOST_FAVOURITES {
            return Err(format!(
                "the favourites are full ({MOST_FAVOURITES}): take a star off first"
            ));
        } else {
            list.push(favourite.clone());
        }
        Ok(Favourites(list))
    }

    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = &Favourite> {
        self.0.iter()
    }

    /// The names the settings file keeps.
    pub fn names(&self) -> Vec<String> {
        self.0.iter().map(Favourite::name).collect()
    }

    /// The favourites the settings file names (`None`: the file has none written, the first run's
    /// are taken), or why they are not read.
    pub fn read(names: Option<Vec<String>>) -> Result<Favourites, EditError> {
        let Some(names) = names else {
            return Ok(Favourites::default());
        };
        if names.len() > MOST_FAVOURITES {
            return Err(EditError::new(format!(
                "the interface settings file has {} favourites, more than {MOST_FAVOURITES}",
                names.len()
            )));
        }
        let mut list: Vec<Favourite> = Vec::with_capacity(names.len());
        for name in names {
            let favourite = Favourite::parse(&name).map_err(|why| {
                EditError::new(format!(
                    "the interface settings file's favourites has \"{name}\", which {why}"
                ))
            })?;
            if list.contains(&favourite) {
                return Err(EditError::new(format!(
                    "the interface settings file's favourites has \"{name}\" twice"
                )));
            }
            list.push(favourite);
        }
        Ok(Favourites(list))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_about_something() {
        let all = [
            Clicked::Face,
            Clicked::Object,
            Clicked::Corner,
            Clicked::LinePoint,
            Clicked::Line,
            Clicked::Ground,
        ];
        for cmd in Cmd::all() {
            assert!(all.iter().any(|&c| applies(cmd, c)), "{cmd:?}");
        }
    }

    #[test]
    fn a_face_command_is_not_offered_on_a_corner() {
        assert!(applies(Cmd::Collapse, Clicked::Face));
        assert!(!applies(Cmd::Collapse, Clicked::Corner));
        assert!(applies(Cmd::MergeCorners, Clicked::Corner));
        assert!(!applies(Cmd::MergeCorners, Clicked::Face));
        assert!(applies(Cmd::Grab, Clicked::LinePoint));
        assert!(!applies(Cmd::Grab, Clicked::Ground));
        assert!(applies(Cmd::PlaceCar, Clicked::Ground));
        assert!(applies(Cmd::Undo, Clicked::Corner));
    }

    #[test]
    fn a_mode_command_is_about_what_it_needs() {
        assert!(mode_applies(SelectionRule::Faces(1), Clicked::Object));
        assert!(!mode_applies(SelectionRule::Faces(1), Clicked::Corner));
        assert!(mode_applies(SelectionRule::Places(2), Clicked::Corner));
        assert!(!mode_applies(SelectionRule::Places(2), Clicked::Ground));
        assert!(mode_applies(SelectionRule::Entry, Clicked::Ground));
        assert!(mode_applies(SelectionRule::Anything, Clicked::Face));
    }

    #[test]
    fn names_read_back() {
        for f in [
            Favourite::Stage(Cmd::Collapse),
            Favourite::Mode {
                mode: "connected:joins".to_owned(),
                command: "merge".to_owned(),
            },
        ] {
            assert_eq!(Favourite::parse(&f.name()), Ok(f));
        }
        assert_eq!(
            Favourite::parse("mode:connected:joins/merge"),
            Ok(Favourite::Mode {
                mode: "connected:joins".to_owned(),
                command: "merge".to_owned()
            })
        );
        assert!(Favourite::parse("Nothing").is_err());
        assert!(Favourite::parse("mode:joins").is_err());
        assert!(Favourite::parse("mode:/merge").is_err());
    }

    #[test]
    fn a_star_toggles_and_the_list_has_a_limit() {
        let none = Favourites::read(Some(Vec::new())).unwrap();
        let one = none.toggled(&Favourite::Stage(Cmd::Knife)).unwrap();
        assert!(one.has(&Favourite::Stage(Cmd::Knife)));
        assert_eq!(one.toggled(&Favourite::Stage(Cmd::Knife)).unwrap(), none);
        let mut full = none;
        for n in 0..MOST_FAVOURITES {
            full = full
                .toggled(&Favourite::Mode {
                    mode: "m".to_owned(),
                    command: n.to_string(),
                })
                .unwrap();
        }
        assert!(full.toggled(&Favourite::Stage(Cmd::Knife)).is_err());
    }

    #[test]
    fn the_first_favourites_cover_each_kind_of_click() {
        let favourites = Favourites::default();
        let about = |clicked| {
            favourites
                .iter()
                .filter_map(|f| match f {
                    Favourite::Stage(cmd) if applies(*cmd, clicked) => Some(*cmd),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(about(Clicked::Face), vec![Cmd::Grab, Cmd::Duplicate]);
        assert_eq!(about(Clicked::Corner), vec![Cmd::Grab, Cmd::MergeCorners]);
        assert_eq!(about(Clicked::LinePoint), vec![Cmd::Grab, Cmd::ApplyLine]);
        assert_eq!(about(Clicked::Ground), vec![Cmd::PlaceCar]);
    }

    #[test]
    fn a_file_with_a_wrong_name_or_one_twice_is_refused() {
        assert_eq!(Favourites::read(None).unwrap(), Favourites::default());
        assert!(Favourites::read(Some(vec!["Nothing".to_owned()])).is_err());
        assert!(Favourites::read(Some(vec!["Grab".to_owned(), "Grab".to_owned()])).is_err());
        let read = Favourites::read(Some(vec!["Knife".to_owned()])).unwrap();
        assert_eq!(read.names(), vec!["Knife".to_owned()]);
    }
}
