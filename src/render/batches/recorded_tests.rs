//! Recorded flushes (`RC2K_DUMP`, the folder named by `RC2K_BATCH_DUMPS`) batched.

use super::*;
use crate::render::dev::dump::Recorded;
use crate::render::gl_batching::array_class;

fn recorded_flushes() -> Vec<(String, Recorded)> {
    let Some(folder) = std::env::var_os("RC2K_BATCH_DUMPS") else {
        println!("SKIPPED: no RC2K_BATCH_DUMPS");
        return Vec::new();
    };
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "bin"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            (name, Recorded::read(path))
        })
        .collect()
}

#[test]
fn time_recorded_flushes() {
    for (name, flush) in recorded_flushes() {
        let opaque = |note: &TextureNote| flush.is_opaque(note);
        let runs = 100;
        let start = std::time::Instant::now();
        let mut batches = 0;
        for _ in 0..runs {
            let made = Batches::of_layered(
                &flush.list,
                flush.width,
                flush.height,
                &opaque,
                &|note| array_class(note, None),
                Layering::with_fast_path(true),
            );
            batches = made.batches.len();
            give_back_batches(made);
        }
        println!(
            "TIME {name}: {} commands, {batches} batches, {:.3} ms",
            flush.list.len(),
            start.elapsed().as_secs_f64() * 1000.0 / f64::from(runs)
        );
    }
}

/// The batches' contents as one number: vertices, batches, second passes, layers, textures.
fn fingerprint(b: &Batches) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b.vertices.hash(&mut h);
    format!("{:?}", b.batches).hash(&mut h);
    b.seconds.hash(&mut h);
    b.vertex_textures.hash(&mut h);
    for t in &b.textures {
        (t.pixels, t.width, t.height).hash(&mut h);
    }
    h.finish()
}

/// Each recorded flush's batches made every way the game makes them, as fingerprints (compare
/// the lines of two builds).
#[test]
fn print_recorded_fingerprints() {
    for (name, flush) in recorded_flushes() {
        let opaque = |note: &TextureNote| flush.is_opaque(note);
        let (width, height) = (flush.width, flush.height);
        let layered = |fast_path| {
            Batches::of_layered(
                &flush.list,
                width,
                height,
                &opaque,
                &|note| array_class(note, None),
                Layering::with_fast_path(fast_path),
            )
        };
        for (way, made) in [
            ("plain", Batches::of(&flush.list, width, height, None)),
            (
                "seconds",
                Batches::of(&flush.list, width, height, Some(&opaque)),
            ),
            ("layered", layered(false)),
            ("fast", layered(true)),
        ] {
            println!(
                "FINGERPRINT {name} {way}: {} batches {:016x}",
                made.batches.len(),
                fingerprint(&made)
            );
        }
    }
}

/// Recorded flushes batched with and without the short path of a fan drawn like the one before.
#[test]
fn recorded_flushes_batch_the_same_with_the_short_path() {
    for (name, flush) in recorded_flushes() {
        let opaque = |note: &TextureNote| flush.is_opaque(note);
        for (fast_path, reads_target) in [(false, false), (true, false), (true, true)] {
            let layering = Layering {
                fast_path,
                reads_target,
            };
            let batch = |repeats| {
                super::tests::batched(
                    &flush.list,
                    (flush.width, flush.height),
                    Some(|note| array_class(note, None)),
                    layering,
                    Some(&opaque),
                    repeats,
                )
            };
            super::tests::assert_the_same_batches(
                &batch(true),
                &batch(false),
                &format!("{name}, {layering:?}"),
            );
        }
    }
}
