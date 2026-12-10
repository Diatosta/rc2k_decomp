//! Renders a target's whole built rally map to a PPM file, with the checkpoints' places marked
//! (a measuring tool).
//! usage: map_probe <install dir> <mod programs dir> <target> <out.ppm> [x0 y0 w h]
//! With PLACES set it lists the checkpoints' places (pixels of the table) too.
#![allow(
    clippy::disallowed_methods,
    reason = "a measuring tool for a developer's run, not the game's code"
)]
use rc2k_joined::doc_entries;
use rc2k_joined::program::{self, JOINS_FILE, ReadError, Request, Source};
use rc2k_joined::stage_map::TILE;

struct Files {
    install: String,
    programs: String,
}

impl Files {
    /// The file at `rel` under the install, found whatever the case of its names.
    fn find(&self, rel: &str) -> Option<std::path::PathBuf> {
        let mut path = std::path::PathBuf::from(&self.install);
        for part in rel.split('/') {
            let hit = std::fs::read_dir(&path)
                .ok()?
                .flatten()
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))?;
            path = hit.path();
        }
        Some(path)
    }
}

impl Source for Files {
    fn read(&mut self, key: &str) -> Result<Vec<u8>, ReadError> {
        let path = if key == JOINS_FILE {
            Some(format!("{}/joins.toml", self.programs).into())
        } else {
            self.find(key)
        };
        match path {
            Some(path) => std::fs::read(path).map_err(|_| ReadError::NotFound),
            // A stage's course in the source folder is the game's packed copy.
            None => {
                let rest = key.strip_prefix("srclvls/").ok_or(ReadError::NotFound)?;
                let packed = self
                    .find(&format!("files/levels/{rest}.sq"))
                    .ok_or(ReadError::NotFound)?;
                let packed = std::fs::read(packed).map_err(|_| ReadError::NotFound)?;
                let dwords = u32::from_le_bytes(packed[12..16].try_into().unwrap()) as usize;
                let mut buffer = vec![0u8; dwords * 4 + packed.len() + 0x10];
                buffer[..packed.len()].copy_from_slice(&packed);
                let written = rc2k_core::files::packed::unpack(&mut buffer, packed.len())
                    .map_err(|_| ReadError::NotFound)?;
                buffer.truncate(written);
                Ok(buffer)
            }
        }
    }
    fn progress(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Files {
        install: a[0].clone(),
        programs: a[1].clone(),
    };
    let (places, direction) = doc_entries::legacy_stages_of(&a[2]).unwrap();
    let built = program::build(&mut files, &Request::game(places, direction), "").unwrap();
    let map = built.map.expect("no map");
    for l in &map.lines {
        println!("{l}");
    }
    if std::env::var_os("PLACES").is_some() {
        for (n, [x, y]) in &map.places {
            println!("checkpoint {n} at {} {}", x / 4, y / 4);
        }
    }
    let table = &map.table;
    let (tw, th) = (table.width * TILE, table.height * TILE);
    let crop: Vec<usize> = a[4..].iter().map(|v| v.parse().unwrap()).collect();
    let (x0, y0, w, h) = if crop.len() == 4 {
        (crop[0], crop[1], crop[2], crop[3])
    } else {
        (0, 0, tw, th)
    };
    let mut rgb = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            if let Some(p) = table.pixel(x0 + x, y0 + y) {
                rgb[y * w + x] = p;
            }
        }
    }
    for (_, [px, py]) in &map.places {
        let (px, py) = (usize::from(*px) / 4, usize::from(*py) / 4);
        if px >= x0 && py >= y0 && px < x0 + w && py < y0 + h {
            rgb[(py - y0) * w + px - x0] = [255, 0, 255];
        }
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in rgb {
        out.extend_from_slice(&p);
    }
    std::fs::write(&a[3], out).unwrap();
    println!("table {tw} x {th}, wrote {w} x {h}");
}
