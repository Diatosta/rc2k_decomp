//! What a mode is: [`ModeSpec`], with its documents, kinds of entry, tools, commands, panel
//! sections and overlays.
//!
//! A program describes each of its modes once, in `init`, and gives the description to
//! [`EditorMode::new`](crate::handlers::EditorMode::new). The game checks the whole description
//! when it starts the program; anything it refuses stops the program at its start, with a reason
//! that names the mode and what is wrong (for example "has the tool put of my_mod:pins on K, which
//! is kept by the editor's own keys"). Every limit is a constant of [`limits`](crate::limits).
//!
//! The ids a mode gives its tools, commands, panel sections and overlays are the program's own
//! names for them: the game passes them back in the calls ([`ToolIn::tool`](super::calls::ToolIn::tool),
//! [`CommandIn::command`](super::calls::CommandIn::command), ...). Each is a name of 1 to
//! [`MAX_NAME_BYTES`] letters, digits, `_` and `-`, used once in its list. The words the player reads
//! (labels, titles, hints) are plain text: no control characters and no characters that change the
//! direction of text.

use super::entry::EntryKind;
use super::keys::Key;
use super::places::PlacesSpec;
use crate::block::Fields;
#[cfg(doc)]
use crate::limits::*;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// A document of a mode: a file of the mod that keeps the mode's entries.
///
/// The game reads and writes the file itself, as TOML, one `[[entry]]` table for each entry (the
/// kind's number, then a key for each of its fields). A program never reads or writes the file:
/// it asks for the entries with [`EditorQuery::Document`](super::query::EditorQuery::Document) and
/// changes them with [`Op`](super::ops::Op)s.
///
/// The file is read when the mode opens and written when the player saves the editor (Ctrl+S).
/// On a mod in a folder it is written into the mod's folder; on a mod in an archive into the
/// player's own copy of the mod's files. The old file is kept beside it as `<name>.bak`. A file
/// that is not there is a document with no entries. On a stage of the mod's own
/// ([`ModeCourse::OwnStage`]) the document is not read from or written to a file: its entries stay
/// in the session, and saving says so.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DocumentSpec {
    /// The document's name, which [`EntryKind::document`] and
    /// [`EditorQuery::Document`](super::query::EditorQuery::Document) use: 1 to
    /// [`MAX_NAME_BYTES`] letters, digits, `_` and `-`, once in the mode.
    pub name: String,
    /// The file's path in the mod, with `{target}` once where the target's key goes:
    /// `markers/{target}.toml` is `markers/wales_fwd.toml` for the target `wales_fwd`. 1 to
    /// [`MAX_EDITOR_TEMPLATE_BYTES`] bytes of lower-case letters, digits and `_ - . /`, ending in
    /// `.toml`, with no empty part and no part that starts with a dot. Two documents of a mode may
    /// not have the same file.
    pub template: String,
    /// The most bytes of the file, 1 to [`MAX_EDITOR_DOCUMENT_BYTES`]. A save that would write
    /// more is refused.
    pub max_bytes: u32,
}

impl DocumentSpec {
    /// The document `name`, kept in the file made from `template`, of at most `max_bytes` bytes.
    pub fn new(
        name: impl Into<String>,
        template: impl Into<String>,
        max_bytes: u32,
    ) -> DocumentSpec {
        DocumentSpec {
            name: name.into(),
            template: template.into(),
            max_bytes,
        }
    }
}

/// What a click with a tool picks on the course, which [`ClickIn`](super::calls::ClickIn) then
/// holds. A face that is hidden in the editor, or taken away from the course, is never picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PickMode {
    /// Nothing of the course: the click holds only where on the screen it was.
    None,
    /// The face under the cursor, and the point of it the click met.
    Face,
    /// The face under the cursor, and the place of its corner nearest the click.
    CornerPlace,
    /// The point of the course the click met, with no face.
    GroundPoint,
}

impl PickMode {
    /// The pick's code.
    #[doc(hidden)]
    pub const fn code(self) -> u8 {
        match self {
            PickMode::None => 0,
            PickMode::Face => 1,
            PickMode::CornerPlace => 2,
            PickMode::GroundPoint => 3,
        }
    }

    /// The pick of a code.
    #[doc(hidden)]
    pub const fn from_code(code: u8) -> Option<PickMode> {
        match code {
            0 => Some(PickMode::None),
            1 => Some(PickMode::Face),
            2 => Some(PickMode::CornerPlace),
            3 => Some(PickMode::GroundPoint),
            _ => None,
        }
    }
}

/// A tool of the mode, on the editor's shelf.
///
/// One tool is in the player's hand at a time. While it is, each click on the course is told to
/// [`EditorMode::tool`](crate::handlers::EditorMode::tool) as a
/// [`ToolEvent::Click`](super::calls::ToolEvent::Click), and the tool stays in hand. A mode with
/// tools must give [`EditorMode::tool`](crate::handlers::EditorMode::tool) a function. At most
/// [`MAX_EDITOR_TOOLS`] a mode.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ToolSpec {
    /// The program's name for the tool ([`ToolIn::tool`](super::calls::ToolIn::tool)).
    pub id: String,
    /// The tool's name on the shelf, 1 to [`MAX_LABEL_CHARS`] characters.
    pub label: String,
    /// The key that takes the tool in hand, if any. It may not be one the editor keeps
    /// ([`keys`](super::keys)), nor the key of another tool or command of the mode.
    pub key: Option<Key>,
    /// What a click picks.
    pub pick: PickMode,
    /// The status bar's line when the tool is taken in hand, at most [`MAX_EDITOR_HINT_CHARS`]
    /// characters; may be empty.
    pub hint: String,
    /// The tooltip shown while the pointer rests on the tool's button, at most [`MAX_TIP_CHARS`] characters,
    /// one paragraph; may be empty (none).
    pub tip: String,
}

impl ToolSpec {
    /// The tool `id`, named `label` on the shelf, whose clicks pick what `pick` says: no key and
    /// no hint. Set the fields to change them.
    pub fn new(id: impl Into<String>, label: impl Into<String>, pick: PickMode) -> ToolSpec {
        ToolSpec {
            id: id.into(),
            label: label.into(),
            key: None,
            pick,
            hint: String::new(),
            tip: String::new(),
        }
    }
}

/// What must be selected for a command to run. Until it is, the command is greyed out and its
/// tooltip says what to pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum SelectionRule {
    /// Nothing: the command can always run.
    Anything,
    /// At least this many faces picked.
    Faces(u16),
    /// At least this many corner places picked.
    Places(u16),
    /// At least one entry of the document chosen (in the panel's list of entries).
    Entry,
}

impl SelectionRule {
    fn write(self, out: &mut Out) {
        match self {
            SelectionRule::Anything => out.u8(0).u16(0),
            SelectionRule::Faces(n) => out.u8(1).u16(n),
            SelectionRule::Places(n) => out.u8(2).u16(n),
            SelectionRule::Entry => out.u8(3).u16(0),
        };
    }

    fn read(f: &mut Fields<'_>) -> Option<SelectionRule> {
        let code = f.u8()?;
        let n = f.u16()?;
        match (code, n) {
            (0, 0) => Some(SelectionRule::Anything),
            (1, _) => Some(SelectionRule::Faces(n)),
            (2, _) => Some(SelectionRule::Places(n)),
            (3, 0) => Some(SelectionRule::Entry),
            _ => None,
        }
    }
}

/// A command of the mode: something done at once, by its key, from the editor's menu, its
/// command palette (Ctrl+Space) or its right-click menu.
///
/// Running it calls [`EditorMode::command`](crate::handlers::EditorMode::command), which a mode
/// with commands must give a function. At most [`MAX_EDITOR_COMMANDS`] a mode.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CommandSpec {
    /// The program's name for the command ([`CommandIn::command`](super::calls::CommandIn::command)).
    pub id: String,
    /// The command's name in the menus, 1 to [`MAX_LABEL_CHARS`] characters.
    pub label: String,
    /// The key that runs the command, if any. It may not be one the editor keeps
    /// ([`keys`](super::keys)), nor the key of another tool or command of the mode.
    pub key: Option<Key>,
    /// What must be selected for the command to run.
    pub enabled_when: SelectionRule,
    /// The tooltip shown while the pointer rests on the command's menu entry and button, at most [`MAX_TIP_CHARS`] characters,
    /// one paragraph; may be empty (none).
    pub tip: String,
}

impl CommandSpec {
    /// The command `id`, named `label` in the menus: no key, and it can always run. Set the
    /// fields to change them.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CommandSpec {
        CommandSpec {
            id: id.into(),
            label: label.into(),
            key: None,
            enabled_when: SelectionRule::Anything,
            tip: String::new(),
        }
    }
}

/// When a panel section of the mode shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PanelWhen {
    /// Whenever the mode is open.
    Always,
    /// While at least one face is picked.
    Faces,
    /// While at least one corner place is picked.
    Places,
    /// While at least one entry of the document is chosen.
    Entry,
}

impl PanelWhen {
    const fn code(self) -> u8 {
        match self {
            PanelWhen::Always => 0,
            PanelWhen::Faces => 1,
            PanelWhen::Places => 2,
            PanelWhen::Entry => 3,
        }
    }

    const fn from_code(code: u8) -> Option<PanelWhen> {
        match code {
            0 => Some(PanelWhen::Always),
            1 => Some(PanelWhen::Faces),
            2 => Some(PanelWhen::Places),
            3 => Some(PanelWhen::Entry),
            _ => None,
        }
    }
}

/// A section of the editor's item panel that the mode fills with widgets.
///
/// While the section shows, the game asks [`EditorMode::panel`](crate::handlers::EditorMode::panel)
/// for its widgets (a [`Page`](crate::page::Page)) whenever the document, the selection or the
/// chosen entries changed since it last asked, and after each use of one of its widgets, which
/// [`EditorMode::panel_event`](crate::handlers::EditorMode::panel_event) is told. A mode with
/// panel sections must give [`EditorMode::panel`](crate::handlers::EditorMode::panel) a function.
/// At most [`MAX_EDITOR_PANELS`] a mode.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PanelSpec {
    /// The program's name for the section ([`PanelIn::section`](super::calls::PanelIn::section)).
    pub id: String,
    /// The section's title, 1 to [`MAX_LABEL_CHARS`] characters. The panel shows it after the
    /// mod's name: "Mod *name* - *title*".
    pub title: String,
    /// When the section shows.
    pub when: PanelWhen,
    /// Where the section is among the mode's sections: smaller first.
    pub order: u8,
}

impl PanelSpec {
    /// The section `id`, titled `title`, shown when `when` says, first in the order (0). Set the
    /// fields to change them.
    pub fn new(id: impl Into<String>, title: impl Into<String>, when: PanelWhen) -> PanelSpec {
        PanelSpec {
            id: id.into(),
            title: title.into(),
            when,
            order: 0,
        }
    }
}

/// How long an overlay's drawing stays good: until then the game keeps drawing it each frame
/// without asking the program again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum OverlayValidity {
    /// Until the course or the document changes.
    Static,
    /// Until one of the changes the bits name: [`CHANGE_DOCUMENT`], [`CHANGE_SELECTION`],
    /// [`CHANGE_COURSE`], or-ed together. Another bit stops the program at its start. With no bit
    /// the drawing is kept whatever changes.
    UntilChange(u8),
    /// Until the course or the document changes, or the editor's camera is more than this many
    /// metres from where it was when the drawing was made.
    Camera(u16),
    /// Asked for again every frame.
    Every,
}

/// A bit of [`OverlayValidity::UntilChange`]: an entry of the document added, changed or taken
/// away.
pub const CHANGE_DOCUMENT: u8 = 1;
/// A bit of [`OverlayValidity::UntilChange`]: the faces or corner places picked changed.
pub const CHANGE_SELECTION: u8 = 2;
/// A bit of [`OverlayValidity::UntilChange`]: the course changed (a build, an edit of its faces).
pub const CHANGE_COURSE: u8 = 4;

/// An overlay of the mode: a drawing over the course in the editor's view, which the player
/// switches on and off in the editor's list of overlays.
///
/// While it is on, the game asks [`EditorMode::overlay`](crate::handlers::EditorMode::overlay)
/// for the drawing when it has none that is still good ([`OverlayValidity`]). A mode with overlays
/// must give [`EditorMode::overlay`](crate::handlers::EditorMode::overlay) a function. At most
/// [`MAX_EDITOR_OVERLAYS`] a mode.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct OverlaySpec {
    /// The program's name for the overlay ([`OverlayIn::id`](super::overlay3::OverlayIn::id)).
    pub id: String,
    /// The overlay's name in the editor's list, 1 to [`MAX_LABEL_CHARS`] characters.
    pub label: String,
    /// Whether the overlay is on when the mode opens the first time; after that the player's
    /// choice is kept.
    pub default_on: bool,
    /// How long a drawing stays good.
    pub valid_for: OverlayValidity,
    /// The tooltip shown while the pointer rests on the overlay's switch, at most [`MAX_TIP_CHARS`] characters,
    /// one paragraph; may be empty (none).
    pub tip: String,
}

impl OverlaySpec {
    /// The overlay `id`, named `label` in the list, whose drawing is good for as long as
    /// `valid_for` says; off until the player switches it on. Set the fields to change them.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        valid_for: OverlayValidity,
    ) -> OverlaySpec {
        OverlaySpec {
            id: id.into(),
            label: label.into(),
            default_on: false,
            valid_for,
            tip: String::new(),
        }
    }
}

/// The edits of the editor's own tools that the mode takes over, on a course a builder makes: a
/// set of the bits below, or-ed together.
///
/// On a course a builder makes ([`ModeCourse::Built`], [`ModeCourse::BuiltInTwoPhases`]) the
/// editor's own tools cannot change the course itself: the course is what the builder makes of
/// the document. For each edit the mode takes over, the game calls
/// [`EditorMode::translate`](crate::handlers::EditorMode::translate) with what the player did
/// ([`HostEditIn`](super::calls::HostEditIn)), and the program answers with the entries that make
/// it. An edit the mode does not take over is refused with "not changed: this course is built by
/// a mod's program". A mode that takes any edit over must give
/// [`EditorMode::translate`](crate::handlers::EditorMode::translate) a function, and a mode on a
/// stage of its own ([`ModeCourse::OwnStage`]) takes none (the editor's tools change the stage
/// itself there).
///
/// ```
/// use rc2k_program::editor::mode::HostEdits;
///
/// // The mode makes entries of the faces the player takes away and of the textures put on.
/// let edits = HostEdits(HostEdits::HIDE | HostEdits::TEXTURE);
/// assert!(edits.takes(HostEdits::HIDE));
/// assert!(!edits.takes(HostEdits::LIGHT));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostEdits(pub u16);

impl HostEdits {
    /// Moving corners (the item panel's coordinates, the arrow keys, G) and merging them
    /// (Ctrl+J), and the Sculpt tool's strokes (ground raised and lowered).
    pub const MOVE_CORNERS: u16 = 1;
    /// Taking faces away (Del).
    pub const HIDE: u16 = 2;
    /// Putting a texture of the course's table on faces.
    pub const TEXTURE: u16 = 4;
    /// The faces the editor's tools lay (New face, New wall, the line tools), with the switches
    /// those tools change on the faces beside them.
    pub const ADD_FACES: u16 = 8;
    /// Objects: put, moved, turned, leant, sized and taken away.
    pub const OBJECTS: u16 = 16;
    /// The switches of faces (solid wall, no driving, wet surface).
    pub const SWITCHES: u16 = 32;
    /// The light of corners (the item panel's Set, Darken and Lighten).
    pub const LIGHT: u16 = 64;
    /// The picture over a face's own: its texture and its opacity at the corners.
    pub const OVER: u16 = 128;
    /// The knife: faces cut in two along a line drawn over the view.
    pub const CUT: u16 = 256;
    /// Split: faces given points of their own where they share corners with faces not picked.
    pub const SPLIT: u16 = 512;
    /// The lamp light of corners (the item panel's Lamp light, set and cleared).
    pub const LAMP: u16 = 1024;
    /// Whole looks given faces in one step (the Face tool's Light shaft): their pictures, type
    /// bytes, switches and the opacity of the picture over at their corners.
    pub const LOOKS: u16 = 2048;
    /// Every edit above.
    pub const ALL: u16 = 4095;

    /// Whether the set holds the edit `edit` (one of the bits above).
    pub const fn takes(self, edit: u16) -> bool {
        self.0 & edit != 0
    }

    /// Each edit of the set in a few words, as the editor tells a player what a mode takes, in
    /// the order of the bits.
    pub fn words(self) -> impl Iterator<Item = &'static str> {
        const WORDS: [(u16, &str); 12] = [
            (
                HostEdits::MOVE_CORNERS,
                "moving and merging corners, sculpting",
            ),
            (HostEdits::HIDE, "deleting faces (Del)"),
            (HostEdits::TEXTURE, "textures and how pictures lie"),
            (HostEdits::ADD_FACES, "new faces, walls and lines"),
            (HostEdits::OBJECTS, "objects"),
            (HostEdits::SWITCHES, "face switches"),
            (HostEdits::LIGHT, "light"),
            (HostEdits::OVER, "the picture over"),
            (HostEdits::CUT, "the knife"),
            (HostEdits::SPLIT, "splitting faces off"),
            (HostEdits::LAMP, "lamp light"),
            (HostEdits::LOOKS, "light shafts"),
        ];
        WORDS
            .into_iter()
            .filter(move |&(bit, _)| self.takes(bit))
            .map(|(_, words)| words)
    }
}

/// The course a mode works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ModeCourse {
    /// A stage of the mod's own (a folder `stages/<name>/` of the mod), opened in the stage
    /// editor: the mode is on the editor's shelf there. The document's entries stay in the
    /// session ([`DocumentSpec`]).
    OwnStage,
    /// The course the mod's course builder builds for a drive of one of the mod's rallies. The
    /// mode is opened on a target (the drive's document) by
    /// [`Action::OpenEditor`](crate::action::Action::OpenEditor) or from the editor's list of
    /// courses. The game asks the builder for the whole course once, with the document's entries
    /// ([`EditorBuildIn`](super::build_in::EditorBuildIn)); a change of an entry
    /// that takes part in the build ([`Phase::BeforeBuild`](super::entry::Phase::BeforeBuild))
    /// shows the next time the editor opens. The mode may not have kinds of
    /// [`Phase::AfterBuild`](super::entry::Phase::AfterBuild).
    Built,
    /// As [`ModeCourse::Built`], and the builder has a quick second phase: after each change of an
    /// entry of [`Phase::AfterBuild`](super::entry::Phase::AfterBuild), the game asks the
    /// builder again with the first phase's course and those entries, and shows the course it
    /// answers.
    BuiltInTwoPhases,
}

impl ModeCourse {
    const fn code(self) -> u8 {
        match self {
            ModeCourse::OwnStage => 0,
            ModeCourse::Built => 1,
            ModeCourse::BuiltInTwoPhases => 2,
        }
    }

    const fn from_code(code: u8) -> Option<ModeCourse> {
        match code {
            0 => Some(ModeCourse::OwnStage),
            1 => Some(ModeCourse::Built),
            2 => Some(ModeCourse::BuiltInTwoPhases),
            _ => None,
        }
    }

    /// Whether the course is one the mod's course builder builds.
    pub const fn is_built(self) -> bool {
        !matches!(self, ModeCourse::OwnStage)
    }
}

/// A mode of the stage editor: what it works on, what it keeps and what the editor shows for it.
///
/// Make one with [`ModeSpec::new`], set the fields it needs, and give it to
/// [`EditorMode::new`](crate::handlers::EditorMode::new). The [module's page](self) says what the
/// game checks; [the editor's page](super) has a whole mode.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ModeSpec {
    /// The mode's id: the mod's id, a colon and a name (`my_mod:pins`), at most [`MAX_ID_BYTES`]
    /// bytes of lower-case letters, digits and `_ . : / -`, once among the program's modes.
    /// [`Action::OpenEditor`](crate::action::Action::OpenEditor) names a mode by it.
    pub id: String,
    /// The mode's name on the editor's shelf, 1 to [`MAX_LABEL_CHARS`] characters.
    pub label: String,
    /// What the editor's help shows for the mode: at most [`MAX_EDITOR_HELP_CHARS`] characters, new
    /// lines allowed; may be empty.
    pub help: String,
    /// The course the mode works on.
    pub course: ModeCourse,
    /// The number the game calls the mode's handler by: [`Handlers::editor_mode`](crate::handlers::Handlers::editor_mode)
    /// sets it.
    #[doc(hidden)]
    pub handler: u32,
    /// The mode's documents, at most [`MAX_EDITOR_DOCUMENTS`].
    pub documents: Vec<DocumentSpec>,
    /// The kinds of entry the documents hold, at most [`MAX_EDITOR_KINDS`], each kind's number
    /// once.
    pub kinds: Vec<EntryKind>,
    /// The mode's tools.
    pub tools: Vec<ToolSpec>,
    /// The mode's commands.
    pub commands: Vec<CommandSpec>,
    /// The mode's sections of the item panel.
    pub panels: Vec<PanelSpec>,
    /// The mode's overlays.
    pub overlays: Vec<OverlaySpec>,
    /// The edits of the editor's own tools the mode takes over.
    pub host_edits: HostEdits,
    /// Whether the mode has places for the player to go to, and the title of their list
    /// ([`places`](super::places)): `None` for none.
    pub places: Option<PlacesSpec>,
}

impl ModeSpec {
    /// The mode `id` (`modid:name`), named `label` on the shelf, on a stage of the mod's own
    /// ([`ModeCourse::OwnStage`]): no help, documents, kinds, tools, commands, panel sections or
    /// overlays, none of the editor's own edits taken over and no places. Set the fields to change them.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> ModeSpec {
        ModeSpec {
            id: id.into(),
            label: label.into(),
            help: String::new(),
            course: ModeCourse::OwnStage,
            handler: 0,
            documents: Vec::new(),
            kinds: Vec::new(),
            tools: Vec::new(),
            commands: Vec::new(),
            panels: Vec::new(),
            overlays: Vec::new(),
            host_edits: HostEdits::default(),
            places: None,
        }
    }
}

fn write_key(out: &mut Out, key: &Option<Key>) {
    match key {
        None => {
            out.bool(false);
        }
        Some(key) => {
            out.bool(true);
            key.write(out);
        }
    }
}

fn read_key(f: &mut Fields<'_>) -> Option<Option<Key>> {
    if f.bool()? {
        Key::read(f).map(Some)
    } else {
        Some(None)
    }
}

/// A count of items read from `f`, each at least `least` bytes: a count that cannot fit in what is
/// left is refused, so a lying count reserves nothing.
fn count(f: &mut Fields<'_>, least: usize) -> Option<usize> {
    let n = usize::from(f.u16()?);
    (n * least <= f.left()).then_some(n)
}

impl ModeSpec {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.id)
            .text(&self.label)
            .text(&self.help)
            .u8(self.course.code())
            .u32(self.handler)
            .u16(self.host_edits.0);
        out.count(self.documents.len());
        for d in &self.documents {
            out.text(&d.name).text(&d.template).u32(d.max_bytes);
        }
        out.count(self.kinds.len());
        for kind in &self.kinds {
            kind.write(out);
        }
        out.count(self.tools.len());
        for t in &self.tools {
            out.text(&t.id).text(&t.label);
            write_key(out, &t.key);
            out.u8(t.pick.code()).text(&t.hint).text(&t.tip);
        }
        out.count(self.commands.len());
        for c in &self.commands {
            out.text(&c.id).text(&c.label);
            write_key(out, &c.key);
            c.enabled_when.write(out);
            out.text(&c.tip);
        }
        out.count(self.panels.len());
        for p in &self.panels {
            out.text(&p.id).text(&p.title).u8(p.when.code()).u8(p.order);
        }
        out.count(self.overlays.len());
        for o in &self.overlays {
            out.text(&o.id)
                .text(&o.label)
                .text(&o.tip)
                .bool(o.default_on);
            match o.valid_for {
                OverlayValidity::Static => out.u8(0).u16(0),
                OverlayValidity::UntilChange(mask) => out.u8(1).u16(u16::from(mask)),
                OverlayValidity::Camera(radius) => out.u8(2).u16(radius),
                OverlayValidity::Every => out.u8(3).u16(0),
            };
        }
        match &self.places {
            None => {
                out.bool(false);
            }
            Some(places) => {
                out.bool(true).text(&places.title);
            }
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ModeSpec> {
        let id = String::from(f.text()?);
        let label = String::from(f.text()?);
        let help = String::from(f.text()?);
        let course = ModeCourse::from_code(f.u8()?)?;
        let handler = f.u32()?;
        let host_edits = HostEdits(f.u16()?);
        let mut documents = Vec::new();
        for _ in 0..count(f, 10)? {
            documents.push(DocumentSpec {
                name: String::from(f.text()?),
                template: String::from(f.text()?),
                max_bytes: f.u32()?,
            });
        }
        let mut kinds = Vec::new();
        for _ in 0..count(f, 13)? {
            kinds.push(EntryKind::read(f)?);
        }
        let mut tools = Vec::new();
        for _ in 0..count(f, 8)? {
            tools.push(ToolSpec {
                id: String::from(f.text()?),
                label: String::from(f.text()?),
                key: read_key(f)?,
                pick: PickMode::from_code(f.u8()?)?,
                hint: String::from(f.text()?),
                tip: String::from(f.text()?),
            });
        }
        let mut commands = Vec::new();
        for _ in 0..count(f, 8)? {
            commands.push(CommandSpec {
                id: String::from(f.text()?),
                label: String::from(f.text()?),
                key: read_key(f)?,
                enabled_when: SelectionRule::read(f)?,
                tip: String::from(f.text()?),
            });
        }
        let mut panels = Vec::new();
        for _ in 0..count(f, 6)? {
            panels.push(PanelSpec {
                id: String::from(f.text()?),
                title: String::from(f.text()?),
                when: PanelWhen::from_code(f.u8()?)?,
                order: f.u8()?,
            });
        }
        let mut overlays = Vec::new();
        for _ in 0..count(f, 8)? {
            let id = String::from(f.text()?);
            let label = String::from(f.text()?);
            let tip = String::from(f.text()?);
            let default_on = f.bool()?;
            let code = f.u8()?;
            let n = f.u16()?;
            let valid_for = match (code, n) {
                (0, 0) => OverlayValidity::Static,
                (1, mask) => OverlayValidity::UntilChange(u8::try_from(mask).ok()?),
                (2, radius) => OverlayValidity::Camera(radius),
                (3, 0) => OverlayValidity::Every,
                _ => return None,
            };
            overlays.push(OverlaySpec {
                id,
                label,
                default_on,
                valid_for,
                tip,
            });
        }
        let places = if f.bool()? {
            Some(PlacesSpec {
                title: String::from(f.text()?),
            })
        } else {
            None
        };
        Some(ModeSpec {
            id,
            label,
            help,
            course,
            handler,
            documents,
            kinds,
            tools,
            commands,
            panels,
            overlays,
            host_edits,
            places,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::editor::keys::{CTRL, KeyCode};
    use crate::wire::Rec;
    use alloc::vec;

    pub(crate) fn sample_mode() -> ModeSpec {
        ModeSpec {
            id: "joins:edit".into(),
            label: "Edit the joins".into(),
            help: "Edits the joins of a rally.".into(),
            course: ModeCourse::BuiltInTwoPhases,
            handler: 3,
            documents: vec![DocumentSpec {
                name: "joins".into(),
                template: "joins/{target}.toml".into(),
                max_bytes: 1 << 20,
            }],
            kinds: vec![crate::editor::entry::tests::sample_kind()],
            tools: vec![ToolSpec {
                id: "pick".into(),
                label: "Pick a face".into(),
                key: Some(Key::plain(b'J')),
                pick: PickMode::Face,
                hint: "Click a face".into(),
                tip: "Picks the face you click.".into(),
            }],
            commands: vec![CommandSpec {
                id: "merge".into(),
                label: "Merge".into(),
                key: Some(Key::with(KeyCode::Char(b'J'), CTRL)),
                enabled_when: SelectionRule::Faces(2),
                tip: "Merges the picked faces into one entry.".into(),
            }],
            panels: vec![PanelSpec {
                id: "info".into(),
                title: "Join".into(),
                when: PanelWhen::Faces,
                order: 3,
            }],
            overlays: vec![
                OverlaySpec {
                    id: "entries".into(),
                    label: "Entries".into(),
                    default_on: true,
                    valid_for: OverlayValidity::UntilChange(CHANGE_DOCUMENT | CHANGE_COURSE),
                    tip: "Marks the faces the entries name.".into(),
                },
                OverlaySpec {
                    id: "near".into(),
                    label: "Near".into(),
                    default_on: false,
                    valid_for: OverlayValidity::Camera(50),
                    tip: String::new(),
                },
            ],
            host_edits: HostEdits(HostEdits::MOVE_CORNERS | HostEdits::HIDE),
            places: Some(PlacesSpec::new("Joins")),
        }
    }

    #[test]
    fn a_mode_round_trips_and_every_cut_is_refused() {
        let mode = sample_mode();
        let mut out = Out::new(1);
        mode.write(&mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(ModeSpec::read(&mut rec.fields), Some(mode));
        assert!(rec.ends(1));
        for cut in 2..bytes.len() {
            let mut rec = Rec::open(&bytes[..cut]).unwrap();
            assert_eq!(ModeSpec::read(&mut rec.fields), None, "cut at {cut}");
        }
    }

    #[test]
    fn host_edit_bits_are_a_set() {
        assert!(HostEdits(HostEdits::ALL).takes(HostEdits::OVER));
        assert!(!HostEdits(HostEdits::LIGHT).takes(HostEdits::OVER));
        assert!(HostEdits(HostEdits::SWITCHES).takes(HostEdits::SWITCHES));
        assert!(HostEdits(3).takes(HostEdits::HIDE));
        assert!(!HostEdits(1).takes(HostEdits::HIDE));
    }

    #[test]
    fn every_host_edit_bit_has_its_words_and_a_set_names_only_its_own() {
        assert_eq!(HostEdits(HostEdits::ALL).words().count(), 12);
        assert_eq!(HostEdits(0).words().count(), 0);
        let some: alloc::vec::Vec<&str> = HostEdits(HostEdits::HIDE | HostEdits::LOOKS)
            .words()
            .collect();
        assert_eq!(some, ["deleting faces (Del)", "light shafts"]);
        // Every bit of ALL is one of the twelve.
        assert_eq!(HostEdits::ALL.count_ones(), 12);
    }
}
