//! The editor mode a mod's program offers, as the editor holds it while it is open: the mode's
//! document (kept here, not by the program), the tool that is up, the sections of the Item panel
//! and what the player has asked for that the next frame answers with a call of the program.
//! The calls and the drawing are `mod_ui`; the rules are `rc2k_core`.

use rc2k_core::stage_edit::document::{Document, Home, Schema};
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::timeline::{Owner, Timeline};
use rc2k_program::editor::calls::HostEditIn;
use rc2k_program::editor::mode::ModeSpec;
use rc2k_program::editor::ops::PopupItem;
use rc2k_program::page::{Page, PageValue};
use std::collections::HashMap;
use std::sync::Arc;

/// A mode a mod registered, that the player may open.
#[derive(Clone, Debug)]
pub struct Available {
    pub mod_id: String,
    pub mod_name: String,
    pub spec: ModeSpec,
}

/// What the program last gave for one section of the Item panel, and what it was made for.
#[derive(Debug, Default)]
pub struct Section {
    pub page: Option<Page>,
    /// The document's and the selection's counts, and the entries chosen, the page was asked for.
    pub made_for: Option<(u32, u32, Vec<u32>)>,
    /// Why the last call came to nothing.
    pub failure: Option<String>,
}

/// A mode that is open: its document and what is up.
pub struct OpenMode {
    pub mod_id: String,
    pub mod_name: String,
    pub spec: ModeSpec,
    pub document: Document,
    /// The key of what is edited (the file name of a document is made with it).
    pub target: String,
    /// The mod tool that is up, by its number in the mode.
    pub tool: Option<usize>,
    /// A section for each panel of the mode.
    pub sections: Vec<Section>,
    /// The entries chosen in the Entries section, by id.
    pub chosen: Vec<u32>,
    /// A text field of an entry being typed: the entry, the field's tag and what is typed.
    pub typing: Option<(u32, u16, String)>,
    /// The command that asked for the popup that is up.
    pub popup_for: Option<String>,
    /// The entries the last build left out because they did not apply, with the program's reason;
    /// the Entries section shows them in red.
    pub skipped: HashMap<u32, String>,
    /// Why the mod's documents could not be read when the mode opened, when they could not: the
    /// document then starts empty and is not saved, so the files that could not be read are not
    /// written over.
    pub unread: Option<String>,
}

impl OpenMode {
    /// A mode opened with an empty document.
    pub fn new(
        available: &Available,
        target: String,
    ) -> Result<OpenMode, rc2k_core::stage_edit::EditError> {
        let schema = Schema::from_mode(&available.spec)?;
        Ok(OpenMode {
            mod_id: available.mod_id.clone(),
            mod_name: available.mod_name.clone(),
            sections: available
                .spec
                .panels
                .iter()
                .map(|_| Section::default())
                .collect(),
            spec: available.spec.clone(),
            document: Document::new(schema, Home::ModFolder),
            target,
            tool: None,
            chosen: Vec::new(),
            typing: None,
            popup_for: None,
            skipped: HashMap::new(),
            unread: None,
        })
    }

    /// The document's change count, as a call's input holds it.
    pub fn document_revision(&self) -> u32 {
        self.document.revision() as u32
    }
}

/// A popup a command asked for, at the mouse.
#[derive(Clone, Debug)]
pub struct Popup {
    pub items: Vec<PopupItem>,
    /// The popup is to be opened by the next frame.
    pub fresh: bool,
}

/// What the player did that the program is to be told about; the next frame calls it.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Open the available mode of this number.
    Open(usize),
    /// Close the open mode.
    Close,
    /// Choose the mod tool of this number.
    Tool(usize),
    /// A click in the scene with the mod tool: the window's pixels and the modifier bits.
    Click {
        at: [f32; 2],
        modifiers: u8,
    },
    /// A click at a place of the game's screen (the gamepad's): its pixels.
    GameClick {
        at: [f32; 2],
    },
    Confirm,
    Cancel,
    /// Run the command of this number.
    Command {
        index: usize,
        modifiers: u8,
    },
    /// An item of the popup was picked.
    PopupPick(u32),
    /// One of the editor's own edits of faces, which the open mode takes over: its program turns it
    /// into entries.
    HostEdit(HostEditIn),
    /// The calls of the edit being laid (`host_edits::Job`) are all asked: its steps are joined.
    LaidDone,
    /// A widget of the section of this number changed.
    Panel {
        section: usize,
        token: u32,
        value: PageValue,
    },
}

/// The editor's hold on the mods' modes.
#[derive(Default)]
pub struct ModState {
    /// Which put of the mods' programs `available` is of.
    pub generation: Option<u64>,
    pub available: Vec<Available>,
    pub open: Option<OpenMode>,
    pub requests: Vec<Request>,
    pub popup: Option<Popup>,
    /// The stage's steps and the document's steps in one order, for undo and redo.
    pub timeline: Timeline,
    /// How many steps the stage's session had when last looked at.
    pub stage_steps: usize,
    /// The course as the program's calls see it, kept while the course does not change.
    pub image_cache: Option<(u32, Arc<CourseImage>)>,
}

impl ModState {
    /// Whether the open mode's document has entries that are not saved.
    pub fn document_dirty(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|m| m.document.is_any_dirty())
    }

    /// Notes the stage's steps made since the last look (the session has `now` in all).
    pub fn track(&mut self, now: usize) {
        if self.open.is_some() && now > self.stage_steps {
            self.timeline
                .made_many(Owner::Stage, now - self.stage_steps);
        }
        self.stage_steps = now;
    }

    /// Whose step undo takes back, if a mode is open and has steps in the timeline.
    pub fn undo_owner(&self) -> Option<Owner> {
        self.open.as_ref()?;
        self.timeline.next_undo()
    }

    /// Whose step redo does again.
    pub fn redo_owner(&self) -> Option<Owner> {
        self.open.as_ref()?;
        self.timeline.next_redo()
    }

    /// The course image for a call, made again only when the course has changed.
    pub fn course(&mut self, revision: u32, image: &CourseImage) -> Arc<CourseImage> {
        if let Some((at, kept)) = &self.image_cache
            && *at == revision
        {
            return kept.clone();
        }
        let made = Arc::new(image.clone());
        self.image_cache = Some((revision, made.clone()));
        made
    }
}
