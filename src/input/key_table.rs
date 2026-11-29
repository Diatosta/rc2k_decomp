//! A key table: one byte a scan code (`KEYS` of them), shared by the threads that touch it: the
//! window's events write the keys down, the game's frame copies and compares, the input thread
//! reads the keys its devices are bound to. Each byte is an atomic of its own; a key is down
//! when its byte is not 0 (the window writes `DOWN`).

use std::sync::atomic::AtomicU8;
use std::sync::atomic::Ordering::Relaxed;

/// The scan codes a table holds a byte for.
pub const KEYS: usize = 0x80;

/// What the window's events write for a key that is down.
pub const DOWN: u8 = 0xFF;

/// A byte a scan code (see the header).
pub struct KeyTable([AtomicU8; KEYS]);

impl KeyTable {
    pub const fn new() -> Self {
        Self([const { AtomicU8::new(0) }; KEYS])
    }

    /// Whether key `key` is down.
    pub fn is_down(&self, key: usize) -> bool {
        self.byte(key) != 0
    }

    /// Key `key`'s byte (0 up).
    pub fn byte(&self, key: usize) -> u8 {
        self.0[key].load(Relaxed)
    }

    pub fn set_byte(&self, key: usize, byte: u8) {
        self.0[key].store(byte, Relaxed);
    }

    /// Key `key` up.
    pub fn release(&self, key: usize) {
        self.set_byte(key, 0);
    }

    /// The byte of scan code 0, which no key has: the one pending key of `input::take_key`.
    pub fn pending_key(&self) -> &AtomicU8 {
        &self.0[0]
    }

    /// All the bytes.
    pub fn snapshot(&self) -> [u8; KEYS] {
        std::array::from_fn(|key| self.byte(key))
    }

    /// All the bytes set.
    pub fn store(&self, bytes: &[u8; KEYS]) {
        for (key, &byte) in bytes.iter().enumerate() {
            self.set_byte(key, byte);
        }
    }

    /// The keys that are down, by scan code.
    pub fn down_keys(&self) -> Vec<usize> {
        (0..KEYS).filter(|&key| self.is_down(key)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key is down while its byte is not 0; the table's copy holds every byte.
    #[test]
    fn a_key_is_down_while_its_byte_is_set() {
        let table = KeyTable::new();
        assert!(table.down_keys().is_empty());
        table.set_byte(0x1E, DOWN);
        table.set_byte(0x30, 1);
        assert!(table.is_down(0x1E) && table.is_down(0x30) && !table.is_down(0x31));
        assert_eq!(table.down_keys(), [0x1E, 0x30]);
        let copy = table.snapshot();
        table.release(0x1E);
        assert!(!table.is_down(0x1E));
        table.store(&copy);
        assert_eq!(table.byte(0x1E), DOWN);
    }

    /// Scan code 0 is the pending key's place.
    #[test]
    fn the_pending_key_is_the_first_byte() {
        let table = KeyTable::new();
        table.pending_key().store(0x1C, Relaxed);
        assert_eq!(table.byte(0), 0x1C);
    }
}
