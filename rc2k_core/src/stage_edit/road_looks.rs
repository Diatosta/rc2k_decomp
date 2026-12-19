//! The looks a road line's stage is laid with. A picture laid from the world's x and z does not turn
//! with a road: the road's own picture is given a texture laid by the corners (`turned_look`). The
//! textures made for it are the stage's own, past the first 256, each made once. Also the turns of
//! the pictures beside a road (`PictureTurn`).

use super::image::Point;
use super::junction_patch::PictureRecords;
use super::lines::LinePoint;
use super::look::Look;
use super::placement::{self, MAPPING_AT, Record};
use super::road_line::Road;
use super::road_sections::{RoadSection, Sides, Sidewalks};
use crate::race::extended_course::{ExtraTexture, Traits};
use crate::race::faces::BYTE_TEXTURES;
use serde::{Deserialize, Serialize};

type V2 = [f64; 2];

/// Whether the picture of texture `texture` is laid from the world's x and z (as far as its record
/// is among `records`, the info records known by texture number).
pub fn world_mapped(records: &[(u16, Record)], texture: u16) -> bool {
    records
        .iter()
        .find(|(n, _)| *n == texture)
        .is_some_and(|(_, r)| (r[MAPPING_AT] as i8) > 0)
}

/// The turn of the faces of a strip beside the road whose picture has its edge on the road's side
/// when the face's corners 2 and 3 are the road's side (the strip on the driver's right of a
/// road laid along the line's way: corner 0 to 1 runs along the road, 0 to 2 across it, towards
/// the road). The game's own stages lay their verge so (Port Soderick's picture 82: its edge on the
/// road's side is the picture's bottom, and its corners 2 and 3 are the face's road side).
pub const ROAD_SIDE_ORDER: u8 = 0;
/// The same for a strip whose corners 0 and 1 are the road's side (the driver's left): the picture
/// mirrored across, so its edge is on the road's side there too.
pub const FAR_SIDE_ORDER: u8 = 2;

/// How a picture beside a road is turned against the road, as the game's own stages turn theirs:
/// `Along` is how a road line lays them unless asked otherwise (the picture's right along the road,
/// its edge on the road's side), the others turn or mirror that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureTurn {
    #[default]
    Along,
    /// The picture turned a quarter, so that its right runs across the road.
    Across,
    /// Along, the picture reversed along the road.
    AlongMirrored,
    /// Across, with the picture reversed along the road before it is turned.
    AcrossMirrored,
}

impl PictureTurn {
    pub const ALL: [PictureTurn; 4] = [
        PictureTurn::Along,
        PictureTurn::Across,
        PictureTurn::AlongMirrored,
        PictureTurn::AcrossMirrored,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PictureTurn::Along => "along",
            PictureTurn::Across => "across",
            PictureTurn::AlongMirrored => "along mirrored",
            PictureTurn::AcrossMirrored => "across mirrored",
        }
    }

    /// The turn that lays the picture the same way on the ground when the road is driven the
    /// other way: along the road is reversed, so the mirroring along it is toggled.
    pub fn reversed_along(self) -> PictureTurn {
        match self {
            PictureTurn::Along => PictureTurn::AlongMirrored,
            PictureTurn::AlongMirrored => PictureTurn::Along,
            PictureTurn::Across => PictureTurn::AcrossMirrored,
            PictureTurn::AcrossMirrored => PictureTurn::Across,
        }
    }

    fn mirrored(self) -> bool {
        matches!(
            self,
            PictureTurn::AlongMirrored | PictureTurn::AcrossMirrored
        )
    }

    fn across(self) -> bool {
        matches!(self, PictureTurn::Across | PictureTurn::AcrossMirrored)
    }

    /// Where the picture's right and down run on the ground when a picture lying `along` (its right
    /// along the road's way `along`, its down `down`) is given this turn.
    pub fn directions(self, along: V2, down: V2) -> (V2, V2) {
        let along = if self.mirrored() {
            [-along[0], -along[1]]
        } else {
            along
        };
        if self.across() {
            ([-along[1], along[0]], [-down[1], down[0]])
        } else {
            (along, down)
        }
    }

    /// The same for a face that stands upright (a kerb's), turned in the face's own plane.
    pub fn order_in_face(self, base: u8) -> u8 {
        let mut order = base;
        if self.mirrored() {
            order = placement::flipped(order, placement::FaceAxis::Side);
        }
        if self.across() {
            order = placement::turned_in_face(order, placement::Turn::Left);
        }
        order
    }

    /// The order of the face with `corners` that is `base` (how the road lays it along: the picture's
    /// right on the face's side) given this turn.
    pub fn order(self, base: u8, corners: [Point; 4]) -> u8 {
        let mut order = base;
        if self.mirrored() {
            order = placement::flipped(order, placement::FaceAxis::Side);
        }
        if self.across() {
            order = placement::turned(order, corners, placement::Turn::Left).unwrap_or(order);
        }
        order
    }
}

/// The turns of the pictures beside a road: the verge's, the sidewalk's, the ground's and the kerb's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureTurns {
    pub verge: PictureTurn,
    pub sidewalk: PictureTurn,
    pub ground: PictureTurn,
    pub kerb: PictureTurn,
}

/// The pictures beside a road that have a turn of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strip {
    Verge,
    Sidewalk,
    Ground,
    Kerb,
}

impl Strip {
    pub const ALL: [Strip; 4] = [Strip::Verge, Strip::Sidewalk, Strip::Ground, Strip::Kerb];

    pub fn name(self) -> &'static str {
        match self {
            Strip::Verge => "verge",
            Strip::Sidewalk => "sidewalk",
            Strip::Ground => "ground",
            Strip::Kerb => "kerb",
        }
    }
}

impl PictureTurns {
    /// The turns when the road is driven the other way (`PictureTurn::reversed_along`).
    pub fn reversed_along(self) -> Self {
        Self {
            verge: self.verge.reversed_along(),
            sidewalk: self.sidewalk.reversed_along(),
            ground: self.ground.reversed_along(),
            kerb: self.kerb.reversed_along(),
        }
    }

    /// The turn of `strip`'s picture.
    pub fn of(&self, strip: Strip) -> PictureTurn {
        match strip {
            Strip::Verge => self.verge,
            Strip::Sidewalk => self.sidewalk,
            Strip::Ground => self.ground,
            Strip::Kerb => self.kerb,
        }
    }

    /// These turns with `strip`'s picture given `turn`.
    pub fn with(mut self, strip: Strip, turn: PictureTurn) -> Self {
        match strip {
            Strip::Verge => self.verge = turn,
            Strip::Sidewalk => self.sidewalk = turn,
            Strip::Ground => self.ground = turn,
            Strip::Kerb => self.kerb = turn,
        }
        self
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The look of the faces of a road's ground beside the road: its picture with the strips' turn
/// (the ground's picture has no side, so both sides of the road have the same look).
pub fn strip_look(look: Look) -> Look {
    Look {
        kind: placement::kind_with_order(look.kind, ROAD_SIDE_ORDER),
        ..look
    }
}

/// The textures of every road line among `lines`: the looks of each one's sections (its first and
/// its points') and its ground, each once, in the order met.
pub fn road_textures<'a>(roads: impl IntoIterator<Item = (&'a Road, &'a [LinePoint])>) -> Vec<u16> {
    let mut wanted: Vec<u16> = Vec::new();
    for (road, points) in roads {
        // A section's road (and its run of pictures), its verge, and where it has sidewalks their
        // tops and kerbs: what the builder lays and a junction cuts.
        let all = std::iter::once(road.first).chain(points.iter().filter_map(|p| p.section));
        let sections = all.flat_map(|s| {
            let walks: Vec<u16> = if s.sidewalks.sides == Sides::None {
                Vec::new()
            } else {
                (0..2)
                    .map(|side| s.walk(side))
                    .flat_map(|w| [w.look.texture, w.kerb_face().texture])
                    .collect()
            };
            s.run
                .textures(s.road.texture)
                .into_iter()
                .chain([s.verge.texture])
                .chain(walks)
        });
        for t in sections.chain([road.ground.texture]) {
            if !wanted.contains(&t) {
                wanted.push(t);
            }
        }
    }
    wanted
}

/// The stage's textures as the road line's Apply reads and adds to them.
pub struct Textures<'a> {
    /// The info records known, by texture number.
    pub records: &'a [(u16, Record)],
    /// The kinds of the stage's first 256 textures.
    pub base: &'a [u32],
    /// The stage's textures past them: the ones made here are added at the end.
    pub extras: &'a mut Vec<ExtraTexture>,
    /// The kinds of the textures numbered after the extras (an edit list's own).
    pub listed: &'a [u32],
}

impl Textures<'_> {
    /// The kind of texture number `texture` (the stage's table's entry).
    fn kind(&self, texture: usize) -> Option<u32> {
        self.base
            .iter()
            .copied()
            .chain(self.extras.iter().map(|t| t.kind))
            .chain(self.listed.iter().copied())
            .nth(texture)
    }

    /// The pictures of every texture whose record is known (the stage's table's and the ones the
    /// stage made itself), for the junctions that show a part of a tile's picture.
    pub fn picture_records(&self) -> PictureRecords {
        let mut out = PictureRecords::default();
        for (n, record) in self.records {
            if let Some(kind) = self.kind(usize::from(*n)) {
                out.add(*n, kind, record);
            }
        }
        for (k, t) in self.extras.iter().enumerate() {
            if let Some(record) = &t.record {
                out.add((k + BYTE_TEXTURES) as u16, t.kind, &record[..]);
            }
        }
        out
    }

    fn record(&self, texture: u16) -> Option<&Record> {
        self.records
            .iter()
            .find(|(n, _)| *n == texture)
            .map(|(_, r)| r)
    }

    /// The number of the stage's own texture of kind `kind` with the record `record`, made when it
    /// is not there already.
    fn own(&mut self, kind: u32, record: Box<Record>) -> u16 {
        let at = self
            .extras
            .iter()
            .position(|t| t.kind == kind && t.record.as_deref() == Some(&*record))
            .unwrap_or_else(|| {
                self.extras.push(ExtraTexture {
                    kind,
                    record: Some(record),
                    traits: Traits::default(),
                });
                self.extras.len() - 1
            });
        (at + BYTE_TEXTURES) as u16
    }

    /// `look` with its pictures (its own and the one over it) laid by the face's corners if they are
    /// laid from the world's x and z.
    pub fn turned_look(&mut self, look: Look) -> Look {
        let texture = self.turned_texture(look.texture);
        let second_texture = if look.second_texture == 0 {
            0
        } else {
            self.turned_texture(look.second_texture)
        };
        Look {
            texture,
            second_texture,
            ..look
        }
    }

    /// `texture`, or the stage's own copy of it laid by the face's corners if it is laid from the
    /// world's x and z.
    fn turned_texture(&mut self, texture: u16) -> u16 {
        let Some(record) = self
            .record(texture)
            .filter(|_| world_mapped(self.records, texture))
        else {
            return texture;
        };
        let mut record = Box::new(*record);
        record[MAPPING_AT] = 0;
        let Some(kind) = self.kind(usize::from(texture)) else {
            return texture;
        };
        self.own(kind, record)
    }

    /// The road line `road` with `points`, the pictures of its sections and of its ground that are
    /// laid from the world's x and z (which do not turn with the road) replaced by textures of the
    /// stage's own with the same picture laid by the face's corners: the strips beside the road
    /// then lie along it as the road's own faces do. The stage's own textures are numbered in the
    /// order they are met: the first section's, the other sections' along the line, the ground's.
    pub fn turned_road(&mut self, road: Road, points: &[LinePoint]) -> (Road, Vec<LinePoint>) {
        let first = self.turned_section(road.first);
        let points = points
            .iter()
            .map(|p| LinePoint {
                section: p.section.map(|s| self.turned_section(s)),
                ..*p
            })
            .collect();
        let road = Road {
            first,
            ground: self.turned_look(road.ground),
            ..road
        };
        (road, points)
    }

    /// The section `s` with its road (and its run), verge and sidewalks' looks turned as
    /// `turned_look` does.
    fn turned_section(&mut self, s: RoadSection) -> RoadSection {
        RoadSection {
            road: self.turned_look(s.road),
            run: s.run.map(|t| {
                self.turned_look(Look {
                    texture: t,
                    ..s.road
                })
                .texture
            }),
            verge: self.turned_look(s.verge),
            sidewalks: Sidewalks {
                look: self.turned_look(s.sidewalks.look),
                kerb_look: s.sidewalks.kerb_look.map(|k| self.turned_look(k)),
                left: s
                    .sidewalks
                    .left
                    .map(|w| w.map_looks(|l| self.turned_look(l))),
                ..s.sidewalks
            },
            ..s
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::image::UNIT;

    const KIND: u32 = 77;

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    /// A record laid as `mapping` says.
    fn record(mapping: u8) -> Record {
        let mut r: Record = [0; placement::RECORD];
        r[MAPPING_AT] = mapping;
        r
    }

    fn base() -> Vec<u32> {
        let mut base = vec![0u32; BYTE_TEXTURES];
        base[0x44] = KIND;
        base[0x57] = KIND + 1;
        base
    }

    #[test]
    fn a_turn_turns_the_pictures_right_and_down_and_an_order_has_the_same_directions() {
        let (along, down) = ([1.0, 0.0], [0.0, 1.0]);
        assert_eq!(PictureTurn::Along.directions(along, down), (along, down));
        assert_eq!(
            PictureTurn::AlongMirrored.directions(along, down),
            ([-1.0, 0.0], down)
        );
        assert_eq!(
            PictureTurn::Across.directions(along, down),
            ([0.0, 1.0], [-1.0, 0.0])
        );
        assert_eq!(
            PictureTurn::AcrossMirrored.directions(along, down),
            ([0.0, -1.0], [-1.0, 0.0])
        );
        // On a face laid along x (side) and z (down), each turn's order lays the picture as the
        // directions say.
        let at = |x: f64, z: f64| {
            [
                (x * f64::from(UNIT)) as i32,
                0,
                (z * f64::from(UNIT)) as i32,
            ]
        };
        let corners = [at(0.0, 0.0), at(4.0, 0.0), at(0.0, 2.0), at(4.0, 2.0)];
        for turn in PictureTurn::ALL {
            let order = turn.order(ROAD_SIDE_ORDER, corners);
            let (u, v) = placement::directions_of(order, corners).expect("a face");
            let (want_u, want_v) = turn.directions(along, down);
            for (got, want) in [(u, want_u), (v, want_v)] {
                assert!(
                    (got[0] - want[0]).abs() < 1.0e-9 && (got[1] - want[1]).abs() < 1.0e-9,
                    "{turn:?}: {got:?} against {want:?}"
                );
            }
        }
    }

    #[test]
    fn a_roads_pictures_and_its_sections_are_turned_to_lie_along_it() {
        let records = [(0x44u16, record(2)), (0x57, record(2))];
        let base = base();
        let mut extras = Vec::new();
        let mut t = Textures {
            records: &records,
            base: &base,
            extras: &mut extras,
            listed: &[],
        };
        let road = Road {
            first: RoadSection {
                road: look(0x44),
                verge: look(0x57),
                ..RoadSection::default()
            },
            ground: look(0x57),
            ..Road::default()
        };
        let mut point = LinePoint::new(1, 2);
        point.section = Some(road.first);
        let (turned, points) = t.turned_road(road, &[LinePoint::new(0, 0), point]);
        assert_eq!(turned.first.road.texture, 256);
        assert_eq!(
            (turned.first.verge.texture, turned.ground.texture),
            (257, 257)
        );
        assert_eq!(points[0], LinePoint::new(0, 0));
        assert_eq!(points[1].section.map(|s| s.road.texture), Some(256));
        assert_eq!(points[1].section.map(|s| s.verge.texture), Some(257));
        assert_eq!(extras.len(), 2);
    }

    #[test]
    fn a_strip_has_its_pictures_edge_on_the_roads_side_as_the_games_stages_lay_it() {
        use super::super::lines_cut::{PICTURE_CORNER, picture_place};
        // Port Soderick (stage 21) lays its verge, picture 82, with turn 4 where the face's corners
        // 0 and 2 touch the road's neighbour and turn 0 where its corners 2 and 3 do: in both the
        // picture's bottom edge (v = 1) is on that side. The strips here are laid with turn 0 on
        // the side whose road edge is corners 2 and 3, and turn 2 where it is corners 0 and 1.
        let edge = |order: u8, corners: [usize; 2]| {
            corners.map(|k| picture_place(PICTURE_CORNER[usize::from(order) * 4 + k])[1])
        };
        assert_eq!(edge(4, [0, 2]), [1.0, 1.0]);
        assert_eq!(edge(0, [2, 3]), [1.0, 1.0]);
        assert_eq!(edge(ROAD_SIDE_ORDER, [2, 3]), [1.0, 1.0]);
        assert_eq!(edge(FAR_SIDE_ORDER, [0, 1]), [1.0, 1.0]);
        let ground = strip_look(Look {
            kind: 0x35,
            texture: 9,
            ..Look::default()
        });
        assert_eq!((ground.kind, ground.texture), (0x30, 9));
    }

    #[test]
    fn the_textures_of_the_roads_are_each_named_once_in_the_order_met() {
        let road = Road {
            first: RoadSection {
                road: look(1),
                verge: look(2),
                ..RoadSection::default()
            },
            ground: look(3),
            ..Road::default()
        };
        let other = Road {
            first: RoadSection {
                road: look(3),
                verge: look(4),
                ..RoadSection::default()
            },
            ground: look(1),
            ..Road::default()
        };
        let mut point = LinePoint::new(0, 0);
        point.section = Some(RoadSection {
            road: look(9),
            ..road.first
        });
        let points = [point];
        assert_eq!(
            road_textures([(&road, &points[..]), (&other, &[][..])]),
            vec![1, 2, 9, 3, 4]
        );
        assert!(road_textures([]).is_empty());
        // A section with sidewalks: their tops and kerbs too (the junctions cut them).
        let mut walked = point;
        let mut section = walked.section.unwrap();
        section.sidewalks.sides = Sides::Both;
        section.sidewalks.look = look(7);
        section.sidewalks.kerb_look = Some(look(8));
        walked.section = Some(section);
        assert_eq!(
            road_textures([(&road, &[walked][..])]),
            vec![1, 2, 9, 7, 8, 3]
        );
    }
}
