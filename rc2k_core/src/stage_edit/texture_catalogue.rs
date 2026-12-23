//! The textures the editor's browser lists: every texture the game's stages have, and the pictures
//! the enabled mods' stages bring, each once, with where it comes from, and the filter that picks
//! which of them the browser shows.

use super::default_lists::{DefaultList, Facts};
use super::texture_sets::{TextureId, TextureSets};

/// A texture's place in a stage of the game's table: the stage's course number and the texture's
/// number in that stage's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub course: u32,
    pub texture: u32,
}

/// A texture of the catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: TextureId,
    /// The stages of the game that have it, in the order of their courses (none for a mod's).
    pub places: Vec<Place>,
    /// What the game's texture info says of it (nothing for a mod's picture).
    pub facts: Facts,
}

/// What the browser shows: everything, or the textures of one list or place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    All,
    Favourites,
    /// A collection, by its place.
    Collection(usize),
    /// A rally of the game: the tens of its stages' course numbers.
    Rally(u32),
    /// A stage of the game, by course number.
    Stage(u32),
    /// A mod, by id.
    Mod(String),
    /// One of the browser's own lists, made from the game's textures.
    Default(DefaultList),
}

/// The rally a stage's course number belongs to.
pub fn rally_of(course: u32) -> u32 {
    course / 10
}

/// How many stages an entry's origin names before it says "and n more".
const NAMED_STAGES: usize = 4;

/// The listed textures.
#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    pub entries: Vec<Entry>,
}

impl Catalogue {
    /// The game's textures from the stages' tables (`(course, kinds)`, a table's kind at its
    /// texture's number, 0 for none), each kind once with the stages that have it.
    pub fn of_game(tables: &[(u32, Vec<u32>)]) -> Self {
        let mut by_kind: std::collections::BTreeMap<u32, Vec<Place>> = Default::default();
        for (course, kinds) in tables {
            for (texture, &kind) in kinds.iter().enumerate().skip(1) {
                if kind != 0 {
                    by_kind.entry(kind).or_default().push(Place {
                        course: *course,
                        texture: texture as u32,
                    });
                }
            }
        }
        let entries = by_kind
            .into_iter()
            .map(|(kind, mut places)| {
                places.sort_by_key(|p| (p.course, p.texture));
                Entry {
                    id: TextureId::Game(kind),
                    places,
                    facts: Facts::default(),
                }
            })
            .collect();
        Self { entries }
    }

    /// A mod's picture listed (once).
    pub fn add_mod(&mut self, id: TextureId) {
        if !self.entries.iter().any(|e| e.id == id) {
            self.entries.push(Entry {
                id,
                places: Vec::new(),
                facts: Facts::default(),
            });
        }
    }

    pub fn find(&self, id: &TextureId) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == *id)
    }

    pub fn has(&self, id: &TextureId) -> bool {
        self.find(id).is_some()
    }

    /// What `scope` and the words of `text` (each of which must be in the texture's name, its
    /// origin or its number, whatever the case) pick. A list of the user's (favourites, a
    /// collection) keeps its own order and shows a texture the catalogue no longer has, as missing;
    /// any other scope shows the catalogue's textures in its order.
    pub fn shown(&self, scope: &Scope, text: &str, sets: &TextureSets) -> Vec<Shown<'_>> {
        let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
        let list = match scope {
            Scope::Favourites => Some(sets.favourites.as_slice()),
            Scope::Collection(at) => Some(
                sets.collections
                    .get(*at)
                    .map_or(&[][..], |c| c.textures.as_slice()),
            ),
            _ => None,
        };
        let all: Vec<Shown<'_>> = match list {
            Some(ids) => ids
                .iter()
                .map(|id| Shown {
                    id: id.clone(),
                    entry: self.find(id),
                })
                .collect(),
            None => self
                .entries
                .iter()
                .filter(|e| in_scope(e, scope))
                .map(|e| Shown {
                    id: e.id.clone(),
                    entry: Some(e),
                })
                .collect(),
        };
        all.into_iter()
            .filter(|s| {
                let hay = match s.entry {
                    Some(e) => format!("{} {} {}", e.name(), e.origin(), e.id),
                    None => s.id.to_string(),
                }
                .to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .collect()
    }
}

/// A texture the browser shows: the catalogue's entry for it, or none when it is gone (a mod taken
/// away) from a list that still names it.
#[derive(Clone, Debug)]
pub struct Shown<'a> {
    pub id: TextureId,
    pub entry: Option<&'a Entry>,
}

fn in_scope(entry: &Entry, scope: &Scope) -> bool {
    match scope {
        Scope::All | Scope::Favourites | Scope::Collection(_) => true,
        Scope::Rally(rally) => entry.places.iter().any(|p| rally_of(p.course) == *rally),
        Scope::Stage(course) => entry.places.iter().any(|p| p.course == *course),
        Scope::Mod(id) => match &entry.id {
            TextureId::Mod { mod_id, .. } => mod_id == id,
            TextureId::Added(added) => added.split('/').next() == Some(id.as_str()),
            TextureId::Game(_) => false,
        },
        Scope::Default(list) => match entry.id {
            TextureId::Game(kind) => list.has(kind, &entry.facts),
            TextureId::Mod { .. } | TextureId::Added(_) => false,
        },
    }
}

impl Entry {
    /// What the texture is called: its picture and its place on the picture's sheet.
    pub fn name(&self) -> String {
        match &self.id {
            TextureId::Game(kind) => format!("picture {:04}, place {}", kind / 16, kind % 16),
            TextureId::Mod { picture, .. } => format!("picture {picture:04}"),
            TextureId::Added(id) => id.clone(),
        }
    }

    /// Where it comes from, in words.
    pub fn origin(&self) -> String {
        match &self.id {
            TextureId::Game(_) => {
                let mut courses: Vec<u32> = self.places.iter().map(|p| p.course).collect();
                courses.dedup();
                let named: Vec<String> = courses
                    .iter()
                    .take(NAMED_STAGES)
                    .map(|&c| super::rally_draft::stage_label(c))
                    .collect();
                match courses.len().checked_sub(NAMED_STAGES) {
                    Some(more) if more > 0 => {
                        format!("stages {} and {more} more", named.join(", "))
                    }
                    _ => format!(
                        "stage{} {}",
                        if courses.len() == 1 { "" } else { "s" },
                        named.join(", ")
                    ),
                }
            }
            TextureId::Mod { mod_id, stage, .. } => format!("mod {mod_id}, stage {stage}"),
            TextureId::Added(id) => format!("mod {}", id.split('/').next().unwrap_or(id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalogue() -> Catalogue {
        let mut table_a = vec![0; 8];
        table_a[1] = 16;
        table_a[2] = 17;
        let mut table_b = vec![0; 8];
        table_b[3] = 17;
        table_b[4] = 400;
        let mut c = Catalogue::of_game(&[(41, table_a), (42, table_b)]);
        c.add_mod(TextureId::Mod {
            mod_id: "sample".to_owned(),
            stage: "flat".to_owned(),
            picture: 902,
        });
        c
    }

    #[test]
    fn a_default_list_shows_the_game_textures_with_its_surface_and_no_mod_picture() {
        let mut c = catalogue();
        c.entries[1].facts.surfaces = vec![5];
        let water = c.shown(
            &Scope::Default(DefaultList::Water),
            "",
            &TextureSets::default(),
        );
        let ids: Vec<_> = water.iter().map(|s| s.id.to_string()).collect();
        assert_eq!(ids, ["game:17"]);
    }

    #[test]
    fn each_kind_is_listed_once_with_the_stages_that_have_it() {
        let c = catalogue();
        let kinds: Vec<_> = c.entries.iter().map(|e| e.id.to_string()).collect();
        assert_eq!(
            kinds,
            ["game:16", "game:17", "game:400", "mod:sample:flat:902"]
        );
        let both = c.find(&TextureId::Game(17)).unwrap();
        assert_eq!(
            both.places,
            [
                Place {
                    course: 41,
                    texture: 2
                },
                Place {
                    course: 42,
                    texture: 3
                }
            ]
        );
        let named = |c| crate::stage_edit::rally_draft::stage_label(c);
        assert_eq!(
            both.origin(),
            format!("stages {}, {}", named(41), named(42))
        );
        assert_eq!(both.name(), "picture 0001, place 1");
        let mut again = catalogue();
        again.add_mod(TextureId::Mod {
            mod_id: "sample".to_owned(),
            stage: "flat".to_owned(),
            picture: 902,
        });
        assert_eq!(again.entries.len(), 4);
    }

    #[test]
    fn many_stages_are_named_in_part() {
        let tables: Vec<(u32, Vec<u32>)> = (41..48).map(|c| (c, vec![0, 16])).collect();
        let c = Catalogue::of_game(&tables);
        let origin = c.entries[0].origin();
        assert!(origin.starts_with("stages 41 "), "{origin}");
        assert!(origin.ends_with(" and 3 more"), "{origin}");
    }

    #[test]
    fn the_scope_and_the_words_pick_what_is_shown() {
        let c = catalogue();
        let mut sets = TextureSets::default();
        let ids =
            |shown: Vec<Shown>| -> Vec<String> { shown.iter().map(|e| e.id.to_string()).collect() };
        assert_eq!(ids(c.shown(&Scope::All, "", &sets)).len(), 4);
        assert_eq!(
            ids(c.shown(&Scope::Stage(42), "", &sets)),
            ["game:17", "game:400"]
        );
        assert_eq!(ids(c.shown(&Scope::Rally(4), "", &sets)).len(), 3);
        assert_eq!(
            ids(c.shown(&Scope::Mod("sample".into()), "", &sets)),
            ["mod:sample:flat:902"]
        );
        assert_eq!(
            ids(c.shown(&Scope::All, "SAMPLE flat", &sets)),
            ["mod:sample:flat:902"]
        );
        assert_eq!(
            ids(c.shown(&Scope::All, "picture 0001", &sets)),
            ["game:16", "game:17"]
        );
        assert!(c.shown(&Scope::Favourites, "", &sets).is_empty());
        sets.set_favourite(&TextureId::Game(400), true);
        let k = sets.make_collection("K").unwrap();
        sets.add_to_collection(k, &TextureId::Game(17)).unwrap();
        sets.add_to_collection(k, &TextureId::Game(16)).unwrap();
        assert_eq!(ids(c.shown(&Scope::Favourites, "", &sets)), ["game:400"]);
        // A list keeps its own order.
        assert_eq!(
            ids(c.shown(&Scope::Collection(k), "", &sets)),
            ["game:17", "game:16"]
        );
        assert!(c.shown(&Scope::Collection(9), "", &sets).is_empty());
    }

    #[test]
    fn a_list_shows_a_texture_that_is_gone_as_missing() {
        let c = catalogue();
        let mut sets = TextureSets::default();
        let k = sets.make_collection("K").unwrap();
        let gone = TextureId::Mod {
            mod_id: "removed".to_owned(),
            stage: "x".to_owned(),
            picture: 904,
        };
        sets.add_to_collection(k, &gone).unwrap();
        sets.add_to_collection(k, &TextureId::Game(16)).unwrap();
        let shown = c.shown(&Scope::Collection(k), "", &sets);
        assert_eq!(shown.len(), 2);
        assert!(shown[0].entry.is_none());
        assert!(shown[1].entry.is_some());
        assert_eq!(c.shown(&Scope::Collection(k), "removed", &sets).len(), 1);
    }
}
