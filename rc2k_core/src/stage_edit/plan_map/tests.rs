use super::exact::{Meeting, meeting, orient};
use super::*;

/// A small deterministic random source.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> i64 {
        (self.next() % n) as i64
    }

    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64)
    }

    fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            list.swap(i, j);
        }
    }
}

fn seg(x0: i64, y0: i64, x1: i64, y1: i64, region: Option<u32>) -> Segment {
    Segment {
        from: Pt::new(x0, y0),
        to: Pt::new(x1, y1),
        region,
    }
}

/// The four sides of a rectangle, counter-clockwise, as one region's ring.
fn rect(region: u32, x0: i64, y0: i64, x1: i64, y1: i64) -> Vec<Segment> {
    let r = Some(region);
    vec![
        seg(x0, y0, x1, y0, r),
        seg(x1, y0, x1, y1, r),
        seg(x1, y1, x0, y1, r),
        seg(x0, y1, x0, y0, r),
    ]
}

/// The same, clockwise (a hole).
fn rect_hole(region: u32, x0: i64, y0: i64, x1: i64, y1: i64) -> Vec<Segment> {
    let r = Some(region);
    vec![
        seg(x0, y0, x0, y1, r),
        seg(x0, y1, x1, y1, r),
        seg(x1, y1, x1, y0, r),
        seg(x1, y0, x0, y0, r),
    ]
}

fn components(map: &PlanMap) -> usize {
    let mut parent: Vec<usize> = (0..map.vertices.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for e in &map.edges {
        let (a, b) = (
            find(&mut parent, e.from as usize),
            find(&mut parent, e.to as usize),
        );
        parent[a] = b;
    }
    (0..map.vertices.len())
        .filter(|&i| find(&mut parent, i) == i)
        .count()
}

/// The invariants of any map.
fn check_map(map: &PlanMap) {
    assert!(
        map.vertices.windows(2).all(|w| w[0] < w[1]),
        "vertices sorted and distinct"
    );
    assert!(
        map.edges
            .windows(2)
            .all(|w| (w[0].from, w[0].to) < (w[1].from, w[1].to)),
        "edges sorted and distinct"
    );
    for e in &map.edges {
        assert!(map.vertices[e.from as usize] < map.vertices[e.to as usize]);
    }
    for (i, e) in map.edges.iter().enumerate() {
        for f in &map.edges[i + 1..] {
            let (a, b, c, d) = (
                map.vertices[e.from as usize],
                map.vertices[e.to as usize],
                map.vertices[f.from as usize],
                map.vertices[f.to as usize],
            );
            assert_eq!(
                meeting(a, b, c, d),
                Meeting::Clean,
                "edges {a:?}-{b:?} and {c:?}-{d:?} meet"
            );
        }
    }
    if !map.edges.is_empty() {
        // Euler: V - E + F = 1 + C, the outside counted in F.
        let (v, e, f, c) = (
            map.vertices.len() as i64,
            map.edges.len() as i64,
            map.faces.len() as i64 + 1,
            components(map) as i64,
        );
        assert_eq!(v - e + f, 1 + c, "Euler's formula");
    }
    for (i, face) in map.faces.iter().enumerate() {
        assert!(face.area2 > 0);
        let n = face.outer.len();
        for k in 0..n {
            let (u, v) = (face.outer[k], face.outer[(k + 1) % n]);
            let edge = map
                .edges
                .iter()
                .find(|e| (e.from, e.to) == (u.min(v), u.max(v)))
                .expect("a boundary step is an edge");
            let side = if u < v { edge.left } else { edge.right };
            assert_eq!(side, Some(i as u32));
        }
        assert!(
            face.cover.windows(2).all(|w| w[0].0 < w[1].0) && face.cover.iter().all(|c| c.1 != 0)
        );
    }
}

/// The triangles are a conforming triangulation of the face.
fn check_triangles(map: &PlanMap, face: usize, triangles: &[[u32; 3]]) {
    let at = |v: u32| map.vertices[v as usize];
    let mut area = 0i128;
    let mut directed: Vec<(u32, u32)> = Vec::new();
    for t in triangles {
        let c = exact::cross3(at(t[0]), at(t[1]), at(t[2]));
        assert!(c > 0, "triangle {t:?} is flat or clockwise");
        area += c;
        directed.extend((0..3).map(|k| (t[k], t[(k + 1) % 3])));
    }
    assert_eq!(area, map.faces[face].area2, "triangles fill the face");
    let cancel = |mut list: Vec<(u32, u32)>| {
        list.sort_unstable();
        let mut left = Vec::new();
        let mut gone = vec![false; list.len()];
        for i in 0..list.len() {
            if gone[i] {
                continue;
            }
            let rev = (list[i].1, list[i].0);
            match (i + 1..list.len()).find(|&j| !gone[j] && list[j] == rev) {
                Some(j) => gone[j] = true,
                None => left.push(list[i]),
            }
        }
        left
    };
    let mut boundary = Vec::new();
    for ring in std::iter::once(&map.faces[face].outer).chain(&map.faces[face].holes) {
        boundary.extend((0..ring.len()).map(|k| (ring[k], ring[(k + 1) % ring.len()])));
    }
    assert_eq!(
        cancel(directed),
        cancel(boundary),
        "the triangles' outline is the face's"
    );
}

fn check_all_faces(map: &PlanMap) {
    for f in 0..map.faces.len() {
        let t = map
            .triangulate(f)
            .unwrap_or_else(|e| panic!("face {f}: {e:?}"));
        check_triangles(map, f, &t);
        // Cells use the same corners and fill the same area.
        let cells = map.cells(f).unwrap();
        let mut area = 0i128;
        for cell in &cells {
            let corners: Vec<Pt> = match cell {
                Cell::Triangle(t) => t.iter().map(|&v| map.vertices[v as usize]).collect(),
                Cell::Quad(q) => q.iter().map(|&v| map.vertices[v as usize]).collect(),
            };
            for k in 0..corners.len() {
                assert!(
                    orient(
                        corners[k],
                        corners[(k + 1) % corners.len()],
                        corners[(k + 2) % corners.len()]
                    ) > 0
                );
            }
            area += (0..corners.len())
                .map(|k| {
                    exact::cross(
                        corners[k].x,
                        corners[k].y,
                        corners[(k + 1) % corners.len()].x,
                        corners[(k + 1) % corners.len()].y,
                    )
                })
                .sum::<i128>();
        }
        assert_eq!(area, map.faces[f].area2);
    }
}

#[test]
fn a_crossing_is_a_vertex() {
    let map = build(&[seg(0, 0, 10, 10, None), seg(0, 10, 10, 0, None)]).unwrap();
    assert_eq!(map.vertices.len(), 5);
    assert!(map.vertices.contains(&Pt::new(5, 5)));
    assert_eq!(map.edges.len(), 4);
    assert!(map.faces.is_empty());
    check_map(&map);
}

#[test]
fn a_crossing_off_the_grid_is_rounded_half_up() {
    // Crosses at (1.5, 1.5) -> (2, 2); and at (0.5 .. ) halves go up.
    let map = build(&[seg(0, 0, 3, 3, None), seg(0, 3, 3, 0, None)]).unwrap();
    assert!(map.vertices.contains(&Pt::new(2, 2)));
    check_map(&map);
}

#[test]
fn zero_length_segments_are_dropped() {
    let map = build(&[seg(4, 4, 4, 4, None), seg(0, 0, 1, 0, None)]).unwrap();
    assert_eq!((map.vertices.len(), map.edges.len()), (2, 1));
}

#[test]
fn overlapping_segments_are_one_edge_each_piece() {
    let map = build(&[
        seg(0, 0, 10, 0, None),
        seg(5, 0, 15, 0, None),
        seg(10, 0, 0, 0, None),
    ])
    .unwrap();
    assert_eq!(
        map.vertices,
        vec![Pt::new(0, 0), Pt::new(5, 0), Pt::new(10, 0), Pt::new(15, 0)]
    );
    assert_eq!(map.edges.len(), 3);
    check_map(&map);
}

#[test]
fn a_ring_is_a_face_covered_by_its_region() {
    let map = build(&rect(7, 0, 0, 10, 10)).unwrap();
    assert_eq!(map.faces.len(), 1);
    assert_eq!(map.faces[0].cover, vec![(7, 1)]);
    assert_eq!(map.faces[0].area2, 200);
    assert!(map.faces[0].covered_by(7) && !map.faces[0].covered_by(8));
    check_map(&map);
    check_all_faces(&map);
}

#[test]
fn two_overlapping_squares_make_three_covered_faces() {
    let mut s = rect(1, 0, 0, 10, 10);
    s.extend(rect(2, 5, 5, 15, 15));
    let map = build(&s).unwrap();
    check_map(&map);
    check_all_faces(&map);
    let mut tags: Vec<Vec<u32>> = map
        .faces
        .iter()
        .map(|f| f.cover.iter().map(|c| c.0).collect())
        .collect();
    tags.sort();
    assert_eq!(tags, vec![vec![1], vec![1, 2], vec![2]]);
}

#[test]
fn a_hole_and_an_island() {
    // A region with a hole, and another region lying in the hole.
    let mut s = rect(1, 0, 0, 100, 100);
    s.extend(rect_hole(1, 20, 20, 80, 80));
    s.extend(rect(2, 40, 40, 60, 60));
    let map = build(&s).unwrap();
    check_map(&map);
    assert_eq!(map.faces.len(), 3);
    let big = map
        .faces
        .iter()
        .position(|f| f.area2 == 2 * (10000 - 3600))
        .expect("the frame");
    assert_eq!(map.faces[big].holes.len(), 1);
    assert_eq!(map.faces[big].cover, vec![(1, 1)]);
    let gap = map
        .faces
        .iter()
        .find(|f| f.area2 == 2 * (3600 - 400))
        .expect("the gap");
    assert!(gap.cover.is_empty() && gap.holes.len() == 1);
    check_all_faces(&map);
}

#[test]
fn a_cut_splits_a_face_and_a_dangling_cut_does_not() {
    let mut s = rect(1, 0, 0, 10, 10);
    s.push(seg(5, 0, 5, 10, None));
    s.push(seg(1, 5, 3, 5, None));
    let map = build(&s).unwrap();
    check_map(&map);
    assert_eq!(map.faces.len(), 2);
    assert!(map.faces.iter().all(|f| f.covered_by(1)));
    check_all_faces(&map);
}

#[test]
fn rings_that_do_not_close_are_refused() {
    let r = Some(1);
    let open = [
        seg(0, 0, 10, 0, r),
        seg(10, 0, 10, 10, r),
        seg(10, 10, 0, 10, r),
    ];
    assert!(build(&open).is_err());
}

#[test]
fn bounds_are_checked() {
    assert!(build(&[seg(0, 0, COORD_LIMIT + 1, 0, None)]).is_err());
    assert!(build(&[seg(0, -COORD_LIMIT - 1, 1, 0, None)]).is_err());
    assert!(
        build(&[seg(
            -COORD_LIMIT,
            -COORD_LIMIT,
            COORD_LIMIT,
            COORD_LIMIT,
            None
        )])
        .is_ok()
    );
}

#[test]
fn the_extremes_of_the_range_cross_without_overflow() {
    let l = COORD_LIMIT;
    let s = [
        seg(-l, -l, l, l, None),
        seg(-l, l, l, -l, None),
        seg(-l, -l, l, l - 1, None),
        seg(-l, 0, l, 1, None),
        seg(0, -l, 1, l, None),
    ];
    let map = build(&s).unwrap();
    check_map(&map);
}

#[test]
fn near_parallel_lines_cross_far_away() {
    let l = 1i64 << 30;
    // Slopes differing by one part in 2^30: they cross a long way off the rounding grid.
    let s = [
        seg(0, 0, l, 1, None),
        seg(0, 1, l, 1 + 1, None),
        seg(0, 1, l, 0, None),
        seg(1, 0, l - 1, 1, None),
    ];
    let map = build(&s).unwrap();
    check_map(&map);
}

#[test]
fn many_lines_through_one_point() {
    // All through (0, 0): 40 directions, every pair crossing exactly there.
    let mut s = Vec::new();
    for k in 1..=20i64 {
        s.push(seg(-100 * k, -37 * k, 100 * k, 37 * k, None));
        s.push(seg(-13 * k, 91 * k, 13 * k, -91 * k, None));
    }
    let map = build(&s).unwrap();
    check_map(&map);
    assert!(map.vertices.contains(&Pt::new(0, 0)));
    // The lines overlap in pairs along the two directions: 2 lines' worth of edges through the middle.
    let degree = map
        .edges
        .iter()
        .filter(|e| {
            map.vertices[e.from as usize] == Pt::new(0, 0)
                || map.vertices[e.to as usize] == Pt::new(0, 0)
        })
        .count();
    assert_eq!(degree, 4);
}

#[test]
fn three_nearly_concurrent_lines() {
    for shift in -3..=3 {
        let s = [
            seg(-1000, -1000, 1000, 1000, None),
            seg(-1000, 1000, 1000, -1000, None),
            seg(-1000, shift, 1000, -shift, None),
            seg(shift, -1000, -shift, 1000, None),
        ];
        check_map(&build(&s).unwrap());
    }
}

fn random_segments(rng: &mut Rng, n: usize, span: i64) -> Vec<Segment> {
    (0..n)
        .map(|_| {
            seg(
                rng.range(0, span),
                rng.range(0, span),
                rng.range(0, span),
                rng.range(0, span),
                None,
            )
        })
        .collect()
}

#[test]
fn random_segments_make_valid_maps() {
    let mut rng = Rng(0x9E3779B97F4A7C15);
    for round in 0..300 {
        let span = [3, 6, 12, 50, 1000, 1 << 30][round % 6];
        let n = 2 + rng.below(30) as usize;
        let s = random_segments(&mut rng, n, span);
        let map = build(&s).unwrap();
        check_map(&map);
        check_all_faces(&map);
        // Same bytes twice, and in any input order.
        assert_eq!(map, build(&s).unwrap());
        let mut shuffled = s.clone();
        rng.shuffle(&mut shuffled);
        assert_eq!(map, build(&shuffled).unwrap());
    }
}

#[test]
fn random_triangle_rings_stay_closed() {
    let mut rng = Rng(12345);
    for round in 0..200 {
        let span = [10, 100, 100_000][round % 3];
        let mut s = Vec::new();
        for region in 0..1 + rng.below(4) as u32 {
            let p: Vec<Pt> = (0..3)
                .map(|_| Pt::new(rng.range(0, span), rng.range(0, span)))
                .collect();
            if orient(p[0], p[1], p[2]) == 0 {
                continue;
            }
            let order = if orient(p[0], p[1], p[2]) > 0 {
                [0, 1, 2]
            } else {
                [0, 2, 1]
            };
            for k in 0..3 {
                s.push(Segment {
                    from: p[order[k]],
                    to: p[order[(k + 1) % 3]],
                    region: Some(region),
                });
            }
        }
        let map = build(&s).unwrap();
        check_map(&map);
        check_all_faces(&map);
    }
}

#[test]
fn random_rectangles_are_covered_exactly() {
    let mut rng = Rng(777);
    for _ in 0..200 {
        let count = 1 + rng.below(6) as u32;
        let mut rects = Vec::new();
        let mut s = Vec::new();
        for region in 0..count {
            let (x0, y0) = (rng.range(0, 20), rng.range(0, 20));
            let (x1, y1) = (x0 + rng.range(1, 12), y0 + rng.range(1, 12));
            rects.push((x0, y0, x1, y1));
            s.extend(rect(region, x0, y0, x1, y1));
        }
        let map = build(&s).unwrap();
        check_map(&map);
        let mut covered_area = vec![0i128; count as usize];
        for (f, face) in map.faces.iter().enumerate() {
            for t in map.triangulate(f).unwrap() {
                let p: Vec<Pt> = t.iter().map(|&v| map.vertices[v as usize]).collect();
                // The centroid, scaled by 3.
                let (cx, cy) = (p[0].x + p[1].x + p[2].x, p[0].y + p[1].y + p[2].y);
                for (r, &(x0, y0, x1, y1)) in rects.iter().enumerate() {
                    let inside = 3 * x0 < cx && cx < 3 * x1 && 3 * y0 < cy && cy < 3 * y1;
                    assert_eq!(face.covered_by(r as u32), inside, "region {r}, face {f}");
                }
            }
            for &(r, w) in &face.cover {
                assert_eq!(w, 1);
                covered_area[r as usize] += face.area2;
            }
        }
        for (r, &(x0, y0, x1, y1)) in rects.iter().enumerate() {
            assert_eq!(covered_area[r], 2 * i128::from((x1 - x0) * (y1 - y0)));
        }
    }
}

#[test]
fn pairing_makes_a_rectangle_one_cell() {
    let map = build(&rect(1, 0, 0, 10, 4)).unwrap();
    assert_eq!(map.cells(0).unwrap().len(), 1);
    let mut s = rect(1, 0, 0, 10, 10);
    s.push(seg(5, 0, 5, 10, None));
    s.push(seg(0, 5, 10, 5, None));
    let map = build(&s).unwrap();
    let cells: usize = (0..map.faces.len())
        .map(|f| map.cells(f).unwrap().len())
        .sum();
    assert_eq!(cells, 4);
}

#[test]
fn a_flat_corner_is_kept() {
    // A rectangle with extra corners along its edges: all are used.
    let mut s = rect(1, 0, 0, 10, 10);
    s.push(seg(0, 0, 5, 0, None));
    s.push(seg(10, 5, 10, 10, None));
    let map = build(&s).unwrap();
    check_all_faces(&map);
    let used: std::collections::BTreeSet<u32> = (0..map.faces.len())
        .flat_map(|f| map.triangulate(f).unwrap())
        .flatten()
        .collect();
    assert_eq!(used.len(), map.vertices.len());
}

#[test]
fn pinched_faces_cut() {
    // Two squares touching at a corner inside a frame, and a square whose corner touches the frame.
    let mut s = rect(1, 0, 0, 100, 100);
    s.extend(rect_hole(1, 10, 10, 40, 40));
    s.extend(rect_hole(1, 40, 40, 60, 60));
    s.extend(rect_hole(1, 60, 10, 100, 30));
    let map = build(&s).unwrap();
    check_map(&map);
    check_all_faces(&map);
}

/// Run with `--ignored --nocapture` in release: the timing on 20 000 segments.
#[test]
#[ignore = "timing, for release"]
fn timing_on_twenty_thousand_segments() {
    let mut rng = Rng(42);
    // Short random segments over a plane sized so that each meets a few others, like road edges do.
    let s: Vec<Segment> = (0..20_000)
        .map(|_| {
            let (x, y) = (rng.range(0, 1 << 24), rng.range(0, 1 << 24));
            seg(
                x,
                y,
                x + rng.range(-(1 << 17), 1 << 17),
                y + rng.range(-(1 << 17), 1 << 17),
                None,
            )
        })
        .collect();
    let start = std::time::Instant::now();
    let map = build(&s).unwrap();
    let built = start.elapsed();
    let start = std::time::Instant::now();
    let mut triangles = 0;
    for f in 0..map.faces.len() {
        triangles += map.triangulate(f).unwrap().len();
    }
    println!(
        "20000 random segments: {} vertices, {} edges, {} faces; build {built:?}, triangulation {:?} ({triangles} triangles)",
        map.vertices.len(),
        map.edges.len(),
        map.faces.len(),
        start.elapsed()
    );
    // A road-like map: 5000 four-sided tiles in a grid, each ring a region (20 000 segments).
    let mut s = Vec::new();
    for i in 0..5000i64 {
        let (x, y) = ((i % 100) * 70_000, (i / 100) * 70_000);
        s.extend(rect(i as u32, x, y, x + 65_536, y + 65_536));
    }
    let start = std::time::Instant::now();
    let map = build(&s).unwrap();
    println!(
        "5000 tiles (20000 segments): {} faces; build {:?}",
        map.faces.len(),
        start.elapsed()
    );
}
