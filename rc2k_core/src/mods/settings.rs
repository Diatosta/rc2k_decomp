//! The player's list of mods in `rc2k.toml`:
//!
//! ```toml
//! [[mods.list]]
//! id = "wales-night"
//! enabled = true
//! ```
//!
//! The order of the list is the order the mods are looked in (the first replaces the files of
//! those after it). A mod found in the `mods` folder that the list does not name is added at
//! its end, off: a folder dropped in is never switched on by itself.

use serde::{Deserialize, Serialize};

/// One mod of the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub enabled: bool,
}

/// The `[mods]` table of the options file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModList {
    #[serde(default)]
    pub list: Vec<Entry>,
}

impl ModList {
    /// Whether nothing is listed (the file then has no `[mods]` table).
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The list with every folder of `found` in it: the entries already there keep their
    /// place and their switch (a repeated id counts once, at its first place), the folders
    /// that are new follow (a folder is named by text: one that is no id is listed too, to be
    /// refused with its reason), off, in the order given. An entry whose folder is gone stays, so
    /// putting the folder back brings the mod back as it was left.
    pub fn arranged(&self, found: &[String]) -> ModList {
        let mut list: Vec<Entry> = Vec::new();
        for entry in &self.list {
            if !list.iter().any(|e| e.id == entry.id) {
                list.push(entry.clone());
            }
        }
        for id in found {
            if !list.iter().any(|e| e.id == *id) {
                list.push(Entry {
                    id: id.clone(),
                    enabled: false,
                });
            }
        }
        ModList { list }
    }

    /// The list with the mods of `ids` that it names switched on (a mod the editor made, or one the
    /// player asked the editor to switch on).
    pub fn switched_on(&self, ids: &[String]) -> ModList {
        let mut out = self.clone();
        for entry in &mut out.list {
            if ids.contains(&entry.id) {
                entry.enabled = true;
            }
        }
        out
    }

    /// The mod at `place` switched.
    pub fn toggled(&self, place: usize) -> ModList {
        let mut out = self.clone();
        if let Some(entry) = out.list.get_mut(place) {
            entry.enabled = !entry.enabled;
        }
        out
    }

    /// The mod at `place` one place earlier (it is looked in before the one it passes); the
    /// first stays.
    pub fn moved_earlier(&self, place: usize) -> ModList {
        let mut out = self.clone();
        if place > 0 && place < out.list.len() {
            out.list.swap(place - 1, place);
        }
        out
    }

    /// The mod at `place` one place later; the last stays.
    pub fn moved_later(&self, place: usize) -> ModList {
        if place + 1 < self.list.len() {
            self.moved_earlier(place + 1)
        } else {
            self.clone()
        }
    }

    /// The list without the mod `id` (a mod that was removed).
    pub fn without(&self, id: &str) -> ModList {
        ModList {
            list: self.list.iter().filter(|e| e.id != id).cloned().collect(),
        }
    }

    /// The list with every mod of `ids` switched off.
    pub fn switched_off(&self, ids: &[String]) -> ModList {
        let mut out = self.clone();
        for entry in &mut out.list {
            if ids.contains(&entry.id) {
                entry.enabled = false;
            }
        }
        out
    }

    /// The list with only the mod `id` switched on (a run that is for one mod's stage: the
    /// others' changes to the game stay out of it).
    pub fn only(&self, id: &str) -> ModList {
        ModList {
            list: self
                .list
                .iter()
                .map(|e| Entry {
                    id: e.id.clone(),
                    enabled: e.id == id,
                })
                .collect(),
        }
    }

    /// The list with only the mods `ids` switched on (a run that checks one mod: it and the mods
    /// it needs).
    pub fn with_only(&self, ids: &[String]) -> ModList {
        ModList {
            list: self
                .list
                .iter()
                .map(|e| Entry {
                    id: e.id.clone(),
                    enabled: ids.contains(&e.id),
                })
                .collect(),
        }
    }

    /// The ids switched on, in order.
    pub fn enabled(&self) -> impl Iterator<Item = &str> {
        self.list
            .iter()
            .filter(|e| e.enabled)
            .map(|e| e.id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_mod_is_on_in_a_list_made_for_it() {
        let l = list(&[("a", true), ("b", false), ("c", true)]);
        let one = l.only("b");
        assert_eq!(one.enabled().collect::<Vec<_>>(), vec!["b"]);
        assert_eq!(one.list.len(), 3);
        // The list it was made from is as it was.
        assert_eq!(l.enabled().collect::<Vec<_>>(), vec!["a", "c"]);
        assert_eq!(l.only("x").enabled().count(), 0);
    }

    fn list(items: &[(&str, bool)]) -> ModList {
        ModList {
            list: items
                .iter()
                .map(|&(id, enabled)| Entry {
                    id: id.to_owned(),
                    enabled,
                })
                .collect(),
        }
    }

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn new_folders_join_the_end_switched_off() {
        let saved = list(&[("b", true), ("a", false)]);
        let now = saved.arranged(&ids(&["a", "b", "c", "d"]));
        assert_eq!(
            now,
            list(&[("b", true), ("a", false), ("c", false), ("d", false)])
        );
    }

    #[test]
    fn the_mods_asked_for_are_switched_on_and_the_rest_keep_their_switch() {
        let l = list(&[("a", false), ("b", false), ("c", true)]);
        assert_eq!(
            l.switched_on(&ids(&["b", "c", "absent"])),
            list(&[("a", false), ("b", true), ("c", true)])
        );
    }

    #[test]
    fn a_mod_whose_folder_is_gone_keeps_its_place() {
        let saved = list(&[("gone", true), ("a", true)]);
        assert_eq!(saved.arranged(&ids(&["a"])), saved);
    }

    #[test]
    fn a_removed_mod_leaves_the_list_and_others_are_switched_off() {
        let l = list(&[("a", true), ("b", true), ("c", false)]);
        assert_eq!(l.without("b"), list(&[("a", true), ("c", false)]));
        assert_eq!(l.without("x"), l);
        assert_eq!(
            l.switched_off(&ids(&["a", "c"])),
            list(&[("a", false), ("b", true), ("c", false)])
        );
    }

    #[test]
    fn a_repeated_id_counts_once() {
        let saved = list(&[("a", true), ("a", false)]);
        assert_eq!(saved.arranged(&[]), list(&[("a", true)]));
    }

    #[test]
    fn a_mod_is_switched_and_moved_by_its_place() {
        let l = list(&[("a", true), ("b", false), ("c", true)]);
        assert_eq!(l.toggled(1).enabled().collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!(
            l.moved_earlier(2),
            list(&[("a", true), ("c", true), ("b", false)])
        );
        assert_eq!(
            l.moved_later(0),
            list(&[("b", false), ("a", true), ("c", true)])
        );
        assert_eq!(l.moved_later(2), l);
        assert_eq!(l.moved_later(9), l);
        assert_eq!(l.moved_earlier(0), l);
        assert_eq!(l.moved_earlier(3), l);
        assert_eq!(l.toggled(3), l);
        assert_eq!(l.enabled().collect::<Vec<_>>(), ["a", "c"]);
    }

    #[test]
    fn the_list_is_written_as_an_array_of_tables() {
        let table = toml::Table::try_from(list(&[("a", true)])).unwrap();
        assert_eq!(
            toml::to_string(&table).unwrap(),
            "[[list]]\nid = \"a\"\nenabled = true\n"
        );
        let back: ModList = toml::from_str("").unwrap();
        assert!(back.is_empty());
    }
}
