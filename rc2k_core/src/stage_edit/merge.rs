//! The edit lists of several mods put together: each stage's lists applied in the mods' order, as
//! long as no two of them change the same thing. A mod whose list overlaps an earlier mod's in a
//! face taken away or a point moved is refused whole, with the reason; there is no silent "first
//! wins".

use super::edits::EditList;
use crate::mods::added::Assets;
use std::collections::BTreeMap;

/// The beginning and the end of a mod's file key (lower case, `/`) that is a stage's edit list.
const BEFORE: &str = "srclvls/level";
const AFTER: &str = "/cdat00c.edit.toml";

/// The stage a mod file's key is the edit list of (`srclvls/level41/cdat00c.edit.toml`: 41).
pub fn stage_of_key(key: &str) -> Option<u32> {
    let digits = key.strip_prefix(BEFORE)?.strip_suffix(AFTER)?;
    (digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// One mod's edit list files: its id and, for each, the file's key and its text (or why it could
/// not be read).
pub struct ModLists<'a> {
    pub id: &'a str,
    pub files: Vec<(String, Result<String, String>)>,
}

/// What putting the mods' lists together made.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Merged {
    /// Each stage's lists, applied together.
    pub stages: BTreeMap<u32, EditList>,
    /// The mods refused (their place in the order given and the reason), whose lists are not in
    /// `stages`.
    pub refused: Vec<(usize, String)>,
    /// For each stage in `stages`, the places (in the order given) of the mods whose lists make it.
    pub sources: BTreeMap<u32, Vec<usize>>,
}

/// The lists of `mods`, in their order, put together stage by stage.
pub fn merge(mods: &[ModLists<'_>]) -> Merged {
    merge_with(mods, &Assets::default())
}

/// `merge`, the lists' ids of added models and pictures turned into the numbers `assets` gives them.
pub fn merge_with(mods: &[ModLists<'_>], assets: &Assets) -> Merged {
    let mut merged = Merged::default();
    // Which mod each stage's lists so far came from, by stage.
    let mut from: BTreeMap<u32, Vec<(usize, EditList)>> = BTreeMap::new();
    for (place, one) in mods.iter().enumerate() {
        match read(one, assets) {
            Err(why) => merged.refused.push((place, why)),
            Ok(lists) => {
                let clash = lists.iter().find_map(|list| {
                    from.get(&list.stage)?.iter().find_map(|(earlier, held)| {
                        list.overlap(held).map(|overlap| {
                            format!(
                                "its edit list of stage {} and the mod {}'s {overlap}: two \
                                     mods cannot change the same thing, so the later one is \
                                     refused",
                                list.stage, mods[*earlier].id
                            )
                        })
                    })
                });
                if let Some(why) = clash {
                    merged.refused.push((place, why));
                    continue;
                }
                for list in lists {
                    if !list.is_empty() {
                        let places = merged.sources.entry(list.stage).or_default();
                        if places.last() != Some(&place) {
                            places.push(place);
                        }
                    }
                    merged
                        .stages
                        .entry(list.stage)
                        .or_insert_with(|| EditList::new(list.stage))
                        .absorb(&list);
                    from.entry(list.stage).or_default().push((place, list));
                }
            }
        }
    }
    merged
}

/// A mod's lists, read and checked against the stage their file names.
fn read(one: &ModLists<'_>, assets: &Assets) -> Result<Vec<EditList>, String> {
    let mut lists = Vec::new();
    for (key, text) in &one.files {
        let Some(stage) = stage_of_key(key) else {
            continue;
        };
        let text = text
            .as_ref()
            .map_err(|why| format!("the file {key} cannot be read: {why}"))?;
        let list =
            EditList::parse_with(text, assets).map_err(|e| format!("the file {key}: {e}"))?;
        if list.stage != stage {
            return Err(format!(
                "the file {key} is an edit list of stage {}, not of stage {stage}",
                list.stage
            ));
        }
        lists.push(list);
    }
    Ok(lists)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(stage: u32, faces: &[u32], points: &[u32]) -> String {
        let mut list = EditList::new(stage);
        for &f in faces {
            list.removed.insert(f, 0);
        }
        for &p in points {
            list.moved.insert(
                p,
                super::super::edits::PointMove {
                    from: [1, 1, 1],
                    to: [2, 2, 2],
                },
            );
        }
        list.to_text()
    }

    fn key(stage: u32) -> String {
        format!("srclvls/level{stage:02}/cdat00c.edit.toml")
    }

    fn one<'a>(id: &'a str, files: &[(u32, String)]) -> ModLists<'a> {
        ModLists {
            id,
            files: files
                .iter()
                .map(|(s, t)| (key(*s), Ok(t.clone())))
                .collect(),
        }
    }

    #[test]
    fn keys_name_their_stage() {
        assert_eq!(stage_of_key("srclvls/level41/cdat00c.edit.toml"), Some(41));
        assert_eq!(stage_of_key("srclvls/level07/cdat00c.edit.toml"), Some(7));
        for no in [
            "srclvls/level41/cdat00c",
            "srclvls/level4/cdat00c.edit.toml",
            "srclvls/levelxx/cdat00c.edit.toml",
            "files/a.pcx",
            "srclvls/level+1/cdat00c.edit.toml",
        ] {
            assert_eq!(stage_of_key(no), None, "{no}");
        }
    }

    #[test]
    fn lists_that_touch_different_things_apply_together_in_order() {
        let a = one("a", &[(41, text(41, &[1, 2], &[10]))]);
        let b = one(
            "b",
            &[(41, text(41, &[3], &[11])), (42, text(42, &[9], &[]))],
        );
        let merged = merge(&[a, b]);
        assert!(merged.refused.is_empty(), "{:?}", merged.refused);
        let s41 = &merged.stages[&41];
        assert_eq!(s41.removed.keys().copied().collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(s41.moved.keys().copied().collect::<Vec<_>>(), [10, 11]);
        assert_eq!(merged.stages[&42].removed.len(), 1);
        assert_eq!(merged.sources[&41], [0, 1]);
        assert_eq!(merged.sources[&42], [1]);
    }

    #[test]
    fn the_later_mod_that_touches_the_same_face_or_point_is_refused_with_the_reason() {
        let a = one(
            "a",
            &[(41, text(41, &[1, 2], &[10])), (42, text(42, &[5], &[]))],
        );
        let same_face = one("b", &[(41, text(41, &[2, 7], &[]))]);
        let same_point = one(
            "c",
            &[(42, text(42, &[6], &[])), (41, text(41, &[], &[10]))],
        );
        let fine = one("d", &[(41, text(41, &[8], &[]))]);
        let merged = merge(&[a, same_face, same_point, fine]);
        assert_eq!(merged.refused.len(), 2);
        assert_eq!(merged.refused[0].0, 1);
        assert!(
            merged.refused[0].1.contains("face 2"),
            "{}",
            merged.refused[0].1
        );
        assert!(
            merged.refused[0].1.contains("mod a"),
            "{}",
            merged.refused[0].1
        );
        assert!(merged.refused[0].1.contains("stage 41"));
        assert_eq!(merged.refused[1].0, 2);
        assert!(merged.refused[1].1.contains("point 10"));
        // A refused mod adds nothing, not even the stage of its that did not clash.
        assert!(!merged.stages[&42].removed.contains_key(&6));
        assert!(!merged.stages[&41].removed.contains_key(&7));
        assert!(merged.stages[&41].removed.contains_key(&8));
    }

    #[test]
    fn a_list_that_cannot_be_read_or_is_for_another_stage_refuses_its_mod() {
        let unreadable = ModLists {
            id: "u",
            files: vec![(key(41), Err("not UTF-8 text".to_owned()))],
        };
        let bad = one("b", &[(41, "format = 1\nstage = 41\nodd = 1\n".to_owned())]);
        let wrong = one("w", &[(41, text(42, &[1], &[]))]);
        let merged = merge(&[unreadable, bad, wrong]);
        assert_eq!(merged.refused.len(), 3);
        assert!(merged.refused[0].1.contains("not UTF-8"));
        assert!(merged.refused[1].1.contains(&key(41)));
        assert!(merged.refused[2].1.contains("not of stage 41"));
        assert!(merged.stages.is_empty());
    }

    #[test]
    fn two_mods_that_add_to_a_stage_refuse_the_later_one_and_a_look_change_applies_beside_an_add() {
        use super::super::look::{AddedFace, Look};
        let adding = |stage: u32| {
            let mut list = EditList::new(stage);
            list.base = Some(super::super::edits::Base {
                faces: 10,
                points: 20,
            });
            list.added_points = vec![[0, 0, 0]];
            list.added_faces = vec![AddedFace::new(Look::default(), [0, 1, 2, 3], None)];
            list.to_text()
        };
        let changing = |stage: u32, face: u32| {
            let mut list = EditList::new(stage);
            let from = Look::default();
            list.changed.insert(
                face,
                super::super::edits::LookChange {
                    from,
                    to: from.with_texture(2),
                },
            );
            list.to_text()
        };
        let a = one("a", &[(41, adding(41))]);
        let b = one("b", &[(41, adding(41))]);
        let c = one("c", &[(41, changing(41, 5))]);
        let d = one("d", &[(41, changing(41, 5))]);
        let merged = merge(&[a, b, c, d]);
        assert_eq!(merged.refused.len(), 2);
        assert_eq!(merged.refused[0].0, 1);
        assert!(
            merged.refused[0].1.contains("add"),
            "{}",
            merged.refused[0].1
        );
        assert_eq!(merged.refused[1].0, 3);
        assert!(merged.refused[1].1.contains("look of face 5"));
        let s41 = &merged.stages[&41];
        assert_eq!(s41.added_faces.len(), 1);
        assert_eq!(s41.changed.len(), 1);
        assert!(s41.base.is_some());
    }
}
