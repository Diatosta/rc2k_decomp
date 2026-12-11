//! The cache of the game's copies of replacement pictures, on disk in `var\hires_cache`, and the
//! background work that fills it before the game asks.
//!
//! A replacement picture is big (a PNG of 2048 x 2048 takes about 65 ms to read), and the game
//! keeps a copy of it shrunk to its texture's own size (`gfx::replacement_picture`). The copy is
//! saved the first time it is made, and read back on every later start (`rc2k_core::gfx::picture_cache`
//! holds the entry's format and what makes an entry the right one: the file's place, size and
//! time of last change, and the size it was shrunk to). A picture that changes is made again.
//!
//! The first start has no cache: the pictures beside the game's own are found and their copies
//! made on several threads (`start_warming`), the front end's first, while the game takes what is
//! ready and makes what is not. Two threads never make one copy: the second waits for the first.

use rc2k_core::Invalid;
use rc2k_core::gfx::big_picture::{self, AlphaMask};
use rc2k_core::gfx::picture_cache::{self, Copy, Identity, Key};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};

/// The cache's folder, in the game's path.
const FOLDER: &[u8] = b"var\\hires_cache";

/// How much of a PNG's start tells whether it has alpha of its own.
pub const HEAD_BYTES: usize = 4096;

/// The most threads that make copies ahead.
const MOST_WARMING_THREADS: usize = 6;

fn folder() -> PathBuf {
    crate::files::host_path(FOLDER)
}

/// The place, size and time of last change of the file at `path`.
pub fn identity(path: &Path) -> Option<Identity> {
    let meta = std::fs::metadata(path).ok()?;
    let changed = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(Identity {
        path: path.to_string_lossy().into_owned(),
        bytes: meta.len(),
        seconds: changed.as_secs(),
        nanos: changed.subsec_nanos(),
    })
}

/// The bytes of the picture file at `path`, after its size on the disk and (for a PNG) the size its
/// header declares have been checked: a file that is too large, or a tiny one that declares a
/// huge picture, is refused before anything is read or made for it.
pub fn read_picture(path: &Path) -> Result<Vec<u8>, Invalid> {
    let unreadable = |_| Invalid("a picture file that cannot be read");
    let bytes = std::fs::metadata(path).map_err(unreadable)?.len();
    if bytes > big_picture::MOST_PICTURE_FILE_BYTES {
        return Err(Invalid("a picture file larger than the game takes"));
    }
    if let Some(head) = head_of(path)
        && head.starts_with(&rc2k_core::gfx::png::SIGNATURE)
    {
        big_picture::check_png_header(&head)?;
    }
    std::fs::read(path).map_err(unreadable)
}

/// The first bytes of the file at `path`.
pub fn head_of(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut head = Vec::with_capacity(HEAD_BYTES);
    std::fs::File::open(path)
        .ok()?
        .take(HEAD_BYTES as u64)
        .read_to_end(&mut head)
        .ok()?;
    Some(head)
}

fn load(key: &Key) -> Option<Copy> {
    let entry = std::fs::read(folder().join(picture_cache::entry_name(key))).ok()?;
    picture_cache::decode(&entry, key)
}

/// `copy` saved as the entry of `key`: written under another name and renamed into place, so
/// that no half-written entry is ever read. A cache that cannot be written is logged once and
/// the game goes on without it.
fn store(key: &Key, copy: &Copy) {
    static LOGGED: std::sync::Once = std::sync::Once::new();
    let folder = folder();
    let name = picture_cache::entry_name(key);
    let result = std::fs::create_dir_all(&folder).and_then(|()| {
        let unique = format!("{name}.{:?}.tmp", std::thread::current().id());
        let temporary = folder.join(unique);
        std::fs::write(&temporary, picture_cache::encode(key, copy))?;
        std::fs::rename(&temporary, folder.join(&name))
    });
    if let Err(why) = result {
        LOGGED.call_once(|| {
            crate::program_log::log(&format!(
                "gfx: the copies of replacement pictures cannot be saved ({why}): they are made at every start"
            ));
        });
    }
}

/// The entries being made now, and whoever waits for one.
static MAKING: (Mutex<BTreeSet<String>>, Condvar) = (Mutex::new(BTreeSet::new()), Condvar::new());

/// The copy for `key`: read from the cache, or made by `build` and saved. A copy another thread
/// is making is waited for.
pub fn copy_for(key: &Key, build: impl FnOnce() -> Result<Copy, Invalid>) -> Result<Copy, Invalid> {
    let name = picture_cache::entry_name(key);
    let (making, done) = &MAKING;
    let mut held = making.lock().unwrap();
    loop {
        drop(held);
        if let Some(copy) = load(key) {
            return Ok(copy);
        }
        held = making.lock().unwrap();
        if held.insert(name.clone()) {
            break;
        }
        held = done.wait(held).unwrap();
    }
    drop(held);
    let result = build();
    if let Ok(copy) = &result {
        store(key, copy);
    }
    making.lock().unwrap().remove(&name);
    done.notify_all();
    result
}

/// The copy of the picture in `file` shrunk to `target`, with the alpha of `mask` where the
/// file has none (the picture's size and its pixels).
pub fn make_copy(
    file: &[u8],
    target: (u32, u32),
    mask: Option<&AlphaMask>,
) -> Result<Copy, Invalid> {
    let picture = big_picture::decode_masked(file, mask)?;
    Ok(Copy {
        size: (picture.width, picture.height),
        pixels: big_picture::shrink(&picture, target.0, target.1),
    })
}

/// One picture to make a copy of ahead: a PNG, and the PCX it replaces (whose size is the
/// game's own picture's).
struct Job {
    png: PathBuf,
    pcx: PathBuf,
}

/// Every PNG with a PCX of its name beside it under `folder`, in the order the game asks for
/// them.
fn jobs_under(folder: &Path) -> Vec<Job> {
    let mut jobs = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(listing) = std::fs::read_dir(&folder) else {
            continue;
        };
        let mut names = Vec::new();
        for entry in listing.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(entry.path());
            } else {
                names.push(name);
            }
        }
        let borrowed: Vec<&str> = names.iter().map(String::as_str).collect();
        for (png, pcx) in picture_cache::pairs(&borrowed) {
            jobs.push(Job {
                png: folder.join(&names[png]),
                pcx: folder.join(&names[pcx]),
            });
        }
    }
    sort_jobs(&mut jobs);
    jobs
}

/// `jobs` in the order the game asks for them.
fn sort_jobs(jobs: &mut [Job]) {
    jobs.sort_by_key(|job| {
        let name = job
            .png
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        (
            picture_cache::order(name.as_deref().unwrap_or("")),
            job.png.clone(),
        )
    });
}

/// The copy of one job's picture, at the size of the PCX it replaces, made and saved when the
/// cache has none.
fn warm(job: &Job) {
    let Some(head) = head_of(&job.pcx) else {
        return;
    };
    let Ok(target) = big_picture::size_of(&head) else {
        return;
    };
    let Some(file) = identity(&job.png) else {
        return;
    };
    let key = Key {
        file,
        mask: None,
        target,
    };
    // Nothing is made for a file the game cannot take; it says so when it asks.
    let _ = copy_for(&key, || {
        let bytes = read_picture(&job.png)?;
        make_copy(&bytes, target, None)
    });
}

/// The picture files of a mod's own folder `files` that replace the game's: each PNG with a PCX
/// of its name beside it in the mod or in the game's own folder of the same place.
fn jobs_in_mod(mod_files: &Path, game_files: &Path) -> Vec<Job> {
    let mut jobs = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(relative) = folders.pop() {
        let Ok(listing) = std::fs::read_dir(mod_files.join(&relative)) else {
            continue;
        };
        let mut pngs = Vec::new();
        for entry in listing.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(relative.join(&name));
            } else if name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".png") {
                pngs.push(name);
            }
        }
        if pngs.is_empty() {
            continue;
        }
        let mut names: Vec<(PathBuf, String)> = Vec::new();
        for place in [mod_files, game_files] {
            if let Ok(listing) = std::fs::read_dir(place.join(&relative)) {
                names.extend(listing.flatten().map(|entry| {
                    (
                        place.join(&relative),
                        entry.file_name().to_string_lossy().into_owned(),
                    )
                }));
            }
        }
        for png in pngs {
            let stem = png[..png.len() - 4].to_ascii_lowercase();
            let wanted = format!("{stem}.pcx");
            if let Some((folder, pcx)) = names
                .iter()
                .find(|(_, name)| name.eq_ignore_ascii_case(&wanted))
            {
                jobs.push(Job {
                    png: mod_files.join(&relative).join(&png),
                    pcx: folder.join(pcx),
                });
            }
        }
    }
    sort_jobs(&mut jobs);
    jobs
}

/// Makes the copies of every replacement picture under the game's `files` folder and under the
/// `files` of each mod in force that has not had them made yet in this run, on threads of their
/// own. Called whenever a picture is loaded: it does nothing again for the same folders.
pub fn start_warming() {
    static DONE: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    let game_files = crate::files::host_path(b"files");
    let mut places = vec![(game_files.clone(), false)];
    if let Some(overlay) = crate::files::mod_overlay::get() {
        for folder in overlay.loose_folders() {
            places.push((
                crate::files::host_path(format!("{folder}files").as_bytes()),
                true,
            ));
        }
    }
    let new: Vec<(PathBuf, bool)> = {
        let mut done = DONE.lock().unwrap();
        places
            .into_iter()
            .filter(|(place, _)| done.insert(place.clone()))
            .collect()
    };
    if new.is_empty() {
        return;
    }
    let started = std::thread::Builder::new()
        .name("rc2k-hires-warm".to_string())
        .spawn(move || {
            let mut jobs = Vec::new();
            for (place, in_mod) in &new {
                jobs.extend(if *in_mod {
                    jobs_in_mod(place, &game_files)
                } else {
                    jobs_under(place)
                });
            }
            if jobs.is_empty() {
                return;
            }
            let threads = std::thread::available_parallelism()
                .map_or(2, |n| n.get().saturating_sub(2))
                .clamp(1, MOST_WARMING_THREADS);
            let next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| {
                        while let Some(job) = jobs.get(next.fetch_add(1, Relaxed)) {
                            warm(job);
                        }
                    });
                }
            });
            crate::program_log::log(&format!(
                "gfx: {} replacement pictures have their copies",
                jobs.len()
            ));
        });
    if let Err(why) = started {
        crate::program_log::log(&format!("gfx: the copies' thread did not start: {why}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture file is measured and its header looked at before it is read: a huge file, and a
    /// small PNG that declares an enormous picture, are refused.
    #[test]
    fn a_picture_file_too_large_or_declaring_too_much_is_refused_before_it_is_read() {
        let dir = std::env::temp_dir().join(format!("rc2k_read_picture_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ok = dir.join("ok.png");
        std::fs::write(
            &ok,
            rc2k_core::gfx::png_write::encode_rgb(2, 2, &[7; 12]).unwrap(),
        )
        .unwrap();
        assert!(read_picture(&ok).is_ok());
        let mut bomb = rc2k_core::gfx::png::SIGNATURE.to_vec();
        bomb.extend(13u32.to_be_bytes());
        bomb.extend(b"IHDR");
        bomb.extend(40_000u32.to_be_bytes());
        bomb.extend(40_000u32.to_be_bytes());
        bomb.extend([8, 6, 0, 0, 0]);
        let declared = dir.join("declared.png");
        std::fs::write(&declared, &bomb).unwrap();
        assert!(read_picture(&declared).is_err());
        let large = dir.join("large.png");
        std::fs::File::create(&large)
            .unwrap()
            .set_len(big_picture::MOST_PICTURE_FILE_BYTES + 1)
            .unwrap();
        assert!(read_picture(&large).is_err());
        assert!(read_picture(&dir.join("missing.png")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A copy is the picture shrunk to the target, with its own size told; a picture with no
    /// alpha of its own takes the mask's.
    #[test]
    fn a_copy_is_shrunk_and_takes_the_masks_alpha_where_the_file_has_none() {
        let file = rc2k_core::gfx::png_write::encode_rgb(8, 8, &[0x40; 8 * 8 * 3]).unwrap();
        let plain = make_copy(&file, (4, 4), None).unwrap();
        assert_eq!(plain.size, (8, 8));
        assert_eq!(plain.pixels, vec![0xFF40_4040; 16]);
        let mask = AlphaMask {
            width: 1,
            height: 1,
            alpha: vec![0x80],
        };
        let masked = make_copy(&file, (4, 4), Some(&mask)).unwrap();
        assert_eq!(masked.pixels, vec![0x8040_4040; 16]);
        assert!(make_copy(b"not a picture", (4, 4), None).is_err());
    }
}
