//! A player's or group's id that both the game's thread and the receiving thread may reach: one
//! atomic word read and written as an `Option`.

use rc2k_core::net::ids::{GroupId, PlayerId};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, Ordering};

/// An id of a session, from its wire number.
pub trait Ident: Copy {
    /// The id a wire number names (none for 0).
    fn from_wire(wire: u32) -> Option<Self>;
    fn wire(self) -> u32;
}

impl Ident for PlayerId {
    fn from_wire(wire: u32) -> Option<Self> {
        PlayerId::new(wire)
    }
    fn wire(self) -> u32 {
        self.get()
    }
}

impl Ident for GroupId {
    fn from_wire(wire: u32) -> Option<Self> {
        GroupId::new(wire)
    }
    fn wire(self) -> u32 {
        self.get()
    }
}

/// An id that may be missing, shared between threads (held as its wire number, 0 for none:
/// no session hands out an id 0).
pub struct SharedId<T: Ident>(AtomicU32, PhantomData<T>);

impl<T: Ident> SharedId<T> {
    /// No id.
    pub const fn none() -> Self {
        Self(AtomicU32::new(0), PhantomData)
    }

    /// The id, if there is one.
    pub fn get(&self) -> Option<T> {
        T::from_wire(self.0.load(Ordering::Relaxed))
    }

    /// The id set.
    pub fn set(&self, id: T) {
        self.put(Some(id));
    }

    /// The id put in, or none.
    pub fn put(&self, id: Option<T>) {
        self.0.store(id.map_or(0, T::wire), Ordering::Relaxed);
    }

    /// No id.
    pub fn clear(&self) {
        self.put(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An id reads back as set, and none as `None`.
    #[test]
    fn an_id_is_an_option() {
        let slot = SharedId::<PlayerId>::none();
        assert_eq!(slot.get(), None);
        let id = PlayerId::new(7).unwrap();
        slot.set(id);
        assert_eq!(slot.get(), Some(id));
        slot.clear();
        assert_eq!(slot.get(), None);
        slot.put(Some(id));
        assert_eq!(slot.get(), Some(id));
    }
}
