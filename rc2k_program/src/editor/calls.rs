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
    /// The faces taken away (hidden from the built course).
    Hide { faces: Vec<u32> },
    /// The picked corner places merged: `place` is the menu's choice (0 at the first, 1 at the
    /// last, 2 at the middle).
    Merge { place: u8 },
    /// The picked corner places moved by `by`, in the course's units.
    Move { by: [i32; 3] },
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
            HostEditIn::Hide { faces } => {
                out.u8(8);
                write_ids(out, faces);
            }
            HostEditIn::Merge { place } => {
                out.u8(9).u8(*place);
            }
            HostEditIn::Move { by } => {
                out.u8(10).i32(by[0]).i32(by[1]).i32(by[2]);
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
            8 => HostEditIn::Hide {
                faces: read_ids(f)?,
            },
            9 => HostEditIn::Merge { place: f.u8()? },
            10 => HostEditIn::Move {
                by: [f.i32()?, f.i32()?, f.i32()?],
            },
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
                edit: HostEditIn::Hide { faces: vec![6, 7] },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Merge { place: 2 },
            }),
            EditorCallIn::Translate(TranslateIn {
                edit: HostEditIn::Move { by: [10, -20, 30] },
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
