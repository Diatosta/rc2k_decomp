//! Lists the faces of a built target near a place (a measuring tool).
//! usage: near_probe <record dir> <mod programs dir> <target> <x> <z> <reach>
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::doc_entries;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};

struct Files {
    record: String,
    programs: String,
}

impl Source for Files {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        let path = if key == JOINS_FILE {
            format!("{}/joins.toml", self.programs)
        } else {
            format!("{}/{}", self.record, key.replace('/', "__"))
        };
        std::fs::read(path).map_err(|_| ReadError::NotFound)
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        record: a[0].clone(),
        programs: a[1].clone(),
    };
    let (places, direction) = doc_entries::legacy_stages_of(&a[2]).unwrap();
    let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
    let (x, z, reach): (f64, f64, f64) = (
        a[3].parse().unwrap(),
        a[4].parse().unwrap(),
        a[5].parse().unwrap(),
    );
    let image = rc2k_joined::course::CourseImage::parse(&built.course.file()).unwrap();
    let stage_faces: usize = std::env::var("FROM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut degenerate = std::collections::BTreeMap::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !rc2k_joined::course::is_geometry(face) {
            continue;
        }
        if std::env::var_os("DEGENERATE").is_some() && n >= stage_faces {
            // A face with two corners at one place: a triangle drawn with a quad's picture.
            let c: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
            let near = |a: [i32; 3], b: [i32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 650);
            let pairs: Vec<(usize, usize)> = (0..4)
                .flat_map(|a| (a + 1..4).map(move |b| (a, b)))
                .filter(|&(a, b)| near(c[a], c[b]))
                .collect();
            if !pairs.is_empty() {
                *degenerate.entry((face[1], pairs)).or_insert(0usize) += 1;
            }
            continue;
        }
        let c: Vec<[f64; 3]> = (0..4)
            .map(|k| image.corner(face, k).map(|v| f64::from(v) / 65536.0))
            .collect();
        let m = [0, 1, 2].map(|i| c.iter().map(|p| p[i]).sum::<f64>() / 4.0);
        if (m[0] - x).hypot(m[2] - z) > reach {
            continue;
        }
        if std::env::var_os("CORNERS").is_some() {
            let list: Vec<String> = c
                .iter()
                .map(|p| format!("({:.1},{:.1},{:.1})", p[0], p[1], p[2]))
                .collect();
            println!(
                "face {n} tex {} kind {:02x} {}",
                rc2k_joined::course::texture_of(face),
                face[0],
                list.join(" ")
            );
            continue;
        }
        println!(
            "face {n} tex {} kind {:02x} mid ({:.1},{:.1},{:.1}) first ({:.1},{:.1},{:.1})",
            rc2k_joined::course::texture_of(face),
            face[0],
            m[0],
            m[1],
            m[2],
            c[0][0],
            c[0][1],
            c[0][2]
        );
    }
    for ((texture, pairs), n) in degenerate {
        println!("degenerate texture {texture} corners {pairs:?}: {n} faces");
    }
}
