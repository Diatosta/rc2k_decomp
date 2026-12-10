//! The looks a road line's stage is laid with. A picture laid from the world's x and z does not turn
//! with a road, and one laid by a face's corners does not tile across the faces a junction cuts the
//! ground into: the road's own picture is given a texture laid by the corners (`turned_look`), and
//! the ground and verge of a stage with several roads one laid from the world (`above_look`). The
//! textures made for it are the stage's own, past the first 256, each made once.

use super::image::UNIT;
use super::lines::LinePoint;
use super::look::Look;
use super::placement::{self, MAPPING_AT, Record};
use super::road_line::Road;
use super::road_sections::{RoadSection, Sidewalks};
use crate::race::extended_course::{ExtraTexture, Traits};
use crate::race::faces::BYTE_TEXTURES;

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
