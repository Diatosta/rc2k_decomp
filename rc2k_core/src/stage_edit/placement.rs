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

/// The order that lays a picture on a face's corners listed as `listing` (corner `k` of the new
/// listing is corner `listing[k]` of the old one) just as `order` laid it on the old listing, if
/// one does.
pub fn order_for_listing(order: u8, listing: [usize; 4]) -> Option<u8> {
    order_for(|k| picture_at(order, listing[k]))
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

/// How far, in metres, the corners of an upright face may lie from its vertical plane.
const UPRIGHT_TOLERANCE: f64 = 0.01;

/// The face's corners on the ground: x and z in metres (a triangle's fourth corner is its third).
/// A face that stands upright has no extent on the ground to speak of: its corners are laid as a
/// viewer in front of it sees them, across to his right (x) and up (the second number), the front
/// being the side its first three corners run counter-clockwise from, so that its picture turns and
/// flips as it looks to him.
fn flat(corners: [Point; 4]) -> [V2; 4] {
    let metres = |p: Point| p.map(|v| f64::from(v) / f64::from(super::image::UNIT));
    let p = corners.map(metres);
    if let Some(right) = upright_right(&p) {
        return p.map(|q| [q[0] * right[0] + q[2] * right[1], q[1]]);
    }
    p.map(|q| [q[0], q[2]])
}

/// For corners `p` (metres) of an upright face, the horizontal direction (x, z) that runs to the right
/// of a viewer in front of it; `None` when the face does not stand upright.
fn upright_right(p: &[[f64; 3]; 4]) -> Option<V2> {
    // The horizontal direction along which the corners are the most spread.
    let spread = |d: V2| {
        let along: Vec<f64> = p.iter().map(|q| q[0] * d[0] + q[2] * d[1]).collect();
        along.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            - along.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    let mut best: Option<V2> = None;
    for a in p {
        for b in p {
            let d = [b[0] - a[0], b[2] - a[2]];
            let n = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if n > UPRIGHT_TOLERANCE && best.is_none_or(|e| spread(e) < n) {
                best = Some([d[0] / n, d[1] / n]);
            }
        }
    }
    let along = best?;
    // Every corner within the tolerance of the plane through the first corner along `along`.
    let off = |q: &[f64; 3]| (q[0] - p[0][0]) * -along[1] + (q[2] - p[0][2]) * along[0];
    if p.iter().any(|q| off(q).abs() > UPRIGHT_TOLERANCE) {
        return None;
    }
    // The normal of the first three corners (counter-clockwise toward the viewer), horizontal.
    let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let normal = [e1[1] * e2[2] - e1[2] * e2[1], e1[0] * e2[1] - e1[1] * e2[0]];
    // The viewer looks along minus the normal; his right is that direction crossed with up.
    // (d x up for d = (dx, 0, dz) and up = (0, 1, 0) is (-dz, 0, dx).)
    let (dx, dz) = (-normal[0], -normal[1]);
    let right = [-dz, dx];
    let n = (right[0] * right[0] + right[1] * right[1]).sqrt();
    (n > 0.0).then(|| [right[0] / n, right[1] / n])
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

/// The order that lays the picture turned a quarter in the face's own plane (its corners 0 to 1 the
/// side, 0 to 2 the way down seen from the front), for a face that stands upright, where the ground
/// has no say in how it lies.
pub fn turned_in_face(order: u8, turn: Turn) -> u8 {
    let (side, down) = ([1.0, 0.0], [0.0, -1.0]);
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
    .unwrap_or(order)
}

/// The order that lays a picture on a face so that the picture's right and down run as nearly as the
/// eight orders allow along `want_u` and `want_v` (on the ground, x and z). `None` for a face with
/// no length or width.
pub fn order_for_directions(corners: [Point; 4], want_u: V2, want_v: V2) -> Option<u8> {
    let (side, down) = axes(corners)?;
    let (want_u, want_v) = (unit(want_u), unit(want_v));
    best(|o| {
        let (u, v) = picture_directions(o, side, down);
        dot(unit(u), want_u) + dot(unit(v), want_v)
    })
}

/// Where the picture's right and down run on the ground when the face is laid with `order`.
pub fn directions_of(order: u8, corners: [Point; 4]) -> Option<(V2, V2)> {
    let (side, down) = axes(corners)?;
    let (u, v) = picture_directions(order, side, down);
    Some((unit(u), unit(v)))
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

/// Where a record keeps the picture's own place (the window every coordinate wraps in): four u16
/// (least u, least v, most u, most v), 8.8 pixels as the corners are. The game's own records never
/// have it (their bytes there are 0), and a record without it repeats its whole texture page.
pub const PLACE_AT: usize = 0x30;

/// The place a record says its picture wraps in, if it says one: a record whose four numbers do not
/// make a place (the most not above the least on both axes) has none.
pub fn own_place(record: &Record) -> Option<Place> {
    let word =
        |n: usize| u16::from_le_bytes([record[PLACE_AT + 2 * n], record[PLACE_AT + 2 * n + 1]]);
    let place = [[word(0), word(1)], [word(2), word(3)]];
    (place[1][0] > place[0][0] && place[1][1] > place[0][1]).then_some(place)
}

/// The record with its own place put (`None`: taken away, so that the picture repeats its page).
pub fn with_own_place(mut record: Record, place: Option<Place>) -> Record {
    let [[u0, v0], [u1, v1]] = place.unwrap_or_default();
    for (n, value) in [u0, v0, u1, v1].into_iter().enumerate() {
        record[PLACE_AT + 2 * n..PLACE_AT + 2 * n + 2].copy_from_slice(&value.to_le_bytes());
    }
    record
}

/// Where a record keeps which axes its picture repeats mirrored on (a u32 at `0x38`; always 0 in
/// the game's own records): each copy of the place is flipped against its neighbour on those axes,
/// so the picture's edges meet there whatever the picture is. A mirrored picture needs a place to
/// repeat in.
pub const MIRROR_AT: usize = 0x38;

/// An axis of the picture the repeat may be mirrored on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorAxis {
    /// Along the picture's u: each copy flipped sideways ("Mirror across").
    Across = 0,
    /// Along the picture's v: each copy flipped up and down ("Mirror up/down").
    UpDown = 1,
}

impl MirrorAxis {
    /// The axis's bit of the record's dword at `MIRROR_AT`.
    fn bit(self) -> u8 {
        match self {
            MirrorAxis::Across => crate::race::faces::MIRROR_ACROSS as u8,
            MirrorAxis::UpDown => crate::race::faces::MIRROR_UP_DOWN as u8,
        }
    }
}

/// Whether the record's picture repeats mirrored on `axis`.
pub fn is_mirrored(record: &Record, axis: MirrorAxis) -> bool {
    record[MIRROR_AT] & axis.bit() != 0
}

/// The record with the mirrored repeat on `axis` switched on or off. Switching one on gives a
/// record with no place of its own the place `on_page` (the whole page when the picture fills it):
/// the picture repeats in that place, mirrored.
pub fn with_mirrored(mut record: Record, axis: MirrorAxis, on: bool, on_page: Place) -> Record {
    if on && own_place(&record).is_none() {
        let whole = fills_page(on_page);
        let place = if whole {
            [[0, 0], [0xFFFF, 0xFFFF]]
        } else {
            on_page
        };
        record = with_own_place(record, Some(place));
    }
    if on {
        record[MIRROR_AT] |= axis.bit();
    } else {
        record[MIRROR_AT] &= !axis.bit();
    }
    record
}

/// The length of one repeat of `place` along `axis` (the place's most is its last unit, so one more
/// than its span), in 1/256 pixels.
pub fn period(place: Place, axis: usize) -> i64 {
    i64::from(place[1][axis]) - i64::from(place[0][axis]) + 1
}

/// Whether `place` is the whole page: a picture there needs no place of its own.
pub fn fills_page(place: Place) -> bool {
    place[0] == [0, 0] && place[1][0] >= PAGE_END_SLACK && place[1][1] >= PAGE_END_SLACK
}

/// The four corners as whole numbers that may pass what the record holds.
type Wide = [[i64; 2]; 4];

fn wide(record: &Record) -> Wide {
    corners_of(record).map(|c| c.map(i64::from))
}

/// The record with the corners `wide` over `on_page`, the place the picture lives in (or its own
/// place, when the record has one). A window inside the place and the range is put as it is. One
/// that leaves the place shows the neighbours on the page, so the record gets the place of its own
/// that the renderers wrap each coordinate in; its corners are then moved by whole repeats of the
/// place into the range, which changes nothing of what is drawn. Refused when the corners cannot be
/// held in the record (a whole page repeats by itself, but its corners must be in the range).
fn settled(record: Record, wide: Wide, on_page: Place) -> Result<Record, &'static str> {
    let place = own_place(&record).unwrap_or(on_page);
    let in_range = |w: &Wide, by: [i64; 2]| {
        w.iter()
            .all(|c| (0..2).all(|axis| (0..=MOST_COORDINATE).contains(&(c[axis] + by[axis]))))
    };
    let leaves = (0..2).any(|axis| {
        wide.iter()
            .any(|c| c[axis] < i64::from(place[0][axis]) || c[axis] > i64::from(place[1][axis]))
    });
    let put = |by: [i64; 2]| {
        let corners = wide.map(|c| [(c[0] + by[0]) as u16, (c[1] + by[1]) as u16]);
        with_corners(record, corners)
    };
    if !leaves && in_range(&wide, [0, 0]) {
        return Ok(put([0, 0]));
    }
    if fills_page(place) {
        return Err(OUT_OF_RANGE);
    }
    // Whole repeats of the place, the least corner's staying nearest the place first.
    let steps = |axis: usize| -> Vec<i64> {
        // A picture mirrored on an axis is the same again only after two places along it.
        let mirrored = is_mirrored(
            &record,
            if axis == 0 {
                MirrorAxis::Across
            } else {
                MirrorAxis::UpDown
            },
        );
        let length = period(place, axis) * if mirrored { 2 } else { 1 };
        let least = wide.iter().map(|c| c[axis]).min().unwrap_or(0);
        let mut all: Vec<i64> = (-300..=300).map(|k| k * length).collect();
        all.sort_by_key(|by| ((least + by - i64::from(place[0][axis])).abs(), by.abs()));
        all
    };
    for x in steps(0) {
        for y in steps(1) {
            if in_range(&wide, [x, y]) {
                let mut out = put([x, y]);
                out = with_own_place(out, Some(place));
                return Ok(out);
            }
        }
    }
    Err(OUT_OF_RANGE)
}

/// The record with the picture repeated `across` and `down` times as often, as `scaled`, but with
/// a place of its own when the window leaves the place `on_page` (the picture then repeats in its
/// place).
pub fn scaled_within(
    record: Record,
    on_page: Place,
    across: f64,
    down: f64,
) -> Result<Record, &'static str> {
    if !(across > 0.0 && down > 0.0) {
        return Err("a repeat count is above 0");
    }
    let corners = wide(&record);
    let origin = corners[0];
    let out = corners.map(|c| {
        std::array::from_fn(|axis| {
            let factor = [across, down][axis];
            (origin[axis] as f64 + (c[axis] - origin[axis]) as f64 * factor).round() as i64
        })
    });
    if out == corners {
        return Err("nothing changes");
    }
    settled(record, out, on_page)
}

/// The record with the window shifted by `across` and `down` (in 8.8 pixels), as `shifted`, but with
/// a place of its own when the window leaves the place `on_page`.
pub fn shifted_within(
    record: Record,
    on_page: Place,
    across: i32,
    down: i32,
) -> Result<Record, &'static str> {
    let corners = wide(&record);
    let out = corners.map(|c| [c[0] + i64::from(across), c[1] + i64::from(down)]);
    if out == corners {
        return Err("nothing changes");
    }
    settled(record, out, on_page)
}

/// The record laid from above with the picture a part of its page (`on_page` is the place it has):
/// the record takes that place as its own, so that the picture repeats in it.
pub fn laid_from_above(record: Record, mapping: u8, on_page: Place) -> Record {
    let record = with_mapping(record, mapping);
    if fills_page(on_page) {
        record
    } else {
        with_own_place(record, Some(own_place(&record).unwrap_or(on_page)))
    }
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

    /// An upright wall across the channel along the x axis: top left, bottom left, top right, bottom
    /// right as a viewer standing at larger z (looking along -z) sees them, 6 m wide, 2 m high.
    fn wall() -> [Point; 4] {
        let m = |x: i32, y: i32| [x * UNIT, y * UNIT, 0];
        [m(-3, 2), m(-3, 0), m(3, 2), m(3, 0)]
    }

    #[test]
    fn an_upright_face_has_axes_as_a_viewer_in_front_of_it_sees_them() {
        let (side, down) = axes(wall()).expect("an upright face has axes");
        // Corner 0 to 1 runs down the wall and 0 to 2 across it to the viewer's right.
        assert!(
            side[0].abs() < 1e-9 && (side[1] + 2.0).abs() < 1e-9,
            "{side:?}"
        );
        assert!(
            (down[0] - 6.0).abs() < 1e-9 && down[1].abs() < 1e-9,
            "{down:?}"
        );
    }

    #[test]
    fn an_upright_face_takes_turns_and_flips_and_four_turns_come_round() {
        let face = wall();
        for order in 0..8 {
            let mut at = order;
            for _ in 0..4 {
                let next = turned(at, face, Turn::Left).expect("an upright face turns");
                assert_ne!(next, at);
                assert_eq!(turned(next, face, Turn::Right), Some(at));
                at = next;
            }
            assert_eq!(at, order);
        }
        assert_eq!(longest_axis(face), Some(FaceAxis::Down));
        assert!(along_longest(0, face).is_some());
    }

    #[test]
    fn a_face_seen_from_the_other_side_turns_the_other_way_round_on_the_ground() {
        // The same wall listed as seen from behind: its right is the other way along x.
        let behind: [Point; 4] = {
            let w = wall();
            [w[2], w[3], w[0], w[1]]
        };
        let (_, down) = axes(behind).expect("axes");
        assert!((down[0] - 6.0).abs() < 1e-9, "{down:?}");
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
    fn a_window_inside_its_place_is_left_and_one_that_leaves_gets_a_place_of_its_own() {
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
        assert_eq!(own_place(&own), None);
        assert!(!fills_page(place));
        assert!(fills_page(place_of(&full())));
        // Zoomed in stays inside (no place of its own); repeated more it leaves.
        let zoomed = scaled_within(own, place, 0.5, 0.5).unwrap();
        assert!(inside(&zoomed, place));
        assert_eq!(own_place(&zoomed), None);
        let twice = scaled_within(own, place, 2.0, 2.0).unwrap();
        assert_eq!(own_place(&twice), Some(place));
        // The corners are the same picture, whole repeats of the place away at most.
        let (was, now) = (wide(&scaled(own, 2.0, 2.0).unwrap()), wide(&twice));
        for (a, b) in was.iter().zip(&now) {
            for axis in 0..2 {
                assert_eq!((a[axis] - b[axis]).rem_euclid(period(place, axis)), 0);
            }
        }
        let moved = shifted_within(own, place, 1, 0).unwrap();
        assert_eq!(own_place(&moved), Some(place));
        // A place of its own is kept, and taken as the one the window must stay in.
        let again = shifted_within(twice, [[0, 0], [0xFFFF, 0xFFFF]], 0x300, 0).unwrap();
        assert_eq!(own_place(&again), Some(place));
    }

    #[test]
    fn a_picture_a_part_of_its_page_that_is_repeated_far_keeps_its_corners_in_the_range() {
        // A 64 pixel place, 8 times over: 512 pixels, which the record cannot hold; 3 times, 192
        // pixels, is moved only by whole repeats.
        let place = [[0x4000, 0x4000], [0x7FFF, 0x7FFF]];
        let own = with_corners(
            [0; RECORD],
            [
                [0x4000, 0x4000],
                [0x7FFF, 0x4000],
                [0x4000, 0x7FFF],
                [0x7FFF, 0x7FFF],
            ],
        );
        assert!(scaled_within(own, place, 3.0, 3.0).is_ok());
        assert!(scaled_within(own, place, 8.0, 8.0).is_err());
        // Moved far, then the other way: the corners come back to where they were.
        let far = shifted_within(own, place, 0x5000, 0).unwrap();
        let back = shifted_within(far, place, -0x5000, 0).unwrap();
        assert_eq!(corners_of(&back), corners_of(&own));
    }

    #[test]
    fn a_page_laid_from_above_gets_the_place_only_when_it_is_a_part() {
        let part = [[0x4000, 0], [0x7FFF, 0x3FFF]];
        let whole = [[0, 0], [0xFFFF, 0xFFFF]];
        assert_eq!(
            own_place(&laid_from_above([0; RECORD], 1, part)),
            Some(part)
        );
        assert_eq!(own_place(&laid_from_above([0; RECORD], 1, whole)), None);
        assert_eq!(laid_from_above([0; RECORD], 1, whole)[MAPPING_AT], 1);
    }

    #[test]
    fn the_place_is_four_numbers_and_the_games_records_have_none() {
        let place = [[0x0100, 0x0200], [0x7FFF, 0x80FF]];
        let record = with_own_place([0; RECORD], Some(place));
        assert_eq!(own_place(&record), Some(place));
        assert_eq!(
            &record[PLACE_AT..PLACE_AT + 8],
            [0, 1, 0, 2, 0xFF, 0x7F, 0xFF, 0x80]
        );
        assert_eq!(own_place(&with_own_place(record, None)), None);
        assert_eq!(own_place(&[0; RECORD]), None);
        // Not a place: the most is not above the least.
        let flat = with_own_place([0; RECORD], Some([[5, 5], [5, 9]]));
        assert_eq!(own_place(&flat), None);
    }

    /// The corners' differences from the first corner, as whole numbers.
    fn spans(record: &Record) -> [[i64; 2]; 4] {
        let c = wide(record);
        c.map(|p| [p[0] - c[0][0], p[1] - c[0][1]])
    }

    #[test]
    fn the_corners_of_a_quad_keep_one_mapping_whatever_is_done_to_the_picture() {
        // A picture a quarter of the page in the middle, its four corners as a face lays them.
        let place = [[0x4000, 0x4000], [0x7FFF, 0x7FFF]];
        let own = with_corners(
            [0; RECORD],
            [
                [0x4000, 0x4000],
                [0x7FFF, 0x4000],
                [0x4000, 0x7FFF],
                [0x7FFF, 0x7FFF],
            ],
        );
        let same_shape = |a: &Record, b: &Record, across: f64, down: f64| {
            // The corners' spans are the old spans times the repeat (or the same for a shift): no
            // corner moved on its own.
            let (was, now) = (spans(a), spans(b));
            for k in 0..4 {
                let want = [
                    (was[k][0] as f64 * across).round() as i64,
                    (was[k][1] as f64 * down).round() as i64,
                ];
                assert_eq!(now[k], want, "corner {k}");
            }
        };
        for times in [2.0, 3.0] {
            let scaled = scaled_within(own, place, times, times).unwrap();
            same_shape(&own, &scaled, times, times);
            assert_eq!(own_place(&scaled), Some(place));
        }
        for by in [1, 0x2000, 0x5000, -0x3000] {
            let shifted = shifted_within(own, place, by, -by / 2).unwrap();
            same_shape(&own, &shifted, 1.0, 1.0);
        }
        // A repeat and then a shift far out, which moves the corners by whole repeats of the place.
        let twice = scaled_within(own, place, 2.0, 2.0).unwrap();
        let far = shifted_within(twice, place, 0xA000, 0x7000).unwrap();
        same_shape(&twice, &far, 1.0, 1.0);
        // A quad whose corners are not a parallelogram of the window keeps its own shape too.
        let skew = with_corners(
            [0; RECORD],
            [
                [0x4000, 0x4000],
                [0x7000, 0x4800],
                [0x4400, 0x7FFF],
                [0x7FFF, 0x7000],
            ],
        );
        let moved = shifted_within(
            scaled_within(skew, place, 2.0, 2.0).unwrap(),
            place,
            0x6000,
            0x300,
        )
        .unwrap();
        let twice = scaled_within(skew, place, 2.0, 2.0).unwrap();
        same_shape(&twice, &moved, 1.0, 1.0);
        // Laid from above leaves the corners alone.
        let above = laid_from_above(own, 2, place);
        assert_eq!(spans(&above), spans(&own));
    }

    #[test]
    fn the_mirrored_repeat_takes_the_page_as_its_place_and_switches_off_again() {
        use MirrorAxis::{Across, UpDown};
        let plain: Record = [0; RECORD];
        assert!(!is_mirrored(&plain, Across) && !is_mirrored(&plain, UpDown));
        let page: Place = [[0, 0], [0xFFFF, 0xFFFF]];
        let on = with_mirrored(plain, Across, true, page);
        assert!(is_mirrored(&on, Across) && !is_mirrored(&on, UpDown));
        assert_eq!(own_place(&on), Some(page));
        // A picture that is a part of its page mirrors in that part.
        let part: Place = [[0x4000, 0x2000], [0x7FFF, 0x3FFF]];
        assert_eq!(
            own_place(&with_mirrored(plain, UpDown, true, part)),
            Some(part)
        );
        // A place of its own is kept.
        let own = with_own_place(plain, Some(part));
        assert_eq!(
            own_place(&with_mirrored(own, Across, true, page)),
            Some(part)
        );
        // The axes are independent.
        let both = with_mirrored(on, UpDown, true, page);
        assert!(is_mirrored(&both, Across) && is_mirrored(&both, UpDown));
        let only_up = with_mirrored(both, Across, false, page);
        assert!(!is_mirrored(&only_up, Across) && is_mirrored(&only_up, UpDown));
        // Off: the flag goes, nothing else.
        let off = with_mirrored(on, Across, false, page);
        assert!(!is_mirrored(&off, Across));
        assert_eq!(own_place(&off), Some(page));
        assert_eq!(off[MIRROR_AT + 1..], on[MIRROR_AT + 1..]);
    }

    #[test]
    fn a_picture_mirrored_on_an_axis_moves_by_two_places_along_it_only() {
        use MirrorAxis::{Across, UpDown};
        let part: Place = [[0x4000, 0x4000], [0x7FFF, 0x7FFF]];
        let place_length = period(part, 0);
        let record = with_corners(
            with_own_place([0u8; RECORD], Some(part)),
            [
                [0x4000, 0x4000],
                [0x7000, 0x4000],
                [0x4000, 0x7000],
                [0x7000, 0x7000],
            ],
        );
        // Corners one place to the right, and out of the 16 bit range by a whole place further.
        let far = |by: i64| wide(&record).map(|c| [c[0] + by, c[1]]);
        let plain = settled(record, far(place_length), part).unwrap();
        // The plain one came back by one place; the one mirrored across cannot (that copy is
        // flipped) and comes back by two, or is refused.
        assert_eq!(corners_of(&plain)[0][0], 0x4000);
        let across = settled(
            with_mirrored(record, Across, true, part),
            far(place_length),
            part,
        )
        .unwrap();
        assert!(across != plain);
        let moved = corners_of(&across)[0][0];
        assert_eq!(
            (i64::from(moved) - 0x4000 - place_length).rem_euclid(2 * place_length),
            0
        );
        // Mirrored only up and down, the move along u is one place as for a plain picture.
        let up_down = settled(
            with_mirrored(record, UpDown, true, part),
            far(place_length),
            part,
        )
        .unwrap();
        assert_eq!(corners_of(&up_down)[0][0], 0x4000);
    }
}
