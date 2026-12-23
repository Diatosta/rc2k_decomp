//! The events of the stage editor: when the game calls a mode's handler, and what each call may
//! spend.
//!
//! A program does not register these events one by one: it gives an
//! [`EditorMode`](crate::handlers::EditorMode) a function for each, and the crate calls the
//! right one. This list says when each event happens; [`EditorEvent::limits`] says what a call of
//! it is allowed.
//!
//! # Failures
//!
//! A call fails when its handler returns `Err`, panics, runs past its allowance
//! ([`EditorLimits`]) or answers what the game refuses (an op list that does not hold, a page or a
//! drawing that does not). A failed call changes nothing, and the editor's status bar says why.
//! A mode's handler that fails [`EDITOR_FAILURES_TO_STOP`] of its last [`EDITOR_FAILURE_WINDOW_CALLS`]
//! calls is switched off until the mods are read again, with a notice that names the mod. A trap
//! (a panic) or memory that runs out stops the whole program at once, as in any other call.
//!
//! An [`EditorEvent::Overlay`] call that runs out of time is not held against the handler: that
//! frame's drawing is skipped (the one before stays on the screen) and the next frame asks again.

use crate::limits::*;
use alloc::vec::Vec;

/// An event of the stage editor: something the player did in a mode, or something the editor
/// needs from it.
///
/// Each is handled by the [`EditorMode`](crate::handlers::EditorMode) method of the same name.
/// The codes are fixed and a code is never given to another event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum EditorEvent {
    /// The player opened the mode, once, after its documents were read
    /// ([`OpenIn`](super::calls::OpenIn)). Answers ops.
    Open = 32,
    /// The player chose one of the mode's tools, clicked with it, pressed Enter or Escape while
    /// it was active, or put it away ([`ToolIn`](super::calls::ToolIn)). Answers ops.
    Tool = 35,
    /// The player ran one of the mode's commands, by its key, its button or a menu
    /// ([`CommandIn`](super::calls::CommandIn)). Answers ops.
    Command = 36,
    /// The player picked an item of a popup menu the mode showed with
    /// [`Op::Popup`](super::ops::Op::Popup) ([`MenuPickIn`](super::calls::MenuPickIn)). Answers
    /// ops.
    MenuPick = 37,
    /// The player edited with one of the editor's own tools, and the mode takes that edit over
    /// ([`HostEdits`](super::mode::HostEdits)): the mode turns it into entries of its document
    /// ([`TranslateIn`](super::calls::TranslateIn)). Answers ops.
    Translate = 38,
    /// The editor shows one of the mode's panel sections and asks for its widgets
    /// ([`PanelIn`](super::calls::PanelIn)). Answers a [`Page`](crate::page::Page).
    Panel = 39,
    /// The player used a widget of one of the mode's panel sections
    /// ([`PanelEventIn`](super::calls::PanelEventIn)). Answers ops.
    PanelEvent = 40,
    /// One of the mode's overlays is on and its drawing is out of date
    /// ([`OverlayIn`](super::overlay3::OverlayIn)). Answers a drawing
    /// ([`Overlay3Cmd`](super::overlay3::Overlay3Cmd)).
    Overlay = 41,
    /// The editor needs the mode's places: the mode was opened, or its document or the course
    /// changed since they were last asked ([`PlacesIn`](super::places::PlacesIn)). Answers a list
    /// of [`ModePlace`](super::places::ModePlace)s.
    Places = 42,
}

/// What one call of an editor event may spend. Past any of it the call fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct EditorLimits {
    /// The most WebAssembly instructions the call may run.
    pub fuel: u64,
    /// The most milliseconds of processor time the call may run (the game's thread's, not the clock's).
    pub millis: u32,
    /// The most bytes of the call's answer.
    pub output_bytes: usize,
}

impl EditorEvent {
    /// Every editor event.
    #[doc(hidden)]
    pub const ALL: [EditorEvent; 9] = [
        EditorEvent::Open,
        EditorEvent::Tool,
        EditorEvent::Command,
        EditorEvent::MenuPick,
        EditorEvent::Translate,
        EditorEvent::Panel,
        EditorEvent::PanelEvent,
        EditorEvent::Overlay,
        EditorEvent::Places,
    ];

    /// The event's code.
    #[doc(hidden)]
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The event of a code.
    #[doc(hidden)]
    pub fn from_code(code: u32) -> Option<EditorEvent> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }

    /// The event's name, as the game's notices and log write it (`editor.tool`).
    pub const fn name(self) -> &'static str {
        match self {
            EditorEvent::Open => "editor.open",
            EditorEvent::Tool => "editor.tool",
            EditorEvent::Command => "editor.command",
            EditorEvent::MenuPick => "editor.menu_pick",
            EditorEvent::Translate => "editor.translate",
            EditorEvent::Panel => "editor.panel",
            EditorEvent::PanelEvent => "editor.panel_event",
            EditorEvent::Overlay => "editor.overlay",
            EditorEvent::Places => "editor.places",
        }
    }

    /// Whether the reply may hold ops. The panel's widgets, the overlays' drawings and the places cannot: ops only answer what the player did.
    #[doc(hidden)]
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

    /// What a call of the event may spend:
    ///
    /// | Event | Instructions | Milliseconds |
    /// | --- | --- | --- |
    /// | [`EditorEvent::Translate`] | [`EDITOR_FUEL_CODEC`] | [`EDITOR_MILLIS_CODEC`] |
    /// | [`EditorEvent::Overlay`] | [`EDITOR_FUEL_OVERLAY`] | [`EDITOR_MILLIS_OVERLAY`] |
    /// | the others | [`EDITOR_FUEL_UI`] | [`EDITOR_MILLIS_UI`] |
    ///
    /// The answer of every event is at most [`MAX_EDITOR_OUTPUT_BYTES`].
    pub const fn limits(self) -> EditorLimits {
        let output_bytes = MAX_EDITOR_OUTPUT_BYTES;
        match self {
            // A tool's edit made entries (a long fence is hundreds of faces' records and corners
            // written as text) takes what a document's text does.
            EditorEvent::Translate => EditorLimits {
                fuel: EDITOR_FUEL_CODEC,
                millis: EDITOR_MILLIS_CODEC,
                output_bytes,
            },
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
    #[doc(hidden)]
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
        assert_eq!(EditorEvent::from_code(43), None);
    }

    #[test]
    fn only_the_players_actions_may_return_ops_and_a_translation_is_allowed_more() {
        assert!(!EditorEvent::Overlay.may_return_ops());
        assert!(!EditorEvent::Panel.may_return_ops());
        assert!(!EditorEvent::Places.may_return_ops());
        assert!(EditorEvent::Tool.may_return_ops());
        assert!(EditorEvent::Translate.limits().fuel > EditorEvent::Tool.limits().fuel);
        assert!(EditorEvent::Overlay.limits().fuel < EditorEvent::Tool.limits().fuel);
        assert_eq!(EditorEvent::names().len(), EditorEvent::ALL.len());
    }
}
