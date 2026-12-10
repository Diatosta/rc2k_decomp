//! The stage editors' workspaces: named window layouts that one key puts on at once. A workspace
//! says which tool is up, which view the camera looks along, which overlays are drawn and which of
//! the editor's windows are shown; whatever it does not say is left as it is. Three come with the
//! editor ("Dress", "Road" and "Check"); the player's own are kept in a file
//! (`var/rc2k_editor_workspaces.toml`), and one saved under a built-in's name stands in its place.
//!
//! ```toml
//! format = 1
//!
//! [[workspace]]
//! name = "Walls"
//! key = 8
//! tool = "lines"
//! view = "perspective"
//! gaps = true
//! item = true
//! browser = false
//! ```
//!
//! `key` is the number of the function key (5 to 8) that puts the workspace on. When two
//! workspaces name the same key, the one listed last has it.

use super::EditError;
use serde::{Deserialize, Serialize};

/// The file's format.
pub const FORMAT: u32 = 1;
/// The function keys workspaces may take (F5 .. F8).
pub const KEYS: std::ops::RangeInclusive<u8> = 5..=8;
/// The most workspaces in the file, the most characters of a name and the most bytes of the file.
pub const MOST_SAVED: usize = 32;
pub const MOST_NAME: usize = 24;
pub const MOST_BYTES: usize = 1 << 16;

/// The tool a workspace puts up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkTool {
    Move,
    Face,
    Object,
    Lines,
    Sculpt,
}

/// The view a workspace puts the camera in: perspective, or orthographic along an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkView {
    Perspective,
    Front,
    Back,
    Right,
    Left,
    Top,
    Bottom,
}

/// A window layout. Each `None` leaves what is there as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub name: String,
    /// The function key (`KEYS`) that puts it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<WorkTool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<WorkView>,
    /// The overlays: the wireframe, the gaps in red and the overlaps in magenta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wireframe: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gaps: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlaps: Option<bool>,
    /// The windows: the Item panel, the tool shelf and the texture browser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelf: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<bool>,
    /// The reference picture of the view the workspace puts on is shown (when the stage has one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<bool>,
}

impl Workspace {
    /// A workspace of that name that changes nothing.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    /// Whether the workspace is `name` (case does not tell two names apart).
    pub fn is_named(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    /// Why the workspace cannot be kept, if it cannot.
    pub fn check(&self) -> Result<(), EditError> {
        let name = &self.name;
        if name.trim().is_empty() {
            return Err(EditError::new("a workspace needs a name"));
        }
        if name.trim() != name {
            return Err(EditError::new(
                "a workspace's name does not start or end with a space",
            ));
        }
        if name.chars().count() > MOST_NAME {
            return Err(EditError::new(format!(
                "a workspace's name is at most {MOST_NAME} characters"
            )));
        }
        if name.chars().any(char::is_control) {
            return Err(EditError::new("a workspace's name has a control character"));
        }
        if let Some(key) = self.key
            && !KEYS.contains(&key)
        {
            return Err(EditError::new(format!(
                "the workspace \"{name}\" has the key {key}: only F{} to F{} are taken for workspaces",
                KEYS.start(),
                KEYS.end()
            )));
        }
        Ok(())
    }
}

/// The three workspaces that come with the editor, in the order of their keys.
pub fn builtin() -> Vec<Workspace> {
    vec![
        // Dressing faces: perspective, the Move tool, the Item panel and the textures beside the view.
        Workspace {
            key: Some(5),
            tool: Some(WorkTool::Move),
            view: Some(WorkView::Perspective),
            wireframe: Some(false),
            gaps: Some(false),
            overlaps: Some(false),
            item: Some(true),
            shelf: Some(false),
            browser: Some(true),
            ..Workspace::named("Dress")
        },
        // Drawing roads: the Lines tool over the plan, with the reference picture.
        Workspace {
            key: Some(6),
            tool: Some(WorkTool::Lines),
            view: Some(WorkView::Top),
            wireframe: Some(false),
            gaps: Some(false),
            overlaps: Some(false),
            item: Some(true),
            shelf: Some(true),
            browser: Some(false),
            reference: Some(true),
            ..Workspace::named("Road")
        },
        // Checking the work: the gaps and the overlaps drawn, the textures out of the way.
        Workspace {
            key: Some(7),
            tool: Some(WorkTool::Move),
            gaps: Some(true),
            overlaps: Some(true),
            item: Some(true),
            shelf: Some(true),
            browser: Some(false),
            ..Workspace::named("Check")
        },
    ]
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default)]
    workspace: Vec<Workspace>,
}

/// The player's saved workspaces (the built-ins are not in it unless the player saved one under
/// their name).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Workspaces {
    saved: Vec<Workspace>,
}

impl Workspaces {
    /// The workspaces a file's text holds, or why it is not read.
    pub fn parse(text: &str) -> Result<Self, EditError> {
        if text.len() > MOST_BYTES {
            return Err(EditError::new("the workspaces file is too large"));
        }
        let file: FileText = toml::from_str(text).map_err(|e| {
            EditError::new(format!(
                "the workspaces file: {}",
                crate::mods::toml_error::located(&e, text)
            ))
        })?;
        if file.format != FORMAT {
            return Err(EditError::new(format!(
                "the workspaces file is of format {}, this program reads format {FORMAT}",
                file.format
            )));
        }
        if file.workspace.len() > MOST_SAVED {
            return Err(EditError::new(format!(
                "the workspaces file has more than {MOST_SAVED} workspaces"
            )));
        }
        for (n, ws) in file.workspace.iter().enumerate() {
            ws.check()?;
            if file.workspace[..n].iter().any(|w| w.is_named(&ws.name)) {
                return Err(EditError::new(format!(
                    "the workspaces file has the workspace \"{}\" twice",
                    ws.name
                )));
            }
            if let Some(key) = ws.key
                && let Some(other) = file.workspace[..n].iter().find(|w| w.key == Some(key))
            {
                return Err(EditError::new(format!(
                    "the workspaces file gives F{key} to both \"{}\" and \"{}\"",
                    other.name, ws.name
                )));
            }
        }
        Ok(Self {
            saved: file.workspace,
        })
    }

    /// The file's text.
    pub fn to_text(&self) -> Result<String, EditError> {
        let file = FileText {
            format: FORMAT,
            workspace: self.saved.clone(),
        };
        let body = toml::to_string(&file)
            .map_err(|e| EditError::new(format!("the workspaces cannot be written: {e}")))?;
        Ok(format!(
            "# The stage editor's workspaces: named window layouts, each put on by a function key.\n{body}"
        ))
    }

    /// Every workspace there is, in the order shown: the built-ins (each in place of the saved
    /// one of its name, when there is one), then the other saved ones. A key named twice belongs
    /// to the one listed last.
    pub fn list(&self) -> Vec<Workspace> {
        let mut all: Vec<Workspace> = builtin()
            .into_iter()
            .map(|b| {
                self.saved
                    .iter()
                    .find(|s| s.is_named(&b.name))
                    .cloned()
                    .unwrap_or(b)
            })
            .collect();
        let named_by_builtin = |s: &Workspace| all.iter().any(|a| a.is_named(&s.name));
        let rest: Vec<Workspace> = self
            .saved
            .iter()
            .filter(|s| !named_by_builtin(s))
            .cloned()
            .collect();
        all.extend(rest);
        for later in (0..all.len()).rev() {
            if let Some(key) = all[later].key {
                for earlier in &mut all[..later] {
                    if earlier.key == Some(key) {
                        earlier.key = None;
                    }
                }
            }
        }
        all
    }

    /// The workspace a function key puts on.
    pub fn by_key(&self, key: u8) -> Option<Workspace> {
        self.list().into_iter().find(|w| w.key == Some(key))
    }

    /// Whether the workspace of that name is one the player saved (it can be taken away, and for
    /// a built-in's name that gives the built-in back).
    pub fn is_saved(&self, name: &str) -> bool {
        self.saved.iter().any(|s| s.is_named(name))
    }

    /// `workspace` kept: it replaces the saved one of its name, and takes its key from any other.
    pub fn save(&mut self, workspace: Workspace) -> Result<(), EditError> {
        workspace.check()?;
        if let Some(at) = self.saved.iter().position(|s| s.is_named(&workspace.name)) {
            self.saved.remove(at);
        } else if self.saved.len() >= MOST_SAVED {
            return Err(EditError::new(format!(
                "no more than {MOST_SAVED} workspaces can be saved: take one away first"
            )));
        }
        if let Some(key) = workspace.key {
            for other in &mut self.saved {
                if other.key == Some(key) {
                    other.key = None;
                }
            }
        }
        self.saved.push(workspace);
        Ok(())
    }

    /// The saved workspace of that name taken away. `false`: there is none.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.saved.len();
        self.saved.retain(|s| !s.is_named(name));
        self.saved.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walls() -> Workspace {
        Workspace {
            key: Some(8),
            tool: Some(WorkTool::Lines),
            view: Some(WorkView::Bottom),
            gaps: Some(true),
            browser: Some(false),
            ..Workspace::named("Walls")
        }
    }

    #[test]
    fn the_builtins_are_valid_and_each_has_its_own_key() {
        let all = Workspaces::default().list();
        assert_eq!(
            all.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(),
            ["Dress", "Road", "Check"]
        );
        for w in &all {
            w.check().unwrap();
            assert!(KEYS.contains(&w.key.unwrap()));
        }
        assert_eq!(Workspaces::default().by_key(6).unwrap().name, "Road");
        assert!(Workspaces::default().by_key(8).is_none());
    }

    #[test]
    fn a_saved_workspace_round_trips_and_stands_in_for_a_builtin_of_its_name() {
        let mut ws = Workspaces::default();
        ws.save(walls()).unwrap();
        let mut dress = Workspace::named("dress");
        dress.key = Some(5);
        dress.shelf = Some(true);
        ws.save(dress.clone()).unwrap();
        let back = Workspaces::parse(&ws.to_text().unwrap()).unwrap();
        assert_eq!(back, ws);
        let all = back.list();
        assert_eq!(all.len(), 4);
        assert_eq!(all[0], dress);
        assert_eq!(all[3], walls());
        assert!(back.is_saved("Dress") && !back.is_saved("Road"));
        // Taking it away gives the built-in back.
        let mut back = back;
        assert!(back.remove("DRESS"));
        assert_eq!(back.list()[0], builtin()[0]);
        assert!(!back.remove("Dress"));
    }

    #[test]
    fn a_key_goes_to_the_workspace_that_took_it_last() {
        let mut ws = Workspaces::default();
        let mut mine = walls();
        mine.key = Some(6);
        ws.save(mine).unwrap();
        // Road lost F6 to Walls.
        assert_eq!(ws.by_key(6).unwrap().name, "Walls");
        assert!(ws.list()[1].key.is_none());
        // Saving another on F6 takes the key from the saved one in the file itself.
        let mut other = Workspace::named("Other");
        other.key = Some(6);
        ws.save(other).unwrap();
        assert_eq!(ws.by_key(6).unwrap().name, "Other");
        let text = ws.to_text().unwrap();
        assert_eq!(text.matches("key = 6").count(), 1);
        assert!(Workspaces::parse(&text).is_ok());
    }

    #[test]
    fn bad_names_keys_and_files_are_refused_with_their_reason() {
        let mut ws = Workspaces::default();
        for (name, word) in [
            ("", "needs a name"),
            (" x", "space"),
            ("x ", "space"),
            ("a\nb", "control"),
            ("a very long workspace name indeed", "at most"),
        ] {
            let why = ws.save(Workspace::named(name)).unwrap_err().0;
            assert!(why.contains(word), "{name:?}: {why}");
        }
        let mut high = Workspace::named("High");
        high.key = Some(12);
        assert!(ws.save(high).unwrap_err().0.contains("F5 to F8"));
        for (text, word) in [
            ("workspace = []", "format"),
            ("format = 2", "format 2"),
            ("format = 1\n[[workspace]]\nname = \"A\"\nsize = 3", "size"),
            (
                "format = 1\n[[workspace]]\nname = \"A\"\ntool = \"paint\"",
                "paint",
            ),
            (
                "format = 1\n[[workspace]]\nname = \"A\"\nview = \"up\"",
                "up",
            ),
            (
                "format = 1\n[[workspace]]\nname = \"A\"\nkey = 3",
                "F5 to F8",
            ),
            (
                "format = 1\n[[workspace]]\nname = \"A\"\n[[workspace]]\nname = \"a\"",
                "twice",
            ),
            (
                "format = 1\n[[workspace]]\nname = \"A\"\nkey = 5\n[[workspace]]\nname = \"B\"\nkey = 5",
                "both",
            ),
            ("format = 1\n[[workspace]]\nkey = 5", "name"),
        ] {
            let why = Workspaces::parse(text).unwrap_err().0;
            assert!(why.contains(word), "{text}: {why}");
        }
        assert!(Workspaces::parse("format = 1").unwrap().list().len() == 3);
    }

    #[test]
    fn the_workspace_keys_are_kept_from_mods() {
        use rc2k_program::editor::keys::{Key, KeyCode, reserved_by};
        for n in KEYS {
            assert!(
                reserved_by(&Key::with(KeyCode::Function(n), 0)).is_some(),
                "F{n}"
            );
        }
        assert!(reserved_by(&Key::with(KeyCode::Function(3), 0)).is_none());
    }

    #[test]
    fn the_number_of_saved_workspaces_is_bounded() {
        let mut ws = Workspaces::default();
        for n in 0..MOST_SAVED {
            ws.save(Workspace::named(&format!("w{n}"))).unwrap();
        }
        assert!(ws.save(Workspace::named("one more")).is_err());
        // Saving over one of the same name still works.
        ws.save(Workspace::named("w3")).unwrap();
    }
}
