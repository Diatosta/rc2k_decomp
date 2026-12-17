//! What a mod's program registers to extend the stage editor: a mode (a course source and its
//! documents) with its entry kinds, tools, commands, panel sections and overlays. Registration is
//! data returned by `rc2k_init`; the game checks all of it (`rc2k_core::programs::editor`).

use super::entry::EntryKind;
use super::keys::Key;
use crate::block::Fields;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// How a document's file is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum DocumentFormat {
    /// UTF-8 text (no NUL): `.toml`, `.txt`, `.json`.
    Text,
}

/// A document of a mode: a file the mode's entries are kept in. The file's format is the mod's:
/// its parse and write handlers turn the text into entries and back.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DocumentSpec {
    /// The name entry kinds refer to.
    pub name: String,
    /// The file's path inside the mod's data area, with `{target}` for the target's key
    /// (`joins/{target}.toml`).
    pub template: String,
    pub format: DocumentFormat,
    /// The most bytes of the file.
    pub max_bytes: u32,
}

impl DocumentSpec {
    /// A text document named `name`, kept in a file made from `template`, of at most `max_bytes`
    /// bytes.
    pub fn new(
        name: impl Into<String>,
        template: impl Into<String>,
        max_bytes: u32,
    ) -> DocumentSpec {
        DocumentSpec {
            name: name.into(),
            template: template.into(),
            format: DocumentFormat::Text,
            max_bytes,
        }
    }
}

/// What a tool picks with a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PickMode {
    None,
    Face,
    CornerPlace,
    GroundPoint,
}

impl PickMode {
    pub const fn code(self) -> u8 {
        match self {
            PickMode::None => 0,
            PickMode::Face => 1,
            PickMode::CornerPlace => 2,
            PickMode::GroundPoint => 3,
        }
    }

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

/// A tool the shelf shows; one is active at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ToolSpec {
    pub id: String,
    pub label: String,
    pub key: Option<Key>,
    pub pick: PickMode,
    /// The status bar's line while the tool is active.
    pub hint: String,
}

impl ToolSpec {
    /// A tool with the id `id` and the words `label` that picks what `pick` says: no key, no
    /// hint, one pick at a time. Set the fields to change it.
    pub fn new(id: impl Into<String>, label: impl Into<String>, pick: PickMode) -> ToolSpec {
        ToolSpec {
            id: id.into(),
            label: label.into(),
            key: None,
            pick,
            hint: String::new(),
        }
    }
}

/// What a command needs selected to be enabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum SelectionRule {
    Anything,
    /// At least this many faces.
    Faces(u16),
    /// At least this many corner places.
    Places(u16),
    /// An entry.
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

/// A one-shot action with a label and, perhaps, a key.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CommandSpec {
    pub id: String,
    pub label: String,
    pub key: Option<Key>,
    pub enabled_when: SelectionRule,
}

impl CommandSpec {
    /// A command with the id `id` and the words `label`: no key, and enabled whatever is
    /// selected. Set the fields to change it.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CommandSpec {
        CommandSpec {
            id: id.into(),
            label: label.into(),
            key: None,
            enabled_when: SelectionRule::Anything,
        }
    }
}

/// When a panel section shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PanelWhen {
    Always,
    Faces,
    Places,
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

/// A section of the item panel the mod fills.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PanelSpec {
    pub id: String,
    pub title: String,
    pub when: PanelWhen,
    /// Smaller first.
    pub order: u8,
}

impl PanelSpec {
    /// A panel section with the id `id` and the title `title`, shown when `when` says, first in
    /// the order (0). Set the fields to change it.
    pub fn new(id: impl Into<String>, title: impl Into<String>, when: PanelWhen) -> PanelSpec {
        PanelSpec {
            id: id.into(),
            title: title.into(),
            when,
            order: 0,
        }
    }
}

/// How long an overlay's drawing stays good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum OverlayValidity {
    /// Until the course or the document changes.
    Static,
    /// Until one of these changes: bit 0 the document, bit 1 the selection, bit 2 the course.
    UntilChange(u8),
    /// While the camera is within this many metres of where it was.
    Camera(u16),
    /// Asked again every frame.
    Every,
}

/// The bits of `OverlayValidity::UntilChange`.
pub const CHANGE_DOCUMENT: u8 = 1;
pub const CHANGE_SELECTION: u8 = 2;
pub const CHANGE_COURSE: u8 = 4;

/// A world-space drawing the player may switch on and off.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct OverlaySpec {
    pub id: String,
    pub label: String,
    pub default_on: bool,
    pub valid_for: OverlayValidity,
}

impl OverlaySpec {
    /// An overlay with the id `id` and the words `label`, good for as long as `valid_for` says,
    /// switched off until the player switches it on. Set the fields to change it.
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
        }
    }
}

/// The edits of the editor's own tools a mode takes over (the mode's `translate` handler gives
/// entries for them): a bit set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostEdits(pub u8);

impl HostEdits {
    /// Moving corners (the Item panel's coordinates, the arrows) and merging them (Ctrl+J), and
    /// the Sculpt tool's strokes (`HostEditIn::Sculpted`: ground raised and lowered).
    pub const MOVE_CORNERS: u8 = 1;
    /// Taking faces away (Del).
    pub const HIDE: u8 = 2;
    pub const TEXTURE: u8 = 4;
    /// The faces the editor's tools lay (New face, New wall, a mod's tool that builds lines and
    /// walls), with the switches those tools change on the faces beside them.
    pub const ADD_FACES: u8 = 8;
    /// Objects: put, moved, turned and taken away.
    pub const OBJECTS: u8 = 16;
    /// The switches of faces (solid wall, no driving, wet surface).
    pub const SWITCHES: u8 = 32;
    /// The light of corners (the Item panel's Set, Darken and Lighten).
    pub const LIGHT: u8 = 64;
    /// The picture over a face's own: its texture and its opacity at the corners.
    pub const OVER: u8 = 128;
    /// Every bit is a named edit (a byte's eight).
    pub const ALL: u8 = 255;

    pub const fn takes(self, edit: u8) -> bool {
        self.0 & edit != 0
    }
}

/// The course a mode works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ModeCourse {
    /// A stage of the mod's own (a folder `stages/<name>/` of the mod), opened in the stage
    /// editor. The mode is offered on the mod's own stages only.
    OwnStage,
    /// The course the mod's course builder builds for a drive of one of the mod's rallies. The
    /// editor asks the builder for the whole course once, when the mode opens.
    Built,
    /// The course the mod's course builder builds, in two phases: the whole course once, when the
    /// mode opens, and then a quick second phase after each change of an entry that the second
    /// phase applies.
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

/// A mode: a course source, its documents and what the editor shows for it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ModeSpec {
    /// `modid:name`.
    pub id: String,
    pub label: String,
    pub help: String,
    /// The course the mode works on.
    pub course: ModeCourse,
    /// The number the game calls the interface program by for the mode's editor events. A
    /// program that gives its mode to `Handlers::editor_mode` leaves it alone: the number is
    /// set there.
    pub handler: u32,
    pub documents: Vec<DocumentSpec>,
    pub kinds: Vec<EntryKind>,
    pub tools: Vec<ToolSpec>,
    pub commands: Vec<CommandSpec>,
    pub panels: Vec<PanelSpec>,
    pub overlays: Vec<OverlaySpec>,
    pub host_edits: HostEdits,
}

impl ModeSpec {
    /// A mode with the id `id` (`modid:name`) and the words `label`, on a stage of the game: no
    /// help text, no built course, no documents, kinds, tools, commands, panels or overlays,
    /// and none of the editor's own edits taken over. Set the fields to change it.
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
            .u8(self.host_edits.0);
        out.count(self.documents.len());
        for d in &self.documents {
            out.text(&d.name).text(&d.template).u8(0).u32(d.max_bytes);
        }
        out.count(self.kinds.len());
        for kind in &self.kinds {
            kind.write(out);
        }
        out.count(self.tools.len());
        for t in &self.tools {
            out.text(&t.id).text(&t.label);
            write_key(out, &t.key);
            out.u8(t.pick.code()).text(&t.hint);
        }
        out.count(self.commands.len());
        for c in &self.commands {
            out.text(&c.id).text(&c.label);
            write_key(out, &c.key);
            c.enabled_when.write(out);
        }
        out.count(self.panels.len());
        for p in &self.panels {
            out.text(&p.id).text(&p.title).u8(p.when.code()).u8(p.order);
        }
        out.count(self.overlays.len());
        for o in &self.overlays {
            out.text(&o.id).text(&o.label).bool(o.default_on);
            match o.valid_for {
                OverlayValidity::Static => out.u8(0).u16(0),
                OverlayValidity::UntilChange(mask) => out.u8(1).u16(u16::from(mask)),
                OverlayValidity::Camera(radius) => out.u8(2).u16(radius),
                OverlayValidity::Every => out.u8(3).u16(0),
            };
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ModeSpec> {
        let id = String::from(f.text()?);
        let label = String::from(f.text()?);
        let help = String::from(f.text()?);
        let course = ModeCourse::from_code(f.u8()?)?;
        let handler = f.u32()?;
        let host_edits = HostEdits(f.u8()?);
        let mut documents = Vec::new();
        for _ in 0..count(f, 11)? {
            let name = String::from(f.text()?);
            let template = String::from(f.text()?);
            if f.u8()? != 0 {
                return None;
            }
            documents.push(DocumentSpec {
                name,
                template,
                format: DocumentFormat::Text,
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
            });
        }
        let mut commands = Vec::new();
        for _ in 0..count(f, 8)? {
            commands.push(CommandSpec {
                id: String::from(f.text()?),
                label: String::from(f.text()?),
                key: read_key(f)?,
                enabled_when: SelectionRule::read(f)?,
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
            });
        }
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
                format: DocumentFormat::Text,
                max_bytes: 1 << 20,
            }],
            kinds: vec![crate::editor::entry::tests::sample_kind()],
            tools: vec![ToolSpec {
                id: "pick".into(),
                label: "Pick a face".into(),
                key: Some(Key::plain(b'J')),
                pick: PickMode::Face,
                hint: "Click a face".into(),
            }],
            commands: vec![CommandSpec {
                id: "merge".into(),
                label: "Merge".into(),
                key: Some(Key::with(KeyCode::Char(b'J'), CTRL)),
                enabled_when: SelectionRule::Faces(2),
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
                },
                OverlaySpec {
                    id: "near".into(),
                    label: "Near".into(),
                    default_on: false,
                    valid_for: OverlayValidity::Camera(50),
                },
            ],
            host_edits: HostEdits(HostEdits::MOVE_CORNERS | HostEdits::HIDE),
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
}
