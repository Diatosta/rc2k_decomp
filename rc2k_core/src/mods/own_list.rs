//! The mods made on this machine (by the program's `--new-mod`, the Mods page's "new mod" row or
//! the stage editor), kept in the game's own file (`var\mods\own.toml`):
//!
//! ```toml
//! format = 1
//!
//! [[mod]]
//! id = "night-stages"
//! project = true
//!
//! [[mod]]
//! id = "my-edits"
//! ```
//!
//! The list is the game's and not the mod's: nothing in a mod's folder says who made it, so a
//! mod given to another player is not that player's own. `project` says the mod was made with a
//! program's project, whose build script makes the program.

use super::id::ModId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file, as a path from the game's folder.
pub const FILE: &str = super::var_files::OWN_LIST;

/// The file as messages name it.
pub const FILE_NAME: &str = super::var_files::OWN_LIST_NAME;

/// The format this program writes and reads.
const FORMAT: u32 = 1;

/// The most mods the list holds: far more than anyone makes, and a bound on what is read.
pub const MOST_MODS: usize = 4096;

/// What the file begins with, for whoever opens it.
const HEADING: &str =
    "# The mods made on this machine. The stage editor saves into these without asking.\n";

/// The file's text as it is written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default, rename = "mod", skip_serializing_if = "Vec::is_empty")]
    mods: Vec<Entry>,
}

/// One mod of the file.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    project: bool,
}

/// The mods made on this machine, each with whether it was made with a program's project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnMods {
    mods: BTreeMap<ModId, bool>,
}

impl OwnMods {
    /// The list `text` holds, or why it is not one: a format this program does not know, an id
    /// that is not a mod's, a mod named twice, more mods than a list holds.
    pub fn parse(text: &str) -> Result<OwnMods, String> {
        let file: FileText =
            toml::from_str(text).map_err(|e| super::toml_error::located(&e, text))?;
        if file.format != FORMAT {
            return Err(format!(
                "format {} is not one this program reads (it reads {FORMAT})",
                file.format
            ));
        }
        if file.mods.len() > MOST_MODS {
            return Err(format!("it lists more than {MOST_MODS} mods"));
        }
        let mut mods = BTreeMap::new();
        for entry in file.mods {
            let id = ModId::new(&entry.id)
                .map_err(|e| format!("`{}` is not a mod's id: {e}", super::clip(&entry.id)))?;
            if mods.insert(id, entry.project).is_some() {
                return Err(format!("the mod {} is listed twice", entry.id));
            }
        }
        Ok(OwnMods { mods })
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let file = FileText {
            format: FORMAT,
            mods: self
                .mods
                .iter()
                .map(|(id, &project)| Entry {
                    id: id.to_string(),
                    project,
                })
                .collect(),
        };
        // A number and tables of a text and a switch always serialize.
        let body = toml::to_string(&file).expect("a list of plain values is written");
        format!("{HEADING}{body}")
    }

    /// Whether the mod `id` is in the list.
    pub fn contains(&self, id: &str) -> bool {
        self.entry(id).is_some()
    }

    /// Whether the mod `id` is in the list as one made with a program's project.
    pub fn has_project(&self, id: &str) -> bool {
        self.entry(id) == Some(true)
    }

    fn entry(&self, id: &str) -> Option<bool> {
        let id = ModId::new(id).ok()?;
        self.mods.get(&id).copied()
    }

    /// The mod `id` put in the list (`project`: it was made with a program's project). A mod
    /// that is listed keeps its project. Whether the list changed; refused when it is full.
    pub fn add(&mut self, id: &ModId, project: bool) -> Result<bool, String> {
        if let Some(had) = self.mods.get_mut(id) {
            let changed = project && !*had;
            *had |= project;
            return Ok(changed);
        }
        if self.mods.len() >= MOST_MODS {
            return Err(format!("it lists {MOST_MODS} mods already, the most"));
        }
        self.mods.insert(id.clone(), project);
        Ok(true)
    }

    /// The mod `id` taken out of the list. Whether it was there.
    pub fn remove(&mut self, id: &str) -> bool {
        ModId::new(id).is_ok_and(|id| self.mods.remove(&id).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    #[test]
    fn the_list_is_written_and_read_back() {
        let mut list = OwnMods::default();
        assert_eq!(list.add(&id("night-stages"), true), Ok(true));
        assert_eq!(list.add(&id("my-edits"), false), Ok(true));
        let text = list.to_text();
        assert_eq!(
            text,
            "# The mods made on this machine. The stage editor saves into these without asking.\n\
             format = 1\n\n[[mod]]\nid = \"my-edits\"\n\n[[mod]]\nid = \"night-stages\"\nproject = true\n"
        );
        assert_eq!(OwnMods::parse(&text), Ok(list));
    }

    #[test]
    fn a_list_of_no_mods_is_a_list() {
        let none = OwnMods::default();
        assert_eq!(OwnMods::parse(&none.to_text()), Ok(none.clone()));
        assert_eq!(OwnMods::parse("format = 1\n"), Ok(none));
    }

    #[test]
    fn a_mod_is_own_when_listed_and_has_a_project_when_made_with_one() {
        let mut list = OwnMods::default();
        list.add(&id("with"), true).unwrap();
        list.add(&id("plain"), false).unwrap();
        assert!(list.contains("with") && list.contains("plain"));
        assert!(list.has_project("with") && !list.has_project("plain"));
        assert!(!list.contains("other") && !list.has_project("other"));
        // A name that is not an id is in no list.
        assert!(!list.contains("Not An Id") && !list.contains(""));
    }

    #[test]
    fn adding_a_listed_mod_changes_nothing_and_keeps_its_project() {
        let mut list = OwnMods::default();
        list.add(&id("night"), true).unwrap();
        assert_eq!(list.add(&id("night"), false), Ok(false));
        assert!(list.has_project("night"));
        list.add(&id("plain"), false).unwrap();
        assert_eq!(list.add(&id("plain"), true), Ok(true));
        assert!(list.has_project("plain"));
    }

    #[test]
    fn a_removed_mod_leaves_the_list() {
        let mut list = OwnMods::default();
        list.add(&id("night"), true).unwrap();
        assert!(list.remove("night"));
        assert!(!list.contains("night"));
        assert!(!list.remove("night"));
        assert!(!list.remove("Not An Id"));
        assert_eq!(list, OwnMods::default());
    }

    #[test]
    fn a_full_list_takes_no_more() {
        let mut list = OwnMods::default();
        for n in 0..MOST_MODS {
            list.add(&id(&format!("m{n}")), false).unwrap();
        }
        assert!(
            list.add(&id("one-more"), false)
                .unwrap_err()
                .contains("the most")
        );
        // A listed mod is still taken.
        assert_eq!(list.add(&id("m0"), true), Ok(true));
        assert_eq!(OwnMods::parse(&list.to_text()), Ok(list));
    }

    #[test]
    fn what_is_not_a_list_is_refused_with_the_reason() {
        let refused = |text: &str| OwnMods::parse(text).unwrap_err();
        assert!(refused("").contains("format"));
        assert!(refused("format = 2\n").contains("format 2"));
        assert!(refused("format = 1\nmods = [\"a\"]\n").contains("line 2"));
        assert!(
            refused("format = 1\n[[mod]]\nid = \"Bad Id\"\n")
                .contains("`Bad Id` is not a mod's id")
        );
        assert!(
            refused("format = 1\n[[mod]]\nid = \"a\"\n[[mod]]\nid = \"a\"\n").contains("twice")
        );
        assert!(refused("format = 1\n[[mod]]\nid = \"a\"\nfolder = \"x\"\n").contains("folder"));
        let long: String = (0..=MOST_MODS)
            .map(|n| format!("[[mod]]\nid = \"m{n}\"\n"))
            .collect();
        assert!(refused(&format!("format = 1\n{long}")).contains("more than"));
    }
}
