//! The stage editors' one table of commands. Every action the editor offers (a button of the shelf
//! or the Item panel, a key, a line of the right-click menu or the command palette) is a `Cmd`
//! here, with its label, its key and its group written once; the windows, the help's key table, the
//! palette and the menu all read this table, so a label or a key cannot differ between them. Whether
//! a command can be run now (and why not) is the editor's to say, with the same rules that grey the
//! buttons; what the table holds is the part that does not depend on the editor's state.
//!
//! The palette (opened with `PALETTE_KEY`) filters the commands, and the mods' own commands beside
//! them, by what is typed (`filter`).

/// The modifier bits of a `Chord`.
pub const CTRL: u8 = 1;
pub const SHIFT: u8 = 2;
pub const ALT: u8 = 4;

/// A key with its modifiers, as the table lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    /// `CTRL | SHIFT | ALT` bits.
    pub modifiers: u8,
    /// What the key is called on the screen: `J`, `Del`, `F5`, `[`.
    pub key: &'static str,
}

impl Chord {
    pub const fn plain(key: &'static str) -> Chord {
        Chord { modifiers: 0, key }
    }

    pub const fn ctrl(key: &'static str) -> Chord {
        Chord {
            modifiers: CTRL,
            key,
        }
    }

    pub const fn shift(key: &'static str) -> Chord {
        Chord {
            modifiers: SHIFT,
            key,
        }
    }

    pub const fn alt(key: &'static str) -> Chord {
        Chord {
            modifiers: ALT,
            key,
        }
    }

    pub const fn ctrl_shift(key: &'static str) -> Chord {
        Chord {
            modifiers: CTRL | SHIFT,
            key,
        }
    }

    /// What the chord is called on the screen: `Ctrl+Shift+J`.
    pub fn name(&self) -> String {
        let mut name = String::new();
        for (bit, word) in [(CTRL, "Ctrl+"), (ALT, "Alt+"), (SHIFT, "Shift+")] {
            if self.modifiers & bit != 0 {
                name.push_str(word);
            }
        }
        name.push_str(self.key);
        name
    }
}

/// The key that opens the command palette. A mod's tool or command cannot take it: the keys a mod
/// may name are letters, digits and F1 to F12 only.
pub const PALETTE_KEY: Chord = Chord::ctrl("Space");

/// Where a command is listed in the palette and the help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    File,
    Tools,
    Edit,
    Picture,
    Light,
    View,
    Camera,
    Windows,
    Interface,
}

impl Group {
    pub const ALL: [Group; 9] = [
        Group::File,
        Group::Tools,
        Group::Edit,
        Group::Picture,
        Group::Light,
        Group::View,
        Group::Camera,
        Group::Windows,
        Group::Interface,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Group::File => "File",
            Group::Tools => "Tools",
            Group::Edit => "Edit",
            Group::Picture => "Picture",
            Group::Light => "Light",
            Group::View => "View",
            Group::Camera => "Camera",
            Group::Windows => "Windows",
            Group::Interface => "Interface",
        }
    }
}

/// How a command is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Done at once.
    Run,
    /// A key held while the mouse works (paint mode, the eyedropper): the palette says how.
    Hold,
}

/// One entry of the table.
#[derive(Clone, Copy, Debug)]
pub struct Info {
    pub cmd: Cmd,
    pub label: &'static str,
    pub group: Group,
    pub chord: Option<Chord>,
    /// What it does, in a few words (the help's key table and the palette's hint).
    pub help: &'static str,
    pub kind: Kind,
    /// Whether it edits the stage or the selection: it waits while the whole stage is shown.
    pub edits: bool,
}

const fn info(
    cmd: Cmd,
    label: &'static str,
    group: Group,
    chord: Option<Chord>,
    help: &'static str,
) -> Info {
    Info {
        cmd,
        label,
        group,
        chord,
        help,
        kind: Kind::Run,
        edits: false,
    }
}

const fn edit(
    cmd: Cmd,
    label: &'static str,
    group: Group,
    chord: Option<Chord>,
    help: &'static str,
) -> Info {
    Info {
        edits: true,
        ..info(cmd, label, group, chord, help)
    }
}

const fn held(
    cmd: Cmd,
    label: &'static str,
    group: Group,
    chord: Chord,
    help: &'static str,
) -> Info {
    Info {
        kind: Kind::Hold,
        edits: true,
        ..info(cmd, label, group, Some(chord), help)
    }
}

/// The commands. The order of the variants is the order of `TABLE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cmd {
    Save,
    Undo,
    Redo,
    Help,
    CloseEditor,
    ToolMove,
    ToolFace,
    ToolObject,
    ToolLines,
    ToolSculpt,
    TakeAway,
    Hide,
    ShowHidden,
    SelectNone,
    SwitchPicking,
    Grab,
    TurnScale,
    Knife,
    Extrude,
    Duplicate,
    Split,
    MergeCorners,
    MergePairs,
    Collapse,
    CopyPicture,
    WallLineFromFaces,
    ReverseLine,
    JoinLines,
    PaintMode,
    Eyedropper,
    LayFromAbove,
    LayAlong,
    TurnLeft,
    TurnRight,
    FlipAlong,
    FlipAcross,
    MirrorAcross,
    MirrorUpDown,
    RepeatTwice,
    RepeatHalf,
    ShiftLeft,
    ShiftRight,
    ShiftUp,
    ShiftDown,
    Darken,
    Lighten,
    Wireframe,
    Gaps,
    Overlaps,
    WorkLight,
    WholeStage,
    MapWindow,
    FrameFace,
    ShowProblem,
    NextPlace,
    PreviousPlace,
    BehindCar,
    PlaceCar,
    FasterFlying,
    SlowerFlying,
    PointBox,
    ItemPanel,
    Shelf,
    Browser,
    Rallies,
    StageDetails,
    SectionsWindow,
    OutlinerWindow,
    MessagesWindow,
    JunctionsWindow,
    NewStageWindow,
    MakeMap,
    ApplyLine,
    StartRoad,
    StartWalls,
    StartPoles,
    StartStream,
    BiggerInterface,
    SmallerInterface,
    ResetInterface,
    TestDrive,
    NextSteps,
    ResetWindows,
    ObjectsWindow,
    PaceNotesWindow,
    AddPaceNote,
    PlayPaceNote,
    PointSplit,
    PointStartLine,
    PointFinishLine,
    JunctionTLeft,
    JunctionTRight,
    JunctionForkLeft,
    JunctionForkRight,
    JunctionCrossroads,
    JunctionSquareLeft,
    JunctionSquareRight,
    SideRoadHere,
    SectionHere,
    BendRadius,
    DeletePoints,
    TakeLineAway,
    SelectWholeLine,
    WallAlongRoad,
    TieStartHere,
    TieEndHere,
}

/// How many commands there are.
pub const COUNT: usize = Cmd::TieEndHere as usize + 1;

use Group::{Camera, Edit, File, Interface, Light, Picture, Tools, View, Windows};

/// The table, in the order of `Cmd`.
pub const TABLE: [Info; COUNT] = [
    info(
        Cmd::Save,
        "Save",
        File,
        Some(Chord::ctrl("S")),
        "saves the edits (and the mod's document)",
    ),
    info(
        Cmd::Undo,
        "Undo",
        File,
        Some(Chord::ctrl("Z")),
        "takes the last step back (a new face is deleted whole)",
    ),
    info(
        Cmd::Redo,
        "Redo",
        File,
        Some(Chord::ctrl("Y")),
        "puts the step back (Ctrl+Shift+Z does too)",
    ),
    info(
        Cmd::Help,
        "Help",
        File,
        Some(Chord::plain("F1")),
        "opens the help",
    ),
    info(
        Cmd::CloseEditor,
        "Close the editor",
        File,
        None,
        "closes the editor (it asks about edits not saved); Esc lets go first",
    ),
    info(
        Cmd::ToolMove,
        "Move tool",
        Tools,
        Some(Chord::plain("1")),
        "pick, move and dress faces and corners",
    ),
    info(
        Cmd::ToolFace,
        "New face tool",
        Tools,
        Some(Chord::plain("2")),
        "click corners to make a face",
    ),
    info(
        Cmd::ToolObject,
        "New object tool",
        Tools,
        Some(Chord::plain("3")),
        "puts objects on the ground",
    ),
    info(
        Cmd::ToolLines,
        "Lines tool",
        Tools,
        Some(Chord::plain("4")),
        "walls, fences, poles and roads drawn as lines",
    ),
    info(
        Cmd::ToolSculpt,
        "Sculpt tool",
        Tools,
        Some(Chord::plain("5")),
        "raises and lowers the ground",
    ),
    edit(
        Cmd::TakeAway,
        "Delete",
        Edit,
        Some(Chord::plain("Del")),
        "deletes the picked faces, again puts them back (a mode that deletes: deletes)",
    ),
    edit(
        Cmd::Hide,
        "Hide",
        Edit,
        Some(Chord::plain("H")),
        "hides the picked faces in the view only",
    ),
    edit(
        Cmd::ShowHidden,
        "Show hidden",
        Edit,
        Some(Chord::alt("H")),
        "shows the hidden faces again",
    ),
    info(
        Cmd::SelectNone,
        "Select nothing",
        Edit,
        Some(Chord::alt("A")),
        "lets go of everything picked",
    ),
    info(
        Cmd::SwitchPicking,
        "Pick faces or corners",
        Edit,
        Some(Chord::plain("Tab")),
        "switches between picking faces and corners",
    ),
    edit(
        Cmd::Grab,
        "Grab with the mouse",
        Edit,
        Some(Chord::plain("G")),
        "moves the selection with the mouse (X, Y, Z lock an axis, again its plane; type a distance; a click keeps it); in the Lines tool, the chosen points (Y raises or lowers a road there)",
    ),
    edit(
        Cmd::TurnScale,
        "Turn or scale",
        Edit,
        Some(Chord::plain("R")),
        "turns the picked faces or corners about their middle with the mouse (X, Y, Z choose the axis; S scales, then X, Y, Z along one axis; type degrees or a factor; a click keeps it); objects alone are turned in their own stance (X, Z tip them, S sizes them)",
    ),
    edit(
        Cmd::Knife,
        "Knife",
        Edit,
        Some(Chord::shift("K")),
        "cuts faces in two along a line drawn over the view (two clicks or a drag): the selected faces it crosses, or the faces under it; Escape or a right click puts it down",
    ),
    edit(
        Cmd::Extrude,
        "Extrude an edge",
        Edit,
        Some(Chord::ctrl("E")),
        "a new face beyond the picked face's edge nearest the mouse (or the edge of the two picked corners), the face carried on: the mouse places its far edge, a click lays it, Escape lays it straight on",
    ),
    edit(
        Cmd::Duplicate,
        "Duplicate faces",
        Edit,
        Some(Chord::ctrl("D")),
        "copies of the picked faces that follow the mouse: a click lays them, Escape lays them where the faces are",
    ),
    edit(
        Cmd::Split,
        "Split faces off",
        Edit,
        Some(Chord::plain("Y")),
        "the picked faces get points of their own where they meet faces not picked, so that moving them leaves those where they are (Y locks the axis during a grab)",
    ),
    edit(
        Cmd::MergeCorners,
        "Merge corners",
        Edit,
        Some(Chord::ctrl("J")),
        "merges the picked corners (a menu: at first, last, middle)",
    ),
    edit(
        Cmd::MergePairs,
        "Merge in pairs",
        Edit,
        Some(Chord::ctrl_shift("J")),
        "merges two rows of picked corners in pairs (a menu)",
    ),
    edit(
        Cmd::Collapse,
        "Collapse the faces",
        Edit,
        None,
        "collapses the shorter edges of a strip of picked faces",
    ),
    edit(
        Cmd::CopyPicture,
        "Copy picture",
        Edit,
        Some(Chord::ctrl("T")),
        "the face clicked last gives its picture to the other selected faces",
    ),
    edit(
        Cmd::WallLineFromFaces,
        "Wall line from these faces",
        Edit,
        None,
        "starts a wall line through the picked faces' corners at the foot",
    ),
    edit(
        Cmd::ReverseLine,
        "Reverse the race direction",
        Edit,
        None,
        "turns the main road line round: its last point becomes its first, so the start and the finish swap (the route, splits, checkpoints and cameras follow on the next Apply; main road only)",
    ),
    edit(
        Cmd::JoinLines,
        "Join these lines",
        Edit,
        None,
        "joins the line being edited with the line of its kind whose end meets one of its ends (within 1 m) into one line",
    ),
    held(
        Cmd::PaintMode,
        "Paint mode",
        Edit,
        Chord::plain("X"),
        "hold it and sweep the left button over faces to give them the chosen picture, look or light",
    ),
    held(
        Cmd::Eyedropper,
        "Eyedropper",
        Edit,
        Chord::plain("I"),
        "hold it and click a face to take its look; the clicks after give it (Esc puts it down)",
    ),
    edit(
        Cmd::LayFromAbove,
        "Lay the picture from above",
        Picture,
        Some(Chord::plain("L")),
        "lays the picture from the world's x and z, as the neighbouring faces",
    ),
    edit(
        Cmd::LayAlong,
        "Lay the picture along the longest edge",
        Picture,
        Some(Chord::shift("L")),
        "lays the picture with its right along the face's longest edge",
    ),
    edit(
        Cmd::TurnLeft,
        "Turn the picture left",
        Picture,
        Some(Chord::plain(",")),
        "a quarter turn (comma and period jump between overlaps while those are shown)",
    ),
    edit(
        Cmd::TurnRight,
        "Turn the picture right",
        Picture,
        Some(Chord::plain(".")),
        "a quarter turn",
    ),
    edit(
        Cmd::FlipAlong,
        "Flip the picture along the face",
        Picture,
        None,
        "turns the picture the other way round along the longest edge",
    ),
    edit(
        Cmd::FlipAcross,
        "Flip the picture across the face",
        Picture,
        None,
        "turns the picture the other way round across the face",
    ),
    edit(
        Cmd::MirrorAcross,
        "Mirror the picture across when it repeats",
        Picture,
        None,
        "each repeated copy flipped sideways against its neighbour (a switch: again puts it off)",
    ),
    edit(
        Cmd::MirrorUpDown,
        "Mirror the picture up and down when it repeats",
        Picture,
        None,
        "each repeated copy flipped up and down against its neighbour (a switch: again puts it off)",
    ),
    edit(
        Cmd::RepeatTwice,
        "Repeat the picture twice as often",
        Picture,
        Some(Chord::ctrl(".")),
        "twice as many copies of the picture on the face",
    ),
    edit(
        Cmd::RepeatHalf,
        "Repeat the picture half as often",
        Picture,
        Some(Chord::ctrl(",")),
        "half as many copies of the picture on the face",
    ),
    edit(
        Cmd::ShiftLeft,
        "Shift the picture's window left",
        Picture,
        Some(Chord::ctrl("Left")),
        "moves the picture's window a share of its width",
    ),
    edit(
        Cmd::ShiftRight,
        "Shift the picture's window right",
        Picture,
        Some(Chord::ctrl("Right")),
        "moves the picture's window a share of its width",
    ),
    edit(
        Cmd::ShiftUp,
        "Shift the picture's window up",
        Picture,
        Some(Chord::ctrl("Up")),
        "moves the picture's window a share of its height",
    ),
    edit(
        Cmd::ShiftDown,
        "Shift the picture's window down",
        Picture,
        Some(Chord::ctrl("Down")),
        "moves the picture's window a share of its height",
    ),
    edit(
        Cmd::Darken,
        "Light -",
        Light,
        Some(Chord::plain("[")),
        "darkens the picked corners by the step",
    ),
    edit(
        Cmd::Lighten,
        "Light +",
        Light,
        Some(Chord::plain("]")),
        "lightens the picked corners by the step",
    ),
    info(
        Cmd::Wireframe,
        "Wireframe",
        View,
        Some(Chord::plain("Z")),
        "the wireframe round the camera",
    ),
    info(
        Cmd::Gaps,
        "Gaps in red",
        View,
        Some(Chord::plain("V")),
        "edges no other face covers, in red",
    ),
    info(
        Cmd::Overlaps,
        "Overlaps in magenta",
        View,
        Some(Chord::plain("B")),
        "faces lying on each other, in magenta",
    ),
    info(
        Cmd::WorkLight,
        "Work light",
        View,
        Some(Chord::alt("L")),
        "the view lit brighter and its fog thinned (the stage's own light is kept)",
    ),
    info(
        Cmd::WholeStage,
        "The whole stage",
        View,
        Some(Chord::plain("M")),
        "every face at once from above (editing waits for the camera)",
    ),
    info(
        Cmd::MapWindow,
        "Map window",
        View,
        Some(Chord::shift("M")),
        "a small map of the stage in a window",
    ),
    edit(
        Cmd::FrameFace,
        "Frame the picked face",
        Camera,
        Some(Chord::plain("F")),
        "the camera in front of the picked face",
    ),
    info(
        Cmd::ShowProblem,
        "Show the problem",
        Camera,
        Some(Chord::shift("P")),
        "the camera at the place a refused road line is at fault",
    ),
    info(
        Cmd::NextPlace,
        "Next place",
        Camera,
        Some(Chord::plain("PageDown")),
        "the camera at the next place the open mod mode lists (the next join of a connected course)",
    ),
    info(
        Cmd::PreviousPlace,
        "Previous place",
        Camera,
        Some(Chord::plain("PageUp")),
        "the camera at the place before in the open mod mode's list",
    ),
    info(
        Cmd::BehindCar,
        "Camera behind the car",
        Camera,
        Some(Chord::plain("C")),
        "puts the camera behind the car",
    ),
    info(
        Cmd::PlaceCar,
        "Place the car",
        Camera,
        Some(Chord::plain("P")),
        "click the ground or the road to put the car there; P or Escape leaves",
    ),
    info(
        Cmd::FasterFlying,
        "Fly faster",
        Camera,
        Some(Chord::plain("Keypad +")),
        "the next flying speed",
    ),
    info(
        Cmd::SlowerFlying,
        "Fly slower",
        Camera,
        Some(Chord::plain("Keypad -")),
        "the previous flying speed",
    ),
    info(
        Cmd::PointBox,
        "Numbers of the chosen road point",
        Camera,
        Some(Chord::plain("F2")),
        "the cursor in the first field of the box beside the chosen road point (Lines tool)",
    ),
    info(
        Cmd::ItemPanel,
        "Item panel",
        Windows,
        Some(Chord::plain("N")),
        "shows or hides the Item panel",
    ),
    info(
        Cmd::Shelf,
        "Tool shelf",
        Windows,
        Some(Chord::plain("T")),
        "shows or hides the tool shelf",
    ),
    info(
        Cmd::Browser,
        "Textures window",
        Windows,
        Some(Chord::plain("K")),
        "shows or hides the textures window",
    ),
    info(
        Cmd::Rallies,
        "Rallies window",
        Windows,
        None,
        "shows or hides the window that makes the mod's rallies (the stages of each, in order)",
    ),
    info(
        Cmd::StageDetails,
        "Stage details window",
        Windows,
        None,
        "shows or hides the window with the stage's page, times and classes",
    ),
    info(
        Cmd::SectionsWindow,
        "Sections window",
        Windows,
        None,
        "shows or hides the window with the stage's look along its route (light, fog, weather, sky)",
    ),
    info(
        Cmd::OutlinerWindow,
        "Outliner",
        Windows,
        None,
        "shows or hides the outliner (F4): everything made, by group",
    ),
    info(
        Cmd::MessagesWindow,
        "Messages window",
        Windows,
        None,
        "shows or hides the window with the editor's last messages and refusals",
    ),
    info(
        Cmd::JunctionsWindow,
        "Junctions row",
        Windows,
        None,
        "opens or folds the row of the Item panel's Point tab that places a T, a fork, a crossroads or a square corner on the chosen road point",
    ),
    info(
        Cmd::NewStageWindow,
        "New stage window",
        Windows,
        None,
        "shows or hides the window that makes a new stage of a mod from the stage open",
    ),
    info(
        Cmd::MakeMap,
        "Make the stage's map",
        File,
        None,
        "draws the stage from above as the game's maps are drawn and shows it (the stage must be saved to write it)",
    ),
    info(
        Cmd::ApplyLine,
        "Apply the line",
        Tools,
        None,
        "builds the line being edited (the Lines tool; Enter does it in the view)",
    ),
    info(
        Cmd::StartRoad,
        "Next line is the road",
        Tools,
        None,
        "the Lines tool is up and the next click starts a new road, wherever it lands",
    ),
    info(
        Cmd::StartWalls,
        "Next line is a wall",
        Tools,
        None,
        "the Lines tool is up and the next click starts a new wall line, wherever it lands",
    ),
    info(
        Cmd::StartPoles,
        "Next line is poles",
        Tools,
        None,
        "the Lines tool is up and the next click starts a new row of poles, wherever it lands",
    ),
    info(
        Cmd::StartStream,
        "Next line is a stream",
        Tools,
        None,
        "the Lines tool is up and the next click starts a new stream line (a channel cut into the ground and laid with water), wherever it lands",
    ),
    info(
        Cmd::BiggerInterface,
        "Bigger interface",
        Interface,
        Some(Chord::ctrl("=")),
        "the editor's text and windows one step bigger (Ctrl+keypad + too)",
    ),
    info(
        Cmd::SmallerInterface,
        "Smaller interface",
        Interface,
        Some(Chord::ctrl("-")),
        "the editor's text and windows one step smaller (Ctrl+keypad - too)",
    ),
    info(
        Cmd::ResetInterface,
        "Interface at its usual size",
        Interface,
        Some(Chord::ctrl("0")),
        "puts the interface scale back",
    ),
    info(
        Cmd::TestDrive,
        "Test drive",
        File,
        Some(Chord::plain("F9")),
        "saves, then races the stage as a time trial from the checkpoint nearest the camera (the start line when the camera is away from the road); Esc comes back to the editor",
    ),
    info(
        Cmd::NextSteps,
        "Next-step strip",
        Windows,
        None,
        "shows or hides the strip along the top of the view: road, details, map, rally, mod on, test drive",
    ),
    info(
        Cmd::ResetWindows,
        "Reset the windows",
        Windows,
        None,
        "puts every window back at its first place and size (none covers another), as on a first run",
    ),
    info(
        Cmd::ObjectsWindow,
        "Objects window",
        Windows,
        None,
        "shows or hides the window of objects to put down (a filter and groups: this stage's, trees, buildings, signs, people)",
    ),
    info(
        Cmd::PaceNotesWindow,
        "Pace notes window",
        Windows,
        None,
        "shows or hides the window of the co-driver's calls of a mod's stage (place, words, sign, grade)",
    ),
    edit(
        Cmd::AddPaceNote,
        "Add a pace note here",
        Edit,
        None,
        "adds an auto corner call at the route's checkpoint nearest the camera, in the Pace notes window's direction",
    ),
    info(
        Cmd::PlayPaceNote,
        "Play the pace note",
        Windows,
        None,
        "says the selected pace note's call with the co-driver's recordings, as the race says it",
    ),
    edit(
        Cmd::PointSplit,
        "Split here",
        Edit,
        None,
        "a timed place of the stage at the chosen point of the main road (again: none there); the Point tab's \"Split here\"",
    ),
    edit(
        Cmd::PointStartLine,
        "Start line here",
        Edit,
        None,
        "the main road's start line at the chosen point (a road whose ends are at its points; again: back to the run-up's length)",
    ),
    edit(
        Cmd::PointFinishLine,
        "Finish line here",
        Edit,
        None,
        "the main road's finish line at the chosen point (a road whose ends are at its points; again: back to the run-out's length)",
    ),
    edit(
        Cmd::JunctionTLeft,
        "T junction, left",
        Edit,
        None,
        "a T on the chosen road point, its side road leaving on the left as you drive from point 1 (the Junctions row)",
    ),
    edit(
        Cmd::JunctionTRight,
        "T junction, right",
        Edit,
        None,
        "a T on the chosen road point, its side road leaving on the right as you drive from point 1 (the Junctions row)",
    ),
    edit(
        Cmd::JunctionForkLeft,
        "Fork, left",
        Edit,
        None,
        "a fork on the chosen road point, its side road peeling off on the left (the Junctions row)",
    ),
    edit(
        Cmd::JunctionForkRight,
        "Fork, right",
        Edit,
        None,
        "a fork on the chosen road point, its side road peeling off on the right (the Junctions row)",
    ),
    edit(
        Cmd::JunctionCrossroads,
        "Crossroads",
        Edit,
        None,
        "a crossroads on the chosen road point: side roads on both sides (the Junctions row)",
    ),
    edit(
        Cmd::JunctionSquareLeft,
        "Square corner, left",
        Edit,
        None,
        "a square corner on the chosen road point, the road turning left there (the Junctions row)",
    ),
    edit(
        Cmd::JunctionSquareRight,
        "Square corner, right",
        Edit,
        None,
        "a square corner on the chosen road point, the road turning right there (the Junctions row)",
    ),
    edit(
        Cmd::SideRoadHere,
        "Start a side road here",
        Edit,
        None,
        "a new secondary road starting at the chosen road point, its first point attached to it: click the ground for its next points",
    ),
    edit(
        Cmd::SectionHere,
        "Start a section here",
        Edit,
        None,
        "a section of the road starting at the chosen point, as the road is there (its Section tab sets its looks)",
    ),
    edit(
        Cmd::BendRadius,
        "Bend radius of the point",
        Edit,
        None,
        "opens the chosen road point's box with the cursor in its bend radius",
    ),
    edit(
        Cmd::DeletePoints,
        "Delete the point",
        Edit,
        None,
        "deletes the chosen points of the line (Del does too; Apply builds the line again)",
    ),
    edit(
        Cmd::TakeLineAway,
        "Delete the line",
        Edit,
        None,
        "deletes the line being edited, with what it made (faces edited by hand stay)",
    ),
    edit(
        Cmd::SelectWholeLine,
        "Select the whole line",
        Edit,
        None,
        "chooses every point of the line being edited (to grab or delete them together)",
    ),
    edit(
        Cmd::WallAlongRoad,
        "Wall along this road",
        Edit,
        None,
        "a new wall line tied to the road line being edited, along the whole road on the side clicked (Apply builds it)",
    ),
    edit(
        Cmd::TieStartHere,
        "Start the line here",
        Edit,
        None,
        "the tied line being edited starts where its road was clicked (right-click the line or its road)",
    ),
    edit(
        Cmd::TieEndHere,
        "End the line here",
        Edit,
        None,
        "the tied line being edited ends where its road was clicked (right-click the line or its road)",
    ),
];

/// The commands the right-click menu lists on the selection, in order.
pub const MENU: [Cmd; 10] = [
    Cmd::TakeAway,
    Cmd::Hide,
    Cmd::CopyPicture,
    Cmd::Collapse,
    Cmd::LayFromAbove,
    Cmd::Darken,
    Cmd::Lighten,
    Cmd::WallLineFromFaces,
    Cmd::FrameFace,
    Cmd::SelectNone,
];

impl Cmd {
    /// Every command, in the table's order.
    pub fn all() -> impl Iterator<Item = Cmd> {
        TABLE.iter().map(|i| i.cmd)
    }

    pub const fn info(self) -> &'static Info {
        &TABLE[self as usize]
    }

    pub const fn label(self) -> &'static str {
        self.info().label
    }

    /// The command's name in files (the favourites of the interface settings): the variant's own
    /// name, so a variant is never renamed (`the_saved_names_stay` holds a few).
    pub fn saved_name(self) -> String {
        format!("{self:?}")
    }

    /// The command a saved name names.
    pub fn by_saved_name(name: &str) -> Option<Cmd> {
        Cmd::all().find(|cmd| cmd.saved_name() == name)
    }

    /// The key's name, or empty.
    pub fn key_name(self) -> String {
        self.info().chord.map(|c| c.name()).unwrap_or_default()
    }

    /// The label with the key after it: `Hide (H)`.
    pub fn label_with_key(self) -> String {
        match self.info().chord {
            Some(chord) => format!("{} ({})", self.label(), chord.name()),
            None => self.label().to_owned(),
        }
    }
}

/// What is wrong with the table, one line each (empty when it is sound): a key two commands have, a
/// label twice, a command in the wrong place, an empty text, the palette's own key taken.
pub fn problems() -> Vec<String> {
    let mut found = Vec::new();
    for (n, entry) in TABLE.iter().enumerate() {
        if entry.cmd as usize != n {
            found.push(format!("{:?} is at place {n} of the table", entry.cmd));
        }
        if entry.label.is_empty() || entry.help.is_empty() {
            found.push(format!("{:?} has no label or no help", entry.cmd));
        }
        if let Some(chord) = entry.chord {
            if chord.key.is_empty() {
                found.push(format!("{:?} has an empty key", entry.cmd));
            }
            if chord == PALETTE_KEY {
                found.push(format!("{:?} has the palette's key", entry.cmd));
            }
        }
        for later in &TABLE[n + 1..] {
            if entry.chord.is_some() && entry.chord == later.chord {
                found.push(format!(
                    "{:?} and {:?} both have {}",
                    entry.cmd,
                    later.cmd,
                    entry.chord.map(|c| c.name()).unwrap_or_default()
                ));
            }
            if entry.label.eq_ignore_ascii_case(later.label) {
                found.push(format!(
                    "{:?} and {:?} are both {:?}",
                    entry.cmd, later.cmd, entry.label
                ));
            }
        }
    }
    for (n, cmd) in MENU.iter().enumerate() {
        if MENU[n + 1..].contains(cmd) {
            found.push(format!("{cmd:?} is in the menu twice"));
        }
    }
    found
}

/// How well `query` matches an entry of the palette, `None` when it does not. Every word of the query
/// must match the label or the group's name (case does not count): a word that begins the label
/// or one of its words counts most, a word inside a word less, letters in order with gaps least.
pub fn rank(query: &str, label: &str, group: &str) -> Option<u32> {
    const LABEL_START: u32 = 400;
    const WORD_START: u32 = 300;
    const INSIDE: u32 = 200;
    const SCATTERED: u32 = 100;
    const GROUP_ONLY: u32 = 50;
    let label = label.to_lowercase();
    let group = group.to_lowercase();
    let mut total = 0;
    for word in query.split_whitespace() {
        let word = word.to_lowercase();
        total += if label.starts_with(&word) {
            LABEL_START
        } else if label
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.starts_with(&word))
        {
            WORD_START
        } else if label.contains(&word) {
            INSIDE
        } else if let Some(gaps) = scatter(&label, &word) {
            SCATTERED.saturating_sub(gaps.min(SCATTERED))
        } else if group.contains(&word) {
            GROUP_ONLY
        } else {
            return None;
        };
    }
    Some(total)
}

/// The letters of `word` found in order in `text`: how many letters lie between them, or `None`.
fn scatter(text: &str, word: &str) -> Option<u32> {
    let mut rest = text.chars();
    let mut gaps = 0;
    for letter in word.chars() {
        let mut skipped = 0;
        loop {
            match rest.next() {
                Some(c) if c == letter => break,
                Some(_) => skipped += 1,
                None => return None,
            }
        }
        gaps += skipped;
    }
    // The letters before the first one do not count.
    Some(gaps)
}

/// One line of the palette, as it is ranked.
#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    pub label: &'a str,
    pub group: &'a str,
    /// Whether it can be run now: ties go to the ones that can.
    pub enabled: bool,
}

/// The indexes of the candidates that match `query`, best first (the ones that can be run first
/// among equals, then the order they came in). With nothing typed: all, in order.
pub fn filter(query: &str, candidates: &[Candidate<'_>]) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..candidates.len()).collect();
    }
    let mut ranked: Vec<(usize, u32)> = candidates
        .iter()
        .enumerate()
        .filter_map(|(n, c)| rank(query, c.label, c.group).map(|score| (n, score)))
        .collect();
    ranked.sort_by_key(|&(n, score)| (std::cmp::Reverse(score), !candidates[n].enabled, n));
    ranked.into_iter().map(|(n, _)| n).collect()
}

/// The place a selection moves to with the arrow keys of the palette's list: the next (`step` 1) or
/// previous (-1) of `count` lines, wrapping round.
pub fn step_choice(current: usize, step: i32, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    (current as i64 + i64::from(step)).rem_euclid(count as i64) as usize
}

/// A key a menu of the view takes (the right-click menu, the merge menu, a mod's popup).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    /// Right or Enter: the highlighted line is run (or its submenu opened).
    Open,
    /// Left: back to the menu this one was opened from, or closed.
    Back,
    /// Escape: closed.
    Close,
}

/// What a key does to a menu of `count` lines whose highlighted line is `chosen` (`None`: none
/// yet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuMove {
    /// The highlight is on this line now.
    Choose(usize),
    /// This line is run.
    Run(usize),
    Back,
    Close,
    /// Nothing happens (Enter with no line highlighted, or an empty menu).
    Stay,
}

/// The menus' keyboard rule: Up and Down move the highlight round the lines (the first press from
/// none goes to the first or the last), Right and Enter run the highlighted one, Left goes back and
/// Escape closes.
pub fn menu_key(chosen: Option<usize>, count: usize, key: MenuKey) -> MenuMove {
    match key {
        MenuKey::Up | MenuKey::Down if count == 0 => MenuMove::Stay,
        MenuKey::Up => MenuMove::Choose(chosen.map_or(count - 1, |at| step_choice(at, -1, count))),
        MenuKey::Down => MenuMove::Choose(chosen.map_or(0, |at| step_choice(at, 1, count))),
        MenuKey::Open => match chosen {
            Some(at) if at < count => MenuMove::Run(at),
            _ => MenuMove::Stay,
        },
        MenuKey::Back => MenuMove::Back,
        MenuKey::Close => MenuMove::Close,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_keys_move_round_and_run() {
        assert_eq!(menu_key(None, 3, MenuKey::Down), MenuMove::Choose(0));
        assert_eq!(menu_key(None, 3, MenuKey::Up), MenuMove::Choose(2));
        assert_eq!(menu_key(Some(2), 3, MenuKey::Down), MenuMove::Choose(0));
        assert_eq!(menu_key(Some(0), 3, MenuKey::Up), MenuMove::Choose(2));
        assert_eq!(menu_key(Some(1), 3, MenuKey::Open), MenuMove::Run(1));
        assert_eq!(menu_key(None, 3, MenuKey::Open), MenuMove::Stay);
        assert_eq!(menu_key(Some(5), 3, MenuKey::Open), MenuMove::Stay);
        assert_eq!(menu_key(None, 0, MenuKey::Down), MenuMove::Stay);
        assert_eq!(menu_key(Some(1), 3, MenuKey::Back), MenuMove::Back);
        assert_eq!(menu_key(Some(1), 3, MenuKey::Close), MenuMove::Close);
    }

    #[test]
    fn the_saved_names_stay() {
        // The favourites of the settings files name these: a rename would lose them.
        assert_eq!(Cmd::Grab.saved_name(), "Grab");
        assert_eq!(Cmd::Collapse.saved_name(), "Collapse");
        assert_eq!(Cmd::MergeCorners.saved_name(), "MergeCorners");
        for cmd in Cmd::all() {
            assert_eq!(Cmd::by_saved_name(&cmd.saved_name()), Some(cmd));
        }
        assert_eq!(Cmd::by_saved_name("grab"), None);
    }

    #[test]
    fn the_table_is_sound() {
        assert_eq!(problems(), Vec::<String>::new());
        assert_eq!(TABLE.len(), COUNT);
    }

    #[test]
    fn every_command_is_found_by_its_label() {
        for cmd in Cmd::all() {
            let info = cmd.info();
            assert_eq!(info.cmd, cmd);
            assert!(rank(info.label, info.label, info.group.name()).is_some());
        }
    }

    #[test]
    fn a_duplicated_key_is_reported() {
        let mut table = TABLE;
        table[Cmd::Hide as usize].chord = table[Cmd::Save as usize].chord;
        // The check reads `TABLE`, so the same rule is shown on a copy.
        let twice = table
            .iter()
            .enumerate()
            .any(|(n, a)| a.chord.is_some() && table[n + 1..].iter().any(|b| b.chord == a.chord));
        assert!(twice);
    }

    #[test]
    fn the_keys_read_as_they_are_written() {
        assert_eq!(Cmd::MergePairs.key_name(), "Ctrl+Shift+J");
        assert_eq!(Cmd::ShowHidden.key_name(), "Alt+H");
        assert_eq!(Cmd::Collapse.key_name(), "");
        assert_eq!(Cmd::Hide.label_with_key(), "Hide (H)");
        assert_eq!(Cmd::Collapse.label_with_key(), "Collapse the faces");
        assert_eq!(PALETTE_KEY.name(), "Ctrl+Space");
    }

    #[test]
    fn the_menu_has_the_wanted_commands() {
        for wanted in [
            Cmd::TakeAway,
            Cmd::Hide,
            Cmd::CopyPicture,
            Cmd::LayFromAbove,
            Cmd::Darken,
            Cmd::Lighten,
            Cmd::WallLineFromFaces,
            Cmd::FrameFace,
        ] {
            assert!(MENU.contains(&wanted), "{wanted:?}");
        }
    }

    #[test]
    fn the_keys_the_mods_may_not_take_are_the_tables() {
        use rc2k_program::editor::keys::{CTRL as K_CTRL, Key, KeyCode, reserved_by};
        // A single letter or digit of the table, no modifier but Shift: the editor keeps it from
        // mods, except the letters it gives to a mode that has a command on them.
        let mode_may_have = b"PJ";
        for entry in TABLE {
            let Some(chord) = entry.chord else { continue };
            let bytes = chord.key.as_bytes();
            let [letter] = *bytes else { continue };
            if !(letter.is_ascii_uppercase() || letter.is_ascii_digit()) {
                continue;
            }
            let mut modifiers = 0;
            if chord.modifiers & CTRL != 0 {
                modifiers |= K_CTRL;
            }
            let reserved = reserved_by(&Key::with(KeyCode::Char(letter), modifiers)).is_some();
            let allowed = mode_may_have.contains(&letter) || chord.modifiers & ALT != 0;
            assert!(
                reserved || allowed,
                "{:?} ({}) can be taken by a mod",
                entry.cmd,
                chord.name()
            );
        }
    }

    fn lines<'a>(labels: &'a [&'a str]) -> Vec<Candidate<'a>> {
        labels
            .iter()
            .map(|label| Candidate {
                label,
                group: "Lines",
                enabled: true,
            })
            .collect()
    }

    #[test]
    fn typing_filters_and_ranks() {
        let all = lines(&[
            "Save",
            "Mirror the picture along",
            "Turn the picture left",
            "Merge corners",
            "Camera behind the car",
        ]);
        assert_eq!(filter("mirr", &all), vec![1]);
        // A label's start before a word's start before the inside of a word.
        assert_eq!(filter("me", &all), vec![3, 4, 1]);
        assert_eq!(filter("tur", &all), vec![2, 1]);
        assert_eq!(filter("PIC", &all), vec![1, 2]);
        assert_eq!(filter("sv", &all), vec![0]);
        assert!(filter("zzz", &all).is_empty());
        assert_eq!(filter("", &all), vec![0, 1, 2, 3, 4]);
        assert_eq!(filter("turn left", &all), vec![2]);
    }

    #[test]
    fn a_command_that_can_run_comes_before_an_equal_that_cannot() {
        let mut all = lines(&["Hide faces", "Hide corners"]);
        all[0].enabled = false;
        assert_eq!(filter("hide", &all), vec![1, 0]);
    }

    #[test]
    fn the_group_is_matched_when_the_label_is_not() {
        let all = lines(&["Light -"]);
        assert_eq!(filter("lines", &all), vec![0]);
    }

    #[test]
    fn the_list_wraps() {
        assert_eq!(step_choice(0, -1, 3), 2);
        assert_eq!(step_choice(2, 1, 3), 0);
        assert_eq!(step_choice(1, 1, 3), 2);
        assert_eq!(step_choice(5, 1, 0), 0);
    }
}
