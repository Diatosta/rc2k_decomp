//! The mods a new stage may go into: the list the new-stage form's combo shows (the mods the
//! editor made first, then the others marked as not made by it), and which entry it opens on.

/// A mod found in the mods folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModEntry {
    /// The mod's id (its folder's name).
    pub id: String,
    /// The mod's display name.
    pub name: String,
    /// Whether the editor made the mod (anything else is asked about before it is written into).
    pub by_editor: bool,
}

impl ModEntry {
    /// The line the combo shows: the id, the name beside it when it differs, and the mark of a mod
    /// the editor did not make.
    pub fn label(&self) -> String {
        let named = if self.name == self.id || self.name.is_empty() {
            self.id.clone()
        } else {
            format!("{} - {}", self.id, self.name)
        };
        if self.by_editor {
            named
        } else {
            format!("{named} (not made by the editor)")
        }
    }
}

/// The mods in the order the combo lists them: those the editor made, then the others, each group
/// by id.
pub fn ordered(mut found: Vec<ModEntry>) -> Vec<ModEntry> {
    found.sort_by(|a, b| b.by_editor.cmp(&a.by_editor).then_with(|| a.id.cmp(&b.id)));
    found
}

/// The entry the combo opens on: the one last chosen when it is still there, else the mod named
/// in the editor's Mod field when that is one of the list, else none (a new mod is to be typed).
pub fn preselected(list: &[ModEntry], last: Option<&str>, current: &str) -> Option<usize> {
    last.and_then(|id| list.iter().position(|m| m.id == id))
        .or_else(|| list.iter().position(|m| m.id == current))
}

/// Whether the entry for a new mod is the combo's first: while the editor has made no mod yet the
/// new mod is what a first stage needs, so it is not the last of a long list. Once the editor has
/// made one, the entry is the last.
pub fn new_mod_first(list: &[ModEntry]) -> bool {
    !list.iter().any(|m| m.by_editor)
}

/// The combo's place of the entry for a new mod (the list has one place more than it has mods).
pub fn new_mod_place(list: &[ModEntry]) -> usize {
    if new_mod_first(list) { 0 } else { list.len() }
}

/// The combo's place of the mod at `index` of the list.
pub fn place_of(list: &[ModEntry], index: usize) -> usize {
    index + usize::from(new_mod_first(list))
}

/// The mod at the combo's `place`: none at the place of the new mod's entry.
pub fn mod_at(list: &[ModEntry], place: usize) -> Option<&ModEntry> {
    place
        .checked_sub(usize::from(new_mod_first(list)))
        .and_then(|index| list.get(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, name: &str, by_editor: bool) -> ModEntry {
        ModEntry {
            id: id.to_owned(),
            name: name.to_owned(),
            by_editor,
        }
    }

    #[test]
    fn the_editors_own_mods_come_first_then_the_others_each_by_id() {
        let list = ordered(vec![
            entry("zeta", "Zeta", false),
            entry("mine_b", "mine_b", true),
            entry("alpha", "Alpha", false),
            entry("mine_a", "mine_a", true),
        ]);
        let ids: Vec<&str> = list.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["mine_a", "mine_b", "alpha", "zeta"]);
    }

    #[test]
    fn a_label_shows_the_name_beside_the_id_and_marks_a_foreign_mod() {
        assert_eq!(entry("mine", "mine", true).label(), "mine");
        assert_eq!(
            entry("line_track", "Line track", true).label(),
            "line_track - Line track"
        );
        assert_eq!(
            entry("sample", "Sample", false).label(),
            "sample - Sample (not made by the editor)"
        );
        assert_eq!(
            entry("bare", "", false).label(),
            "bare (not made by the editor)"
        );
    }

    #[test]
    fn the_last_mod_chosen_is_preselected_else_the_mod_field_else_none() {
        let list = ordered(vec![entry("a", "a", true), entry("b", "b", true)]);
        assert_eq!(preselected(&list, Some("b"), "a"), Some(1));
        // A mod gone since is not chosen: the Mod field's mod is.
        assert_eq!(preselected(&list, Some("gone"), "a"), Some(0));
        assert_eq!(preselected(&list, None, "b"), Some(1));
        assert_eq!(preselected(&list, None, "typed-new"), None);
        assert_eq!(preselected(&[], Some("a"), "a"), None);
    }

    #[test]
    fn the_new_mod_entry_is_first_until_the_editor_has_made_a_mod() {
        let foreign = vec![entry("alpha", "Alpha", false), entry("zeta", "Zeta", false)];
        assert!(new_mod_first(&foreign));
        assert_eq!(new_mod_place(&foreign), 0);
        assert!(mod_at(&foreign, 0).is_none());
        assert_eq!(mod_at(&foreign, 2).map(|m| m.id.as_str()), Some("zeta"));
        assert_eq!(place_of(&foreign, 1), 2);
        assert!(mod_at(&foreign, 3).is_none());
        assert!(new_mod_first(&[]));

        let own = ordered(vec![
            entry("mine", "mine", true),
            entry("alpha", "Alpha", false),
        ]);
        assert!(!new_mod_first(&own));
        assert_eq!(new_mod_place(&own), 2);
        assert_eq!(mod_at(&own, 0).map(|m| m.id.as_str()), Some("mine"));
        assert!(mod_at(&own, 2).is_none());
        assert_eq!(place_of(&own, 1), 1);
    }
}
