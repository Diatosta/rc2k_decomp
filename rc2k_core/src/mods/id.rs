//! The names mods and their content go by: a mod's id (`wales`) and a piece of content's id
//! (`wales:night_rally`, the mod's id, a colon and the content's name inside the mod). Content
//! of the original game is not named this way: it keeps its numbers.
//!
//! Both are lower-case letters, digits, `_` and `-`, so that a mod's folder is named by its id
//! on every system (whatever the case rules of its files) and the id is written the same in
//! the options file, a replay and a saved game.

use std::fmt;

// The limits as macros, so that the messages that tell them are made from the same numbers.
macro_rules! most_id_len {
    () => {
        32
    };
}
macro_rules! most_name_len {
    () => {
        48
    };
}

/// The most characters of a mod's id.
pub const MOST_ID_LEN: usize = most_id_len!();
/// The most characters of a content name.
pub const MOST_NAME_LEN: usize = most_name_len!();

/// The most characters of a content id, `modid:name`: what a program's interface takes.
pub const MOST_CONTENT_ID_LEN: usize = rc2k_program::limits::MAX_ID_BYTES;
const _: () = assert!(MOST_CONTENT_ID_LEN == 80);

/// Why a text is not an id or a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadName(pub &'static str);

impl fmt::Display for BadName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for BadName {}

/// What a checked text names, which says its length limit and its wording.
#[derive(Clone, Copy)]
enum Kind {
    ModId,
    ContentName,
}

impl Kind {
    fn most(self) -> usize {
        match self {
            Kind::ModId => MOST_ID_LEN,
            Kind::ContentName => MOST_NAME_LEN,
        }
    }

    fn empty_message(self) -> &'static str {
        match self {
            Kind::ModId => "an id cannot be empty",
            Kind::ContentName => "a content name cannot be empty",
        }
    }

    fn too_long_message(self) -> &'static str {
        match self {
            Kind::ModId => concat!("an id is at most ", most_id_len!(), " characters"),
            Kind::ContentName => concat!(
                "a content name is at most ",
                most_name_len!(),
                " characters"
            ),
        }
    }
}

/// `text` if it is one of the allowed characters and not longer than `kind` allows.
fn checked(text: &str, kind: Kind) -> Result<(), BadName> {
    if text.is_empty() {
        return Err(BadName(kind.empty_message()));
    }
    if text.len() > kind.most() {
        return Err(BadName(kind.too_long_message()));
    }
    if !text
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(BadName(
            "ids and names hold only lower-case letters, digits, `_` and `-`",
        ));
    }
    Ok(())
}

/// Whether `text` is a content name (a setting's id inside its mod is one too).
pub fn check_name(text: &str) -> Result<(), BadName> {
    checked(text, Kind::ContentName)
}

/// A mod's id, which is also the name of its folder.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModId(String);

impl ModId {
    /// The id `text` names.
    pub fn new(text: &str) -> Result<Self, BadName> {
        checked(text, Kind::ModId)?;
        if super::overlay::is_device_name(text) {
            return Err(BadName(
                "an id cannot be a Windows device name (`con`, `nul`, `com1`...)",
            ));
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ModId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::str::FromStr for ModId {
    type Err = BadName;
    fn from_str(text: &str) -> Result<Self, BadName> {
        Self::new(text)
    }
}

/// A piece of a mod's content: the mod's id and the content's name inside the mod.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentId {
    pub mod_id: ModId,
    name: String,
}

impl ContentId {
    /// The content `name` of the mod `mod_id`.
    pub fn new(mod_id: ModId, name: &str) -> Result<Self, BadName> {
        checked(name, Kind::ContentName)?;
        // The longest id and the longest name together are one more than a program may be
        // given: such an id would refuse the whole registry of every program.
        if mod_id.as_str().len() + 1 + name.len() > MOST_CONTENT_ID_LEN {
            return Err(BadName(
                "a content id (the mod's id, a colon and the name) is at most 80 characters",
            ));
        }
        Ok(Self {
            mod_id,
            name: name.to_owned(),
        })
    }

    /// The name inside the mod.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// `modid:name`, as it is written in files.
impl fmt::Display for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.mod_id, self.name)
    }
}

impl std::str::FromStr for ContentId {
    type Err = BadName;
    fn from_str(text: &str) -> Result<Self, BadName> {
        let Some((mod_id, name)) = text.split_once(':') else {
            return Err(BadName("a content id is `modid:name`; there is no colon"));
        };
        Self::new(mod_id.parse()?, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The longest mod id with the longest name is one character more than a program takes.
    #[test]
    fn a_content_id_is_no_longer_than_a_program_may_be_given() {
        let long_mod: ModId = "m".repeat(MOST_ID_LEN).parse().unwrap();
        let name = "n".repeat(MOST_NAME_LEN);
        assert!(ContentId::new(long_mod.clone(), &name).is_err());
        let fits = ContentId::new(long_mod, &name[1..]).unwrap();
        assert_eq!(fits.to_string().len(), MOST_CONTENT_ID_LEN);
    }

    /// The refusals name the limits the checks use.
    #[test]
    fn too_long_messages_state_the_limits() {
        assert!(
            Kind::ModId
                .too_long_message()
                .contains(&MOST_ID_LEN.to_string())
        );
        assert!(
            Kind::ContentName
                .too_long_message()
                .contains(&MOST_NAME_LEN.to_string())
        );
    }

    #[test]
    fn a_windows_device_name_is_not_an_id() {
        for bad in ["con", "nul", "aux", "prn", "com1", "lpt9", "com0", "lpt0"] {
            assert!(ModId::new(bad).is_err(), "{bad}");
        }
        assert!(ModId::new("com10").is_ok());
    }

    #[test]
    fn ids_take_lower_case_digits_and_two_signs() {
        for good in ["wales", "a", "night-2_x", &"x".repeat(MOST_ID_LEN)] {
            assert_eq!(ModId::new(good).unwrap().as_str(), good);
        }
        for bad in [
            "",
            "Wales",
            "a b",
            "a:b",
            "a/b",
            "\u{e9}",
            &"x".repeat(MOST_ID_LEN + 1),
        ] {
            assert!(ModId::new(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_content_id_is_written_and_read_the_same() {
        let id: ContentId = "wales:night_rally".parse().unwrap();
        assert_eq!(id.mod_id.as_str(), "wales");
        assert_eq!(id.name(), "night_rally");
        assert_eq!(id.to_string(), "wales:night_rally");
        assert_eq!(id.to_string().parse::<ContentId>().unwrap(), id);
    }

    #[test]
    fn a_content_id_has_one_colon_and_two_good_halves() {
        for bad in [
            "wales",
            ":x",
            "wales:",
            "wales:a:b",
            "Wales:x",
            "wales:X",
            "wales: x",
        ] {
            assert!(bad.parse::<ContentId>().is_err(), "{bad:?}");
        }
        let long = format!("m:{}", "n".repeat(MOST_NAME_LEN + 1));
        assert!(long.parse::<ContentId>().is_err());
        assert!(
            format!("m:{}", "n".repeat(MOST_NAME_LEN))
                .parse::<ContentId>()
                .is_ok()
        );
    }
}
