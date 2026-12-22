//! What each editor event's handler is given: the input records of the
//! [`EditorMode`](crate::handlers::EditorMode) functions.
//!
//! A record holds what the event is about (which tool, which command, which widget). The rest of
//! what a handler needs (the faces, the selection, the camera, the document's entries) it asks
//! for with [`guest::editor_query`](crate::guest::editor_query).
//!
//! Places on the course are in **course units**: x, y (up) and z, 65 536 to a metre. Faces and
//! points are named by their numbers in the course as the editor has it now. Entries of a document
//! are named by their ids, the numbers the game gives them in the session.

use super::keys::{ALT, CTRL, SHIFT};
use super::overlay3::OverlayIn;
use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::page::PageValue;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// Every modifier bit a click or a command may carry: [`SHIFT`], [`CTRL`] and [`ALT`].
pub const MODIFIERS: u8 = SHIFT | CTRL | ALT;

/// What [`EditorMode::open`](crate::handlers::EditorMode::open) is given: the mode has opened,
/// once, after its documents were read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct OpenIn {
    /// The mode's id ([`ModeSpec::id`](super::mode::ModeSpec::id)).
    pub mode: String,
    /// The target's key: 1 to [`MAX_EDITOR_TARGET_BYTES`](crate::limits::MAX_EDITOR_TARGET_BYTES)
    /// of `a-z 0-9 _ -`, what the documents' file names are made with. On a course a builder
    /// makes, the target the mode was opened on; on a stage of the mod's own, the stage's name in
    /// lower case.
    pub target: String,
    /// How many faces the course has.
    pub faces: u32,
}

/// A click with a mode's tool: what it met on the course, as far as the tool's
/// [`PickMode`](super::mode::PickMode) says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ClickIn {
    /// The face under the cursor, for [`PickMode::Face`](super::mode::PickMode::Face) and
    /// [`PickMode::CornerPlace`](super::mode::PickMode::CornerPlace). `None` when the click met
    /// no face, or the tool picks no face. Faces hidden in the editor are not picked.
    pub face: Option<u32>,
    /// A place in course units: the point the click met ([`PickMode::Face`](super::mode::PickMode::Face),
    /// [`PickMode::GroundPoint`](super::mode::PickMode::GroundPoint)), or the place of the face's
    /// corner nearest the click ([`PickMode::CornerPlace`](super::mode::PickMode::CornerPlace)).
    /// `None` when the click met nothing, or the tool picks nothing.
    pub place: Option<[i32; 3]>,
    /// Where the click was on the game's screen, in its pixels: what
    /// [`EditorQuery::Pick`](super::query::EditorQuery::Pick) takes.
    pub screen: [i32; 2],
    /// The modifiers held: [`SHIFT`], [`CTRL`] and [`ALT`] bits.
    pub modifiers: u8,
}

/// What happened with a mode's tool.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ToolEvent {
    /// The player took the tool in hand (its key, or its button on the shelf).
    Activate,
    /// The player put the tool away: took another tool, pressed Escape, or closed the mode.
    Deactivate,
    /// The player clicked on the course with the tool.
    Click(ClickIn),
    /// The player pressed Enter with the tool in hand.
    Confirm,
    /// The player pressed Escape with the tool in hand. [`ToolEvent::Deactivate`] follows.
    Cancel,
}

/// What [`EditorMode::tool`](crate::handlers::EditorMode::tool) is given.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ToolIn {
    /// The tool's id ([`ToolSpec::id`](super::mode::ToolSpec::id)).
    pub tool: String,
    /// What happened with it.
    pub event: ToolEvent,
}

/// What [`EditorMode::command`](crate::handlers::EditorMode::command) is given: the player ran a
/// command of the mode, and what it needs selected was selected
/// ([`SelectionRule`](super::mode::SelectionRule)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CommandIn {
    /// The command's id ([`CommandSpec::id`](super::mode::CommandSpec::id)).
    pub command: String,
    /// The modifiers held: [`SHIFT`], [`CTRL`] and [`ALT`] bits.
    pub modifiers: u8,
    /// The entries chosen in the editor's list of the document's entries, by id; may be empty.
    pub entries: Vec<u32>,
}

/// What [`EditorMode::menu_pick`](crate::handlers::EditorMode::menu_pick) is given: the player
/// picked an item of the popup menu a command's answer showed
/// ([`Op::Popup`](super::ops::Op::Popup)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct MenuPickIn {
    /// The id of the command whose answer showed the menu.
    pub command: String,
    /// The token of the item picked ([`PopupItem::token`](super::ops::PopupItem::token)).
    pub token: u32,
    /// The entries chosen in the editor's list of the document's entries, by id; may be empty.
    pub entries: Vec<u32>,
}

/// What [`EditorMode::panel`](crate::handlers::EditorMode::panel) is given: the editor shows a
/// panel section of the mode and asks for its widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PanelIn {
    /// The section's id ([`PanelSpec::id`](super::mode::PanelSpec::id)).
    pub section: String,
    /// The document's revision: a number that changes with each change of the document (an
    /// undo too). [`Header::document_revision`](super::query::Header::document_revision) of a
    /// query's answer is the same number.
    pub document_revision: u32,
    /// The selection's revision: a number that changes with each change of the faces and corner
    /// places picked.
    pub selection_revision: u32,
    /// The entries chosen in the editor's list of the document's entries, by id; may be empty.
    pub entries: Vec<u32>,
}

/// What [`EditorMode::panel_event`](crate::handlers::EditorMode::panel_event) is given: the player
/// used a widget of a panel section of the mode. The section is asked for again after the call.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PanelEventIn {
    /// The section's id ([`PanelSpec::id`](super::mode::PanelSpec::id)).
    pub section: String,
    /// The token of the widget the page gave it.
    pub token: u32,
    /// The widget's new value.
    pub value: PageValue,
}

/// An edit the player made with one of the editor's own tools, which the mode takes over
/// ([`HostEdits`](super::mode::HostEdits)): what [`TranslateIn`] holds. The mode answers it
/// with the entries that make it. The bit of [`HostEdits`](super::mode::HostEdits) each edit
/// comes under is named on it.
///
/// "The picked corners" are the corner places picked in the editor when the edit was made; ask
/// for them with [`EditorQuery::Selection`](super::query::EditorQuery::Selection).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum HostEditIn {
    /// [`TEXTURE`](super::mode::HostEdits::TEXTURE): a texture of the course's table put on the
    /// faces.
    Texture {
        /// The texture's place in the course's table. It may change when the course is built
        /// again: keep `kind`.
        texture: u16,
        /// The texture's kind: its number in the game's table of textures, which does not change.
        kind: u32,
        /// The faces, by number.
        faces: Vec<u32>,
    },
    /// [`SWITCHES`](super::mode::HostEdits::SWITCHES): switch bits of the faces put on and taken
    /// off (solid wall, no driving, wet surface).
    Switches {
        /// The bits put on.
        set: u16,
        /// The bits taken off. A bit in both is put on.
        clear: u16,
        /// The faces, by number.
        faces: Vec<u32>,
    },
    /// [`OVER`](super::mode::HostEdits::OVER): a texture of the course's table put on the picture
    /// over the faces' own.
    OverTexture {
        /// The texture's place in the course's table, as [`HostEditIn::Texture`]'s.
        texture: u16,
        /// The texture's kind, as [`HostEditIn::Texture`]'s.
        kind: u32,
        /// The faces, by number.
        faces: Vec<u32>,
    },
    /// [`OVER`](super::mode::HostEdits::OVER): the picture over the faces' own taken away, with
    /// its opacity.
    OverRemove {
        /// The faces, by number.
        faces: Vec<u32>,
    },
    /// [`OVER`](super::mode::HostEdits::OVER): the opacity of the picture over the faces' own set
    /// at the picked corners, 0 (clear) to 255 (full).
    OverOpacity(u8),
    /// [`OVER`](super::mode::HostEdits::OVER): the opacity of the picture over the faces' own
    /// faded along the picked corners, clear at the first picked and full at the last
    /// ([`fade::along`](super::fade::along) works the opacities out).
    OverFade,
    /// [`OVER`](super::mode::HostEdits::OVER): the opacity of the picture over the faces' own at
    /// their corners, one for each of a face's four corners in the face's order: an opacity taken
    /// from another face and given to these.
    OverCorners {
        /// The opacities, 0 (clear) to 255 (full), for the corners 0 to 3.
        opacity: [u8; 4],
        /// The faces, by number.
        faces: Vec<u32>,
    },
    /// [`LOOKS`](super::mode::HostEdits::LOOKS): faces each given a whole look, as one step (the
    /// Face tool's Light shaft).
    Looks {
        /// The faces and their looks, at most [`MOST_LOOKED`].
        faces: Vec<LookedFace>,
    },
    /// [`LIGHT`](super::mode::HostEdits::LIGHT): the light of the picked corners set, 0 (dark) to
    /// 255 (full).
    LightTo(u8),
    /// [`LIGHT`](super::mode::HostEdits::LIGHT): the light of the picked corners stepped up (a
    /// positive step) or down (a negative one), on the same 0 to 255 scale.
    LightStep(i16),
    /// [`LIGHT`](super::mode::HostEdits::LIGHT): the faces' corners given these lights, one for
    /// each of a face's four corners in the face's order: a light taken from another face and
    /// given to these.
    LightCorners {
        /// The lights, 0 (dark) to 255 (full), for the corners 0 to 3.
        lights: [u8; 4],
        /// The faces, by number.
        faces: Vec<u32>,
    },
    /// [`LAMP`](super::mode::HostEdits::LAMP): the lamp light of the picked corners set, 0 (none:
    /// a face left with none at any corner is not lamp lit) to 255 (full): how much of the
    /// stage's lamps' light is added to the corners' own at night.
    LampTo(u8),
    /// [`HIDE`](super::mode::HostEdits::HIDE): the faces taken away from the course (Del): not
    /// drawn and not driven on.
    Hide {
        /// The faces, by number.
        faces: Vec<u32>,
    },
    /// [`MOVE_CORNERS`](super::mode::HostEdits::MOVE_CORNERS): the picked corner places merged
    /// into one (Ctrl+J).
    Merge {
        /// Where they meet, as the player chose: 0 at the place picked first, 1 at the one picked
        /// last, 2 at their middle.
        place: u8,
    },
    /// [`MOVE_CORNERS`](super::mode::HostEdits::MOVE_CORNERS): the picked corner places, two rows
    /// of them, merged in pairs along the rows (the pairs are
    /// [`pairing::pair_rows`](crate::pairing::pair_rows)'s); the faces left with no area are
    /// taken away.
    MergePairs {
        /// Where each pair meets: 0 at the row picked first, 1 at the other row, 2 at their
        /// middle.
        place: u8,
    },
    /// [`MOVE_CORNERS`](super::mode::HostEdits::MOVE_CORNERS): a strip of faces collapsed along
    /// its shorter edges (the edges are [`pairing::strip_rungs`](crate::pairing::strip_rungs)'s);
    /// the faces left with no area are taken away.
    Collapse {
        /// Where each short edge's two ends meet: 0 at the top end, 1 at the bottom, 2 at the
        /// middle.
        place: u8,
        /// The strip's faces, by number.
        faces: Vec<u32>,
    },
    /// [`MOVE_CORNERS`](super::mode::HostEdits::MOVE_CORNERS): the picked corner places moved by
    /// `by`, in course units (x, y up, z).
    Move {
        /// How far, in course units.
        by: [i32; 3],
    },
    /// [`CUT`](super::mode::HostEdits::CUT): the faces cut in two along the plane of the line the
    /// knife drew (the plane through `at` square to `across`; [`knife`](crate::knife) works out
    /// the pieces, and the faces beside them that share an edge the cut crosses get the new corner
    /// on it too).
    Cut {
        /// A place on the plane, in course units (x, y up, z).
        at: [i32; 3],
        /// A direction square to the plane, as a vector of length [`CUT_ACROSS`].
        across: [i32; 3],
        /// The faces cut, by number.
        faces: Vec<u32>,
        /// Each face cut as its two triangles, its look kept exactly; else into the simplest pieces
        /// where its look stays ([`knife::Face::simplest`](crate::knife::Face::simplest)).
        exact_look: bool,
    },
    /// [`SPLIT`](super::mode::HostEdits::SPLIT): the faces split off the faces they share corners
    /// with ([`face_copy::split_points`](crate::face_copy::split_points)): each corner they share
    /// with a face that is not one of them becomes a point of their own.
    Split {
        /// The faces, by number.
        faces: Vec<u32>,
    },
    /// [`ADD_FACES`](super::mode::HostEdits::ADD_FACES): what one of the editor's tools that lay
    /// faces made (New face, New wall, the line tools), all as one step of undo: faces laid, faces
    /// of the course taken away (the ground a fence cuts), objects put (the poles of a line) and
    /// switches changed on faces of the course (the ground made solid beside a wall). A step of
    /// more than [`MOST_LAID`] faces (or objects, or changes) is told in several calls, one after
    /// the other, which the game joins into one step.
    Laid {
        /// The faces laid, at most [`MOST_LAID`].
        faces: Vec<LaidFace>,
        /// The switches changed on faces of the course, at most [`MOST_LAID`].
        switches: Vec<SwitchChange>,
        /// The faces of the course taken away, by number, at most [`MOST_LAID`].
        hides: Vec<u32>,
        /// The objects put, at most [`MOST_LAID`].
        objects: Vec<PutObject>,
    },
    /// [`OBJECTS`](super::mode::HostEdits::OBJECTS): an object put on the course.
    PutObject(PutObject),
    /// [`OBJECTS`](super::mode::HostEdits::OBJECTS): the objects standing at these places taken
    /// away.
    ObjectsAway {
        /// The objects' places, in course units, at most [`MOST_OBJECTS`].
        at: Vec<[i32; 3]>,
    },
    /// [`OBJECTS`](super::mode::HostEdits::OBJECTS): the objects standing at these places moved,
    /// and turned when `turn` is given.
    ObjectsMoved {
        /// The objects' places before the move, in course units, at most [`MOST_OBJECTS`].
        at: Vec<[i32; 3]>,
        /// How far they moved, in course units.
        by: [i32; 3],
        /// The way each now faces, in degrees, when the edit turned them.
        turn: Option<i32>,
    },
    /// [`OBJECTS`](super::mode::HostEdits::OBJECTS): the objects standing at these places given
    /// a stance each (the editor's lean and size, which may also change the turn).
    ObjectsPosed {
        /// The objects, at most [`MOST_OBJECTS`].
        objects: Vec<PosedObject>,
    },
    /// [`TEXTURE`](super::mode::HostEdits::TEXTURE): the faces given a texture, with its picture
    /// laid another way (turned, flipped, laid along the face).
    Placed {
        /// The texture's kind (its number in the game's table of textures).
        kind: u32,
        /// The texture's info record as changed to lay the picture, in hexadecimal; `None` keeps
        /// the kind's own record.
        record: Option<String>,
        /// The faces, each with the corner orders it is laid with.
        faces: Vec<PlacedFace>,
    },
    /// [`TEXTURE`](super::mode::HostEdits::TEXTURE): a texture of the game's table added to the
    /// course's table.
    TextureAdd {
        /// The texture's kind (its number in the game's table of textures).
        kind: u32,
        /// Its info record, in hexadecimal, when it has one of its own; `None` keeps the kind's.
        record: Option<String>,
    },
    /// [`MOVE_CORNERS`](super::mode::HostEdits::MOVE_CORNERS): ground a Sculpt stroke raised or
    /// lowered: every point of the course at each place goes up by its distance.
    Sculpted {
        /// The places and how far each went up, at most [`MOST_SCULPTED`].
        moves: Vec<SculptedPlace>,
    },
    /// [`MOVE_CORNERS`](super::mode::HostEdits::MOVE_CORNERS) (and
    /// [`OBJECTS`](super::mode::HostEdits::OBJECTS) for objects): places moved each by its own
    /// distance, as one step: the editor's turn or scale of a selection about its middle. Every
    /// corner of a drawn face at each of `places` moves by that place's distance; each of `objects`
    /// is the object standing at its place, moved by its distance (its own turn, lean and size
    /// kept).
    MovedEach {
        /// The places of drawn faces' corners, at most [`MOST_MOVED_PLACES`].
        places: Vec<PlaceMove>,
        /// The places objects stand at, at most [`MOST_OBJECTS`].
        objects: Vec<PlaceMove>,
    },
}

/// A place of [`HostEditIn::MovedEach`] and how far what is there moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlaceMove {
    /// The place, in course units (x, y up, z).
    pub at: [i32; 3],
    /// How far, in course units.
    pub by: [i32; 3],
}

/// The corner order of [`PlacedFace`] that leaves a face's order as it is.
pub const NO_ORDER: u8 = 255;

/// The most faces one [`HostEditIn::Looks`] edit gives looks to.
pub const MOST_LOOKED: usize = 4096;

/// A face a [`HostEditIn::Looks`] edit gives a whole look, and the look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct LookedFace {
    /// The face, by number.
    pub face: u32,
    /// The type byte of the face's own picture: its corner order in the low three bits, how it is
    /// drawn in the others.
    pub type_byte: u8,
    /// The kind of the texture of the face's own picture (its number in the game's table of
    /// textures, which a build does not change), 0 for none.
    pub texture: u32,
    /// The type byte of the picture over the face's own.
    pub over_type_byte: u8,
    /// The kind of the texture of the picture over the face's own, 0 for none.
    pub over_texture: u32,
    /// The face's switches.
    pub switches: u16,
    /// The opacity of the picture over at the face's four corners, 0 (clear) to 255 (full).
    pub opacity: [u8; 4],
}

/// The bytes of a [`LookedFace`] as a call carries it.
const LOOKED_BYTES: usize = 4 + 1 + 4 + 1 + 4 + 2 + 4;

/// A face a [`HostEditIn::Placed`] edit lays a picture on, and the corner orders it is laid with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlacedFace {
    /// The face, by number.
    pub face: u32,
    /// The corner order of the face's own picture, 0 to 7 (which corner of the picture is at the
    /// face's first corner, and which way round), or [`NO_ORDER`].
    pub order: u8,
    /// The corner order of the picture over the face's own, as `order`, or [`NO_ORDER`].
    pub second_order: u8,
}

/// A place a Sculpt stroke moved ground at, and how far up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SculptedPlace {
    /// The place, in course units.
    pub at: [i32; 3],
    /// How far up the points there went, in course units (down: negative).
    pub dy: i32,
}

/// The most faces laid, faces taken away, switch changes and objects one [`HostEditIn::Laid`]
/// call holds, each (a plan of more is told in several).
pub const MOST_LAID: usize = 64;

/// The length of [`HostEditIn::Cut`]'s `across`: a direction told to a millionth.
pub const CUT_ACROSS: i32 = 1_000_000;
/// The most objects one [`HostEditIn::ObjectsAway`] or [`HostEditIn::ObjectsMoved`] holds: an
/// object is named by where it stands, so a mode makes an entry for each, and a call may make
/// [`MAX_EDITOR_OPS`](crate::limits::MAX_EDITOR_OPS) ops (a group counting its ops); half of them
/// leaves the call room for the rest. The editor refuses a step of more objects.
pub const MOST_OBJECTS: usize = crate::limits::MAX_EDITOR_OPS / 2;
/// The most places one [`HostEditIn::Sculpted`] holds.
pub const MOST_SCULPTED: usize = 4096;
/// The most places of corners one [`HostEditIn::MovedEach`] holds: a place is a corner of a few
/// faces, each an entry of a mode, and a call may make
/// [`MAX_EDITOR_OPS`](crate::limits::MAX_EDITOR_OPS) ops; the editor refuses a step of more.
pub const MOST_MOVED_PLACES: usize = crate::limits::MAX_EDITOR_OPS / 4;
/// The bytes of one [`PlaceMove`].
const PLACE_MOVE_BYTES: usize = 24;
/// The bytes of one object of [`HostEditIn::ObjectsPosed`].
const POSED_BYTES: usize = 25;
// The most corners of a face and the bytes of a record.
const LAID_CORNERS: usize = 4;
const RECORD_BYTES: usize = 64;

/// A face one of the editor's tools laid ([`HostEditIn::Laid`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct LaidFace {
    /// The face's corners in course units, in the order a course file keeps them: four, or
    /// three for a triangle.
    pub corners: Vec<[i32; 3]>,
    /// The face's 64-byte record as a course file keeps it, with the four corners' point numbers
    /// (bytes 4 to 19) set to 0: `corners` gives the places.
    pub record: Vec<u8>,
    /// The kind of the face's own picture (its number in the game's table of textures); 0 for
    /// none.
    pub texture: u32,
    /// The kind of the picture over the face's own; 0 for none.
    pub over: u32,
}

/// Switch bits put on and taken off faces of the course ([`HostEditIn::Laid`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SwitchChange {
    /// The bits put on.
    pub set: u16,
    /// The bits taken off. A bit in both is put on.
    pub clear: u16,
    /// The faces, by number.
    pub faces: Vec<u32>,
}

/// An object put on the course ([`HostEditIn::PutObject`], [`HostEditIn::Laid`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PutObject {
    /// The object's kind: which model.
    pub kind: u32,
    /// Where it stands, in course units.
    pub at: [i32; 3],
    /// The way it faces, in degrees.
    pub turn: i32,
    /// The 64-byte record of an object of its kind, as a course file keeps it.
    pub record: Vec<u8>,
    /// The pictures the model is drawn with on a stage that has none of its own in their places:
    /// each a texture kind and a picture number.
    pub skins: Vec<[u32; 2]>,
    /// The pictures the model names outright, by number.
    pub pictures: Vec<u32>,
}

/// An object given a stance ([`HostEditIn::ObjectsPosed`]): where it stands, and how. An object's
/// record turns its model about the vertical first, then leans it about a level line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PosedObject {
    /// Where it stands, in course units.
    pub at: [i32; 3],
    /// The way it faces, in degrees (0 to 359).
    pub turn: i32,
    /// How far it leans from upright, in degrees (0 to 180).
    pub lean: i32,
    /// The heading of the level line it leans about, in degrees (0 to 359; 0 is the course's x
    /// axis).
    pub lean_heading: i32,
    /// Its size, in sixteenths of its model as it is modelled (1 to 255).
    pub size: u8,
}

/// What [`EditorMode::translate`](crate::handlers::EditorMode::translate) is given: an edit of the
/// editor's own tools that the mode takes over, for the mode to turn into entries of its
/// document. An answer with no op leaves the edit undone.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TranslateIn {
    /// The edit.
    pub edit: HostEditIn,
}

impl TranslateIn {
    fn write(&self, out: &mut Out) {
        match &self.edit {
            HostEditIn::Texture {
                texture,
                kind,
                faces,
            } => {
                out.u8(0).u16(*texture).u32(*kind);
                write_ids(out, faces);
            }
            HostEditIn::Placed {
                kind,
                record,
                faces,
            } => {
                out.u8(20).u32(*kind).bool(record.is_some());
                out.text(record.as_deref().unwrap_or(""));
                out.count(faces.len());
                for p in faces {
                    out.u32(p.face).u8(p.order).u8(p.second_order);
                }
            }
            HostEditIn::TextureAdd { kind, record } => {
                out.u8(21).u32(*kind).bool(record.is_some());
                out.text(record.as_deref().unwrap_or(""));
            }
            HostEditIn::Switches { set, clear, faces } => {
                out.u8(1).u16(*set).u16(*clear);
                write_ids(out, faces);
            }
            HostEditIn::OverTexture {
                texture,
                kind,
                faces,
            } => {
                out.u8(4).u16(*texture).u32(*kind);
                write_ids(out, faces);
            }
            HostEditIn::OverRemove { faces } => {
                out.u8(5);
                write_ids(out, faces);
            }
            HostEditIn::OverOpacity(value) => {
                out.u8(6).u8(*value);
            }
            HostEditIn::OverFade => {
                out.u8(7);
            }
            HostEditIn::OverCorners { opacity, faces } => {
                out.u8(25);
                for &value in opacity {
                    out.u8(value);
                }
                write_ids(out, faces);
            }
            HostEditIn::Looks { faces } => {
                out.u8(29).count(faces.len());
                for l in faces {
                    out.u32(l.face).u8(l.type_byte).u32(l.texture);
                    out.u8(l.over_type_byte).u32(l.over_texture).u16(l.switches);
                    for &o in &l.opacity {
                        out.u8(o);
                    }
                }
            }
            HostEditIn::LightTo(value) => {
                out.u8(2).u8(*value);
            }
            HostEditIn::LightStep(by) => {
                out.u8(3).i32(i32::from(*by));
            }
            HostEditIn::LampTo(value) => {
                out.u8(26).u8(*value);
            }
            HostEditIn::LightCorners { lights, faces } => {
                out.u8(22);
                for &light in lights {
                    out.u8(light);
                }
                write_ids(out, faces);
            }
            HostEditIn::Hide { faces } => {
                out.u8(8);
                write_ids(out, faces);
            }
            HostEditIn::Merge { place } => {
                out.u8(9).u8(*place);
            }
            HostEditIn::MergePairs { place } => {
                out.u8(16).u8(*place);
            }
            HostEditIn::Collapse { place, faces } => {
                out.u8(17).u8(*place);
                write_ids(out, faces);
            }
            HostEditIn::Move { by } => {
                out.u8(10).i32(by[0]).i32(by[1]).i32(by[2]);
            }
            HostEditIn::Split { faces } => {
                out.u8(24);
                write_ids(out, faces);
            }
            HostEditIn::Cut {
                at,
                across,
                faces,
                exact_look,
            } => {
                out.u8(23);
                for v in at.iter().chain(across) {
                    out.i32(*v);
                }
                write_ids(out, faces);
                out.u8(u8::from(*exact_look));
            }
            HostEditIn::Laid {
                faces,
                switches,
                hides,
                objects,
            } => {
                out.u8(11).count(faces.len());
                for face in faces {
                    out.u8(face.corners.len() as u8);
                    for c in &face.corners {
                        out.i32(c[0]).i32(c[1]).i32(c[2]);
                    }
                    out.blob(&face.record).u32(face.texture).u32(face.over);
                }
                out.count(switches.len());
                for change in switches {
                    out.u16(change.set).u16(change.clear);
                    write_ids(out, &change.faces);
                }
                write_ids(out, hides);
                out.count(objects.len());
                for o in objects {
                    write_object(out, o);
                }
            }
            HostEditIn::PutObject(o) => {
                out.u8(12);
                write_object(out, o);
            }
            HostEditIn::ObjectsAway { at } => {
                out.u8(13);
                write_places(out, at);
            }
            HostEditIn::ObjectsMoved { at, by, turn } => {
                out.u8(14).i32(by[0]).i32(by[1]).i32(by[2]);
                out.bool(turn.is_some()).i32(turn.unwrap_or(0));
                write_places(out, at);
            }
            HostEditIn::ObjectsPosed { objects } => {
                out.u8(27).count(objects.len());
                for o in objects {
                    out.i32(o.at[0]).i32(o.at[1]).i32(o.at[2]);
                    out.i32(o.turn).i32(o.lean).i32(o.lean_heading).u8(o.size);
                }
            }
            HostEditIn::MovedEach { places, objects } => {
                out.u8(28);
                write_place_moves(out, places);
                write_place_moves(out, objects);
            }
            HostEditIn::Sculpted { moves } => {
                out.u8(15).count(moves.len());
                for m in moves {
                    out.i32(m.at[0]).i32(m.at[1]).i32(m.at[2]).i32(m.dy);
                }
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<TranslateIn> {
        let edit = match f.u8()? {
            0 => HostEditIn::Texture {
                texture: f.u16()?,
                kind: f.u32()?,
                faces: read_ids(f)?,
            },
            20 => {
                let kind = f.u32()?;
                let has = f.bool()?;
                let text = alloc::string::String::from(f.text()?);
                let n = usize::from(f.u16()?);
                if n * 6 > f.left() {
                    return None;
                }
                let faces = (0..n)
                    .map(|_| {
                        Some(PlacedFace {
                            face: f.u32()?,
                            order: f.u8()?,
                            second_order: f.u8()?,
                        })
                    })
                    .collect::<Option<Vec<_>>>()?;
                HostEditIn::Placed {
                    kind,
                    record: has.then_some(text),
                    faces,
                }
            }
            21 => {
                let kind = f.u32()?;
                let has = f.bool()?;
                let text = alloc::string::String::from(f.text()?);
                HostEditIn::TextureAdd {
                    kind,
                    record: has.then_some(text),
                }
            }
            1 => HostEditIn::Switches {
                set: f.u16()?,
                clear: f.u16()?,
                faces: read_ids(f)?,
            },
            4 => HostEditIn::OverTexture {
                texture: f.u16()?,
                kind: f.u32()?,
                faces: read_ids(f)?,
            },
            5 => HostEditIn::OverRemove {
                faces: read_ids(f)?,
            },
            6 => HostEditIn::OverOpacity(f.u8()?),
            7 => HostEditIn::OverFade,
            25 => HostEditIn::OverCorners {
                opacity: [f.u8()?, f.u8()?, f.u8()?, f.u8()?],
                faces: read_ids(f)?,
            },
            29 => {
                let n = usize::from(f.u16()?);
                if n > MOST_LOOKED || n * LOOKED_BYTES > f.left() {
                    return None;
                }
                let faces = (0..n)
                    .map(|_| {
                        Some(LookedFace {
                            face: f.u32()?,
                            type_byte: f.u8()?,
                            texture: f.u32()?,
                            over_type_byte: f.u8()?,
                            over_texture: f.u32()?,
                            switches: f.u16()?,
                            opacity: [f.u8()?, f.u8()?, f.u8()?, f.u8()?],
                        })
                    })
                    .collect::<Option<Vec<_>>>()?;
                HostEditIn::Looks { faces }
            }
            2 => HostEditIn::LightTo(f.u8()?),
            3 => HostEditIn::LightStep(i16::try_from(f.i32()?).ok()?),
            26 => HostEditIn::LampTo(f.u8()?),
            22 => HostEditIn::LightCorners {
                lights: [f.u8()?, f.u8()?, f.u8()?, f.u8()?],
                faces: read_ids(f)?,
            },
            8 => HostEditIn::Hide {
                faces: read_ids(f)?,
            },
            9 => HostEditIn::Merge { place: f.u8()? },
            16 => HostEditIn::MergePairs { place: f.u8()? },
            17 => HostEditIn::Collapse {
                place: f.u8()?,
                faces: read_ids(f)?,
            },
            10 => HostEditIn::Move {
                by: [f.i32()?, f.i32()?, f.i32()?],
            },
            24 => HostEditIn::Split {
                faces: read_ids(f)?,
            },
            23 => HostEditIn::Cut {
                at: [f.i32()?, f.i32()?, f.i32()?],
                across: [f.i32()?, f.i32()?, f.i32()?],
                faces: read_ids(f)?,
                exact_look: match f.u8()? {
                    0 => false,
                    1 => true,
                    _ => return None,
                },
            },
            11 => {
                let n = usize::from(f.u16()?);
                if n > MOST_LAID {
                    return None;
                }
                let mut faces = Vec::with_capacity(n);
                for _ in 0..n {
                    let corners = usize::from(f.u8()?);
                    if !(3..=LAID_CORNERS).contains(&corners) {
                        return None;
                    }
                    let corners: Vec<[i32; 3]> = (0..corners)
                        .map(|_| Some([f.i32()?, f.i32()?, f.i32()?]))
                        .collect::<Option<_>>()?;
                    let record = f.blob()?.to_vec();
                    if record.len() != RECORD_BYTES {
                        return None;
                    }
                    faces.push(LaidFace {
                        corners,
                        record,
                        texture: f.u32()?,
                        over: f.u32()?,
                    });
                }
                let n = usize::from(f.u16()?);
                if n > MOST_LAID {
                    return None;
                }
                let mut switches = Vec::with_capacity(n);
                for _ in 0..n {
                    switches.push(SwitchChange {
                        set: f.u16()?,
                        clear: f.u16()?,
                        faces: read_ids(f)?,
                    });
                }
                let hides = read_ids(f)?;
                if hides.len() > MOST_LAID {
                    return None;
                }
                let n = usize::from(f.u16()?);
                if n > MOST_LAID {
                    return None;
                }
                let objects = (0..n).map(|_| read_object(f)).collect::<Option<Vec<_>>>()?;
                HostEditIn::Laid {
                    faces,
                    switches,
                    hides,
                    objects,
                }
            }
            12 => HostEditIn::PutObject(read_object(f)?),
            13 => HostEditIn::ObjectsAway {
                at: read_places(f)?,
            },
            14 => {
                let by = [f.i32()?, f.i32()?, f.i32()?];
                let turned = f.bool()?;
                let turn = f.i32()?;
                HostEditIn::ObjectsMoved {
                    by,
                    turn: turned.then_some(turn),
                    at: read_places(f)?,
                }
            }
            15 => {
                let n = usize::from(f.u16()?);
                if n > MOST_SCULPTED || n * 16 > f.left() {
                    return None;
                }
                let moves = (0..n)
                    .map(|_| {
                        Some(SculptedPlace {
                            at: [f.i32()?, f.i32()?, f.i32()?],
                            dy: f.i32()?,
                        })
                    })
                    .collect::<Option<Vec<_>>>()?;
                HostEditIn::Sculpted { moves }
            }
            27 => {
                let n = usize::from(f.u16()?);
                if n > MOST_OBJECTS || n * POSED_BYTES > f.left() {
                    return None;
                }
                let objects = (0..n)
                    .map(|_| {
                        Some(PosedObject {
                            at: [f.i32()?, f.i32()?, f.i32()?],
                            turn: f.i32()?,
                            lean: f.i32()?,
                            lean_heading: f.i32()?,
                            size: f.u8()?,
                        })
                    })
                    .collect::<Option<Vec<_>>>()?;
                HostEditIn::ObjectsPosed { objects }
            }
            28 => HostEditIn::MovedEach {
                places: read_place_moves(f, MOST_MOVED_PLACES)?,
                objects: read_place_moves(f, MOST_OBJECTS)?,
            },
            _ => return None,
        };
        Some(TranslateIn { edit })
    }
}

/// Any of the editor events' inputs, as one handler of a raw mode is given them.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
#[allow(
    missing_docs,
    reason = "hidden: the crate's dispatch and the game's side"
)]
pub enum EditorCallIn {
    Open(OpenIn),
    Tool(ToolIn),
    Command(CommandIn),
    MenuPick(MenuPickIn),
    Panel(PanelIn),
    PanelEvent(PanelEventIn),
    Overlay(OverlayIn),
    Translate(TranslateIn),
    Places(super::places::PlacesIn),
}

fn write_object(out: &mut Out, o: &PutObject) {
    out.u32(o.kind)
        .i32(o.at[0])
        .i32(o.at[1])
        .i32(o.at[2])
        .i32(o.turn)
        .blob(&o.record)
        .count(o.skins.len());
    for [kind, picture] in &o.skins {
        out.u32(*kind).u32(*picture);
    }
    write_ids(out, &o.pictures);
}

fn read_object(f: &mut Fields<'_>) -> Option<PutObject> {
    let kind = f.u32()?;
    let at = [f.i32()?, f.i32()?, f.i32()?];
    let turn = f.i32()?;
    let record = f.blob()?.to_vec();
    if record.len() != RECORD_BYTES {
        return None;
    }
    let n = usize::from(f.u16()?);
    if n * 8 > f.left() {
        return None;
    }
    let skins = (0..n)
        .map(|_| Some([f.u32()?, f.u32()?]))
        .collect::<Option<_>>()?;
    Some(PutObject {
        kind,
        at,
        turn,
        record,
        skins,
        pictures: read_ids(f)?,
    })
}

fn write_ids(out: &mut Out, ids: &[u32]) {
    out.count(ids.len());
    for id in ids {
        out.u32(*id);
    }
}

fn read_ids(f: &mut Fields<'_>) -> Option<Vec<u32>> {
    let n = usize::from(f.u16()?);
    if n * 4 > f.left() {
        return None;
    }
    (0..n).map(|_| f.u32()).collect()
}

fn write_places(out: &mut Out, places: &[[i32; 3]]) {
    out.count(places.len());
    for p in places {
        out.i32(p[0]).i32(p[1]).i32(p[2]);
    }
}

fn read_places(f: &mut Fields<'_>) -> Option<Vec<[i32; 3]>> {
    let n = usize::from(f.u16()?);
    if n > MOST_OBJECTS || n * 12 > f.left() {
        return None;
    }
    (0..n)
        .map(|_| Some([f.i32()?, f.i32()?, f.i32()?]))
        .collect()
}

fn write_place_moves(out: &mut Out, moves: &[PlaceMove]) {
    out.count(moves.len());
    for m in moves {
        out.i32(m.at[0]).i32(m.at[1]).i32(m.at[2]);
        out.i32(m.by[0]).i32(m.by[1]).i32(m.by[2]);
    }
}

/// At most `most` of them.
fn read_place_moves(f: &mut Fields<'_>, most: usize) -> Option<Vec<PlaceMove>> {
    let n = usize::from(f.u16()?);
    if n > most || n * PLACE_MOVE_BYTES > f.left() {
        return None;
    }
    (0..n)
        .map(|_| {
            Some(PlaceMove {
                at: [f.i32()?, f.i32()?, f.i32()?],
                by: [f.i32()?, f.i32()?, f.i32()?],
            })
        })
        .collect()
}

fn write_option_place(out: &mut Out, place: Option<[i32; 3]>) {
    let [x, y, z] = place.unwrap_or([0; 3]);
    out.bool(place.is_some()).i32(x).i32(y).i32(z);
}

fn read_option_place(f: &mut Fields<'_>) -> Option<Option<[i32; 3]>> {
    let some = f.bool()?;
    let place = [f.i32()?, f.i32()?, f.i32()?];
    Some(some.then_some(place))
}

impl ToolIn {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.tool);
        match &self.event {
            ToolEvent::Activate => out.u8(0),
            ToolEvent::Deactivate => out.u8(1),
            ToolEvent::Confirm => out.u8(3),
            ToolEvent::Cancel => out.u8(4),
            ToolEvent::Click(click) => {
                out.u8(2)
                    .bool(click.face.is_some())
                    .u32(click.face.unwrap_or(0));
                write_option_place(out, click.place);
                out.i32(click.screen[0])
                    .i32(click.screen[1])
                    .u8(click.modifiers)
            }
        };
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ToolIn> {
        let tool = String::from(f.text()?);
        let event = match f.u8()? {
            0 => ToolEvent::Activate,
            1 => ToolEvent::Deactivate,
            3 => ToolEvent::Confirm,
            4 => ToolEvent::Cancel,
            2 => {
                let has_face = f.bool()?;
                let face = f.u32()?;
                let place = read_option_place(f)?;
                let screen = [f.i32()?, f.i32()?];
                let modifiers = f.u8()?;
                if modifiers & !MODIFIERS != 0 || (!has_face && face != 0) {
                    return None;
                }
                ToolEvent::Click(ClickIn {
                    face: has_face.then_some(face),
                    place,
                    screen,
                    modifiers,
                })
            }
            _ => return None,
        };
        Some(ToolIn { tool, event })
    }
}

impl EditorCallIn {
    /// The record tag the call is told under.
    #[doc(hidden)]
    pub fn tag(&self) -> u16 {
        match self {
            EditorCallIn::Open(_) => tag::IN_EDITOR_OPEN,
            EditorCallIn::Tool(_) => tag::IN_EDITOR_TOOL,
            EditorCallIn::Command(_) => tag::IN_EDITOR_COMMAND,
            EditorCallIn::MenuPick(_) => tag::IN_EDITOR_MENU_PICK,
            EditorCallIn::Panel(_) => tag::IN_EDITOR_PANEL,
            EditorCallIn::PanelEvent(_) => tag::IN_EDITOR_PANEL_EVENT,
            EditorCallIn::Overlay(_) => tag::IN_EDITOR_OVERLAY,
            EditorCallIn::Translate(_) => tag::IN_EDITOR_TRANSLATE,
            EditorCallIn::Places(_) => tag::IN_EDITOR_PLACES,
        }
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        match self {
            EditorCallIn::Open(o) => {
                out.text(&o.mode).text(&o.target).u32(o.faces);
            }
            EditorCallIn::Tool(t) => t.write(out),
            EditorCallIn::Command(c) => {
                out.text(&c.command).u8(c.modifiers);
                write_ids(out, &c.entries);
            }
            EditorCallIn::MenuPick(m) => {
                out.text(&m.command).u32(m.token);
                write_ids(out, &m.entries);
            }
            EditorCallIn::Panel(p) => {
                out.text(&p.section)
                    .u32(p.document_revision)
                    .u32(p.selection_revision);
                write_ids(out, &p.entries);
            }
            EditorCallIn::PanelEvent(e) => {
                out.text(&e.section).u32(e.token);
                e.value.write(out);
            }
            EditorCallIn::Overlay(o) => o.write(out),
            EditorCallIn::Translate(t) => t.write(out),
            EditorCallIn::Places(p) => {
                out.u32(p.document_revision).u32(p.course_revision);
            }
        }
    }

    /// The block the handler is called with.
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        self.write(&mut out);
        let mut block = BlockWriter::new();
        block.record_out(self.tag(), out)?;
        Ok(block.finish())
    }

    /// Reads the block a handler was called with: `None` if it is not one of the editor's.
    #[doc(hidden)]
    pub fn parse(input: &[u8]) -> Option<EditorCallIn> {
        let block = Block::parse(input).ok()?;
        for record in block.records() {
            let mut rec = Rec::open(record.data)?;
            let f = &mut rec.fields;
            let call = match record.tag {
                tag::IN_EDITOR_OPEN => EditorCallIn::Open(OpenIn {
                    mode: String::from(f.text()?),
                    target: String::from(f.text()?),
                    faces: f.u32()?,
                }),
                tag::IN_EDITOR_TOOL => EditorCallIn::Tool(ToolIn::read(f)?),
                tag::IN_EDITOR_COMMAND => {
                    let command = String::from(f.text()?);
                    let modifiers = f.u8()?;
                    if modifiers & !MODIFIERS != 0 {
                        return None;
                    }
                    EditorCallIn::Command(CommandIn {
                        command,
                        modifiers,
                        entries: read_ids(f)?,
                    })
                }
                tag::IN_EDITOR_MENU_PICK => EditorCallIn::MenuPick(MenuPickIn {
                    command: String::from(f.text()?),
                    token: f.u32()?,
                    entries: read_ids(f)?,
                }),
                tag::IN_EDITOR_PANEL => EditorCallIn::Panel(PanelIn {
                    section: String::from(f.text()?),
                    document_revision: f.u32()?,
                    selection_revision: f.u32()?,
                    entries: read_ids(f)?,
                }),
                tag::IN_EDITOR_PANEL_EVENT => EditorCallIn::PanelEvent(PanelEventIn {
                    section: String::from(f.text()?),
                    token: f.u32()?,
                    value: PageValue::read(f)?,
                }),
                tag::IN_EDITOR_OVERLAY => EditorCallIn::Overlay(OverlayIn::read(f)?),
                tag::IN_EDITOR_TRANSLATE => EditorCallIn::Translate(TranslateIn::read(f)?),
                tag::IN_EDITOR_PLACES => EditorCallIn::Places(super::places::PlacesIn {
                    document_revision: f.u32()?,
                    course_revision: f.u32()?,
                }),
                _ => continue,
            };
            return rec.ends(1).then_some(call);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn all() -> Vec<EditorCallIn> {
        vec![
            EditorCallIn::Open(OpenIn {
                mode: "markers:place".into(),
                target: "stage-41".into(),
                faces: 9000,
            }),
            EditorCallIn::Tool(ToolIn {
                tool: "put".into(),
                event: ToolEvent::Activate,
            }),
            EditorCallIn::Tool(ToolIn {
                tool: "put".into(),
                event: ToolEvent::Deactivate,
            }),
            EditorCallIn::Tool(ToolIn {
                tool: "put".into(),
                event: ToolEvent::Confirm,
            }),
            EditorCallIn::Tool(ToolIn {
                tool: "put".into(),
                event: ToolEvent::Cancel,
            }),
            EditorCallIn::Tool(ToolIn {
                tool: "put".into(),
                event: ToolEvent::Click(ClickIn {
                    face: Some(77),
                    place: Some([1, -2, 3]),
                    screen: [400, 300],
                    modifiers: SHIFT | CTRL,
                }),
            }),
            EditorCallIn::Tool(ToolIn {
                tool: "put".into(),
                event: ToolEvent::Click(ClickIn {
                    face: None,
                    place: None,
                    screen: [0, 0],
                    modifiers: 0,
                }),
            }),
            EditorCallIn::Command(CommandIn {
                command: "rename".into(),
                modifiers: ALT,
                entries: vec![3, 9],
            }),
            EditorCallIn::MenuPick(MenuPickIn {
                command: "rename".into(),
                token: 4,
                entries: vec![1],
            }),
            EditorCallIn::Panel(PanelIn {
                section: "list".into(),
                document_revision: 3,
                selection_revision: 8,
                entries: vec![],
            }),
            EditorCallIn::PanelEvent(PanelEventIn {
                section: "list".into(),
                token: 2,
                value: PageValue::Int(-5),
            }),
            EditorCallIn::Places(super::super::places::PlacesIn {
                document_revision: 4,
                course_revision: 11,
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Texture {
                    texture: 216,
                    kind: 32193,
                    faces: vec![4, 5],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Placed {
                    kind: 32193,
                    record: Some("ab".repeat(128)),
                    faces: vec![
                        PlacedFace {
                            face: 4,
                            order: 3,
                            second_order: NO_ORDER,
                        },
                        PlacedFace {
                            face: 7,
                            order: NO_ORDER,
                            second_order: 1,
                        },
                    ],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::TextureAdd {
                    kind: 5808,
                    record: None,
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Switches {
                    set: 0xC00,
                    clear: 0x80,
                    faces: vec![9],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::OverTexture {
                    texture: 7,
                    kind: 40,
                    faces: vec![1, 2],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::OverRemove { faces: vec![3] },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::OverOpacity(90),
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::OverFade,
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::OverCorners {
                    opacity: [120, 255, 255, 120],
                    faces: vec![5, 8],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Looks {
                    faces: vec![LookedFace {
                        face: 9,
                        type_byte: 0x0B,
                        texture: 0,
                        over_type_byte: 3,
                        over_texture: 0x2E00,
                        switches: 0xC2,
                        opacity: [0, 0, 153, 153],
                    }],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::LightTo(200),
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::LightStep(-16),
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::LampTo(180),
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::LightCorners {
                    lights: [255, 255, 55, 55],
                    faces: vec![4, 9],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Hide { faces: vec![6, 7] },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Merge { place: 2 },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::MergePairs { place: 1 },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Collapse {
                    place: 0,
                    faces: vec![3, 4, 5],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Move { by: [10, -20, 30] },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Split { faces: vec![4, 1] },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Cut {
                    at: [65_536, -3, 7],
                    across: [0, -CUT_ACROSS, 0],
                    faces: vec![9, 2],
                    exact_look: true,
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Laid {
                    faces: vec![
                        LaidFace {
                            corners: vec![[0, 1, 2], [3, 4, 5], [6, 7, 8], [9, 10, 11]],
                            record: vec![7; 64],
                            texture: 40,
                            over: 0,
                        },
                        LaidFace {
                            corners: vec![[0, 1, 2], [3, 4, 5], [6, 7, 8]],
                            record: vec![1; 64],
                            texture: 41,
                            over: 42,
                        },
                    ],
                    switches: vec![SwitchChange {
                        set: 0xC00,
                        clear: 0,
                        faces: vec![5, 6],
                    }],
                    hides: vec![8, 9, 10],
                    objects: vec![PutObject {
                        kind: 12,
                        at: [4, 5, 6],
                        turn: 45,
                        record: vec![3; 64],
                        skins: vec![],
                        pictures: vec![7],
                    }],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::PutObject(PutObject {
                    kind: 88,
                    at: [1, 2, 3],
                    turn: 90,
                    record: vec![9; 64],
                    skins: vec![[18, 311]],
                    pictures: vec![129, 130],
                }),
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Sculpted {
                    moves: vec![
                        SculptedPlace {
                            at: [1, 2, 3],
                            dy: -65_536,
                        },
                        SculptedPlace {
                            at: [-4, 5, 6],
                            dy: 7,
                        },
                    ],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::MovedEach {
                    places: vec![
                        PlaceMove {
                            at: [1, 2, 3],
                            by: [-4, 5, -6],
                        },
                        PlaceMove {
                            at: [7, -8, 9],
                            by: [0, 65_536, 0],
                        },
                    ],
                    objects: vec![PlaceMove {
                        at: [10, 11, 12],
                        by: [-13, 0, 14],
                    }],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::ObjectsAway {
                    at: vec![[1, 2, 3], [4, 5, 6]],
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::ObjectsMoved {
                    at: vec![[1, 2, 3]],
                    by: [7, 8, 9],
                    turn: Some(-30),
                },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::ObjectsPosed {
                    objects: vec![PosedObject {
                        at: [1, -2, 3],
                        turn: 45,
                        lean: 30,
                        lean_heading: 270,
                        size: 24,
                    }],
                },
            }),
            EditorCallIn::Overlay(OverlayIn {
                id: "pins".into(),
                course_revision: 1,
                document_revision: 2,
                selection_revision: 3,
            }),
        ]
    }

    #[test]
    fn every_call_round_trips_through_its_block() {
        for call in all() {
            let block = call.block().unwrap();
            assert_eq!(EditorCallIn::parse(&block).as_ref(), Some(&call));
        }
    }

    #[test]
    fn a_cut_or_odd_record_is_refused() {
        for call in all() {
            let mut out = Out::new(1);
            call.write(&mut out);
            let bytes = out.finish().unwrap();
            for cut in 2..bytes.len() {
                let mut block = BlockWriter::new();
                block.record(call.tag(), &bytes[..cut]).unwrap();
                assert_eq!(EditorCallIn::parse(&block.finish()), None, "{call:?} {cut}");
            }
        }
        // A modifier that is no bit, a face number with no face.
        let mut out = Out::new(1);
        out.text("c").u8(8).count(0);
        let mut block = BlockWriter::new();
        block.record_out(tag::IN_EDITOR_COMMAND, out).unwrap();
        assert_eq!(EditorCallIn::parse(&block.finish()), None);
        let mut out = Out::new(1);
        out.text("t").u8(2).bool(false).u32(5);
        write_option_place(&mut out, None);
        out.i32(0).i32(0).u8(0);
        let mut block = BlockWriter::new();
        block.record_out(tag::IN_EDITOR_TOOL, out).unwrap();
        assert_eq!(EditorCallIn::parse(&block.finish()), None);
        assert_eq!(EditorCallIn::parse(&[]), None);
    }
}
