//! A ground picture laid over a large face so that it keeps the size it has on the ordinary ground.
//! The picture of a face is stretched over the whole face (its corners take the picture's four
//! corners), so a face many metres across shows its picture hugely. A texture record that lays its
//! picture from the world (the mapping byte) with the picture's own place as the window repeats it
//! at a fixed size whatever the face: this module makes such a record from a kind's own, at the
//! size (metres to a picture) the stages' land has.
//!
//! The picture repeats *mirrored* (each copy flipped against its neighbour, so the picture's edges
//! always meet): a plain repeat shows a seam wherever the picture does not tile, a mirrored one
//! never does, and the stages' own land already shows its pictures turned and flipped (every face
//! takes one of the eight orders), so the mirrored copies look like the land beside them.

/// A texture's info record (a kind's record in the game's course info).
pub type Record = [u8; RECORD];

/// The bytes of a texture's info record.
pub const RECORD: usize = 0x80;

/// The byte that says how the picture is laid: 0 by the face's corners, above 0 from the corners'
/// world x and z at `(mapping & 3) + 2` bits of shift (4, 8, 16 or 32 pixels to a metre).
const MAPPING_AT: usize = 0x25;
/// Where the record keeps the picture's own place: four u16 (least u, least v, most u, most v),
/// 8.8 pixels as the picture's corners (the first sixteen bytes) are; 0 in the game's records.
const PLACE_AT: usize = 0x30;
/// Where the record keeps which axes the picture repeats mirrored on: a dword, 0 in the game's
/// records.
const MIRROR_AT: usize = 0x38;
/// The bits of that dword for the mirrored repeat across (u) and up and down (v): the land takes
/// both, so no picture shows a seam either way.
const MIRROR_BOTH_AXES: u8 = 0b11;

/// The metres of land a picture covers on the stages' ground: the land beside the ground is made
/// of faces 8 m across with one whole picture over each (measured on the stages' faces).
pub const LAND_PICTURE_METRES: f64 = 8.0;

/// The length of a texture page's side in a record's 8.8 pixels.
const PAGE: i64 = 0x1_0000;

/// The least a picture's side is, in 8.8 pixels (a smaller place is not a picture).
const LEAST_PICTURE: i64 = 0x400;

/// The mapping bytes the game has with the pixels to a metre each lays: (mapping, pixels).
const SCALES: [(u8, u32); 4] = [(4, 4), (1, 8), (2, 16), (3, 32)];

/// Why a record cannot be laid from the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRepeated {
    /// The record already lays its picture from the world, or has a place of its own: it is
    /// somebody's choice already.
    AlreadyLaid,
    /// The record has no picture (its corners are one point, or smaller than `LEAST_PICTURE`).
    NoPicture,
    /// A side of the picture does not divide the texture page: the world's coordinates are taken
    /// from a face's first corner less whole pages, so the copies of such a picture would not
    /// meet between two faces.
    OffPage,
}

fn word(record: &Record, at: usize) -> u16 {
    u16::from_le_bytes([record[at], record[at + 1]])
}

/// The least and the most of the picture's four corners on each axis, `[[u0, v0], [u1, v1]]`.
fn picture_place(record: &Record) -> [[u16; 2]; 2] {
    let corner = |c: usize, axis: usize| word(record, 4 * c + 2 * axis);
    let low = |axis: usize| (0..4).map(|c| corner(c, axis)).min().unwrap_or(0);
    let high = |axis: usize| (0..4).map(|c| corner(c, axis)).max().unwrap_or(0);
    [[low(0), low(1)], [high(0), high(1)]]
}

/// The place a record says its picture wraps in, if it says one (the most above the least on both
/// axes).
fn own_place(record: &Record) -> Option<[[u16; 2]; 2]> {
    let place = [
        [word(record, PLACE_AT), word(record, PLACE_AT + 2)],
        [word(record, PLACE_AT + 4), word(record, PLACE_AT + 6)],
    ];
    (place[1][0] > place[0][0] && place[1][1] > place[0][1]).then_some(place)
}

/// The length of one repeat of `place` along `axis`, in 1/256 pixels: the game's pictures end on
/// their last unit (a 128 pixel picture runs to 127.996, so the place is one more than its span)
/// or, some, on the edge itself (128.0, the place is its span).
fn period(place: [[u16; 2]; 2], axis: usize) -> Option<i64> {
    let span = i64::from(place[1][axis]) - i64::from(place[0][axis]);
    [span + 1, span]
        .into_iter()
        .find(|&side| side >= LEAST_PICTURE && PAGE % side == 0)
}

/// The mapping byte of the scale nearest `pixels_per_metre` by ratio, and the pixels to a metre
/// it gives.
fn nearest_scale(pixels_per_metre: f64) -> (u8, u32) {
    let wanted = pixels_per_metre.max(f64::MIN_POSITIVE);
    let apart = |scale: &(u8, u32)| {
        let have = f64::from(scale.1);
        (have / wanted).max(wanted / have)
    };
    SCALES
        .into_iter()
        .min_by(|a, b| apart(a).total_cmp(&apart(b)))
        .expect("four scales")
}

/// The record `record` laid from the world so that its picture repeats mirrored in its own place,
/// `metres` of land to a picture as near as the game's four scales (4, 8, 16 and 32 pixels to a
/// metre) allow.
pub fn repeated_over_land(record: &Record, metres: f64) -> Result<Record, NotRepeated> {
    if record[MAPPING_AT] as i8 > 0 || own_place(record).is_some() {
        return Err(NotRepeated::AlreadyLaid);
    }
    let place = picture_place(record);
    let spans = [0, 1].map(|axis| i64::from(place[1][axis]) - i64::from(place[0][axis]));
    if spans.iter().any(|&span| span + 1 < LEAST_PICTURE) {
        return Err(NotRepeated::NoPicture);
    }
    let (Some(u), Some(v)) = (period(place, 0), period(place, 1)) else {
        return Err(NotRepeated::OffPage);
    };
    let sides = [u, v];
    // The place ends on the last unit of the period, as the renderers' window takes it.
    let place = [
        place[0],
        [0, 1].map(|axis| (i64::from(place[0][axis]) + sides[axis] - 1) as u16),
    ];
    let pixels = (sides[0] + sides[1]) as f64 / 512.0;
    let (mapping, _) = nearest_scale(pixels / metres);
    let mut laid = *record;
    laid[MAPPING_AT] = mapping;
    let [[u0, v0], [u1, v1]] = place;
    for (n, value) in [u0, v0, u1, v1].into_iter().enumerate() {
        laid[PLACE_AT + 2 * n..PLACE_AT + 2 * n + 2].copy_from_slice(&value.to_le_bytes());
    }
    laid[MIRROR_AT] = MIRROR_BOTH_AXES;
    Ok(laid)
}

/// The metres of ground one copy of the picture of `record` covers along each axis (None: the
/// record lays its picture by the face's corners, or has no place to repeat in).
pub fn metres_per_picture(record: &Record) -> Option<[f64; 2]> {
    let mapping = record[MAPPING_AT] as i8;
    if mapping <= 0 {
        return None;
    }
    let per_metre = f64::from(1u32 << ((u32::from(mapping as u8) & 3) + 2));
    let place = own_place(record)?;
    Some(std::array::from_fn(|axis| {
        (i64::from(place[1][axis]) - i64::from(place[0][axis]) + 1) as f64 / 256.0 / per_metre
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record whose picture is `size` pixels across from (`u`, `v`) pixels.
    fn picture(u: u16, v: u16, size: u16) -> Record {
        // Worked out wide: a picture ending on the page's last unit (65535) needs 65536 on the way.
        let end = |start: u16| (u32::from(start) * 256 + u32::from(size) * 256 - 1) as u16;
        let (u0, v0) = (u * 256, v * 256);
        let (u1, v1) = (end(u), end(v));
        let mut record = [0u8; RECORD];
        for (c, (u, v)) in [(u0, v0), (u1, v0), (u0, v1), (u1, v1)]
            .into_iter()
            .enumerate()
        {
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        record
    }

    #[test]
    fn a_picture_of_128_pixels_covers_8_metres_at_16_pixels_a_metre() {
        let record = repeated_over_land(&picture(128, 0, 128), LAND_PICTURE_METRES).unwrap();
        assert_eq!(record[MAPPING_AT], 2);
        assert_eq!(metres_per_picture(&record), Some([8.0, 8.0]));
        assert_eq!(record[MIRROR_AT], MIRROR_BOTH_AXES);
        // The place is the picture's own.
        assert_eq!(
            own_place(&record),
            Some([[128 * 256, 0], [255 * 256 + 255, 128 * 256 - 1]])
        );
    }

    #[test]
    fn the_scale_is_the_nearest_the_game_has() {
        // 64 pixels over 8 m is 8 pixels a metre, 32 over 8 m is 4, 256 over 8 m is 32.
        for (size, mapping) in [(64, 1), (32, 4), (256, 3)] {
            let record = repeated_over_land(&picture(0, 0, size), LAND_PICTURE_METRES).unwrap();
            assert_eq!(record[MAPPING_AT], mapping, "{size}");
            assert_eq!(metres_per_picture(&record), Some([8.0, 8.0]), "{size}");
        }
        // 128 pixels over 10 m wants 12.8 pixels a metre: 16 is nearer than 8, and the picture
        // then covers 8 m.
        let record = repeated_over_land(&picture(0, 0, 128), 10.0).unwrap();
        assert_eq!(metres_per_picture(&record), Some([8.0, 8.0]));
        // Over 40 m the picture wants 3.2 pixels a metre: 4 is the least the game has, 32 m.
        let record = repeated_over_land(&picture(0, 0, 128), 40.0).unwrap();
        assert_eq!(metres_per_picture(&record), Some([32.0, 32.0]));
    }

    #[test]
    fn a_picture_that_ends_on_the_edge_repeats_as_one_that_ends_on_its_last_unit() {
        let mut edge = picture(0, 128, 128);
        // The corners at 128.0 and 256.0, not 127.996 and 255.996.
        for c in [1, 3] {
            edge[4 * c..4 * c + 2].copy_from_slice(&0x8000u16.to_le_bytes());
        }
        for c in [2, 3] {
            edge[4 * c + 2..4 * c + 4].copy_from_slice(&0xFFFFu16.to_le_bytes());
        }
        let record = repeated_over_land(&edge, LAND_PICTURE_METRES).unwrap();
        assert_eq!(metres_per_picture(&record), Some([8.0, 8.0]));
        assert_eq!(own_place(&record), Some([[0, 0x8000], [0x7FFF, 0xFFFF]]));
    }

    #[test]
    fn a_record_somebody_laid_is_left_alone() {
        let laid = repeated_over_land(&picture(0, 0, 128), 8.0).unwrap();
        assert_eq!(
            repeated_over_land(&laid, 8.0),
            Err(NotRepeated::AlreadyLaid)
        );
    }

    #[test]
    fn a_picture_that_does_not_divide_the_page_or_is_none_is_refused() {
        // 100 pixels does not divide the page: two faces would not meet.
        assert_eq!(
            repeated_over_land(&picture(0, 0, 100), 8.0),
            Err(NotRepeated::OffPage)
        );
        assert_eq!(
            repeated_over_land(&[0; RECORD], 8.0),
            Err(NotRepeated::NoPicture)
        );
    }
}
