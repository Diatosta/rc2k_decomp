//! A cheap hash for the program's tables: the overlay's are asked for every entry of every drawing,
//! a command's for every face and corner of a selection, and the standard hash costs the program
//! many instructions per key. The keys are the program's own, so
//! nothing needs the standard hash's guard against keys chosen to collide.

use std::hash::{BuildHasherDefault, Hasher};

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

pub struct Cheap(u64);

impl Default for Cheap {
    fn default() -> Self {
        Self(OFFSET)
    }
}

impl Hasher for Cheap {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(PRIME);
        }
    }
}

/// A table with the cheap hash.
pub type CheapMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<Cheap>>;

/// A set with the cheap hash.
pub type CheapSet<K> = std::collections::HashSet<K, BuildHasherDefault<Cheap>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_found_again_and_different_keys_differ() {
        let mut map: CheapMap<Vec<u8>, u32> = CheapMap::default();
        map.insert(vec![1, 2, 3], 7);
        map.insert(vec![3, 2, 1], 8);
        assert_eq!(map.get(&vec![1, 2, 3]), Some(&7));
        assert_eq!(map.get(&vec![3, 2, 1]), Some(&8));
        assert_eq!(map.get(&vec![1, 2]), None);
    }
}
