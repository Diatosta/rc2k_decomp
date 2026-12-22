//! The session's carrying of the host's mods: the host tells each machine that joins its offer
//! and sends, in pieces, the mods a machine asks for; a joined machine puts the pieces together
//! under the limits of `rc2k_core::net::mod_sync`. What the bytes mean is the program's
//! (`net::mods_online`).

use super::*;
use rc2k_core::net::mod_sync;

impl Session {
    /// The host keeps `host` as what it tells and sends of its mods, and tells it to the machines
    /// already joined.
    pub fn set_mods_host(&self, host: Arc<dyn ModsHost>) {
        let frame = W::default().u8(MODS).bytes(&host.offer()).0;
        *self
            .mods_host
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(host);
        let machines: Vec<u32> = self
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .keys()
            .copied()
            .collect();
        for machine in machines {
            self.to_machine(machine, &frame);
        }
    }

    /// A joined machine notes the text that names its host.
    pub fn set_host_key(&self, key: &str) {
        *self
            .host_key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = key.to_owned();
    }

    /// The text that names the host this machine joined (empty for a host).
    pub fn host_key(&self) -> String {
        self.host_key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The frame that tells a machine the host's offer, when the host has mods to tell of (a
    /// host that has none tells an empty offer: a machine waits for the word).
    pub(super) fn mods_frame(&self) -> Option<Vec<u8>> {
        let host = self
            .mods_host
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()?;
        Some(W::default().u8(MODS).bytes(&host.offer()).0)
    }

    /// Whether the session has been lost (the host is gone).
    pub fn is_lost(&self) -> bool {
        self.lock().lost
    }

    /// A joined machine: the host's offer, once it has come.
    pub fn host_offer(&self) -> Option<Vec<u8>> {
        self.lock().host_offer.clone()
    }

    /// A joined machine asks the host to send the mods `ids` (of its offer).
    pub fn want_mods(&self, ids: &[String]) {
        if self.is_host() || ids.is_empty() {
            return;
        }
        {
            let mut s = self.lock();
            s.receiving.ask(ids);
            s.mods_failure = None;
        }
        let mut w = W::default().u8(MOD_WANT).u32(ids.len() as u32);
        for id in ids {
            w = w.str(id);
        }
        self.to_machine(1, &w.0);
    }

    /// A joined machine: what has come of the mod `id`. A mod that has arrived is given once.
    pub fn mod_arrival(&self, id: &str) -> ModArrival {
        let mut s = self.lock();
        if let Some(bytes) = s.arrived.remove(id) {
            return ModArrival::Arrived(bytes);
        }
        if s.unavailable.iter().any(|u| u == id) {
            return ModArrival::Unavailable;
        }
        ModArrival::Waiting
    }

    /// A joined machine: the bytes that have come of the mods asked for and those announced.
    pub fn mods_progress(&self) -> (u64, u64) {
        self.lock().receiving.progress()
    }

    /// A joined machine: why what the host sent was given up (a piece the limits do not allow).
    pub fn mods_failure(&self) -> Option<String> {
        self.lock().mods_failure.clone()
    }

    /// A joined machine takes the host's `MODS` frame. One longer than a list of mods may be is not
    /// kept, and the player is told why the host's mods are given up.
    pub(super) fn take_mods_offer(&self, offer: Vec<u8>) {
        let mut s = self.lock();
        if offer.len() <= mod_sync::OFFER_BYTES_MOST {
            s.host_offer = Some(offer);
            return;
        }
        let why = format!(
            "the host's list of mods is {} bytes, more than the {} a list may be",
            offer.len(),
            mod_sync::OFFER_BYTES_MOST
        );
        crate::program_log::log(&format!("net: the host's mods are given up: {why}"));
        s.mods_failure = Some(why);
    }

    /// A joined machine takes a piece of a mod.
    pub(super) fn take_mod_piece(&self, id: &str, total: u32, offset: u32, piece: &[u8]) {
        let mut s = self.lock();
        if s.mods_failure.is_some() {
            return;
        }
        match s.receiving.piece(id, total, offset, piece) {
            Ok(()) => {
                if let Some(bytes) = s.receiving.take(id) {
                    s.arrived.insert(id.to_owned(), bytes);
                }
            }
            Err(why) => {
                crate::program_log::log(&format!("net: the host's mods are given up: {}", why.0));
                s.mods_failure = Some(why.0);
            }
        }
    }

    /// A joined machine is told the host does not send the mod `id`.
    pub(super) fn take_mod_unavailable(&self, id: &str) {
        let mut s = self.lock();
        if s.unavailable.len() < mod_sync::MODS_MOST && !s.unavailable.iter().any(|u| u == id) {
            s.unavailable.push(id.to_owned());
        }
    }

    /// The host sends the mods `ids` to `machine`, on a thread of its own, one machine at a time
    /// and two machines at once at most (the others wait their turn).
    /// A mod the machine asked for before on this connection is not sent again: the machine is
    /// told the host does not send it.
    pub(super) fn send_mods(self: &Arc<Self>, machine: u32, ids: Vec<String>) {
        let Some(host) = self
            .mods_host
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
        else {
            return;
        };
        // Only mods of the offer are sent, each once: no thread is made for any other name.
        let offered: Vec<String> = match mod_sync::Offer::decode(&host.offer()) {
            Ok(offer) => offer
                .mods
                .iter()
                .map(|m| m.record.id.as_str().to_owned())
                .collect(),
            Err(why) => {
                // The host's own list: no mod of it can be told from any other name, so none is sent.
                crate::program_log::log(&format!(
                    "net: no mod is sent to machine {machine}: the host's own list is not read: {why}"
                ));
                return;
            }
        };
        let mut wanted: Vec<String> = Vec::new();
        for id in ids {
            if offered.contains(&id) && !wanted.contains(&id) {
                wanted.push(id);
            }
        }
        if wanted.is_empty() {
            return;
        }
        let again: Vec<String> = {
            let mut s = self.lock();
            if !s.transferring.insert(machine) {
                // One at a time: what a machine asks for while it is being sent to is passed over.
                return;
            }
            // Each mod once to a connection: a machine cannot keep the host reading and sending
            // the same mods for as long as it likes.
            let asked = s.mods_asked.entry(machine).or_default();
            let (again, new): (Vec<String>, Vec<String>) =
                wanted.into_iter().partition(|id| asked.contains(id));
            asked.extend(new.iter().cloned());
            wanted = new;
            if wanted.is_empty() {
                s.transferring.remove(&machine);
            }
            again
        };
        if !again.is_empty() {
            crate::program_log::log(&format!(
                "net: machine {machine} asked again for {}: a mod is sent once to a connection",
                again.join(", ")
            ));
            let link = self
                .links
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&machine)
                .cloned();
            if let Some(link) = link {
                for id in &again {
                    link.send(&W::default().u8(MOD_UNAVAILABLE).str(id).0);
                }
            }
        }
        if wanted.is_empty() {
            return;
        }
        let session = self.clone();
        std::thread::spawn(move || {
            /// Takes the machine off the list of those being sent to when the thread ends, a
            /// panic in the host's bundle included (else the machine is never sent to again).
            struct Done(Arc<Session>, u32);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.lock().transferring.remove(&self.1);
                }
            }
            let done = Done(session, machine);
            done.0.send_mods_now(machine, &wanted, &*host);
        });
    }

    fn send_mods_now(&self, machine: u32, ids: &[String], host: &dyn ModsHost) {
        for id in ids.iter().take(mod_sync::MODS_MOST) {
            if !self.wait_turn(machine) {
                return;
            }
            /// Gives the turn back when the mod is sent or given up, a panic in the host's
            /// bundle included (else two such panics would leave no turn for any machine).
            struct Turn<'a>(&'a Session);
            impl Drop for Turn<'_> {
                fn drop(&mut self) {
                    *self
                        .0
                        .transfers
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) -= 1;
                    self.0.transfer_turn.notify_one();
                }
            }
            let turn = Turn(self);
            let sent = self.send_one_mod(machine, id, host);
            drop(turn);
            if !sent {
                return;
            }
        }
    }

    /// Waits for one of the host's places to send a mod; false when the session closes or
    /// `machine` has gone.
    fn wait_turn(&self, machine: u32) -> bool {
        let mut busy = self
            .transfers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *busy >= TRANSFERS_MOST {
            let gone = !self
                .links
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .contains_key(&machine);
            if gone || self.stop.is_set() {
                return false;
            }
            busy = self
                .transfer_turn
                .wait_timeout(busy, Duration::from_millis(200))
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        *busy += 1;
        true
    }

    /// One mod's pieces to `machine`; false when the machine is gone.
    fn send_one_mod(&self, machine: u32, id: &str, host: &dyn ModsHost) -> bool {
        let links = self
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // The queue is the machine's own thread's; the lock is not held while sending.
        let Some(link) = links.get(&machine).cloned() else {
            return false;
        };
        drop(links);
        let Some(bundle) = host.bundle(id) else {
            link.send(&W::default().u8(MOD_UNAVAILABLE).str(id).0);
            return true;
        };
        for (at, len) in mod_sync::pieces(bundle.len()) {
            let frame = W::default()
                .u8(MOD_DATA)
                .str(id)
                .u32(bundle.len() as u32)
                .u32(at as u32)
                .bytes(&bundle[at..at + len])
                .0;
            if !link.send_bulk(&frame, &self.stop) {
                return false;
            }
        }
        true
    }
}
