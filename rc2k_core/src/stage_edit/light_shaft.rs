//! Light shafts ("god rays"): a leaning face with no picture of its own and, over it, a picture the
//! game draws by adding its light (streaks of grey), fading from clear at the foot to a part of
//! full at the top. The pure rules: how a texture's record says it is drawn (`DrawKind`), the
//! opacity of a shaft's four corners by their heights, and the way to lay the picture so that its
//! streaks run along the face's height.

use super::image::Point;
use super::lines_cut::{PICTURE_CORNER, picture_place};
use super::look::{Look, switch};

/// Where a texture kind's record says how its picture is drawn over another.
pub const DRAW_AT: usize = 0x24;

/// How a picture that lies over a face's own is drawn (the record's byte at `DRAW_AT`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawKind {
    /// The ordinary picture over: blended over the picture beneath by its opacity.
    Blended,
    /// A shadow: what lies beneath is multiplied by one minus the picture's grey (its opacity),
    /// darkening it (and the car on it, by the shadow's opacity).
    Shadow,
    /// Its light added to what lies beneath: a light shaft, a flare.
    Added,
    /// The second picture is not drawn: the face shows its own picture alone, drawn plain.
    NotDrawn,
}

impl DrawKind {
    /// The kind a record's byte stands for (none for a byte past the four the game draws).
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Blended),
            1 => Some(Self::Shadow),
            2 => Some(Self::Added),
            3 => Some(Self::NotDrawn),
            _ => None,
        }
    }

    /// The kind a texture kind's record (its bytes from the start of the record) names.
    pub fn of_record(record: &[u8]) -> Option<Self> {
        record.get(DRAW_AT).copied().and_then(Self::from_byte)
    }

    /// What the browser says of a texture drawn this way (nothing for the usual blend).
    pub fn mark(self) -> Option<&'static str> {
        match self {
            Self::Added => Some("adds light when laid over"),
            Self::Shadow => Some("darkens when laid over"),
            Self::Blended | Self::NotDrawn => None,
        }
    }

    /// The same in a few words for a thumbnail's corner, the longest first: the caller takes the
    /// first that fits the thumbnail.
    pub fn badges(self) -> &'static [&'static str] {
        match self {
            Self::Added => &["+light over", "+light", "+"],
            Self::Shadow => &["darkens over", "darkens", "dark"],
            Self::Blended | Self::NotDrawn => &[],
        }
    }
}

/// The picture of the game's own light shafts: the kind of TX0736's first cell (grey streaks
/// along the picture's width), the one a shaft gets when no other additive texture is chosen.
pub const SHAFT_KIND: u32 = 0x2E00;

/// The opacity at a shaft's top corners (of 255): the game's shafts show about three fifths there.
pub const TOP_OPACITY: u8 = 153;

/// The type byte's bits above the order (the game's shafts have the bit 8).
pub const SHAFT_TYPE_BITS: u8 = 0x08;

/// The switches of the game's shafts: not driven on (0x80), and the bits 0x40 and 0x02 its makers
/// set on them; the bit that takes light from lamps (0x04) is clear.
pub const SHAFT_SWITCHES: u16 = switch::NO_DRIVE | 0x42;
/// The switches bit that makes a face take the light of nearby lamps.
const LAMP_LIT: u16 = 0x04;

/// Which way a face rises: along the edges from corner 0 to 2 and 1 to 3 (`Down`, the usual
/// order of the game's corners: 1 beside 0, 2 below 0) or along those from 0 to 1 and 2 to 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rise {
    Down,
    Across,
}

/// The way a face with these corner `heights` (larger is higher) rises, and its corners at the foot
/// (the pair at the lower ends of the edges it rises along). `None` for a face with no height.
fn foot_of(heights: [i32; 4]) -> Option<(Rise, [usize; 2])> {
    let rise = |a: usize, b: usize| i64::from(heights[b]) - i64::from(heights[a]);
    let across = (rise(0, 1) + rise(2, 3)).abs();
    let down = (rise(0, 2) + rise(1, 3)).abs();
    let (way, ends) = if down >= across {
        (Rise::Down, [[0, 1], [2, 3]])
    } else {
        (Rise::Across, [[0, 2], [1, 3]])
    };
    let mean = |pair: [usize; 2]| i64::from(heights[pair[0]]) + i64::from(heights[pair[1]]);
    match mean(ends[0]).cmp(&mean(ends[1])) {
        std::cmp::Ordering::Less => Some((way, ends[0])),
        std::cmp::Ordering::Greater => Some((way, ends[1])),
        std::cmp::Ordering::Equal => None,
    }
}

/// The opacity of a face's four corners by their heights (`heights`: larger is higher): the pair
/// at the foot of the face is clear, the pair at its top has `TOP_OPACITY`. `None` for a face with
/// no height.
pub fn fade_by_height(heights: [i32; 4]) -> Option<[u8; 4]> {
    let (_, foot) = foot_of(heights)?;
    Some(std::array::from_fn(|k| {
        if foot.contains(&k) { 0 } else { TOP_OPACITY }
    }))
}

/// The order (the type byte's low three bits) that lays the picture with its width along the
/// face's height, given the face's corner `heights` and its current order `own`. The current order
/// stays when it does it already. `None` for a face with no height.
pub fn order_for_streaks(heights: [i32; 4], own: u8) -> Option<u8> {
    let (way, _) = foot_of(heights)?;
    let fits = |order: usize| {
        // The picture's width (its first axis) runs along the edges the face rises along.
        let at = |slot: usize| picture_place(PICTURE_CORNER[order * 4 + slot]);
        let (a, b) = match way {
            Rise::Down => (0, 2),
            Rise::Across => (0, 1),
        };
        at(a)[1] == at(b)[1] && at(a)[0] != at(b)[0]
    };
    let own = usize::from(own & 7);
    if fits(own) {
        return Some(own as u8);
    }
    (0..8).find(|&o| fits(o)).map(|o| o as u8)
}

/// The look and the four opacities that make a face a light shaft with `texture` (the slot of an
/// additive texture) as its picture over: no picture of its own, the picture over laid with its
/// streaks along the face's height, the shafts' type bit and switches, the opacity fading from the
/// foot. `corners` are the face's four corner points. `None` for a face with no height.
pub fn shaft_of(look: Look, corners: [Point; 4], texture: u16) -> Option<(Look, [u8; 4])> {
    let heights = corners.map(|p| p[1]);
    let order = order_for_streaks(heights, look.kind)?;
    let mut shaft = look.with_first_texture(0);
    shaft.kind = (look.kind & !7) | SHAFT_TYPE_BITS | order;
    shaft = shaft.with_second(texture);
    shaft.switches = (look.switches & !LAMP_LIT) | SHAFT_SWITCHES;
    Some((shaft, fade_by_height(heights)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_draw_bytes_have_names() {
        assert_eq!(DrawKind::from_byte(2), Some(DrawKind::Added));
        assert_eq!(DrawKind::from_byte(1), Some(DrawKind::Shadow));
        assert_eq!(DrawKind::from_byte(4), None);
        let mut record = [0u8; 0x80];
        record[DRAW_AT] = 2;
        assert_eq!(DrawKind::of_record(&record), Some(DrawKind::Added));
        assert_eq!(DrawKind::of_record(&record[..0x20]), None);
        assert_eq!(DrawKind::Added.mark(), Some("adds light when laid over"));
        assert_eq!(DrawKind::Shadow.mark(), Some("darkens when laid over"));
        assert_eq!(DrawKind::Added.badges()[0], "+light over");
        assert!(DrawKind::Blended.badges().is_empty());
        assert_eq!(DrawKind::Blended.mark(), None);
    }

    #[test]
    fn the_foot_is_clear_and_the_top_is_a_part_of_full() {
        assert_eq!(
            fade_by_height([107, 107, 127, 127]),
            Some([0, 0, TOP_OPACITY, TOP_OPACITY])
        );
        // Rising along 0 to 1: the foot is the pair 0 and 2.
        assert_eq!(
            fade_by_height([114, 127, 109, 122]),
            Some([0, TOP_OPACITY, 0, TOP_OPACITY])
        );
        // The game's leaning face 40110: the foot's corners differ in height but both are clear.
        assert_eq!(
            fade_by_height([109, 111, 120, 125]),
            Some([0, 0, TOP_OPACITY, TOP_OPACITY])
        );
        assert_eq!(fade_by_height([7; 4]), None);
    }

    #[test]
    fn a_shaft_has_no_picture_of_its_own_and_fades_from_the_foot() {
        let corners = quad([0, 0, 10, 10]);
        let look = Look {
            kind: 0x01,
            texture: 5,
            switches: 0x04,
            ..Look::default()
        };
        let (shaft, opacity) = shaft_of(look, corners, 9).expect("a shaft");
        assert_eq!((shaft.texture, shaft.second_texture), (0, 9));
        assert_eq!(shaft.kind & 0x08, 0x08);
        assert_eq!(shaft.second_kind, shaft.kind & 7);
        assert_eq!(shaft.switches & switch::NO_DRIVE, switch::NO_DRIVE);
        assert_eq!(shaft.switches & 0x04, 0);
        // The foot is the lower pair of corners, which are 0 and 1 here.
        assert_eq!(opacity, [0, 0, TOP_OPACITY, TOP_OPACITY]);
        assert!(shaft_of(look, quad([3; 4]), 9).is_none());
    }

    fn quad(heights: [i32; 4]) -> [Point; 4] {
        std::array::from_fn(|k| [k as i32, heights[k], 0])
    }

    #[test]
    fn the_picture_width_runs_along_the_tall_edge() {
        // Tall along corner 0 to 2 (the face's "down"): order 0 puts the width along 0 to 1, so a
        // different order is wanted, and it puts the width along 0 to 2.
        let order = order_for_streaks([0, 0, 10, 10], 0).expect("an order");
        let at = |slot: usize| picture_place(PICTURE_CORNER[usize::from(order) * 4 + slot]);
        assert_eq!(at(0)[1], at(2)[1]);
        assert_ne!(at(0)[0], at(2)[0]);
        // Tall along corner 0 to 1: order 0 has the width there already and stays.
        assert_eq!(order_for_streaks([0, 10, 0, 10], 0), Some(0));
        // No height, no answer.
        assert_eq!(order_for_streaks([5; 4], 0), None);
    }
}
