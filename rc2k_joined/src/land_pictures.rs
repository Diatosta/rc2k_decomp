//! The pictures of the land beyond the road's walls. The roads' faces out there are large (the
//! backdrop's gap is 6 m across, the hills 40 m), and a face shows one picture stretched over the
//! whole of it, so they are laid again from the world: each such face takes a texture entry of its
//! own that lays the same picture over the ground at the size the stages' land has, repeating
//! mirrored in the picture's place (`rc2k_core::stage_edit::land_repeat`). The faces keep their
//! corners; only the texture entry they name (which the course's table then holds a record for)
//! changes.

use super::BuildError;
use super::course::{FaceBytes, MOST_TEXTURES, second_texture_of, set_textures, texture_of};
use super::entries::TextureEntry;
use super::game;
use rc2k_roadkit::cheap::Map as HashMap;
use rc2k_roadkit::land_repeat::{self, LAND_PICTURE_METRES, Record};

/// The first entry of the table an entry with a record of its own goes in (the stage's own entries
/// are the first 256).
const FIRST_ADDED: usize = 256;

/// The game's records of the texture kinds (its course info).
#[derive(Clone, Debug, Default)]
pub struct KindRecords {
    info: Vec<u8>,
}

impl KindRecords {
    /// No records: nothing is laid again.
    pub fn none() -> Self {
        Self::default()
    }

    /// The records of the game's three info files (`files/a/textinfo`, `files/m/markinfo`,
    /// `files/b/textinfo`).
    pub fn of_files(texture_a: &[u8], marks: &[u8], texture_b: &[u8]) -> Self {
        Self {
            info: game::course_info(texture_a, marks, texture_b),
        }
    }

    /// The record of texture kind `kind`: None where the info has none (a kind past it, or a
    /// record of zeros, a picture a stage brings itself).
    pub fn record(&self, kind: u32) -> Option<Record> {
        let at = usize::try_from(kind).ok()?.checked_mul(game::KIND_RECORD)?;
        let bytes = self.info.get(at..at.checked_add(game::KIND_RECORD)?)?;
        let record: Record = bytes.try_into().ok()?;
        record.iter().any(|&b| b != 0).then_some(record)
    }
}

/// What laying the land's pictures again did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    /// How many faces took entries of their own.
    pub faces: usize,
    /// The records the new entries have (the table's entry, its record).
    pub records: Vec<(u32, Box<Record>)>,
    /// How many faces kept their picture: its kind has no record, is animated, or cannot repeat.
    pub kept: usize,
}

/// The entry of `table` that lays entry `entry`'s picture from the world, made at the table's
/// end when there is none yet (`made`: the entries made, by the picture's kind, tint and record).
/// None where the entry's picture is left as it is.
fn laid_entry(
    entry: u16,
    table: &mut Vec<TextureEntry>,
    made: &mut HashMap<(u32, u32, Record), u16>,
    laid: &mut Laid,
    kinds: &KindRecords,
) -> Result<Option<u16>, BuildError> {
    if entry == 0 {
        return Ok(None);
    }
    let Some(&source) = table.get(usize::from(entry)) else {
        return Ok(None);
    };
    if source.speed != 0 || source.frames.iter().any(|&f| f != 0) {
        return Ok(None);
    }
    let Some(record) = kinds.record(source.number) else {
        return Ok(None);
    };
    // A picture that is laid already, has no size or does not divide the page stays as it is.
    // A picture that is laid already, has no size or does not divide the page stays as it is.
    let Ok(record) = land_repeat::repeated_over_land(&record, LAND_PICTURE_METRES) else {
        return Ok(None);
    };
    if let Some(&at) = made.get(&(source.number, source.tint, record)) {
        return Ok(Some(at));
    }
    let at = table.len().max(FIRST_ADDED);
    if at >= MOST_TEXTURES {
        return Err(BuildError::new(format!(
            "the course's table has room for {MOST_TEXTURES} textures, the land's pictures need more"
        )));
    }
    table.resize(at, TextureEntry::default());
    table.push(TextureEntry {
        number: source.number,
        tint: source.tint,
        ..TextureEntry::default()
    });
    let at16 = u16::try_from(at).map_err(|_| BuildError::new("a texture entry past 65535"))?;
    made.insert((source.number, source.tint, record), at16);
    laid.records.push((u32::from(at16), Box::new(record)));
    Ok(Some(at16))
}

/// Gives the faces `land` (numbers of `faces`) entries of their own that lay their pictures from
/// the world at the size of the stages' land; the entries go at the end of `table`.
pub fn lay_again(
    faces: &mut [FaceBytes],
    land: &[usize],
    table: &mut Vec<TextureEntry>,
    kinds: &KindRecords,
) -> Result<Laid, BuildError> {
    let mut laid = Laid::default();
    let mut made = HashMap::default();
    for &n in land {
        let face = &mut faces[n];
        let (first, second) = (texture_of(face), second_texture_of(face));
        let new_first = laid_entry(first, table, &mut made, &mut laid, kinds)?;
        let new_second = laid_entry(second, table, &mut made, &mut laid, kinds)?;
        if new_first.is_none() && new_second.is_none() {
            laid.kept += 1;
            continue;
        }
        set_textures(
            face,
            new_first.unwrap_or(first),
            new_second.unwrap_or(second),
        );
        laid.faces += 1;
    }
    Ok(laid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, set_dword};

    /// The kinds' records: kind 5 is a picture of 128 pixels at the page's first quarter, kind 6 has
    /// none.
    fn kinds() -> KindRecords {
        let mut info = vec![0u8; game::INFO_SIZE];
        let at = 5 * game::KIND_RECORD;
        for (c, (u, v)) in [(0u16, 0u16), (0x7FFF, 0), (0, 0x7FFF), (0x7FFF, 0x7FFF)]
            .into_iter()
            .enumerate()
        {
            info[at + 4 * c..at + 4 * c + 2].copy_from_slice(&u.to_le_bytes());
            info[at + 4 * c + 2..at + 4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        KindRecords { info }
    }

    fn face(first: u8) -> FaceBytes {
        let mut f = [0u8; FACE];
        f[1] = first;
        set_dword(&mut f, 4, 0);
        f
    }

    fn table() -> Vec<TextureEntry> {
        let entry = |number| TextureEntry {
            number,
            ..TextureEntry::default()
        };
        vec![entry(0), entry(5), entry(6), entry(5)]
    }

    #[test]
    fn faces_of_one_picture_share_the_entry_made_for_it() {
        let mut faces = vec![face(1), face(1), face(3)];
        let mut table = table();
        let laid = lay_again(&mut faces, &[0, 1, 2], &mut table, &kinds()).unwrap();
        assert_eq!(laid.faces, 3);
        assert_eq!(laid.kept, 0);
        // Entries 1 and 3 are two entries of one kind with one tint: one new entry.
        assert_eq!(table.len(), FIRST_ADDED + 1);
        assert_eq!(laid.records.len(), 1);
        assert_eq!(laid.records[0].0, FIRST_ADDED as u32);
        for f in &faces {
            assert_eq!(texture_of(f), FIRST_ADDED as u16);
        }
        assert_eq!(table[FIRST_ADDED].number, 5);
    }

    #[test]
    fn a_kind_without_a_record_keeps_its_picture() {
        let mut faces = vec![face(2)];
        let mut table = table();
        let laid = lay_again(&mut faces, &[0], &mut table, &kinds()).unwrap();
        assert_eq!((laid.faces, laid.kept), (0, 1));
        assert_eq!(texture_of(&faces[0]), 2);
        assert_eq!(table.len(), 4);
    }

    #[test]
    fn faces_not_named_are_not_changed() {
        let mut faces = vec![face(1), face(1)];
        let mut table = table();
        lay_again(&mut faces, &[1], &mut table, &kinds()).unwrap();
        assert_eq!(texture_of(&faces[0]), 1);
        assert_eq!(texture_of(&faces[1]), FIRST_ADDED as u16);
    }

    #[test]
    fn an_animated_entry_keeps_its_picture() {
        let mut table = table();
        table[1].speed = 2;
        let mut faces = vec![face(1)];
        let laid = lay_again(&mut faces, &[0], &mut table, &kinds()).unwrap();
        assert_eq!(laid.kept, 1);
    }

    /// A record whose picture is `size` pixels across from (`u`, `v`) pixels.
    fn picture(u: u16, v: u16, size: u16) -> Record {
        // In 256ths of a pixel; a picture reaching the page's far edge ends on the last unit, so
        // the sums are made wider than the record's fields.
        let unit = |pixels: u16, extra: u16| {
            u16::try_from(u32::from(pixels) * 256 + u32::from(extra) * 256 - u32::from(extra > 0))
                .unwrap()
        };
        let (u0, v0) = (unit(u, 0), unit(v, 0));
        let (u1, v1) = (unit(u, size), unit(v, size));
        let mut record = [0u8; 0x80];
        for (c, (u, v)) in [(u0, v0), (u1, v0), (u0, v1), (u1, v1)]
            .into_iter()
            .enumerate()
        {
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        record
    }

    /// The record the stage editor makes of the same wish ("Lay from above" at the scale, then
    /// "Mirrored repeat"), which the game's renderers read.
    #[test]
    fn the_record_is_what_the_stage_editors_rules_make() {
        use rc2k_core::stage_edit::placement as editor;
        for (u, v, size) in [(0, 0, 128), (128, 128, 128), (0, 128, 64), (0, 0, 256)] {
            let own = picture(u, v, size);
            let ours = land_repeat::repeated_over_land(&own, LAND_PICTURE_METRES).unwrap();
            let place = editor::place_of(&own);
            let (mapping, _) = editor::mapping_near(f64::from(size) / LAND_PICTURE_METRES);
            let laid = editor::laid_from_above(own, mapping, place);
            let across = editor::with_mirrored(laid, editor::MirrorAxis::Across, true, place);
            let theirs = editor::with_mirrored(across, editor::MirrorAxis::UpDown, true, place);
            assert_eq!(ours, theirs, "{size}");
            assert!(editor::is_mirrored(&ours, editor::MirrorAxis::Across));
            assert!(editor::is_mirrored(&ours, editor::MirrorAxis::UpDown));
            assert_eq!(editor::pixels_per_metre(&ours), Some(u32::from(size) / 8));
        }
    }

    /// A face 40 m long over a picture that covers 8 m takes five pictures' coordinates along it,
    /// and one across it 8 m wide, as the renderers lay a face's corners from the world.
    #[test]
    fn a_large_face_takes_the_picture_as_often_as_it_is_long() {
        use rc2k_core::draw_calls::texture_window::{self, MIRROR_U_BIT, MIRROR_V_BIT};
        use rc2k_core::race::faces::{TextureInfo, texture_coordinates};
        let record = land_repeat::repeated_over_land(&picture(128, 128, 128), 8.0).unwrap();
        let dword =
            |at: u32| u32::from_le_bytes(record[at as usize..at as usize + 4].try_into().unwrap());
        let info = rc2k_core::race::stage::texture_info(100, dword, |at| record[at as usize]);
        let info = TextureInfo {
            size: info.values[0],
            mapping: info.bytes[1] as i8,
            place: info.place,
            mirror: info.mirror,
        };
        // The scene's x and z are 16.16 metres.
        let metre = |m: u32| m << 16;
        let corners = [(0, 0), (metre(40), 0), (0, metre(8)), (metre(40), metre(8))];
        let coordinates = texture_coordinates(info, [(0, 0); 4], |k| corners[k]);
        let window = coordinates.window.expect("the picture has its own place");
        assert_eq!(window.0[2] & MIRROR_U_BIT, MIRROR_U_BIT);
        assert_eq!(window.0[3] & MIRROR_V_BIT, MIRROR_V_BIT);
        let along = coordinates.uv[2] - coordinates.uv[0];
        let across = coordinates.uv[5] - coordinates.uv[1];
        assert_eq!(along, 5 * across);
        // The pixel's coordinate comes back into the picture's place however far it has run.
        let place = texture_window::floats(window.0);
        let at = texture_window::wrapped([200.0 / 256.0, 0.75], place, [256.0, 256.0]);
        assert!((0.5..=1.0).contains(&at[0]) && (0.5..=1.0).contains(&at[1]));
    }
}
