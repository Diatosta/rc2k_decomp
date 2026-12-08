//! Hash maps and sets with a quick hash of a few small numbers, the same on every run. The builder
//! keeps maps of points, edges and grid cells with hundreds of thousands of entries, and the
//! program runs where each step is dear; the standard hash is made to resist attackers, which these
//! keys (numbers the builder made itself) never meet. No code may depend on the order such a map
//! lists its entries in.

use std::hash::{BuildHasherDefault, Hasher};

/// A hash map with the quick hash.
pub type Map<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<Cheap>>;

/// A hash set with the quick hash.
pub type Set<K> = std::collections::HashSet<K, BuildHasherDefault<Cheap>>;

/// The hasher: each word is folded in with a rotate, an xor and a multiply.
#[derive(Default)]
pub struct Cheap(u64);

impl Cheap {
    const FACTOR: u64 = 0x517c_c1b7_2722_0a95;

    fn put(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(Self::FACTOR);
    }
}

impl Hasher for Cheap {
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            let mut word = [0u8; 8];
            word.copy_from_slice(chunk);
            self.put(u64::from_le_bytes(word));
        }
        for &b in chunks.remainder() {
            self.put(u64::from(b));
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.put(u64::from(v));
    }

    fn write_u32(&mut self, v: u32) {
        self.put(u64::from(v));
    }

    fn write_i32(&mut self, v: i32) {
        self.put(u64::from(v as u32));
    }

    fn write_u64(&mut self, v: u64) {
        self.put(v);
    }

    fn write_i64(&mut self, v: i64) {
        self.put(v as u64);
    }

    fn write_usize(&mut self, v: usize) {
        self.put(v as u64);
    }

    fn finish(&self) -> u64 {
        // The table takes its slot from the low bits and its tag from the high: mix them both.
        self.0.rotate_left(26)
    }
}
