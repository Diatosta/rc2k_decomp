//! The network link: the DirectPlay objects this machine holds (the session object, the lobby
//! object, its player and the group messages go to), the session description it opens, and the
//! connection and session lists with the address being built. `Link` owns the objects' ids:
//! every release goes through it, and what is still held when it is dropped is released then.
//! The receiving thread reaches the ids through atomic cells, and the session description
//! behind a lock.

use crate::errors::Refused;
use crate::memory::owned::Owned;
use crate::memory::session::Dword;
use crate::net::dp_objects::Element;
use crate::net::shared_bytes::SharedBytes;
use crate::net::shared_id::SharedId;
use crate::net::tables::NetTables;
use rc2k_core::net::protocol::Desc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The link's cells, shared with the receiving thread.
pub struct LinkCells {
    /// The network's memory list (`memory::List`, 16 bytes) the tables are counted on.
    memory: [Dword; 4],
    /// The connections listed.
    pub connections: Dword,
    /// The sessions listed.
    pub sessions: Dword,
    /// A DirectPlay session is open.
    session_open: AtomicBool,
    /// This player's DirectPlay id.
    player_id: SharedId,
    /// The group the messages go to.
    send_to: SharedId,
    /// The `IDirectPlay4A` object.
    dplay: SharedId,
    /// The `IDirectPlayLobby2A` object.
    lobby: SharedId,
    /// The machine's name, copied here by `net::host_session` before the session is opened on
    /// the receiving thread (`posted_open_host`), which may not reach the game thread's settings.
    host_name: SharedBytes<64>,
    /// The description of the session being opened or hosted.
    session_desc: Mutex<Desc>,
}

/// A session description with nothing in it.
const EMPTY_DESC: Desc = Desc {
    flags: 0,
    instance: [0; 16],
    application: [0; 16],
    max_players: 0,
    current_players: 0,
    name: String::new(),
    user: [0; 4],
};

pub struct Link {
    cells: LinkCells,
    tables: Owned<NetTables>,
    /// The address elements added since the last `clear_elements`.
    elements: Mutex<Vec<Element>>,
}

impl Link {
    pub const fn new() -> Self {
        Link {
            cells: LinkCells {
                memory: [const { Dword::new(0) }; 4],
                connections: Dword::new(0),
                sessions: Dword::new(0),
                session_open: AtomicBool::new(false),
                player_id: SharedId::none(),
                send_to: SharedId::none(),
                dplay: SharedId::none(),
                lobby: SharedId::none(),
                host_name: SharedBytes::new([0; 64]),
                session_desc: Mutex::new(EMPTY_DESC),
            },
            tables: Owned::new("no network lists"),
            elements: Mutex::new(Vec::new()),
        }
    }

    // ---- the DirectPlay objects ----

    /// The DirectPlay object's id, as the layer takes it (`NO_ID`: none).
    pub fn dplay(&self) -> u32 {
        self.cells.dplay.raw()
    }

    /// The DirectPlay object is made.
    pub(crate) fn has_dplay(&self) -> bool {
        self.cells.dplay.get().is_some()
    }

    /// A test's object kept as the DirectPlay object: the link releases it.
    #[cfg(test)]
    pub(super) fn set_dplay(&self, id: u32) {
        self.cells.dplay.set(id);
    }

    /// The cell `co_create` puts the DirectPlay object's id in.
    pub(super) fn dplay_cell(&self) -> &SharedId {
        &self.cells.dplay
    }

    /// The lobby object's id, as the layer takes it (`NO_ID`: none).
    pub fn lobby(&self) -> u32 {
        self.cells.lobby.raw()
    }

    /// The cell `co_create` puts the lobby object's id in.
    pub(super) fn lobby_cell(&self) -> &SharedId {
        &self.cells.lobby
    }

    /// This machine's player, as the layer takes it (`NO_ID`: none).
    pub(super) fn player_id(&self) -> u32 {
        self.cells.player_id.raw()
    }

    /// This machine's player, if it has been made.
    pub(super) fn own_player(&self) -> Option<u32> {
        self.cells.player_id.get()
    }

    pub(super) fn set_player_id(&self, id: u32) {
        self.cells.player_id.set(id);
    }

    /// This machine's player forgotten.
    pub(super) fn clear_player_id(&self) {
        self.cells.player_id.clear();
    }

    /// The group the messages go to, as the layer takes it (`NO_ID`: none).
    pub(super) fn send_to(&self) -> u32 {
        self.cells.send_to.raw()
    }

    pub(super) fn set_send_to(&self, id: u32) {
        self.cells.send_to.set(id);
    }

    /// The DirectPlay object released and forgotten: the references it has left, or none when
    /// there was no object.
    pub(super) fn release_dplay(&self) -> Option<u32> {
        let id = self.cells.dplay.get()?;
        let left = crate::net::dp_objects::release(id);
        self.cells.dplay.clear();
        Some(left)
    }

    /// The lobby object released and forgotten: the references it has left, or none when
    /// there was no object.
    pub(super) fn release_lobby(&self) -> Option<u32> {
        let id = self.cells.lobby.get()?;
        let left = crate::net::dp_objects::release(id);
        self.cells.lobby.clear();
        Some(left)
    }

    /// The session closed if one is open.
    pub(super) fn close_session(&self) {
        if self.cells.session_open.swap(false, Ordering::Relaxed) {
            crate::net::dp_objects::close(self.dplay());
        }
    }

    /// The session is open.
    pub(super) fn mark_session_open(&self) {
        self.cells.session_open.store(true, Ordering::Relaxed);
    }

    // ---- the session's description ----

    /// The session description as it stands now.
    pub(super) fn session_desc(&self) -> Desc {
        self.lock_desc().clone()
    }

    /// The session description with `name` (up to its NUL) as its name.
    pub(super) fn session_desc_named(&self, name: &[u8]) -> Desc {
        let mut desc = self.session_desc();
        desc.name = crate::net::dp_objects::name_text(name);
        desc
    }

    /// The session description changed by `change`, under its lock.
    pub(super) fn update_session_desc(&self, change: impl FnOnce(&mut Desc)) {
        change(&mut self.lock_desc());
    }

    /// The session description emptied.
    pub(super) fn clear_session_desc(&self) {
        *self.lock_desc() = EMPTY_DESC;
    }

    fn lock_desc(&self) -> std::sync::MutexGuard<'_, Desc> {
        self.cells
            .session_desc
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The machine's name as a hosted session is opened with it.
    pub fn host_name(&self) -> &SharedBytes<64> {
        &self.cells.host_name
    }

    // ---- the lists ----

    /// The connections listed.
    pub fn connections(&self) -> &Dword {
        &self.cells.connections
    }

    /// The sessions listed.
    pub fn sessions(&self) -> &Dword {
        &self.cells.sessions
    }

    /// The network's memory list the tables are counted on.
    pub fn memory(&self) -> &[Dword; 4] {
        &self.cells.memory
    }

    /// The connection and session tables.
    pub fn tables(&self) -> &Owned<NetTables> {
        &self.tables
    }

    /// The tables taken (counted on the memory list) and both counts 0.
    pub(super) fn take_tables(&self) -> Result<(), Refused> {
        crate::net::tables::take(self)?;
        self.cells.connections.set(0);
        self.cells.sessions.set(0);
        Ok(())
    }

    /// The tables given back and the counts 0. The memory list is freed by the caller.
    pub(super) fn give_back_tables(&self) {
        self.tables.give_back();
        self.cells.connections.set(0);
        self.cells.sessions.set(0);
    }

    // ---- the address being built ----

    /// One more element of the compound address.
    pub(super) fn push_element(&self, element: Element) {
        self.elements
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(element);
    }

    /// No elements.
    pub(super) fn clear_elements(&self) {
        self.elements
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    /// The elements added.
    pub fn elements(&self) -> Vec<Element> {
        self.elements
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl Drop for Link {
    /// What is still held is released: the DirectPlay object, then the lobby.
    fn drop(&mut self) {
        self.release_dplay();
        self.release_lobby();
    }
}
