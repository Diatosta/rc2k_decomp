//! Lists the upright faces of a stage's wall near one end of its route, grouped by how far from the
//! route they stand, their kind, picture and the heights of their foot and top over the route
//! (a measuring tool).
//! usage: rows_probe <record dir> <stage number> <s|f> <from metres> <to metres>
#![allow(
    clippy::disallowed_methods,
    clippy::type_complexity,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::{CourseImage, UNIT, is_geometry, is_ground};
use rc2k_joined::profile::{self, steepness};
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(format!("{}/srclvls__level{}__cdat00c", a[0], a[1])).unwrap();
    let image = CourseImage::parse(&bytes).unwrap();
    let chain = image.chain().unwrap();
    let route = profile::route(&image, &chain);
    let finish = a[2] == "f";
    let (from, to): (f64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let mut metres = vec![0.0f64];
    for w in route.windows(2) {
        metres.push(
            metres.last().unwrap()
                + (w[1].place.0 - w[0].place.0).hypot(w[1].place.1 - w[0].place.1),
        );
    }
    let total = *metres.last().unwrap();
    let from_end = |i: usize| if finish { total - metres[i] } else { metres[i] };
    let window: Vec<usize> = (0..route.len())
        .filter(|&i| (from..=to).contains(&from_end(i)))
        .collect();
    let mut map: BTreeMap<(i64, u8, u8, i64, i64), usize> = BTreeMap::new();
    for f in image
        .faces
        .iter()
        .filter(|f| is_geometry(f) && !is_ground(f))
    {
        let c: Vec<[i32; 3]> = (0..4).map(|k| image.corner(f, k)).collect();
        if steepness(&c) >= 0.4 {
            continue;
        }
        let mid = (
            c.iter().map(|p| f64::from(p[0])).sum::<f64>() / 4.0 / f64::from(UNIT),
            c.iter().map(|p| f64::from(p[2])).sum::<f64>() / 4.0 / f64::from(UNIT),
        );
        let Some(&i) = window.iter().min_by(|&&p, &&q| {
            let d = |i: usize| (route[i].place.0 - mid.0).hypot(route[i].place.1 - mid.1);
            d(p).total_cmp(&d(q))
        }) else {
            continue;
        };
        let r = &route[i];
        let dist = (r.place.0 - mid.0).hypot(r.place.1 - mid.1);
        if dist > 45.0 {
            continue;
        }
        let ys: Vec<f64> = c
            .iter()
            .map(|p| f64::from(p[1]) / f64::from(UNIT) - r.height)
            .collect();
        let lo = ys.iter().copied().fold(f64::MAX, f64::min);
        let hi = ys.iter().copied().fold(f64::MIN, f64::max);
        if hi - lo < 0.8 {
            continue;
        }
        *map.entry((
            (dist / 3.0) as i64 * 3,
            f[0],
            f[1],
            lo.round() as i64,
            hi.round() as i64,
        ))
        .or_default() += 1;
    }
    for ((d, k, t, lo, hi), n) in map {
        println!("dist {d:>2} kind {k:#04x} tex {t:>3} foot {lo:>3} top {hi:>3}: {n}");
    }
}
