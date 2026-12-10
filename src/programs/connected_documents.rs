//! The connected rally's documents, from the files the mod ships: one list of targets, made of the
//! rally file, whose twelve old names are the ones the old joins file's import reads and the ones
//! the owner's saved documents are kept under.

use rc2k_core::mods::drive_documents::DriveDocument;
use rc2k_core::mods::id::ModId;
use rc2k_core::mods::manifest::Manifest;
use rc2k_core::mods::rally::Rally;
use rc2k_joined::doc_entries;

const RALLY_FILE: &str = include_str!("../../mods/connected/rallies/connected.toml");
const MANIFEST: &str = include_str!("../../mods/connected/mod.toml");

fn documents() -> Vec<DriveDocument> {
    let mod_id = ModId::new("connected").unwrap();
    let rally = Rally::parse(&mod_id, "connected", RALLY_FILE).unwrap();
    rally.drive_documents(&mod_id, &mod_id)
}

/// The rally file gives each drive its old document name, in the old file's order of rallies, so
/// that the documents saved under them are the ones the drives read.
#[test]
fn the_six_drives_keep_the_old_documents() {
    let mut found: Vec<String> = documents().into_iter().map(|d| d.target).collect();
    found.sort();
    let mut old = doc_entries::legacy_targets();
    old.sort();
    assert_eq!(found, old);
}

/// Each drive's document is the old rally of its stages, both ways: wales' stages are 41 to 46.
#[test]
fn a_drive_reads_the_document_of_its_old_rally() {
    let mod_id = ModId::new("connected").unwrap();
    let rally = Rally::parse(&mod_id, "connected", RALLY_FILE).unwrap();
    for (n, drive) in rally.drives.iter().enumerate() {
        let first = match drive.stages[0].place {
            rc2k_core::mods::rally::Place::Game { course, .. } => course,
            rc2k_core::mods::rally::Place::Mod(_) => panic!("a stage of a mod"),
        };
        let forward = rally.document_base(&mod_id, n).unwrap() + "_fwd";
        let (places, _) = doc_entries::legacy_stages_of(&forward).unwrap();
        assert_eq!(places[0], first, "drive {n}");
        assert_eq!(drive.stages.len(), places.len());
    }
}

/// The names the manifest's import reads are the old twelve.
#[test]
fn the_import_reads_the_old_twelve() {
    let manifest = Manifest::parse(MANIFEST).unwrap();
    let import = manifest.legacy_imports.first().expect("an import");
    assert_eq!(import.targets, doc_entries::legacy_targets());
}
