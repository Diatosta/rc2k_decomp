//! The documents of a course program's drives: a program that lets the player shape a course by
//! hand (the connected rally's join editor) keeps one document for each drive and way, and the
//! game names it from the drive, never from the stages in it.
//!
//! A drive's document has a **base name** and a way: `wales_fwd`, `wales_back`. The rally file
//! may give the base name (`document = "wales"` in the drive's `[course]`), which is how a drive
//! keeps a document it already had; otherwise it is made of the mod, the rally and the drive's
//! place in the file, and so stays the same while those do.

use super::id::ModId;
use super::rally::{Direction, Rally};
use rc2k_program::limits::MAX_EDITOR_TARGET_BYTES;

/// The ending of a target that is a drive taken forwards (the simulation's way).
pub const FORWARD_ENDING: &str = "_fwd";
/// The ending of a target that is a drive taken backwards (the arcade's way).
pub const BACKWARD_ENDING: &str = "_back";

/// The longest base name: the target is the base name and an ending, and a target has room for
/// `MAX_EDITOR_TARGET_BYTES`.
pub const MOST_BASE_BYTES: usize = MAX_EDITOR_TARGET_BYTES - BACKWARD_ENDING.len();

/// How much of a made name is kept when it is too long for a target (the rest of the room is
/// `_` and eight digits of a hash of the whole name).
const KEPT_OF_LONG: usize = MOST_BASE_BYTES - 9;

/// Checks a base name a rally file gives: lower-case letters, digits, `_` and `-`, within
/// `MOST_BASE_BYTES`.
pub fn check_base(name: &str) -> Result<(), String> {
    let plain = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-');
    if name.is_empty() || name.len() > MOST_BASE_BYTES || !name.chars().all(plain) {
        return Err(format!(
            "is not 1 to {MOST_BASE_BYTES} of lower-case letters, digits, `_` and `-`"
        ));
    }
    Ok(())
}

/// The base name a drive has when the file gives none: the mod, the rally and the drive's place in
/// the file (from 1; none for the one drive of a rally with a course program), joined by `__`. A
/// name too long for a target is cut and ends in a hash of the whole.
pub fn made_base(mod_id: &ModId, rally: &str, drive: Option<usize>) -> String {
    let mut whole = format!("{}__{rally}", mod_id.as_str());
    let mut plain = format!("{}:{rally}", mod_id.as_str());
    if let Some(n) = drive {
        whole.push_str(&format!("__{}", n + 1));
        plain.push_str(&format!(":{}", n + 1));
    }
    if whole.len() <= MOST_BASE_BYTES {
        return whole;
    }
    format!("{}_{:08x}", &whole[..KEPT_OF_LONG], fnv1a(plain.as_bytes()))
}

/// FNV-1a, 32 bits: a hash that never changes.
fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |hash, &b| {
        (hash ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// The target of a base name taken one way.
pub fn target(base: &str, backward: bool) -> String {
    format!(
        "{base}{}",
        if backward {
            BACKWARD_ENDING
        } else {
            FORWARD_ENDING
        }
    )
}

/// The places of the targets that an earlier one already has, as (the first place, the later one):
/// two drives with one target would share one document (the editor and the search take the first),
/// so each later one is to be left out and told.
pub fn repeated<'a>(targets: impl IntoIterator<Item = &'a str>) -> Vec<(usize, usize)> {
    let mut first: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut found = Vec::new();
    for (place, target) in targets.into_iter().enumerate() {
        match first.get(target) {
            Some(&earlier) => found.push((earlier, place)),
            None => {
                first.insert(target, place);
            }
        }
    }
    found
}

/// One document of a drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveDocument {
    /// The document's key (`wales_fwd`): a target of a mode's editor.
    pub target: String,
    /// What a list calls it: the rally, the drive and the way.
    pub title: String,
    /// The drive's place in the rally (0 for the one drive of a rally with a course program).
    pub drive: usize,
    /// Whether the drive is taken backwards.
    pub backward: bool,
}

impl Rally {
    /// The base name of the document of the rally's drive `drive` (0 for the one drive of a rally
    /// with a course program): the file's `document`, or the name made of the mod, the rally and
    /// the drive. None: the rally has no such drive.
    pub fn document_base(&self, mod_id: &ModId, drive: usize) -> Option<String> {
        let (course, place) = match self.drives.get(drive) {
            Some(d) => (&d.course, Some(drive)),
            None if drive == 0 => (self.course.as_ref()?, None),
            None => return None,
        };
        Some(
            course
                .document
                .clone()
                .unwrap_or_else(|| made_base(mod_id, &self.id, place)),
        )
    }

    /// The documents of the rally's drives whose course a program of `program_mod` builds, in the
    /// rally's order: a rally of drives gives each drive's two ways, a rally with a course program
    /// the one way its stages go.
    pub fn drive_documents(&self, mod_id: &ModId, program_mod: &ModId) -> Vec<DriveDocument> {
        let mut found = Vec::new();
        let mut add = |drive: usize, base: &str, title: &str, backward: bool| {
            found.push(DriveDocument {
                target: target(base, backward),
                title: format!(
                    "{title}, {}",
                    if backward { "backwards" } else { "forwards" }
                ),
                drive,
                backward,
            });
        };
        if self
            .course
            .as_ref()
            .is_some_and(|c| c.mod_id == *program_mod)
        {
            let base = self.document_base(mod_id, 0).expect("the one drive");
            // Backwards when every stage is reversed (a course that goes both ways has the document of
            // the way its stages are listed).
            let backward = !self.stages.is_empty()
                && self
                    .stages
                    .iter()
                    .all(|s| s.direction == Direction::Reverse);
            add(0, &base, &self.name, backward);
        }
        for (n, drive) in self.drives.iter().enumerate() {
            if drive.course.mod_id != *program_mod {
                continue;
            }
            let base = self.document_base(mod_id, n).expect("the drive");
            let drive_name = drive
                .name
                .clone()
                .unwrap_or_else(|| format!("stage {}", n + 1));
            let title = format!("{}: {drive_name}", self.name);
            for backward in [false, true] {
                add(n, &base, &title, backward);
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modid(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    #[test]
    fn two_drives_with_one_target_are_found_with_the_places_of_both() {
        // Mod `a` rally `b__c` and mod `a__b` rally `c` are made one name.
        let one = made_base(&modid("a"), "b__c", None);
        let other = made_base(&modid("a__b"), "c", None);
        assert_eq!(one, other);
        let (x, y) = (target(&one, false), target(&other, false));
        let found = repeated(["wales_fwd", x.as_str(), "scot_back", y.as_str()]);
        assert_eq!(found, vec![(1, 3)]);
        assert!(repeated(["a_fwd", "a_back"]).is_empty());
    }

    #[test]
    fn a_base_name_is_plain_and_leaves_room_for_the_way() {
        assert!(check_base("wales").is_ok());
        assert!(check_base("a-b_9").is_ok());
        assert!(check_base("").is_err());
        assert!(check_base("Wales").is_err());
        assert!(check_base("a:b").is_err());
        assert!(check_base(&"a".repeat(MOST_BASE_BYTES)).is_ok());
        assert!(check_base(&"a".repeat(MOST_BASE_BYTES + 1)).is_err());
        let longest = target(&"a".repeat(MOST_BASE_BYTES), true);
        assert!(longest.len() <= MAX_EDITOR_TARGET_BYTES);
    }

    #[test]
    fn a_made_name_is_the_mod_the_rally_and_the_drive() {
        assert_eq!(
            made_base(&modid("tours"), "grand", Some(2)),
            "tours__grand__3"
        );
        assert_eq!(made_base(&modid("tours"), "one", None), "tours__one");
    }

    #[test]
    fn a_made_name_too_long_for_a_target_is_cut_with_a_hash_and_stays_the_same() {
        let long = "r".repeat(48);
        let a = made_base(&modid("tours"), &long, Some(0));
        assert_eq!(a.len(), MOST_BASE_BYTES);
        assert!(check_base(&a).is_ok());
        assert_eq!(a, made_base(&modid("tours"), &long, Some(0)));
        assert_ne!(a, made_base(&modid("tours"), &long, Some(1)));
    }

    #[test]
    fn the_hash_is_the_one_every_version_makes() {
        assert_eq!(fnv1a(b""), 0x811c_9dc5);
        assert_eq!(fnv1a(b"a"), 0xe40c_292c);
    }

    #[test]
    fn a_rally_of_drives_has_two_documents_for_each_drive_of_the_program() {
        let text = "name = \"Tour\"\n".to_owned()
            + &(1..=6)
                .map(|n| {
                    format!(
                        "[[drive]]\nname = \"D{n}\"\n[drive.course]\nprogram = \"{}:course_builder\"\n{}\
                         [[drive.stage]]\ncourse = 41\n[[drive.stage]]\ncourse = 42\n",
                        if n == 6 { "other" } else { "joined" },
                        if n == 1 { "document = \"old\"\n" } else { "" }
                    )
                })
                .collect::<String>();
        let rally = Rally::parse(&modid("tours"), "tour", &text).unwrap();
        let docs = rally.drive_documents(&modid("tours"), &modid("joined"));
        let targets: Vec<&str> = docs.iter().map(|d| d.target.as_str()).collect();
        assert_eq!(
            targets,
            [
                "old_fwd",
                "old_back",
                "tours__tour__2_fwd",
                "tours__tour__2_back",
                "tours__tour__3_fwd",
                "tours__tour__3_back",
                "tours__tour__4_fwd",
                "tours__tour__4_back",
                "tours__tour__5_fwd",
                "tours__tour__5_back",
            ]
        );
        assert_eq!(docs[0].title, "Tour: D1, forwards");
        assert_eq!((docs[1].drive, docs[1].backward), (0, true));
    }

    #[test]
    fn a_rally_with_a_course_program_has_the_one_document_of_its_way() {
        let text = "name = \"Mix\"\n[course]\nprogram = \"joined:course_builder\"\n\
            [[stage]]\ncourse = 41\ndirection = \"reverse\"\n[[stage]]\ncourse = 63\ndirection = \"reverse\"\n";
        let rally = Rally::parse(&modid("tours"), "mix", text).unwrap();
        let docs = rally.drive_documents(&modid("tours"), &modid("joined"));
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].target, "tours__mix_back");
        assert_eq!(docs[0].title, "Mix, backwards");
        assert!(
            rally
                .drive_documents(&modid("tours"), &modid("other"))
                .is_empty()
        );
    }
}
