//! Looks of streams: the pictures of a stream's water, bed and banks, each a run laid in turn along
//! the stream (`stream::Stream`), named as a whole. The program brings the looks of the game's own
//! streams and canals; a road look (`road_preset`) lays on one part of a stream as well.
//!
//! The player's own looks are kept in `var/rc2k_stream_presets.toml` (a file of its own, as the wall
//! and road presets have), a picture named as the road presets name theirs (`game:` and the texture
//! number, or `added:mod/picture`); a mod ships its looks as `[[stream]]` in its `presets.toml`:
//!
//! ```toml
//! format = 1
//!
//! [[look]]
//! name = "Brook"
//! water = [{ texture = "game:6801" }]
//! bed = [{ texture = "game:6801" }]
//! banks = [{ texture = "game:5824" }, { texture = "added:mymod/moss" }]
//! ```

use super::EditError;
use super::placement::Record;
use super::preset_list::{self, Named};
use super::road_preset::RoadPreset;
use super::stream::{Stream, StreamPart};
use super::texture_sets::TextureId;
pub use super::wall_preset::{MOST_BYTES, MOST_PRESETS};
use super::wall_preset::{Picture, PictureText, Slot, check_name, missing_of};
use serde::{Deserialize, Serialize};

/// The file's format.
pub const FORMAT: u32 = 1;

/// A look of a whole stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamLook {
    pub name: String,
    /// The water's pictures, along the stream.
    pub water: Vec<Picture>,
    /// The bed's.
    pub bed: Vec<Picture>,
    /// The banks'.
    pub banks: Vec<Picture>,
}

impl Named for StreamLook {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_owned();
    }
}

impl StreamLook {
    /// The look `stream`'s water, bed and banks make, called `name`: `picture_of` says what a texture
    /// of the stage is (its kind and record), or why it cannot be kept. A part with no picture of its
    /// own (the water's none chosen, the ground's own) is refused, naming the part.
    pub fn of_stream(
        name: &str,
        stream: &Stream,
        picture_of: &dyn Fn(u16) -> Result<(TextureId, Option<Record>), String>,
    ) -> Result<Self, EditError> {
        let mut parts: [Vec<Picture>; 3] = Default::default();
        for (part, pictures) in StreamPart::ALL.into_iter().zip(&mut parts) {
            let (look, run) = stream.part(part);
            if look.texture == 0 {
                return Err(EditError::new(format!(
                    "the stream's {} have no picture of their own to keep",
                    part.name()
                )));
            }
            for texture in run.textures(look.texture) {
                let (id, record) = picture_of(texture).map_err(|why| {
                    EditError::new(format!("the stream's {}: {why}", part.name()))
                })?;
                pictures.push(Picture {
                    texture: id,
                    record,
                    order: 0,
                });
            }
        }
        let [water, bed, banks] = parts;
        let look = Self {
            name: name.to_owned(),
            water,
            bed,
            banks,
        };
        look.check()?;
        Ok(look)
    }

    /// The pictures of `part`, as a road look of that name (what lays along one part).
    pub fn part(&self, part: StreamPart) -> RoadPreset {
        RoadPreset {
            name: self.name.clone(),
            order: None,
            pictures: match part {
                StreamPart::Water => self.water.clone(),
                StreamPart::Bed => self.bed.clone(),
                StreamPart::Banks => self.banks.clone(),
            },
        }
    }

    /// Why the look is not one that can be kept or laid, if it is not.
    pub fn check(&self) -> Result<(), EditError> {
        check_name(&self.name)?;
        StreamPart::ALL
            .iter()
            .try_for_each(|&part| self.part(part).check())
    }

    /// The look's pictures once each (water, then bed, then banks), as a road look to show it by.
    pub fn overview(&self) -> RoadPreset {
        let mut pictures: Vec<Picture> = Vec::new();
        for picture in self.water.iter().chain(&self.bed).chain(&self.banks) {
            if !pictures.contains(picture) {
                pictures.push(picture.clone());
            }
        }
        RoadPreset {
            name: self.name.clone(),
            order: None,
            pictures,
        }
    }

    /// The pictures the look has that `table` has no texture for, each once.
    pub fn missing(&self, table: &[Slot]) -> Vec<Picture> {
        missing_of(self.water.iter().chain(&self.bed).chain(&self.banks), table)
    }

    /// `stream` with its water, bed and banks laid as the look says, the pictures numbered by
    /// `table` (the kinds of its faces stay). Refused, naming the picture, when `table` lacks one
    /// (add it first: `missing`).
    pub fn laid_on(&self, stream: Stream, table: &[Slot]) -> Result<Stream, EditError> {
        self.check()?;
        let mut laid = stream;
        for part in StreamPart::ALL {
            let textures = self.part(part).textures_in(table)?;
            laid = laid.with_textures(part, &textures)?;
        }
        Ok(laid)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default)]
    look: Vec<StreamText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StreamText {
    name: String,
    water: Vec<PictureText>,
    bed: Vec<PictureText>,
    banks: Vec<PictureText>,
}

/// The look a file's text holds, checked.
pub(super) fn read_look(p: StreamText) -> Result<StreamLook, EditError> {
    let read = |list: &[PictureText]| -> Result<Vec<Picture>, EditError> {
        list.iter().map(|c| c.read(&p.name)).collect()
    };
    let look = StreamLook {
        water: read(&p.water)?,
        bed: read(&p.bed)?,
        banks: read(&p.banks)?,
        name: p.name,
    };
    look.check()?;
    Ok(look)
}

/// The text of `look` as a file keeps it.
pub(super) fn look_text(look: &StreamLook) -> StreamText {
    let text = |list: &[Picture]| list.iter().map(PictureText::of).collect();
    StreamText {
        name: look.name.clone(),
        water: text(&look.water),
        bed: text(&look.bed),
        banks: text(&look.banks),
    }
}

/// The player's stream looks, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StreamLookFile {
    pub looks: Vec<StreamLook>,
}

impl StreamLookFile {
    /// The file's text read, or why it is refused (damaged, too large, another format, a name
    /// twice, a look that cannot be laid).
    pub fn parse(text: &str) -> Result<Self, EditError> {
        if text.len() > MOST_BYTES {
            return Err(EditError::new("the stream looks file is too large"));
        }
        let file: FileText = toml::from_str(text).map_err(|e| {
            EditError::new(format!(
                "the stream looks file: {}",
                crate::mods::toml_error::located(&e, text)
            ))
        })?;
        if file.format != FORMAT {
            return Err(EditError::new(format!(
                "the stream looks file is of format {}, this program reads format {FORMAT}",
                file.format
            )));
        }
        if file.look.len() > MOST_PRESETS {
            return Err(EditError::new(format!(
                "the stream looks file has more than {MOST_PRESETS} looks"
            )));
        }
        let mut looks: Vec<StreamLook> = Vec::with_capacity(file.look.len());
        for p in file.look {
            let look = read_look(p)?;
            if looks.iter().any(|k| k.name == look.name) {
                return Err(EditError::new(format!(
                    "the stream looks file has the look \"{}\" twice",
                    look.name
                )));
            }
            looks.push(look);
        }
        Ok(Self { looks })
    }

    /// The file's text. An error is returned, never an empty text that would be written over the
    /// player's file.
    pub fn to_text(&self) -> Result<String, EditError> {
        let file = FileText {
            format: FORMAT,
            look: self.looks.iter().map(look_text).collect(),
        };
        let body = toml::to_string(&file)
            .map_err(|e| EditError::new(format!("the looks cannot be written as text: {e}")))?;
        Ok(format!(
            "# The stage editor's own stream looks (the Lines tool).\n{body}"
        ))
    }

    /// `look` kept (a new name). Refused when the name is taken, the file is full or the look is
    /// not valid.
    pub fn add(&mut self, look: StreamLook) -> Result<(), EditError> {
        look.check()?;
        preset_list::add(&mut self.looks, look, MOST_PRESETS)
    }

    /// Look `at` called `name`.
    pub fn rename(&mut self, at: usize, name: &str) -> Result<(), EditError> {
        preset_list::rename(&mut self.looks, at, name)
    }

    /// Look `at` taken away.
    pub fn delete(&mut self, at: usize) -> Result<StreamLook, EditError> {
        preset_list::delete(&mut self.looks, at)
    }
}

/// A look of the game's own pictures (kinds, in order along the stream) for each part.
fn game_look(name: &str, water: &[u32], bed: &[u32], banks: &[u32]) -> StreamLook {
    let pictures = |kinds: &[u32]| kinds.iter().map(|&k| Picture::game(k)).collect();
    StreamLook {
        name: name.to_owned(),
        water: pictures(water),
        bed: pictures(bed),
        banks: pictures(banks),
    }
}

/// The looks of the game's own streams, found by looking at what lies by the faces its stages take as
/// wet (the water) and above or below them (the banks and the bed): each picture is the game's own
/// texture, which a stage lacking it gets added.
pub fn built_in_stream() -> Vec<StreamLook> {
    vec![
        // Stages 63 and 66 (some 6000 faces of banks beside 600 of bed and water), and stages 61 and
        // 64 with banks of the water's picture.
        game_look("Stream with stony banks", &[6801], &[6801], &[5824]),
        game_look("Stream, one picture", &[6801], &[6801], &[6801]),
        // Stage 72: a canal whose banks are two pictures in turn.
        game_look("Canal with walls", &[11492], &[11492], &[305, 306]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(kinds: &[u32]) -> Vec<Slot> {
        std::iter::once(0)
            .chain(kinds.iter().copied())
            .map(Slot::game)
            .collect()
    }

    #[test]
    fn every_built_in_stream_look_is_valid_named_once_and_of_the_games_pictures() {
        let all = built_in_stream();
        assert!(all.len() >= 3);
        for look in &all {
            look.check()
                .unwrap_or_else(|e| panic!("{}: {}", look.name, e.0));
            assert!(
                look.overview()
                    .pictures
                    .iter()
                    .all(|p| p.kind().is_some() && p.record.is_none())
            );
        }
        let mut names: Vec<&str> = all.iter().map(|l| l.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len());
    }

    fn brook() -> StreamLook {
        StreamLook {
            name: "Brook".to_owned(),
            water: vec![Picture::game(6801)],
            bed: vec![Picture::game(6801)],
            banks: vec![Picture::game(5824), Picture::game(305)],
        }
    }

    #[test]
    fn a_stream_becomes_a_look_and_back_by_what_its_pictures_are() {
        let stage = table(&[6801, 5824, 305]);
        let picture_of = |t: u16| -> Result<_, String> {
            let slot = &stage[usize::from(t)];
            Ok((TextureId::Game(slot.kind), slot.record))
        };
        let laid = brook().laid_on(Stream::default(), &stage).unwrap();
        let kept = StreamLook::of_stream("Brook", &laid, &picture_of).unwrap();
        assert_eq!(kept, brook());
        // A stream whose water has no picture chosen has nothing to keep.
        let why = StreamLook::of_stream("Dry", &Stream::default(), &picture_of)
            .unwrap_err()
            .0;
        assert!(why.contains("water"), "{why}");
        // A picture that cannot be kept is refused naming the part.
        let why = StreamLook::of_stream("Bad", &laid, &|_| Err("no".to_owned()))
            .unwrap_err()
            .0;
        assert!(why.contains("stream's water: no"), "{why}");
    }

    #[test]
    fn the_players_file_round_trips_and_refuses_with_reasons() {
        let mut file = StreamLookFile::default();
        file.add(brook()).unwrap();
        let mut second = brook();
        second.name = "Brook 2".to_owned();
        second.banks = vec![Picture::game(5824)];
        file.add(second).unwrap();
        let text = file.to_text().unwrap();
        assert_eq!(StreamLookFile::parse(&text).unwrap(), file);
        assert!(file.add(brook()).unwrap_err().0.contains("already"));
        file.rename(1, "River").unwrap();
        assert!(file.rename(1, "Brook").unwrap_err().0.contains("already"));
        assert_eq!(file.delete(0).unwrap().name, "Brook");
        assert!(file.delete(5).is_err());
        assert_eq!(file.looks.len(), 1);

        let refuse = |text: &str, why: &str| {
            let got = StreamLookFile::parse(text).unwrap_err().0;
            assert!(got.contains(why), "wanted {why:?}: {got}");
        };
        refuse("format = 9\n", "format 9");
        refuse(&text.replace("format = 1", "flavour = 1"), "flavour");
        refuse(
            &text.replace("[[look]]", "[[look]]\nflavour = 1"),
            "flavour",
        );
        refuse(&text.replace("Brook 2", "Brook"), "twice");
        let by_hand = |water: &str, banks: &str| {
            format!(
                "format = 1\n[[look]]\nname = \"A\"\nwater = {water}\nbed = [{{ texture = \"game:1\" }}]\nbanks = {banks}\n"
            )
        };
        let one = "[{ texture = \"game:1\" }]";
        StreamLookFile::parse(&by_hand(one, one)).unwrap();
        refuse(
            &by_hand(one, "[{ texture = \"mod:a:b:2\" }]"),
            "stage's own",
        );
        refuse(&by_hand("[]", one), "run");
        refuse(&"x".repeat(MOST_BYTES + 1), "too large");
    }

    #[test]
    fn a_look_lays_all_three_parts_with_the_stage_s_textures_and_names_what_it_lacks() {
        let canal = built_in_stream()
            .into_iter()
            .find(|l| l.name == "Canal with walls")
            .unwrap();
        let lacking = table(&[11492]);
        let missing = canal.missing(&lacking);
        assert_eq!(missing.len(), 2);
        assert!(
            canal
                .laid_on(Stream::default(), &lacking)
                .unwrap_err()
                .0
                .contains("no texture")
        );
        let full = table(&[11492, 305, 306]);
        assert!(canal.missing(&full).is_empty());
        let laid = canal.laid_on(Stream::default(), &full).unwrap();
        assert_eq!(laid.water.texture, 1);
        assert_eq!(laid.bed.texture, 1);
        assert_eq!(laid.banks_look().texture, 2);
        assert_eq!(laid.banks_run().textures(2), vec![2, 3]);
    }
}
