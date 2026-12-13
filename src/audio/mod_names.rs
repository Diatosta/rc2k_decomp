//! The names of the sound files a mod car gave itself: a name key past the game's lists
//! (`MOD_KEY_BASE`) stands for one, so a sample record or a stream can name a file of a mod.

use std::sync::{Mutex, MutexGuard};

/// The first key of a name a mod gave: far past the game's lists (some 15 thousand bytes).
pub const MOD_KEY_BASE: u32 = 0x4000_0000;
/// The most names held: a car has two engine sounds and a line, and at most `MOST_NEW_CARS` cars.
const MOST_NAMES: usize = 4096;

static NAMES: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

fn names() -> MutexGuard<'static, Vec<Vec<u8>>> {
    NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The key of the file named `path` (the game's path, without its NUL), the same key for the same
/// path. Refused when too many names are held.
pub fn key_of(path: &[u8]) -> Result<u32, crate::errors::BadInput> {
    let mut held = names();
    let place = match held.iter().position(|p| p == path) {
        Some(place) => place,
        None => {
            if held.len() >= MOST_NAMES {
                return Err(crate::errors::BadInput(
                    "too many names of mods' sound files",
                ));
            }
            held.push(path.to_vec());
            held.len() - 1
        }
    };
    Ok(MOD_KEY_BASE + place as u32)
}

/// The path of the file a key stands for; none for a key that is not one a mod's name has.
pub fn path_of(key: u32) -> Option<Vec<u8>> {
    let place = key.checked_sub(MOD_KEY_BASE)? as usize;
    names().get(place).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_has_one_key_and_the_key_gives_it_back() {
        let a = key_of(b"files\\s\\extr\\car\\m\\c\\revs.wav").unwrap();
        let b = key_of(b"files\\s\\extr\\car\\m\\c\\throttle.wav").unwrap();
        assert_ne!(a, b);
        assert_eq!(key_of(b"files\\s\\extr\\car\\m\\c\\revs.wav").unwrap(), a);
        assert_eq!(path_of(a).unwrap(), b"files\\s\\extr\\car\\m\\c\\revs.wav");
        assert_eq!(path_of(12), None);
    }
}
