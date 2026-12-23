//! The edges drawn in a road's picture: the grass, the dirt or the painted line a picture has along
//! its sides, as a share of the picture's width.
//!
//! A road that meets another shows its drawn edges only where the road has an edge: they follow the
//! kerbs round a junction's corners and none is drawn across the mouth of a side road
//! (`junction_middle`). The shares are measured from the picture once, when it is chosen, and kept
//! with the road's section: what a stage builds never depends on the pictures an install has.

use super::EditError;
use super::face_pictures::tile_corners;
use super::lines::{Line, Spec};
use super::road_sections::RoadSection;
use crate::gfx::big_picture::BigPicture;
use serde::{Deserialize, Serialize};

/// The most of a picture's width a drawn edge takes, in percent: some of the road's inside is left
/// between two.
pub const MOST: u8 = 40;

/// How much of the width of a section's road picture is a drawn edge, in percent, on the driver's
/// left and right (0 is none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, try_from = "Text", into = "Text")]
pub struct DrawnEdges {
    pub left: u8,
    pub right: u8,
}

/// The edges as a file has them.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Text {
    left: u8,
    right: u8,
}

impl TryFrom<Text> for DrawnEdges {
    type Error = String;

    fn try_from(t: Text) -> Result<Self, String> {
        if t.left > MOST || t.right > MOST {
            return Err(format!(
                "a road picture's drawn edge is {MOST} percent of its width at the most, not {}",
                t.left.max(t.right)
            ));
        }
        Ok(Self {
            left: t.left,
            right: t.right,
        })
    }
}

impl From<DrawnEdges> for Text {
    fn from(e: DrawnEdges) -> Self {
        Self {
            left: e.left,
            right: e.right,
        }
    }
}

impl DrawnEdges {
    /// The wider of these and `other`, side by side.
    pub fn widest(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            right: self.right.max(other.right),
        }
    }
}

/// How much of the picture beside a drawn edge is taken for the clean road, as a share of the width
/// (some of a wheel track's: the road's middle may have a drawn strip again).
const ROOM: f64 = 0.08;

/// The drawn edges of a picture as its shares are counted: from its side 0 and from its side 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Across([f64; 2]);

impl Across {
    /// The edges of a picture whose side 0 lies on the driver's left (`left_first`) or right.
    pub fn new(edges: DrawnEdges, left_first: bool) -> Self {
        let share = |percent: u8| f64::from(percent) / 100.0;
        let (left, right) = (share(edges.left), share(edges.right));
        Self(if left_first {
            [left, right]
        } else {
            [right, left]
        })
    }

    pub fn is_none(&self) -> bool {
        self.0 == [0.0; 2]
    }

    /// The place across the picture `share` in from its side `side`.
    fn from_side(side: usize, share: f64) -> f64 {
        if side == 0 { share } else { 1.0 - share }
    }

    /// How wide the strip of the drawn edge on `side` is, as a share of the width; none for a side
    /// with no drawn edge.
    pub fn strip(&self, side: usize) -> Option<f64> {
        Some(self.0[side]).filter(|&share| share > 0.0)
    }

    /// Where across the picture the line is that the drawn edge on `side` ends at: the picture
    /// between the two runs on past a mouth as it is.
    pub fn line(&self, side: usize) -> Option<f64> {
        self.strip(side).map(|share| Self::from_side(side, share))
    }

    /// The lines the drawn edges end at.
    pub fn lines(&self) -> Vec<f64> {
        (0..2).filter_map(|side| self.line(side)).collect()
    }

    /// Where across the picture a mouth's place that lies at `across` is shown: past the line a
    /// drawn edge ends at the clean road beside the edge is laid instead, to and fro at the road's
    /// own size, for as far as the place is past it.
    pub fn inside(&self, across: f64) -> f64 {
        let past = |side: usize, from_side: f64| {
            let strip = self.strip(side).filter(|&strip| from_side < strip)?;
            let way = (strip - from_side).rem_euclid(2.0 * ROOM);
            let to_and_fro = way.min(2.0 * ROOM - way);
            Some(Self::from_side(side, strip + to_and_fro))
        };
        past(0, across)
            .or_else(|| past(1, 1.0 - across))
            .unwrap_or(across)
    }

    /// The lines between `places` across the picture where what `inside` shows turns back.
    pub fn turns(&self, places: impl Iterator<Item = f64>) -> Vec<f64> {
        let (least, most) = places.fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
            (least.min(at), most.max(at))
        });
        let mut out = Vec::new();
        for side in 0..2 {
            let Some(strip) = self.strip(side) else {
                continue;
            };
            let furthest = if side == 0 { least } else { 1.0 - most };
            out.extend(
                (1..)
                    .map(|n| strip - f64::from(n) * ROOM)
                    .take_while(|&at| at > furthest)
                    .map(|at| Self::from_side(side, at)),
            );
        }
        out
    }
}

/// The places a picture is looked at, across it and along it.
const LOOKS: usize = 64;
/// How far a side's colour must be from the picture's own, as the distance between two colours of
/// 0 .. 255 a part, for the side to be a drawn edge: grass or a painted line beside a road is 80 to
/// 200 away, a wheel track or a seam under 75.
const UNLIKE: f64 = 80.0;
/// The share of the width from a side its drawn edge begins in.
const BEGINS_IN: f64 = 1.0 / 8.0;
/// How much more unlike the road's colour, pixel by pixel, a line is than the most even one on its
/// side of the road, and still clean road: loose stones and tufts beside a grass edge are more.
const CLEAN: f64 = 1.3;

/// The edges drawn in a road's picture as a road shows it: `record` is its texture's info record,
/// `kind` the texture's kind and `order` the order of a face's corners the road lays it in;
/// `sheet` the picture the record names a part of. The colour of each line along the road is told
/// against the middle one of the lines about the road's middle: a side has a drawn edge where a
/// line near it is `UNLIKE` that, as wide as it takes to come to the clean road, whose pixels are as near
/// that colour as any on that side.
pub fn measure(
    sheet: &BigPicture,
    record: &[u8],
    kind: u32,
    order: u8,
) -> Result<DrawnEdges, EditError> {
    let corners = tile_corners(record, order, kind)?;
    let (width, height) = (sheet.width as usize, sheet.height as usize);
    if width == 0 || height == 0 || sheet.pixels.len() != width * height {
        return Err(EditError::new("a road's picture is empty"));
    }
    // (A picture corner is in parts of a page, whatever the size of the picture on it.)
    let page = f64::from(1u32 << 24);
    let colour = |along: f64, across: f64| -> [f64; 3] {
        let at = |axis: usize, side: usize| {
            let c = |k: usize| f64::from(corners[k][axis]) / page;
            let share = (1.0 - along) * (1.0 - across) * c(0)
                + along * (1.0 - across) * c(1)
                + (1.0 - along) * across * c(2)
                + along * across * c(3);
            (share.rem_euclid(1.0) * side as f64) as usize % side
        };
        let pixel = sheet.pixels[at(1, height) * width + at(0, width)];
        [16, 8, 0].map(|shift| f64::from(pixel >> shift & 0xFF))
    };
    let place = |n: usize| (n as f64 + 0.5) / LOOKS as f64;
    let pixels: Vec<Vec<[f64; 3]>> = (0..LOOKS)
        .map(|across| {
            (0..LOOKS)
                .map(|along| colour(place(along), place(across)))
                .collect()
        })
        .collect();
    let lines: Vec<[f64; 3]> = pixels
        .iter()
        .map(|line| std::array::from_fn(|n| line.iter().map(|c| c[n]).sum::<f64>() / LOOKS as f64))
        .collect();
    let own: [f64; 3] = std::array::from_fn(|part| {
        let mut about: Vec<f64> = lines[LOOKS / 4..LOOKS - LOOKS / 4]
            .iter()
            .map(|c| c[part])
            .collect();
        about.sort_by(f64::total_cmp);
        about[about.len() / 2]
    });
    let apart = |c: &[f64; 3]| {
        (0..3)
            .map(|n| (c[n] - own[n]) * (c[n] - own[n]))
            .sum::<f64>()
            .sqrt()
    };
    let unlike: Vec<f64> = lines.iter().map(apart).collect();
    let uneven: Vec<f64> = pixels
        .iter()
        .map(|line| line.iter().map(apart).sum::<f64>() / LOOKS as f64)
        .collect();
    let edge = |line: &dyn Fn(usize) -> usize| -> u8 {
        let begins = (BEGINS_IN * LOOKS as f64) as usize;
        let most = usize::from(MOST) * LOOKS / 100;
        let peak = (0..begins)
            .max_by(|&a, &b| unlike[line(a)].total_cmp(&unlike[line(b)]))
            .unwrap_or(0);
        if unlike[line(peak)] < UNLIKE {
            return 0;
        }
        let evenest = (peak..LOOKS / 2)
            .map(|n| uneven[line(n)])
            .fold(f64::INFINITY, f64::min);
        let ends = (peak..most)
            .find(|&n| uneven[line(n)] <= evenest * CLEAN)
            .unwrap_or(most);
        (ends * 100).div_ceil(LOOKS).min(usize::from(MOST)) as u8
    };
    // (A road's face has its corners 0 and 1 along its left edge, 2 and 3 along its right.)
    Ok(DrawnEdges {
        left: edge(&|n| n),
        right: edge(&|n| LOOKS - 1 - n),
    })
}

/// The sections of `line`, if it is a road's: its first and those that start at its points, each
/// with its point's number.
fn sections_mut(line: &mut Line) -> Vec<(usize, &mut RoadSection)> {
    let Spec::Road(road) = &mut line.spec else {
        return Vec::new();
    };
    let own = line.points.iter_mut().enumerate();
    std::iter::once((0, &mut road.first))
        .chain(own.filter_map(|(k, p)| Some((k, p.section.as_mut()?))))
        .collect()
}

/// A road's picture whose drawn edges could not be measured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// The road line and the number of the point whose section shows the picture.
    pub line: u32,
    pub point: usize,
    pub texture: u16,
    pub why: String,
}

/// Gives each section of the road lines `lines` that has none yet the drawn edges of its pictures,
/// the widest of its road's own and its run's (`of`: those of a texture as a road of the given
/// look's order shows it, or why they cannot be told). Whether any was given, and the pictures
/// that could not be read, each once a line: a section with one stays as it is.
pub fn fill(
    lines: &mut [Line],
    mut of: impl FnMut(u16, u8) -> Result<DrawnEdges, String>,
) -> (bool, Vec<Unread>) {
    let mut given = false;
    let mut unread: Vec<Unread> = Vec::new();
    for line in lines {
        let id = line.id;
        for (point, section) in sections_mut(line) {
            if section.drawn_edges.is_some() {
                continue;
            }
            let mut widest = Some(DrawnEdges::default());
            for texture in section.run.textures(section.road.texture) {
                match of(texture, section.road.kind & 7) {
                    Ok(one) => widest = widest.map(|all| all.widest(one)),
                    Err(why) => {
                        widest = None;
                        if !unread.iter().any(|u| u.line == id && u.texture == texture) {
                            unread.push(Unread {
                                line: id,
                                point,
                                texture,
                                why,
                            });
                        }
                    }
                }
            }
            if widest.is_some() {
                section.drawn_edges = widest;
                given = true;
            }
        }
    }
    (given, unread)
}

/// Takes the drawn edges off each section of `after` whose road pictures are not those `before`
/// (the line before the change, with as many points) had there, while its drawn edges are still
/// that one's: they are another picture's.
pub fn forget_changed(before: &Line, after: &mut Line) {
    if before.points.len() != after.points.len() {
        return;
    }
    let pictures = |s: &RoadSection| (s.road.texture, s.road.kind & 7, s.run);
    for k in 0..after.points.len().max(1) {
        if let (Some(was), Some(now)) = (before.section_from(k), after.section_from_mut(k))
            && pictures(&was) != pictures(now)
            && was.drawn_edges == now.drawn_edges
        {
            now.drawn_edges = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::road_junction::tests as j;
    use super::*;

    const GRASS: u32 = 0xFF28_5A14;
    const TRACK: u32 = 0xFF82_8278;
    const SIDE: u32 = 100;

    /// A picture 100 pixels wide, as a road running up it, whose colour across it is `of`.
    fn picture(of: impl Fn(u32, u32) -> u32) -> BigPicture {
        BigPicture {
            width: SIDE,
            height: SIDE,
            pixels: (0..SIDE * SIDE).map(|n| of(n % SIDE, n / SIDE)).collect(),
        }
    }

    /// A record that shows the whole page: its corners 0 .. 3 at the page's top left, top right,
    /// bottom left and bottom right.
    fn record() -> [u8; 16] {
        let mut record = [0u8; 16];
        for c in 0..4usize {
            let (u, v) = (0xFF00 * (c as u16 & 1), 0xFF00 * (c as u16 >> 1));
            record[4 * c..4 * c + 2].copy_from_slice(&u.to_le_bytes());
            record[4 * c + 2..4 * c + 4].copy_from_slice(&v.to_le_bytes());
        }
        record
    }

    /// Where across the page the road's left side and right side lie for the look's order `order`,
    /// with whether the road runs along the page's x.
    fn sides(order: u8) -> (bool, bool) {
        let c = tile_corners(&record(), order, 0).unwrap();
        let along_x = c[0][0] != c[1][0];
        let axis = usize::from(along_x);
        (along_x, c[0][axis] < c[2][axis])
    }

    #[test]
    fn an_edge_is_measured_on_the_side_of_the_road_it_is_drawn_on_in_every_order() {
        for order in 0..8 {
            let (along_x, left_first) = sides(order);
            let sheet = picture(|x, y| {
                let across = if along_x { y } else { x };
                let from_left = if left_first {
                    across
                } else {
                    SIDE - 1 - across
                };
                if !(10..70).contains(&from_left) {
                    GRASS
                } else {
                    TRACK
                }
            });
            let DrawnEdges { left, right } = measure(&sheet, &record(), 0, order).unwrap();
            assert!((9..=12).contains(&left), "{order}: left {left}");
            assert!((29..=32).contains(&right), "{order}: right {right}");
        }
    }

    #[test]
    fn loose_stones_beside_an_edge_are_part_of_it_and_a_strip_in_the_middle_is_not() {
        let (along_x, left_first) = sides(0);
        let across = |x: u32, y: u32| {
            let across = if along_x { y } else { x };
            if left_first {
                across
            } else {
                SIDE - 1 - across
            }
        };
        let sheet = picture(|x, y| match across(x, y) {
            0..10 => GRASS,
            10..20 if (x + y) % 3 == 0 => 0xFFF0_F0F0,
            45..55 => GRASS,
            _ if (x * 7 + y * 3) % 5 == 0 => 0xFF76_766C,
            _ => TRACK,
        });
        let edges = measure(&sheet, &record(), 0, 0).unwrap();
        assert!((19..=22).contains(&edges.left), "{edges:?}");
        assert_eq!(edges.right, 0);
    }

    #[test]
    fn an_even_road_and_a_worn_one_have_no_drawn_edge() {
        let none = DrawnEdges::default();
        assert_eq!(measure(&picture(|_, _| TRACK), &record(), 0, 0), Ok(none));
        // (Wheel tracks and a seam a little darker than the road.)
        let worn = picture(|x, _| {
            if x < 4 || (20..35).contains(&x) {
                0xFF60_6058
            } else {
                TRACK
            }
        });
        for order in 0..8 {
            assert_eq!(measure(&worn, &record(), 0, order), Ok(none), "{order}");
        }
    }

    #[test]
    fn a_mouth_shows_the_road_beside_the_edge_and_the_rest_as_it_is() {
        let edges = Across::new(DrawnEdges { left: 20, right: 0 }, true);
        assert_eq!(edges.line(0), Some(0.2));
        assert_eq!(edges.line(1), None);
        for n in -100..=100 {
            let at = f64::from(n) / 100.0;
            let shown = edges.inside(at);
            if at >= 0.2 {
                assert_eq!(shown, at);
            } else {
                assert!(
                    (0.2..=0.2 + ROOM + 1.0e-9).contains(&shown),
                    "{at}: {shown}"
                );
            }
        }
        // It is laid at the road's own size between the places it turns back at.
        let turns = edges.turns([-0.1, 0.5].into_iter());
        assert_eq!(turns.len(), 3);
        for pair in turns.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let size = (edges.inside(a) - edges.inside(b)).abs() / (a - b).abs();
            assert!((size - 1.0).abs() < 1.0e-6, "{size}");
        }
        // The picture's side 0 on the driver's right.
        let turned = Across::new(DrawnEdges { left: 20, right: 0 }, false);
        assert_eq!((turned.line(0), turned.line(1)), (None, Some(0.8)));
    }

    /// A road line of three points with a section at its first and its second.
    fn line() -> Line {
        let mut line = j::plain(j::line(1, &[(0, 0), (100, 0), (200, 0)], true)).0;
        line.points[1].section = line.points[0].section;
        line
    }

    fn edges_of(line: &Line) -> Vec<Option<DrawnEdges>> {
        line.points
            .iter()
            .filter_map(|p| p.section)
            .map(|s| s.drawn_edges)
            .collect()
    }

    #[test]
    fn only_sections_never_measured_are_given_their_edges() {
        let typed = DrawnEdges { left: 3, right: 4 };
        let measured = DrawnEdges {
            left: 10,
            right: 20,
        };
        let mut lines = vec![line()];
        lines[0].points[0].section.as_mut().unwrap().drawn_edges = Some(typed);
        assert!(!fill(&mut lines, |_, _| Err("no file".into())).0);
        assert_eq!(edges_of(&lines[0]), [Some(typed), None]);
        assert_eq!(fill(&mut lines, |_, _| Ok(measured)), (true, vec![]));
        assert_eq!(edges_of(&lines[0]), [Some(typed), Some(measured)]);
        assert_eq!(fill(&mut lines, |_, _| Ok(typed)), (false, vec![]));
    }

    #[test]
    fn a_picture_that_cannot_be_read_is_told_once_a_line_and_the_others_are_measured() {
        let measured = DrawnEdges { left: 9, right: 8 };
        let mut lines = vec![line(), line()];
        lines[1].id = 2;
        let good = lines[0].points[0].section.unwrap().road.texture;
        lines[0].points[1].section.as_mut().unwrap().road.texture = good + 1;
        lines[1].points[1].section.as_mut().unwrap().road.texture = good + 1;
        let (given, unread) = fill(&mut lines, |texture, _| {
            if texture == good {
                Ok(measured)
            } else {
                Err("no file".into())
            }
        });
        assert!(given);
        assert_eq!(edges_of(&lines[0]), [Some(measured), None]);
        let told: Vec<_> = unread
            .iter()
            .map(|u| (u.line, u.point, u.texture))
            .collect();
        assert_eq!(told, [(1, 1, good + 1), (2, 1, good + 1)]);
        assert_eq!(unread[0].why, "no file");
    }

    #[test]
    fn another_picture_takes_the_edges_of_the_one_before_away() {
        let edges = DrawnEdges { left: 3, right: 4 };
        let mut before = line();
        for p in before.points.iter_mut().filter_map(|p| p.section.as_mut()) {
            p.drawn_edges = Some(edges);
        }
        let mut after = before.clone();
        after.points[1].section.as_mut().unwrap().road.texture += 1;
        forget_changed(&before, &mut after);
        assert_eq!(edges_of(&after), [Some(edges), None]);
        // Edges typed with the picture are the new picture's.
        let mut typed = after.clone();
        let own = DrawnEdges { left: 9, right: 9 };
        typed.points[1].section.as_mut().unwrap().drawn_edges = Some(own);
        let kept = typed.clone();
        forget_changed(&before, &mut typed);
        assert_eq!(typed, kept);
    }

    #[test]
    fn a_file_keeps_the_edges_and_refuses_ones_too_wide() {
        let text = toml::to_string(&DrawnEdges { left: 7, right: 40 }).unwrap();
        let read: DrawnEdges = toml::from_str(&text).unwrap();
        assert_eq!(read, DrawnEdges { left: 7, right: 40 });
        let wrong = toml::from_str::<DrawnEdges>("left = 41\nright = 0").unwrap_err();
        assert!(wrong.to_string().contains("40 percent"), "{wrong}");
        assert!(toml::from_str::<DrawnEdges>("left = 4").is_err());
    }
}
