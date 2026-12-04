//! The network link: the transport this machine holds, its player and the group the messages go
//! to, the session description it opens, and the connection and session lists with the address
//! being built. `Link` owns the transport: every release goes through it, and what is still held
//! when it is dropped is released then. The receiving thread reaches the transport and the ids
//! through shared cells, and the session description behind a lock.

use crate::errors::Refused;
use crate::memory::SharedList;
use crate::memory::owned::Owned;
use crate::net::shared_bytes::SharedBytes;
use crate::net::shared_id::SharedId;
use crate::net::tables::NetTables;
use crate::net::transport::Transport;
use rc2k_core::net::address::Element;
use rc2k_core::net::ids::{GroupId, PlayerId, Target};
use rc2k_core::net::protocol::Desc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// How many connections or sessions are listed, which the receiving thread's enumeration of
/// sessions counts as the game's thread counts the connections.
pub struct ListedCount(AtomicU32);

impl ListedCount {
    const fn new() -> Self {
        Self(AtomicU32::new(0))
    }

    pub fn get(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, count: u32) {
        self.0.store(count, Ordering::Relaxed);
    }
}

/// The link's cells, shared with the receiving thread.
pub struct LinkCells {
    /// The network's memory list the tables are counted on.
    memory: SharedList,
    /// The connections listed.
    connections: ListedCount,
    /// The sessions listed.
    sessions: ListedCount,
    /// A session is open.
    session_open: AtomicBool,
    /// This player's id.
    player_id: SharedId<PlayerId>,
    /// The group the messages go to.
    send_group: SharedId<GroupId>,
    /// The transport (none until it is made, and again once it is released).
    transport: Mutex<Option<Arc<Transport>>>,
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
                memory: SharedList::empty(),
                connections: ListedCount::new(),
                sessions: ListedCount::new(),
                session_open: AtomicBool::new(false),
                player_id: SharedId::none(),
                send_group: SharedId::none(),
                transport: Mutex::new(None),
                host_name: SharedBytes::new([0; 64]),
                session_desc: Mutex::new(EMPTY_DESC),
            },
            tables: Owned::new("no network lists"),
            elements: Mutex::new(Vec::new()),
        }
    }

    // ---- the transport ----

    fn lock_transport(&self) -> std::sync::MutexGuard<'_, Option<Arc<Transport>>> {
        self.cells
            .transport
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The transport, if one is made. What holds it past the link's releasing it finds its session
    /// closed.
    pub(crate) fn transport(&self) -> Option<Arc<Transport>> {
        self.lock_transport().clone()
    }

    /// The transport is made.
    pub(crate) fn has_transport(&self) -> bool {
        self.lock_transport().is_some()
    }

    /// A transport made and kept (a test's, hosted by it: the link releases it).
    pub(super) fn set_transport(&self, transport: Arc<Transport>) {
        *self.lock_transport() = Some(transport);
    }

    /// The transport's session closed and the transport forgotten: whether there was one.
    pub(super) fn release_transport(&self) -> bool {
        let Some(transport) = self.lock_transport().take() else {
            return false;
        };
        transport.close();
        true
    }

    /// This machine's player, if it has been made.
    pub(super) fn own_player(&self) -> Option<PlayerId> {
        self.cells.player_id.get()
    }

    pub(super) fn set_player_id(&self, id: PlayerId) {
        self.cells.player_id.set(id);
    }

    /// The group the messages go to, if it has been made or found.
    pub(super) fn send_group(&self) -> Option<GroupId> {
        self.cells.send_group.get()
    }

    pub(super) fn set_send_group(&self, group: GroupId) {
        self.cells.send_group.set(group);
    }

    /// Whom the game's messages go to: its group, else everyone.
    pub(super) fn send_target(&self) -> Target {
        self.send_group().map_or(Target::Everyone, Target::Group)
    }

    /// The session closed if one is open.
    pub(super) fn close_session(&self) {
        if self.cells.session_open.swap(false, Ordering::Relaxed)
            && let Some(transport) = self.transport()
        {
            transport.close();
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
        desc.name = crate::net::transport::name_text(name);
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
    pub fn connections(&self) -> &ListedCount {
        &self.cells.connections
    }

    /// The sessions listed.
    pub fn sessions(&self) -> &ListedCount {
        &self.cells.sessions
    }

    /// The network's memory list the tables are counted on.
    pub fn memory(&self) -> &SharedList {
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
    /// What is still held is released: the transport.
    fn drop(&mut self) {
        self.release_transport();
    }
}
