//! The Steam side, over Valve's library loaded at run time (`platform::ffi::steam`). One Steam client for the
//! program, started when the network pages look for it (each time they open, until it has
//! started: a client started after the game is found); a thread of its own runs Steam's
//! callbacks and moves the relay connections' messages into their readers' buffers.

use super::Missing;
use super::{
    Joined, PROVIDER, desc_from_data, desc_to_data, host_key, instance_lobby, keys, lobby_instance,
};
use crate::net::dp_session::wire::Inbox;
use crate::net::dp_session::{Desc, Session, Wire, protocol_tag};
use crate::platform::ffi::steam::{Flat, LIBRARY, StartError};
use rc2k_core::net::error::NetError;
use rc2k_core::net::steam_callbacks::{self as callbacks, id};
use rc2k_core::net::steam_send;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

/// The application number the game runs under (Valve's Spacewar test application).
const APP_ID: u32 = 480;
/// How long Steam may take to answer a lobby or connection step.
const STEP_WAIT: Duration = Duration::from_secs(15);
/// The most players a lobby takes when the session names no limit.
const LOBBY_MOST: u32 = 16;
/// The most lobbies one search asks for.
const SEARCH_MOST: u32 = 50;
/// `EResult::k_EResultNoConnection`: what a send on a connection already taken away gives.
const RESULT_NO_CONNECTION: i32 = 3;

/// What a listen socket tells the host's thread.
enum ListenEvent {
    /// A machine asks to connect.
    Connecting(u32),
    /// A connection is up.
    Connected(u32),
}

struct Steam {
    flat: Flat,
    /// The relay connections the thread feeds.
    wires: Mutex<Vec<Weak<Link>>>,
    /// The lobbies the last search found (and when it ended).
    found: Mutex<Found>,
    /// A lobby the player was invited to, not yet listed.
    invited: Mutex<Option<u64>>,
    /// Where each listen socket's events go.
    listeners: Mutex<HashMap<u32, mpsc::Sender<ListenEvent>>>,
}

#[derive(Default)]
struct Found {
    lobbies: Vec<u64>,
    asked: Option<Instant>,
    searching: bool,
}

fn log(text: &str) {
    crate::program_log::log(&format!("net: steam: {text}"));
}

/// The Steam client, once a look for it has started it.
static STEAM: OnceLock<Steam> = OnceLock::new();

fn state() -> Option<&'static Steam> {
    STEAM.get()
}

/// The looks for Steam: whether one is under way, and why the last one found no Steam.
struct Looks {
    running: bool,
    missing: Option<Missing>,
}

static LOOKS: Mutex<Looks> = Mutex::new(Looks {
    running: false,
    missing: None,
});
/// Told when a look ends.
static LOOKED: Condvar = Condvar::new();
/// How long the network pages wait for a look for Steam before they go on: enough for a
/// client that runs to start (a look that takes longer counts at the next page).
const LOOK_WAIT: Duration = Duration::from_secs(2);

/// Looks for Steam when it has not started yet: each time the network pages open, so a client
/// started after the game is found. The look runs on a thread of its own, waited for at most
/// `LOOK_WAIT`.
pub fn look() {
    if state().is_some() {
        return;
    }
    // Test runs of the remote driver keep Steam's library out entirely.
    if crate::remote::steam_off() {
        static TOLD: std::sync::Once = std::sync::Once::new();
        TOLD.call_once(|| log("not available: RC2K_STEAM_OFF is set"));
        return;
    }
    let mut looks = LOOKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !looks.running {
        looks.running = true;
        std::thread::spawn(|| {
            let missing = Steam::start().err();
            let mut looks = LOOKS
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            looks.running = false;
            looks.missing = missing;
            LOOKED.notify_all();
        });
    }
    let _ = LOOKED
        .wait_timeout_while(looks, LOOK_WAIT, |looks| looks.running)
        .unwrap_or_else(std::sync::PoisonError::into_inner);
}

/// Why the last look found no Steam; `None` once it has started, or before any look ended.
pub fn missing() -> Option<Missing> {
    if state().is_some() {
        return None;
    }
    LOOKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .missing
        .clone()
}

impl Steam {
    /// Starts the client and keeps it for the run; why not when it does not start.
    fn start() -> Result<(), Missing> {
        let flat = Flat::start(APP_ID).map_err(|e| {
            log(&format!("not available: {e}"));
            match e {
                StartError::NoLibrary => Missing::NoLibrary(LIBRARY.to_owned()),
                StartError::NotRunning(_) => Missing::NotRunning,
                StartError::WrongLibrary(why) | StartError::Failed(why) => Missing::Failed(why),
            }
        })?;
        let steam = Steam {
            flat,
            wires: Mutex::new(Vec::new()),
            found: Mutex::new(Found::default()),
            invited: Mutex::new(super::connect_lobby_argument(
                crate::platform::os::program_args(),
            )),
            listeners: Mutex::new(HashMap::new()),
        };
        if STEAM.set(steam).is_err() {
            // Only one look runs at a time, and none after Steam has started.
            return Ok(());
        }
        std::thread::spawn(pump);
        log("started");
        crate::platform::input::note_steam_started();
        // Steam's client may take the controllers over for the application (Steam Input): the
        // list says which are left.
        crate::shell::events::log_pads("after Steam started");
        Ok(())
    }

    /// Waits for what a Steam call reports through its answer.
    fn wait<T>(rx: &mpsc::Receiver<T>) -> Option<T> {
        rx.recv_timeout(STEP_WAIT).ok()
    }

    /// One of Steam's callbacks (not an answer to a call).
    fn callback(&self, number: i32, bytes: &[u8]) {
        match number {
            id::GAME_LOBBY_JOIN_REQUESTED => {
                if let Some(lobby) = callbacks::join_requested_lobby(bytes) {
                    *self
                        .invited
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(lobby);
                    // The menus take the player into the lobby (`net::invite`).
                    crate::net::invite::offer(crate::net::invite::Invite {
                        provider: PROVIDER,
                        instance: Some(lobby_instance(lobby)),
                    });
                }
            }
            id::CONNECTION_STATUS_CHANGED => {
                let Some(change) =
                    callbacks::connection_status_changed(bytes, callbacks::LARGE_PACK)
                else {
                    return;
                };
                let event = match change.state {
                    callbacks::ConnectionState::Connecting => ListenEvent::Connecting(change.conn),
                    callbacks::ConnectionState::Connected => ListenEvent::Connected(change.conn),
                    _ => return,
                };
                if let Some(to) = self
                    .listeners
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(&change.listen_socket)
                {
                    let _ = to.send(event);
                }
            }
            _ => {}
        }
    }
}

/// How long the pump waits between rounds while a relay connection or a listen socket is open
/// (messages are waiting to be passed on), and while none is (only Steam's callbacks to run).
const PUMP_BUSY_MS: u64 = 5;
const PUMP_IDLE_MS: u64 = 25;

/// Runs Steam's callbacks and passes the relay connections' messages on, for ever.
fn pump() {
    loop {
        if let Some(steam) = state() {
            steam
                .flat
                .run_frame(&mut |n, bytes| steam.callback(n, bytes));
            let mut wires = steam
                .wires
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            wires.retain(|w| w.upgrade().is_some_and(|link| link.pump()));
            let busy = !wires.is_empty()
                || !steam
                    .listeners
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .is_empty();
            drop(wires);
            std::thread::sleep(Duration::from_millis(if busy {
                PUMP_BUSY_MS
            } else {
                PUMP_IDLE_MS
            }));
        } else {
            std::thread::sleep(Duration::from_millis(PUMP_IDLE_MS));
        }
    }
}

/// Whether Steam can be used: the library is there and its client runs and took the
/// application number.
pub fn available() -> bool {
    state().is_some()
}

/// A relay connection, closed when dropped.
struct Connection(u32);

impl Connection {
    /// Closes the connection with `why` for the other machine.
    fn close_on_fault(self, why: &str) {
        if let Some(steam) = state() {
            steam.flat.close_on_fault(self.0, why);
        }
        // closed: the drop has nothing more to close
        std::mem::forget(self);
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(steam) = state() {
            steam.flat.close(self.0);
        }
    }
}

/// A listen socket and its events; closed when dropped.
struct Listener {
    socket: u32,
    events: mpsc::Receiver<ListenEvent>,
}

impl Listener {
    fn open(steam: &Steam) -> Option<Listener> {
        let (tx, events) = mpsc::channel();
        // Held across the call: no event for the socket can be taken before it is registered.
        let mut listeners = steam
            .listeners
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let socket = steam.flat.listen_p2p();
        if socket == 0 {
            return None;
        }
        listeners.insert(socket, tx);
        Some(Listener { socket, events })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Some(steam) = state() {
            steam
                .listeners
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&self.socket);
            steam.flat.close_listen(self.socket);
        }
    }
}

// ---- the relay connection ----

/// One relay connection and the bytes it has brought.
struct Link {
    conn: Mutex<Option<Connection>>,
    inbox: Inbox,
    ended: AtomicBool,
    /// Why the connection ended, once it has (for the log and the player).
    why: Mutex<Option<String>>,
    /// Leaves the lobby when the connection goes (a joined machine's).
    _lobby: Option<LobbyGuard>,
}

impl Link {
    /// Moves what has come into the inbox; false once the connection is over.
    fn pump(&self) -> bool {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (Some(c), Some(steam)) = (conn.as_ref(), state()) else {
            return false;
        };
        steam.flat.receive(c.0, &mut |m| self.inbox.put(m));
        let ended = steam.flat.ended(c.0);
        let over = !ended.as_ref().is_some_and(|(state, _)| state.is_live());
        if over {
            // what arrived with the end is taken first
            steam.flat.receive(c.0, &mut |m| self.inbox.put(m));
            let why = match ended {
                Some((state, end)) => format!("{end} (state {state:?})"),
                None => "Steam no longer knows the connection".to_owned(),
            };
            log(&format!("connection {} ended: {why}", c.0));
            self.note_why(why);
            self.ended.store(true, Ordering::SeqCst);
            self.inbox.end();
        }
        !over
    }

    /// Keeps the first reason the connection ended for.
    fn note_why(&self, why: String) {
        self.why
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_or_insert(why);
    }

    /// Closes the connection; `fault` tells the other machine (and this one's log) why, when it
    /// is closed for a fault and not as the session ends.
    fn close(&self, fault: Option<String>) {
        self.ended.store(true, Ordering::SeqCst);
        self.inbox.end();
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let Some(conn) = conn else { return };
        if let Some(fault) = fault {
            log(&format!("connection {} closed here: {fault}", conn.0));
            self.note_why(format!("closed here: {fault}"));
            conn.close_on_fault(&fault);
        }
        // else dropping the connection closes it
    }
}

/// The shortest time a write waits for room before the connection is given up: Steam's relay
/// may pause while it finds a new route, and Steam ends a connection to a machine that is gone
/// by itself (after about ten seconds).
const STALL_LEAST: Duration = Duration::from_secs(15);

/// A handle on a relay connection, as the session's transport.
struct SteamWire {
    link: Arc<Link>,
    read_limit: Arc<Mutex<Option<Duration>>>,
    write_limit: Arc<Mutex<Option<Duration>>>,
    /// Why the last write failed (the connection is closed with it).
    fault: Arc<Mutex<Option<String>>>,
}

impl SteamWire {
    fn new(conn: Connection, lobby: Option<LobbyGuard>) -> Self {
        let link = Arc::new(Link {
            conn: Mutex::new(Some(conn)),
            inbox: Inbox::default(),
            ended: AtomicBool::new(false),
            why: Mutex::new(None),
            _lobby: lobby,
        });
        if let Some(steam) = state() {
            steam
                .wires
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(Arc::downgrade(&link));
        }
        SteamWire {
            link,
            read_limit: Arc::new(Mutex::new(None)),
            write_limit: Arc::new(Mutex::new(None)),
            fault: Arc::new(Mutex::new(None)),
        }
    }
}

impl Read for SteamWire {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let limit = *self
            .read_limit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.link.inbox.take(out, limit)
    }
}

impl Write for SteamWire {
    /// One write is one reliable message: the session writes a frame at a time. While Steam
    /// holds as much unsent as it may, the write waits for room as a socket's does (the
    /// connection's lock is taken only for each try, so the pump goes on meanwhile).
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let stall_most = self
            .write_limit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .map(|limit| limit.max(STALL_LEAST));
        let link = &self.link;
        let sent = steam_send::send_waiting(
            || {
                let conn = link
                    .conn
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                match (conn.as_ref(), state()) {
                    (Some(c), Some(steam)) => steam.flat.send(c.0, data),
                    _ => RESULT_NO_CONNECTION,
                }
            },
            || link.ended.load(Ordering::SeqCst),
            stall_most,
            Instant::now,
            std::thread::sleep,
        );
        match sent {
            Ok(()) => Ok(data.len()),
            Err(steam_send::SendFailure::Ended) => Err(std::io::ErrorKind::BrokenPipe.into()),
            Err(failure) => {
                let why = format!("a message of {} bytes was not sent: {failure}", data.len());
                *self
                    .fault
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(why.clone());
                Err(std::io::Error::other(why))
            }
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Wire for SteamWire {
    fn try_clone(&self) -> std::io::Result<Box<dyn Wire>> {
        Ok(Box::new(SteamWire {
            link: self.link.clone(),
            read_limit: self.read_limit.clone(),
            write_limit: self.write_limit.clone(),
            fault: self.fault.clone(),
        }))
    }

    fn shutdown(&self) -> std::io::Result<()> {
        let fault = self
            .fault
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        self.link.close(fault);
        Ok(())
    }

    fn end_reason(&self) -> Option<String> {
        self.link
            .why
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn set_read_timeout(&self, limit: Option<Duration>) -> std::io::Result<()> {
        *self
            .read_limit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = limit;
        Ok(())
    }

    fn set_write_timeout(&self, limit: Option<Duration>) -> std::io::Result<()> {
        *self
            .write_limit
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = limit;
        Ok(())
    }
}

// ---- lobbies ----

/// Leaves the lobby and clears the rich presence when dropped.
struct LobbyGuard {
    lobby: u64,
    /// Stops the host's listening thread.
    stop: Arc<AtomicBool>,
}

impl Drop for LobbyGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(steam) = state() {
            steam.flat.leave_lobby(self.lobby);
        }
        status(None);
    }
}

/// Makes the host's lobby (public, so the list shows it) and listens for the machines that
/// connect through it; the session keeps both until it closes. `password` says the session is
/// locked, which the list shows.
pub fn host(session: &Arc<Session>, desc: &Desc, password: bool) -> Result<(), String> {
    let steam = state().ok_or("Steam is not running")?;
    let (tx, rx) = mpsc::channel();
    let most = if desc.max_players == 0 {
        LOBBY_MOST
    } else {
        desc.max_players.min(250)
    };
    steam.flat.create_lobby(
        most,
        Box::new(move |answer| {
            let made = match answer.and_then(|b| callbacks::lobby_created(b, callbacks::LARGE_PACK))
            {
                Some(Ok(lobby)) => Ok(lobby),
                Some(Err(result)) => Err(format!("Steam result {result}")),
                None => Err("no usable answer".to_string()),
            };
            let _ = tx.send(made);
        }),
    );
    let lobby = Steam::wait(&rx)
        .ok_or("Steam did not answer")?
        .map_err(|e| format!("the lobby was not made: {e}"))?;
    let mut data = desc_to_data(desc);
    data.push((keys::VERSION, protocol_tag().to_string()));
    data.push(("locked", u8::from(password).to_string()));
    for (key, value) in data {
        steam.flat.set_lobby_data(lobby, key, &value);
    }
    let listener =
        Listener::open(steam).ok_or_else(|| "the listening socket was not made".to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let (flag, weak) = (stop.clone(), Arc::downgrade(session));
    std::thread::spawn(move || {
        while !flag.load(Ordering::SeqCst) {
            while let Ok(event) = listener.events.try_recv() {
                let Some(steam) = state() else { return };
                match event {
                    ListenEvent::Connecting(conn) => {
                        if !steam.flat.accept(conn) {
                            log("a connection could not be accepted");
                            steam.flat.close(conn);
                        }
                    }
                    ListenEvent::Connected(conn) => {
                        let wire = SteamWire::new(Connection(conn), None);
                        match weak.upgrade() {
                            Some(session) => session.serve_wire(Box::new(wire)),
                            None => return,
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    status_in_lobby(lobby, true);
    log(&format!("lobby {lobby} made"));
    session.hold(Box::new(LobbyGuard { lobby, stop }));
    Ok(())
}

/// Rich presence: the status line, and the argument Steam gives a friend's "join game".
fn status_in_lobby(lobby: u64, hosting: bool) {
    if let Some(steam) = state() {
        steam
            .flat
            .set_rich_presence("connect", Some(&format!("+connect_lobby {lobby}")));
    }
    status(Some(if hosting {
        "Hosting a network race"
    } else {
        "In a network race"
    }));
}

/// The rich presence "status" text, or cleared with `None`.
fn status(text: Option<&str>) {
    if let Some(steam) = state() {
        steam.flat.set_rich_presence("status", text);
        if text.is_none() {
            steam.flat.clear_rich_presence();
        }
    }
}

/// The sessions Steam knows of for `application`: the lobbies of the last search that carry
/// this protocol's version, friends' lobbies, and one the player was invited to. A new search
/// starts (at most every three seconds); its answer is for the next call, as the TCP finder's.
pub fn lobbies(application: [u8; 16]) -> Vec<Desc> {
    let Some(steam) = state() else {
        return vec![];
    };
    let start = {
        let mut found = steam
            .found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let due = !found.searching
            && found
                .asked
                .is_none_or(|t| t.elapsed() > Duration::from_secs(3));
        if due {
            found.searching = true;
        }
        due
    };
    if start {
        let friends: Vec<u64> = steam
            .flat
            .friends_in_games()
            .into_iter()
            .filter(|&(game, _)| game & 0x00FF_FFFF == u64::from(APP_ID))
            .map(|(_, lobby)| lobby)
            .filter(|&l| l != 0)
            .collect();
        steam.flat.request_lobby_list(
            keys::VERSION,
            protocol_tag(),
            SEARCH_MOST,
            Box::new(move |answer| {
                let Some(steam) = state() else { return };
                let count = answer.and_then(callbacks::lobby_match_count).unwrap_or(0);
                let mut found = steam
                    .found
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                found.lobbies = (0..count).map(|i| steam.flat.lobby_by_index(i)).collect();
                for friend in friends {
                    if !found.lobbies.contains(&friend) {
                        found.lobbies.push(friend);
                    }
                }
                found.asked = Some(Instant::now());
                found.searching = false;
            }),
        );
    }
    let mut ids = steam
        .found
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .lobbies
        .clone();
    if let Some(invited) = *steam
        .invited
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        && !ids.contains(&invited)
    {
        ids.push(invited);
    }
    ids.into_iter()
        .filter_map(|lobby| {
            desc_from_data(
                |key| steam.flat.lobby_data(lobby, key),
                protocol_tag(),
                steam.flat.member_count(lobby),
                lobby,
                application,
            )
            .map(|mut d| {
                if steam.flat.lobby_data(lobby, "locked").as_deref() == Some("1") {
                    d.flags |= crate::net::dp_session::DPSESSION_PASSWORDREQUIRED;
                }
                d
            })
        })
        .collect()
}

/// Joins the lobby `instance` stands for and connects to its owner through Steam's relay.
pub fn join(instance: &[u8; 16]) -> Result<Joined, NetError> {
    let lobby = instance_lobby(instance).ok_or(NetError::NoConnection)?;
    let steam = state().ok_or(NetError::NoConnection)?;
    let (tx, rx) = mpsc::channel();
    steam.flat.join_lobby(
        lobby,
        Box::new(move |answer| {
            let _ = tx.send(answer.and_then(callbacks::lobby_entered).unwrap_or(false));
        }),
    );
    match Steam::wait(&rx) {
        Some(true) => {}
        Some(false) => return Err(NetError::NoConnection),
        None => return Err(NetError::Timeout),
    }
    // From here the guard leaves the lobby again on any failure.
    let guard = LobbyGuard {
        lobby,
        stop: Arc::new(AtomicBool::new(true)),
    };
    let owner = steam.flat.lobby_owner(lobby);
    let conn = steam.flat.connect_p2p(owner);
    if conn == 0 {
        return Err(NetError::NoConnection);
    }
    // closes the connection on any failure below
    let conn = Connection(conn);
    let deadline = Instant::now() + STEP_WAIT;
    loop {
        match steam.flat.state(conn.0) {
            Some(callbacks::ConnectionState::Connected) => break,
            Some(
                callbacks::ConnectionState::Connecting | callbacks::ConnectionState::FindingRoute,
            ) => {}
            _ => return Err(NetError::NoConnection),
        }
        if Instant::now() > deadline {
            return Err(NetError::Timeout);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    status_in_lobby(lobby, false);
    Ok(Joined {
        wire: Box::new(SteamWire::new(conn, Some(guard))),
        host_key: host_key(owner),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a Steam client running and signed in: Steam starts, a lobby is made with a
    /// session's data and read back. Run by hand (`--ignored`): it shows the account as playing
    /// Spacewar for a moment.
    #[test]
    #[ignore = "needs a running, signed-in Steam client"]
    fn a_lobby_is_made_and_read_back() {
        if !available() {
            eprintln!("Steam is not available here");
            return;
        }
        let session = Session::host_over(
            Desc {
                name: "rc2k test".into(),
                max_players: 4,
                ..Desc::default()
            },
            0,
            b"",
        );
        host(&session, &session.world().desc, false).expect("a lobby");
        session.close();
    }
}
