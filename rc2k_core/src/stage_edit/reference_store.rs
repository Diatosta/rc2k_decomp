//! Where the stage editor keeps its reference pictures: on the player's machine, never in a mod.
//!
//! A picture a player traces from may hold personal things, and a mod is a folder that is shared,
//! so the lists of what lies where and copies of the pictures themselves live in the game's `var`
//! folder, one folder for each place the editor works on (`slot_folder`). The mod holds nothing of
//! them. An older mod's list (`Slot::old_file`) is moved there once (`move_list`).

use super::references::References;

/// The folder of the reference pictures under the game's `var` folder.
pub const FOLDER: &str = "editor/reference";

/// The name of a place's list in its folder.
pub const LIST_FILE: &str = "references.toml";

/// The name stem a list moved out of a mod gets when the place already has a list of its own
/// (the own list is never overwritten); a number and `.toml` follow.
pub const MOVED_STEM: &str = "references-from-mod";

/// The longest a picture copy's file name is kept.
pub const MOST_NAME: usize = 64;

/// The folder name for a mod that is the game's own (no mod named).
const GAME: &str = "game";

/// What the editor works on: the place a list of reference pictures belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    /// A stage of the mod's own (`stages/<name>`).
    Stage(String),
    /// A stage of the game, edited by a list of edits (`srclvls/level<NN>`).
    Level(u32),
    /// The course a mode's program builds (`editor/<mode>/<target>`).
    Course { mode: String, target: String },
}

/// A name made of letters, digits, `-` and `_` only (any other character becomes `_`).
fn clean(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl Slot {
    /// The parts of the path, under a mod's folder, where older versions kept this place's list.
    pub fn old_file(&self) -> Vec<String> {
        match self {
            Slot::Stage(name) => vec![
                "stages".to_owned(),
                clean(name),
                crate::mods::stage::VIEWS.to_owned(),
            ],
            Slot::Level(number) => vec![
                "srclvls".to_owned(),
                format!("level{number:02}"),
                "cdat00c.views.toml".to_owned(),
            ],
            Slot::Course { mode, target } => vec![
                "editor".to_owned(),
                clean(mode),
                format!("{}.views.toml", clean(target)),
            ],
        }
    }

    /// The place an older list's file belongs to, by its path under a mod's folder (the reverse of
    /// `old_file`); `None` when the path is no such file.
    pub fn from_old_file(key: &str) -> Option<Slot> {
        let parts: Vec<&str> = key.split('/').collect();
        match parts.as_slice() {
            ["stages", name, file] if *file == crate::mods::stage::VIEWS && !name.is_empty() => {
                Some(Slot::Stage((*name).to_owned()))
            }
            ["srclvls", level, "cdat00c.views.toml"] => level
                .strip_prefix("level")
                .and_then(|n| n.parse().ok())
                .map(Slot::Level),
            ["editor", mode, file] if !mode.is_empty() => file
                .strip_suffix(".views.toml")
                .filter(|target| !target.is_empty())
                .map(|target| Slot::Course {
                    mode: (*mode).to_owned(),
                    target: target.to_owned(),
                }),
            _ => None,
        }
    }

    /// The name of this place's own folder (under the mod's).
    fn name(&self) -> String {
        match self {
            Slot::Stage(name) => format!("stage-{}", clean(name)),
            Slot::Level(number) => format!("level{number:02}"),
            Slot::Course { mode, target } => format!("course-{}-{}", clean(mode), clean(target)),
        }
    }
}

/// The folder of a place's list and pictures, as the parts of a path under the game's `var`
/// folder: `editor/reference/<mod id, or "game">/<place>`.
pub fn slot_folder(mod_id: &str, slot: &Slot) -> Vec<String> {
    let mod_part = match clean(mod_id) {
        id if id.is_empty() => GAME.to_owned(),
        id => id,
    };
    let mut parts: Vec<String> = FOLDER.split('/').map(str::to_owned).collect();
    parts.push(mod_part);
    parts.push(slot.name());
    parts
}

/// A name a picture's copy can be given: the last part of a path with every character but letters,
/// digits, `-`, `_` and `.` replaced, no dot first (no hidden file, no `..`), at most `MOST_NAME`
/// characters with its ending kept, and never empty.
pub fn safe_name(path: &str) -> String {
    let last = path.rsplit(['/', '\\']).next().unwrap_or("");
    let kept: String = last
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let kept = kept.trim_start_matches('.');
    let name = match kept.rsplit_once('.') {
        Some((stem, ending)) if !stem.is_empty() && ending.len() <= 8 => {
            let room = MOST_NAME.saturating_sub(ending.len() + 1).max(1);
            let stem: String = stem.chars().take(room).collect();
            format!("{stem}.{}", ending.to_ascii_lowercase())
        }
        _ => kept.chars().take(MOST_NAME).collect(),
    };
    if name.is_empty() || name == LIST_FILE || name.starts_with(MOVED_STEM) {
        // Not a name that could be taken for a list.
        format!("picture-{name}")
    } else {
        name
    }
}

/// Whether `name` is a plain name of a picture copy in a place's folder (what `safe_name` makes):
/// the only kind of path a stored list may hold.
pub fn is_copy_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MOST_NAME * 2 && safe_name(name) == name
}

/// `wanted`, or `wanted` with a number before its ending (`map-2.png`) when `taken` says the
/// name is in use: the first free one.
pub fn unique_name(wanted: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(wanted) {
        return wanted.to_owned();
    }
    let (stem, ending) = match wanted.rsplit_once('.') {
        Some((stem, ending)) => (stem, format!(".{ending}")),
        None => (wanted, String::new()),
    };
    (2u32..)
        .map(|n| format!("{stem}-{n}{ending}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| wanted.to_owned())
}

/// A list taken out of a mod: the list with its pictures renamed to their copies, and what was
/// not moved.
#[derive(Debug)]
pub struct Moved {
    pub list: References,
    /// How many pictures were copied.
    pub copied: usize,
    /// The pictures that could not be read, as the list named them (the last part only), with why.
    pub unreadable: Vec<(String, String)>,
}

/// An older list's content made ready for the place's folder. `copy` takes a picture's path as the
/// list named it and returns the name its copy was given in the folder, or why it could not be
/// read. A picture used by several sides is copied once. A side whose picture cannot be read keeps
/// its figures and gets the picture's plain name, so that the path of the player's machine goes
/// nowhere (the picture can be chosen again).
pub fn move_list(list: &References, mut copy: impl FnMut(&str) -> Result<String, String>) -> Moved {
    let mut out = list.clone();
    let mut done: Vec<(String, Result<String, String>)> = Vec::new();
    let mut copied = 0;
    let mut unreadable = Vec::new();
    for side in super::ortho::Side::ALL {
        let Some(entry) = out.get_mut(side) else {
            continue;
        };
        if entry.path.is_empty() {
            continue;
        }
        let source = entry.path.clone();
        let result = match done.iter().find(|(s, _)| *s == source) {
            Some((_, r)) => r.clone(),
            None => {
                let r = copy(&source);
                if r.is_ok() {
                    copied += 1;
                }
                done.push((source.clone(), r.clone()));
                r
            }
        };
        match result {
            Ok(name) => entry.path = name,
            Err(why) => {
                let plain = safe_name(&source);
                if !unreadable.iter().any(|(n, _)| *n == plain) {
                    unreadable.push((plain.clone(), why));
                }
                entry.path = plain;
            }
        }
    }
    Moved {
        list: out,
        copied,
        unreadable,
    }
}

/// The line the status shows after a list was moved out of a mod: what moved where, and what did
/// not. `kept_both`: the place had a list of its own, so the moved one is saved beside it as
/// `moved_as`.
pub fn moved_text(moved: &Moved, moved_as: &str, kept_both: bool) -> String {
    let mut text = format!(
        "reference pictures moved out of the mod into this machine's own folder (var/{FOLDER}): {} picture(s) copied",
        moved.copied
    );
    if kept_both {
        text.push_str(&format!(
            "; the place already had its own list, which is untouched, so the mod's is saved beside it as {moved_as}"
        ));
    }
    for (name, why) in &moved.unreadable {
        text.push_str(&format!(
            "; {name} not copied: {why} - choose the picture again (Choose...) to copy it"
        ));
    }
    text
}

/// The reason a mod may not hold a list of reference pictures, with where they are kept now.
pub fn refusal(key: &str) -> String {
    format!(
        "{key} is a list of reference pictures, which are kept on the player's machine and not in a mod (they may hold personal things): open the stage in the stage editor, which moves it to var/{FOLDER}, or take the file out"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::ortho::Side;

    #[test]
    fn a_places_folder_is_under_its_mod() {
        let parts = slot_folder("flats", &Slot::Stage("hill top".to_owned()));
        assert_eq!(parts.join("/"), "editor/reference/flats/stage-hill_top");
        assert_eq!(
            slot_folder("", &Slot::Level(5)).join("/"),
            "editor/reference/game/level05"
        );
        let course = Slot::Course {
            mode: "joins".to_owned(),
            target: "wales".to_owned(),
        };
        assert_eq!(
            slot_folder("c", &course).join("/"),
            "editor/reference/c/course-joins-wales"
        );
        // Never a way out of the folder.
        let parts = slot_folder("../x", &Slot::Stage("../..".to_owned()));
        assert!(parts.iter().all(|p| !p.contains(['/', '.'])));
    }

    #[test]
    fn the_old_files_are_where_the_editor_kept_them() {
        assert_eq!(
            Slot::Stage("hill".into()).old_file().join("/"),
            "stages/hill/views.toml"
        );
        assert_eq!(
            Slot::Level(41).old_file().join("/"),
            "srclvls/level41/cdat00c.views.toml"
        );
        let course = Slot::Course {
            mode: "joins".into(),
            target: "wales".into(),
        };
        assert_eq!(course.old_file().join("/"), "editor/joins/wales.views.toml");
    }

    #[test]
    fn an_old_files_place_is_read_from_its_path() {
        for slot in [
            Slot::Stage("hill".to_owned()),
            Slot::Level(41),
            Slot::Course {
                mode: "joins".to_owned(),
                target: "wales".to_owned(),
            },
        ] {
            assert_eq!(Slot::from_old_file(&slot.old_file().join("/")), Some(slot));
        }
        for key in [
            "stages/views.toml",
            "stages//views.toml",
            "stages/a/b/views.toml",
            "srclvls/levelx/cdat00c.views.toml",
            "srclvls/level41/cdat00c.edit.toml",
            "editor/joins/.views.toml",
            "editor/joins/wales.toml",
            "files/a.views.toml",
        ] {
            assert_eq!(Slot::from_old_file(key), None, "{key}");
        }
    }

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe_name("C:\\Users\\me\\My Map.PNG"), "My_Map.png");
        assert_eq!(safe_name("/home/me/maps/hill.jpg"), "hill.jpg");
        assert_eq!(safe_name("..hidden"), "hidden");
        assert_eq!(safe_name(".."), "picture-");
        assert_eq!(safe_name(""), "picture-");
        assert_eq!(safe_name("references.toml"), "picture-references.toml");
        assert_eq!(
            safe_name("references-from-mod.toml"),
            "picture-references-from-mod.toml"
        );
        let long = format!("{}.png", "a".repeat(200));
        let name = safe_name(&long);
        assert_eq!(name.len(), MOST_NAME);
        assert!(name.ends_with(".png"));
        assert!(is_copy_name(&name));
        assert!(!is_copy_name("../a.png"));
        assert!(!is_copy_name("sub/a.png"));
        assert!(!is_copy_name(""));
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let taken = ["a.png", "a-2.png"];
        assert_eq!(unique_name("b.png", |n| taken.contains(&n)), "b.png");
        assert_eq!(unique_name("a.png", |n| taken.contains(&n)), "a-3.png");
        assert_eq!(unique_name("a", |n| n == "a"), "a-2");
    }

    fn list(paths: &[(Side, &str)]) -> References {
        let mut list = References::default();
        for (side, path) in paths {
            list.entry(*side, [0.0; 2]).path = (*path).to_owned();
        }
        list
    }

    #[test]
    fn a_list_is_moved_with_its_pictures_copied_once() {
        let old = list(&[
            (Side::Top, "/home/me/maps/hill.png"),
            (Side::Front, "/home/me/maps/hill.png"),
            (Side::Left, "maps/gone.png"),
            (Side::Back, "C:\\pics\\side.png"),
        ]);
        let mut asked = Vec::new();
        let moved = move_list(&old, |path| {
            asked.push(path.to_owned());
            if path.contains("gone") {
                Err("not a file".to_owned())
            } else {
                Ok(safe_name(path))
            }
        });
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert_eq!(moved.copied, 2);
        assert_eq!(moved.list.get(Side::Top).unwrap().path, "hill.png");
        assert_eq!(moved.list.get(Side::Front).unwrap().path, "hill.png");
        assert_eq!(moved.list.get(Side::Back).unwrap().path, "side.png");
        // The one that failed keeps its figures and loses its path.
        assert_eq!(moved.list.get(Side::Left).unwrap().path, "gone.png");
        assert_eq!(
            moved.unreadable,
            [("gone.png".to_owned(), "not a file".to_owned())]
        );
        let text = moved_text(&moved, "references-from-mod.toml", true);
        assert!(text.contains("2 picture(s)"), "{text}");
        assert!(text.contains("references-from-mod.toml"), "{text}");
        assert!(text.contains("gone.png not copied: not a file"), "{text}");
        assert!(
            text.contains("choose the picture again (Choose...)"),
            "{text}"
        );
    }

    #[test]
    fn a_mod_with_a_list_is_refused_with_the_new_place() {
        let why = refusal("stages/a/views.toml");
        assert!(why.contains("stages/a/views.toml"), "{why}");
        assert!(why.contains("var/editor/reference"), "{why}");
    }
}
