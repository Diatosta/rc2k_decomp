//! The proof stage of the build warnings: one road line set with an example of each flaw the road
//! builder builds and warns of, written as the edit list a mod's stage keeps its lines in (an
//! ignored test, `RC2K_WARNING_STAGE=<file> cargo test -p rc2k_core writes_the_warning_stage --
//! --ignored`; the stage number is `RC2K_WARNING_STAGE_NUMBER`, 21 when not set).

use super::edits::EditList;
use super::lines::{Line, LinePoint, Spec};
use super::look::Look;
use super::road_ford::Ford;
use super::road_line::{Built, Road, build_stage};
use super::road_sections::{DEFAULT_GROUND, RoadSection, Sidewalks};
use super::stream::Stream;
use super::stream_bridge::Bridge;
use crate::math::portable;

const MM: f64 = 1000.0;

fn look(kind: u8, texture: u16) -> Look {
    Look {
        kind,
        texture,
        ..Look::default()
    }
}

fn road(main: bool) -> Road {
    Road {
        first: RoadSection {
            road: look(4, 161),
            verge: look(6, 39),
            ..RoadSection::default()
        },
        ground: look(6, 39),
        main,
        ..Road::default()
    }
}

/// The section of a road 9 m of road and 9 m of verge wide, no sidewalks.
fn wide_section() -> RoadSection {
    section_of(9000)
}

/// The section of a road of the stage's usual width (4 m of road and 4 m of verge).
fn usual_section() -> RoadSection {
    section_of(4000)
}

/// A section of a road `half` millimetres of road and as much of verge wide.
fn section_of(half: i32) -> RoadSection {
    RoadSection {
        run: Default::default(),
        road: look(4, 161),
        verge: look(6, 39),
        half_width: half,
        verge_width: half,
        sidewalks: Sidewalks::default(),
        ground_right: DEFAULT_GROUND,
        ground_left: DEFAULT_GROUND,
        land_right: None,
        land_left: None,
        turns: Default::default(),
        fades: Default::default(),
    }
}

fn point(x: f64, z: f64) -> LinePoint {
    LinePoint::new((x * MM).round() as i32, (z * MM).round() as i32)
}

fn at_height(mut p: LinePoint, metres: f64) -> LinePoint {
    p.height = Some((metres * MM) as i32);
    p
}

fn ford() -> Ford {
    Ford {
        water: look(4, 240),
        ..Ford::default()
    }
}

/// A road line numbered `id` through `points` (metres), with the road's own settings.
fn line(id: u32, main: bool, points: Vec<LinePoint>) -> Line {
    let mut line = Line::new(id, Spec::Road(road(main)));
    line.points = points;
    // A section given to the first point is the road's first.
    line.settle_first_section();
    line
}

/// The lines of the proof stage: the main road along x at z = 0, each flaw's example along it or
/// to its sides (x and z in metres), as `notes` below tells.
pub fn lines() -> Vec<Line> {
    let flat = 10.0;
    let mut out = Vec::new();
    // 1. The main road. It rises to 30 m at x = -600 (a fork there stands 20 m off the flat ground, which is built with no warning),
    // is wide (9 m of road, 9 of verge), and bumps 5 m up over 2 m at x = 450.
    let mut main_points: Vec<LinePoint> = Vec::new();
    for x in [
        -900.0, -750.0, -600.0, -450.0, -300.0, -150.0, 0.0, 150.0, 300.0, 450.0, 600.0, 750.0,
        900.0,
    ] {
        let mut p = point(x, 0.0);
        if x == -750.0 || x == -450.0 {
            p = at_height(p, flat);
        }
        if x == -600.0 {
            p = at_height(p, 30.0);
        }
        if x == 450.0 {
            p = at_height(p, flat + 5.0);
            p.bump = true;
            p.reach_before = Some(1000);
            p.reach_after = Some(1000);
        }
        if x == -300.0 {
            p.ford = Some(ford());
        }
        main_points.push(p);
    }
    main_points[0].section = Some(wide_section());
    // (and of the usual width from x = 150 on: a small bridge is made across a road under 24 m wide)
    if let Some(p) = main_points.iter_mut().find(|p| p.x == 150_000) {
        p.section = Some(usual_section());
    }
    out.push(line(1, true, main_points));
    let mut id = 2;
    let mut wide: Vec<u32> = Vec::new();
    let mut add = |main: bool, points: Vec<LinePoint>| -> u32 {
        let number = id;
        out.push(line(number, main, points));
        id += 1;
        number
    };
    // 2. A fork (20 degrees) off the main road at the crest, 20 m off the flat ground: it has no step
    // in the ground, so nothing is told of it.
    let a = 20.0f64.to_radians();
    add(
        false,
        vec![
            point(-600.0, 0.0),
            point(-600.0 + 200.0 * portable::cos(a), 200.0 * portable::sin(a)),
        ],
    );
    // 3. A side road ending on the main road at the ford (x = -300): a ford on a junction.
    add(false, vec![point(-300.0, 150.0), point(-300.0, 0.0)]);
    // 4. Two roads crossing the main road 10 m apart (x = -150 and -140): hubs too close.
    add(false, vec![point(-150.0, 120.0), point(-150.0, -120.0)]);
    add(false, vec![point(-140.0, 120.0), point(-140.0, -120.0)]);
    // 5. A side road at 45 degrees on the wide main road: the junction takes over 45 m of each
    // road (the side road has a wide section too).
    let b = 45.0f64.to_radians();
    let arm = add(
        false,
        vec![
            point(0.0, 0.0),
            point(200.0 * portable::cos(b), 200.0 * portable::sin(b)),
        ],
    );
    wide.push(arm);
    // 6. A secondary road along another, 3 m off its middle (far from the others: a road's strip
    // goes on past its ends, and a stream bridged across it would meet it).
    add(false, vec![point(-300.0, 1100.0), point(-100.0, 1100.0)]);
    add(false, vec![point(-250.0, 1103.0), point(-150.0, 1103.0)]);
    // 7. A road crossing two roads 30 m apart: its two junctions overlap along it.
    add(
        false,
        vec![
            point(300.0, 900.0),
            point(500.0, 900.0),
            point(700.0, 900.0),
        ],
    );
    add(
        false,
        vec![
            point(300.0, 930.0),
            point(500.0, 930.0),
            point(700.0, 930.0),
        ],
    );
    add(
        false,
        vec![
            point(500.0, 850.0),
            point(500.0, 880.0),
            point(500.0, 980.0),
        ],
    );
    // 8. A side road slantwise to the main road's bump: a host bending too sharply in height.
    add(false, vec![point(450.0, 0.0), point(550.0, -100.0)]);
    // 9. A side road ending on the main road with a stream's small bridge beside its junction.
    add(false, vec![point(620.0, -150.0), point(620.0, 0.0)]);
    // 10. A ford too near the end of its road, a ford on a hill, and two fords near each other.
    let mut near_end = vec![
        point(-600.0, -300.0),
        point(-595.0, -300.0),
        point(-450.0, -300.0),
        point(-300.0, -300.0),
    ];
    near_end[1].ford = Some(ford());
    add(false, near_end);
    let mut hill = vec![
        point(-200.0, -300.0),
        point(-100.0, -300.0),
        point(0.0, -300.0),
        point(100.0, -300.0),
        point(200.0, -300.0),
    ];
    hill[0] = at_height(hill[0], flat);
    hill[4] = at_height(hill[4], flat + 30.0);
    hill[2].ford = Some(ford());
    add(false, hill);
    let mut two = vec![
        point(300.0, -300.0),
        point(450.0, -300.0),
        point(550.0, -300.0),
        point(562.0, -300.0),
        point(700.0, -300.0),
        point(850.0, -300.0),
    ];
    two[2].ford = Some(ford());
    two[3].ford = Some(ford());
    add(false, two);
    // 11. A bend with a radius under the least, a hairpin whose arms are within their own width,
    // (the square corner turning 142 degrees is the main road's end).
    let mut tight = vec![
        point(-600.0, -550.0),
        point(-450.0, -550.0),
        point(-450.0, -400.0),
        point(-300.0, -400.0),
    ];
    tight[1].radius = Some(2000);
    add(false, tight);
    add(
        false,
        vec![
            point(-200.0, -550.0),
            point(-60.0, -550.0),
            point(-60.0, -538.0),
            point(-200.0, -538.0),
            point(-300.0, -538.0),
        ],
    );
    // A square corner turning 142 degrees, 160 m along a road, with a leg of 200 m after it (the
    // junction of a corner reaches up to 90 m along each leg).
    let turn = 142.0f64.to_radians();
    let mut mitre: Vec<LinePoint> = (0..5)
        .map(|k| point(450.0 + 40.0 * f64::from(k), -700.0))
        .collect();
    mitre.push(point(
        610.0 + 200.0 * portable::cos(turn),
        -700.0 + 200.0 * portable::sin(turn),
    ));
    mitre[4].corner = Some(3000);
    add(false, mitre);
    // 12. A stream passing under the main road 12 m from the junction at x = 620.
    let mut stream = Line::new(
        id,
        Spec::Stream(Stream {
            width: 1000,
            depth: 250,
            bank: 200,
            sink: 300,
            water: look(4, 240),
            bed: look(0, 67),
            bridge: Some(Bridge {
                headroom: 1500,
                arch: look(0, 258),
                stone: look(0, 259),
            }),
            ..Stream::default()
        }),
    );
    stream.points = vec![
        point(632.0, 30.0),
        point(632.0, 12.0),
        point(632.0, -12.0),
        point(632.0, -30.0),
    ];
    out.push(stream);
    for l in out.iter_mut().filter(|l| wide.contains(&l.id)) {
        l.points[0].section = Some(wide_section());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The road lines of the stage (a stream is built by its own tool).
    fn roads(lines: &[Line]) -> Vec<(&Line, Road)> {
        lines
            .iter()
            .filter_map(|l| match l.spec {
                Spec::Road(r) => Some((l, r)),
                _ => None,
            })
            .collect()
    }

    fn built(lines: &[Line]) -> Built {
        build_stage(&roads(lines)).unwrap_or_else(|e| panic!("{}", e.0))
    }

    #[test]
    fn the_warning_stage_builds_and_warns_of_each_example() {
        let lines = lines();
        let made = built(&lines);
        assert_eq!(
            super::super::check::course_problem(&made.image.pack()),
            None
        );
        let all: Vec<&str> = made.warnings.iter().map(|w| w.message.as_str()).collect();
        for want in [
            "has a ford",
            "are too close",
            "slantwise",
            "runs along",
            "two junctions are",
            "bends in its height too sharply",
            "needs 12 m of road",
            "too steep or uneven",
            "too near each other",
            "the bend's radius",
            "comes within",
            "the square corner",
        ] {
            assert!(
                all.iter().any(|w| w.contains(want)),
                "no warning of {want:?} in {all:#?}"
            );
        }
    }

    #[test]
    #[ignore = "writes the proof stage's lines to the file RC2K_WARNING_STAGE names"]
    fn writes_the_warning_stage() {
        let path = std::env::var("RC2K_WARNING_STAGE").expect("RC2K_WARNING_STAGE");
        let stage: u32 = std::env::var("RC2K_WARNING_STAGE_NUMBER")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(21);
        let lines = lines();
        // Each road line on its own with the main road: which build, which warnings.
        for k in 1..lines.len() {
            if !matches!(lines[k].spec, Spec::Road(_)) {
                continue;
            }
            let pair = [lines[0].clone(), lines[k].clone()];
            match build_stage(&roads(&pair)) {
                Ok(b) => println!(
                    "LINE {}: built, {} warning(s)",
                    lines[k].id,
                    b.warnings.len()
                ),
                Err(e) => println!("LINE {}: REFUSED {}", lines[k].id, e.0),
            }
        }
        // The lines added one after another: the first that cannot be built with those before it.
        for k in 2..=lines.len() {
            let some: Vec<Line> = lines[..k].to_vec();
            if let Err(e) = build_stage(&roads(&some)) {
                println!("WITH LINE {}: REFUSED {}", lines[k - 1].id, e.0);
                break;
            }
        }
        let made = built(&lines);
        for w in &made.warnings {
            println!("WARNING {}", w.message);
        }
        let mut list = EditList::new(stage);
        list.lines = lines;
        std::fs::write(path, list.to_text()).expect("the file");
    }
}
