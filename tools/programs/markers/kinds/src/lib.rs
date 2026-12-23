//! What the two programs of the sample mod `markers` share: the kind of entry of its document (a
//! marker) and the colours a marker may have.
//!
//! A marker is one entry of the mode's document: a name, a place, a height and a colour. Two
//! programs must agree on what it holds:
//!
//! - the mode (`../modes`) tells the game the kind, so that the game can check, show and save the
//!   entries, and makes an entry when the player puts a marker;
//! - the course builder (`../builder`) reads the entries and stands a pole at each marker.
#![deny(unsafe_code)]

use rc2k_program::editor::entry::{EntryKind, Field, FieldType, Phase};

/// The document the markers are kept in: the name the modes give it (`DocumentSpec`).
pub const DOCUMENT: &str = "markers";

/// The number of the entry kind "marker", and the tags of its fields. A saved document names
/// them, so a number is never given another meaning.
pub const KIND_MARKER: u16 = 1;
pub const F_NAME: u16 = 1;
pub const F_AT: u16 = 2;
pub const F_HEIGHT: u16 = 3;
pub const F_COLOUR: u16 = 4;

/// The most markers the document may hold.
pub const MOST_MARKERS: u32 = 200;

/// The height and colour of a marker saved without them: 3 m, the first colour.
pub const DEFAULT_HEIGHT: i32 = 3000;
pub const DEFAULT_COLOUR: usize = 0;

/// The colours a marker may have: the name, and the colour (red, green, blue, how solid). The
/// editor's overlay draws a marker in it, and the builder paints the marker's pole with it.
pub const COLOURS: [(&str, [u8; 4]); 3] = [
    ("red", [255, 70, 60, 255]),
    ("yellow", [255, 220, 40, 255]),
    ("blue", [80, 150, 255, 255]),
];

/// The kind of entry "marker": a name, a place, and perhaps a height and a colour. It is applied
/// after the build (`Phase::AfterBuild`): a marker put or moved runs only the builder's quick
/// second phase, not the whole build again. Each field has its tag, its key in the saved file,
/// its words in the editor, what it holds, and whether an entry must have it.
pub fn marker_kind() -> EntryKind {
    let mut kind = EntryKind::new(
        KIND_MARKER,
        "Marker",
        Phase::AfterBuild,
        DOCUMENT,
        MOST_MARKERS,
    );
    kind.fields = vec![
        Field::new(
            F_NAME,
            "name",
            "Name",
            FieldType::Text { max_chars: 24 },
            true,
        ),
        Field::new(F_AT, "at", "Place", FieldType::Place, true),
        // A length is a whole number of thousandths of a metre: 0.5 m to 20 m, shown with 2
        // decimals.
        Field::new(
            F_HEIGHT,
            "height",
            "Height",
            FieldType::Metres {
                min: 500,
                max: 20_000,
                decimals: 2,
            },
            false,
        ),
        // One of the colours' names; an entry holds the option's number.
        Field::new(
            F_COLOUR,
            "colour",
            "Colour",
            FieldType::Enum {
                options: vec![
                    COLOURS[0].0.into(),
                    COLOURS[1].0.into(),
                    COLOURS[2].0.into(),
                ],
            },
            false,
        ),
    ];
    kind
}
