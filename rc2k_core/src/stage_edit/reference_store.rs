//! The reference pictures the stage editor the game once had kept for tracing: on the player's
//! machine, never in a mod.
//!
//! A picture a player traces from may hold personal things, and a mod is a folder that is shared,
//! so the lists of what lies where and copies of the pictures lived in the game's `var` folder. A
//! mod that holds such a list is still refused, with where the file belongs.

/// The folder of the reference pictures under the game's `var` folder.
pub const FOLDER: &str = "editor/reference";

/// The reason a mod may not hold a list of reference pictures, with where they are kept now.
pub fn refusal(key: &str) -> String {
    format!(
        "{key} is a list of reference pictures, which are kept on the player's machine and not in a mod (they may hold personal things): take the file out of the mod (the stage editor the game once had kept them in var/{FOLDER})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_with_a_list_is_refused_with_the_new_place() {
        let why = refusal("stages/a/views.toml");
        assert!(why.contains("stages/a/views.toml"), "{why}");
        assert!(why.contains("var/editor/reference"), "{why}");
    }
}
