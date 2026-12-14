//! Looks of streams: the pictures of a stream's water, bed and banks, each a run laid in turn along
//! the stream (`stream::Stream`), named as a whole. The program brings the looks of the game's own
//! streams and canals; a road look (`road_preset`) lays on one part of a stream as well.

use super::EditError;
use super::road_preset::RoadPreset;
use super::stream::{Stream, StreamPart};
use super::wall_preset::{Picture, Slot, missing_of};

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

impl StreamLook {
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

    /// Why the look is not one that can be laid, if it is not.
    pub fn check(&self) -> Result<(), EditError> {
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
