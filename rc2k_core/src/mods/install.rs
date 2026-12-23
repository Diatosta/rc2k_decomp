//! Adding a mod to the `mods` folder from the mods page and removing one: the rules the program
//! applies around the files it copies and deletes. A mod is added as the archive `<id>.zip` (or as
//! the folder `<id>`); one of the same id that is installed is replaced only when the player says
//! so, with the versions shown; a mod is added only when what it needs is installed; a removed
//! mod takes with it, out of force, the mods that need it.

use super::id::ModId;
use super::manifest::{Requirement, Version};
use super::overlay::ARCHIVE_ENDING;
use std::cmp::Ordering;

/// The most bytes a mod added from a file or folder may hold (as a mod sent over the network).
pub const BYTES_MOST: u64 = crate::net::mod_sync::BUNDLE_BYTES_MOST as u64;
/// The most files a mod added may hold.
pub const FILES_MOST: usize = crate::net::mod_sync::FILES_MOST;

/// The name of the archive that holds the mod `id` in the `mods` folder.
pub fn archive_name(id: &ModId) -> String {
    format!("{id}{ARCHIVE_ENDING}")
}

/// How the version offered stands to the one installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Newer,
    Same,
    Older,
}

/// The offered version against the installed one.
pub fn relation(installed: Version, offered: Version) -> Relation {
    match offered.cmp(&installed) {
        Ordering::Greater => Relation::Newer,
        Ordering::Equal => Relation::Same,
        Ordering::Less => Relation::Older,
    }
}

/// The line that says what replacing would do: the installed version (not known when the
/// installed mod is refused), the offered one and which is newer.
pub fn replace_line(id: &ModId, installed: Option<Version>, offered: Version) -> String {
    match installed {
        None => format!("{id}: installed (it does not pass its checks), offered {offered}"),
        Some(installed) => {
            let which = match relation(installed, offered) {
                Relation::Newer => "newer",
                Relation::Same => "the same version",
                Relation::Older => "older",
            };
            format!("{id}: installed {installed}, offered {offered} ({which})")
        }
    }
}

/// Why a mod that needs `depends` cannot be added where `installed` are the mods that pass their
/// checks: the first need that is missing or too old, named.
pub fn unmet_need(
    depends: &[(ModId, Requirement)],
    installed: &[(String, Version)],
) -> Option<String> {
    depends.iter().find_map(|(id, need)| {
        match installed.iter().find(|(other, _)| other == id.as_str()) {
            None => Some(format!(
                "it needs the mod {id} ({need}), which is not installed: add that mod first"
            )),
            Some((_, version)) if !need.met_by(*version) => Some(format!(
                "it needs the mod {id} ({need}), but the version installed is {version}"
            )),
            Some(_) => None,
        }
    })
}

/// The ids of the mods that need `id`, directly or through other mods, in the order of `mods`
/// (each mod with the ids it needs).
pub fn dependents(id: &str, mods: &[(String, Vec<String>)]) -> Vec<String> {
    let mut gone = vec![id.to_owned()];
    loop {
        let before = gone.len();
        for (other, needs) in mods {
            if !gone.contains(other) && needs.iter().any(|n| gone.contains(n)) {
                gone.push(other.clone());
            }
        }
        if gone.len() == before {
            break;
        }
    }
    mods.iter()
        .map(|(other, _)| other)
        .filter(|other| other.as_str() != id && gone.contains(other))
        .cloned()
        .collect()
}

/// Whether `file_name` ends as a mod's archive does.
pub fn is_archive_name(file_name: &str) -> bool {
    file_name.len() > ARCHIVE_ENDING.len()
        && file_name.is_char_boundary(file_name.len() - ARCHIVE_ENDING.len())
        && file_name[file_name.len() - ARCHIVE_ENDING.len()..].eq_ignore_ascii_case(ARCHIVE_ENDING)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    fn v(major: u32, minor: u32, patch: u32) -> Version {
        Version {
            major,
            minor,
            patch,
        }
    }

    #[test]
    fn the_archive_is_named_by_the_id() {
        assert_eq!(archive_name(&id("wales-night")), "wales-night.zip");
    }

    #[test]
    fn versions_are_compared() {
        assert_eq!(relation(v(1, 0, 0), v(1, 0, 1)), Relation::Newer);
        assert_eq!(relation(v(1, 2, 0), v(1, 2, 0)), Relation::Same);
        assert_eq!(relation(v(2, 0, 0), v(1, 9, 9)), Relation::Older);
    }

    #[test]
    fn the_replace_line_names_both_versions() {
        let line = replace_line(&id("a"), Some(v(1, 0, 0)), v(1, 1, 0));
        assert_eq!(line, "a: installed 1.0.0, offered 1.1.0 (newer)");
        assert!(replace_line(&id("a"), None, v(1, 1, 0)).contains("does not pass"));
    }

    #[test]
    fn a_need_that_is_missing_or_too_old_is_named() {
        let need = vec![(id("base"), Requirement { min: v(1, 2, 0) })];
        let missing = unmet_need(&need, &[]).unwrap();
        assert!(missing.contains("base") && missing.contains("not installed"));
        let old = unmet_need(&need, &[("base".to_owned(), v(1, 1, 0))]).unwrap();
        assert!(old.contains("1.1.0"));
        assert_eq!(unmet_need(&need, &[("base".to_owned(), v(1, 2, 0))]), None);
        assert_eq!(unmet_need(&[], &[]), None);
    }

    #[test]
    fn dependents_are_found_through_other_mods() {
        let mods = vec![
            ("c".to_owned(), vec!["b".to_owned()]),
            ("a".to_owned(), vec![]),
            ("b".to_owned(), vec!["a".to_owned()]),
            ("d".to_owned(), vec![]),
        ];
        assert_eq!(dependents("a", &mods), ["c", "b"]);
        assert_eq!(dependents("d", &mods), Vec::<String>::new());
    }

    #[test]
    fn an_archive_name_ends_in_zip_in_any_case() {
        assert!(is_archive_name("m.zip") && is_archive_name("M.ZIP"));
        assert!(!is_archive_name(".zip") && !is_archive_name("m.zipx"));
    }
}
