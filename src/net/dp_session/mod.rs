//! The network sessions under the game's transport (`net::transport`), over a protocol of its
//! own (its calls and messages are shaped as DirectPlay's were).
//!
//! - A session's host keeps it: its description, the players (the host is machine 1, each joined
//!   machine the next number) and the groups. Every change is the host's to make: the others ask
//!   it, and it sends each change to every machine. Messages go to the host, which hands them to
//!   their addressees (a player, a group's players, or all; never back to the sender).
//! - Machines talk over TCP to the host's port; a session is found by a UDP probe to the same
//!   port (to the address asked, or broadcast and to this machine), which the host answers with
//!   its description.
//! - Others' doings come as DirectPlay system messages (a player or group made or gone, a player
//!   added to or removed from a group, a player's data set); the session is lost when the host's
//!   connection ends (the host does not pass to another machine).
//!
//! Nothing here knows the game: it is tested on its own over loopback.

use crate::platform::sync::Event;
use std::collections::{HashMap, VecDeque};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

mod discovery;
mod host;
mod link;
mod mods;
mod peer;
mod stage;
#[cfg(test)]
mod tests;
pub(crate) mod wire;

pub use discovery::{find_sessions, session_address};
use link::Link;
use rc2k_core::net::error::NetError;
use rc2k_core::net::ids::{GroupId, PlayerId, Target};
use rc2k_core::net::protocol::*;
pub use rc2k_core::net::protocol::{Desc, Group, Id, MESSAGE_MOST, Player, World};

/// A machine that takes no more for this long has its connection ended (each has a thread
/// that reads whatever comes, so a machine busy loading does not stop reading).
const WRITE_WAIT: Duration = Duration::from_secs(5);
/// A joined machine hears from the host at least once a second (its pings); one that has heard
/// nothing for this long has lost the host, as when the connection ends.
const HOST_SILENCE: Duration = Duration::from_secs(30);
#[cfg(test)]
pub use wire::Pipe;
pub use wire::Wire;

#[cfg(steam_support)]
/// The protocol's version as text (Steam lobbies carry it, so that only machines of the same
/// version are listed).
pub fn protocol_tag() -> &'static str {
    std::str::from_utf8(MAGIC).unwrap_or("")
}

/// DirectPlay's TCP/IP port, when the game gives none.
pub const DEFAULT_PORT: u16 = 47624;

// The session's flags the host looks at.
pub const DPSESSION_NEWPLAYERSDISABLED: u32 = 0x1;
pub const DPSESSION_JOINDISABLED: u32 = 0x20;
/// The session is locked by a password (DirectPlay's own flag), shown in the session list.
pub const DPSESSION_PASSWORDREQUIRED: u32 = 0x400;

/// What a host tells and gives the machines about its mods (`rc2k_core::net::mod_sync`); the
/// session only carries the bytes.
pub trait ModsHost: Send + Sync {
    /// The host's offer, as `mod_sync::Offer::encode` makes it.
    fn offer(&self) -> Vec<u8>;
    /// The bundle (`mod_sync::encode_bundle`) of the mod `id`, when it is one the host offers.
    fn bundle(&self, id: &str) -> Option<Vec<u8>>;
}

/// Mods' transfers the host makes at once: the others wait for their turn (for as long as their
/// machine stays: a transfer over a slow line can take many minutes, and a machine that takes
/// nothing more is cut by its writer, which frees its place).
const TRANSFERS_MOST: usize = 2;

/// A mod this machine asked the host for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModArrival {
    /// Not all of it has come.
    Waiting,
    /// All of its bundle.
    Arrived(Vec<u8>),
    /// The host does not send it.
    Unavailable,
}

/// A message for this machine's players, as the wire numbers it: from a player or 0 (a system
/// message), to the player it is for.
#[derive(Clone, Debug, PartialEq)]
pub struct Incoming {
    pub from: Id,
    pub to: Id,
    pub data: Vec<u8>,
}

/// A message taken by the program: its sender (none: the session itself, a system message), the
/// player it is for (none: no player of this machine is left to name) and its bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub from: Option<PlayerId>,
    pub to: Option<PlayerId>,
    pub data: Vec<u8>,
}

impl From<Incoming> for Packet {
    fn from(m: Incoming) -> Packet {
        Packet {
            from: PlayerId::new(m.from),
            to: PlayerId::new(m.to),
            data: m.data,
        }
    }
}

// ---- a session ----

struct Shared {
    world: World,
    queue: VecDeque<Incoming>,
    /// This machine's players' events.
    events: HashMap<Id, Option<Event>>,
    /// What the host answered each request with (the id of what it made, 0 for nothing).
    replies: HashMap<u32, Result<Id, NetError>>,
    next_request: u32,
    next_id: Id,
    next_machine: u32,
    lost: bool,
    /// Why the host's connection ended, when its transport tells.
    lost_why: Option<String>,
    /// A message has been dropped (told once in the log).
    dropped: bool,
    /// Each machine's round trip to the host in ms, a moving average: measured by the host,
    /// told by it to every machine.
    pings: HashMap<u32, u32>,
    /// Each machine's latest round trip in ms, as told with the averages.
    trips: HashMap<u32, u32>,
    /// The host's pings each machine has not answered yet (their stamps, oldest first, at most
    /// `PINGS_OUTSTANDING_MOST`): a `PONG` counts only for one of these.
    pings_outstanding: HashMap<u32, Vec<u32>>,
    /// A joined machine: the host's offer of mods, when it has come.
    host_offer: Option<Vec<u8>>,
    /// A joined machine: the mods asked for and the pieces that have come.
    receiving: rc2k_core::net::mod_sync::Receiving,
    /// A joined machine: the mods that have come whole, and those the host does not send.
    arrived: HashMap<String, Vec<u8>>,
    unavailable: Vec<String>,
    /// A joined machine: why the mods being sent were given up.
    mods_failure: Option<String>,
    /// The host: the machines a mod is being sent to.
    transferring: std::collections::HashSet<u32>,
    /// The host: the mods each machine has asked for since it joined (at most the offer's). A mod
    /// is sent once to a connection; a machine that needs it again joins again.
    mods_asked: HashMap<u32, Vec<String>>,
}

impl Shared {
    /// A message for the program, unless too long to take or too many wait.
    fn wait(&mut self, m: Incoming) {
        if m.data.len() <= MESSAGE_MOST && self.queue.len() < WAITING_MOST {
            self.queue.push_back(m);
        } else if !self.dropped {
            self.dropped = true;
            crate::program_log::log(&format!(
                "net: dropping messages from another machine ({} bytes, {} waiting)",
                m.data.len(),
                self.queue.len()
            ));
        }
    }
}

pub struct Session {
    me: u32,
    /// The host's waits (pings, a wrong password's answer).
    pace: Pace,
    shared: Mutex<Shared>,
    answered: Condvar,
    /// Set when the session closes; the host's ping thread waits on it.
    stop: Arc<Closing>,
    /// The host's listening socket, as a connection from here reaches it: `close` connects to
    /// wake the thread blocked accepting.
    listener_at: Mutex<Option<std::net::SocketAddr>>,
    /// The host: each joined machine's connection. A joined machine: the host's (as 1).
    links: Mutex<HashMap<u32, Arc<Link>>>,
    port: u16,
    /// When the session began: the clock the host's pings are stamped with.
    started: Instant,
    /// The host's connections open.
    connections: AtomicUsize,
    /// The host's password, as its salt and the key made from it (never the password).
    lock: Option<Lock>,
    /// What the connection's kind keeps while the session is open (the Steam lobby and its
    /// listening socket); dropped when the session closes.
    held: Mutex<Option<Box<dyn std::any::Any + Send>>>,
    /// The host: what it tells of its mods and sends of them (none: no mods).
    mods_host: Mutex<Option<Arc<dyn ModsHost>>>,
    /// A joined machine: a text that names the host (its address), which the mods it sent are
    /// kept under.
    host_key: Mutex<String>,
    /// What the session races on (a stage of a mod, a course a program builds): the host's choice,
    /// or what the host last told a joined machine.
    stage: Mutex<stage::Told>,
    /// The host: the mods being sent now.
    transfers: Mutex<usize>,
    transfer_turn: Condvar,
}

/// The host's own waits, which the tests shorten.
#[derive(Clone, Copy)]
struct Pace {
    /// How often the host measures the round trip to each machine.
    ping_every: Duration,
    /// How long a wrong password waits before it is answered: guesses cost this each.
    wrong_guess: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Pace {
            ping_every: Duration::from_secs(1),
            wrong_guess: Duration::from_secs(1),
        }
    }
}

#[cfg(test)]
impl Pace {
    /// Waits of a few milliseconds.
    fn quick() -> Self {
        Pace {
            ping_every: Duration::from_millis(20),
            wrong_guess: Duration::from_millis(5),
        }
    }
}

/// Whether a session has closed, and a wait that a closing cuts short.
#[derive(Default)]
struct Closing {
    closed: Mutex<bool>,
    changed: Condvar,
}

impl Closing {
    fn is_set(&self) -> bool {
        *self
            .closed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn set(&self) {
        *self
            .closed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        self.changed.notify_all();
    }

    /// Waits up to `time` for the closing; whether it has happened.
    fn wait(&self, time: Duration) -> bool {
        let closed = self
            .closed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *self
            .changed
            .wait_timeout_while(closed, time, |closed| !*closed)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
    }
}

/// What a locked session's host keeps of its password.
struct Lock {
    salt: [u8; rc2k_core::net::password::SALT_LEN],
    key: [u8; rc2k_core::net::password::KEY_LEN],
}

impl Session {
    fn new(me: u32, world: World, port: u16, lock: Option<Lock>) -> Arc<Session> {
        Session::new_paced(me, world, port, lock, Pace::default())
    }

    fn new_paced(me: u32, world: World, port: u16, lock: Option<Lock>, pace: Pace) -> Arc<Session> {
        Arc::new(Session {
            pace,
            me,
            shared: Mutex::new(Shared {
                world,
                queue: VecDeque::new(),
                events: HashMap::new(),
                replies: HashMap::new(),
                next_request: 1,
                next_id: 0x0010_0001,
                next_machine: 2,
                lost: false,
                lost_why: None,
                dropped: false,
                pings: HashMap::new(),
                trips: HashMap::new(),
                pings_outstanding: HashMap::new(),
                host_offer: None,
                receiving: Default::default(),
                arrived: HashMap::new(),
                unavailable: Vec::new(),
                mods_failure: None,
                transferring: Default::default(),
                mods_asked: HashMap::new(),
            }),
            answered: Condvar::new(),
            stop: Arc::new(Closing::default()),
            listener_at: Mutex::new(None),
            links: Mutex::new(HashMap::new()),
            connections: AtomicUsize::new(0),
            lock,
            held: Mutex::new(None),
            mods_host: Mutex::new(None),
            host_key: Mutex::new(String::new()),
            stage: Mutex::new(stage::Told::default()),
            transfers: Mutex::new(0),
            transfer_turn: Condvar::new(),
            started: Instant::now(),
            port,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn is_host(&self) -> bool {
        self.me == 1
    }

    // ---- what DirectPlay's methods do ----

    /// A player made, with `event` signalled when a message comes for it.
    pub fn create_player(
        &self,
        name: &str,
        data: &[u8],
        event: Option<Event>,
    ) -> Result<PlayerId, NetError> {
        let id = self.ask(Op::CreatePlayer(name.into(), data.into()))?;
        let player = PlayerId::new(id).ok_or(NetError::InvalidPlayer)?;
        self.lock().events.insert(id, event);
        Ok(player)
    }

    pub fn create_group(&self, name: &str, data: &[u8]) -> Result<GroupId, NetError> {
        let id = self.ask(Op::CreateGroup(name.into(), data.into()))?;
        GroupId::new(id).ok_or(NetError::InvalidGroup)
    }

    pub fn add_to_group(&self, group: GroupId, player: PlayerId) -> Result<(), NetError> {
        self.ask(Op::AddToGroup(group.get(), player.get()))
            .map(|_| ())
    }

    pub fn remove_from_group(&self, group: GroupId, player: PlayerId) -> Result<(), NetError> {
        self.ask(Op::RemoveFromGroup(group.get(), player.get()))
            .map(|_| ())
    }

    pub fn set_player_data(&self, player: PlayerId, data: &[u8]) -> Result<(), NetError> {
        self.ask(Op::SetPlayerData(player.get(), data.into()))
            .map(|_| ())
    }

    pub fn set_desc(&self, desc: Desc) -> Result<(), NetError> {
        self.ask(Op::SetDesc(desc)).map(|_| ())
    }

    /// The host's player (the first player the host made), when the session has one.
    pub fn host_player(&self) -> Option<PlayerId> {
        self.lock()
            .world
            .players
            .iter()
            .find(|(_, p)| p.machine == 1)
            .and_then(|(&id, _)| PlayerId::new(id))
    }

    /// Whether `player` is on the host's machine (none: no such player).
    pub fn on_host(&self, player: PlayerId) -> Option<bool> {
        Some(self.lock().world.players.get(&player.get())?.machine == 1)
    }

    /// The round trip to the host in ms (a moving average) of the machine that `player` is on, as
    /// the host has measured it: none for the host's own players, and while none has been
    /// measured yet.
    pub fn ping_of(&self, player: PlayerId) -> Option<u32> {
        let s = self.lock();
        let machine = s.world.players.get(&player.get())?.machine;
        if machine == 1 {
            return None;
        }
        s.pings.get(&machine).copied()
    }

    /// The latest round trip to the host and the average of them, in ms, of the machine that
    /// `player` is on (none as for `ping_of`).
    pub fn round_trip_of(&self, player: PlayerId) -> Option<(u32, u32)> {
        let s = self.lock();
        let machine = s.world.players.get(&player.get())?.machine;
        if machine == 1 {
            return None;
        }
        Some((*s.trips.get(&machine)?, *s.pings.get(&machine)?))
    }

    pub fn world(&self) -> World {
        self.lock().world.clone()
    }

    /// A message from this machine's player `from`.
    pub fn send(&self, from: PlayerId, to: Target, data: &[u8]) -> Result<(), NetError> {
        {
            let s = self.lock();
            if s.lost {
                return Err(NetError::SessionLost);
            }
            if s.world
                .players
                .get(&from.get())
                .is_none_or(|p| p.machine != self.me)
            {
                return Err(NetError::InvalidPlayer);
            }
        }
        let (from, to) = (from.get(), to.wire());
        let data = &*crate::remote::mangled(data);
        if self.is_host() {
            self.route(from, to, data.to_vec());
        } else {
            self.to_machine(1, &W::default().u8(SEND).u32(from).u32(to).bytes(data).0);
        }
        Ok(())
    }

    /// The first message waiting, taken (none waiting: `None`). Every message that waits fits
    /// `MESSAGE_MOST`: longer ones are dropped on arrival.
    pub fn receive(&self) -> Option<Packet> {
        self.lock().queue.pop_front().map(Packet::from)
    }

    /// The host puts the machine of `player` out of the session: it is told, its connection ends
    /// and its players go with it as when it leaves. `AccessDenied` on a machine that is not the
    /// host, `InvalidPlayer` for a player that is none, or this machine's own.
    pub fn kick(&self, player: PlayerId) -> Result<(), NetError> {
        if !self.is_host() {
            return Err(NetError::AccessDenied);
        }
        let machine = self
            .lock()
            .world
            .players
            .get(&player.get())
            .map(|p| p.machine);
        let Some(machine) = machine.filter(|&m| m != self.me) else {
            return Err(NetError::InvalidPlayer);
        };
        let links = self
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(link) = links.get(&machine) {
            // Ends the machine's reader, which removes its players.
            link.send_last(&[KICKED]);
        }
        Ok(())
    }

    #[cfg(steam_support)]
    /// Keeps `what` until the session closes.
    pub fn hold(&self, what: Box<dyn std::any::Any + Send>) {
        *self
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(what);
    }

    pub fn close(&self) {
        self.stop.set();
        let listener_at = self
            .listener_at
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(at) = listener_at {
            // The accepting thread sees the session closed and ends.
            let _ = std::net::TcpStream::connect_timeout(&at, Duration::from_millis(200));
        }
        let links = std::mem::take(
            &mut *self
                .links
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        // Each machine is told the session is over and cut after it, a stalled one given what is
        // left of one second in all.
        let until = Instant::now() + Duration::from_secs(1);
        for link in links.values() {
            link.send_last(&[BYE]);
        }
        for link in links.values() {
            link.wait_sent(until.saturating_duration_since(Instant::now()));
        }
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
    }
}
