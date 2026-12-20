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

/// The longest edge, in metres, above which a triangle of a face may be a needle.
const NEEDLE_LONGEST_EDGE: f64 = 60.0;
/// A triangle is a needle where its longest edge is more than this many times its height over that edge.
const NEEDLE_SLENDERNESS: f64 = 15.0;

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
            // Each triangle of the face (a quad's two) on its own: a thin one is a needle even
            // when the other half is not.
            let ring = &info.corners;
            let triangles: Vec<[[f64; 3]; 3]> = if ring.len() == 4 {
                vec![[ring[0], ring[1], ring[2]], [ring[3], ring[2], ring[1]]]
            } else {
                vec![[ring[0], ring[1], ring[2]]]
            };
            let thin = triangles.iter().find_map(|t| {
                let edges = [dist(t[0], t[1]), dist(t[1], t[2]), dist(t[2], t[0])];
                let longest = edges.iter().copied().fold(0.0, f64::max);
                let u = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
                let v = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
                let cross = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let area = (cross[0].powi(2) + cross[1].powi(2) + cross[2].powi(2)).sqrt() / 2.0;
                let height = 2.0 * area / longest.max(1e-9);
                (longest > NEEDLE_LONGEST_EDGE && longest > NEEDLE_SLENDERNESS * height)
                    .then_some((longest, height))
            });
            let Some((longest, height)) = thin else {
                continue;
            };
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
                height,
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
