//! The groups the Objects window lists the objects in.

/// The most characters a group's name a mod gives may have.
pub const MOST_GROUP_LEN: usize = 24;

/// Whether `name` is a group name a mod may give: 1 to `MOST_GROUP_LEN` characters, letters, digits,
/// spaces, `-`, `_` and `'`, starting with a letter or digit and ending with one (so the tab shows
/// what was written).
pub fn check_group_name(name: &str) -> Result<(), String> {
    let count = name.chars().count();
    if count == 0 || count > MOST_GROUP_LEN {
        return Err(format!(
            "a group name has 1 to {MOST_GROUP_LEN} characters, not {count}"
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\''))
    {
        return Err("a group name may hold letters, digits, spaces, - _ and ' only".to_owned());
    }
    let edge = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    if !edge(name.chars().next()) || !edge(name.chars().next_back()) {
        return Err("a group name starts and ends with a letter or a digit".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_names_a_mod_gives_are_checked_plainly() {
        for good in ["Vehicles", "Tractors", "Old 2-stroke", "Rock's", "a"] {
            assert!(check_group_name(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            " x",
            "x ",
            "-x",
            "a/b",
            "tab\tx",
            "<b>",
            "x\u{202e}y",
            &"n".repeat(25),
        ] {
            assert!(check_group_name(bad).is_err(), "{bad:?}");
        }
    }
}
