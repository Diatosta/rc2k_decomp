//! The entry kinds of the test mod's edit document, shared by its two programs: the interface (the
//! mode that offers them) and the course builder (that applies them in its second phase).
#![deny(unsafe_code)]

#[cfg(feature = "builder")]
mod builder;
#[cfg(feature = "interface")]
mod interface;

use rc2k_program::editor::entry::{EntryKind, Field, FieldType, Phase};

/// The document the entries are kept in.
pub const DOCUMENT: &str = "edits";

/// The kinds' numbers.
pub const KIND_HIDE: u16 = 10;
pub const KIND_TEXTURE: u16 = 11;
pub const KIND_LIFT: u16 = 12;
pub const KIND_QUAD: u16 = 13;

/// The fields' tags.
pub const F_FACE: u16 = 1;
pub const F_TEXTURE: u16 = 2;
pub const F_HEIGHT: u16 = 3;
pub const F_AT: u16 = 4;

fn field(tag: u16, key: &str, label: &str, ty: FieldType) -> Field {
    Field {
        tag,
        key: key.into(),
        label: label.into(),
        ty,
        required: true,
    }
}

fn kind(id: u16, name: &str, face_refs: u8, fields: Vec<Field>) -> EntryKind {
    EntryKind {
        id,
        name: name.into(),
        phase: Phase::AfterBuild,
        document: DOCUMENT.into(),
        fields,
        face_refs,
        max_entries: 256,
    }
}

/// The four kinds: hide a face, change a face's texture, lift a face, add a quad at a place.
pub fn kinds() -> Vec<EntryKind> {
    vec![
        kind(
            KIND_HIDE,
            "Hide a face",
            1,
            vec![field(F_FACE, "face", "Face", FieldType::FaceRef)],
        ),
        kind(
            KIND_TEXTURE,
            "Change a texture",
            1,
            vec![
                field(F_FACE, "face", "Face", FieldType::FaceRef),
                field(
                    F_TEXTURE,
                    "texture",
                    "Texture",
                    FieldType::Int { min: 1, max: 255 },
                ),
            ],
        ),
        kind(
            KIND_LIFT,
            "Lift a face",
            1,
            vec![
                field(F_FACE, "face", "Face", FieldType::FaceRef),
                field(
                    F_HEIGHT,
                    "height",
                    "Height",
                    FieldType::Metres {
                        min: -20_000,
                        max: 20_000,
                        decimals: 2,
                    },
                ),
            ],
        ),
        kind(
            KIND_QUAD,
            "Add a quad",
            0,
            vec![field(F_AT, "at", "Place", FieldType::Place)],
        ),
    ]
}

#[cfg(all(feature = "builder", feature = "interface"))]
compile_error!("a program is a course builder or an interface, not both: build one feature at a time");

#[cfg(feature = "builder")]
rc2k_program::program!(builder::init, builder::call);
#[cfg(feature = "interface")]
rc2k_program::interface_program!(interface::init, interface::call);
