//! The road surface that rounds a corner at a junction's mouth: the area between a side road's
//! edge, the host's edge and the kerb's arc. It is a thin, long piece (a corner of a fork is 9 m
//! along each edge), so a fan of triangles from the corner would lay the road's picture across
//! needles. It is laid as a strip of quadrilaterals instead, a half along each road's edge, each
//! with its picture running along that road, as the road's own faces have it.

use super::road_line::V2;

/// One face of a rounded corner: its corners in outline order (three or four) and whether it lies
/// along the side road (else along the host).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MouthFace {
    pub ring: Vec<V2>,
    pub along_arm: bool,
}

/// The two halves of the area between the straight or bending edge of a road (`edge`, from the
/// corner `x` to where the arc touches it) and the arc `arc` (from that point to where it touches
/// the other road's edge, `on_arm`): the arc's middle vertex splits it. The first half lies along
/// the host's edge, the second along the arm's edge, which runs straight from `x` to `on_arm`.
/// Faces of no area are left out.
pub(super) fn halves(edge: &[V2], arc: &[V2]) -> Vec<MouthFace> {
    let x = edge[0];
    let on_arm = arc[arc.len() - 1];
    let mid = arc.len() / 2;
    let host_chain: Vec<V2> = std::iter::once(x)
        .chain(arc[..=mid].iter().rev().copied())
        .collect();
    let arm_chain: Vec<V2> = std::iter::once(x)
        .chain(arc[mid..].iter().copied())
        .collect();
    let mut out: Vec<MouthFace> = ladder(edge, &host_chain)
        .into_iter()
        .map(|ring| MouthFace {
            ring,
            along_arm: false,
        })
        .collect();
    out.extend(
        ladder(&[x, on_arm], &arm_chain)
            .into_iter()
            .map(|ring| MouthFace {
                ring,
                along_arm: true,
            }),
    );
    out
}

/// A polyline's length up to each of its vertices.
fn lengths(line: &[V2]) -> Vec<f64> {
    let mut sum = 0.0;
    let mut out = vec![0.0];
    for w in line.windows(2) {
        sum += ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
        out.push(sum);
    }
    out
}

/// The place on a polyline at the length `at` along it.
fn point_at(line: &[V2], along: &[f64], at: f64) -> V2 {
    let k = along.partition_point(|&l| l <= at).clamp(1, line.len() - 1);
    let span = along[k] - along[k - 1];
    let t = if span > 0.0 {
        ((at - along[k - 1]) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [
        line[k - 1][0] + (line[k][0] - line[k - 1][0]) * t,
        line[k - 1][1] + (line[k][1] - line[k - 1][1]) * t,
    ]
}

/// The rungs between two polylines that start at one place and end at one place (or not): a
/// station at every vertex of either, at the same share of its line's length, and the faces between
/// the stations: a triangle at the shared start, quadrilaterals after it. Each ring runs along
/// `edge`, back along `chain`.
fn ladder(edge: &[V2], chain: &[V2]) -> Vec<Vec<V2>> {
    let (edge_at, chain_at) = (lengths(edge), lengths(chain));
    let (edge_len, chain_len) = (edge_at[edge_at.len() - 1], chain_at[chain_at.len() - 1]);
    if edge_len <= 0.0 || chain_len <= 0.0 {
        return Vec::new();
    }
    let mut shares: Vec<f64> = edge_at[1..]
        .iter()
        .map(|l| l / edge_len)
        .chain(chain_at[1..].iter().map(|l| l / chain_len))
        .collect();
    shares.sort_by(f64::total_cmp);
    shares.dedup_by(|a, b| (*a - *b).abs() < SAME_SHARE);
    let stations: Vec<(V2, V2)> = shares
        .iter()
        .map(|&s| {
            (
                point_at(edge, &edge_at, s * edge_len),
                point_at(chain, &chain_at, s * chain_len),
            )
        })
        .collect();
    let start = edge[0];
    let mut out = Vec::with_capacity(stations.len());
    let mut before: Option<(V2, V2)> = None;
    for &(e, c) in &stations {
        let ring = match before {
            None => vec![start, e, c],
            Some((e0, c0)) => vec![e0, e, c, c0],
        };
        before = Some((e, c));
        let area = ring_area(&ring);
        let longest = (0..ring.len())
            .map(|k| {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
            })
            .fold(0.0, f64::max);
        if area.abs() > LEAST_AREA && area.abs() > LEAST_WIDTH * longest {
            out.push(ring);
        }
    }
    out
}

/// The least area a face has, in square metres.
const LEAST_AREA: f64 = 1.0e-4;
/// The least width a face has (its area over its longest side), in metres: a thinner one is a
/// sliver lying along its neighbours' edges, which no picture is seen on.
const LEAST_WIDTH: f64 = 0.02;
/// How near two shares of a line's length are to be one station.
const SAME_SHARE: f64 = 1.0e-6;

/// The area of a ring, signed (counter-clockwise positive).
pub(super) fn ring_area(ring: &[V2]) -> f64 {
    (0..ring.len())
        .map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::portable;

    fn arc(centre: V2, radius: f64, from: f64, to: f64, steps: usize) -> Vec<V2> {
        (0..=steps)
            .map(|k| {
                let a = from + (to - from) * k as f64 / steps as f64;
                [
                    centre[0] + radius * portable::cos(a),
                    centre[1] + radius * portable::sin(a),
                ]
            })
            .collect()
    }

    /// The corner of two edges 36 degrees apart, rounded by an arc of 3 m: the edge along x from
    /// the corner (0, 0), the other along the direction 36 degrees up from it.
    fn fork_corner() -> (Vec<V2>, Vec<V2>) {
        let theta = 36.0f64.to_radians();
        let tangent = 3.0 / portable::tan(theta / 2.0);
        let bisector = theta / 2.0;
        let centre_distance = 3.0 / portable::sin(bisector);
        let centre = [
            centre_distance * portable::cos(bisector),
            centre_distance * portable::sin(bisector),
        ];
        // The arc runs from the touch point on the first edge (tangent, 0) to the one on the
        // second, the nearer side of the circle.
        let first = -std::f64::consts::FRAC_PI_2;
        let end = [
            tangent * portable::cos(theta),
            tangent * portable::sin(theta),
        ];
        let to = portable::atan2(end[1] - centre[1], end[0] - centre[0]);
        let mut sweep = to - first;
        while sweep > std::f64::consts::PI {
            sweep -= std::f64::consts::TAU;
        }
        while sweep < -std::f64::consts::PI {
            sweep += std::f64::consts::TAU;
        }
        (
            vec![[0.0, 0.0], [tangent, 0.0]],
            arc(centre, 3.0, first, first + sweep, 8),
        )
    }

    #[test]
    fn a_rounded_corner_is_laid_as_quadrilaterals_with_no_needles() {
        let (edge, arc) = fork_corner();
        let faces = halves(&edge, &arc);
        assert!(faces.len() >= 8, "{} faces", faces.len());
        let total: f64 = faces.iter().map(|f| ring_area(&f.ring).abs()).sum();
        // The faces make up the corner's area, between the two edges and the arc.
        let theta = 36.0f64.to_radians();
        let spandrel =
            9.0 * (1.0 / portable::tan(theta / 2.0) - (std::f64::consts::PI - theta) / 2.0);
        assert!((total - spandrel).abs() < 0.3, "{total} against {spandrel}");
        for f in &faces {
            // No face is a long needle (the corner is a point where the arc touches an edge, so
            // the last faces there are slim, but none is a spike across the corner): its longest
            // side is under the 9 m the corner reaches along an edge, and its area a share of that
            // squared.
            let longest = (0..f.ring.len())
                .map(|k| {
                    let (a, b) = (f.ring[k], f.ring[(k + 1) % f.ring.len()]);
                    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
                })
                .fold(0.0, f64::max);
            let aspect = longest * longest / ring_area(&f.ring).abs();
            assert!(longest < 9.0, "{longest}: {f:?}");
            assert!(aspect < 20.0, "{aspect}: {f:?}");
        }
    }

    #[test]
    fn the_halves_lie_one_along_each_road() {
        let (edge, arc) = fork_corner();
        let faces = halves(&edge, &arc);
        assert!(faces.iter().any(|f| f.along_arm));
        assert!(faces.iter().any(|f| !f.along_arm));
    }
}
