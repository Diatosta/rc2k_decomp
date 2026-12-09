//! How a face's picture is placed on it. A drawn face's type byte (low three bits, its "order") says
//! which corner of the picture each of the face's four corners takes; the eight orders are the eight
//! ways of laying a square picture on a four-cornered face (four turns, each mirrored or not). The
//! picture's own corners are the texture entry's four (u, v) pairs, and an entry whose mapping byte is
//! above 0 takes its coordinates from the corners' world x and z instead (the order is then not
//! used). This module works out the new order a turn, a flip or "lay along" asks for, and the
//! changes of an entry's record (its mapping, its window onto the picture).
//!
//! A face's own axes: corner 0 to 1 is its "side", corner 0 to 2 its "down" (corner 3 opposite 0).

use super::image::Point;
use super::lines_cut::{PICTURE_CORNER, picture_place};

type V2 = [f64; 2];

/// A texture's info record (a kind's record in the course info).
pub type Record = [u8; RECORD];

/// The bytes of a texture's info record.
pub const RECORD: usize = 0x80;
/// The byte of the record that says how the picture is laid: 0 by the face's corners, above 0 from
/// the corners' world x and z (the picture then does not turn with the face).
pub const MAPPING_AT: usize = 0x25;
/// The most a coordinate of a picture's corner can be (the record keeps it in 8.8 pixels, a u16).
const MOST_COORDINATE: i64 = 0xFFFF;

/// A face's own axes, the picture is laid along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceAxis {
    /// From corner 0 to corner 1 (and 2 to 3).
    Side,
    /// From corner 0 to corner 2 (and 1 to 3).
    Down,
}

/// Which way a picture turns on the ground, seen from above with z up the picture (the top view).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Left,
    Right,
}

fn picture_at(order: u8, corner: usize) -> V2 {
    picture_place(PICTURE_CORNER[usize::from(order & 7) * 4 + corner])
}

/// The order whose corners take exactly the picture places `want` gives, if one does.
fn order_for(want: impl Fn(usize) -> V2) -> Option<u8> {
    (0..8u8).find(|&o| (0..4).all(|k| picture_at(o, k) == want(k)))
}

/// The order that lays the picture as `order` does with the picture turned the other way round
/// along the face's `axis` (the corners of that axis' two ends change places).
pub fn flipped(order: u8, axis: FaceAxis) -> u8 {
    let bit = match axis {
        FaceAxis::Side => 1,
        FaceAxis::Down => 2,
    };
    order_for(|k| picture_at(order, k ^ bit)).expect("the eight orders are closed under a flip")
}

/// The face's corners on the ground: x and z in metres (a triangle's fourth corner is its third).
fn flat(corners: [Point; 4]) -> [V2; 4] {
    corners.map(|p| {
        [
            f64::from(p[0]) / f64::from(super::image::UNIT),
            f64::from(p[2]) / f64::from(super::image::UNIT),
        ]
    })
}

/// The face's side and down on the ground (a triangle's are its own edges from corner 0; a quad's
/// are the means of its two opposite edges).
fn axes(corners: [Point; 4]) -> Option<(V2, V2)> {
    let p = flat(corners);
    let minus = |a: V2, b: V2| [a[0] - b[0], a[1] - b[1]];
    let (side, down) = if corners[3] == corners[2] {
        (minus(p[1], p[0]), minus(p[2], p[0]))
    } else {
        let mean = |a: V2, b: V2| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        (
            mean(minus(p[1], p[0]), minus(p[3], p[2])),
            mean(minus(p[2], p[0]), minus(p[3], p[1])),
        )
    };
    let long = length;
    (long(side) > 0.0 && long(down) > 0.0).then_some((side, down))
}

/// The face's longest axis: the mean of its opposite edges that is the longer (`Side` when equal).
pub fn longest_axis(corners: [Point; 4]) -> Option<FaceAxis> {
    let (side, down) = axes(corners)?;
    let long = length;
    Some(if long(side) >= long(down) {
        FaceAxis::Side
    } else {
        FaceAxis::Down
    })
}

/// Where the picture's own right (u) and down (v) point on the ground when the face is laid with
/// `order`: each a vector made of the face's axes.
fn picture_directions(order: u8, side: V2, down: V2) -> (V2, V2) {
    let sub = |k: usize| {
        let (a, b) = (picture_at(order, k), picture_at(order, 0));
        [a[0] - b[0], a[1] - b[1]]
    };
    let (d1, d2) = (sub(1), sub(2));
    let det = d1[0] * d2[1] - d1[1] * d2[0];
    // The picture's (1, 0) and (0, 1) as combinations of the two corner deltas (`D` inverted).
    let combine = |c: V2| {
        [
            side[0] * c[0] + down[0] * c[1],
            side[1] * c[0] + down[1] * c[1],
        ]
    };
    (
        combine([d2[1] / det, -d1[1] / det]),
        combine([-d2[0] / det, d1[0] / det]),
    )
}

/// A vector's length.
fn length(v: V2) -> f64 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

fn unit(v: V2) -> V2 {
    let n = length(v);
    [v[0] / n, v[1] / n]
}

fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// The order that lays the picture turned a quarter on the face: counter-clockwise (`Left`) or
/// clockwise (`Right`) seen from above with z up. Of the eight orders the one whose picture
/// directions on the ground come nearest the old ones turned a right angle. `None` for a face with
/// no length or width.
pub fn turned(order: u8, corners: [Point; 4], turn: Turn) -> Option<u8> {
    let (side, down) = axes(corners)?;
    let rotate = |v: V2| match turn {
        Turn::Left => [-v[1], v[0]],
        Turn::Right => [v[1], -v[0]],
    };
    let (u, v) = picture_directions(order, side, down);
    let (want_u, want_v) = (rotate(unit(u)), rotate(unit(v)));
    best(|o| {
        let (nu, nv) = picture_directions(o, side, down);
        dot(unit(nu), want_u) + dot(unit(nv), want_v)
    })
}

/// The order, of the eight, that scores highest (the first of equals).
fn best(score: impl Fn(u8) -> f64) -> Option<u8> {
    (0..8u8)
        .fold(None, |found: Option<(u8, f64)>, o| {
            let s = score(o);
            match found {
                Some((_, best)) if s <= best + 1.0e-9 => found,
                _ => Some((o, s)),
            }
        })
        .map(|(o, _)| o)
}

/// Which of the two handednesses the order lays the picture with on the ground (seen from above
/// with z up, the picture's right then its down turn clockwise, or counter-clockwise): a turn keeps
/// it, a flip changes it.
fn mirrored(order: u8, side: V2, down: V2) -> bool {
    let (u, v) = picture_directions(order, side, down);
    u[0] * v[1] - u[1] * v[0] > 0.0
}

/// The order that runs the picture's own right along the face's longest axis, with the picture
/// keeping its handedness, turned the least from how it lies. `None`
/// for a face with no length or width.
pub fn along_longest(order: u8, corners: [Point; 4]) -> Option<u8> {
    let (side, down) = axes(corners)?;
    let long = match longest_axis(corners)? {
        FaceAxis::Side => side,
        FaceAxis::Down => down,
    };
    let was_mirrored = mirrored(order, side, down);
    let (now, _) = picture_directions(order, side, down);
    let runs = |o: u8| {
        let (u, _) = picture_directions(o, side, down);
        // The picture's right is along the axis when its direction is the axis' or the opposite.
        dot(unit(u), unit(long)).abs() > 1.0 - 1.0e-9
    };
    let candidates: Vec<u8> = (0..8u8)
        .filter(|&o| runs(o) && mirrored(o, side, down) == was_mirrored)
        .collect();
    candidates
        .into_iter()
        .fold(None, |found: Option<(u8, f64)>, o| {
            let (u, _) = picture_directions(o, side, down);
            let s = dot(unit(u), unit(now));
            match found {
                Some((_, best)) if s <= best + 1.0e-9 => found,
                _ => Some((o, s)),
            }
        })
        .map(|(o, _)| o)
}

/// The order, after `change`, kept below 8 (the type byte's other bits stay as they are).
pub fn kind_with_order(kind: u8, order: u8) -> u8 {
    (kind & !7) | (order & 7)
}

/// The record with its mapping byte set (0 lays the picture by the face's corners, 1 .. 4 from the
/// world's x and z at 8, 16, 32 and 4 pixels a metre).
pub fn with_mapping(mut record: Record, mapping: u8) -> Record {
    record[MAPPING_AT] = mapping;
    record
}

/// The mapping byte that lays a picture from the world at about `pixels_per_metre` (the nearest of
/// the four scales the game has, by ratio), and the pixels a metre that it gives.
pub fn mapping_near(pixels_per_metre: f64) -> (u8, u32) {
    // (mapping & 3) + 2 is the shift of the coordinates: pixels a metre = 2 ^ shift.
    const SCALES: [(u8, u32); 4] = [(4, 4), (1, 8), (2, 16), (3, 32)];
    let wanted = pixels_per_metre.max(f64::MIN_POSITIVE);
    // The nearest by ratio: how many times larger or smaller, whichever is the larger.
    let apart = |s: &(u8, u32)| {
        let have = f64::from(s.1);
        (have / wanted).max(wanted / have)
    };
    SCALES
        .into_iter()
        .min_by(|a, b| apart(a).total_cmp(&apart(b)))
        .expect("four scales")
}

/// The pixels a metre of a record's world mapping (`None` when it has none).
pub fn pixels_per_metre(record: &Record) -> Option<u32> {
    let mapping = record[MAPPING_AT] as i8;
    (mapping > 0).then(|| 1 << ((mapping as u32 & 3) + 2))
}

/// The record with its world mapping's scale changed by `factor` (2 doubles the pixels a metre:
/// the picture repeats twice as often). Refused when the record has no world mapping or the game
/// has no such scale (4, 8, 16 and 32 pixels a metre).
pub fn world_scaled(record: Record, factor: f64) -> Result<Record, &'static str> {
    let Some(now) = pixels_per_metre(&record) else {
        return Err("the picture is not laid from the world");
    };
    let wanted = f64::from(now) * factor;
    let (mapping, ppm) = mapping_near(wanted);
    if (f64::from(ppm) - wanted).abs() > 1.0e-6 {
        return Err("the game lays a picture from the world at 4, 8, 16 or 32 pixels a metre only");
    }
    Ok(with_mapping(record, mapping))
}

/// About how many pixels a metre the picture has on the face when it is laid by its corners with
/// `order` over `record`'s window: the window's pixels over the ground it covers, across and down
/// together. `None` for a face with no length or width.
pub fn pixels_here(order: u8, corners: [Point; 4], record: &Record) -> Option<f64> {
    let (side, down) = axes(corners)?;
    let (u, v) = picture_directions(order, side, down);
    let window = corners_of(record);
    let across = f64::from(window[1][0].abs_diff(window[0][0])) / 256.0;
    let along = f64::from(window[2][1].abs_diff(window[0][1])) / 256.0;
    let metres = length(u) + length(v);
    (metres > 0.0).then(|| (across + along) / metres)
}

/// A record as hexadecimal text.
pub fn record_hex(record: &Record) -> String {
    record.iter().map(|b| format!("{b:02x}")).collect()
}

/// The four (u, v) pairs of the record's corners: picture corners 0 to 3, 8.8 pixels each.
pub fn corners_of(record: &Record) -> [[u16; 2]; 4] {
    std::array::from_fn(|c| {
        [
            u16::from_le_bytes([record[4 * c], record[4 * c + 1]]),
            u16::from_le_bytes([record[4 * c + 2], record[4 * c + 3]]),
        ]
    })
}

/// The record with its picture corners put.
pub fn with_corners(mut record: Record, corners: [[u16; 2]; 4]) -> Record {
    for (c, pair) in corners.iter().enumerate() {
        record[4 * c..4 * c + 2].copy_from_slice(&pair[0].to_le_bytes());
        record[4 * c + 2..4 * c + 4].copy_from_slice(&pair[1].to_le_bytes());
    }
    record
}

/// The part of a texture page a picture lives in (its "place"): the bounding box of the window of
/// the kind's own record, as `[[least u, least v], [most u, most v]]` in 8.8 pixels.
pub type Place = [[u16; 2]; 2];

/// The page's coordinate that counts as its end: a place reaching it, from 0, is the whole page.
const PAGE_END_SLACK: u16 = 0xFF00;

/// The place of a window: the box round its four corners.
pub fn place_of(record: &Record) -> Place {
    let corners = corners_of(record);
    let low = |axis: usize| corners.iter().map(|c| c[axis]).min().unwrap_or(0);
    let high = |axis: usize| corners.iter().map(|c| c[axis]).max().unwrap_or(0);
    [[low(0), low(1)], [high(0), high(1)]]
}

/// Whether the record's window lies inside `place`.
pub fn inside(record: &Record, place: Place) -> bool {
    let own = place_of(record);
    (0..2).all(|axis| own[0][axis] >= place[0][axis] && own[1][axis] <= place[1][axis])
}

/// Why a picture cannot be laid from the world's x and z: the game repeats the whole page there.
pub const PLACE_IS_PART_OF_PAGE: &str = "this picture is a part of a bigger texture page, and the game lays a picture \
    from above over the whole page (its neighbours would show): it can be laid by the face's corners only";

/// Why a window cannot leave its place.
pub const LEAVES_PLACE: &str = "the picture would show the pictures next to it on its texture page \
    (the game cannot repeat a part of a page): it can only be zoomed in, or moved inside its own place";

/// Whether `place` is the whole page, so that a picture there can be laid from the world.
pub fn fills_page(place: Place) -> bool {
    place[0] == [0, 0] && place[1][0] >= PAGE_END_SLACK && place[1][1] >= PAGE_END_SLACK
}

/// `scaled`, refused when the window would leave `place`.
pub fn scaled_within(
    record: Record,
    place: Place,
    across: f64,
    down: f64,
) -> Result<Record, &'static str> {
    let out = scaled(record, across, down)?;
    inside(&out, place).then_some(out).ok_or(LEAVES_PLACE)
}

/// `shifted`, refused when the window would leave `place`.
pub fn shifted_within(
    record: Record,
    place: Place,
    across: i32,
    down: i32,
) -> Result<Record, &'static str> {
    let out = shifted(record, across, down)?;
    inside(&out, place).then_some(out).ok_or(LEAVES_PLACE)
}

/// Why a window cannot be made.
const OUT_OF_RANGE: &str = "a texture's coordinates run from 0 to 255.99 pixels: the picture \
    cannot be repeated more or moved that far in a texture of its own (\"Lay from above\" tiles it \
    over any size)";

/// The record with the picture repeated `times` as often along its right (`across`) and down:
/// each corner's coordinates go from the first corner's by `times` as far. Refused when a
/// coordinate would pass what the record holds.
pub fn scaled(record: Record, across: f64, down: f64) -> Result<Record, &'static str> {
    if !(across > 0.0 && down > 0.0) {
        return Err("a repeat count is above 0");
    }
    let corners = corners_of(&record);
    let origin = corners[0];
    let mut out = [[0u16; 2]; 4];
    for (c, pair) in corners.iter().enumerate() {
        for (axis, factor) in [across, down].into_iter().enumerate() {
            let at = f64::from(origin[axis])
                + (f64::from(pair[axis]) - f64::from(origin[axis])) * factor;
            let at = at.round() as i64;
            if !(0..=MOST_COORDINATE).contains(&at) {
                return Err(OUT_OF_RANGE);
            }
            out[c][axis] = at as u16;
        }
    }
    if out == corners {
        return Err("nothing changes");
    }
    Ok(with_corners(record, out))
}

/// The record with the picture window shifted by `across` and `down` (in 8.8 pixels). Refused when
/// a coordinate would pass what the record holds.
pub fn shifted(record: Record, across: i32, down: i32) -> Result<Record, &'static str> {
    let corners = corners_of(&record);
    let mut out = corners;
    for pair in &mut out {
        for (axis, by) in [across, down].into_iter().enumerate() {
            let at = i64::from(pair[axis]) + i64::from(by);
            if !(0..=MOST_COORDINATE).contains(&at) {
                return Err(OUT_OF_RANGE);
            }
            pair[axis] = at as u16;
        }
    }
    if out == corners {
        return Err("nothing changes");
    }
    Ok(with_corners(record, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::image::UNIT;

    /// A road-like quad: corner 1 along +x, corner 2 towards smaller z, as a road line lays it,
    /// `length` by `width` metres.
    fn strip(length: i32, width: i32) -> [Point; 4] {
        let m = |x: i32, z: i32| [x * UNIT, 0, z * UNIT];
        [m(0, width), m(length, width), m(0, 0), m(length, 0)]
    }

    #[test]
    fn flips_are_their_own_undoing_and_change_the_order() {
        for order in 0..8 {
            for axis in [FaceAxis::Side, FaceAxis::Down] {
                let once = flipped(order, axis);
                assert_ne!(once, order);
                assert_eq!(flipped(once, axis), order);
            }
        }
    }

    #[test]
    fn a_flip_along_the_side_swaps_the_picture_places_of_the_corners() {
        // Order 0: corner 0 takes the picture's top left, 1 its top right. Flipped along the side
        // the right goes to corner 0: that is order 1.
        assert_eq!(flipped(0, FaceAxis::Side), 1);
        assert_eq!(flipped(0, FaceAxis::Down), 2);
    }

    #[test]
    fn four_turns_come_round_and_a_turn_back_undoes_a_turn() {
        let face = strip(4, 4);
        for order in 0..8 {
            let mut at = order;
            for _ in 0..4 {
                let next = turned(at, face, Turn::Left).unwrap();
                assert_ne!(next, at);
                assert_eq!(turned(next, face, Turn::Right), Some(at));
                at = next;
            }
            assert_eq!(at, order);
        }
    }

    #[test]
    fn a_turn_keeps_the_picture_unmirrored_and_mirrored_as_it_was() {
        let face = strip(4, 4);
        let (side, down) = axes(face).unwrap();
        for order in 0..8 {
            let next = turned(order, face, Turn::Left).unwrap();
            assert_eq!(mirrored(order, side, down), mirrored(next, side, down));
        }
    }

    #[test]
    fn left_turns_the_picture_counter_clockwise_seen_from_above() {
        let face = strip(4, 4);
        let (side, down) = axes(face).unwrap();
        for order in 0..8 {
            let next = turned(order, face, Turn::Left).unwrap();
            let (u0, _) = picture_directions(order, side, down);
            let (u1, _) = picture_directions(next, side, down);
            // The picture's right turned a quarter counter-clockwise (x right, z up).
            let want = [-u0[1], u0[0]];
            assert!(dot(unit(u1), unit(want)) > 0.99, "order {order}");
        }
    }

    #[test]
    fn longest_axis_follows_the_longer_edges() {
        assert_eq!(longest_axis(strip(8, 2)), Some(FaceAxis::Side));
        let m = |x: i32, z: i32| [x * UNIT, 0, z * UNIT];
        // The same strip with its corners turned a quarter: corner 1 across the road.
        let turned_strip = [m(0, 0), m(0, 8), m(2, 0), m(2, 8)];
        assert_eq!(longest_axis(turned_strip), Some(FaceAxis::Side));
        let tall = [m(0, 0), m(2, 0), m(0, 8), m(2, 8)];
        assert_eq!(longest_axis(tall), Some(FaceAxis::Down));
        assert_eq!(longest_axis([m(0, 0); 4]), None);
    }

    #[test]
    fn laying_along_the_longest_edge_runs_the_picture_right_along_it() {
        let m = |x: i32, z: i32| [x * UNIT, 0, z * UNIT];
        for face in [strip(8, 2), [m(0, 8), m(2, 8), m(0, 0), m(2, 0)]] {
            let (side, down) = axes(face).unwrap();
            let long = match longest_axis(face).unwrap() {
                FaceAxis::Side => side,
                FaceAxis::Down => down,
            };
            for order in 0..8 {
                let laid = along_longest(order, face).unwrap();
                let (u, _) = picture_directions(laid, side, down);
                assert!(dot(unit(u), unit(long)).abs() > 0.999, "order {order}");
                assert_eq!(mirrored(laid, side, down), mirrored(order, side, down));
                // A picture that already runs along it is left as it is.
                let (now, _) = picture_directions(order, side, down);
                if dot(unit(now), unit(long)).abs() > 0.999 {
                    assert_eq!(laid, order);
                }
            }
        }
    }

    #[test]
    fn a_triangle_is_laid_by_its_own_edges() {
        let m = |x: i32, z: i32| [x * UNIT, 0, z * UNIT];
        let tri = [m(0, 0), m(6, 0), m(0, 2), m(0, 2)];
        assert_eq!(longest_axis(tri), Some(FaceAxis::Side));
        assert!(turned(0, tri, Turn::Right).is_some());
    }

    #[test]
    fn the_kind_byte_keeps_its_high_bits() {
        assert_eq!(kind_with_order(0x0A, 5), 0x0D);
        assert_eq!(kind_with_order(0x08, 0), 0x08);
    }

    #[test]
    fn a_world_mapping_is_the_nearest_of_the_games_four() {
        assert_eq!(mapping_near(8.0), (1, 8));
        assert_eq!(mapping_near(16.0), (2, 16));
        assert_eq!(mapping_near(30.0), (3, 32));
        assert_eq!(mapping_near(3.0), (4, 4));
        assert_eq!(mapping_near(1000.0), (3, 32));
        let record = with_mapping([0; RECORD], 4);
        assert_eq!(pixels_per_metre(&record), Some(4));
        assert_eq!(pixels_per_metre(&[0; RECORD]), None);
    }

    fn full() -> Record {
        with_corners(
            [0; RECORD],
            [[0, 0], [0xFFFF, 0], [0, 0xFFFF], [0xFFFF, 0xFFFF]],
        )
    }

    #[test]
    fn a_picture_that_fills_a_texture_zooms_in_and_cannot_repeat_more() {
        let half = scaled(full(), 0.5, 0.5).unwrap();
        assert_eq!(corners_of(&half)[3], [0x8000, 0x8000]);
        assert!(scaled(full(), 2.0, 1.0).is_err());
        assert!(scaled(full(), 1.0, 1.0).is_err());
        assert!(scaled(full(), 0.0, 1.0).is_err());
    }

    #[test]
    fn a_small_picture_repeats_to_the_edge_of_the_coordinates() {
        let small = with_corners(
            [0; RECORD],
            [[0, 0], [0x3FFF, 0], [0, 0x3FFF], [0x3FFF, 0x3FFF]],
        );
        let four = scaled(small, 4.0, 4.0).unwrap();
        assert_eq!(corners_of(&four)[3], [0xFFFC, 0xFFFC]);
        assert!(scaled(small, 5.0, 1.0).is_err());
    }

    #[test]
    fn a_window_shifts_inside_the_range_and_not_out_of_it() {
        let half = scaled(full(), 0.5, 0.5).unwrap();
        let moved = shifted(half, 0x4000, 0).unwrap();
        assert_eq!(corners_of(&moved)[0], [0x4000, 0]);
        assert_eq!(corners_of(&moved)[1], [0xC000, 0]);
        assert!(shifted(full(), 1, 0).is_err());
        assert!(shifted(half, -1, 0).is_err());
        assert!(shifted(half, 0, 0).is_err());
    }

    #[test]
    fn a_world_mapping_scales_by_the_games_steps() {
        let at8 = with_mapping([0; RECORD], 1);
        assert_eq!(pixels_per_metre(&world_scaled(at8, 2.0).unwrap()), Some(16));
        assert_eq!(pixels_per_metre(&world_scaled(at8, 0.5).unwrap()), Some(4));
        assert!(world_scaled(at8, 4.0).is_ok());
        assert!(world_scaled(at8, 8.0).is_err());
        assert!(world_scaled(at8, 0.25).is_err());
        assert!(world_scaled([0; RECORD], 2.0).is_err());
    }

    #[test]
    fn the_pixels_a_metre_follow_the_face_and_the_window() {
        // A 4 x 4 m face with the whole 256 pixel picture: 64 pixels a metre; 8 m long: 32 and
        // 64 across; the picture laid along the long side or across it.
        let face = strip(8, 4);
        let ppm = pixels_here(0, face, &full()).unwrap();
        assert!((ppm - (256.0 + 256.0) / (8.0 + 4.0)).abs() < 0.1, "{ppm}");
        assert_eq!(pixels_here(0, [face[0]; 4], &full()), None);
    }

    #[test]
    fn a_window_stays_inside_its_place_and_only_a_whole_page_lays_from_above() {
        let place = [[0x1000, 0x2000], [0x5000, 0x6000]];
        let own = with_corners(
            [0; RECORD],
            [
                [0x1000, 0x2000],
                [0x5000, 0x2000],
                [0x1000, 0x6000],
                [0x5000, 0x6000],
            ],
        );
        assert_eq!(place_of(&own), place);
        assert!(!fills_page(place));
        assert!(fills_page(place_of(&full())));
        // Zoomed in stays, repeated more (wider) leaves; a shift leaves at the edge.
        let zoomed = scaled_within(own, place, 0.5, 0.5).unwrap();
        assert!(inside(&zoomed, place));
        assert_eq!(scaled_within(own, place, 2.0, 2.0), Err(LEAVES_PLACE));
        assert_eq!(shifted_within(own, place, 1, 0), Err(LEAVES_PLACE));
        let moved = shifted_within(zoomed, place, 0x1000, 0).unwrap();
        assert!(inside(&moved, place));
        assert_eq!(shifted_within(zoomed, place, 0x3000, 0), Err(LEAVES_PLACE));
    }
}
