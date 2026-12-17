//! What the two programs of the sample mod `rebuild_test` share: the kinds of entry of its edit
//! document.
//!
//! An entry is one edit the player made in the stage editor ("hide this face"). The game keeps
//! the entries in a document (a file of the mod's own store), with their undo and redo. Two
//! programs must agree on what an entry holds:
//!
//! - the mode (`../modes`) tells the game the kinds, so that the game can check, show and save
//!   their entries, and makes an entry when the player runs a command;
//! - the course builder (`../builder`) reads the entries and applies them to the course.
#![deny(unsafe_code)]

use rc2k_program::editor::entry::{EntryKind, Field, FieldType, Phase};

/// The document the entries are kept in: the name the mode gives it (`DocumentSpec`).
pub const DOCUMENT: &str = "edits";

/// The kinds' numbers: the mod's choice. A saved document names its entries' kinds by them, so
/// a number is never given another meaning.
pub const KIND_HIDE: u16 = 10;
pub const KIND_TEXTURE: u16 = 11;
pub const KIND_LIFT: u16 = 12;
pub const KIND_QUAD: u16 = 13;

/// The fields' tags: each value of an entry is kept under the tag of its field.
pub const F_FACE: u16 = 1;
pub const F_TEXTURE: u16 = 2;
pub const F_HEIGHT: u16 = 3;
pub const F_AT: u16 = 4;

/// The most entries of one kind a document holds.
const MOST_ENTRIES: u32 = 256;

/// The four kinds. Each is applied after the build (`Phase::AfterBuild`): a new entry runs only
/// the builder's quick second phase, not the whole build again.
pub fn kinds() -> Vec<EntryKind> {
    // "Hide a face": the face.
    let mut hide = EntryKind::new(
        KIND_HIDE,
        "Hide a face",
        Phase::AfterBuild,
        DOCUMENT,
        MOST_ENTRIES,
    );
    // The entry names one face: the editor shows which when the entry is chosen in its list.
    hide.face_refs = 1;
    // A field: its tag, its key in the saved file, its words in the editor, what it holds, and
    // whether an entry must have it.
    hide.fields = vec![Field::new(F_FACE, "face", "Face", FieldType::FaceRef, true)];

    // "Change a texture": the face and the number of its new texture, 1 to 255.
    let mut texture = EntryKind::new(
        KIND_TEXTURE,
        "Change a texture",
        Phase::AfterBuild,
        DOCUMENT,
        MOST_ENTRIES,
    );
    texture.face_refs = 1;
    texture.fields = vec![
        Field::new(F_FACE, "face", "Face", FieldType::FaceRef, true),
        Field::new(
            F_TEXTURE,
            "texture",
            "Texture",
            FieldType::Int { min: 1, max: 255 },
            true,
        ),
    ];

    // "Lift a face": the face and how far, from 20 m down to 20 m up. A length is a whole
    // number of thousandths of a metre; the editor shows it with 2 decimals.
    let mut lift = EntryKind::new(
        KIND_LIFT,
        "Lift a face",
        Phase::AfterBuild,
        DOCUMENT,
        MOST_ENTRIES,
    );
    lift.face_refs = 1;
    lift.fields = vec![
        Field::new(F_FACE, "face", "Face", FieldType::FaceRef, true),
        Field::new(
            F_HEIGHT,
            "height",
            "Height",
            FieldType::Metres {
                min: -20_000,
                max: 20_000,
                decimals: 2,
            },
            true,
        ),
    ];

    // "Add a quad": the place in the course where it goes. It names no face.
    let mut quad = EntryKind::new(
        KIND_QUAD,
        "Add a quad",
        Phase::AfterBuild,
        DOCUMENT,
        MOST_ENTRIES,
    );
    quad.fields = vec![Field::new(F_AT, "at", "Place", FieldType::Place, true)];

    vec![hide, texture, lift, quad]
}
