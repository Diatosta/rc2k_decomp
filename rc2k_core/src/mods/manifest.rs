//! The manifest every mod folder holds, `mod.toml`:
//!
//! ```toml
//! id = "wales-night"            # the folder's name
//! name = "Wales at night"       # what the mods page shows
//! version = "1.2.0"             # major.minor.patch
//! author = "A. Driver"
//! description = "Night versions of the Welsh stages."
//! ```
//!
//! Every field is needed except `description`. A field this program does not know is refused,
//! so a manifest written for a later program is not half understood; `wasm` and `settings` are
//! named because later programs will use them (a mod's code, and the options it offers): a mod
//! that sets them is refused now, for what it needs is not here.

use super::id::ModId;
use serde::Deserialize;
use std::fmt;

/// A mod's version, `major.minor.patch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl std::str::FromStr for Version {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let bad = || format!("the version `{text}` is not major.minor.patch (three numbers)");
        let mut parts = text.split('.');
        let mut number = || -> Result<u32, String> {
            let part = parts.next().ok_or_else(bad)?;
            // Digits only: no sign, no space, no empty part.
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad());
            }
            part.parse().map_err(|_| bad())
        };
        let version = Version {
            major: number()?,
            minor: number()?,
            patch: number()?,
        };
        if parts.next().is_some() {
            return Err(bad());
        }
        Ok(version)
    }
}

/// The text fields as the file has them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    id: String,
    name: String,
    version: String,
    author: String,
    #[serde(default)]
    description: String,
    /// Reserved: a mod's code.
    wasm: Option<toml::Value>,
    /// Reserved: the options a mod offers.
    settings: Option<toml::Value>,
}

/// A mod's manifest, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub id: ModId,
    pub name: String,
    pub version: Version,
    pub author: String,
    pub description: String,
}

/// The longest name, author and description kept (a page shows them in a line).
pub const MOST_TEXT_LEN: usize = 200;

/// Control characters have no place in a name shown on a page or written to a log.
fn plain(text: &str, field: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("`{field}` is empty"));
    }
    if text.chars().count() > MOST_TEXT_LEN {
        return Err(format!(
            "`{field}` is longer than {MOST_TEXT_LEN} characters"
        ));
    }
    if text.chars().any(char::is_control) {
        return Err(format!("`{field}` holds a control character"));
    }
    Ok(())
}

impl Manifest {
    /// The manifest `text` holds; the reason in words when it is not one this program accepts.
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let raw: Raw = toml::from_str(text).map_err(|e| format!("mod.toml: {}", one_line(&e)))?;
        for (field, reserved) in [("wasm", &raw.wasm), ("settings", &raw.settings)] {
            if reserved.is_some() {
                return Err(format!(
                    "mod.toml: `{field}` is not supported by this program yet"
                ));
            }
        }
        let id = ModId::new(&raw.id).map_err(|e| format!("mod.toml: id `{}`: {e}", raw.id))?;
        plain(&raw.name, "name")?;
        plain(&raw.author, "author")?;
        if !raw.description.is_empty() {
            plain(&raw.description, "description")?;
        }
        let version = raw.version.parse().map_err(|e| format!("mod.toml: {e}"))?;
        Ok(Manifest {
            id,
            name: raw.name,
            version,
            author: raw.author,
            description: raw.description,
        })
    }
}

/// The parser's message on one line (it quotes the file's text under a line number).
fn one_line(e: &toml::de::Error) -> String {
    let message = e.message();
    match e.span() {
        Some(_) => message.lines().next().unwrap_or(message).to_owned(),
        None => message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "id = \"night\"\nname = \"Night\"\nversion = \"1.2.3\"\nauthor = \"A\"\n";

    #[test]
    fn a_manifest_with_every_field_is_taken() {
        let m = Manifest::parse(&format!("{GOOD}description = \"d\"")).unwrap();
        assert_eq!(m.id.as_str(), "night");
        assert_eq!(m.name, "Night");
        assert_eq!(m.author, "A");
        assert_eq!(m.description, "d");
        assert_eq!(m.version.to_string(), "1.2.3");
        assert_eq!(Manifest::parse(GOOD).unwrap().description, "");
    }

    #[test]
    fn a_missing_field_is_named() {
        let e = Manifest::parse("id = \"x\"\nname = \"n\"\nversion = \"1.0.0\"").unwrap_err();
        assert!(e.contains("author"), "{e}");
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let e = Manifest::parse(&format!("{GOOD}colour = 3")).unwrap_err();
        assert!(e.contains("colour"), "{e}");
    }

    #[test]
    fn reserved_fields_are_refused_with_their_names() {
        for field in ["wasm", "settings"] {
            let e = Manifest::parse(&format!("{GOOD}{field} = \"x\"")).unwrap_err();
            assert!(e.contains(field) && e.contains("yet"), "{e}");
        }
    }

    #[test]
    fn versions_are_three_plain_numbers() {
        assert_eq!(
            "0.10.7".parse::<Version>().unwrap(),
            Version {
                major: 0,
                minor: 10,
                patch: 7
            }
        );
        assert!("1.0.0".parse::<Version>().unwrap() < "1.0.10".parse().unwrap());
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1..3",
            "a.b.c",
            "1.2.-3",
            "+1.2.3",
            "1.2.3 ",
            "99999999999.0.0",
        ] {
            assert!(bad.parse::<Version>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_id_and_the_texts_are_checked() {
        let with = |field: &str, value: &str| {
            GOOD.lines()
                .map(|l| {
                    if l.starts_with(field) {
                        format!("{field} = \"{value}\"")
                    } else {
                        l.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert!(Manifest::parse(&with("id", "Night")).is_err());
        assert!(Manifest::parse(&with("name", " ")).is_err());
        assert!(Manifest::parse(&with("author", "a\\u0007b")).is_err());
        assert!(Manifest::parse(&with("name", &"n".repeat(MOST_TEXT_LEN + 1))).is_err());
        assert!(Manifest::parse(&with("version", "1.2")).is_err());
        assert!(Manifest::parse("not toml at all =").is_err());
    }
}
