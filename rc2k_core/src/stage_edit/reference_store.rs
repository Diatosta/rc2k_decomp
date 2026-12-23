//! Where the stage editor keeps its reference pictures: on the player's machine, never in a mod.
//!
//! A picture a player traces from may hold personal things, and a mod is a folder that is shared,
//! so the lists of what lies where and copies of the pictures themselves live in the game's `var`
//! folder, one folder for each place the editor works on (`slot_folder`). The mod holds nothing of
//! them.

/// The folder of the reference pictures under the game's `var` folder.
pub const FOLDER: &str = "editor/reference";

/// The name of a place's list in its folder.
pub const LIST_FILE: &str = "references.toml";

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
    if name.is_empty() || name == LIST_FILE {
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

/// The reason a mod may not hold a list of reference pictures, with where they are kept now.
pub fn refusal(key: &str) -> String {
    format!(
        "{key} is a list of reference pictures, which are kept on the player's machine and not in a mod (they may hold personal things): take the file out of the mod (the editor keeps its reference pictures in var/{FOLDER})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn names_are_made_safe() {
        assert_eq!(safe_name("C:\\Users\\me\\My Map.PNG"), "My_Map.png");
        assert_eq!(safe_name("/home/me/maps/hill.jpg"), "hill.jpg");
        assert_eq!(safe_name("..hidden"), "hidden");
        assert_eq!(safe_name(".."), "picture-");
        assert_eq!(safe_name(""), "picture-");
        assert_eq!(safe_name("references.toml"), "picture-references.toml");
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

    #[test]
    fn a_mod_with_a_list_is_refused_with_the_new_place() {
        let why = refusal("stages/a/views.toml");
        assert!(why.contains("stages/a/views.toml"), "{why}");
        assert!(why.contains("var/editor/reference"), "{why}");
    }
}
