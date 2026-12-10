//! What the game tells a mod's editor handler: one record per call, whose tag says which event it
//! is (`EditorCallIn::parse` reads any of them). The handler asks for the rest (faces, selection,
//! camera, the document's entries) with queries.

use super::keys::{ALT, CTRL, SHIFT};
use super::overlay3::OverlayIn;
use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::page::PageValue;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// The modifier bits a click or a command carries: `SHIFT | CTRL | ALT`.
pub const MODIFIERS: u8 = SHIFT | CTRL | ALT;

/// `editor.open`: the mode opens on a target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenIn {
    pub mode: String,
    /// The target's key (`a-z 0-9 _ -`): what the document's file name is made with.
    pub target: String,
    /// How many faces the course has.
    pub faces: u32,
}

/// What a click in the scene met, as far as the tool's pick says (`PickMode`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClickIn {
    /// The face under the cursor (hidden faces are not picked).
    pub face: Option<u32>,
    /// A place in course units: the point of the face the click met, or the ground point; for a
    /// corner pick the place of the face's corner nearest the click.
    pub place: Option<[i32; 3]>,
    /// Where the click was on the game's screen, in pixels (for `EditorPick`).
    pub screen: [i32; 2],
    /// `SHIFT | CTRL | ALT` bits.
    pub modifiers: u8,
}

/// What happens to the active tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolEvent {
    /// The tool was chosen.
    Activate,
    /// Another tool was chosen, or the mode ended.
    Deactivate,
    Click(ClickIn),
    /// Enter was pressed.
    Confirm,
    /// Escape was pressed.
    Cancel,
}

/// `editor.tool`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolIn {
    pub tool: String,
    pub event: ToolEvent,
}

/// `editor.command`: a command runs (from its key, its button or the menu).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandIn {
    pub command: String,
    pub modifiers: u8,
    /// The entries chosen in the document (by id).
    pub entries: Vec<u32>,
}

/// `editor.menu_pick`: an item of the popup a command asked for was picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuPickIn {
    /// The command whose popup it was.
    pub command: String,
    pub token: u32,
    /// The entries chosen in the document (by id).
    pub entries: Vec<u32>,
}

/// `editor.panel`: the widgets of a section are asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelIn {
    pub section: String,
    pub document_revision: u32,
    pub selection_revision: u32,
    /// The entries chosen in the document (by id).
    pub entries: Vec<u32>,
}

/// `editor.panel_event`: a widget of a section changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelEventIn {
    pub section: String,
    pub token: u32,
    pub value: PageValue,
}

/// `editor.doc_parse`: the text of a file that is not the document's own (the old file a mod's
/// `legacy_import` names) is to be read as entries of the document `document` of `target`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocParseIn {
    pub document: String,
    pub target: String,
    pub text: Vec<u8>,
}

/// One of the editor's own edits of faces a mode takes over (`HostEdits`): what the player did with
/// the editor's own panel, to be made entries of the mode's document instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostEditIn {
    /// A texture of the course's table put on faces: the table's entry and its kind (the entry's
    /// number changes when the course is built again; the kind does not).
    Texture {
        texture: u16,
        kind: u32,
        faces: Vec<u32>,
    },
    /// Switch bits of faces: `set` put on, `clear` taken off (a bit in both is set).
    Switches {
        set: u16,
        clear: u16,
        faces: Vec<u32>,
    },
    /// A texture of the course's table (and its kind, as for `Texture`) put on the picture over the
    /// faces' own.
    OverTexture {
        texture: u16,
        kind: u32,
        faces: Vec<u32>,
    },
    /// The picture over the faces' own taken away (with its opacity).
    OverRemove { faces: Vec<u32> },
    /// The opacity of the picture over a face's own set to a value at the picked corners.
    OverOpacity(u8),
    /// The opacity of the picture over a face's own faded along the picked corners
    /// (`fade::along`: clear at the first picked, full at the last).
    OverFade,
    /// The light of the picked corners set to a value (0 dark, 255 full).
    LightTo(u8),
    /// The light of the picked corners stepped up (positive) or down (negative).
    LightStep(i16),
    /// The faces' corners given the light each of the four has (the corner order of a face): a
    /// taken look's light.
    LightCorners { lights: [u8; 4], faces: Vec<u32> },
    /// The faces taken away (hidden from the built course).
    Hide { faces: Vec<u32> },
    /// The picked corner places merged: `place` is the menu's choice (0 at the first, 1 at the
    /// last, 2 at the middle).
    Merge { place: u8 },
    /// The picked corner places (two rows of them) merged in pairs along the rows, as `Merge`'s
    /// `place` says (0 at the row picked first, 1 at the other, 2 at the middle); the faces left
    /// with no area are taken away.
    MergePairs { place: u8 },
    /// The strip of `faces` collapsed along its shorter edges, onto the top (0), the bottom (1)
    /// or the middle (2) of each; the faces left with no area are taken away.
    Collapse { place: u8, faces: Vec<u32> },
    /// The picked corner places moved by `by`, in the course's units.
    Move { by: [i32; 3] },
    /// What a tool that adds faces made (New face, New wall, the Lines tool): faces laid, faces of
    /// the course taken away (the ground a fence cuts), objects put (the poles of a line) and
    /// switches put on or taken off faces of the course (the ground made solid beside a wall). All
    /// of it is one step; a plan of more than `MOST_LAID` of each is told in several, one after the
    /// other.
    Laid {
        faces: Vec<LaidFace>,
        switches: Vec<SwitchChange>,
        hides: Vec<u32>,
        objects: Vec<PutObject>,
    },
    /// An object put on the course.
    PutObject(PutObject),
    /// The objects standing at these places (course units) taken away.
    ObjectsAway { at: Vec<[i32; 3]> },
    /// The objects standing at these places moved by `by` (course units), and turned to `turn`
    /// degrees when it is given.
    ObjectsMoved {
        at: Vec<[i32; 3]>,
        by: [i32; 3],
        turn: Option<i32>,
    },
    /// Faces given a texture of the course's table by its kind with the picture laid another way:
    /// `record` is the kind's info record changed (hexadecimal), none for the kind's own; each face
    /// has the corner orders of its own picture and of the picture over it (`NO_ORDER`: unchanged).
    Placed {
        kind: u32,
        record: Option<String>,
        faces: Vec<PlacedFace>,
    },
    /// A texture of the game's table (by its kind) added to the course's table, with a record of its
    /// own or not.
    TextureAdd { kind: u32, record: Option<String> },
    /// Ground a Sculpt stroke raised or lowered: every point of the course at each place goes up
    /// (down: negative) by its distance, in course units.
    Sculpted { moves: Vec<SculptedPlace> },
}

/// The corner order that leaves a face's order as it is.
pub const NO_ORDER: u8 = 255;

/// A face a `Placed` edit acts on and the corner orders it is laid with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedFace {
    pub face: u32,
    pub order: u8,
    pub second_order: u8,
}

/// A place a Sculpt stroke moved ground at (course units) and how far up it moved it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SculptedPlace {
    pub at: [i32; 3],
    pub dy: i32,
}

/// The most faces, and the most objects, one host edit holds (a call may make
/// `limits::MAX_EDITOR_OPS` ops, a group counting its ops).
pub const MOST_LAID: usize = 64;
pub const MOST_OBJECTS: usize = 64;
/// The most places one `Sculpted` edit holds.
pub const MOST_SCULPTED: usize = 4096;
/// The most corners of a face and the bytes of a record.
const LAID_CORNERS: usize = 4;
const RECORD_BYTES: usize = 64;

/// A face laid in the course by a tool: its corners in the engine's order (three for a triangle) in
/// course units, its record (the pictures' numbers put as kinds in the two fields below) and the
/// kinds of its two pictures (0 none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaidFace {
    pub corners: Vec<[i32; 3]>,
    pub record: Vec<u8>,
    pub texture: u32,
    pub over: u32,
}

/// Switch bits put on (`set`) and taken off (`clear`) faces of the course.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchChange {
    pub set: u16,
    pub clear: u16,
    pub faces: Vec<u32>,
}

/// An object put on the course: its kind (which model), its place in course units, the way it is
/// turned (degrees), the record of an object of its kind (64 bytes), the pictures it is drawn with as
/// (texture kind, picture) and the pictures its model names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PutObject {
    pub kind: u32,
    pub at: [i32; 3],
    pub turn: i32,
    pub record: Vec<u8>,
    pub skins: Vec<[u32; 2]>,
    pub pictures: Vec<u32>,
}

/// `editor.translate`: an edit of the editor's own is to be turned into ops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranslateIn {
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
            HostEditIn::LightTo(value) => {
                out.u8(2).u8(*value);
            }
            HostEditIn::LightStep(by) => {
                out.u8(3).i32(i32::from(*by));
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
            2 => HostEditIn::LightTo(f.u8()?),
            3 => HostEditIn::LightStep(i16::try_from(f.i32()?).ok()?),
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
            _ => return None,
        };
        Some(TranslateIn { edit })
    }
}

/// Any of the editor events a handler is told about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorCallIn {
    Open(OpenIn),
    Tool(ToolIn),
    Command(CommandIn),
    MenuPick(MenuPickIn),
    Panel(PanelIn),
    PanelEvent(PanelEventIn),
    Overlay(OverlayIn),
    DocParse(DocParseIn),
    Translate(TranslateIn),
}

fn write_value(out: &mut Out, value: PageValue) {
    match value {
        PageValue::None => out.u8(0).u32(0),
        PageValue::Index(i) => out.u8(1).u32(i),
        PageValue::Bool(b) => out.u8(2).u32(u32::from(b)),
        PageValue::Int(i) => out.u8(3).i32(i),
    };
}

fn read_value(f: &mut Fields<'_>) -> Option<PageValue> {
    let kind = f.u8()?;
    let raw = f.u32()?;
    Some(match (kind, raw) {
        (0, 0) => PageValue::None,
        (1, i) => PageValue::Index(i),
        (2, 0) => PageValue::Bool(false),
        (2, 1) => PageValue::Bool(true),
        (3, i) => PageValue::Int(i as i32),
        _ => return None,
    })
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
    pub fn tag(&self) -> u16 {
        match self {
            EditorCallIn::Open(_) => tag::IN_EDITOR_OPEN,
            EditorCallIn::Tool(_) => tag::IN_EDITOR_TOOL,
            EditorCallIn::Command(_) => tag::IN_EDITOR_COMMAND,
            EditorCallIn::MenuPick(_) => tag::IN_EDITOR_MENU_PICK,
            EditorCallIn::Panel(_) => tag::IN_EDITOR_PANEL,
            EditorCallIn::PanelEvent(_) => tag::IN_EDITOR_PANEL_EVENT,
            EditorCallIn::Overlay(_) => tag::IN_EDITOR_OVERLAY,
            EditorCallIn::DocParse(_) => tag::IN_EDITOR_DOC_PARSE,
            EditorCallIn::Translate(_) => tag::IN_EDITOR_TRANSLATE,
        }
    }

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
                write_value(out, e.value);
            }
            EditorCallIn::Overlay(o) => o.write(out),
            EditorCallIn::DocParse(d) => {
                out.text(&d.document).text(&d.target).blob(&d.text);
            }
            EditorCallIn::Translate(t) => t.write(out),
        }
    }

    /// The block the handler is called with.
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        self.write(&mut out);
        let mut block = BlockWriter::new();
        block.record_out(self.tag(), out)?;
        Ok(block.finish())
    }

    /// Reads the block a handler was called with: `None` if it is not one of the editor's.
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
                    value: read_value(f)?,
                }),
                tag::IN_EDITOR_OVERLAY => EditorCallIn::Overlay(OverlayIn::read(f)?),
                tag::IN_EDITOR_DOC_PARSE => EditorCallIn::DocParse(DocParseIn {
                    document: String::from(f.text()?),
                    target: String::from(f.text()?),
                    text: f.blob()?.to_vec(),
                }),
                tag::IN_EDITOR_TRANSLATE => EditorCallIn::Translate(TranslateIn::read(f)?),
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
            EditorCallIn::DocParse(DocParseIn {
                document: "joins".into(),
                target: "wales_fwd".into(),
                text: b"version = 1\n".to_vec(),
            }),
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
                edit: HostEditIn::LightTo(200),
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::LightStep(-16),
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
