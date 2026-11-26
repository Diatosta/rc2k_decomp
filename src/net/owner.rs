//! The network's variables in one struct, handed by reference to the code that uses them. The
//! receiving thread reads and writes `vars` concurrently (its cells stay
//! atomic); the players' inboxes sit behind their own lock; `main` (this machine's settings, the
//! address being built, the session joined and each network screen's state) and the button
//! belong to the game thread.

use crate::memory::session::GameThread;
use crate::net::link::Link;
use crate::net::store::{
    AddressVars, Button, Inboxes, JoinedVars, LobbyScreen, NetMain, NetShared, SessionsScreen,
    SettingsScreen, SetupVars,
};

/// The network's state.
pub struct Net {
    /// The network's variables the receiving thread shares (sessions, players, DirectPlay
    /// objects, chat).
    pub vars: NetShared,
    /// The DirectPlay objects, the session being opened and the lists of connections and
    /// sessions.
    pub link: Link,
    /// The players' inboxes of race messages, under the received messages' lock.
    pub inboxes: Inboxes,
    /// The variables the game's thread alone reaches.
    pub main: GameThread<NetMain>,
    /// The lobby button being drawn (the game thread's).
    pub button: GameThread<Button>,
    /// Whether a network game is on, this machine's car and the players' count: the race side
    /// and the drawing threads read it too.
    pub race_slot: rc2k_core::net::net_race::NetRaceSlot,
    /// Chat messages the receiving thread took, as (author's id, text with its NUL), until the game's
    /// thread adds them to the chat (`net::drain_chat`): measuring a line needs the fonts, which
    /// only the game's thread reaches.
    chat_waiting: std::sync::Mutex<Vec<WaitingChat>>,
    /// The host's count of the chat lines it has ordered (the next line's number).
    chat_sequence: std::sync::atomic::AtomicU32,
    /// Held while the list of players is rewritten (`net::list_players`) and while the
    /// receiving thread handles a message of a player, so that neither meets the other's
    /// half-made list. Taken before the received messages' lock, never inside it.
    roster: std::sync::Mutex<()>,
}

/// The chat messages kept waiting for the game's thread (far more than a lobby's eight lines).
const CHAT_WAITING_MOST: usize = 64;

/// A chat message the receiving thread took.
pub struct WaitingChat {
    /// The author's DirectPlay id (its place in the list may change before the line is added).
    pub author: u32,
    /// The text with its NUL.
    pub text: Vec<u8>,
    /// The host's number for the line when the host ordered it (a joiner's lines all carry
    /// one); none for a line sent to the host, which orders it when it adds it.
    pub sequence: Option<u32>,
}

impl Net {
    pub const fn new() -> Self {
        Net {
            vars: NetShared::new(),
            link: Link::new(),
            inboxes: Inboxes::new(),
            main: GameThread::new(NetMain::new()),
            button: GameThread::new(Button::new()),
            race_slot: rc2k_core::net::net_race::NetRaceSlot::new(),
            chat_waiting: std::sync::Mutex::new(Vec::new()),
            chat_sequence: std::sync::atomic::AtomicU32::new(0),
            roster: std::sync::Mutex::new(()),
        }
    }

    /// A chat message from the player with DirectPlay id `author`, waiting for the game's thread. The game's thread takes them
    /// only in the lobby: past `CHAT_WAITING_MOST` the oldest are dropped, so that a machine that
    /// sends lines all through a race cannot fill this one's memory.
    ///
    /// The text's control bytes are dropped (the NUL that ends it stays): the text engine reads
    /// them as commands that move the pen or name glyphs, so a line sent by another machine
    /// could make a line measure as negative or point past the font's glyphs, which ends the game
    /// on every machine that shows it. This machine's own typing never makes them.
    pub(super) fn queue_chat(&self, author: u32, mut text: Vec<u8>, sequence: Option<u32>) {
        text.retain(|&b| b >= 0x20 || b == 0);
        let mut waiting = self
            .chat_waiting
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if waiting.len() >= CHAT_WAITING_MOST {
            waiting.remove(0);
        }
        waiting.push(WaitingChat {
            author,
            text,
            sequence,
        });
    }

    /// The place in the list of players of the player with DirectPlay id `id`; none when no
    /// listed player has it (it has left).
    pub fn place_of(&self, id: u32) -> Result<Option<u32>, crate::errors::Refused> {
        for n in 0..self.race_slot.players() {
            if self.vars.player_block(n)?.id.get() == id {
                return Ok(Some(n));
            }
        }
        Ok(None)
    }

    /// Takes the roster's lock (see the field).
    pub(super) fn lock_roster(&self) -> std::sync::MutexGuard<'_, ()> {
        self.roster
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The number for the next line the host orders.
    pub(super) fn next_chat_sequence(&self) -> u32 {
        self.chat_sequence
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// The waiting chat messages in the order they came, none left waiting.
    pub(crate) fn take_waiting_chat(&self) -> Vec<WaitingChat> {
        std::mem::take(
            &mut *self
                .chat_waiting
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    /// Takes the received messages' lock: the players' inboxes and the chat's texts are read and
    /// written under it. It is not reentrant: the guard is passed down to what needs the inboxes.
    pub fn lock_received(&self) -> std::sync::MutexGuard<'_, [rc2k_core::net::inbox::Inbox; 8]> {
        self.inboxes.lock()
    }

    /// The network settings screen's state.
    pub fn settings(&self) -> &SettingsScreen {
        &self.main.get().settings
    }

    /// The sessions list screen's state.
    pub fn sessions(&self) -> &SessionsScreen {
        &self.main.get().sessions
    }

    /// This machine's network settings.
    pub fn setup(&self) -> &SetupVars {
        &self.main.get().setup
    }

    /// The address being built.
    pub fn address(&self) -> &AddressVars {
        &self.main.get().address
    }

    /// The lobby screen's state.
    pub fn lobby(&self) -> &LobbyScreen {
        &self.main.get().lobby
    }

    /// The session joined.
    pub fn joined(&self) -> &JoinedVars {
        &self.main.get().joined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards the waiting chat: only the newest `CHAT_WAITING_MOST` lines are kept, in order.
    #[test]
    fn a_flood_of_chat_lines_keeps_only_the_newest() {
        let net: Box<Net> = Box::new(Net::new());
        for n in 0..CHAT_WAITING_MOST as u32 + 40 {
            net.queue_chat(n, vec![b'x', 0], None);
        }
        let waiting = net.take_waiting_chat();
        assert_eq!(waiting.len(), CHAT_WAITING_MOST);
        assert_eq!(waiting[0].author, 40);
        assert_eq!(
            waiting.last().map(|w| w.author),
            Some(CHAT_WAITING_MOST as u32 + 39)
        );
        assert!(net.take_waiting_chat().is_empty());
    }

    /// Guards the chat against the text engine's control bytes sent by another machine.
    #[test]
    fn a_received_line_keeps_no_control_bytes() {
        let net: Box<Net> = Box::new(Net::new());
        net.queue_chat(1, b"a\x0e\xffb\x1f\xffc\n\x01d\0".to_vec(), None);
        let waiting = net.take_waiting_chat();
        assert_eq!(waiting[0].text, b"a\xffb\xffcd\0");
    }
}
