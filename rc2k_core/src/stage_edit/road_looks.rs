//! The looks a road line's stage is laid with. A picture laid from the world's x and z does not turn
//! with a road, and one laid by a face's corners does not tile across the faces a junction cuts the
//! ground into: the road's own picture is given a texture laid by the corners (`turned_look`), and
//! the ground and verge of a stage with several roads one laid from the world (`above_look`). The
//! textures made for it are the stage's own, past the first 256, each made once.

use super::image::{Point, UNIT};
use super::lines::LinePoint;
use super::look::Look;
use super::placement::{self, MAPPING_AT, Record};
use super::road_line::Road;
use super::road_sections::{RoadSection, Sidewalks};
use crate::math::portable;
use crate::race::extended_course::{ExtraTexture, MOST_EXTRA, Traits};
use crate::race::faces::BYTE_TEXTURES;
use crate::race::faces::ROTATION_ONE;
use serde::{Deserialize, Serialize};

type V2 = [f64; 2];

/// The size, in metres, of the face of a road's ground the scale of a picture laid from the world is
/// taken from.
const GROUND_FACE: (i32, i32) = (16, 8);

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

/// The turns of the pictures beside a road: the verge's, the sidewalk's and the ground's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureTurns {
    #[serde(default)]
    pub verge: PictureTurn,
    #[serde(default)]
    pub sidewalk: PictureTurn,
    #[serde(default)]
    pub ground: PictureTurn,
}

/// The three pictures beside a road that have a turn of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strip {
    Verge,
    Sidewalk,
    Ground,
}

impl Strip {
    pub const ALL: [Strip; 3] = [Strip::Verge, Strip::Sidewalk, Strip::Ground];

    pub fn name(self) -> &'static str {
        match self {
            Strip::Verge => "verge",
            Strip::Sidewalk => "sidewalk",
            Strip::Ground => "ground",
        }
    }
}

impl PictureTurns {
    /// The turn of `strip`'s picture.
    pub fn of(&self, strip: Strip) -> PictureTurn {
        match strip {
            Strip::Verge => self.verge,
            Strip::Sidewalk => self.sidewalk,
            Strip::Ground => self.ground,
        }
    }

    /// These turns with `strip`'s picture given `turn`.
    pub fn with(mut self, strip: Strip, turn: PictureTurn) -> Self {
        match strip {
            Strip::Verge => self.verge = turn,
            Strip::Sidewalk => self.sidewalk = turn,
            Strip::Ground => self.ground = turn,
        }
        self
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The whole degrees a picture's turn is told in: pictures within this of each other share a texture.
const ANGLE_STEPS: u16 = 360;

/// How a picture laid from the world is turned on a face of a junction: its right runs along the
/// direction `degrees` counter-clockwise from the world's x seen from above (z up), its down at a
/// right angle to that, or the other way when `flipped`. The turn the face's road has there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureAngle {
    pub degrees: u16,
    pub flipped: bool,
}

impl PictureAngle {
    /// The turn nearest to a picture whose right and down run along `right` and `down` on the
    /// ground (x and z).
    pub fn of(right: V2, down: V2) -> Self {
        let turns = portable::atan2(right[1], right[0]) / std::f64::consts::TAU;
        let steps = f64::from(ANGLE_STEPS);
        let degrees = ((turns * steps).round() as i64).rem_euclid(i64::from(ANGLE_STEPS)) as u16;
        // A proper turn has the down a quarter turn on from the right (z up, clockwise).
        let flipped = right[0] * down[1] - right[1] * down[0] < 0.0;
        Self { degrees, flipped }
    }

    /// The direction of the picture's right.
    pub fn right(self) -> V2 {
        let (cos, sin) = self.cos_sin();
        [
            f64::from(cos) / ROTATION_ONE as f64,
            f64::from(sin) / ROTATION_ONE as f64,
        ]
    }

    /// The cosine and sine a record holds (`race::faces::ROTATION_ONE` for 1).
    pub fn cos_sin(self) -> (i16, i16) {
        let turn = f64::from(self.degrees) / f64::from(ANGLE_STEPS) * std::f64::consts::TAU;
        let one = ROTATION_ONE as f64;
        (
            (portable::cos(turn) * one).round() as i16,
            (portable::sin(turn) * one).round() as i16,
        )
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

/// The textures of every road line among `lines`: the three looks of each and the road looks of
/// its sections, each once, in the order met.
pub fn road_textures<'a>(roads: impl IntoIterator<Item = (&'a Road, &'a [LinePoint])>) -> Vec<u16> {
    let mut wanted: Vec<u16> = Vec::new();
    for (road, points) in roads {
        let sections = points
            .iter()
            .filter_map(|p| p.section.map(|s| s.road.texture));
        for t in [road.road.texture, road.verge.texture, road.ground.texture]
            .into_iter()
            .chain(sections)
        {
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

    /// `look` with its picture laid by the face's corners if it is laid from the world's x and z.
    pub fn turned_look(&mut self, look: Look) -> Look {
        let texture = look.texture;
        let Some(record) = self
            .record(texture)
            .filter(|_| world_mapped(self.records, texture))
        else {
            return look;
        };
        let mut record = Box::new(*record);
        record[MAPPING_AT] = 0;
        let Some(kind) = self.kind(usize::from(texture)) else {
            return look;
        };
        Look {
            texture: self.own(kind, record),
            ..look
        }
    }

    /// The number of the stage's own texture that is texture `texture` (laid from the world) turned
    /// as `angle` says, made when it is not there. `None` for a texture that has no info record
    /// known here (nothing to turn). Refused when the stage has no more room for textures of its own.
    pub fn turned_to(&mut self, texture: u16, angle: PictureAngle) -> Result<Option<u16>, String> {
        let record = match usize::from(texture).checked_sub(BYTE_TEXTURES) {
            Some(extra) => self
                .extras
                .get(extra)
                .and_then(|t| t.record.as_deref().copied()),
            None => self.record(texture).copied(),
        };
        let (Some(record), Some(kind)) = (record, self.kind(usize::from(texture))) else {
            return Ok(None);
        };
        let (cos, sin) = angle.cos_sin();
        let turned = placement::with_rotation(record, cos, sin, angle.flipped);
        let made = self
            .extras
            .iter()
            .any(|t| t.kind == kind && t.record.as_deref() == Some(&turned));
        if !made && self.extras.len() >= MOST_EXTRA {
            return Err(format!(
                "the junctions need more pictures turned to lie along their roads than the stage has room for ({MOST_EXTRA} textures of its own, {} used): use fewer junctions or roads that bend, or give the road's ground and verge a picture laid by the faces' corners",
                self.extras.len()
            ));
        }
        Ok(Some(self.own(kind, Box::new(turned))))
    }

    /// The textures of the pictures of `built`'s faces that are turned to lie along their roads (its
    /// `pictures`): each face's picture is replaced by the turned texture of the stage's own.
    pub fn lay_pictures(&mut self, built: &mut super::road_line::Built) -> Result<(), String> {
        for &(face, angle) in &built.pictures {
            let was = Look::of(&built.image.faces[face]);
            if let Some(texture) = self.turned_to(was.texture, angle)? {
                Look { texture, ..was }.put(&mut built.image.faces[face]);
            }
        }
        built.pictures.clear();
        Ok(())
    }

    /// `look` with its picture laid from the world's x and z at about the scale it has on a face of
    /// a road's ground (16 by 8 metres); a texture laid so already keeps its scale. Either way the
    /// picture repeats inside its own place on its texture page, never over the whole page.
    pub fn above_look(&mut self, look: Look) -> Look {
        let texture = look.texture;
        let Some(record) = self.record(texture).copied() else {
            return look;
        };
        let place = placement::own_place(&record).unwrap_or_else(|| placement::place_of(&record));
        let mapped = if placement::pixels_per_metre(&record).is_some() {
            record
        } else {
            let at = |x: i32, z: i32| [x * UNIT, 0, z * UNIT];
            let (long, wide) = GROUND_FACE;
            let corners = [at(0, 0), at(long, 0), at(0, wide), at(long, wide)];
            let Some(here) = placement::pixels_here(look.kind & 7, corners, &record) else {
                return look;
            };
            placement::with_mapping(record, placement::mapping_near(here).0)
        };
        let laid = placement::laid_from_above(mapped, mapped[MAPPING_AT], place);
        if laid == record {
            return look;
        }
        let Some(kind) = self.kind(usize::from(texture)) else {
            return look;
        };
        Look {
            texture: self.own(kind, Box::new(laid)),
            ..look
        }
    }

    /// `road` with the pictures of its road, verge and ground that are laid from the world's x and z
    /// (which do not turn with the road) replaced by textures of the stage's own with the same
    /// picture laid by the face's corners: the strips beside the road then lie along it as the
    /// road's own faces do.
    pub fn turned_road(&mut self, road: Road) -> Road {
        Road {
            road: self.turned_look(road.road),
            verge: self.turned_look(road.verge),
            ground: self.turned_look(road.ground),
            ..road
        }
    }

    /// The road's roads, verges and grounds as a build lays them: turned, and (`from_above`) the
    /// pictures a junction's hub and what it cuts are laid from above with.
    pub fn laid_road(&mut self, road: Road) -> Road {
        let above = self.laid_from_above(road).from_above;
        Road {
            from_above: above,
            ..self.turned_road(road)
        }
    }

    /// `road` with its ground and verge laid from the world's x and z (`Road::from_above`), for a
    /// stage with several roads: the faces a junction cuts the ground into then tile with the ones
    /// beside them.
    pub fn laid_from_above(&mut self, road: Road) -> Road {
        let ground = self.above_look(road.ground);
        let verge = self.above_look(road.verge);
        Road {
            from_above: Some((ground, verge)),
            ..road
        }
    }

    /// The points of a road line with the road looks of their sections turned as `turned_road` does.
    pub fn turned_points(&mut self, points: &[LinePoint]) -> Vec<LinePoint> {
        points
            .iter()
            .map(|p| LinePoint {
                section: p.section.map(|s| RoadSection {
                    road: self.turned_look(s.road),
                    verge: self.turned_look(s.verge),
                    sidewalks: Sidewalks {
                        look: self.turned_look(s.sidewalks.look),
                        kerb_look: s.sidewalks.kerb_look.map(|k| self.turned_look(k)),
                        ..s.sidewalks
                    },
                    ..s
                }),
                ..*p
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_pictures_turn_is_told_in_whole_degrees_and_keeps_its_handedness() {
        for degrees in [0.0f64, 17.0, 90.0, 133.0, 271.0, 359.0] {
            let a = degrees.to_radians();
            let (right, down) = ([a.cos(), a.sin()], [-a.sin(), a.cos()]);
            let angle = PictureAngle::of(right, down);
            assert!(!angle.flipped);
            let got = angle.right();
            assert!(
                (got[0] * right[0] + got[1] * right[1])
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees()
                    < 0.6
            );
            let mirrored = PictureAngle::of(right, [down[0] * -1.0, down[1] * -1.0]);
            assert!(mirrored.flipped);
            assert_eq!(mirrored.degrees, angle.degrees);
        }
    }

    #[test]
    fn a_picture_turned_to_a_road_is_a_texture_of_its_own_made_once_within_the_stages_room() {
        use crate::race::faces::{FLIPPED, ROTATED};
        let mut mapped = record(2);
        mapped[MAPPING_AT] = 2;
        let records = [(0x57u16, mapped)];
        let base = base();
        let mut extras = Vec::new();
        let mut t = Textures {
            records: &records,
            base: &base,
            extras: &mut extras,
            listed: &[],
        };
        let angle = |degrees, flipped| PictureAngle { degrees, flipped };
        let first = t.turned_to(0x57, angle(30, false)).unwrap().unwrap();
        assert_eq!(first, BYTE_TEXTURES as u16);
        assert_eq!(t.turned_to(0x57, angle(30, false)), Ok(Some(first)));
        let other = t.turned_to(0x57, angle(31, false)).unwrap().unwrap();
        let flipped = t.turned_to(0x57, angle(30, true)).unwrap().unwrap();
        assert_eq!((other, flipped), (first + 1, first + 2));
        let own = t.extras[usize::from(flipped) - BYTE_TEXTURES]
            .record
            .as_deref()
            .copied()
            .unwrap();
        assert_eq!(
            u32::from(own[placement::MIRROR_AT]) & (ROTATED | FLIPPED),
            ROTATED | FLIPPED
        );
        let (cos, sin) = angle(30, true).cos_sin();
        assert_eq!(
            own[placement::ROTATION_AT..placement::ROTATION_AT + 2],
            cos.to_le_bytes()
        );
        assert_eq!(
            own[placement::ROTATION_AT + 2..placement::ROTATION_AT + 4],
            sin.to_le_bytes()
        );
        // A texture with no record is left as it is, and a turned texture can be turned again.
        assert_eq!(t.turned_to(0x44, angle(5, false)), Ok(None));
        assert!(t.turned_to(first, angle(60, false)).unwrap().is_some());
        // When the stage has no more room, a new turn is refused and the made ones still found.
        while t.extras.len() < MOST_EXTRA {
            t.extras.push(ExtraTexture {
                kind: 5,
                record: None,
                traits: Traits::default(),
            });
        }
        let why = t.turned_to(0x57, angle(200, false)).unwrap_err();
        assert!(why.contains("room") && why.contains("768"), "{why}");
        assert_eq!(t.turned_to(0x57, angle(30, false)), Ok(Some(first)));
    }

    #[test]
    fn a_picture_laid_from_the_world_is_turned_once_and_others_are_as_they_are() {
        let records = [(0x44u16, record(2)), (0x57, record(0))];
        let base = base();
        let mut extras = Vec::new();
        let mut t = Textures {
            records: &records,
            base: &base,
            extras: &mut extras,
            listed: &[],
        };
        assert!(world_mapped(&records, 0x44));
        assert!(!world_mapped(&records, 0x57));
        assert!(!world_mapped(&records, 0x50), "no record known");
        let turned = t.turned_look(look(0x44));
        assert_eq!(turned.texture, BYTE_TEXTURES as u16);
        assert_eq!(turned.kind, 4);
        // Asked again: the same texture, none made.
        assert_eq!(t.turned_look(look(0x44)), turned);
        // Laid by the corners already, or no record: as it is.
        assert_eq!(t.turned_look(look(0x57)), look(0x57));
        assert_eq!(t.turned_look(look(0x50)), look(0x50));
        assert_eq!(extras.len(), 1);
        assert_eq!(extras[0].kind, KIND);
        assert_eq!(extras[0].record.as_deref().map(|r| r[MAPPING_AT]), Some(0));
    }

    #[test]
    fn a_texture_with_no_kind_in_the_table_is_left() {
        let records = [(300u16, record(2))];
        let base = base();
        let mut extras = Vec::new();
        let mut t = Textures {
            records: &records,
            base: &base,
            extras: &mut extras,
            listed: &[],
        };
        assert_eq!(t.turned_look(look(300)), look(300));
        assert!(extras.is_empty());
    }

    #[test]
    fn the_kind_of_a_texture_past_the_extras_is_the_lists() {
        let records = [(257u16, record(2))];
        let base = base();
        let mut extras = vec![ExtraTexture {
            kind: 5,
            record: None,
            traits: Traits::default(),
        }];
        let mut t = Textures {
            records: &records,
            base: &base,
            extras: &mut extras,
            listed: &[9],
        };
        let turned = t.turned_look(look(257));
        assert_eq!(turned.texture, 257, "the second extra, made now");
        assert_eq!(extras[1].kind, 9);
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
            road: look(0x44),
            verge: look(0x57),
            ground: look(0x57),
            ..Road::default()
        };
        let turned = t.turned_road(road);
        assert_eq!(turned.road.texture, 256);
        assert_eq!((turned.verge.texture, turned.ground.texture), (257, 257));
        let mut point = LinePoint::new(1, 2);
        point.section = Some(RoadSection::of_road(&road));
        let points = t.turned_points(&[LinePoint::new(0, 0), point]);
        assert_eq!(points[0], LinePoint::new(0, 0));
        assert_eq!(points[1].section.map(|s| s.road.texture), Some(256));
        assert_eq!(points[1].section.map(|s| s.verge.texture), Some(257));
        // A junction's hub lays the pair from above, whatever the strips do.
        let laid = t.laid_road(road);
        assert_eq!(laid.verge.texture, 257);
        let above = laid.from_above.expect("named");
        assert_ne!(above.0.texture, laid.ground.texture);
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
    fn a_ground_laid_from_above_repeats_in_its_picture_place_not_over_the_page() {
        // A picture that is a part of its page (a window of 64 by 32 pixels in 8.8), laid by
        // corners (0) and one already laid from the world (2).
        let part = placement::with_corners(
            record(0),
            [
                [0x2000, 0x1000],
                [0x6000, 0x1000],
                [0x2000, 0x3000],
                [0x6000, 0x3000],
            ],
        );
        let mut mapped = part;
        mapped[MAPPING_AT] = 2;
        let place = placement::place_of(&part);
        let records = [(0x44u16, part), (0x57, mapped)];
        let base = base();
        let mut extras = Vec::new();
        let mut t = Textures {
            records: &records,
            base: &base,
            extras: &mut extras,
            listed: &[],
        };
        for texture in [0x44, 0x57] {
            let above = t.above_look(look(texture));
            let own = t
                .record(above.texture)
                .copied()
                .or_else(|| {
                    t.extras
                        .get(usize::from(above.texture) - BYTE_TEXTURES)
                        .and_then(|e| e.record.as_deref().copied())
                })
                .expect("the texture is the stage's own");
            assert!(world_mapped(&[(0, own)], 0), "texture {texture:#x}");
            assert_eq!(
                placement::own_place(&own),
                Some(place),
                "texture {texture:#x}"
            );
        }
        assert_eq!(extras.len(), 2);
    }

    #[test]
    fn the_textures_of_the_roads_are_each_named_once_in_the_order_met() {
        let road = Road {
            road: look(1),
            verge: look(2),
            ground: look(3),
            ..Road::default()
        };
        let other = Road {
            road: look(3),
            verge: look(4),
            ground: look(1),
            ..Road::default()
        };
        let mut point = LinePoint::new(0, 0);
        point.section = Some(RoadSection {
            road: look(9),
            ..RoadSection::of_road(&road)
        });
        let points = [point];
        assert_eq!(
            road_textures([(&road, &points[..]), (&other, &[][..])]),
            vec![1, 2, 3, 9, 4]
        );
        assert!(road_textures([]).is_empty());
    }
}
