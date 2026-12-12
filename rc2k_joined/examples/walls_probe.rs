//! Prints the tree walls (lines of tall upright faces one behind another) the ends of a stage's
//! route have: per side the stretches with none, one, two and three or more walls, and the median
//! distance, foot and top of the nearest and the second wall (a measuring tool).
//! usage: walls_probe <record dir> <stage number>...
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::profile::{self, End, Stand};

fn median(of: &[Stand], value: impl Fn(&Stand) -> f64) -> String {
    let mut v: Vec<f64> = of.iter().map(value).collect();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2)
        .map_or("-".to_string(), |m| format!("{m:.0}"))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for stage in &a[1..] {
        let bytes = std::fs::read(format!("{}/srclvls__level{stage}__cdat00c", a[0])).unwrap();
        let image = CourseImage::parse(&bytes).unwrap();
        let chain = image.chain().unwrap();
        for end in [End::Start, End::Finish] {
            let stands = profile::tree_walls(&image, &chain, end);
            println!("{stage} {end:?}: {} wall(s)", stands.count());
            for (name, side) in ["left ", "right"].iter().zip(&stands.sides) {
                println!(
                    "  {name} {} wall(s), stretches with 0/1/2/3+ {:?}; near: dist {} foot {} top {}; far: dist {} foot {} top {}",
                    side.count(),
                    side.stretches,
                    median(&side.near, |s| s.distance),
                    median(&side.near, |s| s.foot),
                    median(&side.near, |s| s.top),
                    median(&side.far, |s| s.distance),
                    median(&side.far, |s| s.foot),
                    median(&side.far, |s| s.top),
                );
            }
        }
    }
}
