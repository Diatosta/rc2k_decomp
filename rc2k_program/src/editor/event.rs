//! The events the game calls a mod's editor handler for. All of them are of the presentation class:
//! the handler cannot change a race, and the only way it changes data is the op list of the events
//! that may return one (`may_return_ops`).

use crate::limits::*;
use alloc::vec::Vec;

/// An editor event. The codes are part of the API and never change or come back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u32)]
pub enum EditorEvent {
    /// The mode opens on a target.
    Open = 32,
    /// The text of a document is turned into entries.
    DocParse = 33,
    /// The entries are turned into the text of a document.
    DocWrite = 34,
    /// The active tool gets a click, a key, a confirm or a cancel.
    Tool = 35,
    /// A command runs.
    Command = 36,
    /// A popup's item is picked.
    MenuPick = 37,
    /// One of the editor's own edits is translated into entries.
    Translate = 38,
    /// A panel section's widgets are asked for.
    Panel = 39,
    /// A widget of a panel section changes.
    PanelEvent = 40,
    /// An overlay's world-space drawing is asked for.
    Overlay = 41,
}

/// What an event is allowed: instructions, milliseconds and bytes of output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorLimits {
    pub fuel: u64,
    pub millis: u32,
    pub output_bytes: usize,
}

impl EditorEvent {
    pub const ALL: [EditorEvent; 10] = [
        EditorEvent::Open,
        EditorEvent::DocParse,
        EditorEvent::DocWrite,
        EditorEvent::Tool,
        EditorEvent::Command,
        EditorEvent::MenuPick,
        EditorEvent::Translate,
        EditorEvent::Panel,
        EditorEvent::PanelEvent,
        EditorEvent::Overlay,
    ];

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<EditorEvent> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            EditorEvent::Open => "editor.open",
            EditorEvent::DocParse => "editor.doc_parse",
            EditorEvent::DocWrite => "editor.doc_write",
            EditorEvent::Tool => "editor.tool",
            EditorEvent::Command => "editor.command",
            EditorEvent::MenuPick => "editor.menu_pick",
            EditorEvent::Translate => "editor.translate",
            EditorEvent::Panel => "editor.panel",
            EditorEvent::PanelEvent => "editor.panel_event",
            EditorEvent::Overlay => "editor.overlay",
        }
    }

    /// Whether the reply may hold ops. The events of the document's codec, the panel's widgets
    /// and the overlays' drawings cannot: ops only answer what the player did.
    pub const fn may_return_ops(self) -> bool {
        matches!(
            self,
            EditorEvent::Open
                | EditorEvent::Tool
                | EditorEvent::Command
                | EditorEvent::MenuPick
                | EditorEvent::Translate
                | EditorEvent::PanelEvent
        )
    }

    /// Whether the event is the document's codec (its own allowance, no queries).
    pub const fn is_codec(self) -> bool {
        matches!(self, EditorEvent::DocParse | EditorEvent::DocWrite)
    }

    /// What a call of the event is held to.
    pub const fn limits(self) -> EditorLimits {
        let output_bytes = match self {
            // A document's text is the largest thing a handler returns.
            EditorEvent::DocWrite => MAX_EDITOR_DOCUMENT_BYTES as usize,
            _ => MAX_EDITOR_OUTPUT_BYTES,
        };
        match self {
            // A tool's edit made entries (a long fence is hundreds of faces' records and corners
            // written as text) takes what a document's text does.
            EditorEvent::DocParse | EditorEvent::DocWrite | EditorEvent::Translate => {
                EditorLimits {
                    fuel: EDITOR_FUEL_CODEC,
                    millis: EDITOR_MILLIS_CODEC,
                    output_bytes,
                }
            }
            EditorEvent::Overlay => EditorLimits {
                fuel: EDITOR_FUEL_OVERLAY,
                millis: EDITOR_MILLIS_OVERLAY,
                output_bytes,
            },
            _ => EditorLimits {
                fuel: EDITOR_FUEL_UI,
                millis: EDITOR_MILLIS_UI,
                output_bytes,
            },
        }
    }

    /// Every editor event's name, for the log and the manifest.
    pub fn names() -> Vec<&'static str> {
        Self::ALL.iter().map(|e| e.name()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_names_are_unique_and_do_not_meet_the_interface_events() {
        for (n, e) in EditorEvent::ALL.into_iter().enumerate() {
            assert_eq!(EditorEvent::from_code(e.code()), Some(e));
            assert!((32..48).contains(&e.code()));
            assert!(crate::event::Event::from_code(e.code()).is_none());
            for other in &EditorEvent::ALL[..n] {
                assert_ne!(other.code(), e.code());
                assert_ne!(other.name(), e.name());
            }
        }
        assert_eq!(EditorEvent::from_code(31), None);
        assert_eq!(EditorEvent::from_code(42), None);
    }

    #[test]
    fn only_the_players_actions_may_return_ops_and_the_codec_is_allowed_more() {
        assert!(!EditorEvent::DocParse.may_return_ops());
        assert!(!EditorEvent::Overlay.may_return_ops());
        assert!(!EditorEvent::Panel.may_return_ops());
        assert!(EditorEvent::Tool.may_return_ops());
        assert!(EditorEvent::DocWrite.limits().fuel > EditorEvent::Tool.limits().fuel);
        assert!(EditorEvent::Overlay.limits().fuel < EditorEvent::Tool.limits().fuel);
        assert!(EditorEvent::DocWrite.limits().output_bytes >= MAX_EDITOR_DOCUMENT_BYTES as usize);
        assert!(EditorEvent::DocParse.is_codec() && !EditorEvent::Open.is_codec());
        assert_eq!(EditorEvent::names().len(), EditorEvent::ALL.len());
    }
}
