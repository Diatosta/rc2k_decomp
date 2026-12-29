use super::exact::{Meeting, meeting};
use super::*;

fn seg(x0: i64, y0: i64, x1: i64, y1: i64, region: Option<u32>) -> Segment {
    Segment {
        from: Pt::new(x0, y0),
        to: Pt::new(x1, y1),
        region,
    }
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
