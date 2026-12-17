//! Models and pictures a mod adds: `assets.toml` in the mod, the ids they go by and the numbers the
//! game gives them while the mods are in force.
//!
//! ```toml
//! [[model]]
//! name = "post"                       # its id is `<mod id>/post`
//! title = "Marker post"               # optional: what the editor lists it as
//! group = "Vehicles"                  # optional: the Objects window's tab it is listed in (a game's group
//!                                     # or a new name, which makes a tab); none: told by its shape
//! file = "models/post.ro3"            # optional: this is the default
//! pictures = ["stripes", "other/bark"]   # optional: the pictures its faces name, see below
//! behaves_like = 3                    # optional: the game's object kind whose record (what a car hits)
//!                                     # the model takes; none: a car passes through it
//! hit = "shakes"                      # optional, over the record: "none", "solid", "shakes", "falls",
//!                                     # "rises", "touches" or "flashes" (wiki: Object files)
//! reach = "outline"                   # optional: "centre" (the place it stands on) or "outline" (its points)
//! sound = 4                           # optional: the sound of a touch, 0 to 11
//! fades_at = 120                      # optional: the distance past which it is not drawn, 0 for never
//!
//! [[picture]]
//! name = "bark"                       # `<mod id>/bark`
//! file = "pictures/bark.pcx"          # optional: `pictures/<name>.pcx`; `pictures/<name>.png` beside it is
//!                                     # its big picture
//! surface = "gravel"                  # optional: the surface a car drives on, one name for the whole texture or a
//!                                     # list of four for its quarters (see `picture_surface`); none: it is made
//!                                     # like the texture it is chosen as
//! draw = "added"                      # optional: how it is drawn as a face's second texture: "blended",
//!                                     # "shadow" or "added"; none: as the texture it is made like
//! ```
//!
//! A mod may hold nothing else (an asset pack): the mods that use its models and pictures name it in
//! their `depends`. Everything stored names an asset by its id (`mod/name`, in a model's `pictures` a bare name is
//! the mod's own). The game's numbers for them are internal: when the mods in force are set, the ids
//! are sorted and numbered in turn from the start of the free range (`MODEL_KINDS` for models,
//! `PICTURE_NUMBERS` for pictures), so the same mods give the same numbers on every machine, and no
//! number is ever written to a file.
//!
//! A model's faces name their pictures by place in its `pictures` list: a face's texture word is
//! `PICTURE_FLAG | LOCAL_FLAG | place` (the exporter writes it so), and the game puts the number of
//! that picture in its place when the model is read (`Assets::patch_model`). A picture of the game is
//! named as the game's models do, by its number, and passes unchanged.

use super::id::{BadName, ModId, check_name};
use super::picture_surface::Says;
use crate::scene::kind_props::{Hit, Overrides, Props, Reach, SOUNDS};
use serde::Deserialize;
use std::ops::RangeInclusive;

/// The file in a mod that lists its models and pictures.
pub const FILE: &str = "assets.toml";
/// The object kinds added models are numbered from: the kinds the game's files never use (the game
/// reads kinds from 800 on from `files/s/extr`, which its install has none of), to the last the
/// game's table of kind records (what a car hits, how an object is drawn) has a record for.
pub const MODEL_KINDS: RangeInclusive<u32> = 800..=1199;
/// The picture numbers added pictures are numbered from: the game reads pictures from 3000 on from
/// `files/s/extr`, and a texture's place is below 4000.
pub const PICTURE_NUMBERS: RangeInclusive<u32> = 3000..=3999;
/// The most models and the most pictures one mod may add.
pub const MOST_PER_MOD: usize = 256;
/// A face's texture word with this bit set names a picture outright (the game's own models do).
pub const PICTURE_FLAG: u32 = 0x1_0000;
/// With `PICTURE_FLAG`, this bit says the low bits are a place in the model's `pictures` list and not
/// the number of one of the game's pictures (those are below 4000, under this bit).
pub const LOCAL_FLAG: u32 = 0x8000;
/// Where a model file's faces begin after its points (0x2C bytes of header; 12 bytes a point are added).
const MODEL_FACES_AT: usize = 0x2C;
/// The game's folder of the files of added models and pictures.
const GAME_FOLDER: &str = "files/s/extr/";

/// What a model with no `behaves_like` starts from: nothing hit, its outline tried once it is.
pub const PLAIN: Props = Props {
    hit: Hit::None,
    reach: Reach::Outline,
    sound: 0,
    fades_at: 0,
};

/// The folders of a mod's added models and pictures.
pub const MODELS_FOLDER: &str = "models/";
pub const PICTURES_FOLDER: &str = "pictures/";

/// What an id names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Model,
    Picture,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Model => "model",
            Kind::Picture => "picture",
        }
    }
}

/// An id `mod/name`, checked.
pub fn check_id(text: &str) -> Result<(), BadName> {
    let Some((mod_id, name)) = text.split_once('/') else {
        return Err(BadName("an asset's id is `modid/name`; there is no slash"));
    };
    ModId::new(mod_id)?;
    check_name(name)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    #[serde(default)]
    model: Vec<ModelText>,
    #[serde(default)]
    picture: Vec<PictureText>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelText {
    name: String,
    title: Option<String>,
    group: Option<String>,
    file: Option<String>,
    #[serde(default)]
    pictures: Vec<String>,
    behaves_like: Option<u32>,
    hit: Option<Hit>,
    reach: Option<Reach>,
    sound: Option<u32>,
    fades_at: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PictureText {
    name: String,
    title: Option<String>,
    file: Option<String>,
    surface: Option<toml::Value>,
    draw: Option<String>,
}

/// A model a mod adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddedModel {
    pub name: String,
    pub title: String,
    /// The Objects window's group the mod puts it in (none: told by its shape).
    pub group: Option<String>,
    /// The model's file inside the mod (an overlay key).
    pub file: String,
    /// The ids of the pictures its faces name, by place.
    pub pictures: Vec<String>,
    /// The game's object kind whose record it takes.
    pub behaves_like: Option<u32>,
    /// The record's named properties it sets over that record.
    pub props: Overrides,
}

/// A picture a mod adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddedPicture {
    pub name: String,
    pub title: String,
    pub file: String,
    /// The big picture beside it (the same name as a PNG), when the mod has one.
    pub big: Option<String>,
    /// What it says of its texture record: the surface, how it is drawn.
    pub says: Says,
}

/// What a mod adds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub models: Vec<AddedModel>,
    pub pictures: Vec<AddedPicture>,
}

impl Added {
    pub fn is_empty(&self) -> bool {
        self.models.is_empty() && self.pictures.is_empty()
    }

    /// The list `text` is, for the mod `mod_id` whose files (keys) are `keys`: a name that is no
    /// name, a name twice, a file the mod does not hold, a picture listed twice.
    pub fn parse(mod_id: &ModId, text: &str, keys: &[&str]) -> Result<Added, String> {
        let fail = |why: String| format!("{FILE}: {why}");
        super::check_text_size(text, super::MOST_TEXT_BYTES, "the file").map_err(fail)?;
        let file: FileText =
            toml::from_str(text).map_err(|e| fail(super::toml_error::first_line(&e)))?;
        if file.model.len() > MOST_PER_MOD || file.picture.len() > MOST_PER_MOD {
            return Err(fail(format!("more than {MOST_PER_MOD} models or pictures")));
        }
        let has = |key: &str| keys.contains(&key);
        let mut added = Added::default();
        for p in file.picture {
            check_name(&p.name)
                .map_err(|e| fail(format!("the picture {}: {e}", super::clip(&p.name))))?;
            if added.pictures.iter().any(|q| q.name == p.name) {
                return Err(fail(format!("the picture {} is listed twice", p.name)));
            }
            let path = p.file.unwrap_or_else(|| format!("pictures/{}.pcx", p.name));
            let key = super::overlay::key(path.as_bytes()).ok_or_else(|| {
                fail(format!(
                    "the picture {}: {} is no file name",
                    p.name,
                    super::clip(&path)
                ))
            })?;
            if !has(&key) {
                return Err(fail(format!(
                    "the picture {} names {path}, which is not a file of the mod",
                    p.name
                )));
            }
            let big = key
                .rsplit_once('.')
                .map(|(stem, _)| format!("{stem}.png"))
                .filter(|png| *png != key && has(png));
            let says = Says::parse(p.surface.as_ref(), p.draw.as_deref())
                .map_err(|e| fail(format!("the picture {}: {e}", p.name)))?;
            added.pictures.push(AddedPicture {
                says,
                title: title_or(p.title, &p.name).map_err(fail)?,
                name: p.name,
                file: key,
                big,
            });
        }
        for m in file.model {
            check_name(&m.name)
                .map_err(|e| fail(format!("the model {}: {e}", super::clip(&m.name))))?;
            if added.models.iter().any(|q| q.name == m.name) {
                return Err(fail(format!("the model {} is listed twice", m.name)));
            }
            let path = m.file.unwrap_or_else(|| format!("models/{}.ro3", m.name));
            let key = super::overlay::key(path.as_bytes()).ok_or_else(|| {
                fail(format!(
                    "the model {}: {} is no file name",
                    m.name,
                    super::clip(&path)
                ))
            })?;
            if !has(&key) {
                return Err(fail(format!(
                    "the model {} names {path}, which is not a file of the mod",
                    m.name
                )));
            }
            let mut pictures: Vec<String> = Vec::new();
            for picture in m.pictures {
                let id = if picture.contains('/') {
                    picture
                } else {
                    format!("{mod_id}/{picture}")
                };
                check_id(&id).map_err(|e| fail(format!("the model {}: {e}", m.name)))?;
                if pictures.contains(&id) {
                    return Err(fail(format!(
                        "the model {} lists the picture {id} twice",
                        m.name
                    )));
                }
                pictures.push(id);
            }
            if pictures.len() > MOST_PER_MOD {
                return Err(fail(format!(
                    "the model {} lists too many pictures",
                    m.name
                )));
            }
            if let Some(like) = m.behaves_like
                && like >= *MODEL_KINDS.start()
            {
                return Err(fail(format!(
                    "the model {} behaves like object kind {like}, which is not one of the game's (below {})",
                    m.name,
                    MODEL_KINDS.start()
                )));
            }
            let props = Overrides {
                hit: m.hit,
                reach: m.reach,
                sound: m
                    .sound
                    .map(|v| {
                        u8::try_from(v).ok().filter(|&n| n < SOUNDS).ok_or_else(|| {
                            fail(format!(
                                "the model {}: sound {v} is past the game's sounds (0 to {})",
                                m.name,
                                SOUNDS - 1
                            ))
                        })
                    })
                    .transpose()?,
                fades_at: m
                    .fades_at
                    .map(|v| {
                        u16::try_from(v).map_err(|_| {
                            fail(format!(
                                "the model {}: fades_at {v} is past {}",
                                m.name,
                                u16::MAX
                            ))
                        })
                    })
                    .transpose()?,
            };
            // What is named alone (a reach the response lacks) is known before any record is.
            props
                .apply(PLAIN)
                .map_err(|e| fail(format!("the model {}: {e}", m.name)))?;
            added.models.push(AddedModel {
                props,
                behaves_like: m.behaves_like,
                title: title_or(m.title, &m.name).map_err(fail)?,
                group: m
                    .group
                    .map(|g| {
                        crate::stage_edit::object_groups::check_group_name(&g)
                            .map(|()| g)
                            .map_err(|e| fail(format!("the model {}: group: {e}", m.name)))
                    })
                    .transpose()?,
                name: m.name,
                file: key,
                pictures,
            });
        }
        Ok(added)
    }
}

/// The key a line sets (`key = ...`), if it is such a line.
fn key_of(line: &str) -> Option<&str> {
    let (key, _) = line.split_once('=')?;
    let key = key.trim();
    (!key.is_empty() && !key.starts_with('#') && !key.starts_with('[')).then_some(key)
}

/// The part of a line from its comment on (with the blanks before it), if it has one: a `#` outside
/// a string.
fn comment_of(line: &str) -> &str {
    let mut quoted = false;
    for (at, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[line[..at].trim_end().len()..],
            _ => {}
        }
    }
    ""
}

/// The title a listing shows: the one the file gives (plain text, as a mod's name is) or the name.
fn title_or(title: Option<String>, name: &str) -> Result<String, String> {
    match title {
        Some(title) => super::manifest::plain(&title, "title").map(|()| title),
        None => Ok(name.to_owned()),
    }
}

/// The text of a mod's `assets.toml` with the named properties of the model `name` set (the ones
/// `wanted` names) and taken away (the ones it does not): only those lines of that model change, in
/// place; a new key goes after the model's last line. Everything else, comments and order
/// included, stays as written. Refused: a file that is not a list, a model it does not have.
pub fn set_model_props(text: &str, name: &str, wanted: &Overrides) -> Result<String, String> {
    let fail = |why: String| format!("{FILE}: {why}");
    super::check_text_size(text, super::MOST_TEXT_BYTES, "the file").map_err(fail)?;
    let parsed: FileText =
        toml::from_str(text).map_err(|e| fail(super::toml_error::first_line(&e)))?;
    if !parsed.model.iter().any(|m| m.name == name) {
        return Err(fail(format!("there is no model {name}")));
    }
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
    // The model's block: from its header to the next table header.
    let is_header = |l: &str| l.trim_start().starts_with('[');
    let mut found = None;
    let mut at = 0;
    while at < lines.len() {
        if lines[at].trim_start().starts_with("[[model]]") {
            let end = (at + 1..lines.len())
                .find(|&k| is_header(&lines[k]))
                .unwrap_or(lines.len());
            let named = lines[at + 1..end].iter().any(|l| {
                key_of(l) == Some("name")
                    && toml::from_str::<toml::Table>(l)
                        .is_ok_and(|t| t.get("name").and_then(toml::Value::as_str) == Some(name))
            });
            if named {
                found = Some((at, end));
                break;
            }
            at = end;
        } else {
            at += 1;
        }
    }
    let (start, mut end) =
        found.ok_or_else(|| fail(format!("model {name} is not written as a [[model]] table")))?;
    let values: [(&str, Option<String>); 4] = [
        ("hit", wanted.hit.map(|h| format!("\"{}\"", h.name()))),
        ("reach", wanted.reach.map(|r| format!("\"{}\"", r.name()))),
        ("sound", wanted.sound.map(|v| v.to_string())),
        ("fades_at", wanted.fades_at.map(|v| v.to_string())),
    ];
    let mut added: Vec<(&str, String)> = Vec::new();
    for (key, value) in values {
        let place = (start + 1..end).find(|&k| key_of(&lines[k]) == Some(key));
        match (place, value) {
            (Some(k), Some(v)) => {
                let line = &lines[k];
                let indent = &line[..line.len() - line.trim_start().len()];
                let eol = &line[line.trim_end_matches(['\r', '\n']).len()..];
                let body = line.trim_end_matches(['\r', '\n']);
                let comment = comment_of(body);
                lines[k] = format!("{indent}{key} = {v}{comment}{eol}");
            }
            (Some(k), None) => {
                lines.remove(k);
                end -= 1;
            }
            (None, Some(v)) => added.push((key, v)),
            (None, None) => {}
        }
    }
    if !added.is_empty() {
        // After the model's last line that is not blank or a comment.
        let last = (start..end)
            .rev()
            .find(|&k| {
                let t = lines[k].trim();
                !t.is_empty() && !t.starts_with('#')
            })
            .unwrap_or(start);
        let eol = if lines[last].ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        if !lines[last].ends_with('\n') {
            lines[last].push_str(eol);
        }
        for (n, (key, v)) in added.into_iter().enumerate() {
            lines.insert(last + 1 + n, format!("{key} = {v}{eol}"));
        }
    }
    let out = lines.concat();
    // What was written must read back as the model with exactly these properties.
    let back: FileText =
        toml::from_str(&out).map_err(|e| fail(format!("the edit made it unreadable: {e}")))?;
    let model = back
        .model
        .iter()
        .find(|m| m.name == name)
        .ok_or_else(|| fail("the edit lost the model".to_owned()))?;
    let same = model.hit == wanted.hit
        && model.reach == wanted.reach
        && model.sound == wanted.sound.map(u32::from)
        && model.fades_at == wanted.fades_at.map(u32::from);
    if !same {
        return Err(fail(format!(
            "the edit did not give the model {name} the properties asked"
        )));
    }
    Ok(out)
}

/// A model in force, with its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelAsset {
    pub id: String,
    pub mod_id: ModId,
    pub title: String,
    /// The Objects window's group the mod puts it in (none: told by its shape).
    pub group: Option<String>,
    /// The object kind the game loads it as.
    pub kind: u32,
    pub file: String,
    /// The numbers of the pictures its faces name, by place in its list.
    pub pictures: Vec<u32>,
    /// The game's object kind whose record it takes.
    pub behaves_like: Option<u32>,
    /// The record's named properties it sets over that record.
    pub props: Overrides,
}

impl ModelAsset {
    /// `record` (its kind's, after the record `behaves_like` names was copied in) with the named
    /// properties laid over it. Nothing changes when none is named.
    pub fn lay_over(&self, record: &mut [u8]) -> Result<(), String> {
        if self.props.is_empty() {
            return Ok(());
        }
        let mut base = Props::of(record).map_err(|e| e.0.to_owned())?.0;
        if self.behaves_like.is_none() {
            base.reach = PLAIN.reach;
        }
        self.props
            .apply(base)?
            .put(record)
            .map_err(|e| e.0.to_owned())
    }
}

/// A picture in force, with its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureAsset {
    pub id: String,
    pub mod_id: ModId,
    pub title: String,
    pub number: u32,
    pub file: String,
    pub big: Option<String>,
    /// What it says of its texture record: the surface, how it is drawn.
    pub says: Says,
}

/// The models and pictures of the mods in force, numbered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Assets {
    /// Sorted by id, so by number.
    pub models: Vec<ModelAsset>,
    pub pictures: Vec<PictureAsset>,
}

impl Assets {
    /// The assets of `mods` (in order), numbered by their ids' order. Refused, with the first mod
    /// (in order) that cannot be in force and why: an id two mods hold, more assets than numbers
    /// (naming the mods), a picture a model names that no mod in force holds.
    pub fn build(mods: &[(&ModId, &Added)]) -> Result<Assets, (ModId, String)> {
        let mut seen: Vec<(String, &ModId)> = Vec::new();
        let (mut models, mut pictures) = (0usize, 0usize);
        for (id, added) in mods {
            models += added.models.len();
            pictures += added.pictures.len();
            for (what, count, room) in [
                ("models", models, MODEL_KINDS.clone().count()),
                ("pictures", pictures, PICTURE_NUMBERS.clone().count()),
            ] {
                if count > room {
                    let holders: Vec<String> = mods
                        .iter()
                        .filter(|(_, a)| !a.is_empty())
                        .map(|(m, _)| m.to_string())
                        .collect();
                    return Err((
                        (*id).clone(),
                        format!(
                            "adds {what} past the {room} the game has numbers for (the mods in force that add some: {})",
                            holders.join(", ")
                        ),
                    ));
                }
            }
            let names = added
                .models
                .iter()
                .map(|m| m.name.as_str())
                .chain(added.pictures.iter().map(|p| p.name.as_str()));
            for name in names {
                let full = format!("{id}/{name}");
                // A model and a picture may not share a name either: one id names one asset.
                if let Some((_, other)) = seen.iter().find(|(s, _)| *s == full) {
                    return Err((
                        (*id).clone(),
                        format!("holds {full}, which {other} holds too"),
                    ));
                }
                seen.push((full, *id));
            }
        }
        let mut assets = Assets::default();
        for (id, added) in mods {
            for p in &added.pictures {
                assets.pictures.push(PictureAsset {
                    id: format!("{id}/{}", p.name),
                    mod_id: (*id).clone(),
                    title: p.title.clone(),
                    number: 0,
                    file: p.file.clone(),
                    big: p.big.clone(),
                    says: p.says,
                });
            }
            for m in &added.models {
                assets.models.push(ModelAsset {
                    id: format!("{id}/{}", m.name),
                    mod_id: (*id).clone(),
                    title: m.title.clone(),
                    group: m.group.clone(),
                    kind: 0,
                    file: m.file.clone(),
                    pictures: Vec::new(),
                    behaves_like: m.behaves_like,
                    props: m.props,
                });
            }
        }
        assets.pictures.sort_by(|a, b| a.id.cmp(&b.id));
        assets.models.sort_by(|a, b| a.id.cmp(&b.id));
        for (p, number) in assets.pictures.iter_mut().zip(PICTURE_NUMBERS) {
            p.number = number;
        }
        for (m, kind) in assets.models.iter_mut().zip(MODEL_KINDS) {
            m.kind = kind;
        }
        for (id, added) in mods {
            for model in &added.models {
                let own = format!("{id}/{}", model.name);
                let mut pictures = Vec::new();
                for picture in &model.pictures {
                    let number = assets.picture_number(picture).ok_or_else(|| {
                        (
                            (*id).clone(),
                            format!(
                                "the model {own} is drawn with the picture {picture}, which no mod in force holds"
                            ),
                        )
                    })?;
                    pictures.push(number);
                }
                if let Some(m) = assets.models.iter_mut().find(|m| m.id == own) {
                    m.pictures = pictures;
                }
            }
        }
        Ok(assets)
    }

    pub fn is_empty(&self) -> bool {
        self.models.is_empty() && self.pictures.is_empty()
    }

    /// The object kind of the model with this id.
    pub fn model_kind(&self, id: &str) -> Option<u32> {
        self.models.iter().find(|m| m.id == id).map(|m| m.kind)
    }

    /// The number of the picture with this id.
    pub fn picture_number(&self, id: &str) -> Option<u32> {
        self.pictures.iter().find(|p| p.id == id).map(|p| p.number)
    }

    /// The id of the model of object kind `kind`.
    pub fn model_id(&self, kind: u32) -> Option<&str> {
        let place = usize::try_from(kind.checked_sub(*MODEL_KINDS.start())?).ok()?;
        self.models.get(place).map(|m| m.id.as_str())
    }

    /// The id of the picture numbered `number`.
    pub fn picture_id(&self, number: u32) -> Option<&str> {
        let place = usize::try_from(number.checked_sub(*PICTURE_NUMBERS.start())?).ok()?;
        self.pictures.get(place).map(|p| p.id.as_str())
    }

    /// The model file `bytes` of the added model of object kind `kind` with the pictures its faces name by
    /// place in its list (`PICTURE_FLAG | LOCAL_FLAG | place`) named by their numbers. Refused, with the
    /// reason, a face that names a place past the list, or a file cut short. A kind that is no added
    /// model's leaves the bytes as they are.
    pub fn patch_model(&self, kind: u32, bytes: &mut [u8]) -> Result<(), String> {
        let Some(model) = self.model(kind) else {
            return Ok(());
        };
        let word = |bytes: &[u8], at: usize| -> Option<u32> {
            Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
        };
        let cut = || format!("the model {} is cut short", model.id);
        let points = word(bytes, 4).ok_or_else(cut)? as usize;
        let faces = word(bytes, 8).ok_or_else(cut)? as usize;
        let mut at = points
            .checked_mul(12)
            .and_then(|n| n.checked_add(MODEL_FACES_AT))
            .ok_or_else(cut)?;
        for _ in 0..faces {
            let corners = word(bytes, at).ok_or_else(cut)? as usize;
            let texture = word(bytes, at + 4).ok_or_else(cut)?;
            if texture & PICTURE_FLAG != 0 && texture & LOCAL_FLAG != 0 {
                let place = (texture & (LOCAL_FLAG - 1)) as usize;
                let number = *model.pictures.get(place).ok_or_else(|| {
                    format!(
                        "the model {} names its picture {place}, and lists {}",
                        model.id,
                        model.pictures.len()
                    )
                })?;
                let patched = (texture & !(LOCAL_FLAG | (LOCAL_FLAG - 1))) | number;
                bytes[at + 4..at + 8].copy_from_slice(&patched.to_le_bytes());
            }
            at = corners
                .checked_mul(0x10)
                .and_then(|n| n.checked_add(at + 0x10))
                .ok_or_else(cut)?;
        }
        Ok(())
    }

    pub fn model(&self, kind: u32) -> Option<&ModelAsset> {
        let place = usize::try_from(kind.checked_sub(*MODEL_KINDS.start())?).ok()?;
        self.models.get(place)
    }

    /// The files of the game that stand for the mod `mod_id`'s assets: the key the game asks for and
    /// the file of the mod that is read instead.
    pub fn aliases_of(&self, mod_id: &ModId) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for m in self.models.iter().filter(|m| m.mod_id == *mod_id) {
            out.push((format!("{GAME_FOLDER}obj{:04}.ro3", m.kind), m.file.clone()));
        }
        for p in self.pictures.iter().filter(|p| p.mod_id == *mod_id) {
            out.push((
                format!("{GAME_FOLDER}tx{:04}.pcx", p.number),
                p.file.clone(),
            ));
            if let Some(big) = &p.big {
                out.push((format!("{GAME_FOLDER}tx{:04}.png", p.number), big.clone()));
            }
        }
        out
    }

    /// Whether `number` is an object kind added models are numbered from.
    pub fn is_model_kind(number: u32) -> bool {
        MODEL_KINDS.contains(&number)
    }

    /// Whether `number` is a picture number added pictures are numbered from.
    pub fn is_picture_number(number: u32) -> bool {
        PICTURE_NUMBERS.contains(&number)
    }

    /// The number the asset `id` of `kind` has now, or the reason there is none.
    pub fn number_of(&self, kind: Kind, id: &str) -> Result<u32, String> {
        match kind {
            Kind::Model => self.model_kind(id),
            Kind::Picture => self.picture_number(id),
        }
        .ok_or_else(|| format!("the {} {id} is not held by a mod in force", kind.word()))
    }

    /// The id of the asset of `kind` numbered `number`, when it is one (a number outside the added
    /// ones is not).
    pub fn id_of(&self, kind: Kind, number: u32) -> Result<Option<&str>, String> {
        let range = match kind {
            Kind::Model => &MODEL_KINDS,
            Kind::Picture => &PICTURE_NUMBERS,
        };
        if !range.contains(&number) {
            return Ok(None);
        }
        match kind {
            Kind::Model => self.model_id(number),
            Kind::Picture => self.picture_id(number),
        }
        .map(Some)
        .ok_or_else(|| {
            format!(
                "the {} {number} is added, and no mod in force holds it",
                kind.word()
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> ModId {
        ModId::new(s).unwrap()
    }

    fn pack(mod_id: &str, text: &str, keys: &[&str]) -> (ModId, Added) {
        let m = id(mod_id);
        let a = Added::parse(&m, text, keys).unwrap();
        (m, a)
    }

    #[test]
    fn a_picture_may_name_its_surface() {
        let m = id("zed");
        let with = |extra: &str| {
            Added::parse(
                &m,
                &format!("[[picture]]\nname = \"bark\"\n{extra}\n"),
                &KEYS,
            )
        };
        assert_eq!(with("").unwrap().pictures[0].says.surface, None);
        assert_eq!(
            with("surface = \"gravel\"").unwrap().pictures[0]
                .says
                .surface,
            Some([2; 4])
        );
        let four = with("surface = [\"tarmac\", \"tarmac\", \"grass\", \"grass\"]").unwrap();
        assert_eq!(four.pictures[0].says.surface, Some([1, 1, 7, 7]));
        for bad in [
            "surface = \"lava\"",
            "surface = 2",
            "surface = []",
            "surface = [\"mud\", \"mud\"]",
            "surface = [\"mud\", \"mud\", \"mud\", 3]",
            "surface = { a = 1 }",
            "draw = \"lava\"",
            "draw = 2",
            "draw = \"plain\"",
        ] {
            let why = with(bad).unwrap_err();
            assert!(
                why.contains("the picture bark") || why.contains("invalid type"),
                "{bad}: {why}"
            );
        }
        assert_eq!(
            with("draw = \"added\"").unwrap().pictures[0].says,
            Says {
                surface: None,
                draw: Some(crate::mods::picture_surface::Draw::Added)
            }
        );
        let (m2, a) = pack(
            "zed",
            "[[picture]]\nname = \"bark\"\nsurface = \"snow\"\n",
            &KEYS,
        );
        let assets = Assets::build(&[(&m2, &a)]).unwrap();
        assert_eq!(assets.pictures[0].says.surface, Some([4; 4]));
    }

    #[test]
    fn a_model_may_name_its_objects_window_group() {
        let m = id("zed");
        let with = |extra: &str| {
            Added::parse(&m, &format!("[[model]]\nname = \"post\"\n{extra}\n"), &KEYS)
        };
        assert_eq!(with("").unwrap().models[0].group, None);
        assert_eq!(
            with("group = \"Tractors\"").unwrap().models[0]
                .group
                .as_deref(),
            Some("Tractors")
        );
        for bad in [
            "group = \"\"",
            "group = \"a/b\"",
            "group = \" x\"",
            "group = 3",
        ] {
            assert!(with(bad).is_err(), "{bad}");
        }
        let (m2, a) = pack(
            "zed",
            "[[model]]\nname = \"post\"\ngroup = \"Boats\"\n",
            &KEYS,
        );
        let assets = Assets::build(&[(&m2, &a)]).unwrap();
        assert_eq!(assets.models[0].group.as_deref(), Some("Boats"));
    }

    #[test]
    fn named_properties_are_read_checked_and_laid_over_a_record() {
        let m = id("zed");
        let with = |extra: &str| {
            Added::parse(&m, &format!("[[model]]\nname = \"post\"\n{extra}\n"), &KEYS)
        };
        let a = with("hit = \"shakes\"\nsound = 4\nfades_at = 120").unwrap();
        let p = a.models[0].props;
        assert_eq!(
            (p.hit, p.reach, p.sound, p.fades_at),
            (Some(Hit::Shakes), None, Some(4), Some(120))
        );
        for bad in [
            "hit = \"explodes\"",
            "sound = 12",
            "fades_at = 70000",
            "hit = \"falls\"\nreach = \"outline\"",
        ] {
            assert!(with(bad).is_err(), "{bad}");
        }
        let asset = |behaves_like, text: &str| {
            let a = with(text).unwrap();
            ModelAsset {
                id: "zed/post".into(),
                mod_id: m.clone(),
                title: String::new(),
                group: None,
                kind: 800,
                file: a.models[0].file.clone(),
                pictures: Vec::new(),
                behaves_like,
                props: a.models[0].props,
            }
        };
        // From a plain default a response takes the outline.
        let mut record = [0u8; 0x80];
        asset(None, "hit = \"solid\"")
            .lay_over(&mut record)
            .unwrap();
        assert_eq!(record[0x1C], 5);
        // From a kind's record the reach it had stays when the new response has it.
        let mut record = [0u8; 0x80];
        record[0x1C] = 10;
        record[0x24] = 0x10;
        asset(Some(1), "hit = \"shakes\"\nsound = 2")
            .lay_over(&mut record)
            .unwrap();
        assert_eq!((record[0x1C], record[0x24]), (3, 0x12));
        // Nothing named: nothing changes.
        let mut record = [7u8; 0x80];
        asset(Some(1), "").lay_over(&mut record).unwrap();
        assert_eq!(record, [7u8; 0x80]);
    }

    #[test]
    fn the_named_properties_change_only_the_models_own_lines() {
        let text = "# my pack\n\n[[model]]  # first\nname = \"a\"\n# how it is hit\nhit = \"solid\"  # a wall\nsound = 3\npictures = [\n  \"x\", # the skin\n]\n\n# the second\n[[model]]\nname = \"b\"\nhit = \"none\"\n";
        let wanted = Overrides {
            hit: Some(Hit::Shakes),
            fades_at: Some(90),
            ..Default::default()
        };
        let out = set_model_props(text, "a", &wanted).unwrap();
        let expected = "# my pack\n\n[[model]]  # first\nname = \"a\"\n# how it is hit\nhit = \"shakes\"  # a wall\npictures = [\n  \"x\", # the skin\n]\nfades_at = 90\n\n# the second\n[[model]]\nname = \"b\"\nhit = \"none\"\n";
        assert_eq!(out, expected);
        // The other model is edited as well, and the first stays.
        let b = Overrides {
            hit: Some(Hit::Solid),
            sound: Some(2),
            ..Default::default()
        };
        let both = set_model_props(&out, "b", &b).unwrap();
        assert!(both.starts_with(&expected[..expected.len() - "hit = \"none\"\n".len()]));
        assert!(both.ends_with("hit = \"solid\"\nsound = 2\n"));
        assert!(set_model_props(text, "c", &wanted).is_err());
        // A file with no final newline gets one only where a line is added.
        let bare = set_model_props("[[model]]\nname = \"a\"", "a", &wanted).unwrap();
        assert_eq!(
            bare,
            "[[model]]\nname = \"a\"\nhit = \"shakes\"\nfades_at = 90\n"
        );
    }

    const KEYS: [&str; 4] = [
        "models/post.ro3",
        "pictures/bark.pcx",
        "pictures/bark.png",
        "pictures/leaf.pcx",
    ];
    const TEXT: &str = "[[model]]\nname = \"post\"\npictures = [\"bark\"]\n[[picture]]\nname = \"bark\"\n[[picture]]\nname = \"leaf\"\n";

    #[test]
    fn a_list_is_read_with_default_files_and_a_big_picture() {
        let (_, a) = pack("zed", TEXT, &KEYS);
        assert_eq!(a.models[0].file, "models/post.ro3");
        assert_eq!(a.models[0].pictures, ["zed/bark"]);
        assert_eq!(a.pictures[0].big.as_deref(), Some("pictures/bark.png"));
        assert_eq!(a.pictures[1].big, None);
        let m = id("zed");
        assert!(Added::parse(&m, TEXT, &KEYS[..1]).is_err());
        assert!(Added::parse(&m, "[[picture]]\nname = \"A\"\n", &KEYS).is_err());
        assert!(
            Added::parse(
                &m,
                "[[model]]\nname = \"post\"\npictures = [\"x\", \"zed/x\"]\n",
                &KEYS
            )
            .is_err()
        );
        assert!(Added::parse(&m, "[[model]]\nname = \"post\"\nbad = 1\n", &KEYS).is_err());
    }

    #[test]
    fn numbers_follow_the_sorted_ids_whatever_the_mods_order() {
        let (a, aa) = pack("zed", TEXT, &KEYS);
        let (b, ba) = pack(
            "amy",
            "[[picture]]\nname = \"rock\"\nfile = \"pictures/leaf.pcx\"\n",
            &KEYS,
        );
        let one = Assets::build(&[(&a, &aa), (&b, &ba)]).unwrap();
        let other = Assets::build(&[(&b, &ba), (&a, &aa)]).unwrap();
        assert_eq!(one, other);
        let ids: Vec<_> = one
            .pictures
            .iter()
            .map(|p| (p.id.as_str(), p.number))
            .collect();
        assert_eq!(
            ids,
            [("amy/rock", 3000), ("zed/bark", 3001), ("zed/leaf", 3002)]
        );
        assert_eq!(one.model_kind("zed/post"), Some(800));
        assert_eq!(one.models[0].pictures, [3001]);
        assert_eq!(one.picture_id(3002), Some("zed/leaf"));
        assert_eq!(one.id_of(Kind::Picture, 12), Ok(None));
        assert!(one.id_of(Kind::Picture, 3500).is_err());
        let mut keys: Vec<_> = one.aliases_of(&a).into_iter().map(|(k, _)| k).collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "files/s/extr/obj0800.ro3",
                "files/s/extr/tx3001.pcx",
                "files/s/extr/tx3001.png",
                "files/s/extr/tx3002.pcx"
            ]
        );
    }

    #[test]
    fn a_models_faces_name_its_pictures_by_place_and_get_their_numbers() {
        let (a, aa) = pack("zed", TEXT, &KEYS);
        let assets = Assets::build(&[(&a, &aa)]).unwrap();
        // One point, two faces of one corner: a place in the list, and a game picture.
        let mut file = vec![0u8; 0x2C + 12 + 2 * (0x10 + 0x10)];
        file[4..8].copy_from_slice(&1u32.to_le_bytes());
        file[8..12].copy_from_slice(&2u32.to_le_bytes());
        let first = 0x2C + 12;
        for (n, texture) in [PICTURE_FLAG | LOCAL_FLAG, PICTURE_FLAG | 125]
            .into_iter()
            .enumerate()
        {
            let at = first + n * 0x20;
            file[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
            file[at + 4..at + 8].copy_from_slice(&texture.to_le_bytes());
        }
        let mut patched = file.clone();
        assets.patch_model(800, &mut patched).unwrap();
        let read = |b: &[u8], at: usize| u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap());
        assert_eq!(read(&patched, first), PICTURE_FLAG | 3000);
        assert_eq!(read(&patched, first + 0x20), PICTURE_FLAG | 125);
        // A kind that is no added model's, and a place past the list.
        let mut same = file.clone();
        assets.patch_model(5, &mut same).unwrap();
        assert_eq!(same, file);
        let mut past = file.clone();
        past[first + 4..first + 8].copy_from_slice(&(PICTURE_FLAG | LOCAL_FLAG | 3).to_le_bytes());
        assert!(assets.patch_model(800, &mut past).is_err());
        assert!(assets.patch_model(800, &mut file[..20]).is_err());
    }

    #[test]
    fn a_picture_nobody_holds_refuses_its_mod() {
        let (a, aa) = pack("zed", TEXT, &KEYS);
        let e = Assets::build(&[(
            &a,
            &Added {
                pictures: Vec::new(),
                ..aa
            },
        )])
        .unwrap_err();
        assert_eq!(e.0, a);
        assert!(e.1.contains("zed/bark"), "{}", e.1);
    }

    #[test]
    fn too_many_assets_name_the_mod_that_does_not_fit() {
        let many: String = (0..=255)
            .map(|n| format!("[[picture]]\nname = \"p{n}\"\nfile = \"pictures/leaf.pcx\"\n"))
            .collect();
        let packs: Vec<(ModId, Added)> = (0..5)
            .map(|n| pack(&format!("m{n}"), &many, &KEYS))
            .collect();
        let refs: Vec<(&ModId, &Added)> = packs.iter().map(|(m, a)| (m, a)).collect();
        assert!(Assets::build(&refs[..3]).is_ok());
        let e = Assets::build(&refs).unwrap_err();
        assert_eq!(e.0.as_str(), "m3");
        assert!(e.1.contains("m0") && e.1.contains("m4"), "{}", e.1);
    }
}
