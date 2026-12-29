//! The game's network transport: what the lobby and the race ask of a connection, as plain
//! calls with typed ids and results, over the sessions of `net::dp_session` (the project's own
//! protocol over TCP, or over Steam's relay).
//!
//! - A transport is given a connection (`initialize`: TCP/IP with the host sessions are looked
//!   for at and the port, 47624 unless given, or Steam), then `open`s a session: hosts one or
//!   joins one that `sessions` has heard. Sessions are found with a probe to the given host,
//!   or to the network's broadcast and this machine; a full or closed one is left out when
//!   asked.
//! - Players and groups (create, add, remove, list, data), the session's description, `send`,
//!   `receive` and `close`.
//! - The connections that can be chosen (`Transport::connections`) and the compound addresses
//!   that name one (`rc2k_core::net::address`) need no transport.

use crate::net::dp_session::{DEFAULT_PORT, Desc, Packet, Session, find_sessions, session_address};
use crate::platform::sync::Event;
use rc2k_core::net::address::{
    self, AID_INET, AID_INET_PORT, AID_SERVICE_PROVIDER, Element, Guid, SP_TCPIP,
};
use rc2k_core::net::error::NetError;
use rc2k_core::net::ids::{GroupId, PlayerId, Target};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};

/// What sessions are found and made through.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Connection {
    /// TCP/IP: the host sessions are looked for at (empty: the network's broadcast and this
    /// machine) and the port.
    TcpIp {
        host: String,
        port: u16,
    },
    Steam,
}

#[derive(Default)]
struct State {
    /// None until `initialize`.
    connection: Option<Connection>,
    session: Option<Arc<Session>>,
}

/// Whether a session is hosted or joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Open {
    Host,
    Join,
}

/// A player or a group of a session, as listed: its id and its short name (the bytes with
/// their NUL).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Listed<Id> {
    pub id: Id,
    pub name: Vec<u8>,
}

/// A connection the player can choose: its service provider, the compound address that
/// names it and its name (the bytes with their NUL).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConnectionInfo {
    pub provider: Guid,
    pub address: Vec<u8>,
    pub name: Vec<u8>,
}

/// The machine's connection to a network game.
pub(crate) struct Transport {
    state: Mutex<State>,
}

/// A name's text up to its NUL (or its end), as characters: a session's machines may each have
/// their letters at other bytes.
pub(super) fn name_text(name: &[u8]) -> String {
    let n = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    rc2k_core::strings::letters::text_of(&name[..n])
}

/// A new instance GUID (random).
fn fresh_guid() -> Guid {
    use std::hash::{BuildHasher, Hasher};
    let mut g = [0u8; 16];
    for half in g.chunks_mut(8) {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
        );
        half.copy_from_slice(&h.finish().to_le_bytes());
    }
    g
}

/// The port the last attempt to host found held by another program (0: none).
static PORT_IN_USE: AtomicU16 = AtomicU16::new(0);

/// The port a failed attempt to host found in use, once.
pub(crate) fn take_port_in_use() -> Option<u16> {
    match PORT_IN_USE.swap(0, Ordering::Relaxed) {
        0 => None,
        port => Some(port),
    }
}

/// The connection an address names.
fn connection_of(parts: Vec<Element>) -> Connection {
    let (mut host, mut port, mut steam) = (String::new(), DEFAULT_PORT, false);
    for Element { kind, data } in parts {
        if kind == AID_SERVICE_PROVIDER && data.starts_with(&crate::net::steam::PROVIDER) {
            steam = true;
        } else if kind == AID_INET {
            host = String::from_utf8_lossy(&data)
                .trim_end_matches('\0')
                .to_string();
        } else if kind == AID_INET_PORT && data.len() >= 2 {
            let given = u16::from_le_bytes([data[0], data[1]]);
            if given != 0 {
                port = given;
            }
        }
    }
    if steam {
        Connection::Steam
    } else {
        Connection::TcpIp { host, port }
    }
}

impl Transport {
    pub(crate) fn new() -> Transport {
        Transport {
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The session, once one is open. A transport already released has none: the receiving
    /// thread ends a lost session (the host left) beside the lobby's frames, which then get
    /// the same answer as from a transport without a session.
    fn session(&self) -> Result<Arc<Session>, NetError> {
        self.lock().session.clone().ok_or(NetError::Uninitialized)
    }

    /// The session, for what goes beside the transport's own calls (the host's mods).
    pub(crate) fn open_session(&self) -> Option<Arc<Session>> {
        self.session().ok()
    }

    // ---- the connection ----

    /// The connection set from the compound `address` that names it (empty: none was built).
    pub(super) fn initialize(&self, address: &[u8]) -> Result<(), NetError> {
        let mut state = self.lock();
        if state.connection.is_some() {
            return Err(NetError::AlreadyInitialized);
        }
        if address.is_empty() {
            return Err(NetError::InvalidParams);
        }
        let connection = connection_of(address::elements(address::trimmed(address)));
        match &connection {
            Connection::Steam => crate::program_log::log("net: Steam connection"),
            Connection::TcpIp { host, port } => crate::program_log::log(&format!(
                "net: TCP/IP connection, host \"{host}\", port {port}"
            )),
        }
        state.connection = Some(connection);
        Ok(())
    }

    /// The connections that can be chosen: TCP/IP, then Steam when it is there.
    pub(super) fn connections() -> Vec<ConnectionInfo> {
        let named = |provider: Guid, name: &[u8]| ConnectionInfo {
            provider,
            address: address::compound(&[Element {
                kind: AID_SERVICE_PROVIDER,
                data: provider.to_vec(),
            }]),
            name: name.to_vec(),
        };
        let mut found = vec![named(
            SP_TCPIP,
            c"Internet TCP/IP Connection For DirectPlay".to_bytes_with_nul(),
        )];
        if crate::net::steam::available() {
            found.push(named(
                crate::net::steam::PROVIDER,
                crate::net::steam::CONNECTION_NAME,
            ));
        }
        found
    }

    // ---- sessions ----

    /// The sessions of `application` heard from the connection's host, a full or closed one
    /// left out when `available_only`.
    pub(super) fn sessions(
        &self,
        application: &Guid,
        available_only: bool,
    ) -> Result<Vec<Desc>, NetError> {
        let connection = self
            .lock()
            .connection
            .clone()
            .ok_or(NetError::Uninitialized)?;
        let heard: Vec<Desc> = match connection {
            Connection::Steam => crate::net::steam::lobbies(*application),
            Connection::TcpIp { host, port } => find_sessions(&host, port, *application)
                .into_iter()
                .map(|(d, _)| d)
                .collect(),
        };
        let closed = |d: &Desc| {
            d.flags & 0x21 != 0 || (d.max_players != 0 && d.current_players >= d.max_players)
        };
        Ok(heard
            .into_iter()
            .filter(|d| !(available_only && closed(d)))
            .collect())
    }

    /// A session hosted (`Open::Host`: `desc` is its description) or joined (`Open::Join`:
    /// `desc.instance` names one `sessions` has heard). `password` locks a hosted session and
    /// answers a joined one (empty: none).
    pub(super) fn open(&self, how: Open, desc: &Desc, password: &[u8]) -> Result<(), NetError> {
        let connection = {
            let state = self.lock();
            let connection = state.connection.clone().ok_or(NetError::Uninitialized)?;
            if state.session.is_some() {
                return Err(NetError::AlreadyInitialized);
            }
            connection
        };
        let made = match connection {
            Connection::Steam => open_steam(how, desc, password),
            Connection::TcpIp { port, .. } => match how {
                Open::Host => host_tcp(desc, port, password),
                Open::Join => join_tcp(desc, password),
            },
        };
        self.lock().session = Some(made?);
        Ok(())
    }

    /// The session left (the host's: ended for all); nothing when there is none.
    pub(crate) fn close(&self) {
        let session = self.lock().session.take();
        if let Some(session) = session {
            session.close();
        }
    }

    pub(super) fn set_session_desc(&self, desc: &Desc) -> Result<(), NetError> {
        self.session()?.set_desc(desc.clone())
    }

    // ---- players and groups ----

    /// A player made, with `event` (none: no event) signalled when a message comes
    /// for it; `name` is text up to its NUL, `data` the player's record.
    pub(super) fn create_player(
        &self,
        name: &[u8],
        event: Option<Event>,
        data: &[u8],
    ) -> Result<PlayerId, NetError> {
        self.session()?.create_player(&name_text(name), data, event)
    }

    pub(super) fn create_group(&self, name: &[u8]) -> Result<GroupId, NetError> {
        self.session()?.create_group(&name_text(name), &[])
    }

    pub(super) fn add_to_group(&self, group: GroupId, player: PlayerId) -> Result<(), NetError> {
        self.session()?.add_to_group(group, player)
    }

    pub(super) fn remove_from_group(
        &self,
        group: GroupId,
        player: PlayerId,
    ) -> Result<(), NetError> {
        self.session()?.remove_from_group(group, player)
    }

    /// The host puts the machine of `player` out of the session (`Session::kick`).
    pub(crate) fn kick(&self, player: PlayerId) -> Result<(), NetError> {
        self.session()?.kick(player)
    }

    pub(super) fn set_player_data(&self, player: PlayerId, data: &[u8]) -> Result<(), NetError> {
        self.session()?.set_player_data(player, data)
    }

    /// The data of `player`.
    pub(super) fn player_data(&self, player: PlayerId) -> Result<Vec<u8>, NetError> {
        self.session()?
            .world()
            .players
            .get(&player.get())
            .map(|p| p.data.clone())
            .ok_or(NetError::InvalidPlayer)
    }

    /// The session's players.
    pub(super) fn players(&self) -> Result<Vec<Listed<PlayerId>>, NetError> {
        let world = self.session()?.world();
        Ok(world
            .players
            .iter()
            .filter_map(|(id, p)| Some(listed(PlayerId::new(*id)?, &p.name)))
            .collect())
    }

    /// The session's groups.
    pub(super) fn groups(&self) -> Result<Vec<Listed<GroupId>>, NetError> {
        let world = self.session()?.world();
        Ok(world
            .groups
            .iter()
            .filter_map(|(id, g)| Some(listed(GroupId::new(*id)?, &g.name)))
            .collect())
    }

    /// The session's host's player (none without a session or a player of the host's).
    pub(crate) fn host_player(&self) -> Option<PlayerId> {
        self.session().ok()?.host_player()
    }

    /// Whether `player` is on the host's machine (`Session::on_host`).
    pub(crate) fn on_host(&self, player: PlayerId) -> Option<bool> {
        self.session().ok()?.on_host(player)
    }

    /// The round trip in ms to the host of the machine `player` is on (`Session::ping_of`).
    pub(crate) fn ping_of(&self, player: PlayerId) -> Option<u32> {
        self.session().ok()?.ping_of(player)
    }

    /// The latest round trip to the host, and the average of them, in ms, of the machine
    /// `player` is on (`Session::round_trip_of`).
    pub(crate) fn round_trip_of(&self, player: PlayerId) -> Option<(u32, u32)> {
        self.session().ok()?.round_trip_of(player)
    }

    /// What the connection is, for the debug window: its kind, the lobby when Steam's, and
    /// whether this machine hosts or joined.
    #[cfg(debug_ui)]
    pub(crate) fn describe(&self) -> String {
        let connection = match &self.lock().connection {
            Some(Connection::TcpIp { host, port }) => {
                format!("TCP/IP, host \"{host}\", port {port}")
            }
            Some(Connection::Steam) => "Steam".to_string(),
            None => "none".to_string(),
        };
        let Ok(session) = self.session() else {
            return format!("{connection}, no session");
        };
        let role = if session.is_host() {
            "hosting"
        } else {
            "joined"
        };
        let lobby = crate::net::steam::lobby_of(&session.world().desc.instance)
            .map_or(String::new(), |lobby| format!(", lobby {lobby}"));
        format!("{connection}{lobby}, {role}")
    }

    // ---- messages ----

    pub(crate) fn send(&self, from: PlayerId, to: Target, data: &[u8]) -> Result<(), NetError> {
        self.session()?.send(from, to, data)
    }

    /// The first message waiting, taken; none while none waits or there is no session.
    pub(crate) fn receive(&self) -> Option<Packet> {
        self.session().ok()?.receive()
    }
}

/// A player or group as listed, its name's bytes (the game's letters) ending in a NUL (a name
/// with a NUL inside is listed with none).
fn listed<Id>(id: Id, name: &str) -> Listed<Id> {
    Listed {
        id,
        name: std::ffi::CString::new(rc2k_core::strings::letters::name_bytes_of(name))
            .unwrap_or_default()
            .into_bytes_with_nul(),
    }
}

/// A session hosted on TCP port `port`.
fn host_tcp(desc: &Desc, port: u16, password: &[u8]) -> Result<Arc<Session>, NetError> {
    let desc = Desc {
        instance: fresh_guid(),
        ..desc.clone()
    };
    Session::host_locked(desc, port, password)
        .inspect(|session| {
            session.set_mods_host(crate::net::mods_online::host());
            crate::net::mods_online::tell_stage(session);
        })
        .map_err(|e| {
        // The usual cause is another program (often a second copy of this game) already
        // listening on the port.
        crate::program_log::log(&format!(
            "net: the session could not be hosted on port {port}: {e} (is another game or program using the port?)"
        ));
        if e.kind() == std::io::ErrorKind::AddrInUse {
            PORT_IN_USE.store(port, Ordering::Relaxed);
        }
        NetError::CantCreateSession
    })
}

/// The session `desc.instance` names, joined over TCP.
fn join_tcp(desc: &Desc, password: &[u8]) -> Result<Arc<Session>, NetError> {
    let Some(at) = session_address(&desc.instance) else {
        crate::program_log::log("net: the session to join is not in the list found");
        return Err(NetError::NoSessions);
    };
    let joined = Session::join_with(at, password);
    if let Ok(session) = &joined {
        crate::net::last_host::remember(at.ip());
        session.set_host_key(&at.to_string());
    }
    joined
}

/// A session over Steam: a hosted one gets a lobby, a joined one connects to its lobby's owner
/// through Steam's relay.
fn open_steam(how: Open, desc: &Desc, password: &[u8]) -> Result<Arc<Session>, NetError> {
    match how {
        Open::Host => {
            let desc = Desc {
                instance: fresh_guid(),
                ..desc.clone()
            };
            let session = Session::host_over(desc.clone(), 0, password);
            session.set_mods_host(crate::net::mods_online::host());
            crate::net::mods_online::tell_stage(&session);
            crate::net::steam::host(&session, &desc, !password.is_empty()).map_err(|e| {
                crate::program_log::log(&format!(
                    "net: the Steam session could not be hosted: {e}"
                ));
                session.close();
                NetError::CantCreateSession
            })?;
            Ok(session)
        }
        Open::Join => {
            let wire = crate::net::steam::join(&desc.instance)?;
            let joined = Session::join_over(wire, 0, password)?;
            let key: String = desc.instance.iter().map(|b| format!("{b:02x}")).collect();
            joined.set_host_key(&format!("steam-{key}"));
            Ok(joined)
        }
    }
}

/// A transport hosting a session on a free loopback port with one player and a group the player
/// is in, for the tests that send through the game's own code.
#[cfg(test)]
pub(super) struct Hosted {
    pub transport: Arc<Transport>,
    pub player: PlayerId,
    pub group: GroupId,
}

#[cfg(test)]
impl Transport {
    /// A transport that has its connection set to `127.0.0.1` and `port`.
    fn on_loopback(port: u16) -> Arc<Transport> {
        let transport = Arc::new(Transport::new());
        let address = address::compound(&[
            Element {
                kind: AID_SERVICE_PROVIDER,
                data: SP_TCPIP.to_vec(),
            },
            Element {
                kind: AID_INET,
                data: b"127.0.0.1\0".to_vec(),
            },
            Element {
                kind: AID_INET_PORT,
                data: port.to_le_bytes().to_vec(),
            },
        ]);
        assert_eq!(transport.initialize(&address), Ok(()));
        transport
    }

    pub(super) fn hosted_for_tests() -> Hosted {
        let first = 48_200 + (std::process::id() % 100) as u16;
        for port in first..first + 50 {
            let transport = Transport::on_loopback(port);
            let desc = Desc {
                application: [1; 16],
                max_players: 4,
                name: "test".into(),
                ..Desc::default()
            };
            if transport.open(Open::Host, &desc, b"").is_ok() {
                let player = transport
                    .create_player(b"me\0", None, &[])
                    .expect("a player");
                let group = transport.create_group(b"group\0").expect("a group");
                transport
                    .add_to_group(group, player)
                    .expect("the group's player");
                return Hosted {
                    transport,
                    player,
                    group,
                };
            }
        }
        panic!("a free port to host on");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name with a letter past ASCII comes back from the session as it was typed.
    #[test]
    fn a_name_keeps_its_letters_through_the_session() {
        let typed = b"Jos\xE9\0";
        let text = name_text(typed);
        assert_eq!(text, "Jos\u{e9}");
        assert_eq!(listed((), &text).name, typed);
    }

    static FOUND: Mutex<Vec<Guid>> = Mutex::new(Vec::new());

    const APPLICATION: Guid = [
        0x78, 0x56, 0x34, 0x12, 0xBC, 0x9A, 0xF0, 0xDE, 1, 2, 3, 4, 5, 6, 7, 8,
    ];

    fn desc(instance: Guid, name: &str) -> Desc {
        Desc {
            flags: 0,
            instance,
            application: APPLICATION,
            max_players: 4,
            current_players: 0,
            name: name.into(),
            user: [0; 4],
        }
    }

    /// A transport hosting a session named `name` on a free port near `first`: the port and the
    /// transport (a port another program holds, a network game on this machine: the next ones).
    fn host_on_free_port(first: u16, name: &str) -> (u16, Arc<Transport>) {
        (first..first + 20)
            .find_map(|port| {
                let host = Transport::on_loopback(port);
                host.open(Open::Host, &desc([0; 16], name), b"")
                    .is_ok()
                    .then_some((port, host))
            })
            .expect("a free port to host on")
    }

    /// The instance of the session named `name` that `guest` hears, asked again for up to 10 s
    /// (a full parallel test run under Wine is slow). An earlier test's session of the same
    /// application may still be listed: only this test's name is looked for.
    fn hear(guest: &Transport, name: &str) -> Guid {
        FOUND.lock().unwrap().clear();
        for _ in 0..500 {
            for d in guest.sessions(&APPLICATION, false).expect("the sessions") {
                if d.name == name {
                    FOUND.lock().unwrap().push(d.instance);
                }
            }
            if let Some(&instance) = FOUND.lock().unwrap().first() {
                return instance;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("the hosted session is not heard");
    }

    #[test]
    fn a_session_is_hosted_found_joined_and_talked_to() {
        let _lock = crate::test_support::test_lock();
        let first = 47_700 + (std::process::id() % 200) as u16;
        let (port, host) = host_on_free_port(first, "test");
        let host_player = host.create_player(b"host\0", None, &[]).unwrap();

        let guest = Transport::on_loopback(port);
        let instance = hear(&guest, "test");
        assert_eq!(guest.open(Open::Join, &desc(instance, "test"), b""), Ok(()));
        let guest_player = guest.create_player(b"guest\0", None, &[]).unwrap();

        assert_eq!(
            guest.send(guest_player, Target::Player(host_player), b"hello"),
            Ok(())
        );
        let mut got = None;
        for _ in 0..1000 {
            match host.receive() {
                // A system message (no sender): the guest's player made.
                Some(packet) if packet.from.is_none() => {}
                Some(packet) => {
                    got = Some(packet);
                    break;
                }
                None => std::thread::sleep(std::time::Duration::from_millis(10)),
            }
        }
        let packet = got.expect("the message");
        assert_eq!(packet.data, b"hello");
        assert_eq!(packet.from, Some(guest_player));
        assert_eq!(packet.to, Some(host_player));
        guest.close();
        host.close();
    }

    /// A call that needs a connection or a session says so; a connection is set once.
    #[test]
    fn a_call_before_its_step_is_an_error() {
        let transport = Transport::new();
        assert_eq!(
            transport.sessions(&APPLICATION, true),
            Err(NetError::Uninitialized)
        );
        assert_eq!(
            transport.open(Open::Host, &desc([0; 16], "x"), b""),
            Err(NetError::Uninitialized)
        );
        assert_eq!(transport.initialize(b""), Err(NetError::InvalidParams));
        assert_eq!(
            transport.create_player(b"a\0", None, &[]),
            Err(NetError::Uninitialized)
        );
        assert!(transport.receive().is_none());
        assert_eq!(transport.host_player(), None);
        let on_loopback = Transport::on_loopback(47_624);
        let address = address::compound(&[]);
        assert_eq!(
            on_loopback.initialize(&address),
            Err(NetError::AlreadyInitialized)
        );
    }

    /// The connection an address names: TCP/IP's host and port (the default port when none),
    /// or Steam's.
    #[test]
    fn an_address_names_its_connection() {
        let tcp = |parts: &[(Guid, &[u8])]| {
            connection_of(
                parts
                    .iter()
                    .map(|(kind, data)| Element {
                        kind: *kind,
                        data: data.to_vec(),
                    })
                    .collect(),
            )
        };
        assert_eq!(
            tcp(&[
                (AID_SERVICE_PROVIDER, &SP_TCPIP),
                (AID_INET, b"10.0.0.2\0"),
                (AID_INET_PORT, &[0x08, 0xBA]),
            ]),
            Connection::TcpIp {
                host: "10.0.0.2".into(),
                port: 47_624
            }
        );
        // A port of 0 is none: the default stays.
        assert_eq!(
            tcp(&[(AID_INET_PORT, &[0, 0])]),
            Connection::TcpIp {
                host: String::new(),
                port: DEFAULT_PORT
            }
        );
        assert_eq!(
            tcp(&[(AID_SERVICE_PROVIDER, &crate::net::steam::PROVIDER)]),
            Connection::Steam
        );
    }

    /// Guards the game's messages over a real session as the bytes the other machine gets and
    /// as `net::take_messages` reads them: a host's call (0x40, 0x50: the round) is answered with
    /// 0x41 / 0x51 and the round, and sets its flag; the answers (0x41) are noted on the host
    /// only for the round it is in; a race message (top bit) is stored in the sender's inbox with
    /// its sequence byte doubled; one longer than 0xFE bytes, and one from a stranger, are
    /// dropped.
    #[test]
    fn the_games_messages_cross_a_session_as_the_same_bytes() {
        use crate::net::owner::Net;
        let _lock = crate::test_support::test_lock();
        let first = 47_900 + (std::process::id() % 100) as u16;
        let (port, host) = host_on_free_port(first, "frozen");
        let host_player = host.create_player(b"host\0", None, &[]).unwrap();
        let guest = Transport::on_loopback(port);
        let instance = hear(&guest, "frozen");
        let joined = guest.open(Open::Join, &desc(instance, "frozen"), b"");
        assert_eq!(joined, Ok(()), "port {port}, instance {instance:?}");
        let guest_player = guest.create_player(b"guest\0", None, &[]).unwrap();

        // The program's side: this machine is the joined transport's player, with the session's
        // host as player 0 of its table (a box: the game's own state stays as it is).
        let net: Box<Net> = Box::new(Net::new());
        let vars = &net.vars;
        net.link.set_transport(guest);
        net.link.set_player_id(guest_player);
        net.race_slot.set_players(1);
        vars.receiver.round.set(7);
        vars.received[0].id.set(PlayerId::new(0xDEAD).unwrap());
        let lines = &crate::race::viewer_screen_store::NET_TEXTS;
        let take = || {
            assert!(
                crate::net::take_messages::take_messages(
                    &net,
                    lines,
                    &crate::clock::tick_count::PictureClock::new()
                )
                .is_ok()
            );
        };
        // Takes messages until `done` or ten seconds.
        let until = |done: &dyn Fn() -> bool| {
            for _ in 0..1000 {
                take();
                if done() {
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            false
        };
        // What the host is sent by the program, skipping the system messages.
        let from_host = || {
            for _ in 0..1000 {
                match host.receive() {
                    Some(packet) if packet.from == Some(guest_player) => return packet.data,
                    Some(_) => {}
                    None => std::thread::sleep(std::time::Duration::from_millis(10)),
                }
            }
            panic!("a message from the program");
        };
        let say = |bytes: &[u8]| {
            assert_eq!(
                host.send(host_player, Target::Player(guest_player), bytes),
                Ok(())
            );
        };

        // Takes messages for a while: what is not to happen has had its time.
        let settle = || {
            for _ in 0..40 {
                take();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        // A stranger's message is dropped.
        say(&[0x40, 7]);
        settle();
        assert!(!vars.all_raced.is_set());

        // The session's host is a known player now: the call of this round is answered, the flag set.
        vars.received[0].id.set(host_player);
        // A player that is not ready does not answer the call for everyone ready.
        say(&[0x40, 7]);
        settle();
        assert!(!vars.all_raced.is_set());
        vars.own.set_state(rc2k_core::net::players::State::READY);
        say(&[0x40, 7]);
        assert!(until(&|| vars.all_raced.is_set()));
        assert_eq!(from_host(), [0x41, 7]);
        // The call of another round is not.
        say(&[0x50, 8]);
        settle();
        assert!(!vars.race_over.is_set());
        say(&[0x50, 7]);
        assert!(until(&|| vars.race_over.is_set()));
        assert_eq!(from_host(), [0x51, 7]);

        // On the game's host an answer of this round is noted, one of another is not, and a
        // call is not answered.
        vars.own.set_state(rc2k_core::net::players::State::HOST);
        say(&[0x41, 8]);
        settle();
        assert!(!vars.synced(0).unwrap());
        say(&[0x41, 7]);
        assert!(until(&|| vars.synced(0).unwrap()));
        vars.all_raced.set(false);
        say(&[0x40, 7]);
        settle();
        assert!(!vars.all_raced.is_set());

        // A race message: stored with the sequence byte doubled, its length and bytes.
        say(&[0x85, 1, 2, 3, 4]);
        assert!(until(&|| net.lock_received()[0].count == 1));
        let inbox = net.lock_received()[0].clone();
        assert_eq!(inbox.records[..6], [0x0A, 4, 1, 2, 3, 4]);
        assert_eq!((inbox.oldest, inbox.newest), (0, 0x0A));
        // One longer than 0xFE bytes after the first is dropped; the next one is stored.
        say(&[vec![0x86], vec![0xEE; 0xFF]].concat());
        say(&[0x87, 9]);
        assert!(until(&|| net.lock_received()[0].count == 2));
        let inbox = net.lock_received()[0].clone();
        assert_eq!(inbox.records[0x100..0x103], [0x0E, 1, 9]);
        host.close();
        assert!(net.link.release_transport());
    }
}
