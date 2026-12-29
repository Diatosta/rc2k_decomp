//! Modes of the stage editor: what a program adds to the editor, and what the editor tells it.
//!
//! # No longer used by the game
//!
//! The game has no stage editor any more, so it never opens a mode and never calls the functions
//! of an [`EditorMode`](crate::handlers::EditorMode): the events, ops, queries, panels and
//! overlays of this module are kept only so that programs written against them still build and
//! load. What the game still uses is the mode's description: a program that registers a mode is
//! taken as before, and a race on a course the mod's builder makes is built from the entries of
//! the mode's documents ([`mode::ModeSpec`], [`mode::DocumentSpec`], [`entry`]), which are now
//! files written by hand. The rest of this page says how the editor used the module.
//!
//! The stage editor is the game's own tool for changing a course (in the builds that have the
//! debug window: the 64-bit desktop builds). A program may add **modes** to it. A mode is a way
//! of working on a course that the program defines: its own **entries** (a marker, a hidden
//! face, a join of two stages), kept in **documents** (files of the mod), with its own tools,
//! commands, panel sections and drawings in the editor's view.
//!
//! The program never holds a document. The game keeps it, saves it, and keeps undo and redo for
//! it. The program describes the mode once, and then the game calls it when the player does
//! something in the mode: the program asks the game what it needs to know (the faces, the
//! selection, the document's entries: [`query`]) and answers with **ops**, the changes it asks
//! for ([`ops::Op`]: add an entry, select faces, show a line on the status bar). The game checks
//! every op and refuses a list that does not hold.
//!
//! # How a mode is made
//!
//! In its `init`, an interface program describes the mode in a [`mode::ModeSpec`] and gives it,
//! as an [`EditorMode`](crate::handlers::EditorMode), a function for each event it handles. The
//! game calls those functions while the mode is open:
//!
//! | The player | The event | The function | Answers |
//! | --- | --- | --- | --- |
//! | opens the mode | [`Open`](event::EditorEvent::Open) | [`EditorMode::open`](crate::handlers::EditorMode::open) | ops |
//! | uses one of the mode's tools | [`Tool`](event::EditorEvent::Tool) | [`EditorMode::tool`](crate::handlers::EditorMode::tool) | ops |
//! | runs one of the mode's commands | [`Command`](event::EditorEvent::Command) | [`EditorMode::command`](crate::handlers::EditorMode::command) | ops |
//! | picks an item of a popup menu the mode showed | [`MenuPick`](event::EditorEvent::MenuPick) | [`EditorMode::menu_pick`](crate::handlers::EditorMode::menu_pick) | ops |
//! | edits with one of the editor's own tools that the mode takes over | [`Translate`](event::EditorEvent::Translate) | [`EditorMode::translate`](crate::handlers::EditorMode::translate) | ops |
//! | looks at one of the mode's panel sections | [`Panel`](event::EditorEvent::Panel) | [`EditorMode::panel`](crate::handlers::EditorMode::panel) | a [`Page`](crate::page::Page) |
//! | uses a widget of a panel section | [`PanelEvent`](event::EditorEvent::PanelEvent) | [`EditorMode::panel_event`](crate::handlers::EditorMode::panel_event) | ops |
//! | has one of the mode's overlays on, each frame it needs drawing | [`Overlay`](event::EditorEvent::Overlay) | [`EditorMode::overlay`](crate::handlers::EditorMode::overlay) | a drawing ([`overlay3::Overlay3Cmd`]) |
//! | opens the mode, or changes its document or the course, when the mode has places | [`Places`](event::EditorEvent::Places) | [`EditorMode::places`](crate::handlers::EditorMode::places) | the places to go to ([`places::ModePlace`]) |
//!
//! # A whole mode
//!
//! A mode `my_mod:pins` that keeps pins in a document: its tool puts a pin where the player
//! clicks on the course.
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::editor::calls::{ToolEvent, ToolIn};
//! use rc2k_program::editor::entry::{EntryKind, Field, FieldType, Phase, Value, encode_payload};
//! use rc2k_program::editor::mode::{DocumentSpec, ModeSpec, PickMode, ToolSpec};
//! use rc2k_program::editor::ops::Op;
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::{EditorMode, Handlers};
//! use rc2k_program::registration::InitIn;
//!
//! /// The kind of entry a pin is: the mod's own number for it.
//! const KIND_PIN: u16 = 1;
//! /// The tag of the pin's one field, its place, in an entry's payload.
//! const FIELD_AT: u16 = 1;
//!
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     // The mode, on the mod's own stages.
//!     let mut spec = ModeSpec::new("my_mod:pins", "Pins");
//!     // One document, `pins`, of at most 64 KB (its file's name, `pins/<target>.toml`, is
//!     // used on a course a builder makes; on a stage the entries stay in the session).
//!     spec.documents.push(DocumentSpec::new("pins", "pins/{target}.toml", 64 * 1024));
//!     // The entries it keeps: pins, at most 500, each with one field, a place on the course.
//!     let mut pin = EntryKind::new(KIND_PIN, "Pin", Phase::AfterBuild, "pins", 500);
//!     pin.fields.push(Field::new(FIELD_AT, "at", "Place", FieldType::Place, true));
//!     spec.kinds.push(pin);
//!     // One tool: a click picks a point of the ground.
//!     spec.tools.push(ToolSpec::new("put_pin", "Put a pin", PickMode::GroundPoint));
//!
//!     let mut mode = EditorMode::new(spec);
//!     // "Call `pin_tool` when the player uses the tool."
//!     mode.tool(pin_tool);
//!     let mut handlers = Handlers::new();
//!     handlers.editor_mode(mode);
//!     Ok(handlers)
//! }
//!
//! /// The handler of the mode's tool: a click on the ground adds a pin there.
//! fn pin_tool(tool: ToolIn) -> Result<Vec<Op>, Failure> {
//!     let ToolEvent::Click(click) = tool.event else {
//!         // Choosing the tool, putting it away, Enter and Escape change nothing.
//!         return Ok(Vec::new());
//!     };
//!     let Some(place) = click.place else {
//!         return Ok(vec![Op::Status { text: "click on the ground".into(), refused: true }]);
//!     };
//!     // The entry's payload: the value of each field, under the field's tag.
//!     let payload = encode_payload(&[(FIELD_AT, Value::Place(place))])?;
//!     Ok(vec![Op::Add { kind: KIND_PIN, payload }])
//! }
//!
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! # The modules
//!
//! | Module | Holds |
//! | --- | --- |
//! | [`mode`] | what a mode is: [`mode::ModeSpec`], its documents, tools, commands, panel sections, overlays |
//! | [`entry`] | the kinds of entry, their fields, and an entry's payload |
//! | [`keys`] | the keys a tool or command may take |
//! | [`event`] | the editor's events and the limits of each call |
//! | [`calls`] | what each event's handler is given |
//! | [`ops`] | the changes a handler answers with |
//! | [`query`] | the questions a handler may ask the game |
//! | [`overlay3`] | the drawings of an overlay |
//! | [`places`] | the places of the course the editor lists, marks on its map and goes to |
//! | [`build_in`] | what a course builder is given when the editor asks it for a mode's course |
//! | [`circle`], [`fade`] | helpers for places and the opacity of pictures |

pub mod build_in;
pub mod calls;
pub mod circle;
pub mod entry;
pub mod event;
pub mod fade;
pub mod keys;
pub mod mode;
pub mod ops;
pub mod overlay3;
pub mod places;
pub mod query;
