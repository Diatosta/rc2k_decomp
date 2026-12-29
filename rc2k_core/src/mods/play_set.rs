//! The mods in force that change how the game's own stages and cars play, and what that means for
//! the records.
//!
//! The game's own record files (`hst.dat`, the options' record tables) are the times, scores and
//! holders of the game as it is. While a mod that changes play is in force (a car patched, a car
//! added, a course or a data file replaced) a time set is not comparable with those, so it is not
//! written there: it is kept in `var/mods/records.toml` under the set of such mods in force (their ids
//! and fingerprints, in order), and the game's own records come back when the set is empty.
//!
//! A mod that only adds rallies does not change the game's stages: its rallies keep their own
//! records (`rally_records`), under the mod's fingerprint and, when other mods that change play
//! are in force, under theirs too.

use super::fingerprint::{Fingerprint, combined};
use super::id::ModId;
use std::fmt;

/// The folder of a mod's rally files.
const RALLIES: &str = "rallies/";

/// Whether a mod holding the files `keys` (mod-relative, as the overlay keys them) changes how the
/// game's own stages and cars play: it has a file that decides play and is neither a rally file
/// nor a file of a stage the mod adds (that stage is the mod's own, and the game's stages play as
/// they did). A program builds a rally's course and nothing of the game's own, so neither it nor
/// the data it keeps beside it (the files of `programs/`) make a mod one; those files still count
/// in the mod's fingerprints, as what the built course is made from.
pub fn alters_game_play<'a>(keys: impl IntoIterator<Item = &'a str>) -> bool {
    keys.into_iter().any(|key| {
        super::fingerprint::Area::of(key).changes_play()
            && super::fingerprint::Area::of(key) != super::fingerprint::Area::Programs
            && !key.starts_with(crate::programs::reads::OWN_FOLDER)
            && !key.starts_with(RALLIES)
            && !key.starts_with(super::stage::FOLDER)
    })
}

/// The mods in force that change the game's own play, in their order, each with its fingerprint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaySet(Vec<(ModId, Fingerprint)>);

impl PlaySet {
    pub fn new(mods: Vec<(ModId, Fingerprint)>) -> Self {
        Self(mods)
    }

    /// No such mod is in force: the game's own records are the ones in use.
    pub fn is_vanilla(&self) -> bool {
        self.0.is_empty()
    }

    pub fn mods(&self) -> &[(ModId, Fingerprint)] {
        &self.0
    }

    /// The fingerprint a rally of the mod `own_mod` (whose own fingerprint is `own`) keeps its
    /// records under: its mod's alone while no other mod that changes play is in force.
    pub fn rally_fingerprint(&self, own_mod: &ModId, own: Fingerprint) -> Fingerprint {
        let others: Vec<(&str, Fingerprint)> = self
            .0
            .iter()
            .filter(|(id, _)| id != own_mod)
            .map(|(id, f)| (id.as_str(), *f))
            .collect();
        if others.is_empty() {
            own
        } else {
            combined(own, others)
        }
    }

    /// The set as the records file names it: `id:fingerprint` for each mod.
    pub fn to_names(&self) -> Vec<String> {
        self.0.iter().map(|(id, f)| format!("{id}:{f}")).collect()
    }

    /// The set the names of `to_names` stand for; the reason when one is not a mod's.
    pub fn from_names(names: &[String]) -> Result<Self, String> {
        let mut mods = Vec::with_capacity(names.len());
        for name in names {
            let bad = || format!("`{name}` is not a mod and its fingerprint (id:16 hex digits)");
            let (id, fingerprint) = name.split_once(':').ok_or_else(bad)?;
            let id = ModId::new(id).map_err(|_| bad())?;
            let fingerprint = u64::from_str_radix(fingerprint, 16)
                .ok()
                .filter(|_| fingerprint.len() == 16)
                .ok_or_else(bad)?;
            mods.push((id, Fingerprint(fingerprint)));
        }
        Ok(Self(mods))
    }
}

impl fmt::Display for PlaySet {
    /// The mods' ids, for a message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ids: Vec<&str> = self.0.iter().map(|(id, _)| id.as_str()).collect();
        f.write_str(&ids.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> ModId {
        ModId::new(text).unwrap()
    }

    #[test]
    fn only_files_that_decide_play_outside_the_rallies_alter_the_game() {
        assert!(!alters_game_play([]));
        assert!(!alters_game_play(["rallies/a.toml", "files/a/tx0900.pcx"]));
        // A stage the mod adds does not change the game's own.
        assert!(!alters_game_play([
            "stages/flat/cdat00c",
            "stages/flat/stage.toml",
            "stages/flat/tx0902.pcx",
            "rallies/a.toml"
        ]));
        assert!(alters_game_play([
            "stages/flat/cdat00c",
            "srclvls/level41/cdat00c.edit.toml"
        ]));
        // A course builder and its own data build a rally's course, nothing of the game's own; the
        // data still counts in the mod's fingerprints.
        assert!(!alters_game_play([
            "programs/builder.wasm",
            "programs/joins.toml",
            "rallies/a.toml"
        ]));
        use crate::mods::fingerprint::Area;
        assert!(Area::of("programs/joins.toml").changes_play());
        assert!(Area::of("programs/joins.toml").decides_times());
        assert!(alters_game_play(["rallies/a.toml", "cars/03.toml"]));
        assert!(alters_game_play(["cars/new_one.toml"]));
        assert!(alters_game_play(["files/a/textinfo"]));
        assert!(alters_game_play(["srclvls/level05/cdat00c"]));
        assert!(alters_game_play(["files/b/obj0400.ro3"]));
        assert!(!alters_game_play([
            "files/d/snd/misc/move.wav",
            "files/locale/english.loc"
        ]));
    }

    /// A mod that edits a game stage the course builder reads is a mod that changes play, and its
    /// edit list is in the race fingerprint: the builder's rally keeps other records with it on, and
    /// with its list changed.
    #[test]
    fn a_rally_of_a_course_builder_follows_another_mods_edit_list() {
        use super::super::fingerprint::race_fingerprint;
        let key = "srclvls/level41/cdat00c.edit.toml";
        assert!(alters_game_play([key]));
        let edits = |text: &'static [u8]| race_fingerprint([(key, text)]);
        let builder = Fingerprint(7);
        let rally = |set: PlaySet| set.rally_fingerprint(&id("connected"), builder);
        let without = rally(PlaySet::default());
        let one = rally(PlaySet::new(vec![(id("edits"), edits(b"one"))]));
        let other = rally(PlaySet::new(vec![(id("edits"), edits(b"other"))]));
        assert_ne!(without, one);
        assert_ne!(one, other);
    }

    #[test]
    fn the_names_round_trip_and_bad_ones_say_so() {
        let set = PlaySet::new(vec![
            (id("a"), Fingerprint(5)),
            (id("b-2"), Fingerprint(u64::MAX)),
        ]);
        assert_eq!(PlaySet::from_names(&set.to_names()), Ok(set.clone()));
        assert_eq!(set.to_string(), "a, b-2");
        assert!(PlaySet::default().is_vanilla() && !set.is_vanilla());
        for bad in ["a", "a:12", "A:0000000000000001", "a:000000000000000g"] {
            assert!(PlaySet::from_names(&[bad.to_owned()]).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_rally_keeps_its_mods_fingerprint_unless_other_mods_change_play() {
        let own = Fingerprint(77);
        let (a, b) = (id("a"), id("b"));
        assert_eq!(PlaySet::default().rally_fingerprint(&a, own), own);
        // Its own mod in the set does not count against it.
        let alone = PlaySet::new(vec![(a.clone(), own)]);
        assert_eq!(alone.rally_fingerprint(&a, own), own);
        let with_b = PlaySet::new(vec![(a.clone(), own), (b.clone(), Fingerprint(1))]);
        let mixed = with_b.rally_fingerprint(&a, own);
        assert_ne!(mixed, own);
        let other_b = PlaySet::new(vec![(b.clone(), Fingerprint(2))]);
        assert_ne!(other_b.rally_fingerprint(&a, own), mixed);
        assert_eq!(
            other_b.rally_fingerprint(&a, own),
            other_b.rally_fingerprint(&a, own)
        );
    }
}
