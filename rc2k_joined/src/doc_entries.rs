//! The connected rally's editor document: the nine kinds of entries a rally's joins have (the five
//! that change the finished course's faces and the four that shape the road's land), as the editor
//! holds them (a kind's number and a payload of fields) and as the joins file's tables (`join_doc`).
//!
//! The document of a rally driven one way is a file of the mod (`programs/joins/<target>.toml`,
//! the game's document text) whose entries each name the join they belong to by its first stage.
//! A face is named in one text field, as the joins file names it: by its stage and number, or by
//! where the builder made it along the road (`face_text`, `parse_face`).

use crate::Direction;
use crate::course_joins::{self, ALL_ENDS, Ends, REPEAT_STEP, ends_word};
use crate::face_runs;
use crate::join_doc::{Entry, JoinEntries};
use crate::join_edit::{
    ANY_KIND, AnchorText, CornerLightText, CornerRefText, CornerText, CutText, FaceLook, FaceRef,
    FacesLookText, FacesOverText, FacesSwitchesText, FacesTextureText, HideFacesText, LayText,
    MOST_FACES, MOST_LEAN, MOST_RUNS, MergeAt, MergeText, MoveCornersText, QuadText, SIZES,
    SculptText, Side, SplitText, StanceText, TextureAddText, TextureText,
};
use crate::joins::{
    GroundText, LightText, ObjectText, PictureText, RunText, SideText, TreeWallText,
};
use crate::stage_names::{self, MOST_STAGE_TEXT_CHARS};
use rc2k_program::editor::entry::{
    EntryKind, Field, FieldType, Phase, Value, decode_payload, encode_payload,
};

/// The mode's id and the one document its entries are kept in.
pub const MODE: &str = "connected:joins";
pub const DOCUMENT: &str = "joins";
/// Where the document of a target is kept in the mod.
pub const TEMPLATE: &str = "programs/joins/{target}.toml";

/// The kinds' numbers (never reused).
pub const KIND_HIDE: u16 = 1;
pub const KIND_CORNER: u16 = 2;
pub const KIND_QUAD: u16 = 3;
pub const KIND_TEXTURE: u16 = 4;
pub const KIND_MERGE: u16 = 5;
pub const KIND_RUN: u16 = 6;
pub const KIND_GROUND: u16 = 7;
pub const KIND_TREE_WALL: u16 = 8;
pub const KIND_LIGHT: u16 = 9;
pub const KIND_CORNER_LIGHT: u16 = 10;
pub const KIND_FACES_TEXTURE: u16 = 11;
pub const KIND_FACES_SWITCHES: u16 = 12;
pub const KIND_FACES_OVER: u16 = 13;
pub const KIND_CORNER_OPACITY: u16 = 14;
pub const KIND_OBJECT: u16 = 15;
pub const KIND_LAY: u16 = 16;
pub const KIND_SCULPT: u16 = 17;
pub const KIND_TEXTURE_ADD: u16 = 18;
pub const KIND_HIDE_FACES: u16 = 19;
pub const KIND_MOVE_CORNERS: u16 = 20;
pub const KIND_CUT: u16 = 21;
pub const KIND_SPLIT: u16 = 22;
pub const KIND_CORNER_LAMP: u16 = 23;
pub const KIND_STANCE: u16 = 24;
pub const KIND_FACES_LOOK: u16 = 25;

/// The fields' record tags (a kind uses the ones it needs).
pub const F_JOIN: u16 = 1;
pub const F_FACE: u16 = 2;
pub const F_CORNER: u16 = 3;
pub const F_DX: u16 = 4;
pub const F_DY: u16 = 5;
pub const F_DZ: u16 = 6;
pub const F_LIKE: u16 = 7;
pub const F_FLIP: u16 = 8;
pub const F_SHAPE: u16 = 9;
/// The corners of a laid face or a merge, one text each (the first two for a merge, the first three
/// for a face laid are needed). The first four are the fields the kinds had from the start, so
/// documents written then read as they were; a face laid keeps those four.
pub const F_CORNERS: [u16; MOST_MERGED] = [10, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35];
/// The corners a face laid has at most.
const MOST_QUAD_CORNERS: usize = 4;
pub const F_FROM_FACE: u16 = 11;
pub const F_PLACE: u16 = 12;
pub const F_STAGE: u16 = 13;
pub const F_SIDE: u16 = 14;
pub const F_FROM: u16 = 15;
pub const F_TO: u16 = 16;
pub const F_HEIGHT: u16 = 17;
pub const F_DISTANCE: u16 = 18;
pub const F_PICTURE: u16 = 19;
pub const F_WIDEN: u16 = 20;
pub const F_LOWER: u16 = 21;
pub const F_ACTION: u16 = 22;
pub const F_PART: u16 = 23;
pub const F_VALUE: u16 = 24;
/// A corner light's value (0 to 255) and step (-255 to 255); an entry has one of the two.
pub const F_CORNER_TO: u16 = 36;
pub const F_CORNER_STEP: u16 = 37;
/// The kind of the texture faces are given, and the switch bits put on and taken off them. The
/// faces of these two kinds are named in the fields of `F_CORNERS`, one text each.
pub const F_TEXTURE_KIND: u16 = 38;
pub const F_SWITCHES_SET: u16 = 39;
pub const F_SWITCHES_CLEAR: u16 = 40;
/// A faces texture entry that gives only the faces' own picture the texture.
pub const F_FIRST_ONLY: u16 = 41;
/// An object put on the course: its kind, where it stands (x, y up, z), the turn in degrees, its
/// record (128 hexadecimal digits) and its pictures (`texture kind:picture` words).
pub const F_OBJECT_KIND: u16 = 42;
pub const F_AT_X: u16 = 43;
pub const F_AT_Y: u16 = 44;
pub const F_AT_Z: u16 = 45;
pub const F_TURN: u16 = 46;
pub const F_RECORD: u16 = 47;
pub const F_SKINS: u16 = 48;
/// The pictures it names outright (picture numbers).
pub const F_PICTURES: u16 = 49;
/// The kind of the picture over a face laid's own.
pub const F_OVER_KIND: u16 = 50;
/// The corner orders (0 to 7) of a face's own picture and of the one over it.
pub const F_ORDER: u16 = 51;
pub const F_ORDER_OVER: u16 = 52;
/// A texture's info record (hexadecimal).
pub const F_TEXTURE_RECORD: u16 = 53;
/// The second stage of the join an entry belongs to, and the ends the join joins (`finish_start`,
/// `start_finish`, `finish_finish`, `start_start`: the end of the first stage it leaves at and the
/// end of the second it enters at). An entry that has neither names its join by its first stage
/// alone: the form of a course that takes each stage once, going one way.
pub const F_JOIN_TO: u16 = 54;
pub const F_JOIN_ENDS: u16 = 55;
/// A stage of a mod named by its id: in a document it stands where the number of a stage of the
/// game is (`join`, `join_to`, `stage`), whose own field is then not there (`stage_names`).
pub const F_JOIN_ID: u16 = 56;
pub const F_JOIN_TO_ID: u16 = 57;
pub const F_STAGE_ID: u16 = 58;
/// A cut's direction square to its plane, in millionths (x, up, z; of length about a million).
pub const F_ACROSS_X: u16 = 59;
pub const F_ACROSS_Y: u16 = 60;
pub const F_ACROSS_Z: u16 = 61;
/// A cut that keeps the exact look of the faces it cuts (each cut as its two triangles).
pub const F_EXACT_LOOK: u16 = 62;
/// An object's stance: how far it leans and the heading of the line it leans about (degrees), and
/// its size (sixteenths of its model).
pub const F_LEAN: u16 = 63;
pub const F_LEAN_HEADING: u16 = 64;
pub const F_SIZE: u16 = 65;
/// A look given faces whole: the type byte of the face's own picture, the type byte and texture kind
/// of the picture over it, the switches word, and the opacity of the picture over at the four
/// corners (the texture kind of the face's own picture is `F_TEXTURE_KIND`).
pub const F_TYPE_BYTE: u16 = 66;
pub const F_OVER_TYPE_BYTE: u16 = 67;
pub const F_OVER_TEXTURE: u16 = 68;
pub const F_SWITCHES: u16 = 69;
pub const F_OPACITY: [u16; 4] = [70, 71, 72, 73];
/// What a cut's direction is told in: millionths.
const ACROSS_UNIT: f64 = 1_000_000.0;
/// The highest stage number a document names a stage of the game by (a stage of a mod is named by
/// its id).
const MOST_STAGE_NUMBER: i32 = 99;
/// The longest texture record text.
const TEXTURE_RECORD_CHARS: u16 = 256;
/// How far from the origin an object may stand, in thousandths of a metre.
const MOST_PLACE_MM: i32 = 30_000_000;
/// The longest record text and pictures text.
const RECORD_CHARS: u16 = 128;
/// The most a texture's kind is (the game's texture numbers are far below it).
const MOST_TEXTURE_KIND: i32 = 1 << 24;

/// The most characters of a face's name and of a corner with its move (the game allows a text 256).
const FACE_CHARS: u16 = 160;
const CORNER_CHARS: u16 = 250;
/// The most characters of a run of faces or corners (`face_runs`): what a field of a list of
/// faces or corners holds, which is one name or one run.
pub const RUN_CHARS: u16 = 250;
const _: () = assert!(MOST_RUNS == MOST_MERGED && CORNER_CHARS == RUN_CHARS);
/// A sculpt entry's text is cut into fields of this many characters: up to `MOST_SCULPT_FIELDS`
/// of them (`sculpt_edit::MOST_CHARS` characters all told).
const SCULPT_FIELD_CHARS: u16 = 250;
const MOST_SCULPT_FIELDS: usize = 12;
/// The most corners a merge entry joins, and so the most places the join editor merges at once
/// (each place takes one of the 16 questions a call may ask, with the few others it needs).
pub const MOST_MERGED: usize = 12;

/// The corners to light, each `(face, corner, light)`, grouped for corner-light entries: one group
/// for each light (in the order the lights first come), at most `MOST_MERGED` corners to a group.
pub fn corner_light_groups(corners: &[(usize, usize, u8)]) -> Vec<(u8, Vec<(usize, usize)>)> {
    let mut lights: Vec<u8> = Vec::new();
    for &(_, _, light) in corners {
        if !lights.contains(&light) {
            lights.push(light);
        }
    }
    let mut groups = Vec::new();
    for light in lights {
        let of_light: Vec<(usize, usize)> = corners
            .iter()
            .filter(|c| c.2 == light)
            .map(|c| (c.0, c.1))
            .collect();
        for chunk in of_light.chunks(MOST_MERGED) {
            groups.push((light, chunk.to_vec()));
        }
    }
    groups
}

/// The faces of one entry: those named each on its own, and the runs.
pub type FaceList = (Vec<FaceRef>, Vec<String>);
/// The corners of one entry: those named each on their own, and the runs.
pub type CornerList = (Vec<CornerRefText>, Vec<String>);

/// `faces` as the lists of as few entries as hold them: up to `MOST_FACES` are one entry's, each
/// named on its own (as a document shows a small edit); more are packed in runs (`face_runs`),
/// `MOST_RUNS` to an entry, so that a whole selection is a few entries. Refused: a face a run
/// cannot hold.
pub fn face_lists(faces: Vec<FaceRef>) -> Result<Vec<FaceList>, String> {
    if faces.len() <= MOST_FACES {
        return Ok(vec![(faces, Vec::new())]);
    }
    let runs = face_runs::pack_faces(&faces, usize::from(RUN_CHARS))?;
    Ok(runs
        .chunks(MOST_RUNS)
        .map(|chunk| (Vec::new(), chunk.to_vec()))
        .collect())
}

/// `corners` (a face and its corner) as the lists of as few entries as hold them, as `face_lists`
/// does faces: up to `MOST_MERGED` each on its own, more in runs.
pub fn corner_lists(corners: Vec<(FaceRef, usize)>) -> Result<Vec<CornerList>, String> {
    if corners.len() <= MOST_MERGED {
        let named = corners
            .into_iter()
            .map(|(face, corner)| CornerRefText {
                face,
                corner,
                place: None,
            })
            .collect();
        return Ok(vec![(named, Vec::new())]);
    }
    let runs = face_runs::pack_corners(&corners, usize::from(RUN_CHARS))?;
    Ok(runs
        .chunks(MOST_RUNS)
        .map(|chunk| (Vec::new(), chunk.to_vec()))
        .collect())
}

/// The longest entry list a kind holds.
const MOST_ENTRIES: u32 = 2048;
/// The farthest a corner is moved, a stretch's end is along the road and a barrier stands, in
/// thousandths of a metre (`join_edit::MOST_MOVE`, `joins`).
const MOST_MOVE_MM: i32 = 200_000;
const MOST_ALONG_MM: i32 = 2_000_000;

fn field(tag: u16, key: &str, label: &str, ty: FieldType, required: bool) -> Field {
    Field::new(tag, key, label, ty, required)
}

fn metres(min: i32, max: i32) -> FieldType {
    FieldType::Metres {
        min,
        max,
        decimals: 3,
    }
}

fn text(max_chars: u16) -> FieldType {
    FieldType::Text { max_chars }
}

fn side_type() -> FieldType {
    FieldType::Enum {
        options: vec!["left".into(), "right".into()],
    }
}

/// The fields of `count` corners, named corner1 ..; the first `needed` are required.
fn corner_fields(count: usize, needed: usize) -> Vec<Field> {
    F_CORNERS
        .iter()
        .take(count)
        .enumerate()
        .map(|(i, tag)| {
            field(
                *tag,
                &format!("corner{}", i + 1),
                &format!("Corner {}", i + 1),
                text(CORNER_CHARS),
                i < needed,
            )
        })
        .collect()
}

/// The fields of `count` faces, named face1 ..; the first is required (they use the corner fields'
/// tags: a kind has either). Each holds one face's name or a run of faces.
fn face_fields(count: usize) -> Vec<Field> {
    F_CORNERS
        .iter()
        .take(count)
        .enumerate()
        .map(|(i, tag)| {
            field(
                *tag,
                &format!("face{}", i + 1),
                &format!("Face {}", i + 1),
                text(RUN_CHARS),
                i == 0,
            )
        })
        .collect()
}

/// The fields of a `faces_look` entry's look (`FaceLook`), its faces aside.
fn faces_look_fields() -> Vec<Field> {
    let byte = FieldType::Int { min: 0, max: 255 };
    let texture = |tag, key: &str, label: &str| {
        field(
            tag,
            key,
            label,
            FieldType::Int {
                min: 0,
                max: MOST_TEXTURE_KIND,
            },
            true,
        )
    };
    let mut fields = vec![
        field(
            F_TYPE_BYTE,
            "type_byte",
            "Type byte of its own picture (low three bits: corner order)",
            byte.clone(),
            true,
        ),
        texture(
            F_TEXTURE_KIND,
            "texture",
            "Texture kind of the face's own picture (0: none)",
        ),
        field(
            F_OVER_TYPE_BYTE,
            "over_type_byte",
            "Type byte of the picture over it",
            byte.clone(),
            true,
        ),
        texture(
            F_OVER_TEXTURE,
            "over_texture",
            "Texture kind of the picture over it (0: none)",
        ),
        field(
            F_SWITCHES,
            "switches",
            "Switches",
            FieldType::Int { min: 0, max: 65535 },
            true,
        ),
    ];
    fields.extend(F_OPACITY.iter().enumerate().map(|(k, &tag)| {
        field(
            tag,
            &format!("opacity{k}"),
            &format!("Opacity of the picture over at corner {k}"),
            byte.clone(),
            true,
        )
    }));
    fields
}

fn kind(id: u16, name: &str, phase: Phase, mut fields: Vec<Field>) -> EntryKind {
    fields.splice(
        0..0,
        [
            field(
                F_JOIN,
                "join",
                "Join (first stage, of the game)",
                FieldType::Int {
                    min: 1,
                    max: MOST_STAGE_NUMBER,
                },
                false,
            ),
            field(
                F_JOIN_ID,
                "join_id",
                "Join (first stage, of a mod: its id)",
                text(MOST_STAGE_TEXT_CHARS),
                false,
            ),
            field(
                F_JOIN_TO,
                "join_to",
                "Join (second stage, of the game)",
                FieldType::Int {
                    min: 1,
                    max: MOST_STAGE_NUMBER,
                },
                false,
            ),
            field(
                F_JOIN_TO_ID,
                "join_to_id",
                "Join (second stage, of a mod: its id)",
                text(MOST_STAGE_TEXT_CHARS),
                false,
            ),
            field(
                F_JOIN_ENDS,
                "join_ends",
                "Join (ends)",
                FieldType::Enum {
                    options: ALL_ENDS.iter().map(|e| ends_word(*e)).collect(),
                },
                false,
            ),
        ],
    );
    let mut kind = EntryKind::new(id, name, phase, DOCUMENT, MOST_ENTRIES);
    kind.fields = fields;
    kind
}

/// The stretch of road beside a stage's end that four kinds act on.
fn stretch() -> Vec<Field> {
    vec![
        field(
            F_STAGE,
            "stage",
            "Stage whose end it is at (of the game)",
            FieldType::Int {
                min: 1,
                max: MOST_STAGE_NUMBER,
            },
            false,
        ),
        field(
            F_STAGE_ID,
            "stage_id",
            "Stage whose end it is at (of a mod: its id)",
            text(MOST_STAGE_TEXT_CHARS),
            false,
        ),
        field(F_SIDE, "side", "Side", side_type(), true),
        field(
            F_FROM,
            "from",
            "From (m along the road)",
            metres(0, MOST_ALONG_MM),
            true,
        ),
        field(
            F_TO,
            "to",
            "To (m along the road)",
            metres(0, MOST_ALONG_MM),
            true,
        ),
    ]
}

/// The kinds of the document's entries.
pub fn kinds() -> Vec<EntryKind> {
    known_kinds().to_vec()
}

/// The kinds, made once: every entry that is decoded or encoded looks its kind up.
fn known_kinds() -> &'static [EntryKind] {
    static KINDS: std::sync::OnceLock<Vec<EntryKind>> = std::sync::OnceLock::new();
    KINDS.get_or_init(build_kinds)
}

fn build_kinds() -> Vec<EntryKind> {
    let after = Phase::AfterBuild;
    let before = Phase::BeforeBuild;
    let by = |dx, dy, dz| {
        vec![
            field(
                dx,
                "dx",
                "Move x (m)",
                metres(-MOST_MOVE_MM, MOST_MOVE_MM),
                true,
            ),
            field(
                dy,
                "dy",
                "Move up (m)",
                metres(-MOST_MOVE_MM, MOST_MOVE_MM),
                true,
            ),
            field(
                dz,
                "dz",
                "Move z (m)",
                metres(-MOST_MOVE_MM, MOST_MOVE_MM),
                true,
            ),
        ]
    };
    let mut corner = vec![
        field(F_FACE, "face", "Face", text(FACE_CHARS), true),
        field(
            F_CORNER,
            "corner",
            "Corner",
            FieldType::Int { min: 0, max: 3 },
            true,
        ),
    ];
    corner.extend(by(F_DX, F_DY, F_DZ));
    // An object is moved by the same kind of entry, and may turn.
    corner.push(field(
        F_TURN,
        "turn",
        "An object turns to (degrees)",
        FieldType::Int {
            min: -360,
            max: 360,
        },
        false,
    ));
    let mut ground = stretch();
    ground.push(field(
        F_WIDEN,
        "widen",
        "Widen (m)",
        metres(0, 60_000),
        true,
    ));
    ground.push(field(
        F_LOWER,
        "lower",
        "Lower (m)",
        metres(-20_000, 20_000),
        true,
    ));
    let mut run = stretch();
    run.push(field(
        F_HEIGHT,
        "height",
        "Height (m)",
        metres(200, 40_000),
        false,
    ));
    run.push(field(
        F_DISTANCE,
        "distance",
        "Distance from the road's middle (m)",
        metres(1_000, 200_000),
        false,
    ));
    run.push(field(
        F_PICTURE,
        "picture",
        "Picture (barrier, wall, terrain or a texture number)",
        text(16),
        false,
    ));
    let mut tree_wall = stretch();
    tree_wall.push(field(
        F_ACTION,
        "action",
        "Action",
        FieldType::Enum {
            options: vec!["move".into(), "drop".into()],
        },
        true,
    ));
    tree_wall.push(field(
        F_PART,
        "part",
        "Part dropped",
        FieldType::Enum {
            options: vec!["wall".into(), "backdrop".into(), "both".into()],
        },
        false,
    ));
    tree_wall.push(field(
        F_DISTANCE,
        "distance",
        "Distance from the road's middle (m)",
        metres(0, 200_000),
        false,
    ));
    let mut light = stretch();
    light.push(field(
        F_VALUE,
        "value",
        "Light (0 to 255)",
        FieldType::Int { min: 0, max: 255 },
        true,
    ));
    let object = vec![
        field(
            F_OBJECT_KIND,
            "object",
            "Object kind",
            FieldType::Model,
            true,
        ),
        field(
            F_AT_X,
            "x",
            "Place x (m)",
            metres(-MOST_PLACE_MM, MOST_PLACE_MM),
            true,
        ),
        field(
            F_AT_Y,
            "y",
            "Place height (m)",
            metres(-MOST_PLACE_MM, MOST_PLACE_MM),
            true,
        ),
        field(
            F_AT_Z,
            "z",
            "Place z (m)",
            metres(-MOST_PLACE_MM, MOST_PLACE_MM),
            true,
        ),
        field(
            F_TURN,
            "turn",
            "Turn (degrees)",
            FieldType::Int {
                min: -360,
                max: 360,
            },
            false,
        ),
        field(
            F_RECORD,
            "record",
            "The object's record (hexadecimal)",
            text(RECORD_CHARS),
            false,
        ),
        field(
            F_SKINS,
            "skins",
            "Pictures (texture kind:picture ...)",
            FieldType::Pictures,
            false,
        ),
        field(
            F_PICTURES,
            "pictures",
            "Pictures it names (numbers)",
            FieldType::Pictures,
            false,
        ),
    ];
    vec![
        kind(
            KIND_HIDE,
            "Delete a face",
            after,
            vec![field(F_FACE, "face", "Face", text(FACE_CHARS), true)],
        ),
        kind(KIND_CORNER, "Move a corner", after, corner),
        kind(
            KIND_QUAD,
            "Lay a face",
            after,
            vec![
                field(F_LIKE, "like", "Looks like", text(FACE_CHARS), true),
                field(F_FLIP, "flip", "Turned over", FieldType::Bool, false),
                field(
                    F_SHAPE,
                    "shape",
                    "Shape",
                    FieldType::Int { min: 0, max: 15 },
                    false,
                ),
            ]
            .into_iter()
            .chain(corner_fields(MOST_QUAD_CORNERS, 3))
            .collect(),
        ),
        kind(
            KIND_TEXTURE,
            "Take a picture",
            after,
            vec![
                field(F_FACE, "face", "Face", text(FACE_CHARS), true),
                field(
                    F_FROM_FACE,
                    "from",
                    "Takes the picture of",
                    text(FACE_CHARS),
                    true,
                ),
            ],
        ),
        kind(
            KIND_MERGE,
            "Merge corners",
            after,
            vec![field(
                F_PLACE,
                "place",
                "They meet at",
                FieldType::Enum {
                    options: vec!["middle".into(), "first".into(), "last".into()],
                },
                true,
            )]
            .into_iter()
            .chain(corner_fields(MOST_MERGED, 2))
            .collect(),
        ),
        kind(KIND_RUN, "Barrier run", before, run),
        kind(KIND_GROUND, "Road's land", before, ground),
        kind(KIND_TREE_WALL, "Wall of trees", before, tree_wall),
        kind(KIND_LIGHT, "Light of the land", before, light),
        kind(KIND_OBJECT, "Object put on the course", after, object),
        kind(
            KIND_STANCE,
            "An object's stance (turn, lean, size)",
            after,
            vec![
                field(F_FACE, "face", "Object", text(FACE_CHARS), true),
                field(
                    F_TURN,
                    "turn",
                    "Turn (degrees)",
                    FieldType::Int {
                        min: -360,
                        max: 360,
                    },
                    true,
                ),
                field(
                    F_LEAN,
                    "lean",
                    "Lean (degrees)",
                    FieldType::Int {
                        min: 0,
                        max: MOST_LEAN as i32,
                    },
                    true,
                ),
                field(
                    F_LEAN_HEADING,
                    "heading",
                    "Heading of the lean (degrees, 0 the x axis)",
                    FieldType::Int {
                        min: -360,
                        max: 360,
                    },
                    true,
                ),
                field(
                    F_SIZE,
                    "size",
                    "Size (sixteenths of the model)",
                    FieldType::Int {
                        min: i32::from(*SIZES.start()),
                        max: i32::from(*SIZES.end()),
                    },
                    true,
                ),
            ],
        ),
        kind(
            KIND_TEXTURE_ADD,
            "Texture added to the course's table",
            after,
            vec![
                field(
                    F_TEXTURE_KIND,
                    "texture",
                    "Texture (its kind)",
                    FieldType::Int {
                        min: 1,
                        max: MOST_TEXTURE_KIND,
                    },
                    true,
                ),
                field(
                    F_TEXTURE_RECORD,
                    "record",
                    "Its record laid another way (hexadecimal)",
                    text(TEXTURE_RECORD_CHARS),
                    false,
                ),
            ],
        ),
        kind(
            KIND_LAY,
            "Face laid by a tool",
            after,
            [
                field(
                    F_RECORD,
                    "record",
                    "The face's record (hexadecimal)",
                    text(RECORD_CHARS),
                    true,
                ),
                field(
                    F_TEXTURE_KIND,
                    "texture",
                    "Its picture's kind (0 none)",
                    FieldType::Int {
                        min: 0,
                        max: MOST_TEXTURE_KIND,
                    },
                    false,
                ),
                field(
                    F_OVER_KIND,
                    "over",
                    "The picture over it (kind, 0 none)",
                    FieldType::Int {
                        min: 0,
                        max: MOST_TEXTURE_KIND,
                    },
                    false,
                ),
            ]
            .into_iter()
            .chain(corner_fields(MOST_QUAD_CORNERS, 3))
            .collect(),
        ),
        kind(
            KIND_SCULPT,
            "Ground sculpted",
            after,
            F_CORNERS
                .iter()
                .take(MOST_SCULPT_FIELDS)
                .enumerate()
                .map(|(i, tag)| {
                    field(
                        *tag,
                        &format!("data{}", i + 1),
                        &format!("Moves (part {})", i + 1),
                        text(SCULPT_FIELD_CHARS),
                        i == 0,
                    )
                })
                .collect(),
        ),
        kind(
            KIND_CORNER_LIGHT,
            "Light of corners",
            after,
            vec![
                field(
                    F_CORNER_TO,
                    "to",
                    "Light (0 to 255)",
                    FieldType::Int { min: 0, max: 255 },
                    false,
                ),
                field(
                    F_CORNER_STEP,
                    "step",
                    "Or step the light by",
                    FieldType::Int {
                        min: -255,
                        max: 255,
                    },
                    false,
                ),
            ]
            .into_iter()
            .chain(corner_fields(MOST_MERGED, 1))
            .collect(),
        ),
        kind(
            KIND_FACES_TEXTURE,
            "Texture of faces",
            after,
            vec![
                field(
                    F_TEXTURE_KIND,
                    "texture",
                    "Texture (its kind in the course's table)",
                    FieldType::Int {
                        min: 0,
                        max: MOST_TEXTURE_KIND,
                    },
                    true,
                ),
                field(
                    F_FIRST_ONLY,
                    "first_only",
                    "Only the face's own picture",
                    FieldType::Bool,
                    false,
                ),
                field(
                    F_ORDER,
                    "order",
                    "Corner order of the face's own picture",
                    FieldType::Int { min: 0, max: 7 },
                    false,
                ),
                field(
                    F_ORDER_OVER,
                    "second_order",
                    "Corner order of the picture over it",
                    FieldType::Int { min: 0, max: 7 },
                    false,
                ),
                field(
                    F_TEXTURE_RECORD,
                    "record",
                    "The texture's record laid another way (hexadecimal)",
                    text(TEXTURE_RECORD_CHARS),
                    false,
                ),
            ]
            .into_iter()
            .chain(face_fields(MOST_FACES))
            .collect(),
        ),
        kind(
            KIND_FACES_SWITCHES,
            "Switches of faces",
            after,
            vec![
                field(
                    F_SWITCHES_SET,
                    "set",
                    "Switch bits put on",
                    FieldType::Int { min: 0, max: 65535 },
                    false,
                ),
                field(
                    F_SWITCHES_CLEAR,
                    "clear",
                    "Switch bits taken off",
                    FieldType::Int { min: 0, max: 65535 },
                    false,
                ),
            ]
            .into_iter()
            .chain(face_fields(MOST_FACES))
            .collect(),
        ),
        kind(
            KIND_FACES_OVER,
            "Picture over faces",
            after,
            vec![field(
                F_TEXTURE_KIND,
                "texture",
                "Texture kind (none: takes the picture over off)",
                FieldType::Int {
                    min: 0,
                    max: MOST_TEXTURE_KIND,
                },
                false,
            )]
            .into_iter()
            .chain(face_fields(MOST_FACES))
            .collect(),
        ),
        kind(
            KIND_FACES_LOOK,
            "Look of faces (a light shaft)",
            after,
            faces_look_fields()
                .into_iter()
                .chain(face_fields(MOST_FACES))
                .collect(),
        ),
        kind(
            KIND_CORNER_OPACITY,
            "Opacity of the picture over corners",
            after,
            vec![
                field(
                    F_CORNER_TO,
                    "to",
                    "Opacity (0 clear to 255 full)",
                    FieldType::Int { min: 0, max: 255 },
                    false,
                ),
                field(
                    F_CORNER_STEP,
                    "step",
                    "Or step the opacity by",
                    FieldType::Int {
                        min: -255,
                        max: 255,
                    },
                    false,
                ),
            ]
            .into_iter()
            .chain(corner_fields(MOST_MERGED, 1))
            .collect(),
        ),
        kind(
            KIND_CORNER_LAMP,
            "Lamp light of corners",
            after,
            vec![
                field(
                    F_CORNER_TO,
                    "to",
                    "Lamp light (0 none to 255 full)",
                    FieldType::Int { min: 0, max: 255 },
                    false,
                ),
                field(
                    F_CORNER_STEP,
                    "step",
                    "Or step the lamp light by",
                    FieldType::Int {
                        min: -255,
                        max: 255,
                    },
                    false,
                ),
            ]
            .into_iter()
            .chain(corner_fields(MOST_MERGED, 1))
            .collect(),
        ),
        kind(
            KIND_HIDE_FACES,
            "Delete faces",
            after,
            face_fields(MOST_FACES),
        ),
        kind(
            KIND_SPLIT,
            "Split faces off",
            after,
            face_fields(MOST_FACES),
        ),
        kind(
            KIND_CUT,
            "Cut faces",
            after,
            [
                (F_AT_X, "x", "Place on the cut x (m)"),
                (F_AT_Y, "y", "Place on the cut height (m)"),
                (F_AT_Z, "z", "Place on the cut z (m)"),
            ]
            .into_iter()
            .map(|(tag, key, label)| {
                field(tag, key, label, metres(-MOST_PLACE_MM, MOST_PLACE_MM), true)
            })
            .chain(
                [
                    (F_ACROSS_X, "across_x", "Square to the cut x (millionths)"),
                    (F_ACROSS_Y, "across_y", "Square to the cut up (millionths)"),
                    (F_ACROSS_Z, "across_z", "Square to the cut z (millionths)"),
                ]
                .into_iter()
                .map(|(tag, key, label)| {
                    field(
                        tag,
                        key,
                        label,
                        FieldType::Int {
                            min: -(ACROSS_UNIT as i32),
                            max: ACROSS_UNIT as i32,
                        },
                        true,
                    )
                }),
            )
            .chain([field(
                F_EXACT_LOOK,
                "exact_look",
                "Keep the exact look",
                FieldType::Bool,
                false,
            )])
            .chain(face_fields(MOST_FACES))
            .collect(),
        ),
        kind(
            KIND_MOVE_CORNERS,
            "Move corners",
            after,
            by(F_DX, F_DY, F_DZ)
                .into_iter()
                .chain(corner_fields(MOST_MERGED, 1))
                .collect(),
        ),
    ]
}

/// The kind with number `id`.
pub fn kind_of(id: u16) -> Option<&'static EntryKind> {
    known_kinds().iter().find(|k| k.id == id)
}

/// The second stage and the ends of a join that an entry names in full.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinTo {
    pub stage: u32,
    pub ends: Ends,
}

/// An entry of the document: the join it belongs to (its first stage's number, and where the
/// entry names it in full the second stage and the ends) and the entry.
#[derive(Clone, Debug, PartialEq)]
pub struct DocEntry {
    pub join: u32,
    /// None: the join is the one after stage `join` that the document's way makes
    /// (`course_joins::plain_ends`).
    pub to: Option<JoinTo>,
    pub entry: Entry,
}

/// The number of an entry's kind.
pub fn kind_id(entry: &Entry) -> u16 {
    match entry {
        Entry::Hide(_) => KIND_HIDE,
        Entry::Corner(_) => KIND_CORNER,
        Entry::Quad(_) => KIND_QUAD,
        Entry::Texture(_) => KIND_TEXTURE,
        Entry::Merge(_) => KIND_MERGE,
        Entry::Run(_) => KIND_RUN,
        Entry::Ground(_) => KIND_GROUND,
        Entry::TreeWall(_) => KIND_TREE_WALL,
        Entry::Light(_) => KIND_LIGHT,
        Entry::CornerLight(_) => KIND_CORNER_LIGHT,
        Entry::FacesTexture(_) => KIND_FACES_TEXTURE,
        Entry::FacesSwitches(_) => KIND_FACES_SWITCHES,
        Entry::FacesOver(_) => KIND_FACES_OVER,
        Entry::CornerOpacity(_) => KIND_CORNER_OPACITY,
        Entry::CornerLamp(_) => KIND_CORNER_LAMP,
        Entry::Object(_) => KIND_OBJECT,
        Entry::Lay(_) => KIND_LAY,
        Entry::Sculpt(_) => KIND_SCULPT,
        Entry::TextureAdd(_) => KIND_TEXTURE_ADD,
        Entry::HideFaces(_) => KIND_HIDE_FACES,
        Entry::MoveCorners(_) => KIND_MOVE_CORNERS,
        Entry::Cut(_) => KIND_CUT,
        Entry::Split(_) => KIND_SPLIT,
        Entry::Stance(_) => KIND_STANCE,
        Entry::FacesLook(_) => KIND_FACES_LOOK,
    }
}

/// Whether the kind is applied to the finished course (`true`) or is an input of the heavy build.
pub fn is_after_build(kind: u16) -> bool {
    matches!(
        kind,
        KIND_HIDE
            | KIND_CORNER
            | KIND_QUAD
            | KIND_TEXTURE
            | KIND_MERGE
            | KIND_CORNER_LIGHT
            | KIND_FACES_TEXTURE
            | KIND_FACES_SWITCHES
            | KIND_FACES_OVER
            | KIND_CORNER_OPACITY
            | KIND_CORNER_LAMP
            | KIND_OBJECT
            | KIND_LAY
            | KIND_SCULPT
            | KIND_TEXTURE_ADD
            | KIND_HIDE_FACES
            | KIND_MOVE_CORNERS
            | KIND_CUT
            | KIND_SPLIT
            | KIND_STANCE
            | KIND_FACES_LOOK
    )
}

/// A length as thousandths of a metre.
fn milli(v: f64) -> Result<i32, String> {
    let m = (v * 1000.0).round();
    if !m.is_finite() || m.abs() > f64::from(i32::MAX) {
        return Err(format!("a length of {v} m is out of range"));
    }
    Ok(m as i32)
}

/// Thousandths of a metre as the metres the joins file holds (the nearest number to the decimal).
/// A cut's direction as the document tells it: scaled to a length of `ACROSS_UNIT`, each part in
/// whole millionths. Refused: no direction.
pub fn across_millionths(across: [f64; 3]) -> Result<[i32; 3], String> {
    let length = across.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !(length.is_finite() && length > 0.0) {
        return Err("a cut's direction is no direction".to_owned());
    }
    Ok(across.map(|v| (v / length * ACROSS_UNIT).round() as i32))
}

fn metres_of(milli: i32) -> f64 {
    f64::from(milli) / 1000.0
}

// ---- face names ----------------------------------------------------------------------------

/// A face's name as text: `stage 41 face 1234 kind 3` (without the kind for any picture),
/// `at 12.5 left out 5 up 1.2 kind 3` or `centre 100.5 3 -20.25 kind 3`.
pub fn face_text(face: &FaceRef) -> Result<String, String> {
    face.key()?;
    Ok(
        match (
            face.stage,
            face.face,
            face.at,
            face.side,
            face.out,
            face.up,
            face.centre,
        ) {
            (Some(stage), Some(number), ..) if face.kind == ANY_KIND => {
                format!("stage {} face {number}", stage_names::text_of(stage)?)
            }
            (Some(stage), Some(number), ..) => {
                format!(
                    "stage {} face {number} kind {}",
                    stage_names::text_of(stage)?,
                    face.kind
                )
            }
            (_, _, Some(at), Some(side), Some(out), Some(up), _) => format!(
                "at {at} {} out {out} up {up} kind {}",
                if side == Side::Left { "left" } else { "right" },
                face.kind
            ),
            (.., Some([x, y, z])) => format!("centre {x} {y} {z} kind {}", face.kind),
            _ => return Err("a face with no name".to_owned()),
        },
    )
}

/// Words of a text, read one at a time.
struct Words<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Words<'a> {
    fn new(text: &'a str) -> Self {
        Self(text.split_whitespace())
    }

    fn word(&mut self, what: &str) -> Result<&'a str, String> {
        self.0.next().ok_or_else(|| format!("{what} is missing"))
    }

    fn expect(&mut self, word: &str) -> Result<(), String> {
        match self.0.next() {
            Some(w) if w == word => Ok(()),
            Some(w) => Err(format!("`{w}` where `{word}` should be")),
            None => Err(format!("`{word}` is missing")),
        }
    }

    fn number<T: std::str::FromStr>(&mut self, what: &str) -> Result<T, String> {
        let w = self.word(what)?;
        w.parse()
            .map_err(|_| format!("{what} is `{w}`, not a number"))
    }

    fn float(&mut self, what: &str) -> Result<f64, String> {
        let v: f64 = self.number(what)?;
        if v.is_finite() {
            Ok(v)
        } else {
            Err(format!("{what} is not a finite number"))
        }
    }

    fn done(&mut self) -> Result<(), String> {
        match self.0.next() {
            None => Ok(()),
            Some(w) => Err(format!("`{w}` is left over")),
        }
    }

    fn peek_is(&self, word: &str) -> bool {
        self.0.clone().next() == Some(word)
    }
}

fn face_of(w: &mut Words<'_>) -> Result<FaceRef, String> {
    let face = if w.peek_is("stage") {
        w.expect("stage")?;
        let stage = stage_names::tag_of(w.word("the stage")?)?;
        w.expect("face")?;
        let number = w.number("the face")?;
        let kind = if w.peek_is("kind") {
            w.expect("kind")?;
            w.number("the kind")?
        } else {
            ANY_KIND
        };
        FaceRef {
            stage: Some(stage),
            face: Some(number),
            kind,
            ..FaceRef::default()
        }
    } else if w.peek_is("centre") {
        w.expect("centre")?;
        let at = [w.float("x")?, w.float("y")?, w.float("z")?];
        w.expect("kind")?;
        FaceRef {
            centre: Some(at),
            kind: w.number("the kind")?,
            ..FaceRef::default()
        }
    } else {
        w.expect("at")?;
        let at = w.float("the place along the road")?;
        let side = match w.word("the side")? {
            "left" => Side::Left,
            "right" => Side::Right,
            other => return Err(format!("the side is `{other}`, not left or right")),
        };
        w.expect("out")?;
        let out = w.float("the distance out")?;
        w.expect("up")?;
        let up = w.float("the height")?;
        w.expect("kind")?;
        FaceRef {
            at: Some(at),
            side: Some(side),
            out: Some(out),
            up: Some(up),
            kind: w.number("the kind")?,
            ..FaceRef::default()
        }
    };
    face.key()?;
    Ok(face)
}

/// A face's name read from its text.
pub fn parse_face(text: &str) -> Result<FaceRef, String> {
    let mut w = Words::new(text);
    let face = face_of(&mut w)?;
    w.done()?;
    Ok(face)
}

fn corner_of(w: &mut Words<'_>) -> Result<CornerRefText, String> {
    let face = face_of(w)?;
    w.expect("corner")?;
    let corner: usize = w.number("the corner")?;
    if corner > 3 {
        return Err(format!("corner {corner} is not 0 to 3"));
    }
    Ok(CornerRefText {
        face,
        corner,
        place: None,
    })
}

fn corner_text(c: &CornerRefText) -> Result<String, String> {
    let mut text = format!("{} corner {}", face_text(&c.face)?, c.corner);
    if let Some([x, y, z]) = c.place {
        text.push_str(&format!(" at {x} {y} {z}"));
    }
    Ok(text)
}

fn anchor_text(a: &AnchorText) -> Result<String, String> {
    let mut text = format!("{} corner {}", face_text(&a.face)?, a.corner);
    if a.by != [0.0; 3] {
        text.push_str(&format!(" by {} {} {}", a.by[0], a.by[1], a.by[2]));
    }
    Ok(text)
}

fn anchor_of(text: &str) -> Result<AnchorText, String> {
    let mut w = Words::new(text);
    let c = corner_of(&mut w)?;
    let by = if w.peek_is("by") {
        w.expect("by")?;
        [w.float("dx")?, w.float("dy")?, w.float("dz")?]
    } else {
        [0.0; 3]
    };
    w.done()?;
    Ok(AnchorText {
        face: c.face,
        corner: c.corner,
        by,
    })
}

/// A corner of a list of corners (a corner light's), named without its place.
fn listed_of(text: &str) -> Result<CornerRefText, String> {
    let mut w = Words::new(text);
    let c = corner_of(&mut w)?;
    w.done()?;
    Ok(c)
}

/// A merge's corner: a corner, and for a face the builder made, where the corner was when the
/// entry was written (`at x y z`, metres), when the entry says.
fn merged_of(text: &str) -> Result<CornerRefText, String> {
    let mut w = Words::new(text);
    let mut c = corner_of(&mut w)?;
    if w.peek_is("at") {
        w.expect("at")?;
        c.place = Some([
            w.float("the corner's x")?,
            w.float("the corner's height")?,
            w.float("the corner's z")?,
        ]);
    }
    w.done()?;
    Ok(c)
}

/// The texts of the first `most` corner fields the values have, in order.
fn corner_texts(v: &[(u16, Value)], most: usize) -> Vec<&str> {
    F_CORNERS
        .iter()
        .take(most)
        .filter_map(|tag| match get(v, *tag) {
            Some(Value::Text(t)) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

/// The faces' names of the entry's face fields, in order.
/// A corner order field, when it is there.
fn order_of(v: &[(u16, Value)], tag: u16) -> Result<Option<u8>, String> {
    match get(v, tag) {
        Some(Value::Int(n)) => u8::try_from(*n)
            .ok()
            .filter(|&o| o <= 7)
            .map(Some)
            .ok_or_else(|| "a corner order is 0 to 7".to_owned()),
        _ => Ok(None),
    }
}

/// A texture's record text, when it is there.
fn record_text_of(v: &[(u16, Value)]) -> Result<Option<String>, String> {
    match get(v, F_TEXTURE_RECORD) {
        Some(Value::Text(t)) => Ok(Some(t.clone())),
        _ => Ok(None),
    }
}

/// The texts of the entry's list fields apart: the names that stand on their own, and the runs
/// (`face_runs`).
fn list_texts(v: &[(u16, Value)]) -> (Vec<&str>, Vec<String>) {
    let (runs, names): (Vec<&str>, Vec<&str>) = corner_texts(v, MOST_MERGED)
        .into_iter()
        .partition(|text| face_runs::is_run(text));
    (names, runs.into_iter().map(str::to_owned).collect())
}

/// The faces of the entry's face fields: those named on their own, and the runs.
fn faces_of(v: &[(u16, Value)]) -> Result<(Vec<FaceRef>, Vec<String>), String> {
    let (names, runs) = list_texts(v);
    let faces = names
        .into_iter()
        .map(parse_face)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((faces, runs))
}

/// The corners of the entry's corner fields: those named on their own, and the runs.
fn corners_of(v: &[(u16, Value)]) -> Result<(Vec<CornerRefText>, Vec<String>), String> {
    let (names, runs) = list_texts(v);
    let corners = names
        .into_iter()
        .map(listed_of)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((corners, runs))
}

/// An entry's list as its fields: each name on its own in one (`names`, already as text), then
/// each run in one. Refused: more of them than the fields, a run longer than a field.
fn push_list(v: &mut Values, names: Vec<String>, runs: &[String]) -> Result<(), String> {
    if names.len() + runs.len() > MOST_MERGED {
        return Err(format!(
            "an entry has {MOST_MERGED} fields for its faces or corners: more go in runs"
        ));
    }
    if runs.iter().any(|run| run.len() > usize::from(RUN_CHARS)) {
        return Err(format!("a run is {RUN_CHARS} characters at most"));
    }
    for (tag, text) in F_CORNERS
        .iter()
        .zip(names.into_iter().chain(runs.iter().cloned()))
    {
        v.push((*tag, Value::Text(text)));
    }
    Ok(())
}

/// The faces' names and runs as the entry's face fields.
fn push_faces(v: &mut Values, faces: &[FaceRef], runs: &[String]) -> Result<(), String> {
    let names = faces.iter().map(face_text).collect::<Result<Vec<_>, _>>()?;
    push_list(v, names, runs)
}

/// The corners' names and runs as the entry's corner fields.
fn push_corners(v: &mut Values, corners: &[CornerRefText], runs: &[String]) -> Result<(), String> {
    let names = corners
        .iter()
        .map(corner_text)
        .collect::<Result<Vec<_>, _>>()?;
    push_list(v, names, runs)
}

// ---- entries <-> values ------------------------------------------------------------------------

type Values = Vec<(u16, Value)>;

/// A stage's number as the document holds it: a stage of the game by its number in `number_tag`, a
/// stage of a mod by its id in `id_tag` (the course in hand names it: `stage_names`).
fn push_stage(v: &mut Values, number_tag: u16, id_tag: u16, stage: u32) -> Result<(), String> {
    if stage_names::is_mod_number(course_joins::identity_of(stage)) {
        v.push((id_tag, Value::Text(stage_names::text_of(stage)?)));
    } else {
        v.push((
            number_tag,
            Value::Int(i32::try_from(stage).map_err(|_| "a stage's number")?),
        ));
    }
    Ok(())
}

/// The stage's number a document names in `number_tag` or in `id_tag`, one of the two.
fn stage_in(v: &[(u16, Value)], number_tag: u16, id_tag: u16, what: &str) -> Result<u32, String> {
    match (get(v, number_tag), get(v, id_tag)) {
        (Some(Value::Int(n)), None) => {
            let n = u32::try_from(*n).map_err(|_| format!("{what} is not a stage's number"))?;
            if stage_names::is_mod_number(course_joins::identity_of(n)) {
                return Err(format!(
                    "{what} is {n}, the number of a stage of a mod: name the stage by its id"
                ));
            }
            Ok(n)
        }
        (None, Some(Value::Text(id))) => {
            let n = stage_names::tag_of(id).map_err(|e| format!("{what}: {e}"))?;
            if !stage_names::is_mod_number(course_joins::identity_of(n)) {
                return Err(format!(
                    "{what} is `{id}`: a stage of the game has a number"
                ));
            }
            if n >= REPEAT_STEP {
                return Err(format!(
                    "{what} is `{id}`: a join is of a stage, not of one of its repeats"
                ));
            }
            Ok(n)
        }
        (Some(_), Some(_)) => Err(format!("{what} is named twice, by number and by id")),
        _ => Err(format!("{what} is missing")),
    }
}

/// The values of an entry's fields, in the order of the kind's fields.
pub fn values_of(doc: &DocEntry) -> Result<Values, String> {
    let mut v: Values = Vec::new();
    push_stage(&mut v, F_JOIN, F_JOIN_ID, doc.join)?;
    if let Some(to) = doc.to {
        push_stage(&mut v, F_JOIN_TO, F_JOIN_TO_ID, to.stage)?;
        let at = ALL_ENDS
            .iter()
            .position(|e| *e == to.ends)
            .ok_or("the join's ends")?;
        v.push((F_JOIN_ENDS, Value::Choice(at as u8)));
    }
    let m = |tag, x: f64| milli(x).map(|n| (tag, Value::Milli(n)));
    let side = |s: SideText| {
        Value::Choice(match s {
            SideText::Left => 0,
            SideText::Right => 1,
        })
    };
    match &doc.entry {
        Entry::Hide(f) => v.push((F_FACE, Value::Text(face_text(f)?))),
        Entry::HideFaces(h) => push_faces(&mut v, &h.faces, &h.runs)?,
        Entry::Split(f) => push_faces(&mut v, &f.faces, &f.runs)?,
        Entry::Cut(c) => {
            v.push(m(F_AT_X, c.at[0])?);
            v.push(m(F_AT_Y, c.at[1])?);
            v.push(m(F_AT_Z, c.at[2])?);
            for (tag, value) in [F_ACROSS_X, F_ACROSS_Y, F_ACROSS_Z]
                .into_iter()
                .zip(across_millionths(c.across)?)
            {
                v.push((tag, Value::Int(value)));
            }
            if c.exact_look {
                v.push((F_EXACT_LOOK, Value::Bool(true)));
            }
            push_faces(&mut v, &c.faces, &c.runs)?;
        }
        Entry::MoveCorners(c) => {
            v.push(m(F_DX, c.by[0])?);
            v.push(m(F_DY, c.by[1])?);
            v.push(m(F_DZ, c.by[2])?);
            push_corners(&mut v, &c.corners, &c.runs)?;
        }
        Entry::Corner(c) => {
            v.push((F_FACE, Value::Text(face_text(&c.face)?)));
            v.push((F_CORNER, Value::Int(c.corner as i32)));
            v.push(m(F_DX, c.by[0])?);
            v.push(m(F_DY, c.by[1])?);
            v.push(m(F_DZ, c.by[2])?);
            if let Some(turn) = c.turn {
                v.push((F_TURN, Value::Int(turn.round() as i32)));
            }
        }
        Entry::Stance(t) => {
            t.edit()?;
            v.push((F_FACE, Value::Text(face_text(&t.face)?)));
            v.push((F_TURN, Value::Int(t.turn.round() as i32)));
            v.push((F_LEAN, Value::Int(t.lean.round() as i32)));
            v.push((F_LEAN_HEADING, Value::Int(t.heading.round() as i32)));
            v.push((F_SIZE, Value::Int(i32::from(t.size))));
        }
        Entry::Quad(q) => {
            v.push((F_LIKE, Value::Text(face_text(&q.like)?)));
            if q.flip {
                v.push((F_FLIP, Value::Bool(true)));
            }
            if let Some(shape) = q.shape {
                v.push((F_SHAPE, Value::Int(i32::from(shape))));
            }
            if q.corner.len() > MOST_QUAD_CORNERS {
                return Err("a face laid has three or four corners".to_owned());
            }
            for (tag, a) in F_CORNERS.iter().zip(&q.corner) {
                v.push((*tag, Value::Text(anchor_text(a)?)));
            }
        }
        Entry::Texture(t) => {
            v.push((F_FACE, Value::Text(face_text(&t.face)?)));
            v.push((F_FROM_FACE, Value::Text(face_text(&t.from)?)));
        }
        Entry::Merge(m) => {
            v.push((
                F_PLACE,
                Value::Choice(match m.place {
                    MergeAt::Middle => 0,
                    MergeAt::First => 1,
                    MergeAt::Last => 2,
                }),
            ));
            if m.corners.len() > MOST_MERGED {
                return Err(format!("a merge joins {MOST_MERGED} corners at most"));
            }
            for (tag, c) in F_CORNERS.iter().zip(&m.corners) {
                v.push((*tag, Value::Text(corner_text(c)?)));
            }
        }
        Entry::CornerLight(c) | Entry::CornerOpacity(c) | Entry::CornerLamp(c) => {
            if let Some(to) = c.to {
                v.push((F_CORNER_TO, Value::Int(i32::from(to))));
            }
            if let Some(step) = c.step {
                v.push((F_CORNER_STEP, Value::Int(i32::from(step))));
            }
            push_corners(&mut v, &c.corners, &c.runs)?;
        }
        Entry::FacesTexture(t) => {
            v.push((
                F_TEXTURE_KIND,
                Value::Int(i32::try_from(t.texture).map_err(|_| "the texture's kind")?),
            ));
            if t.first_only {
                v.push((F_FIRST_ONLY, Value::Bool(true)));
            }
            if let Some(order) = t.order {
                v.push((F_ORDER, Value::Int(i32::from(order))));
            }
            if let Some(order) = t.second_order {
                v.push((F_ORDER_OVER, Value::Int(i32::from(order))));
            }
            if let Some(record) = &t.record {
                v.push((F_TEXTURE_RECORD, Value::Text(record.clone())));
            }
            push_faces(&mut v, &t.faces, &t.runs)?;
        }
        Entry::TextureAdd(t) => {
            v.push((
                F_TEXTURE_KIND,
                Value::Int(i32::try_from(t.texture).map_err(|_| "the texture's kind")?),
            ));
            if let Some(record) = &t.record {
                v.push((F_TEXTURE_RECORD, Value::Text(record.clone())));
            }
        }
        Entry::FacesOver(o) => {
            if let Some(texture) = o.texture {
                v.push((
                    F_TEXTURE_KIND,
                    Value::Int(i32::try_from(texture).map_err(|_| "the texture's kind")?),
                ));
            }
            push_faces(&mut v, &o.faces, &o.runs)?;
        }
        Entry::FacesLook(l) => {
            let look = &l.look;
            let kind = |k: u32| i32::try_from(k).map_err(|_| "the texture's kind".to_owned());
            v.push((F_TYPE_BYTE, Value::Int(i32::from(look.type_byte))));
            v.push((F_TEXTURE_KIND, Value::Int(kind(look.texture)?)));
            v.push((F_OVER_TYPE_BYTE, Value::Int(i32::from(look.over_type_byte))));
            v.push((F_OVER_TEXTURE, Value::Int(kind(look.over_texture)?)));
            v.push((F_SWITCHES, Value::Int(i32::from(look.switches))));
            for (&tag, &o) in F_OPACITY.iter().zip(&look.opacity) {
                v.push((tag, Value::Int(i32::from(o))));
            }
            push_faces(&mut v, &l.faces, &l.runs)?;
        }
        Entry::FacesSwitches(f) => {
            if f.set != 0 {
                v.push((F_SWITCHES_SET, Value::Int(i32::from(f.set))));
            }
            if f.clear != 0 {
                v.push((F_SWITCHES_CLEAR, Value::Int(i32::from(f.clear))));
            }
            push_faces(&mut v, &f.faces, &f.runs)?;
        }
        Entry::Run(r) => {
            push_stage(&mut v, F_STAGE, F_STAGE_ID, r.stage)?;
            v.push((F_SIDE, side(r.side)));
            v.push(m(F_FROM, r.from)?);
            v.push(m(F_TO, r.to)?);
            if let Some(h) = r.height {
                v.push(m(F_HEIGHT, h)?);
            }
            if let Some(d) = r.distance {
                v.push(m(F_DISTANCE, d)?);
            }
            match &r.picture {
                None => {}
                Some(PictureText::Named(n)) => v.push((F_PICTURE, Value::Text(n.clone()))),
                Some(PictureText::Texture(t)) => v.push((F_PICTURE, Value::Text(t.to_string()))),
            }
        }
        Entry::Ground(g) => {
            push_stage(&mut v, F_STAGE, F_STAGE_ID, g.stage)?;
            v.push((F_SIDE, side(g.side)));
            v.push(m(F_FROM, g.from)?);
            v.push(m(F_TO, g.to)?);
            v.push(m(F_WIDEN, g.widen)?);
            v.push(m(F_LOWER, g.lower)?);
        }
        Entry::TreeWall(w) => {
            push_stage(&mut v, F_STAGE, F_STAGE_ID, w.stage)?;
            v.push((F_SIDE, side(w.side)));
            v.push(m(F_FROM, w.from)?);
            v.push(m(F_TO, w.to)?);
            v.push((
                F_ACTION,
                Value::Choice(match w.action.as_str() {
                    "move" => 0,
                    "drop" => 1,
                    other => return Err(format!("a tree wall action `{other}`")),
                }),
            ));
            if let Some(part) = &w.part {
                v.push((
                    F_PART,
                    Value::Choice(match part.as_str() {
                        "wall" => 0,
                        "backdrop" => 1,
                        "both" => 2,
                        other => return Err(format!("a tree wall part `{other}`")),
                    }),
                ));
            }
            if let Some(d) = w.distance {
                v.push(m(F_DISTANCE, d)?);
            }
        }
        Entry::Light(l) => {
            push_stage(&mut v, F_STAGE, F_STAGE_ID, l.stage)?;
            v.push((F_SIDE, side(l.side)));
            v.push(m(F_FROM, l.from)?);
            v.push(m(F_TO, l.to)?);
            v.push((F_VALUE, Value::Int(i32::from(l.value))));
        }
        Entry::Object(o) => {
            v.push((F_OBJECT_KIND, Value::Int(o.kind as i32)));
            v.push(m(F_AT_X, o.at[0])?);
            v.push(m(F_AT_Y, o.at[1])?);
            v.push(m(F_AT_Z, o.at[2])?);
            v.push((F_TURN, Value::Int(o.turn.round() as i32)));
            if let Some(record) = &o.record {
                v.push((F_RECORD, Value::Text(record.clone())));
            }
            if !o.skins.is_empty() {
                let words: Vec<String> = o.skins.iter().map(|[k, p]| format!("{k}:{p}")).collect();
                v.push((F_SKINS, Value::Text(words.join(" "))));
            }
            if !o.pictures.is_empty() {
                let words: Vec<String> = o.pictures.iter().map(u32::to_string).collect();
                v.push((F_PICTURES, Value::Text(words.join(" "))));
            }
        }
        Entry::Sculpt(s) => {
            let fields = s.data.len().div_ceil(usize::from(SCULPT_FIELD_CHARS));
            if fields > MOST_SCULPT_FIELDS {
                return Err("the text of a sculpt entry is longer than its fields".to_owned());
            }
            // The text is base64 (ASCII): cut anywhere.
            for (tag, part) in F_CORNERS
                .iter()
                .zip(s.data.as_bytes().chunks(usize::from(SCULPT_FIELD_CHARS)))
            {
                v.push((
                    *tag,
                    Value::Text(String::from_utf8_lossy(part).into_owned()),
                ));
            }
        }
        Entry::Lay(l) => {
            v.push((F_RECORD, Value::Text(l.record.clone())));
            if l.texture != 0 {
                v.push((
                    F_TEXTURE_KIND,
                    Value::Int(i32::try_from(l.texture).map_err(|_| "the texture's kind")?),
                ));
            }
            if l.over != 0 {
                v.push((
                    F_OVER_KIND,
                    Value::Int(i32::try_from(l.over).map_err(|_| "the texture's kind")?),
                ));
            }
            if l.corner.len() > MOST_QUAD_CORNERS {
                return Err("a face laid has three or four corners".to_owned());
            }
            for (tag, c) in F_CORNERS.iter().zip(&l.corner) {
                v.push((*tag, Value::Text(format!("{} {} {}", c[0], c[1], c[2]))));
            }
        }
    }
    Ok(v)
}

/// The payload of an entry, checked against its kind.
pub fn encode(doc: &DocEntry) -> Result<(u16, Vec<u8>), String> {
    let id = kind_id(&doc.entry);
    let bytes = encode_payload(&values_of(doc)?).map_err(|e| format!("{e:?}"))?;
    let kind = kind_of(id).ok_or("a kind that is not there")?;
    decode_payload(kind, &bytes).map_err(|e| format!("an entry of {} {e}", kind.name))?;
    Ok((id, bytes))
}

fn get(values: &[(u16, Value)], tag: u16) -> Option<&Value> {
    values.iter().find(|(t, _)| *t == tag).map(|(_, v)| v)
}

fn text_of<'a>(values: &'a [(u16, Value)], tag: u16, what: &str) -> Result<&'a str, String> {
    match get(values, tag) {
        Some(Value::Text(t)) => Ok(t),
        _ => Err(format!("{what} is missing")),
    }
}

fn int_of(values: &[(u16, Value)], tag: u16, what: &str) -> Result<i32, String> {
    match get(values, tag) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(format!("{what} is missing")),
    }
}

fn len_of(values: &[(u16, Value)], tag: u16, what: &str) -> Result<f64, String> {
    opt_len(values, tag).ok_or_else(|| format!("{what} is missing"))
}

fn opt_len(values: &[(u16, Value)], tag: u16) -> Option<f64> {
    match get(values, tag) {
        Some(Value::Milli(n)) => Some(metres_of(*n)),
        _ => None,
    }
}

fn choice_of(values: &[(u16, Value)], tag: u16) -> Option<u8> {
    match get(values, tag) {
        Some(Value::Choice(n)) => Some(*n),
        _ => None,
    }
}

fn side_of(values: &[(u16, Value)]) -> Result<SideText, String> {
    match choice_of(values, F_SIDE) {
        Some(0) => Ok(SideText::Left),
        Some(1) => Ok(SideText::Right),
        _ => Err("the side is missing".to_owned()),
    }
}

/// The entry a payload of kind `id` holds. Refused: a payload that is not the kind's, a name or a
/// list of corners that does not read.
pub fn decode(id: u16, payload: &[u8]) -> Result<DocEntry, String> {
    let kind = kind_of(id).ok_or_else(|| format!("no kind {id}"))?;
    let values =
        decode_payload(kind, payload).map_err(|e| format!("an entry of {} {e}", kind.name))?;
    from_values(id, &values)
}

/// The entry that values of kind `id`'s fields make.
pub fn from_values(id: u16, v: &[(u16, Value)]) -> Result<DocEntry, String> {
    let join = stage_in(v, F_JOIN, F_JOIN_ID, "the join")?;
    let has_to = get(v, F_JOIN_TO).is_some() || get(v, F_JOIN_TO_ID).is_some();
    let to = match (has_to, choice_of(v, F_JOIN_ENDS)) {
        (false, None) => None,
        (true, Some(ends)) => Some(JoinTo {
            stage: stage_in(v, F_JOIN_TO, F_JOIN_TO_ID, "the join's second stage")?,
            ends: *ALL_ENDS.get(usize::from(ends)).ok_or("the join's ends")?,
        }),
        _ => {
            return Err(
                "a join is named by both its second stage and its ends, or by neither".into(),
            );
        }
    };
    let stage = |v: &[(u16, Value)]| stage_in(v, F_STAGE, F_STAGE_ID, "the stage");
    let entry = match id {
        KIND_HIDE => Entry::Hide(parse_face(text_of(v, F_FACE, "the face")?)?),
        KIND_HIDE_FACES => {
            let (faces, runs) = faces_of(v)?;
            let entry = HideFacesText { faces, runs };
            entry.edit()?;
            Entry::HideFaces(entry)
        }
        KIND_SPLIT => {
            let (faces, runs) = faces_of(v)?;
            let entry = SplitText { faces, runs };
            entry.edit()?;
            Entry::Split(entry)
        }
        KIND_CUT => {
            let (faces, runs) = faces_of(v)?;
            let across = |tag, what| int_of(v, tag, what).map(|n| f64::from(n) / ACROSS_UNIT);
            let entry = CutText {
                faces,
                runs,
                at: [
                    len_of(v, F_AT_X, "the cut's place x")?,
                    len_of(v, F_AT_Y, "the cut's place height")?,
                    len_of(v, F_AT_Z, "the cut's place z")?,
                ],
                across: [
                    across(F_ACROSS_X, "the cut's direction x")?,
                    across(F_ACROSS_Y, "the cut's direction up")?,
                    across(F_ACROSS_Z, "the cut's direction z")?,
                ],
                exact_look: matches!(get(v, F_EXACT_LOOK), Some(Value::Bool(true))),
            };
            entry.edit()?;
            Entry::Cut(entry)
        }
        KIND_MOVE_CORNERS => {
            let (corners, runs) = corners_of(v)?;
            let entry = MoveCornersText {
                corners,
                runs,
                by: [
                    len_of(v, F_DX, "the move in x")?,
                    len_of(v, F_DY, "the move up")?,
                    len_of(v, F_DZ, "the move in z")?,
                ],
            };
            entry.edit()?;
            Entry::MoveCorners(entry)
        }
        KIND_CORNER => Entry::Corner(CornerText {
            face: parse_face(text_of(v, F_FACE, "the face")?)?,
            corner: usize::try_from(int_of(v, F_CORNER, "the corner")?)
                .map_err(|_| "the corner")?,
            by: [
                len_of(v, F_DX, "the move in x")?,
                len_of(v, F_DY, "the move up")?,
                len_of(v, F_DZ, "the move in z")?,
            ],
            turn: match get(v, F_TURN) {
                Some(Value::Int(n)) => Some(f64::from(*n)),
                _ => None,
            },
        }),
        KIND_STANCE => {
            let entry = StanceText {
                face: parse_face(text_of(v, F_FACE, "the object")?)?,
                turn: f64::from(int_of(v, F_TURN, "the turn")?),
                lean: f64::from(int_of(v, F_LEAN, "the lean")?),
                heading: f64::from(int_of(v, F_LEAN_HEADING, "the lean's heading")?),
                size: u8::try_from(int_of(v, F_SIZE, "the size")?).map_err(|_| "the size")?,
            };
            entry.edit()?;
            Entry::Stance(entry)
        }
        KIND_QUAD => {
            let corner = corner_texts(v, MOST_QUAD_CORNERS)
                .into_iter()
                .map(anchor_of)
                .collect::<Result<Vec<_>, _>>()?;
            if !(3..=4).contains(&corner.len()) {
                return Err("a face laid has three or four corners".to_owned());
            }
            Entry::Quad(QuadText {
                like: parse_face(text_of(v, F_LIKE, "the face it looks like")?)?,
                flip: matches!(get(v, F_FLIP), Some(Value::Bool(true))),
                shape: match get(v, F_SHAPE) {
                    Some(Value::Int(n)) => Some(u8::try_from(*n).map_err(|_| "the shape")?),
                    _ => None,
                },
                corner,
            })
        }
        KIND_TEXTURE => Entry::Texture(TextureText {
            face: parse_face(text_of(v, F_FACE, "the face")?)?,
            from: parse_face(text_of(v, F_FROM_FACE, "the face it takes the picture of")?)?,
        }),
        KIND_MERGE => {
            let corners = corner_texts(v, MOST_MERGED)
                .into_iter()
                .map(merged_of)
                .collect::<Result<Vec<_>, _>>()?;
            if !(2..=MOST_MERGED).contains(&corners.len()) {
                return Err(format!("a merge joins 2 to {MOST_MERGED} corners"));
            }
            Entry::Merge(MergeText {
                corners,
                place: match choice_of(v, F_PLACE) {
                    Some(0) => MergeAt::Middle,
                    Some(1) => MergeAt::First,
                    Some(2) => MergeAt::Last,
                    _ => return Err("where the corners meet is missing".to_owned()),
                },
            })
        }
        KIND_CORNER_LIGHT | KIND_CORNER_OPACITY | KIND_CORNER_LAMP => {
            let (corners, runs) = corners_of(v)?;
            let number = |tag| match get(v, tag) {
                Some(Value::Int(n)) => Some(*n),
                _ => None,
            };
            let entry = CornerLightText {
                corners,
                runs,
                to: number(F_CORNER_TO)
                    .map(|n| u8::try_from(n).map_err(|_| "the light is 0 to 255"))
                    .transpose()?,
                step: number(F_CORNER_STEP)
                    .map(|n| i16::try_from(n).map_err(|_| "the step is -255 to 255"))
                    .transpose()?,
            };
            if id == KIND_CORNER_OPACITY {
                entry.opacity_edit()?;
                Entry::CornerOpacity(entry)
            } else if id == KIND_CORNER_LAMP {
                entry.lamp_edit()?;
                Entry::CornerLamp(entry)
            } else {
                entry.edit()?;
                Entry::CornerLight(entry)
            }
        }
        KIND_FACES_TEXTURE => {
            let (faces, runs) = faces_of(v)?;
            let entry = FacesTextureText {
                faces,
                runs,
                texture: u32::try_from(int_of(v, F_TEXTURE_KIND, "the texture's kind")?)
                    .map_err(|_| "the texture's kind")?,
                first_only: matches!(get(v, F_FIRST_ONLY), Some(Value::Bool(true))),
                order: order_of(v, F_ORDER)?,
                second_order: order_of(v, F_ORDER_OVER)?,
                record: record_text_of(v)?,
            };
            entry.edit()?;
            Entry::FacesTexture(entry)
        }
        KIND_FACES_OVER => {
            let (faces, runs) = faces_of(v)?;
            let entry = FacesOverText {
                faces,
                runs,
                texture: match get(v, F_TEXTURE_KIND) {
                    Some(Value::Int(n)) => {
                        Some(u32::try_from(*n).map_err(|_| "the texture's kind")?)
                    }
                    _ => None,
                },
            };
            entry.edit()?;
            Entry::FacesOver(entry)
        }
        KIND_FACES_LOOK => {
            let (faces, runs) = faces_of(v)?;
            let byte = |tag, what: &str| {
                u8::try_from(int_of(v, tag, what)?).map_err(|_| format!("{what} is 0 to 255"))
            };
            let kind = |tag, what: &str| {
                u32::try_from(int_of(v, tag, what)?).map_err(|_| format!("{what} is no kind"))
            };
            let mut opacity = [0u8; 4];
            for (k, &tag) in F_OPACITY.iter().enumerate() {
                opacity[k] = byte(tag, "an opacity")?;
            }
            let entry = FacesLookText {
                faces,
                runs,
                look: FaceLook {
                    type_byte: byte(F_TYPE_BYTE, "the type byte")?,
                    texture: kind(F_TEXTURE_KIND, "the texture's kind")?,
                    over_type_byte: byte(F_OVER_TYPE_BYTE, "the picture over's type byte")?,
                    over_texture: kind(F_OVER_TEXTURE, "the picture over's kind")?,
                    switches: u16::try_from(int_of(v, F_SWITCHES, "the switches")?)
                        .map_err(|_| "the switches are 0 to 65535")?,
                    opacity,
                },
            };
            entry.edit()?;
            Entry::FacesLook(entry)
        }
        KIND_FACES_SWITCHES => {
            let bits = |tag| match get(v, tag) {
                Some(Value::Int(n)) => {
                    u16::try_from(*n).map_err(|_| "the switch bits are 0 to 65535")
                }
                _ => Ok(0),
            };
            let (faces, runs) = faces_of(v)?;
            let entry = FacesSwitchesText {
                faces,
                runs,
                set: bits(F_SWITCHES_SET)?,
                clear: bits(F_SWITCHES_CLEAR)?,
            };
            entry.edit()?;
            Entry::FacesSwitches(entry)
        }
        KIND_RUN => Entry::Run(RunText {
            stage: stage(v)?,
            side: side_of(v)?,
            from: len_of(v, F_FROM, "from")?,
            to: len_of(v, F_TO, "to")?,
            height: opt_len(v, F_HEIGHT),
            distance: opt_len(v, F_DISTANCE),
            picture: match get(v, F_PICTURE) {
                Some(Value::Text(t)) => Some(match t.parse::<u8>() {
                    Ok(n) => PictureText::Texture(n),
                    Err(_) => PictureText::Named(t.clone()),
                }),
                _ => None,
            },
        }),
        KIND_GROUND => Entry::Ground(GroundText {
            stage: stage(v)?,
            side: side_of(v)?,
            from: len_of(v, F_FROM, "from")?,
            to: len_of(v, F_TO, "to")?,
            widen: len_of(v, F_WIDEN, "widen")?,
            lower: len_of(v, F_LOWER, "lower")?,
        }),
        KIND_TREE_WALL => Entry::TreeWall(TreeWallText {
            stage: stage(v)?,
            side: side_of(v)?,
            from: len_of(v, F_FROM, "from")?,
            to: len_of(v, F_TO, "to")?,
            action: match choice_of(v, F_ACTION) {
                Some(0) => "move",
                Some(1) => "drop",
                _ => return Err("the action is missing".to_owned()),
            }
            .to_owned(),
            part: choice_of(v, F_PART).map(|p| {
                match p {
                    0 => "wall",
                    1 => "backdrop",
                    _ => "both",
                }
                .to_owned()
            }),
            distance: opt_len(v, F_DISTANCE),
        }),
        KIND_LIGHT => Entry::Light(LightText {
            stage: stage(v)?,
            side: side_of(v)?,
            from: len_of(v, F_FROM, "from")?,
            to: len_of(v, F_TO, "to")?,
            value: u8::try_from(int_of(v, F_VALUE, "the light")?).map_err(|_| "the light")?,
        }),
        KIND_OBJECT => {
            let skins = match get(v, F_SKINS) {
                Some(Value::Text(t)) => t
                    .split_whitespace()
                    .map(|word| {
                        let (k, p) = word
                            .split_once(':')
                            .ok_or_else(|| format!("a picture `{word}` is not kind:picture"))?;
                        Ok([
                            k.parse()
                                .map_err(|_| format!("`{k}` is not a texture kind"))?,
                            p.parse().map_err(|_| format!("`{p}` is not a picture"))?,
                        ])
                    })
                    .collect::<Result<Vec<_>, String>>()?,
                _ => Vec::new(),
            };
            let object = ObjectText {
                kind: u32::try_from(int_of(v, F_OBJECT_KIND, "the object kind")?)
                    .map_err(|_| "the object kind")?,
                at: [
                    len_of(v, F_AT_X, "the place x")?,
                    len_of(v, F_AT_Y, "the place height")?,
                    len_of(v, F_AT_Z, "the place z")?,
                ],
                turn: match get(v, F_TURN) {
                    Some(Value::Int(n)) => f64::from(*n),
                    _ => 0.0,
                },
                record: match get(v, F_RECORD) {
                    Some(Value::Text(t)) if !t.is_empty() => Some(t.clone()),
                    _ => None,
                },
                skins,
                pictures: match get(v, F_PICTURES) {
                    Some(Value::Text(t)) => t
                        .split_whitespace()
                        .map(|w| w.parse().map_err(|_| format!("`{w}` is not a picture")))
                        .collect::<Result<Vec<u32>, String>>()?,
                    _ => Vec::new(),
                },
            };
            object.check()?;
            Entry::Object(object)
        }
        KIND_LAY => {
            let corner = corner_texts(v, MOST_QUAD_CORNERS)
                .into_iter()
                .map(|text| {
                    let mut w = Words::new(text);
                    let at = [w.float("x")?, w.float("y")?, w.float("z")?];
                    w.done()?;
                    Ok(at)
                })
                .collect::<Result<Vec<_>, String>>()?;
            let kind_of_picture = |tag: u16| match get(v, tag) {
                Some(Value::Int(n)) => u32::try_from(*n).map_err(|_| "a texture's kind"),
                _ => Ok(0),
            };
            let lay = LayText {
                corner,
                record: text_of(v, F_RECORD, "the record")?.to_owned(),
                texture: kind_of_picture(F_TEXTURE_KIND)?,
                over: kind_of_picture(F_OVER_KIND)?,
            };
            lay.edit()?;
            Entry::Lay(lay)
        }
        KIND_TEXTURE_ADD => {
            let entry = TextureAddText {
                texture: u32::try_from(int_of(v, F_TEXTURE_KIND, "the texture's kind")?)
                    .map_err(|_| "the texture's kind")?,
                record: record_text_of(v)?,
            };
            entry.edit()?;
            Entry::TextureAdd(entry)
        }
        KIND_SCULPT => {
            let data: String = corner_texts(v, MOST_SCULPT_FIELDS).concat();
            let sculpt = SculptText { data };
            sculpt.edit()?;
            Entry::Sculpt(sculpt)
        }
        other => return Err(format!("no kind {other}")),
    };
    Ok(DocEntry { join, to, entry })
}

// ---- the document's text -------------------------------------------------------------------------

/// The entries of a document's text (the game's: `[[entry]]` tables with a `kind` and the kind's
/// fields by their keys). Refused: text that is not one, an entry the kinds do not take.
pub fn parse_document(text: &str) -> Result<Vec<DocEntry>, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| format!("the document: {e}"))?;
    let Some(entries) = table.get("entry") else {
        return Ok(Vec::new());
    };
    let entries = entries
        .as_array()
        .ok_or("the document's `entry` is not a list")?;
    let mut out = Vec::new();
    for (n, entry) in entries.iter().enumerate() {
        let here = |why: String| format!("entry {}: {why}", n + 1);
        let entry = entry
            .as_table()
            .ok_or_else(|| here("is not a table".into()))?;
        let id = entry
            .get("kind")
            .and_then(toml::Value::as_integer)
            .and_then(|k| u16::try_from(k).ok())
            .ok_or_else(|| here("has no kind".into()))?;
        let kind = kind_of(id).ok_or_else(|| here(format!("is of kind {id}, which is none")))?;
        let mut values = Values::new();
        for f in &kind.fields {
            let Some(value) = entry.get(&f.key) else {
                continue;
            };
            values.push((f.tag, value_of(f, value).map_err(&here)?));
        }
        if let Some(extra) = entry
            .keys()
            .find(|k| *k != "kind" && !kind.fields.iter().any(|f| &f.key == *k))
        {
            return Err(here(format!("has `{extra}`, which {} has not", kind.name)));
        }
        let bytes = encode_payload(&values).map_err(|e| here(format!("{e:?}")))?;
        out.push(decode(id, &bytes).map_err(&here)?);
    }
    Ok(out)
}

fn value_of(field: &Field, v: &toml::Value) -> Result<Value, String> {
    let what = format!("the field {}", field.key);
    let int = |v: &toml::Value| {
        v.as_integer()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| format!("{what} is not a whole number that fits"))
    };
    Ok(match &field.ty {
        FieldType::Metres { .. } => Value::Milli(int(v)?),
        FieldType::Int { .. } | FieldType::Model => Value::Int(int(v)?),
        FieldType::Bool => Value::Bool(
            v.as_bool()
                .ok_or_else(|| format!("{what} is not true or false"))?,
        ),
        FieldType::Text { .. } | FieldType::Pictures => Value::Text(
            v.as_str()
                .ok_or_else(|| format!("{what} is not text"))?
                .to_owned(),
        ),
        FieldType::Enum { options } => {
            let name = v
                .as_str()
                .ok_or_else(|| format!("{what} is not an option's name"))?;
            Value::Choice(
                options
                    .iter()
                    .position(|o| o == name)
                    .and_then(|n| u8::try_from(n).ok())
                    .ok_or_else(|| format!("{what} is `{name}`, which is not an option"))?,
            )
        }
        // A face, a corner, a place, and any type a later game adds.
        _ => {
            return Err(format!("{what} is of a type this mode does not use"));
        }
    })
}

// ---- joins files and targets ---------------------------------------------------------------------

/// The joins' entries as a joins file's tables: the entries of the joins (by first stage `a`, the
/// second stage `a + 1`) that `keep` says yes to, in the entries' order: a `[[join]]` for each run
/// of entries of one join.
pub fn joins_text(
    entries: &[DocEntry],
    places: &[u32],
    backward: bool,
    keep: impl Fn(u16) -> bool,
) -> String {
    let numbers: Vec<u32> = (0..entries.len() as u32).collect();
    joins_text_numbered(entries, &numbers, places, backward, keep).text
}

/// A joins file's tables made from a document's entries, and which entry each table is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NumberedText {
    pub text: String,
    /// For each entry written: the line its table begins at (from 1) and the entry's number, in the
    /// order of the lines.
    pub lines: Vec<(usize, u32)>,
}

impl NumberedText {
    /// The number of the entry whose table holds `line`.
    pub fn entry_at(&self, line: usize) -> Option<u32> {
        self.lines
            .iter()
            .rev()
            .find(|&&(start, _)| start <= line)
            .map(|&(_, number)| number)
    }
}

/// The second stage of the join that starts at stage `join` in a course of the stages `places` (the
/// numbers the documents name stages by: the stage after its first place); a stage that is last,
/// or not in the course, takes the next number, which no join of the course has.
fn join_end(places: &[u32], join: u32) -> u32 {
    places
        .iter()
        .position(|&p| p == join)
        .and_then(|at| places.get(at + 1))
        .copied()
        .unwrap_or(join + 1)
}

/// `joins_text`, the entries numbered (`numbers[n]` is entry `n`'s number).
pub fn joins_text_numbered(
    entries: &[DocEntry],
    numbers: &[u32],
    places: &[u32],
    backward: bool,
    keep: impl Fn(u16) -> bool,
) -> NumberedText {
    let mut joins: Vec<JoinEntries> = Vec::new();
    let mut written: Vec<u32> = Vec::new();
    for (e, &number) in entries
        .iter()
        .zip(numbers)
        .filter(|(e, _)| keep(kind_id(&e.entry)))
    {
        // The join the entry is of: named in full, or the one after its first stage that the
        // document's way makes.
        let (stages, ends) = match e.to {
            Some(to) => ([e.join, to.stage], Some(to.ends)),
            None => ([e.join, join_end(places, e.join)], None),
        };
        // The tables keep the entries' order, which is the order they are applied in: a join's
        // table is begun again each time the entries come back to it.
        match joins
            .last_mut()
            .filter(|j| j.stages == stages && j.ends == ends)
        {
            Some(last) => last.entries.push(e.entry.clone()),
            None => joins.push(JoinEntries {
                stages,
                backward,
                ends,
                entries: vec![e.entry.clone()],
            }),
        }
        written.push(number);
    }
    let (text, starts) = crate::join_doc::tables_numbered(joins.iter());
    let lines = starts.into_iter().zip(written).collect();
    NumberedText { text, lines }
}

/// The six rallies of the game's own stages, by the decade of their stages' numbers: the connected
/// rally's documents are named for them. A rally of the rally files is not found here; its targets
/// come from the files (`rc2k_core::mods::drive_documents`).
const LEGACY_RALLIES: [(u32, &str); 6] = [
    (2, "manx"),
    (3, "scotland"),
    (4, "wales"),
    (5, "ireland"),
    (6, "kielder"),
    (7, "jimclark"),
];

/// The stages of a rally of the old joins file, as the file numbers them.
const LEGACY_STAGES: usize = 6;

/// The stages and the way of a target of the old joins file (`wales_fwd`).
pub fn legacy_stages_of(target: &str) -> Result<(Vec<u32>, Direction), String> {
    let (name, way) = target
        .rsplit_once('_')
        .ok_or_else(|| format!("`{target}` is not a rally and a way"))?;
    let direction = match way {
        "fwd" => Direction::Forward,
        "back" => Direction::Backward,
        _ => return Err(format!("`{target}` does not end in _fwd or _back")),
    };
    let (rally, _) = LEGACY_RALLIES
        .iter()
        .find(|(_, n)| *n == name)
        .ok_or_else(|| format!("`{name}` is not a rally of the old joins file"))?;
    Ok((
        (1..=LEGACY_STAGES as u32).map(|n| rally * 10 + n).collect(),
        direction,
    ))
}

/// The target a build of the game's own stages that is told no document reads: the one of the old
/// joins file whose rally the stages are, driven one way (`wales_fwd`). A replay made before the
/// rally files named the documents has no document, and builds with this one.
pub fn legacy_target_of(places: &[u32], direction: Direction) -> Option<String> {
    let first = *places.first()?;
    let (rally, name) = LEGACY_RALLIES.iter().find(|(r, _)| *r == first / 10)?;
    let expected: Vec<u32> = (1..=LEGACY_STAGES as u32).map(|n| rally * 10 + n).collect();
    (places == expected).then(|| {
        format!(
            "{name}_{}",
            match direction {
                Direction::Forward => "fwd",
                Direction::Backward => "back",
            }
        )
    })
}

/// The targets of the old joins file, in its order.
pub fn legacy_targets() -> Vec<String> {
    LEGACY_RALLIES
        .iter()
        .flat_map(|(_, name)| [format!("{name}_fwd"), format!("{name}_back")])
        .collect()
}

/// The document's text for entries (the game's format), for a tool or a test that writes one.
pub fn document_text(entries: &[DocEntry]) -> Result<String, String> {
    use std::fmt::Write;
    let mut out = format!(
        "# The entries of the document {DOCUMENT:?} of the mode {MODE}.\nformat = 1\nmode = {}\ndocument = {}\n",
        toml::Value::String(MODE.to_owned()),
        toml::Value::String(DOCUMENT.to_owned())
    );
    for e in entries {
        let id = kind_id(&e.entry);
        let kind = kind_of(id).ok_or("no such kind")?;
        let _ = write!(out, "\n[[entry]]\nkind = {:<5} # {}\n", id, kind.name);
        for (tag, value) in values_of(e)? {
            let field = kind.field(tag).ok_or("a field that is not there")?;
            let shown = match (&field.ty, &value) {
                (_, Value::Milli(n) | Value::Int(n)) => n.to_string(),
                (_, Value::Bool(b)) => b.to_string(),
                (_, Value::Text(t)) => toml::Value::String(t.clone()).to_string(),
                (FieldType::Enum { options }, Value::Choice(n)) => toml::Value::String(
                    options
                        .get(usize::from(*n))
                        .ok_or("an option that is not there")?
                        .clone(),
                )
                .to_string(),
                _ => return Err("a value of a type this mode does not use".to_owned()),
            };
            let _ = writeln!(out, "{} = {shown}", field.key);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn corner_lights_group_by_value_in_twelves() {
        let corners: Vec<(usize, usize, u8)> = (0..20)
            .flat_map(|f| [(f, 0, 255), (f, 1, 255), (f, 2, 55), (f, 3, 55)])
            .collect();
        let groups = corner_light_groups(&corners);
        let sizes: Vec<(u8, usize)> = groups.iter().map(|g| (g.0, g.1.len())).collect();
        assert_eq!(
            sizes,
            [
                (255, 12),
                (255, 12),
                (255, 12),
                (255, 4),
                (55, 12),
                (55, 12),
                (55, 12),
                (55, 4)
            ]
        );
        // Each corner is in one group once.
        let all: usize = groups.iter().map(|g| g.1.len()).sum();
        assert_eq!(all, 80);
        assert!(corner_light_groups(&[]).is_empty());
    }

    use super::*;
    use crate::join_edit::OBJECT_KIND;

    fn stage_face(stage: u32, face: u32, kind: u16) -> FaceRef {
        FaceRef {
            stage: Some(stage),
            face: Some(face),
            kind,
            ..FaceRef::default()
        }
    }

    fn made_face(at: f64, side: Side, out: f64, up: f64, kind: u16) -> FaceRef {
        FaceRef {
            at: Some(at),
            side: Some(side),
            out: Some(out),
            up: Some(up),
            kind,
            ..FaceRef::default()
        }
    }

    fn all() -> Vec<DocEntry> {
        let a = stage_face(41, 1234, 3);
        let b = made_face(12.5, Side::Left, 5.25, 1.2, 7);
        let e = |entry| DocEntry {
            join: 41,
            to: None,
            entry,
        };
        vec![
            e(Entry::Hide(a.clone())),
            e(Entry::Corner(CornerText {
                face: b.clone(),
                corner: 2,
                by: [0.5, -1.25, 0.0],
                turn: None,
            })),
            e(Entry::Quad(QuadText {
                like: a.clone(),
                flip: true,
                shape: Some(4),
                corner: vec![
                    AnchorText {
                        face: a.clone(),
                        corner: 0,
                        by: [0.0, 0.5, 0.0],
                    },
                    AnchorText {
                        face: b.clone(),
                        corner: 1,
                        by: [0.0, 0.0, 0.0],
                    },
                    AnchorText {
                        face: b.clone(),
                        corner: 3,
                        by: [1.0, 0.0, 0.0],
                    },
                ],
            })),
            e(Entry::Texture(TextureText {
                face: b.clone(),
                from: a.clone(),
            })),
            e(Entry::Merge(MergeText {
                corners: vec![
                    CornerRefText {
                        face: a.clone(),
                        corner: 1,
                        place: None,
                    },
                    CornerRefText {
                        face: b.clone(),
                        corner: 0,
                        place: Some([-3149.694, 268.916, 1116.723]),
                    },
                    CornerRefText {
                        face: stage_face(42, 9, 1),
                        corner: 2,
                        place: None,
                    },
                ],
                place: MergeAt::Last,
            })),
            e(Entry::CornerLight(CornerLightText {
                corners: vec![
                    CornerRefText {
                        face: a.clone(),
                        corner: 2,
                        place: None,
                    },
                    CornerRefText {
                        face: b.clone(),
                        corner: 1,
                        place: None,
                    },
                ],
                to: None,
                step: Some(-40),
                runs: Vec::new(),
            })),
            e(Entry::CornerLight(CornerLightText {
                corners: vec![CornerRefText {
                    face: a.clone(),
                    corner: 0,
                    place: None,
                }],
                to: Some(90),
                step: None,
                runs: Vec::new(),
            })),
            e(Entry::FacesTexture(FacesTextureText {
                faces: vec![a.clone(), b.clone()],
                texture: 32193,
                first_only: false,
                order: None,
                second_order: None,
                record: None,
                runs: Vec::new(),
            })),
            e(Entry::FacesTexture(FacesTextureText {
                faces: vec![a.clone()],
                texture: 32194,
                first_only: true,
                order: None,
                second_order: None,
                record: None,
                runs: Vec::new(),
            })),
            e(Entry::FacesSwitches(FacesSwitchesText {
                faces: vec![b.clone()],
                set: 0xC00,
                clear: 0x80,
                runs: Vec::new(),
            })),
            e(Entry::FacesOver(FacesOverText {
                faces: vec![a.clone(), b.clone()],
                texture: Some(32193),
                runs: Vec::new(),
            })),
            e(Entry::FacesOver(FacesOverText {
                faces: vec![b.clone()],
                texture: None,
                runs: Vec::new(),
            })),
            e(Entry::FacesLook(FacesLookText {
                faces: vec![a.clone(), b.clone()],
                runs: Vec::new(),
                look: FaceLook {
                    type_byte: 0x0B,
                    texture: 0,
                    over_type_byte: 3,
                    over_texture: 0x2E00,
                    switches: 0xC2,
                    opacity: [0, 0, 153, 153],
                },
            })),
            e(Entry::CornerOpacity(CornerLightText {
                corners: vec![CornerRefText {
                    face: a.clone(),
                    corner: 2,
                    place: None,
                }],
                to: Some(120),
                step: None,
                runs: Vec::new(),
            })),
            e(Entry::CornerLamp(CornerLightText {
                corners: vec![CornerRefText {
                    face: a.clone(),
                    corner: 1,
                    place: None,
                }],
                to: Some(150),
                step: None,
                runs: Vec::new(),
            })),
            e(Entry::Corner(CornerText {
                face: FaceRef {
                    centre: Some([100.5, 3.0, -20.25]),
                    kind: OBJECT_KIND,
                    ..FaceRef::default()
                },
                corner: 0,
                by: [1.0, 0.0, -2.5],
                turn: Some(90.0),
            })),
            e(Entry::Stance(StanceText {
                face: FaceRef {
                    centre: Some([100.5, 3.0, -20.25]),
                    kind: OBJECT_KIND,
                    ..FaceRef::default()
                },
                turn: 45.0,
                lean: 30.0,
                heading: 90.0,
                size: 24,
            })),
            e(Entry::Hide(FaceRef {
                centre: Some([100.5, 3.0, -20.25]),
                kind: OBJECT_KIND,
                ..FaceRef::default()
            })),
            e(Entry::Lay(LayText {
                corner: vec![
                    [0.0, 1.0, 2.0],
                    [3.0, 1.0, 2.0],
                    [3.0, 1.0, 5.5],
                    [0.0, 1.0, 5.5],
                ],
                record: "00".repeat(64),
                texture: 32193,
                over: 6976,
            })),
            e(Entry::Lay(LayText {
                corner: vec![[0.0, 1.0, 2.0], [3.0, 1.0, 2.0], [3.0, 1.0, 5.5]],
                record: format!("03{}", "ff".repeat(63)),
                texture: 0,
                over: 0,
            })),
            e(Entry::Run(RunText {
                stage: 41,
                side: SideText::Right,
                from: 12.0,
                to: 40.5,
                height: Some(3.0),
                distance: None,
                picture: Some(PictureText::Texture(9)),
            })),
            e(Entry::Run(RunText {
                stage: 42,
                side: SideText::Left,
                from: 0.0,
                to: 10.0,
                height: None,
                distance: Some(6.0),
                picture: Some(PictureText::Named("wall".into())),
            })),
            e(Entry::Ground(GroundText {
                stage: 41,
                side: SideText::Left,
                from: 10.0,
                to: 60.0,
                widen: 4.0,
                lower: -1.5,
            })),
            e(Entry::TreeWall(TreeWallText {
                stage: 42,
                side: SideText::Right,
                from: 0.0,
                to: 80.0,
                action: "drop".into(),
                part: Some("both".into()),
                distance: None,
            })),
            e(Entry::Light(LightText {
                stage: 41,
                side: SideText::Right,
                from: 0.0,
                to: 40.0,
                value: 90,
            })),
            e(Entry::Object(ObjectText {
                kind: 88,
                at: [120.5, 14.25, -300.0],
                turn: 45.0,
                record: Some("0f".repeat(64)),
                skins: vec![[18, 311], [128, 211]],
                pictures: vec![129],
            })),
            e(Entry::HideFaces(HideFacesText {
                faces: vec![a.clone(), b.clone()],
                runs: many_faces(),
            })),
            e(Entry::HideFaces(HideFacesText {
                faces: Vec::new(),
                runs: many_faces(),
            })),
            e(Entry::Split(SplitText {
                faces: vec![b.clone()],
                runs: many_faces(),
            })),
            e(Entry::Cut(CutText {
                faces: vec![a.clone(), b.clone()],
                runs: many_faces(),
                at: [12.345, -1.5, 300.0],
                across: [0.0, 0.6, 0.8],
                exact_look: true,
            })),
            e(Entry::FacesSwitches(FacesSwitchesText {
                faces: Vec::new(),
                set: 0x80,
                clear: 0,
                runs: many_faces(),
            })),
            e(Entry::CornerLight(CornerLightText {
                corners: vec![CornerRefText {
                    face: a.clone(),
                    corner: 3,
                    place: None,
                }],
                to: None,
                step: Some(16),
                runs: many_corners(),
            })),
            e(Entry::MoveCorners(MoveCornersText {
                corners: vec![CornerRefText {
                    face: b.clone(),
                    corner: 1,
                    place: None,
                }],
                runs: many_corners(),
                by: [0.0, -1.25, 3.0],
            })),
        ]
    }

    /// Runs of 400 faces: a stage's and the builder's.
    fn many_faces() -> Vec<String> {
        let faces: Vec<FaceRef> = (0..200)
            .map(|n| stage_face(42, 900 + n, ANY_KIND))
            .chain((0..200).map(|n| FaceRef {
                centre: Some([-500.25 + 4.0 * f64::from(n), 12.5, 77.0]),
                kind: 9,
                ..FaceRef::default()
            }))
            .collect();
        let runs = face_runs::pack_faces(&faces, usize::from(RUN_CHARS)).unwrap();
        assert!(runs.len() <= MOST_RUNS - 2, "{}", runs.len());
        runs
    }

    /// Runs of every corner of 200 faces.
    fn many_corners() -> Vec<String> {
        let corners: Vec<(FaceRef, usize)> = (0..200)
            .flat_map(|n| (0..4).map(move |k| (stage_face(42, 900 + n, ANY_KIND), k)))
            .collect();
        let runs = face_runs::pack_corners(&corners, usize::from(RUN_CHARS)).unwrap();
        assert!(runs.len() < MOST_RUNS, "{}", runs.len());
        runs
    }

    #[test]
    fn a_few_faces_are_named_on_their_own_and_a_selection_is_a_few_entries_of_runs() {
        let faces = |n: u32| -> Vec<FaceRef> {
            (0..n)
                .map(|i| FaceRef {
                    centre: Some([f64::from(i % 80) * 4.0, 20.5, f64::from(i / 80) * 4.0]),
                    kind: 7,
                    ..FaceRef::default()
                })
                .collect()
        };
        let few = face_lists(faces(12)).unwrap();
        assert_eq!(few.len(), 1);
        assert_eq!((few[0].0.len(), few[0].1.len()), (12, 0));
        // Four thousand faces of the builder's land: a dozen entries or so, each of which the
        // document takes, and every face in one of them.
        let lists = face_lists(faces(4000)).unwrap();
        assert!(lists.len() <= 16, "{}", lists.len());
        let mut held = 0;
        for (named, runs) in lists {
            assert!(named.is_empty());
            held += face_runs::count(&runs);
            let entry = DocEntry {
                join: 41,
                to: None,
                entry: Entry::HideFaces(HideFacesText { faces: named, runs }),
            };
            let (id, payload) = encode(&entry).unwrap();
            assert_eq!(decode(id, &payload).unwrap(), entry);
        }
        assert_eq!(held, 4000);
        // Corners: every corner of the faces, a mask a face.
        let corners = |n: u32| -> Vec<(FaceRef, usize)> {
            faces(n)
                .into_iter()
                .flat_map(|f| (0..4).map(move |k| (f.clone(), k)))
                .collect()
        };
        let few = corner_lists(corners(3)).unwrap();
        assert_eq!((few[0].0.len(), few[0].1.len()), (12, 0));
        let lists = corner_lists(corners(4000)).unwrap();
        assert!(lists.len() <= 20, "{}", lists.len());
        assert_eq!(
            lists.iter().map(|l| face_runs::count(&l.1)).sum::<usize>(),
            4000
        );
    }

    #[test]
    fn an_entry_of_many_faces_is_a_few_fields_and_its_joins_table_holds_the_runs() {
        let hide = DocEntry {
            join: 41,
            to: None,
            entry: Entry::HideFaces(HideFacesText {
                faces: Vec::new(),
                runs: many_faces(),
            }),
        };
        let (id, payload) = encode(&hide).unwrap();
        assert_eq!(id, KIND_HIDE_FACES);
        assert!(payload.len() < 4096, "{}", payload.len());
        // The builder reads the table as the editor wrote it: one entry, 400 faces.
        let text = joins_text(std::slice::from_ref(&hide), &PLACES, false, is_after_build);
        assert!(text.contains("[[join.hide_faces]]\nruns = [\""), "{text}");
        let read = crate::joins::read_entries(&text).unwrap();
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].entries, std::slice::from_ref(&hide.entry));
        let Entry::HideFaces(h) = &hide.entry else {
            unreachable!()
        };
        let Ok(crate::join_edit::Edit::HideFaces(keys)) = h.edit() else {
            panic!("the entry does not read");
        };
        assert_eq!(keys.len(), 400);
        // More names and runs than the fields, and a run longer than a field, are refused.
        let crowded = DocEntry {
            entry: Entry::HideFaces(HideFacesText {
                faces: vec![stage_face(41, 1, 3); MOST_FACES],
                runs: many_faces(),
            }),
            ..hide.clone()
        };
        assert!(encode(&crowded).is_err());
        let long = face_runs::pack_faces(
            &(0..400).map(|n| stage_face(41, n, 3)).collect::<Vec<_>>(),
            1000,
        )
        .unwrap();
        let long = DocEntry {
            entry: Entry::HideFaces(HideFacesText {
                faces: Vec::new(),
                runs: long,
            }),
            ..hide
        };
        assert!(encode(&long).is_err());
    }

    #[test]
    fn every_kind_survives_a_payload_and_the_documents_text() {
        let entries = all();
        for e in &entries {
            let (id, payload) = encode(e).unwrap();
            assert_eq!(&decode(id, &payload).unwrap(), e);
        }
        let text = document_text(&entries).unwrap();
        assert_eq!(parse_document(&text).unwrap(), entries);
    }

    fn merge_of_n(n: usize) -> DocEntry {
        DocEntry {
            join: 41,
            to: None,
            entry: Entry::Merge(MergeText {
                corners: (0..n)
                    .map(|i| CornerRefText {
                        face: stage_face(41 + (i % 2) as u32, 100 + i as u32, 3),
                        corner: i % 4,
                        place: None,
                    })
                    .collect(),
                place: MergeAt::Middle,
            }),
        }
    }

    #[test]
    fn a_merge_holds_two_to_the_most_corners_and_refuses_more() {
        for n in [2, 3, 4, 5, 12] {
            let e = merge_of_n(n);
            let (id, payload) = encode(&e).unwrap();
            assert_eq!(decode(id, &payload).unwrap(), e, "{n} corners");
            let text = document_text(std::slice::from_ref(&e)).unwrap();
            assert_eq!(parse_document(&text).unwrap(), vec![e], "{n} corners");
        }
        const { assert!(MOST_MERGED >= 12) };
        let too_many = merge_of_n(MOST_MERGED + 1);
        assert!(encode(&too_many).unwrap_err().contains("at most"));
    }

    #[test]
    fn a_merge_of_four_or_fewer_keeps_the_first_formats_fields() {
        // The tags the kind wrote when it held four corners at most: documents of that time hold
        // only these, and a merge of four or fewer still writes only these.
        let first_four = [F_CORNERS[0], 25, 26, 27];
        assert_eq!(F_CORNERS[..4], first_four);
        let (_, payload) = encode(&merge_of_n(4)).unwrap();
        let kind = kind_of(KIND_MERGE).unwrap();
        let values = rc2k_program::editor::entry::decode_payload(kind, &payload).unwrap();
        let mut tags: Vec<u16> = values.iter().map(|(t, _)| *t).collect();
        tags.sort_unstable();
        assert_eq!(tags, vec![F_JOIN, 10, F_PLACE, 25, 26, 27]);
    }

    #[test]
    fn every_kinds_and_fields_label_fits_what_the_game_takes() {
        use rc2k_program::limits::MAX_LABEL_CHARS;
        for k in kinds() {
            assert!(k.name.chars().count() <= MAX_LABEL_CHARS, "{}", k.name);
            for f in &k.fields {
                assert!(f.label.chars().count() <= MAX_LABEL_CHARS, "{}", f.label);
            }
        }
    }

    #[test]
    fn the_kinds_are_twenty_five_with_unique_numbers_and_tags() {
        let kinds = kinds();
        assert_eq!(kinds.len(), 25);
        for k in &kinds {
            let mut tags: Vec<u16> = k.fields.iter().map(|f| f.tag).collect();
            tags.sort_unstable();
            tags.dedup();
            assert_eq!(tags.len(), k.fields.len(), "{}", k.name);
            assert_eq!(k.phase == Phase::AfterBuild, is_after_build(k.id));
        }
        let mut ids: Vec<u16> = kinds.iter().map(|k| k.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 25);
    }

    #[test]
    fn a_sculpt_entry_of_the_longest_text_round_trips_through_its_fields() {
        use crate::sculpt_edit::{self, MOST_CHARS, SculptMove, split};
        let moves: Vec<SculptMove> = (0..2000)
            .map(|k| SculptMove {
                key: [1000 + 37 * k, 5000 - 11 * k, -2000 + 53 * (k % 7)],
                dy: 65_536 * (k % 5) - 70_000,
            })
            .collect();
        for run in split(&moves, MOST_CHARS) {
            let doc = DocEntry {
                join: 41,
                to: None,
                entry: Entry::Sculpt(SculptText {
                    data: sculpt_edit::encode(&run),
                }),
            };
            let (id, payload) = encode(&doc).expect("an entry that fits its payload");
            assert_eq!(id, KIND_SCULPT);
            assert!(is_after_build(id));
            assert_eq!(decode(id, &payload).unwrap(), doc);
        }
    }

    #[test]
    fn a_names_text_reads_back_and_a_bad_one_is_refused() {
        let centred = FaceRef {
            centre: Some([100.5, 3.0, -20.25]),
            kind: 4,
            ..FaceRef::default()
        };
        for f in [
            stage_face(3, 4, 5),
            stage_face(3, 4, ANY_KIND),
            made_face(-3.5, Side::Right, 0.0, 12.0, 2),
            centred,
        ] {
            assert_eq!(parse_face(&face_text(&f).unwrap()).unwrap(), f);
        }
        for bad in [
            "",
            "stage 41",
            "stage 41 face x kind 3",
            "at 1 up out 2 up 3 kind 4",
            "at 1 middle out 2 up 3 kind 4",
            "stage 41 face 2 kind 3 extra",
        ] {
            assert!(parse_face(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_document_with_a_stray_key_or_kind_is_refused() {
        let ok = document_text(&all()[..1]).unwrap();
        assert!(parse_document(&ok).is_ok());
        assert!(parse_document(&format!("{ok}extra = 1\n")).is_err());
        assert!(parse_document("[[entry]]\nkind = 99\n").is_err());
        assert!(parse_document("[[entry]]\nkind = 1\njoin = 41\nface = \"nope\"\n").is_err());
        assert!(
            parse_document("[[entry]]\nkind = 1\njoin = 0\nface = \"stage 1 face 2 kind 3\"\n")
                .is_err()
        );
    }

    #[test]
    fn the_old_files_targets_are_twelve_and_name_their_stages_and_way() {
        let targets = legacy_targets();
        assert_eq!(targets.len(), 12);
        assert_eq!(targets[0], "manx_fwd");
        assert_eq!(targets[11], "jimclark_back");
        for t in &targets {
            let (places, direction) = legacy_stages_of(t).unwrap();
            assert_eq!(places.len(), 6);
            assert_eq!(t.ends_with("_back"), direction == Direction::Backward);
        }
        assert_eq!(
            legacy_stages_of("wales_back").unwrap().0,
            [41, 42, 43, 44, 45, 46]
        );
        assert!(legacy_stages_of("narnia_fwd").is_err());
        for t in &targets {
            let (places, direction) = legacy_stages_of(t).unwrap();
            assert_eq!(legacy_target_of(&places, direction).as_ref(), Some(t));
        }
        assert_eq!(legacy_target_of(&[41, 42], Direction::Forward), None);
        assert_eq!(legacy_target_of(&[41, 63, 22], Direction::Forward), None);
    }

    /// A join ends at the stage after its first in the course, whatever the numbers are.
    #[test]
    fn a_join_ends_at_the_next_stage_of_the_course() {
        let places = [41, 63, 22, 101];
        assert_eq!(join_end(&places, 41), 63);
        assert_eq!(join_end(&places, 22), 101);
        assert_eq!(join_end(&places, 101), 102);
        assert_eq!(join_end(&places, 7), 8);
    }

    /// The stages of the rally the tests' entries are of.
    const PLACES: [u32; 6] = [41, 42, 43, 44, 45, 46];

    #[test]
    fn the_joins_text_splits_the_phases() {
        let entries = all();
        let after = joins_text(&entries, &PLACES, false, is_after_build);
        assert!(after.contains("[[join.hide]]") && !after.contains("[[join.run]]"));
        let before = joins_text(&entries, &PLACES, false, |k| !is_after_build(k));
        assert!(before.contains("[[join.run]]") && !before.contains("[[join.hide]]"));
        assert!(joins_text(&entries, &PLACES, true, |_| true).contains("direction = \"backward\""));
    }

    #[test]
    fn a_line_of_the_text_is_the_entry_whose_table_holds_it() {
        let entries = all();
        // The numbers are not the order: the entries are numbered as a document would.
        let numbers: Vec<u32> = (0..entries.len() as u32).map(|n| 100 + 7 * n).collect();
        let numbered = joins_text_numbered(&entries, &numbers, &PLACES, false, is_after_build);
        assert!(!numbered.lines.is_empty());
        let lines: Vec<&str> = numbered.text.lines().collect();
        for &(start, number) in &numbered.lines {
            assert!(
                lines[start - 1].starts_with("[[join."),
                "{}",
                lines[start - 1]
            );
            assert!(numbers.contains(&number));
            // Any line of the table, down to the one before the next, is this entry's.
            assert_eq!(numbered.entry_at(start), Some(number));
            assert_eq!(numbered.entry_at(start + 1), Some(number));
        }
        assert_eq!(numbered.entry_at(1), None);
        assert_eq!(
            numbered.text,
            joins_text(&entries, &PLACES, false, is_after_build)
        );
    }

    #[test]
    fn the_tables_keep_the_entries_order_across_joins() {
        let of = |join: u32, face: u32| DocEntry {
            join,
            to: None,
            entry: Entry::Hide(FaceRef {
                stage: Some(join),
                face: Some(face),
                kind: 3,
                ..FaceRef::default()
            }),
        };
        // An entry of join 41 made after one of join 42 stays after it: the builder applies the
        // tables in the order of their lines.
        let entries = [of(41, 1), of(41, 2), of(42, 3), of(41, 4)];
        let numbered = joins_text_numbered(&entries, &[10, 11, 12, 13], &PLACES, false, |_| true);
        assert_eq!(numbered.text.matches("[[join]]").count(), 3);
        let order: Vec<u32> = numbered.lines.iter().map(|&(_, n)| n).collect();
        assert_eq!(order, [10, 11, 12, 13]);
        assert!(numbered.lines.windows(2).all(|w| w[0].0 < w[1].0));
        let faces: Vec<&str> = numbered
            .text
            .lines()
            .filter(|l| l.starts_with("face = "))
            .collect();
        assert_eq!(faces, ["face = 1", "face = 2", "face = 3", "face = 4"]);
    }

    #[test]
    fn a_join_named_in_full_is_kept_in_the_document_and_written_as_a_joins_table_with_its_ends() {
        use crate::course_joins::End;
        let hide = |face: u32| {
            Entry::Hide(FaceRef {
                stage: Some(41),
                face: Some(face),
                kind: 3,
                ..FaceRef::default()
            })
        };
        let entries = vec![
            DocEntry {
                join: 41,
                to: None,
                entry: hide(1),
            },
            DocEntry {
                join: 41,
                to: Some(JoinTo {
                    stage: 42,
                    ends: [End::Start, End::Start],
                }),
                entry: hide(2),
            },
            DocEntry {
                join: 41,
                to: Some(JoinTo {
                    stage: 42,
                    ends: [End::Start, End::Start],
                }),
                entry: hide(3),
            },
        ];
        // The document keeps them, and an entry of the old kind names its join by its first stage.
        let text = document_text(&entries).unwrap();
        assert!(
            text.contains("join_to = 42\njoin_ends = \"start_start\""),
            "{text}"
        );
        assert_eq!(text.matches("join_to").count(), 2);
        assert_eq!(parse_document(&text).unwrap(), entries);
        let (kind, payload) = encode(&entries[1]).unwrap();
        assert_eq!(decode(kind, &payload).unwrap(), entries[1]);
        // The joins file has a table for the old name (the stage after 41 in the course, the
        // document's way) and one for the join named in full, with its ends.
        let joins = joins_text(&entries, &[41, 42, 41, 42], false, |_| true);
        assert_eq!(joins.matches("[[join]]").count(), 2, "{joins}");
        assert!(
            joins.contains("stages = [41, 42]\nends = \"start_start\"\n"),
            "{joins}"
        );
        assert!(!joins.contains("direction"), "{joins}");
        // Only one of the two is given: refused.
        let half = text.replace("join_ends = \"start_start\"\n", "");
        assert!(parse_document(&half).is_err());
    }

    #[test]
    fn a_mod_stage_is_named_by_its_id_in_the_document_whatever_place_the_course_gives_it() {
        use crate::course_joins::End;
        use crate::stage_names::StageNames;
        let entries = |night: u32| {
            vec![
                DocEntry {
                    join: 41,
                    to: Some(JoinTo {
                        stage: night,
                        ends: [End::Finish, End::Start],
                    }),
                    entry: Entry::Hide(stage_face(night + 1000, 7, 3)),
                },
                DocEntry {
                    join: night,
                    to: None,
                    entry: Entry::Hide(stage_face(41, 8, 3)),
                },
            ]
        };
        // `night` is the second place of this course.
        let here = StageNames::of_course(&[None, Some("night")]).unwrap();
        let text = here
            .clone()
            .in_force(|| document_text(&entries(102)))
            .unwrap();
        assert!(text.contains("join_to_id = \"night\""), "{text}");
        assert!(text.contains("join_id = \"night\""), "{text}");
        assert!(text.contains("stage night#1 face 7"), "{text}");
        assert!(!text.contains("102") && !text.contains("1102"), "{text}");
        assert_eq!(
            here.in_force(|| parse_document(&text)).unwrap(),
            entries(102)
        );
        // The rally file is reordered: `night` is the fourth place now; the same document reads as
        // the same stage.
        let later = StageNames::of_course(&[None, None, None, Some("night")]).unwrap();
        assert_eq!(
            later.in_force(|| parse_document(&text)).unwrap(),
            entries(104)
        );
        // A course without that stage refuses the document; so does a reading with no table, and
        // the number of a mod stage in its old place.
        let without = StageNames::of_course(&[None, None]).unwrap();
        let why = without.in_force(|| parse_document(&text)).unwrap_err();
        assert!(why.contains("night"), "{why}");
        assert!(parse_document(&text).is_err());
        let by_number = text.replace("join_id = \"night\"", "join = 102");
        assert!(by_number.contains("join = 102"));
        assert!(
            StageNames::of_course(&[None, Some("night")])
                .unwrap()
                .in_force(|| parse_document(&by_number))
                .is_err(),
            "a mod stage's number is not a name"
        );
        // Both an id and a number for one stage is refused.
        let twice = text.replace("join_id = \"night\"", "join_id = \"night\"\njoin = 41");
        assert!(
            StageNames::of_course(&[None, Some("night")])
                .unwrap()
                .in_force(|| parse_document(&twice))
                .is_err()
        );
    }
}
