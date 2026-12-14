//! A survey, not a check: the pictures the game's own streams and fords are made of (what the stream
//! looks' ready-made entries come from). A stream's water is a face the wheels take as wet
//! (`switch::WET`); the faces that share a corner with it are its bed and banks. Needs a game
//! install, so it is ignored:
//!
//! ```text
//! RC2K_GOLDEN_INSTALL=/path/to/install cargo test --release --lib stream_survey -- --ignored --nocapture
//! ```

use crate::programs::game_files::GameFiles;
use rc2k_core::programs::host::Files;
use rc2k_core::programs::limits::MAX_FILE_BYTES;
use rc2k_core::stage_edit::image::{CourseImage, is_drawn};
use rc2k_core::stage_edit::look::{Look, switch};
use std::collections::BTreeMap;

#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn the_pictures_the_games_wet_faces_and_their_neighbours_have() {
    let _lock = crate::test_support::test_lock();
    let install = std::env::var("RC2K_GOLDEN_INSTALL").expect("RC2K_GOLDEN_INSTALL is not set");
    let base = format!("{}/", install.trim_end_matches('/'));
    crate::files::state::write_directory(0, base.as_bytes(), true, "test").unwrap();
    for stage in rc2k_core::mods::rally::COURSES {
        let Ok(bytes) = GameFiles.load(&format!("srclvls/level{stage:02}/cdat00c"), MAX_FILE_BYTES)
        else {
            continue;
        };
        let Ok(table) = super::load::texture_table(stage) else {
            continue;
        };
        let Ok((image, _)) = CourseImage::parse_file(&bytes) else {
            continue;
        };
        let users = image.point_users();
        let kind_of = |look: &Look| table.get(usize::from(look.texture)).copied().unwrap_or(0);
        let mut wet: BTreeMap<(u32, u8), usize> = BTreeMap::new();
        let mut near: BTreeMap<(u32, &str), usize> = BTreeMap::new();
        for (n, face) in image.faces.iter().enumerate() {
            if !is_drawn(face) {
                continue;
            }
            let look = Look::of(face);
            if look.switches & switch::WET == 0 {
                continue;
            }
            *wet.entry((kind_of(&look), look.kind)).or_default() += 1;
            let level = |f: &rc2k_core::stage_edit::image::FaceBytes| -> f64 {
                let c = image.corners(f);
                c.iter().map(|p| f64::from(p[1])).sum::<f64>() / c.len().max(1) as f64
            };
            let here = level(face);
            for p in image.face_points(face) {
                for &other in users.of(p) {
                    let o = &image.faces[other as usize];
                    if other as usize == n || !is_drawn(o) {
                        continue;
                    }
                    let l = Look::of(o);
                    if l.switches & switch::WET == 0 {
                        let d = (level(o) - here) / 65536.0;
                        let side = if d < -0.02 {
                            "below"
                        } else if d > 0.02 {
                            "above"
                        } else {
                            "level"
                        };
                        *near.entry((kind_of(&l), side)).or_default() += 1;
                    }
                }
            }
        }
        if !wet.is_empty() {
            println!("stage {stage}: wet {wet:?}");
            let mut top: Vec<_> = near.into_iter().collect();
            top.sort_by_key(|&(_, c)| std::cmp::Reverse(c));
            top.truncate(10);
            println!("stage {stage}: next to them {top:?}");
        }
    }
}
