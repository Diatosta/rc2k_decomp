//! What a stage's lines know is on its main road, for the pace notes suggested from the road
//! (`race::pace_suggest`): where other roads meet it (the mouths of the junctions, and its own
//! square junction corners), its fords, and the bridges that carry it over a stream, each as
//! metres along a route of the course. The roads are taken as they were last built, so that the
//! places are those of the course on the editor.

use super::image::CourseImage;
use super::lines::{Line, Spec};
use super::pace_doc::route_metres;
use super::road_line::{self, Road};
use super::road_network::PlaceOverride;
use crate::race::pace_file::Direction;
use crate::race::pace_suggest::{Feature, Thing};

/// The spacing, in metres, a stream's path is read at to find where it passes under the road.
const STREAM_STEP: f64 = 2.0;

/// A thing on the ground: where it starts and ends along the main road (metres on the plan).
struct OnGround {
    from: [f64; 2],
    to: [f64; 2],
    thing: Thing,
}

/// The things on the main road of the lines `lines` (as last built; `told` says which road runs
/// through the places where roads meet), in metres along the route `direction` of `image`. None
/// when the stage has no main road built from a line (a copy of a game's stage). Refused (the
/// reason) when the roads cannot be worked out.
pub fn features(
    lines: &[Line],
    told: &[PlaceOverride],
    image: &CourseImage,
    direction: Direction,
) -> Result<Vec<Feature>, String> {
    let built: Vec<(Line, Road)> = lines
        .iter()
        .filter_map(|l| {
            let made = l.built_from.as_ref()?;
            matches!(l.spec, Spec::Road(_)).then(|| {
                (
                    Line {
                        points: made.points.clone(),
                        spec: Spec::Road(made.road),
                        ..l.clone()
                    },
                    made.road,
                )
            })
        })
        .collect();
    let Some(main) = built.iter().position(|(_, r)| r.main) else {
        return Ok(Vec::new());
    };
    let refs: Vec<(&Line, Road)> = built.iter().map(|(l, r)| (l, *r)).collect();
    let roads = road_line::tie_roads(&refs, told).map_err(|e| e.0)?;
    let road = &roads[main];
    let mut found: Vec<OnGround> = road
        .cut_zones()
        .into_iter()
        .map(|(from, to, junction)| OnGround {
            from: road.centre(from),
            to: road.centre(to),
            thing: if junction {
                Thing::Junction
            } else {
                Thing::Water
            },
        })
        .collect();
    // The main road's own square junction corners (a T where it turns into another road).
    let (line, settings) = &built[main];
    let corners: Vec<(usize, f64)> = line
        .points
        .iter()
        .enumerate()
        .filter(|(_, p)| p.corner.is_some())
        .map(|(k, _)| (k, 0.0))
        .collect();
    if !corners.is_empty() {
        let places = road_line::places_from_points(line, *settings, &corners).map_err(|e| e.0)?;
        found.extend(places.into_iter().flatten().map(|p| OnGround {
            from: p.place,
            to: p.place,
            thing: Thing::Junction,
        }));
    }
    // Streams with a bridge: where their path is within the road's width.
    for stream in lines
        .iter()
        .filter(|l| matches!(&l.spec, Spec::Stream(s) if s.bridge.is_some()))
    {
        let mut run: Option<(f64, f64)> = None;
        let path = stream.path(STREAM_STEP);
        for (k, &at) in path.iter().enumerate() {
            let (way, _, beyond) = road.nearest(at);
            if beyond < 0.0 {
                run = Some(run.map_or((way, way), |(a, b)| (a.min(way), b.max(way))));
            }
            if (beyond >= 0.0 || k + 1 == path.len())
                && let Some((a, b)) = run.take()
            {
                let middle = road.centre((a + b) / 2.0);
                found.push(OnGround {
                    from: middle,
                    to: middle,
                    thing: Thing::Bridge,
                });
            }
        }
    }
    let places: Vec<[f64; 2]> = found.iter().flat_map(|f| [f.from, f.to]).collect();
    let metres = route_metres(image, direction, &places);
    let mut out: Vec<Feature> = found
        .iter()
        .zip(metres.chunks(2))
        .filter_map(|(f, m)| {
            let (a, b) = (m[0]?, m[1]?);
            Some(Feature {
                at: a.min(b),
                to: a.max(b),
                thing: f.thing,
            })
        })
        .collect();
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::lines::{LinePoint, RoadMade};
    use crate::stage_edit::look::Look;
    use crate::stage_edit::road_ford::Ford;
    use crate::stage_edit::road_line::build;
    use crate::stage_edit::road_sections::RoadSection;

    fn settings() -> Road {
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        Road {
            first: RoadSection {
                road: look(0x44),
                verge: look(0x50),
                ..RoadSection::default()
            },
            ground: look(0x57),
            ..Road::default()
        }
    }

    /// The main road through `points` (metres) as built, and its course.
    fn built(points: Vec<LinePoint>) -> (Vec<Line>, CourseImage) {
        let road = settings();
        let mut line = Line::new(1, Spec::Road(road));
        line.points = points;
        let image = build(&line, &road).unwrap().image;
        line.built_from = Some(RoadMade {
            points: line.points.clone(),
            road,
        });
        (vec![line], image)
    }

    fn at(x: i32, z: i32) -> LinePoint {
        LinePoint::new(x * 1000, z * 1000)
    }

    #[test]
    fn a_square_junction_corner_and_a_ford_are_on_the_route() {
        let mut corner = at(200, 0);
        corner.corner = Some(0);
        let mut ford = at(200, 150);
        ford.ford = Some(Ford {
            water: Look {
                kind: 4,
                texture: 0x60,
                ..Look::default()
            },
            ..Ford::default()
        });
        let (lines, image) = built(vec![at(0, 0), corner, ford, at(200, 300)]);
        let found = features(&lines, &[], &image, Direction::Forward).unwrap();
        let things: Vec<Thing> = found.iter().map(|f| f.thing).collect();
        assert_eq!(things, [Thing::Junction, Thing::Water], "{found:?}");
        // The corner about 200 m from the start line (near the road's start), the ford's water
        // centred 150 m further on.
        assert!((150.0..250.0).contains(&found[0].at), "{found:?}");
        assert!(found[1].to - found[1].at > 8.0, "{found:?}");
        let middle = (found[1].at + found[1].to) / 2.0;
        assert!((middle - found[0].at - 150.0).abs() < 10.0, "{found:?}");
        // The other way, the ford comes first.
        let back = features(&lines, &[], &image, Direction::Backward).unwrap();
        let things: Vec<Thing> = back.iter().map(|f| f.thing).collect();
        assert_eq!(things, [Thing::Water, Thing::Junction], "{back:?}");
    }

    #[test]
    fn a_stage_with_no_main_road_built_from_a_line_has_none() {
        let (mut lines, image) = built(vec![at(0, 0), at(300, 0)]);
        lines[0].built_from = None;
        assert_eq!(
            features(&lines, &[], &image, Direction::Forward),
            Ok(Vec::new())
        );
    }
}
