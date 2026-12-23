//! Looks of wall lines kept by name (the Lines tool's wall presets): a wall's make (fence, wall,
//! stands, tree wall), the height of each layer and the pictures along it, in as many columns as
//! the pattern has, how each picture lies, the post spacing, the thickness and whether the car
//! meets it.
//!
//! A stage numbers its textures its own way, so a preset names each picture by what it is (`game:`
//! and the picture's texture number: its picture number times 16 and its place on the sheet) and,
//! when the picture lies differently from its kind's own record (another window, a repeat, a
//! mirrored repeat), by the record that says how. Laying a preset in a stage looks for a texture of
//! the stage with that kind and record, and names the ones the stage lacks so that the editor can
//! add them (`find_slot`, `Preset::missing`). The player's own presets are kept in
//! `var/rc2k_wall_presets.toml`:
//!
//! ```toml
//! format = 1
//!
//! [[preset]]
//! name = "Pine wall"
//! make = "tree wall"          # fence, wall, stands or tree wall
//! spacing = 4000              # millimetres
//! thickness = 0
//! stands = "centred"          # centred, left or right
//! solid = true
//! one_sided = true            # a thin wall drawn from one side only, as the game's walls are (default false)
//!
//! [[preset.layer]]
//! height = 3000
//! columns = [{ texture = "game:1234", order = 0 }, { texture = "game:1235" }]
//!
//! [[preset.layer]]
//! height = 3000
//! columns = [{ texture = "game:1250" }, { texture = "game:1251", record = "<256 hex digits>" }]
//! ```

use super::EditError;
use super::lines::{LEAST_SPACING, MOST_HEIGHT, MOST_SPACING, Wall, WallBand};
use super::placement::{RECORD, Record};
use super::texture_sets::TextureId;
use super::thick_wall::Stands;
use super::wall_board::WallBoard;
use super::wall_pattern::{LAYERS, MOST_COLUMNS, ORDERS, Pattern};
use serde::{Deserialize, Serialize};

/// The file's format.
pub const FORMAT: u32 = 1;
/// The most presets of the player's, and bytes of the file.
pub const MOST_PRESETS: usize = 256;
pub const MOST_BYTES: usize = 1 << 20;
/// The most characters of a preset's name.
pub const MOST_NAME: usize = 40;
/// The most a wall's thickness is, in millimetres.
pub const MOST_THICKNESS: i32 = 50_000;

/// What a preset makes, as the panel groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Make {
    #[serde(rename = "fence")]
    Fence,
    #[serde(rename = "wall")]
    Wall,
    #[serde(rename = "stands")]
    Stands,
    #[serde(rename = "tree wall")]
    TreeWall,
}

impl Make {
    pub const ALL: [Make; 4] = [Make::Fence, Make::Wall, Make::Stands, Make::TreeWall];

    pub fn label(self) -> &'static str {
        match self {
            Make::Fence => "Fence",
            Make::Wall => "Wall",
            Make::Stands => "Stands",
            Make::TreeWall => "Tree wall",
        }
    }

    /// The make a wall of these measures is.
    pub fn of(thickness: i32, stands: Stands, layers: usize) -> Self {
        match (thickness > 0, stands, layers > 1) {
            (false, _, false) => Make::Fence,
            (false, _, true) => Make::TreeWall,
            (true, Stands::Centred, _) => Make::Wall,
            (true, _, _) => Make::Stands,
        }
    }
}

/// A picture of a preset: which texture, how it lies in its window and how it is laid on a face.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub texture: TextureId,
    /// The texture's own record when it differs from its kind's in the game's texture info (a
    /// stage's own window or repeat of the picture); `None` for the kind's own.
    pub record: Option<Record>,
    /// How the picture is laid on the face: the order, 0 to 7.
    pub order: u8,
}

impl Picture {
    pub fn game(kind: u32) -> Self {
        Self {
            texture: TextureId::Game(kind),
            record: None,
            order: 0,
        }
    }

    /// The picture a mod adds, by its id (`mod/picture`).
    pub fn added(id: &str) -> Self {
        Self {
            texture: TextureId::Added(id.to_owned()),
            record: None,
            order: 0,
        }
    }

    pub fn with_order(mut self, order: u8) -> Self {
        self.order = order;
        self
    }

    /// The kind of the game's texture table the picture is, when it is one of the game's.
    pub fn kind(&self) -> Option<u32> {
        match self.texture {
            TextureId::Game(kind) => Some(kind),
            _ => None,
        }
    }
}

/// One layer of a wall: how high it is and its pictures in turn along the wall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// The height in millimetres.
    pub height: i32,
    /// The pictures along the wall, one per column.
    pub columns: Vec<Picture>,
}

/// A look of a wall line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub name: String,
    pub make: Make,
    /// The length of a piece between posts, in millimetres.
    pub spacing: i32,
    /// 0 for upright two-sided faces, above 0 a block this thick (millimetres).
    pub thickness: i32,
    pub stands: Stands,
    pub solid: bool,
    /// Whether a thin wall is drawn from one side only, as the game's own walls are (one face
    /// towards the road, nothing behind), not from both. Which side is the wall line's (`Wall::turned`).
    pub one_sided: bool,
    /// The picture of a block's top; `None` is the first layer's.
    pub top: Option<Picture>,
    /// From the ground up.
    pub layers: Vec<Layer>,
    /// A row of boards on a block's top (`wall_board`).
    pub board: Option<Board>,
}

/// The boards of a preset, on its block's top along the far edge: the picture read from the front
/// and the one seen from behind (laid with one order), their height and length in millimetres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    pub front: Picture,
    pub back: Picture,
    pub height: i32,
    pub length: i32,
}

/// A texture of a stage's table as the preset's pictures are looked for in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub kind: u32,
    /// The texture's own record, when it has one (a stage's own texture); `None` when it takes its
    /// kind's from the game's texture info.
    pub record: Option<Record>,
    /// The id (`mod/picture`) of the picture a mod adds that this texture is the copy of, when it is.
    pub added: Option<String>,
}

impl Slot {
    /// A texture of the game's kind `kind` with the record the game's texture info has for it.
    pub fn game(kind: u32) -> Self {
        Self {
            kind,
            record: None,
            added: None,
        }
    }
}

/// The number of the stage's texture that is `picture` (its kind, and the same record), if the
/// table has one; `table[0]` is no texture.
pub fn find_slot(table: &[Slot], picture: &Picture) -> Option<u16> {
    let found = |is: &dyn Fn(&Slot) -> bool| {
        table
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, s)| is(s))
            .map(|(n, _)| n as u16)
    };
    match &picture.texture {
        TextureId::Game(kind) => {
            found(&|s| s.added.is_none() && s.kind == *kind && s.record == picture.record)
        }
        TextureId::Added(id) => found(&|s| s.added.as_deref() == Some(id)),
        TextureId::Mod { .. } => None,
    }
}

impl Preset {
    /// Why the preset is not one that can be kept or laid, if it is not.
    pub fn check(&self) -> Result<(), EditError> {
        check_name(&self.name)?;
        let bad = |why: String| Err(EditError::new(format!("preset \"{}\": {why}", self.name)));
        if !(LEAST_SPACING..=MOST_SPACING).contains(&self.spacing) {
            return bad(format!(
                "the post spacing is {LEAST_SPACING} to {MOST_SPACING} millimetres"
            ));
        }
        if !(0..=MOST_THICKNESS).contains(&self.thickness) {
            return bad(format!(
                "the thickness is 0 to {MOST_THICKNESS} millimetres"
            ));
        }
        if self.thickness == 0 && (self.top.is_some() || self.stands != Stands::Centred) {
            return bad("a top picture and a side to stand on need a thickness".to_owned());
        }
        if self.thickness > 0 && self.one_sided {
            return bad("only a thin wall can be drawn from one side".to_owned());
        }
        if let Some(board) = &self.board {
            if self.thickness == 0 {
                return bad("boards stand on a block: they need a thickness".to_owned());
            }
            if !(1..=MOST_HEIGHT).contains(&board.height) {
                return bad(format!(
                    "the boards are 1 to {MOST_HEIGHT} millimetres high"
                ));
            }
            if !(LEAST_SPACING..=MOST_SPACING).contains(&board.length) {
                return bad(format!(
                    "a board is {LEAST_SPACING} to {MOST_SPACING} millimetres long"
                ));
            }
            if board.front.order != board.back.order {
                return bad("a board's two pictures are laid with one order".to_owned());
            }
        }
        if self.layers.is_empty() || self.layers.len() > LAYERS {
            return bad(format!("it has 1 to {LAYERS} layers"));
        }
        let columns = self.layers[0].columns.len();
        let mut total = 0i64;
        for (n, layer) in self.layers.iter().enumerate() {
            if !(1..=MOST_HEIGHT).contains(&layer.height) {
                return bad(format!(
                    "layer {} is 1 to {MOST_HEIGHT} millimetres high",
                    n + 1
                ));
            }
            total += i64::from(layer.height);
            if layer.columns.len() != columns || !(1..=MOST_COLUMNS).contains(&columns) {
                return bad(format!(
                    "every layer has the same number of columns, 1 to {MOST_COLUMNS} (layer {} has {})",
                    n + 1,
                    layer.columns.len()
                ));
            }
        }
        if total >= i64::from(MOST_HEIGHT) {
            return bad(format!(
                "the layers are {total} millimetres high together, less than {MOST_HEIGHT}"
            ));
        }
        for picture in self.pictures() {
            check_picture(&self.name, picture)?;
            if picture.order >= ORDERS {
                return bad(format!(
                    "a picture is laid with order {}, 0 to {} are the orders",
                    picture.order,
                    ORDERS - 1
                ));
            }
        }
        Ok(())
    }

    /// Every picture of the preset: the layers' in order, then the top's, then the boards'.
    pub fn pictures(&self) -> impl Iterator<Item = &Picture> {
        self.layers
            .iter()
            .flat_map(|l| l.columns.iter())
            .chain(self.top.as_ref())
            .chain(self.board.iter().flat_map(|b| [&b.front, &b.back]))
    }

    /// The pictures of the preset that `table` has no texture for, each once.
    pub fn missing(&self, table: &[Slot]) -> Vec<Picture> {
        missing_of(self.pictures(), table)
    }

    /// `base` made as the preset says, the pictures numbered by `table`. The snapping stays `base`'s.
    /// Refused, naming the picture, when `table` lacks one (add it first: `missing`).
    pub fn laid_on(&self, base: Wall, table: &[Slot]) -> Result<Wall, EditError> {
        self.check()?;
        let slot_of = |picture: &Picture| {
            find_slot(table, picture).ok_or_else(|| {
                EditError::new(format!(
                    "preset \"{}\": the stage has no texture for {}",
                    self.name, picture.texture
                ))
            })
        };
        let mut wall = Wall {
            height: self.layers[0].height,
            spacing: self.spacing,
            thickness: self.thickness,
            stands: self.stands,
            solid: self.solid,
            one_sided: self.one_sided,
            top_texture: match &self.top {
                Some(top) => slot_of(top)?,
                None => 0,
            },
            more: [WallBand::default(); super::lines::MORE_BANDS],
            pattern: Pattern::default(),
            board: match &self.board {
                Some(b) => Some(WallBoard {
                    front: slot_of(&b.front)?,
                    back: slot_of(&b.back)?,
                    order: b.front.order,
                    height: b.height,
                    length: b.length,
                    at: None,
                }),
                None => None,
            },
            ..base
        };
        wall.pattern.columns = self.layers[0].columns.len() as u8;
        for (n, layer) in self.layers.iter().enumerate() {
            if n > 0 {
                wall.more[n - 1].height = layer.height;
            }
            for (c, picture) in layer.columns.iter().enumerate() {
                wall = wall.with_texture_at(n, c, slot_of(picture)?);
                wall.pattern.orders[c][n] = picture.order;
            }
        }
        wall.check_pattern()?;
        Ok(wall)
    }

    /// The preset a wall is, called `name`: `picture_of` says what a texture of the stage is (its
    /// kind and record), or why it cannot be kept.
    pub fn of_wall(
        name: &str,
        wall: &Wall,
        picture_of: &dyn Fn(u16) -> Result<(TextureId, Option<Record>), String>,
    ) -> Result<Self, EditError> {
        wall.check_pattern()?;
        let layers = wall.layer_count();
        let picture = |texture: u16, order: u8| -> Result<Picture, EditError> {
            let (id, record) = picture_of(texture).map_err(EditError::new)?;
            Ok(Picture {
                texture: id,
                record,
                order,
            })
        };
        let mut out = Vec::with_capacity(layers);
        for layer in 0..layers {
            let mut columns = Vec::with_capacity(wall.columns());
            for column in 0..wall.columns() {
                columns.push(picture(
                    wall.texture_at(layer, column),
                    wall.order_at(layer, column),
                )?);
            }
            out.push(Layer {
                height: if layer == 0 {
                    wall.height
                } else {
                    wall.more[layer - 1].height
                },
                columns,
            });
        }
        let top = match wall.top_texture {
            0 => None,
            texture => Some(picture(texture, 0)?),
        };
        let board = match wall.board.filter(|_| wall.thickness > 0) {
            Some(b) => Some(Board {
                front: picture(b.front, b.order)?,
                back: picture(b.back, b.order)?,
                height: b.height,
                length: b.length,
            }),
            None => None,
        };
        let preset = Self {
            board,
            name: name.to_owned(),
            make: Make::of(wall.thickness, wall.stands, layers),
            spacing: wall.spacing,
            thickness: wall.thickness,
            stands: wall.stands,
            solid: wall.solid,
            one_sided: wall.one_sided && wall.thickness == 0,
            top: if wall.thickness > 0 { top } else { None },
            layers: out,
        };
        preset.check()?;
        Ok(preset)
    }

    /// A short description for a list: the make, layers and columns.
    pub fn describe(&self) -> String {
        let columns = self.layers.first().map_or(0, |l| l.columns.len());
        format!(
            "{} layer(s) of {} m, {} column(s), posts {} m{}",
            self.layers.len(),
            self.layers
                .iter()
                .map(|l| format!("{:.1}", f64::from(l.height) / 1000.0))
                .collect::<Vec<_>>()
                .join(" + "),
            columns,
            f64::from(self.spacing) / 1000.0,
            if self.thickness > 0 {
                format!(
                    ", a block {:.2} m thick {}{}",
                    f64::from(self.thickness) / 1000.0,
                    self.stands.label(),
                    match &self.board {
                        Some(b) => format!(
                            ", boards of {:.1} by {:.1} m on it",
                            f64::from(b.length) / 1000.0,
                            f64::from(b.height) / 1000.0
                        ),
                        None => String::new(),
                    }
                )
            } else if self.one_sided {
                ", thin, one side".to_owned()
            } else {
                ", thin".to_owned()
            }
        )
    }
}

/// The pictures among `pictures` that `table` has no texture for, each once.
pub fn missing_of<'a>(pictures: impl Iterator<Item = &'a Picture>, table: &[Slot]) -> Vec<Picture> {
    let mut out: Vec<Picture> = Vec::new();
    for picture in pictures {
        // The order is how the face lays the picture, not part of which texture it is.
        let texture = Picture {
            order: 0,
            ..picture.clone()
        };
        if find_slot(table, picture).is_none() && !out.contains(&texture) {
            out.push(texture);
        }
    }
    out
}

/// Why a preset (called `preset`) cannot name `picture`, if it cannot: the game's pictures are
/// numbered as the game numbers them, a mod's added pictures go by their ids, and a stage's own
/// picture (a file in a stage's folder) is no picture another stage can have.
pub fn check_picture(preset: &str, picture: &Picture) -> Result<(), EditError> {
    let bad = |why: String| Err(EditError::new(format!("preset \"{preset}\": {why}")));
    match &picture.texture {
        TextureId::Game(kind) if !crate::race::extended_course::texture_kind_is_game(*kind) => {
            bad(format!(
                "game:{kind} is not a picture of the game (the kinds are 1 to {})",
                crate::race::extended_course::LAST_GAME_KIND
            ))
        }
        TextureId::Added(_) if picture.record.is_some() => {
            bad("a picture a mod adds has no record of its own here".to_owned())
        }
        TextureId::Mod { .. } => bad(format!(
            "{} is a picture of a stage's own: a preset names only the game's pictures and the \
             pictures a mod adds (in the mod's assets.toml)",
            picture.texture
        )),
        _ => Ok(()),
    }
}

/// Why `name` cannot be a preset's name, if it cannot.
pub fn check_name(name: &str) -> Result<(), EditError> {
    if name.trim().is_empty() {
        return Err(EditError::new("a preset needs a name"));
    }
    if name.trim() != name {
        return Err(EditError::new(
            "a preset's name does not start or end with a space",
        ));
    }
    if name.chars().count() > MOST_NAME {
        return Err(EditError::new(format!(
            "a preset's name is at most {MOST_NAME} characters"
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(EditError::new("a preset's name has a control character"));
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default)]
    preset: Vec<PresetText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PresetText {
    pub(super) name: String,
    pub(super) make: Make,
    pub(super) spacing: i32,
    #[serde(default)]
    pub(super) thickness: i32,
    #[serde(default)]
    pub(super) stands: StandsText,
    #[serde(default = "yes")]
    pub(super) solid: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub(super) one_sided: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) top: Option<PictureText>,
    pub(super) layer: Vec<LayerText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) board: Option<BoardText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BoardText {
    pub(super) front: PictureText,
    pub(super) back: PictureText,
    pub(super) height: i32,
    pub(super) length: i32,
}

fn yes() -> bool {
    true
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum StandsText {
    #[default]
    Centred,
    Left,
    Right,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LayerText {
    pub(super) height: i32,
    pub(super) columns: Vec<PictureText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PictureText {
    pub(super) texture: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(super) order: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) record: Option<String>,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

impl From<StandsText> for Stands {
    fn from(s: StandsText) -> Self {
        match s {
            StandsText::Centred => Stands::Centred,
            StandsText::Left => Stands::Left,
            StandsText::Right => Stands::Right,
        }
    }
}

impl From<Stands> for StandsText {
    fn from(s: Stands) -> Self {
        match s {
            Stands::Centred => StandsText::Centred,
            Stands::Left => StandsText::Left,
            Stands::Right => StandsText::Right,
        }
    }
}

impl PictureText {
    pub(super) fn read(&self, preset: &str) -> Result<Picture, EditError> {
        let texture = TextureId::parse(&self.texture)?;
        if !matches!(texture, TextureId::Game(_)) && self.record.is_some() {
            return Err(EditError::new(format!(
                "preset \"{preset}\": only the game's textures have a record of their own here"
            )));
        }
        let record = match &self.record {
            None => None,
            Some(text) => {
                if text.len() != RECORD * 2 || !text.is_ascii() {
                    return Err(EditError::new(format!(
                        "preset \"{preset}\": a picture's record is {} hexadecimal digits",
                        RECORD * 2
                    )));
                }
                Some(rc2k_program::hex::hex_to_array(text).ok_or_else(|| {
                    EditError::new(format!(
                        "preset \"{preset}\": a picture's record has a non-hexadecimal digit"
                    ))
                })?)
            }
        };
        Ok(Picture {
            texture,
            record,
            order: self.order,
        })
    }

    pub(super) fn of(picture: &Picture) -> Self {
        Self {
            texture: picture.texture.to_string(),
            order: picture.order,
            record: picture
                .record
                .map(|r| r.iter().map(|b| format!("{b:02x}")).collect()),
        }
    }
}

/// The preset a file's text holds, checked.
pub(super) fn read_preset(p: PresetText) -> Result<Preset, EditError> {
    let layers = p
        .layer
        .iter()
        .map(|l| {
            Ok(Layer {
                height: l.height,
                columns: l
                    .columns
                    .iter()
                    .map(|c| c.read(&p.name))
                    .collect::<Result<_, EditError>>()?,
            })
        })
        .collect::<Result<Vec<_>, EditError>>()?;
    let preset = Preset {
        make: p.make,
        spacing: p.spacing,
        thickness: p.thickness,
        stands: p.stands.into(),
        solid: p.solid,
        one_sided: p.one_sided,
        top: p.top.as_ref().map(|t| t.read(&p.name)).transpose()?,
        layers,
        board: match &p.board {
            Some(b) => Some(Board {
                front: b.front.read(&p.name)?,
                back: b.back.read(&p.name)?,
                height: b.height,
                length: b.length,
            }),
            None => None,
        },
        name: p.name,
    };
    preset.check()?;
    Ok(preset)
}

/// The text of `p` as a file keeps it.
pub(super) fn preset_text(p: &Preset) -> PresetText {
    PresetText {
        name: p.name.clone(),
        make: p.make,
        spacing: p.spacing,
        thickness: p.thickness,
        stands: p.stands.into(),
        solid: p.solid,
        one_sided: p.one_sided,
        top: p.top.as_ref().map(PictureText::of),
        board: p.board.as_ref().map(|b| BoardText {
            front: PictureText::of(&b.front),
            back: PictureText::of(&b.back),
            height: b.height,
            length: b.length,
        }),
        layer: p
            .layers
            .iter()
            .map(|l| LayerText {
                height: l.height,
                columns: l.columns.iter().map(PictureText::of).collect(),
            })
            .collect(),
    }
}

/// The player's presets, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresetFile {
    pub presets: Vec<Preset>,
}

impl PresetFile {
    /// The file's text read, or why it is refused (damaged, another format, a name twice, a preset
    /// that cannot be laid).
    pub fn parse(text: &str) -> Result<Self, EditError> {
        if text.len() > MOST_BYTES {
            return Err(EditError::new("the wall presets file is too large"));
        }
        let file: FileText = toml::from_str(text).map_err(|e| {
            EditError::new(format!(
                "the wall presets file: {}",
                crate::mods::toml_error::located(&e, text)
            ))
        })?;
        if file.format != FORMAT {
            return Err(EditError::new(format!(
                "the wall presets file is of format {}, this program reads format {FORMAT}",
                file.format
            )));
        }
        if file.preset.len() > MOST_PRESETS {
            return Err(EditError::new(format!(
                "the wall presets file has more than {MOST_PRESETS} presets"
            )));
        }
        let mut presets: Vec<Preset> = Vec::with_capacity(file.preset.len());
        for p in file.preset {
            let preset = read_preset(p)?;
            if presets.iter().any(|k| k.name == preset.name) {
                return Err(EditError::new(format!(
                    "the wall presets file has the preset \"{}\" twice",
                    preset.name
                )));
            }
            presets.push(preset);
        }
        Ok(Self { presets })
    }

    /// The file's text. An error is returned, never an empty text that would be written over the
    /// player's file.
    pub fn to_text(&self) -> Result<String, EditError> {
        let file = FileText {
            format: FORMAT,
            preset: self.presets.iter().map(preset_text).collect(),
        };
        let mut text = String::from("# The stage editor's own wall presets (the Lines tool).\n");
        let body = toml::to_string(&file)
            .map_err(|e| EditError::new(format!("the presets cannot be written as text: {e}")))?;
        text.push_str(&body);
        Ok(text)
    }

    /// `preset` kept (a new name). Refused when the name is taken, the file is full or the preset
    /// is not valid.
    pub fn add(&mut self, preset: Preset) -> Result<(), EditError> {
        preset.check()?;
        super::preset_list::add(&mut self.presets, preset, MOST_PRESETS)
    }

    /// Preset `at` called `name`.
    pub fn rename(&mut self, at: usize, name: &str) -> Result<(), EditError> {
        super::preset_list::rename(&mut self.presets, at, name)
    }

    /// Preset `at` taken away.
    pub fn delete(&mut self, at: usize) -> Result<Preset, EditError> {
        super::preset_list::delete(&mut self.presets, at)
    }
}

impl super::preset_list::Named for Preset {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_owned();
    }
}

/// How the game's walls lay their pictures once their faces' corners are listed the way a wall line
/// lists them: every picture of the game's walls is laid with this order.
const GAME_ORDER: u8 = 1;
/// The length of a piece between two posts in the game's walls, in millimetres.
const GAME_PIECE: i32 = 8000;

/// A thin wall of the game's: layers (height in millimetres) and the columns of kinds along it, a
/// column's kinds from the ground up.
fn game_wall(name: &str, spacing: i32, layers: &[i32], columns: &[&[u32]]) -> Preset {
    let layers: Vec<Layer> = layers
        .iter()
        .enumerate()
        .map(|(n, &height)| Layer {
            height,
            columns: columns
                .iter()
                .map(|c| Picture::game(c[n]).with_order(GAME_ORDER))
                .collect(),
        })
        .collect();
    Preset {
        name: name.to_owned(),
        make: Make::of(0, Stands::Centred, layers.len()),
        spacing,
        thickness: 0,
        stands: Stands::Centred,
        solid: true,
        one_sided: false,
        top: None,
        layers,
        board: None,
    }
}

/// A block of the game's pictures along a wall, `thickness` thick, standing as `stands` says.
fn game_block(name: &str, thickness: i32, stands: Stands, thin: Preset) -> Preset {
    Preset {
        name: name.to_owned(),
        make: Make::of(thickness, stands, thin.layers.len()),
        thickness,
        stands,
        ..thin
    }
}

/// The pictures of the game's Road Closed barrier: picture 728's concrete top and side and its board's
/// back, picture 729's board front (a texture number is the picture's number times 16 and its row).
const CLOSED_TOP: u32 = 728 * 16;
const CLOSED_SIDE: u32 = 728 * 16 + 4;
const CLOSED_BACK: u32 = 728 * 16 + 8;
const CLOSED_FRONT: u32 = 729 * 16 + 9;
/// How the boards' pictures lie on their faces: the order that reads the board's words the right
/// way round from the side its face is seen from (the game's boards that face the way a wall's
/// faces do have it).
const BOARD_ORDER: u8 = 0;
/// The name of the built-in look of the Road Closed barrier.
pub const ROAD_CLOSED: &str = "Road closed";

/// The game's Road Closed barrier as a look: a bar (`lines::is_bar`), a concrete block 1.0 m high
/// and 0.57 m thick, solid, with one board (1.5 m high, 4 m long) on its far edge
/// (`road_closed`'s measures). Its pieces are as long as the board, so the concrete's picture is
/// laid at the board's scale.
pub fn road_closed() -> Preset {
    use super::road_closed::{BLOCK_HEIGHT, BLOCK_THICKNESS, BOARD_HEIGHT, BOARD_LENGTH};
    let block = game_wall("", BOARD_LENGTH, &[BLOCK_HEIGHT], &[&[CLOSED_SIDE]]);
    Preset {
        top: Some(Picture::game(CLOSED_TOP).with_order(GAME_ORDER)),
        board: Some(Board {
            front: Picture::game(CLOSED_FRONT).with_order(BOARD_ORDER),
            back: Picture::game(CLOSED_BACK).with_order(BOARD_ORDER),
            height: BOARD_HEIGHT,
            length: BOARD_LENGTH,
        }),
        ..game_block(ROAD_CLOSED, BLOCK_THICKNESS, Stands::Centred, block)
    }
}

/// What a built-in preset looks like, as the panel groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Wooden and wire fences.
    Fences,
    /// Stone walls, thin and as a block.
    Walls,
    /// Hedges, thin and as a thick block.
    Hedges,
    /// Pine and spruce walls: tall pictures of trees.
    TreeWalls,
    /// What closes a road: the Road Closed barrier.
    Barriers,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Group::Fences,
        Group::Walls,
        Group::Hedges,
        Group::TreeWalls,
        Group::Barriers,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::Fences => "Fences",
            Group::Walls => "Stone walls",
            Group::Hedges => "Hedges",
            Group::TreeWalls => "Tree walls",
            Group::Barriers => "Barriers",
        }
    }
}

/// A preset the program brings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltIn {
    pub group: Group,
    pub preset: Preset,
}

/// The look a new wall line starts with: the one named `last` (the look last used for a wall) when
/// it is among `looks` and `usable`; with none used yet, or it gone or unusable, the first of
/// `looks` that is `usable` (the built-in ones, in their order, when `looks` begins with them).
pub fn starting_look<'a>(
    last: Option<&str>,
    looks: &'a [Preset],
    usable: impl Fn(&Preset) -> bool,
) -> Option<&'a Preset> {
    last.and_then(|name| looks.iter().find(|p| p.name == name))
        .filter(|p| usable(p))
        .or_else(|| looks.iter().find(|p| usable(p)))
}

/// The game's own looks of walls, gathered from its 36 stages (the walls that stand most often,
/// with the pictures, heights and the repeats along them as the stages lay them), each named and
/// grouped by what it looks like when laid. Each picture is the game's own texture, which a stage
/// lacking it gets added.
pub fn built_in() -> Vec<BuiltIn> {
    let hedge = |name: &str, low: i32, high: i32| {
        game_wall(
            name,
            GAME_PIECE,
            &[low, high],
            &[&[2948, 2944], &[2949, 2945]],
        )
    };
    let stone = |name: &str| game_wall(name, GAME_PIECE, &[1250], &[&[2928]]);
    let spruce = |name: &str, low: i32, high: i32| {
        game_wall(
            name,
            GAME_PIECE,
            &[low, high],
            &[&[3116, 3112], &[3117, 3113], &[3118, 3114], &[3119, 3115]],
        )
    };
    let pine = |name: &str, low: i32, high: i32, columns: [[u32; 2]; 2]| {
        game_wall(name, GAME_PIECE, &[low, high], &[&columns[0], &columns[1]])
    };
    let of = |group: Group, preset: Preset| BuiltIn { group, preset };
    vec![
        of(
            Group::Fences,
            game_wall("Wooden fence", GAME_PIECE, &[1500], &[&[2898]]),
        ),
        of(
            Group::Fences,
            game_wall("Wire fence", GAME_PIECE, &[1500], &[&[1697]]),
        ),
        of(Group::Walls, stone("Stone wall")),
        of(
            Group::Walls,
            game_block("Stone wall block", 400, Stands::Centred, stone("")),
        ),
        of(Group::Hedges, hedge("Hedge", 1625, 875)),
        of(Group::Hedges, hedge("Hedge low", 1438, 438)),
        of(
            Group::Hedges,
            game_wall(
                "Hedge mixed",
                GAME_PIECE,
                &[1750, 500],
                &[&[2964, 2960], &[2948, 2944]],
            ),
        ),
        of(
            Group::Hedges,
            game_block("Hedge block", 4000, Stands::Right, hedge("", 1625, 875)),
        ),
        of(
            Group::TreeWalls,
            pine("Pine wall", 10_000, 4188, [[2021, 2017], [2020, 2016]]),
        ),
        of(
            Group::TreeWalls,
            pine("Pine wall dense", 9688, 4688, [[2033, 2017], [2032, 2016]]),
        ),
        of(Group::TreeWalls, spruce("Spruce wall", 7000, 4000)),
        of(Group::TreeWalls, spruce("Spruce wall low", 6000, 3000)),
        of(
            Group::TreeWalls,
            game_wall(
                "Spruce wall white foot",
                GAME_PIECE,
                &[5000, 3000],
                &[&[5612, 5608], &[5613, 5609], &[5614, 5610], &[5615, 5611]],
            ),
        ),
        of(
            Group::TreeWalls,
            game_wall(
                "Tall spruce wall",
                GAME_PIECE,
                &[13_000],
                &[&[3104], &[3105], &[3106], &[3107]],
            ),
        ),
        of(Group::Barriers, road_closed()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_wall_starts_with_the_last_look_or_the_first_one_usable() {
        let look = |name: &str| game_wall(name, GAME_PIECE, &[1500], &[&[2898]]);
        let looks = [look("a"), look("b"), look("c")];
        let name = |p: Option<&Preset>| p.map(|p| p.name.clone());
        let any = |_: &Preset| true;
        assert_eq!(name(starting_look(None, &looks, any)), Some("a".into()));
        assert_eq!(
            name(starting_look(Some("c"), &looks, any)),
            Some("c".into())
        );
        assert_eq!(
            name(starting_look(Some("gone"), &looks, any)),
            Some("a".into())
        );
        let not_a = |p: &Preset| p.name != "a";
        assert_eq!(name(starting_look(None, &looks, not_a)), Some("b".into()));
        assert_eq!(
            name(starting_look(Some("a"), &looks, not_a)),
            Some("b".into())
        );
        assert!(starting_look(None, &looks, |_| false).is_none());
        assert!(starting_look(None, &[], any).is_none());
    }

    fn table(kinds: &[u32]) -> Vec<Slot> {
        std::iter::once(0)
            .chain(kinds.iter().copied())
            .map(Slot::game)
            .collect()
    }

    fn tree() -> Preset {
        game_wall(
            "Two by two",
            8000,
            &[3000, 2000],
            &[&[100, 200], &[101, 201]],
        )
    }

    /// A preset from other hands may name only pictures the game has: no kind with the mark of
    /// an added asset, none past the game's pictures.
    #[test]
    fn a_preset_naming_a_kind_the_game_does_not_have_is_refused() {
        for kind in [0, 0x8000_0001, 4_000_000_000] {
            let bad = game_wall("Bad", 8000, &[3000], &[&[kind]]);
            let why = bad.check().unwrap_err().0;
            assert!(
                why.contains(&format!("game:{kind} is not a picture")),
                "{why}"
            );
        }
    }

    #[test]
    fn every_built_in_preset_is_valid_and_named_once() {
        let all = built_in();
        assert!(all.len() >= 10);
        for b in &all {
            let p = &b.preset;
            p.check().unwrap_or_else(|e| panic!("{}: {}", p.name, e.0));
        }
        let mut names: Vec<&str> = all.iter().map(|b| b.preset.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len());
        for group in Group::ALL {
            assert!(all.iter().any(|b| b.group == group), "no {group:?}");
        }
        // The thick ones are blocks, the rest thin walls; a hedge block stands to the right.
        let block = all.iter().find(|b| b.preset.name == "Hedge block").unwrap();
        assert_eq!(
            (block.group, block.preset.make),
            (Group::Hedges, Make::Stands)
        );
        assert!(
            all.iter()
                .filter(|b| b.preset.thickness == 0)
                .all(|b| matches!(b.preset.make, Make::Fence | Make::TreeWall))
        );
    }

    #[test]
    fn a_preset_is_laid_with_the_stages_own_texture_numbers() {
        let preset = tree();
        // The stage numbers the kinds its own way.
        let stage = table(&[201, 7, 100, 101, 200]);
        let wall = preset.laid_on(Wall::default(), &stage).unwrap();
        assert_eq!((wall.texture, wall.height), (3, 3000));
        assert_eq!((wall.more[0].texture, wall.more[0].height), (5, 2000));
        assert_eq!(wall.columns(), 2);
        assert_eq!(wall.texture_at(0, 1), 4);
        assert_eq!(wall.texture_at(1, 1), 1);
        assert_eq!(wall.order_at(1, 1), GAME_ORDER);
        assert_eq!(wall.spacing, 8000);
    }

    #[test]
    fn a_picture_the_stage_lacks_is_named_and_never_replaced() {
        let preset = tree();
        let stage = table(&[100, 200, 101]);
        let missing = preset.missing(&stage);
        assert_eq!(missing, vec![Picture::game(201)]);
        let why = preset.laid_on(Wall::default(), &stage).unwrap_err();
        assert!(why.0.contains("game:201"), "{}", why.0);
        // With the texture added it is laid.
        let stage = table(&[100, 200, 101, 201]);
        assert!(preset.missing(&stage).is_empty());
        assert!(preset.laid_on(Wall::default(), &stage).is_ok());
    }

    #[test]
    fn a_pictures_own_record_makes_it_another_texture_of_the_kind() {
        let mut mirrored = Picture::game(100);
        mirrored.record = Some([7; RECORD]);
        let mut stage = table(&[100]);
        assert_eq!(find_slot(&stage, &mirrored), None);
        stage.push(Slot {
            record: Some([7; RECORD]),
            ..Slot::game(100)
        });
        assert_eq!(find_slot(&stage, &mirrored), Some(2));
        assert_eq!(find_slot(&stage, &Picture::game(100)), Some(1));
        // The order is how a face lays the picture, not which texture it is.
        assert_eq!(
            find_slot(&stage, &Picture::game(100).with_order(3)),
            Some(1)
        );
    }

    #[test]
    fn a_wall_kept_as_a_preset_lays_the_same_wall_in_another_stage() {
        let preset = tree();
        let here = table(&[100, 200, 101, 201]);
        let wall = preset.laid_on(Wall::default(), &here).unwrap();
        let kinds: Vec<u32> = here.iter().map(|s| s.kind).collect();
        let kept = Preset::of_wall("Kept", &wall, &|t| {
            kinds
                .get(usize::from(t))
                .filter(|&&k| k != 0)
                .map(|&k| (TextureId::Game(k), None))
                .ok_or_else(|| format!("no texture {t}"))
        })
        .unwrap();
        assert_eq!(kept.layers, preset.layers);
        assert_eq!(kept.make, Make::TreeWall);
        // Another stage numbers them otherwise; the same wall comes out with its numbers.
        let there = table(&[201, 101, 200, 100]);
        let wall = kept.laid_on(Wall::default(), &there).unwrap();
        assert_eq!(wall.texture, 4);
        assert_eq!(wall.texture_at(1, 1), 1);
        // A texture the stage does not have cannot be kept.
        let why = Preset::of_wall("X", &wall, &|t| Err(format!("texture {t} is not here")));
        assert!(why.unwrap_err().0.contains("texture"));
    }

    #[test]
    fn the_file_round_trips_and_refuses_bad_input_with_its_reason() {
        let mut file = PresetFile::default();
        let mut mirrored = tree();
        mirrored.layers[0].columns[1].record = Some([9; RECORD]);
        mirrored.layers[0].columns[1].order = 6;
        mirrored.top = Some(Picture::game(100));
        mirrored.thickness = 400;
        mirrored.stands = Stands::Left;
        mirrored.make = Make::Wall;
        file.add(mirrored).unwrap();
        let text = file.to_text().unwrap();
        assert_eq!(PresetFile::parse(&text).unwrap(), file);
        for (bad, why) in [
            ("format = 2\n", "format 2"),
            ("format = 1\nnonsense = 1\n", "nonsense"),
            (
                "format = 1\n[[preset]]\nname = \"a\"\nmake = \"fence\"\nspacing = 100\n[[preset.layer]]\nheight = 1500\ncolumns = [{ texture = \"game:5\" }]\n",
                "post spacing",
            ),
            (
                "format = 1\n[[preset]]\nname = \"a\"\nmake = \"fence\"\nspacing = 4000\n[[preset.layer]]\nheight = 1500\ncolumns = [{ texture = \"tree\" }]\n",
                "does not name a texture",
            ),
            (
                "format = 1\n[[preset]]\nname = \"a\"\nmake = \"fence\"\nspacing = 4000\n[[preset.layer]]\nheight = 1500\ncolumns = [{ texture = \"game:5\", order = 9 }]\n",
                "order 9",
            ),
            (
                "format = 1\n[[preset]]\nname = \"a\"\nmake = \"fence\"\nspacing = 4000\n[[preset.layer]]\nheight = 1500\ncolumns = [{ texture = \"game:5\", record = \"abc\" }]\n",
                "hexadecimal",
            ),
        ] {
            let e = PresetFile::parse(bad).unwrap_err();
            assert!(e.0.contains(why), "{bad}: {}", e.0);
        }
    }

    #[test]
    fn a_thin_look_can_be_one_sided_and_is_kept_laid_and_read_back_so() {
        let mut one = tree();
        one.one_sided = true;
        one.check().unwrap();
        let table = table(&[100, 200, 101, 201]);
        let wall = one.laid_on(Wall::default(), &table).unwrap();
        assert!(wall.one_sided);
        assert!(!tree().laid_on(Wall::default(), &table).unwrap().one_sided);
        // Read back from a wall line.
        let back = Preset::of_wall("Back", &wall, &|t| {
            Ok((TextureId::Game(table[usize::from(t)].kind), None))
        })
        .unwrap();
        assert!(back.one_sided);
        assert!(one.describe().ends_with(", thin, one side"));
        // The file keeps it, and an old file without the key reads two-sided.
        let mut file = PresetFile::default();
        file.add(one.clone()).unwrap();
        let text = file.to_text().unwrap();
        assert!(text.contains("one_sided = true"));
        assert_eq!(PresetFile::parse(&text).unwrap(), file);
        let mut plain = PresetFile::default();
        plain.add(tree()).unwrap();
        assert!(!plain.to_text().unwrap().contains("one_sided"));
        // A block is seen from both sides, whatever is asked.
        let mut block = one;
        block.thickness = 400;
        block.make = Make::Wall;
        assert!(block.check().unwrap_err().0.contains("one side"));
    }

    #[test]
    fn presets_are_added_renamed_and_deleted_with_unique_names() {
        let mut file = PresetFile::default();
        file.add(tree()).unwrap();
        assert!(file.add(tree()).unwrap_err().0.contains("already"));
        let mut other = tree();
        other.name = "Other".into();
        file.add(other).unwrap();
        assert!(file.rename(1, "Two by two").is_err());
        assert!(file.rename(1, " ").is_err());
        file.rename(1, "Renamed").unwrap();
        assert_eq!(file.presets[1].name, "Renamed");
        assert_eq!(file.delete(0).unwrap().name, "Two by two");
        assert!(file.delete(5).is_err());
        assert_eq!(file.presets.len(), 1);
    }

    #[test]
    fn columns_must_agree_between_layers() {
        let mut p = tree();
        p.layers[1].columns.pop();
        assert!(p.check().unwrap_err().0.contains("same number of columns"));
    }

    #[test]
    fn a_wall_names_a_picture_a_mod_adds_by_its_id_and_finds_the_stages_copy_of_it() {
        let mut preset = tree();
        preset.layers[0].columns[0] = Picture::added("sample/bark");
        preset.check().unwrap();
        // Kept and read back by the id, not by a number.
        let mut file = PresetFile::default();
        file.add(preset.clone()).unwrap();
        let text = file.to_text().unwrap();
        assert!(text.contains("added:sample/bark"), "{text}");
        assert_eq!(PresetFile::parse(&text).unwrap(), file);
        // The stage that lacks it is told which picture; one that has a copy of it lays it.
        let mut stage = table(&[100, 200, 101, 201]);
        assert_eq!(preset.missing(&stage), vec![Picture::added("sample/bark")]);
        let why = preset.laid_on(Wall::default(), &stage).unwrap_err().0;
        assert!(why.contains("added:sample/bark"), "{why}");
        stage.push(Slot {
            added: Some("sample/bark".to_owned()),
            ..Slot::game(3000 * 16)
        });
        assert!(preset.missing(&stage).is_empty());
        let wall = preset.laid_on(Wall::default(), &stage).unwrap();
        assert_eq!(wall.texture_at(0, 0), 5);
        // The game's own texture of the same kind is not the mod's picture, nor the other way.
        assert_eq!(find_slot(&stage, &Picture::game(3000 * 16)), None);
    }

    #[test]
    fn a_stages_own_picture_is_refused_with_a_way_out_and_a_mods_picture_has_no_record() {
        let mut own = tree();
        own.layers[0].columns[0].texture = TextureId::Mod {
            mod_id: "m".to_owned(),
            stage: "s".to_owned(),
            picture: 2,
        };
        let why = own.check().unwrap_err().0;
        assert!(
            why.contains("mod:m:s:2") && why.contains("assets.toml"),
            "{why}"
        );
        let mut record = tree();
        record.layers[0].columns[0] = Picture::added("sample/bark");
        record.layers[0].columns[0].record = Some([1; RECORD]);
        assert!(record.check().unwrap_err().0.contains("no record"));
    }

    #[test]
    fn the_files_with_numbers_only_that_came_before_still_read() {
        let old = "format = 1\n\n[[preset]]\nname = \"Old\"\nmake = \"fence\"\nspacing = 8000\n\n\
                   [[preset.layer]]\nheight = 1500\ncolumns = [{ texture = \"game:2898\", order = 1 }]\n";
        let file = PresetFile::parse(old).unwrap();
        assert_eq!(
            file.presets[0].layers[0].columns[0],
            Picture::game(2898).with_order(1)
        );
        assert_eq!(PresetFile::parse(&file.to_text().unwrap()).unwrap(), file);
    }
}
