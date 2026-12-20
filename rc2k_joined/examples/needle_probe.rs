//! Lists the needle faces of each built target (a measuring tool): faces much longer than they are
//! wide, one line each with where they lie, their picture and whether they are a stage's own face
//! or one the builder made, and a count per target.
//! usage: needle_probe <record dir> <mod programs dir> [target]
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::course::CourseImage;
use rc2k_joined::course::{CHAIN, CHAIN_BACK};
use rc2k_joined::doc_entries;
use rc2k_joined::inspect;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};

/// The longest edge, in metres, above which a face may be a needle.
const NEEDLE_LONGEST_EDGE: f64 = 100.0;
/// The mean width (twice the area over the longest edge), in metres, below which a long face is a needle.
const NEEDLE_MEAN_WIDTH: f64 = 2.0;

struct Files {
    record: String,
    programs: String,
}

impl Source for Files {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        let path = if key == JOINS_FILE {
            format!("{}/joins.toml", self.programs)
        } else if let Some(name) = key.strip_prefix("programs/joins/") {
            format!("{}/joins/{name}", self.programs)
        } else {
            format!("{}/{}", self.record, key.replace('/', "__"))
        };
        std::fs::read(path).map_err(|_| ReadError::NotFound)
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let only = a.get(2).filter(|t| !t.is_empty());
    for target in doc_entries::legacy_targets() {
        if only.is_some_and(|t| *t != target) {
            continue;
        }
        let (places, direction) = doc_entries::legacy_stages_of(&target).unwrap();
        let built = match program::build(&mut files, &Request::game(places, direction), "") {
            Ok(built) => built,
            Err(reason) => {
                println!("{target}: left out ({reason})");
                continue;
            }
        };
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let (mut own, mut added) = (0, 0);
        // The route's markers' places, forwards and backwards, to say how far along a face lies.
        let marker_places = |kind: u8| -> Vec<[f64; 3]> {
            image
                .route_of(kind)
                .iter()
                .map(|&m| {
                    let corner = u32::from_le_bytes(image.faces[m][4..8].try_into().unwrap());
                    let p = image.points[corner as usize];
                    p.map(|v| f64::from(v) / 65536.0)
                })
                .collect()
        };
        let routes = [marker_places(CHAIN), marker_places(CHAIN_BACK)];
        let along = |at: [f64; 3]| -> String {
            routes
                .iter()
                .map(|r| {
                    let nearest = r
                        .iter()
                        .enumerate()
                        .map(|(k, &m)| (dist(m, at), k))
                        .fold((f64::MAX, 0), |b, x| if x.0 < b.0 { x } else { b });
                    format!("{}/{}", nearest.1, r.len())
                })
                .collect::<Vec<_>>()
                .join(" or ")
        };
        for n in 0..image.faces.len() {
            let Some(info) = inspect::describe(&image, &built.course.origins, n) else {
                continue;
            };
            let ring = inspect::ring(&info.corners);
            let longest = (0..ring.len())
                .map(|k| dist(ring[k], ring[(k + 1) % ring.len()]))
                .fold(0.0, f64::max);
            if longest <= NEEDLE_LONGEST_EDGE || 2.0 * info.area / longest >= NEEDLE_MEAN_WIDTH {
                continue;
            }
            let who = match (info.origin, info.made) {
                (Some(o), _) => {
                    own += 1;
                    format!("OWN stage {} face {}", o.stage, o.face)
                }
                (None, made) => {
                    added += 1;
                    format!("ADDED made {made:?}")
                }
            };
            // The stage whose own faces lie nearest the face's near corner.
            let near = info
                .corners
                .iter()
                .map(|c| {
                    (0..image.faces.len())
                        .filter_map(|m| inspect::describe(&image, &built.course.origins, m))
                        .filter(|i| i.origin.is_some() && i.flatness.is_some_and(|f| f > 0.9))
                        .map(|i| (dist(i.centre, *c), i.origin.map(|o| o.stage)))
                        .fold((f64::MAX, None), |b, x| if x.0 < b.0 { x } else { b })
                })
                .fold((f64::MAX, None), |b, x| if x.0 < b.0 { x } else { b });
            println!(
                "{target}: face {n} {who}, picture {} / {}, switches {:#06x}, class {:?}, edge {longest:.0} m, width {:.2} m, centre {:.0} {:.0} {:.0}, marker {}, nearest own ground {:.0} m (stage {:?}), corners {:?}",
                info.texture,
                info.second_texture,
                info.switches,
                info.class,
                2.0 * info.area / longest,
                info.centre[0],
                info.centre[1],
                info.centre[2],
                along(info.centre),
                near.0,
                near.1,
                info.corners
            );
        }
        println!(
            "{target}: {} faces, needles: {own} own, {added} added",
            image.faces.len()
        );
    }
}
