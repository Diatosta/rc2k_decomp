//! The texture browser's favourites and named collections: which textures the editor's user has
//! starred, and the lists they have made of them, kept in one file (`var/rc2k_texture_sets.toml`)
//! that the stage editor and, later, the join editor share. A texture is named by what makes it
//! the same texture wherever it is used (`TextureId`), so a collection is not tied to a stage.
//!
//! ```toml
//! format = 1
//! favourites = ["game:1234", "mod:sample:flat:902"]
//!
//! [[collection]]
//! name = "Tarmac"
//! textures = ["game:16", "game:17"]
//! ```
//!
//! A texture that is in a list but no longer exists (a mod taken away) stays in it: `status` says
//! which of a list's textures are there, so the browser can show the others as missing.

use super::EditError;
use serde::{Deserialize, Serialize};

/// The file's format.
pub const FORMAT: u32 = 1;
/// The most collections, textures in one list and bytes of the file taken.
pub const MOST_COLLECTIONS: usize = 64;
pub const MOST_TEXTURES: usize = 4096;
pub const MOST_BYTES: usize = 1 << 20;
/// The most characters of a collection's name.
pub const MOST_NAME: usize = 40;

/// A texture, by what it is rather than where a stage keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TextureId {
    /// One of the game's textures: its texture number (the picture's number times 16 and the place
    /// on the picture's sheet), which every stage's table lists the same way.
    Game(u32),
    /// A picture a stage of a mod brings: the mod, the stage in it and the picture's number.
    Mod {
        mod_id: String,
        stage: String,
        picture: u32,
    },
    /// A picture a mod adds (`mods::added`), by its id.
    Added(String),
}

impl std::fmt::Display for TextureId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Game(kind) => write!(f, "game:{kind}"),
            Self::Mod {
                mod_id,
                stage,
                picture,
            } => write!(f, "mod:{mod_id}:{stage}:{picture}"),
            Self::Added(id) => write!(f, "added:{id}"),
        }
    }
}

impl TextureId {
    /// The texture a file's text names, or why it names none.
    pub fn parse(text: &str) -> Result<Self, EditError> {
        let bad = || EditError::new(format!("\"{text}\" does not name a texture"));
        if let Some(kind) = text.strip_prefix("game:") {
            return kind.parse().map(Self::Game).map_err(|_| bad());
        }
        if let Some(id) = text.strip_prefix("added:") {
            return crate::mods::added::check_id(id)
                .map(|()| Self::Added(id.to_owned()))
                .map_err(|_| bad());
        }
        let rest = text.strip_prefix("mod:").ok_or_else(bad)?;
        // The picture and the stage come off the end: a mod's id has no colon.
        let (rest, picture) = rest.rsplit_once(':').ok_or_else(bad)?;
        let (mod_id, stage) = rest.split_once(':').ok_or_else(bad)?;
        if mod_id.is_empty() || stage.is_empty() {
            return Err(bad());
        }
        Ok(Self::Mod {
            mod_id: mod_id.to_owned(),
            stage: stage.to_owned(),
            picture: picture.parse().map_err(|_| bad())?,
        })
    }
}

/// A named list of textures.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collection {
    pub name: String,
    pub textures: Vec<TextureId>,
}

/// The favourites and the collections, in the order the user made them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextureSets {
    pub favourites: Vec<TextureId>,
    pub collections: Vec<Collection>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default)]
    favourites: Vec<String>,
    #[serde(default)]
    collection: Vec<CollectionText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CollectionText {
    name: String,
    #[serde(default)]
    textures: Vec<String>,
}

/// The textures `texts` name, each once.
fn ids_of(what: &str, texts: &[String]) -> Result<Vec<TextureId>, EditError> {
    if texts.len() > MOST_TEXTURES {
        return Err(EditError::new(format!(
            "{what} has more than {MOST_TEXTURES} textures"
        )));
    }
    let mut ids: Vec<TextureId> = Vec::with_capacity(texts.len());
    for text in texts {
        let id = TextureId::parse(text)?;
        if ids.contains(&id) {
            return Err(EditError::new(format!("{what} names {text} twice")));
        }
        ids.push(id);
    }
    Ok(ids)
}

/// Why `name` cannot be a collection's name, if it cannot.
fn check_name(name: &str) -> Result<(), EditError> {
    if name.trim().is_empty() {
        return Err(EditError::new("a collection needs a name"));
    }
    if name.trim() != name {
        return Err(EditError::new(
            "a collection's name does not start or end with a space",
        ));
    }
    if name.chars().count() > MOST_NAME {
        return Err(EditError::new(format!(
            "a collection's name is at most {MOST_NAME} characters"
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(EditError::new(
            "a collection's name has a control character",
        ));
    }
    Ok(())
}

impl TextureSets {
    /// The file's text read, or why it is refused (a damaged file, another format, a name twice).
    pub fn parse(text: &str) -> Result<Self, EditError> {
        if text.len() > MOST_BYTES {
            return Err(EditError::new("the texture sets file is too large"));
        }
        let file: FileText = toml::from_str(text).map_err(|e| {
            EditError::new(format!(
                "the texture sets file: {}",
                crate::mods::toml_error::located(&e, text)
            ))
        })?;
        if file.format != FORMAT {
            return Err(EditError::new(format!(
                "the texture sets file is of format {}, this program reads format {FORMAT}",
                file.format
            )));
        }
        if file.collection.len() > MOST_COLLECTIONS {
            return Err(EditError::new(format!(
                "the texture sets file has more than {MOST_COLLECTIONS} collections"
            )));
        }
        let favourites = ids_of("the favourites", &file.favourites)?;
        let mut collections: Vec<Collection> = Vec::with_capacity(file.collection.len());
        for c in file.collection {
            check_name(&c.name)?;
            if collections.iter().any(|k| k.name == c.name) {
                return Err(EditError::new(format!(
                    "the texture sets file has the collection \"{}\" twice",
                    c.name
                )));
            }
            let textures = ids_of(&format!("the collection \"{}\"", c.name), &c.textures)?;
            collections.push(Collection {
                name: c.name,
                textures,
            });
        }
        Ok(Self {
            favourites,
            collections,
        })
    }

    /// The file's text. An error is returned, never an empty text that would be written over the
    /// player's file.
    pub fn to_text(&self) -> Result<String, EditError> {
        let file = FileText {
            format: FORMAT,
            favourites: self.favourites.iter().map(ToString::to_string).collect(),
            collection: self
                .collections
                .iter()
                .map(|c| CollectionText {
                    name: c.name.clone(),
                    textures: c.textures.iter().map(ToString::to_string).collect(),
                })
                .collect(),
        };
        let mut text =
            String::from("# The stage editor's favourite textures and collections of textures.\n");
        let body = toml::to_string(&file)
            .map_err(|e| EditError::new(format!("the lists cannot be written as text: {e}")))?;
        text.push_str(&body);
        Ok(text)
    }

    pub fn is_favourite(&self, id: &TextureId) -> bool {
        self.favourites.contains(id)
    }

    /// `id` starred (or not any more). `false` when the list is full.
    pub fn set_favourite(&mut self, id: &TextureId, on: bool) -> bool {
        let at = self.favourites.iter().position(|f| f == id);
        match (on, at) {
            (true, None) if self.favourites.len() >= MOST_TEXTURES => return false,
            (true, None) => self.favourites.push(id.clone()),
            (false, Some(at)) => {
                self.favourites.remove(at);
            }
            _ => {}
        }
        true
    }

    /// A new, empty collection named `name`; its place.
    pub fn make_collection(&mut self, name: &str) -> Result<usize, EditError> {
        check_name(name)?;
        if self.collections.len() >= MOST_COLLECTIONS {
            return Err(EditError::new(format!(
                "there is room for {MOST_COLLECTIONS} collections"
            )));
        }
        if self.collections.iter().any(|c| c.name == name) {
            return Err(EditError::new(format!(
                "there is a collection \"{name}\" already"
            )));
        }
        self.collections.push(Collection {
            name: name.to_owned(),
            textures: Vec::new(),
        });
        Ok(self.collections.len() - 1)
    }

    /// Collection `at` named `name`.
    pub fn rename_collection(&mut self, at: usize, name: &str) -> Result<(), EditError> {
        check_name(name)?;
        if self
            .collections
            .iter()
            .enumerate()
            .any(|(k, c)| k != at && c.name == name)
        {
            return Err(EditError::new(format!(
                "there is a collection \"{name}\" already"
            )));
        }
        self.collections
            .get_mut(at)
            .ok_or_else(|| EditError::new("there is no such collection"))?
            .name = name.to_owned();
        Ok(())
    }

    /// Collection `at` deleted (its textures stay what they are).
    pub fn delete_collection(&mut self, at: usize) -> Result<(), EditError> {
        if at >= self.collections.len() {
            return Err(EditError::new("there is no such collection"));
        }
        self.collections.remove(at);
        Ok(())
    }

    /// `id` put in collection `at`; whether it was not in it already.
    pub fn add_to_collection(&mut self, at: usize, id: &TextureId) -> Result<bool, EditError> {
        let collection = self
            .collections
            .get_mut(at)
            .ok_or_else(|| EditError::new("there is no such collection"))?;
        if collection.textures.contains(id) {
            return Ok(false);
        }
        if collection.textures.len() >= MOST_TEXTURES {
            return Err(EditError::new(format!(
                "a collection has room for {MOST_TEXTURES} textures"
            )));
        }
        collection.textures.push(id.clone());
        Ok(true)
    }

    /// `id` taken out of collection `at`; whether it was in it.
    pub fn take_from_collection(&mut self, at: usize, id: &TextureId) -> bool {
        let Some(collection) = self.collections.get_mut(at) else {
            return false;
        };
        let before = collection.textures.len();
        collection.textures.retain(|t| t != id);
        collection.textures.len() != before
    }

    pub fn in_collection(&self, at: usize, id: &TextureId) -> bool {
        self.collections
            .get(at)
            .is_some_and(|c| c.textures.contains(id))
    }
}

/// Each texture of `list` with whether it is there (`present`): a texture that is not stays in the
/// list, to be shown as missing.
pub fn status(list: &[TextureId], present: impl Fn(&TextureId) -> bool) -> Vec<(TextureId, bool)> {
    list.iter().map(|id| (id.clone(), present(id))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(kind: u32) -> TextureId {
        TextureId::Game(kind)
    }

    fn modded() -> TextureId {
        TextureId::Mod {
            mod_id: "sample".to_owned(),
            stage: "flat".to_owned(),
            picture: 902,
        }
    }

    #[test]
    fn a_texture_is_named_and_read_back() {
        for id in [game(0), game(1234), modded()] {
            assert_eq!(TextureId::parse(&id.to_string()).unwrap(), id);
        }
        for bad in [
            "",
            "game:",
            "game:x",
            "mod:a",
            "mod:a:b",
            "mod::b:1",
            "mod:a::1",
            "mod:a:b:x",
            "stage:1",
        ] {
            assert!(TextureId::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_sets_round_trip_through_their_text() {
        let mut sets = TextureSets::default();
        assert!(sets.set_favourite(&game(16), true));
        assert!(sets.set_favourite(&modded(), true));
        let tarmac = sets.make_collection("Tarmac").unwrap();
        sets.make_collection("Gravel and dust").unwrap();
        assert!(sets.add_to_collection(tarmac, &game(16)).unwrap());
        assert!(sets.add_to_collection(tarmac, &game(17)).unwrap());
        let text = sets.to_text().unwrap();
        assert_eq!(TextureSets::parse(&text).unwrap(), sets);
        assert_eq!(
            TextureSets::parse(&TextureSets::default().to_text().unwrap()).unwrap(),
            TextureSets::default()
        );
    }

    #[test]
    fn a_damaged_file_is_refused_with_its_reason() {
        let cases = [
            ("format = 2\n", "format 2"),
            ("favourites = []\n", "format"),
            ("format = 1\nfavourites = [\"nothing\"]\n", "nothing"),
            (
                "format = 1\nfavourites = [\"game:1\", \"game:1\"]\n",
                "twice",
            ),
            ("format = 1\nsurprise = 3\n", "surprise"),
            ("format = 1\n[[collection]]\nname = \"\"\n", "needs a name"),
            (
                "format = 1\n[[collection]]\nname = \"A\"\n[[collection]]\nname = \"A\"\n",
                "twice",
            ),
            (
                "format = 1\n[[collection]]\nname = \"A\"\ntextures = [\"game:x\"]\n",
                "game:x",
            ),
            ("format = 1\n[[collection]]\nname = ", "texture sets file"),
        ];
        for (text, word) in cases {
            let why = TextureSets::parse(text).unwrap_err().0;
            assert!(why.contains(word), "{text:?} gave {why}");
        }
    }

    #[test]
    fn a_collection_is_made_renamed_filled_and_deleted_by_the_rules() {
        let mut sets = TextureSets::default();
        let a = sets.make_collection("A").unwrap();
        let b = sets.make_collection("B").unwrap();
        assert!(sets.make_collection("A").is_err());
        assert!(sets.make_collection(" ").is_err());
        assert!(sets.make_collection(" A").is_err());
        assert!(sets.make_collection(&"x".repeat(MOST_NAME + 1)).is_err());
        assert!(sets.rename_collection(b, "A").is_err());
        sets.rename_collection(b, "B2").unwrap();
        sets.rename_collection(a, "A").unwrap();
        assert!(sets.rename_collection(9, "C").is_err());
        assert!(sets.add_to_collection(a, &game(1)).unwrap());
        assert!(!sets.add_to_collection(a, &game(1)).unwrap());
        assert!(sets.add_to_collection(9, &game(1)).is_err());
        assert!(sets.in_collection(a, &game(1)));
        assert!(sets.take_from_collection(a, &game(1)));
        assert!(!sets.take_from_collection(a, &game(1)));
        sets.delete_collection(a).unwrap();
        assert_eq!(sets.collections[0].name, "B2");
        assert!(sets.delete_collection(5).is_err());
    }

    #[test]
    fn a_favourite_is_starred_once_and_unstarred() {
        let mut sets = TextureSets::default();
        sets.set_favourite(&game(5), true);
        sets.set_favourite(&game(5), true);
        assert_eq!(sets.favourites, [game(5)]);
        assert!(sets.is_favourite(&game(5)));
        sets.set_favourite(&game(5), false);
        sets.set_favourite(&game(5), false);
        assert!(sets.favourites.is_empty());
    }

    #[test]
    fn a_texture_that_is_gone_is_shown_as_missing_not_dropped() {
        let mut sets = TextureSets::default();
        let c = sets.make_collection("Mixed").unwrap();
        sets.add_to_collection(c, &game(16)).unwrap();
        sets.add_to_collection(c, &modded()).unwrap();
        let shown = status(&sets.collections[c].textures, |id| {
            matches!(id, TextureId::Game(_))
        });
        assert_eq!(shown, [(game(16), true), (modded(), false)]);
        // The file keeps it through a round trip.
        let again = TextureSets::parse(&sets.to_text().unwrap()).unwrap();
        assert_eq!(again.collections[c].textures.len(), 2);
    }
}
