//! The edit lists of the mods in force, as a course builder meets them. A builder reads the game's
//! stages as they will be raced: with the edit lists of the mods in force applied, in the same
//! order and under the same rules as a race applies them. This module holds the pure rules for
//! that: which read is of a stage's course, which edits a build includes, the line that tells the
//! player, and the key that makes a kept build follow them.

/// The beginning and the end of the key of a game stage's course file as a program reads it.
const COURSE_BEFORE: &str = "srclvls/level";
const COURSE_AFTER: &str = "/cdat00c";

/// The game's stage whose course the file `key` is (`srclvls/level41/cdat00c`: 41): the reads the
/// stage's edit lists apply to. Every other file is read as it is.
pub fn course_stage(key: &str) -> Option<u32> {
    let digits = key
        .strip_prefix(COURSE_BEFORE)?
        .strip_suffix(COURSE_AFTER)?;
    (digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// What the mods in force change in one game stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageEdits {
    pub stage: u32,
    /// The mods whose lists make the stage's, each with its place in the mods' order and its name.
    pub mods: Vec<(usize, String)>,
    /// A hash of the lists put together (their text), so that a changed list is another key.
    pub digest: String,
}

/// The edits of `all` that a build of the stages `stages` includes, by stage and each once.
pub fn included(all: &[StageEdits], stages: impl IntoIterator<Item = u32>) -> Vec<StageEdits> {
    let mut wanted: Vec<u32> = stages.into_iter().collect();
    wanted.sort_unstable();
    wanted.dedup();
    wanted
        .into_iter()
        .filter_map(|stage| all.iter().find(|e| e.stage == stage).cloned())
        .collect()
}

/// The key of the edits a build includes: empty for none, else each stage with the hash of what is
/// changed in it. Part of what names a course.
pub fn key(included: &[StageEdits]) -> String {
    included
        .iter()
        .map(|e| format!("{}:{}", e.stage, e.digest))
        .collect::<Vec<_>>()
        .join(",")
}

/// The words of the line that names the edits, from the player's language.
pub struct Words<'a> {
    /// "Built with the edits of:".
    pub lead: &'a str,
    /// "stage" and "stages".
    pub one: &'a str,
    pub many: &'a str,
}

/// The line that tells which mods' edits a build includes (`Built with the edits of: <mod name>
/// (stages 41, 43); <other mod> (stage 12)`), the mods in their order and each one's stages
/// ascending. `None` when the build includes none.
pub fn note(included: &[StageEdits], words: &Words<'_>) -> Option<String> {
    let mut by_mod: Vec<(usize, &str, Vec<u32>)> = Vec::new();
    for edits in included {
        for (place, name) in &edits.mods {
            match by_mod.iter_mut().find(|(p, _, _)| p == place) {
                Some((_, _, stages)) => stages.push(edits.stage),
                None => by_mod.push((*place, name, vec![edits.stage])),
            }
        }
    }
    if by_mod.is_empty() {
        return None;
    }
    by_mod.sort_by_key(|(place, _, _)| *place);
    let parts: Vec<String> = by_mod
        .iter()
        .map(|(_, name, stages)| {
            let numbers: Vec<String> = stages.iter().map(u32::to_string).collect();
            let noun = if stages.len() == 1 {
                words.one
            } else {
                words.many
            };
            format!("{name} ({noun} {})", numbers.join(", "))
        })
        .collect();
    Some(format!("{} {}", words.lead, parts.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: Words<'static> = Words {
        lead: "Built with the edits of:",
        one: "stage",
        many: "stages",
    };

    fn edits(stage: u32, mods: &[(usize, &str)], digest: &str) -> StageEdits {
        StageEdits {
            stage,
            mods: mods.iter().map(|(p, n)| (*p, (*n).to_owned())).collect(),
            digest: digest.to_owned(),
        }
    }

    #[test]
    fn only_a_stages_course_file_is_read_with_its_edits() {
        assert_eq!(course_stage("srclvls/level41/cdat00c"), Some(41));
        assert_eq!(course_stage("srclvls/level05/cdat00c"), Some(5));
        for other in [
            "srclvls/level41/localdat",
            "srclvls/level4/cdat00c",
            "srclvls/level4x/cdat00c",
            "srclvls/level41/cdat00c.edit.toml",
            "files/levels/level41/localdat",
            "stages/one/cdat00c",
        ] {
            assert_eq!(course_stage(other), None, "{other}");
        }
    }

    #[test]
    fn a_build_includes_the_edits_of_the_stages_it_reads_and_names_the_mods() {
        let all = [
            edits(41, &[(0, "Fixes"), (2, "Walls")], "aa"),
            edits(43, &[(2, "Walls")], "bb"),
            edits(12, &[(1, "Other")], "cc"),
        ];
        let included = included(&all, [43, 41, 41, 99]);
        assert_eq!(
            included.iter().map(|e| e.stage).collect::<Vec<_>>(),
            [41, 43]
        );
        assert_eq!(
            note(&included, &WORDS).as_deref(),
            Some("Built with the edits of: Fixes (stage 41); Walls (stages 41, 43)")
        );
        assert_eq!(key(&included), "41:aa,43:bb");
    }

    #[test]
    fn a_build_with_no_edits_says_nothing_and_has_the_empty_key() {
        let all = [edits(12, &[(0, "Other")], "cc")];
        let none = included(&all, [41, 43]);
        assert!(none.is_empty());
        assert_eq!(note(&none, &WORDS), None);
        assert_eq!(key(&none), "");
    }

    #[test]
    fn a_changed_list_is_another_key() {
        let a = [edits(41, &[(0, "Fixes")], "aa")];
        let b = [edits(41, &[(0, "Fixes")], "ab")];
        assert_ne!(key(&a), key(&b));
    }
}
