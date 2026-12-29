use std::io::{Read, Write};

use super::*;

fn session() -> Arc<Session> {
    Session::new(2, World::default(), 0, None)
}

fn message(len: usize) -> Incoming {
    Incoming {
        from: 7,
        to: 8,
        data: vec![0x55; len],
    }
}

#[test]
fn a_session_is_found_after_a_probe_nobody_answered() {
    // A port with nothing behind it on purpose: bound and let go.
    let free = |kind: &str| {
        let port = UdpSocket::bind(("127.0.0.1", 0))
            .and_then(|u| u.local_addr())
            .map(|a| a.port());
        port.unwrap_or_else(|e| panic!("a free port for {kind}: {e}"))
    };
    let application = [0x5A; 16];
    // First a probe to a port with nothing behind it (Windows then reports the port
    // unreachable on the finder's next receive).
    let nobody = free("nobody");
    let _ = find_sessions("127.0.0.1", nobody, application);
    let desc = Desc {
        application,
        instance: [0x33; 16],
        name: "found".into(),
        ..Default::default()
    };
    let (session, port) = host_anywhere(desc, b"");
    let mut found = Vec::new();
    // Asked again until it answers, for at most five seconds.
    let until = Instant::now() + Duration::from_secs(5);
    while found.is_empty() && Instant::now() < until {
        found = find_sessions("127.0.0.1", port, application);
        if found.is_empty() {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    session.close();
    assert_eq!(found.first().map(|(d, _)| d.name.as_str()), Some("found"));
}

#[test]
fn a_message_too_long_to_take_holds_up_nothing() {
    let s = session();
    s.lock().wait(message(MESSAGE_MOST + 1));
    s.lock().wait(message(MESSAGE_MOST));
    let Some(taken) = s.receive() else {
        panic!("the message that fits");
    };
    assert_eq!(taken.data.len(), MESSAGE_MOST);
    assert!(s.receive().is_none());
}

#[test]
fn the_waiting_messages_stop_at_their_limit() {
    let s = session();
    for _ in 0..WAITING_MOST + 10 {
        s.lock().wait(message(1));
    }
    assert_eq!(s.lock().queue.len(), WAITING_MOST);
}

#[test]
fn the_session_lost_message_comes_with_the_queue_full() {
    let s = session();
    for _ in 0..WAITING_MOST {
        s.lock().wait(message(1));
    }
    s.lose();
    assert_eq!(s.lock().queue.len(), WAITING_MOST + 1);
}

// ---- the wire, frozen: bytes a build of this program sends to another ----

/// Dwords as little-endian bytes.
fn le(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// A host on the port the system gave its listener (a clash of the UDP side with another
/// socket: another port, a few times), with the waits shortened; its port.
fn host_anywhere(desc: Desc, password: &[u8]) -> (Arc<Session>, u16) {
    (0..10)
        .find_map(
            |_| match Session::host_anywhere(desc.clone(), password, Pace::quick()) {
                Ok(session) => Some((session.clone(), session.port)),
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => None,
                Err(e) => panic!("a hosted session: {e}"),
            },
        )
        .expect("a hosted session on one of ten ports")
}

fn wire_desc() -> Desc {
    Desc {
        flags: 0,
        instance: [0x33; 16],
        application: [0x5A; 16],
        max_players: 4,
        current_players: 0,
        name: "x".into(),
        user: [1, 2, 3, 4],
    }
}

/// The session description as the wire holds it: flags, instance, application, most players,
/// players now, the name (length and bytes), four user dwords.
fn wire_desc_bytes(current_players: u32) -> Vec<u8> {
    [
        le(&[0]),
        vec![0x33; 16],
        vec![0x5A; 16],
        le(&[4, current_players, 1]),
        b"x".to_vec(),
        le(&[1, 2, 3, 4]),
    ]
    .concat()
}

/// A host of `wire_desc` on a port the system gave.
fn wire_host() -> (Arc<Session>, u16) {
    host_anywhere(wire_desc(), b"")
}

/// The host's next frame with its pings and its word on its mods left out: the test hosts ping
/// every 20 ms (`Pace::quick`), so a ping may come between any two frames a test reads, and the
/// mods' offer and the stage's word follow the welcome.
fn host_frame(stream: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    loop {
        let frame = read_frame(stream)?;
        if !matches!(frame.first(), Some(&PING | &MODS | &STAGE)) {
            return Ok(frame);
        }
    }
}

fn connect(port: u16) -> TcpStream {
    let stream = TcpStream::connect(("127.0.0.1", port)).expect("the host");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a read timeout");
    stream
}

/// Guards the frame: its length as a little-endian dword, then the bytes; a longer one than
/// `FRAME_MOST` is refused when read.
#[test]
fn a_frame_is_its_length_and_its_bytes() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a listener");
    let port = listener.local_addr().expect("its address").port();
    let mut sender = connect(port);
    let (mut receiver, _) = listener.accept().expect("the connection");
    receiver
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a read timeout");
    write_frame(&mut sender, b"abc").expect("written");
    let mut raw = [0u8; 7];
    receiver.read_exact(&mut raw).expect("seven bytes");
    assert_eq!(raw, [3, 0, 0, 0, b'a', b'b', b'c']);
    write_frame(&mut sender, &[9, 8]).expect("written");
    assert_eq!(read_frame(&mut receiver).expect("a frame"), [9, 8]);
    sender
        .write_all(&((FRAME_MOST as u32) + 1).to_le_bytes())
        .expect("a length");
    assert!(read_frame(&mut receiver).is_err());
}

/// Guards the host's side of the TCP protocol with a raw peer: the JOIN's answer
/// (WELCOME, the machine number, the session, the players, the groups), a request's REPLY
/// and the CHANGE that tells every machine, a SEND routed back as a DELIVER, a refusal with
/// bad magic.
#[test]
fn the_hosts_frames_are_frozen() {
    let (host, port) = wire_host();
    let join = [vec![JOIN], MAGIC.to_vec()].concat();

    // A JOIN without the magic is dropped: the connection ends.
    let mut wrong = connect(port);
    write_frame(&mut wrong, &[vec![JOIN], b"XC2KNET0".to_vec()].concat()).unwrap();
    assert!(host_frame(&mut wrong).is_err());

    let mut peer = connect(port);
    write_frame(&mut peer, &join).unwrap();
    let welcome = host_frame(&mut peer).expect("the welcome");
    let expected = [vec![WELCOME], le(&[2]), wire_desc_bytes(0), le(&[0, 0])].concat();
    assert_eq!(welcome, expected);

    // CreatePlayer("p", [9, 9]).
    let create = [
        vec![REQUEST],
        le(&[1]),
        vec![0],
        le(&[1]),
        b"p".to_vec(),
        le(&[2]),
        vec![9, 9],
    ]
    .concat();
    write_frame(&mut peer, &create).unwrap();
    let mut frames = [
        host_frame(&mut peer).unwrap(),
        host_frame(&mut peer).unwrap(),
    ];
    frames.sort_by_key(|f| f[0]);
    // REPLY: the request, the result, the player's id.
    assert_eq!(frames[0], [vec![REPLY], le(&[1, 0, 0x0010_0001])].concat());
    // CHANGE: PlayerAdded (0), the id, the player (name, data, machine 2).
    let added = [
        vec![CHANGE, 0],
        le(&[0x0010_0001, 1]),
        b"p".to_vec(),
        le(&[2]),
        vec![9, 9],
        le(&[2]),
    ]
    .concat();
    assert_eq!(frames[1], added);

    // SEND from the player to itself: delivered back with the same bytes.
    let send = [
        vec![SEND],
        le(&[0x0010_0001, 0x0010_0001, 2]),
        b"hi".to_vec(),
    ]
    .concat();
    write_frame(&mut peer, &send).unwrap();
    let delivered = host_frame(&mut peer).unwrap();
    assert_eq!(
        delivered,
        [
            vec![DELIVER],
            le(&[0x0010_0001, 0x0010_0001, 2]),
            b"hi".to_vec()
        ]
        .concat()
    );

    // A second machine is told the player in its WELCOME.
    let mut second = connect(port);
    write_frame(&mut second, &join).unwrap();
    let welcome = host_frame(&mut second).unwrap();
    let expected = [
        vec![WELCOME],
        le(&[3]),
        wire_desc_bytes(1),
        le(&[1, 0x0010_0001, 1]),
        b"p".to_vec(),
        le(&[2]),
        vec![9, 9],
        le(&[2, 0]),
    ]
    .concat();
    assert_eq!(welcome, expected);
    host.close();
}

/// Guards the refusal of a joiner when joining is disabled: REFUSE and DirectPlay's result.
#[test]
fn a_closed_session_refuses_with_its_result() {
    let desc = Desc {
        flags: DPSESSION_JOINDISABLED,
        ..wire_desc()
    };
    let (host, port) = host_anywhere(desc, b"");
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    let answer = host_frame(&mut peer).unwrap();
    assert_eq!(
        answer,
        [vec![REFUSE], le(&[NetError::NoNewPlayers.code()])].concat()
    );
    host.close();
}

/// Guards the UDP probe: the magic and the application's GUID; the answer is the magic, the
/// port and the session's description. Another application gets no answer.
#[test]
fn the_probe_and_its_answer_are_frozen() {
    let (host, port) = wire_host();
    let udp = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
    udp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let probe = [MAGIC.to_vec(), vec![0x5A; 16]].concat();
    assert_eq!(probe.len(), 24);
    udp.send_to(&probe, ("127.0.0.1", port)).unwrap();
    let mut buffer = [0u8; 256];
    let (n, _) = udp.recv_from(&mut buffer).expect("an answer");
    let expected = [MAGIC.to_vec(), le(&[port as u32]), wire_desc_bytes(0)].concat();
    assert_eq!(&buffer[..n], expected.as_slice());
    let other = [MAGIC.to_vec(), vec![0x5B; 16]].concat();
    udp.send_to(&other, ("127.0.0.1", port)).unwrap();
    udp.set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    assert!(udp.recv_from(&mut buffer).is_err());
    host.close();
}

/// Guards the frame a host sends each joined machine when it closes: BYE alone.
#[test]
fn the_hosts_closing_frame_is_frozen() {
    let (host, port) = wire_host();
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    host_frame(&mut peer).expect("the welcome");
    host.close();
    assert_eq!(host_frame(&mut peer).expect("the bye"), vec![BYE]);
}

/// A joiner of another version of the protocol is refused with `NetError::Version` (the first
/// version's mark `RC2KNET1` is one), not dropped silently.
#[test]
fn another_version_is_refused_with_its_result() {
    let (host, port) = wire_host();
    let mut old = connect(port);
    write_frame(&mut old, &[vec![JOIN], b"RC2KNET1".to_vec()].concat()).unwrap();
    assert_eq!(
        host_frame(&mut old).expect("the refusal"),
        [vec![REFUSE], le(&[NetError::Version.code()])].concat()
    );
    host.close();
}

/// The host puts a joined machine's player out: the machine gets KICKED and its connection
/// ends; a player of the host's own machine, or none, is refused.
#[test]
fn the_host_puts_a_player_out() {
    let (host, port) = wire_host();
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    host_frame(&mut peer).expect("the welcome");
    // Make a player: request 0, operation 0, name "p", data 9 9.
    let make = [
        vec![REQUEST],
        le(&[0]),
        vec![0],
        le(&[1]),
        b"p".to_vec(),
        le(&[2]),
        vec![9, 9],
    ]
    .concat();
    write_frame(&mut peer, &make).unwrap();
    let mut player = None;
    for _ in 0..4 {
        let frame = host_frame(&mut peer).expect("a frame");
        if frame[0] == REPLY {
            player = Some(u32::from_le_bytes(frame[9..13].try_into().unwrap()));
            break;
        }
    }
    let player = player.expect("the reply with the player");
    let player = PlayerId::new(player).expect("a player's id");
    assert_eq!(
        host.kick(PlayerId::new(0x7777).unwrap()),
        Err(NetError::InvalidPlayer)
    );
    assert_eq!(host.kick(player), Ok(()));
    let mut kicked = false;
    while let Ok(frame) = host_frame(&mut peer) {
        kicked |= frame == vec![KICKED];
    }
    assert!(kicked);
    host.close();
}

/// A host with a password: its description says it is locked; a joiner is asked a challenge
/// and gets in only with the right password; the wrong one and none are refused with
/// `NetError::InvalidPassword`; an open session never asks.
#[test]
fn a_locked_session_lets_in_only_the_right_password() {
    let (host, port) = host_anywhere(wire_desc(), b"rally");
    assert_ne!(host.world().desc.flags & DPSESSION_PASSWORDREQUIRED, 0);
    let at = SocketAddr::from(([127, 0, 0, 1], port));
    // A bare join is asked for a proof, and the plain password is nowhere in what is sent.
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    let asked = host_frame(&mut peer).expect("the challenge");
    assert_eq!(asked.first(), Some(&CHALLENGE));
    assert_eq!(asked.len(), 1 + 16 + 16);
    assert!(!asked.windows(5).any(|w| w == b"rally"));
    drop(peer);
    assert_eq!(
        Session::join_with(at, b"wrong").err(),
        Some(NetError::InvalidPassword)
    );
    assert_eq!(
        Session::join_with(at, b"").err(),
        Some(NetError::InvalidPassword)
    );
    let guest = Session::join_with(at, b"rally").expect("the right password");
    assert_ne!(guest.world().desc.flags & DPSESSION_PASSWORDREQUIRED, 0);
    // The host's own description changes do not unlock it.
    let mut open = wire_desc();
    open.flags = 0;
    assert_eq!(host.set_desc(open), Ok(()));
    assert_ne!(host.world().desc.flags & DPSESSION_PASSWORDREQUIRED, 0);
    guest.close();
    host.close();
}

/// A session without a password is joined with no challenge, whatever the joiner holds.
#[test]
fn an_open_session_asks_no_password() {
    let (host, port) = wire_host();
    assert_eq!(host.world().desc.flags & DPSESSION_PASSWORDREQUIRED, 0);
    let at = SocketAddr::from(([127, 0, 0, 1], port));
    let guest = Session::join_with(at, b"unneeded").expect("an open session");
    guest.close();
    host.close();
}

/// The whole protocol over a connection that is not TCP: a joined machine makes a player, the
/// host's player and the joined one swap messages, and the host's closing ends the session.
#[test]
fn a_session_runs_over_an_in_memory_connection() {
    let host = Session::host_over(wire_desc(), 0, b"");
    let (host_end, guest_end) = Pipe::pair();
    host.serve_wire(Box::new(host_end));
    let guest = Session::join_over(Box::new(guest_end), 0, b"").expect("joined");
    let mine = host
        .create_player("host", &[], None)
        .expect("the host's player");
    let theirs = guest
        .create_player("guest", &[7], None)
        .expect("the guest's player");
    assert_eq!(host.world().players.len(), 2);

    let wait_for = |session: &Session, to: PlayerId| {
        for _ in 0..200 {
            match session.receive() {
                Some(m) if m.to == Some(to) && m.from.is_some() => return m,
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        panic!("no message came");
    };
    assert_eq!(guest.send(theirs, Target::Player(mine), b"to host"), Ok(()));
    let m = wait_for(&host, mine);
    assert_eq!((m.from, m.data), (Some(theirs), b"to host".to_vec()));
    assert_eq!(host.send(mine, Target::Player(theirs), b"to guest"), Ok(()));
    let m = wait_for(&guest, theirs);
    assert_eq!((m.from, m.data), (Some(mine), b"to guest".to_vec()));

    host.close();
    for _ in 0..200 {
        if guest.send(theirs, Target::Player(mine), b"x") == Err(NetError::SessionLost) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the guest never lost the session");
}

/// The host's ghost mode and its settings of the opponents travel in its player's record: a
/// machine that joined reads the same bytes, so both set the race up by the same rules, and a
/// change of the host's reaches the guest.
#[test]
fn the_hosts_rules_of_the_race_reach_every_machine() {
    use rc2k_core::net::{bots, record};
    use rc2k_core::race::opponents::{Rules, Which};
    let rules_of = |session: &Session, player: PlayerId| {
        let world = session.world();
        let data = &world.players.get(&player.get()).expect("the player").data;
        let bytes: [u8; record::LEN] = data[..record::LEN].try_into().expect("a record");
        let record = record::Record::from_bytes(&bytes);
        (
            bots::setting(record.direction),
            bots::ghost(record.direction),
            Rules::from_byte(record.opponents),
        )
    };
    let record_with = |ghost: bool, rules: Rules| {
        let direction = bots::with_ghost(bots::with_setting(1, 5), ghost);
        record::Record {
            direction,
            opponents: rules.byte(),
            ..record::Record::default()
        }
        .to_bytes()
    };
    let host = Session::host_over(wire_desc(), 0, b"");
    let (host_end, guest_end) = Pipe::pair();
    host.serve_wire(Box::new(host_end));
    let guest = Session::join_over(Box::new(guest_end), 0, b"").expect("joined");
    let five_any = Rules::held(5, Which::Any);
    let mine = host
        .create_player("host", &record_with(true, five_any), None)
        .expect("the host's player");
    guest
        .create_player("guest", &record_with(false, Rules::default()), None)
        .expect("the guest's player");
    wait_until(|| guest.world().players.len() == 2);
    wait_until(|| {
        guest
            .world()
            .players
            .get(&mine.get())
            .is_some_and(|p| p.data.len() == record::LEN)
    });
    let wanted = (5, true, Some(five_any));
    assert_eq!(rules_of(&host, mine), wanted);
    assert_eq!(rules_of(&guest, mine), wanted);
    // The host switches ghost mode off and goes back to the original's opponents.
    host.set_player_data(mine, &record_with(false, Rules::default()))
        .expect("the record set");
    wait_until(|| rules_of(&guest, mine) == (5, false, Some(Rules::default())));
    assert_eq!(rules_of(&host, mine), rules_of(&guest, mine));
    host.close();
}

/// The host measures each machine's round trip once a second and tells every machine; the host's
/// own players have none.
#[test]
fn a_machines_ping_is_measured_and_told_to_all() {
    let (host, port) = wire_host();
    let at = SocketAddr::from(([127, 0, 0, 1], port));
    let guest = Session::join_with(at, b"").expect("joined");
    let mine = guest
        .create_player("guest", &[1], None)
        .expect("the guest's player");
    let theirs = host
        .create_player("host", &[2], None)
        .expect("the host's player");
    let mut seen = (None, None);
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        seen = (host.ping_of(mine), guest.ping_of(mine));
        if seen.0.is_some() && seen.1.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let (on_host, on_guest) = (seen.0.expect("measured"), seen.1.expect("told"));
    assert!(on_host < 1000 && on_guest < 5000);
    assert_eq!(host.ping_of(theirs), None);
    assert_eq!(guest.ping_of(theirs), None);
    guest.close();
    host.close();
}

/// A frame of a kind the host does not know is passed over: the connection goes on.
#[test]
fn a_frame_of_an_unknown_kind_is_passed_over() {
    let (host, port) = wire_host();
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    host_frame(&mut peer).expect("the welcome");
    write_frame(&mut peer, &[0xEE, 1, 2, 3]).unwrap();
    let make = [
        vec![REQUEST],
        le(&[0]),
        vec![0],
        le(&[1]),
        b"p".to_vec(),
        le(&[2]),
        vec![9, 9],
    ]
    .concat();
    write_frame(&mut peer, &make).unwrap();
    let mut answered = false;
    for _ in 0..4 {
        let frame = host_frame(&mut peer).expect("a frame");
        if frame[0] == REPLY {
            answered = true;
            break;
        }
    }
    assert!(answered);
    host.close();
}

/// A `PONG` counts only for a ping the machine was sent and has not answered: any other makes
/// the host send nothing.
#[test]
fn a_pong_without_a_ping_is_passed_over() {
    let (host, port) = wire_host();
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    host_frame(&mut peer).expect("the welcome");
    let pong = |stamp: u32| [vec![PONG], le(&[stamp])].concat();
    // What the host sent while listening: whether a `PINGS`, and the stamp of the last ping (the
    // host remembers only the latest few, so the answer goes at once). Listening ends when `done`
    // says so of what was heard, or at `ceiling`: a thing that must happen is waited for up to a
    // generous ceiling (a loaded machine is slow, not wrong), a thing that must not happen is
    // listened for during a short window.
    let listen =
        |peer: &mut TcpStream, ceiling: Duration, done: &dyn Fn(bool, Option<u32>) -> bool| {
            peer.set_read_timeout(Some(Duration::from_millis(20)))
                .unwrap();
            let (mut told, mut stamp) = (false, None);
            let until = Instant::now() + ceiling;
            while Instant::now() < until && !done(told, stamp) {
                if let Ok(frame) = read_frame(peer) {
                    told |= frame[0] == PINGS;
                    if frame[0] == PING {
                        stamp = Some(u32::from_le_bytes(frame[1..5].try_into().unwrap()));
                    }
                }
            }
            (told, stamp)
        };
    let ceiling = Duration::from_secs(20);
    let window = Duration::from_millis(300);
    write_frame(&mut peer, &pong(0x1234_5678)).unwrap();
    let (told, stamp) = listen(&mut peer, ceiling, &|_, stamp| stamp.is_some());
    assert!(!told, "an unasked PONG was answered");
    let stamp = stamp.expect("a ping");
    // The ping's own answer counts once.
    write_frame(&mut peer, &pong(stamp)).unwrap();
    assert!(listen(&mut peer, ceiling, &|told, _| told).0);
    write_frame(&mut peer, &pong(stamp)).unwrap();
    assert!(!listen(&mut peer, window, &|_, _| false).0);
    host.close();
}

/// A connection whose writes block until it is released or cut: a machine that reads nothing.
#[derive(Clone)]
struct Stalled {
    released: Arc<AtomicBool>,
}

impl Read for Stalled {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Ok(0)
    }
}

impl Write for Stalled {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        while !self.released.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        Err(std::io::ErrorKind::BrokenPipe.into()).map(|()| data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Wire for Stalled {
    fn try_clone(&self) -> std::io::Result<Box<dyn Wire>> {
        Ok(Box::new(self.clone()))
    }

    fn shutdown(&self) -> std::io::Result<()> {
        self.released.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn set_read_timeout(&self, _: Option<Duration>) -> std::io::Result<()> {
        Ok(())
    }

    fn set_write_timeout(&self, _: Option<Duration>) -> std::io::Result<()> {
        Ok(())
    }
}

/// A machine that has stopped reading holds up the host's sends to the others: each machine's
/// frames go through a queue of its own, never under a lock all the sends share.
#[test]
fn a_machine_that_reads_nothing_holds_up_no_other() {
    let host = Session::host_over(wire_desc(), 0, b"");
    let (host_end, guest_end) = Pipe::pair();
    host.serve_wire(Box::new(host_end));
    let guest = Session::join_over(Box::new(guest_end), 0, b"").expect("joined");
    let stalled = Stalled {
        released: Arc::new(AtomicBool::new(false)),
    };
    let released = stalled.released.clone();
    host.links
        .lock()
        .unwrap()
        .insert(99, Arc::new(Link::new(Box::new(stalled)).expect("a link")));
    for _ in 0..50 {
        host.to_machine(99, &[PING, 1, 0, 0, 0]);
    }
    assert!(host.create_player("host", &[], None).is_ok());
    // (Both sends returned: a send held up by the stalled machine would not get here.)
    // The machine that reads was told all the same.
    for _ in 0..200 {
        if !guest.world().players.is_empty() {
            released.store(true, Ordering::SeqCst);
            host.close();
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    released.store(true, Ordering::SeqCst);
    panic!("the other machine was never told");
}

/// A machine that is too slow to follow (its queue full) is cut, and sending goes on.
#[test]
fn a_machine_whose_queue_fills_is_cut() {
    let stalled = Stalled {
        released: Arc::new(AtomicBool::new(false)),
    };
    let released = stalled.released.clone();
    let link = Link::new(Box::new(stalled)).expect("a link");
    for _ in 0..10_000 {
        link.send(&[PING, 1, 0, 0, 0]);
    }
    assert!(
        released.load(Ordering::SeqCst),
        "the connection was not cut"
    );
}

/// A joined machine that hears nothing from its host for the silence it allows has lost the
/// session, as when the connection ends.
#[test]
fn a_host_that_goes_silent_loses_the_session() {
    let (host_end, guest_end) = Pipe::pair();
    let session = Session::new(2, World::default(), 0, None);
    let reader = session.clone();
    let follow = std::thread::spawn(move || {
        reader.follow_host(Box::new(guest_end), Duration::from_millis(20));
    });
    follow.join().expect("the reader ends on its own");
    assert!(session.lock().lost);
    drop(host_end);
}

/// A frame announced long and then not sent is not held: the bytes that came are all there is.
#[test]
fn a_long_announced_frame_that_never_comes_is_an_error() {
    let (mut sender, mut receiver) = Pipe::pair();
    receiver
        .set_read_timeout(Some(Duration::from_millis(20)))
        .expect("a timeout");
    sender
        .write_all(&(FRAME_MOST as u32).to_le_bytes())
        .expect("a length");
    sender.write_all(&[1, 2, 3]).expect("a little");
    assert!(read_frame(&mut receiver).is_err());
}

/// Guards the round trips' average against a machine that gives back a stamp from far in the
/// future: the trip is then near the top of the range, and the sums stay in range.
#[test]
fn a_round_trip_average_cannot_overflow() {
    assert_eq!(host::moving_average(100, 20), 80);
    assert_eq!(host::moving_average(0, 0), 0);
    assert_eq!(host::moving_average(u32::MAX, u32::MAX), u32::MAX);
    assert_eq!(
        host::moving_average(u32::MAX, 0),
        (u64::from(u32::MAX) * 3 / 4) as u32
    );
}

/// A welcome as a host that does not keep to the limits would send it: `players` players with
/// names of `name_len` bytes. The welcome waits in the connection before the join is made.
fn welcome_over_limits(players: u32, name_len: usize) -> Result<Arc<Session>, NetError> {
    let (mut host_end, guest_end) = Pipe::pair();
    let mut welcome = W::default()
        .u8(WELCOME)
        .u32(2)
        .desc(&wire_desc())
        .u32(players);
    for id in 0..players {
        let player = Player {
            name: "n".repeat(name_len),
            data: vec![],
            machine: 1,
        };
        welcome = welcome.u32(id + 1).player(&player);
    }
    welcome = welcome.u32(0);
    write_frame(&mut host_end, &welcome.0).unwrap();
    Session::join_over(Box::new(guest_end), 0, b"")
}

/// Guards the joining machine against a host that lists more players than a session holds, or
/// names longer than one allows: the join is refused, nothing is held.
#[test]
fn a_welcome_past_the_limits_is_refused() {
    let joined = welcome_over_limits(PLAYERS_MOST as u32, 4).expect("a welcome at the limit");
    assert_eq!(joined.world().players.len(), PLAYERS_MOST);
    joined.close();
    assert_eq!(
        welcome_over_limits(PLAYERS_MOST as u32 + 1, 4).err(),
        Some(NetError::NoConnection)
    );
    assert_eq!(
        welcome_over_limits(1, NAME_MOST_FOR_TEST + 1).err(),
        Some(NetError::NoConnection)
    );
}

/// The longest name a session holds (`rc2k_core::net::protocol::fits`).
const NAME_MOST_FOR_TEST: usize = 0x100;

// ---- the host's mods ----

/// A host with two mods: one of 100 000 bytes (four pieces), one that is gone since it was offered.
struct TestMods;

impl ModsHost for TestMods {
    fn offer(&self) -> Vec<u8> {
        use rc2k_core::mods::fingerprint::Fingerprint;
        use rc2k_core::mods::id::ModId;
        use rc2k_core::mods::manifest::Version;
        use rc2k_core::mods::record::ModRecord;
        use rc2k_core::net::mod_sync::{Offer, Offered};
        let offered = |id: &str| Offered {
            record: ModRecord {
                id: ModId::new(id).unwrap(),
                version: Version {
                    major: 1,
                    minor: 0,
                    patch: 0,
                },
                fingerprint: Fingerprint(7),
                areas: 0,
                settings: Vec::new(),
            },
            bytes: 100,
            files: 1,
        };
        Offer {
            mods: ["big", "empty", "gone"].map(offered).to_vec(),
        }
        .encode()
    }

    fn bundle(&self, id: &str) -> Option<Vec<u8>> {
        match id {
            "big" => Some((0..100_000u32).map(|n| (n % 251) as u8).collect()),
            "empty" => Some(Vec::new()),
            _ => None,
        }
    }
}

/// Waits (at most five seconds) until `ready` says so.
fn wait_until(ready: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !ready() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(ready(), "not within five seconds");
}

fn joined_guest(host_port: u16) -> Arc<Session> {
    let at = SocketAddr::from(([127, 0, 0, 1], host_port));
    Session::join_with(at, b"").expect("joined")
}

#[test]
fn a_machine_that_joins_is_told_the_hosts_offer_and_a_host_with_none_tells_an_empty_one() {
    let (host, port) = wire_host();
    let bare = joined_guest(port);
    wait_until(|| bare.host_offer().is_some());
    assert_eq!(
        rc2k_core::net::mod_sync::Offer::decode(&bare.host_offer().unwrap()),
        Ok(rc2k_core::net::mod_sync::Offer::default())
    );
    host.set_mods_host(Arc::new(TestMods));
    // A machine that was there is told when the host's mods are set.
    wait_until(|| bare.host_offer() == Some(TestMods.offer()));
    let later = joined_guest(port);
    wait_until(|| later.host_offer() == Some(TestMods.offer()));
    bare.close();
    later.close();
    host.close();
}

#[test]
fn the_host_sends_the_mods_asked_for_in_pieces() {
    let (host, port) = wire_host();
    host.set_mods_host(Arc::new(TestMods));
    let guest = joined_guest(port);
    guest.want_mods(&["big".into(), "empty".into(), "gone".into()]);
    wait_until(|| {
        guest.mod_arrival("gone") == ModArrival::Unavailable && guest.mods_progress().0 == 100_000
    });
    let ModArrival::Arrived(big) = guest.mod_arrival("big") else {
        panic!("the big mod");
    };
    let expected: Vec<u8> = (0..100_000u32).map(|n| (n % 251) as u8).collect();
    assert_eq!(big, expected);
    assert_eq!(guest.mod_arrival("empty"), ModArrival::Arrived(Vec::new()));
    // Given once.
    assert_eq!(guest.mod_arrival("big"), ModArrival::Waiting);
    assert_eq!(guest.mods_failure(), None);
    guest.close();
    host.close();
}

/// A mod is sent once to a connection: asked for again, the machine is told it is not sent, and a
/// machine that joins anew is sent it.
#[test]
fn a_mod_asked_for_again_on_one_connection_is_not_sent_again() {
    let (host, port) = wire_host();
    host.set_mods_host(Arc::new(TestMods));
    let guest = joined_guest(port);
    guest.want_mods(&["big".into()]);
    wait_until(|| guest.mods_progress().0 == 100_000 && host.lock().transferring.is_empty());
    assert!(matches!(guest.mod_arrival("big"), ModArrival::Arrived(_)));
    guest.want_mods(&["big".into(), "empty".into()]);
    wait_until(|| guest.mod_arrival("big") == ModArrival::Unavailable);
    // What was not asked for before still comes, and nothing more of the first.
    // (An arrival is given once, and the wait looks again after it is over.)
    let came = std::cell::Cell::new(false);
    wait_until(|| {
        if guest.mod_arrival("empty") == ModArrival::Arrived(Vec::new()) {
            came.set(true);
        }
        came.get()
    });
    assert_eq!(guest.mods_progress().0, 100_000);
    guest.close();
    let anew = joined_guest(port);
    anew.want_mods(&["big".into()]);
    wait_until(|| anew.mods_progress().0 == 100_000);
    anew.close();
    host.close();
}

/// A host whose bundle of "empty" cannot be made (a panic), with the mods of `TestMods`.
struct FailingMods {
    /// How many times the bundle was asked for and failed.
    failed: Arc<std::sync::atomic::AtomicUsize>,
}

impl ModsHost for FailingMods {
    fn offer(&self) -> Vec<u8> {
        TestMods.offer()
    }

    fn bundle(&self, id: &str) -> Option<Vec<u8>> {
        if id == "empty" {
            self.failed
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            panic!("the bundle of this mod fails");
        }
        TestMods.bundle(id)
    }
}

/// A bundle that panics gives its turn back: after more such panics than the host makes
/// transfers at once, a machine is still sent what it asks for.
#[test]
fn a_bundle_that_panics_leaves_the_hosts_turns_free() {
    let (host, port) = wire_host();
    let failed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    host.set_mods_host(Arc::new(FailingMods {
        failed: failed.clone(),
    }));
    for n in 0..=TRANSFERS_MOST {
        let guest = joined_guest(port);
        guest.want_mods(&["empty".into()]);
        wait_until(|| {
            failed.load(std::sync::atomic::Ordering::SeqCst) == n + 1
                && host.lock().transferring.is_empty()
        });
        guest.close();
    }
    assert_eq!(*host.transfers.lock().unwrap(), 0);
    let guest = joined_guest(port);
    guest.want_mods(&["big".into()]);
    wait_until(|| guest.mods_progress().0 == 100_000);
    guest.close();
    host.close();
}

/// A list of mods longer than one may be is not kept, and the player is told so: it is never as
/// if the host had offered nothing.
#[test]
fn a_list_of_mods_that_is_too_long_is_given_up_with_the_reason() {
    let (host, port) = wire_host();
    let guest = joined_guest(port);
    let long = vec![0xA5; rc2k_core::net::mod_sync::OFFER_BYTES_MOST + 1];
    guest.take_mods_offer(long.clone());
    assert_ne!(guest.host_offer(), Some(long));
    assert!(guest.mods_failure().unwrap().contains("more than"));
    guest.close();
    host.close();
}

#[test]
fn a_piece_nobody_asked_for_ends_the_receiving() {
    // A host that sends a mod the machine did not ask for.
    let (host, port) = wire_host();
    host.set_mods_host(Arc::new(TestMods));
    let guest = joined_guest(port);
    wait_until(|| guest.host_offer().is_some());
    guest.take_mod_piece("big", 3, 0, &[1, 2, 3]);
    assert!(guest.mods_failure().unwrap().contains("not asked for"));
    assert_eq!(guest.mod_arrival("big"), ModArrival::Waiting);
    guest.close();
    host.close();
}

#[test]
fn a_machine_cannot_have_a_mod_sent_that_is_not_offered_or_ask_for_too_many() {
    let (host, port) = wire_host();
    host.set_mods_host(Arc::new(TestMods));
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    assert_eq!(host_frame(&mut peer).unwrap().first(), Some(&WELCOME));
    // More ids than a host may have: the machine is cut.
    let mut w = W::default().u8(MOD_WANT).u32(1000);
    for n in 0..1000 {
        w = w.str(&format!("m{n}"));
    }
    write_frame(&mut peer, &w.0).unwrap();
    let ended = (0..200).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        read_frame(&mut peer).is_err_and(|e| {
            e.kind() != std::io::ErrorKind::WouldBlock && e.kind() != std::io::ErrorKind::TimedOut
        })
    });
    assert!(ended);
    host.close();
}

/// A list of ids that ends before its count says is a broken frame: the machine is cut and no mod
/// is sent for the ids that did come.
#[test]
fn a_cut_short_list_of_wanted_mods_cuts_the_machine() {
    let (host, port) = wire_host();
    host.set_mods_host(Arc::new(TestMods));
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    assert_eq!(host_frame(&mut peer).unwrap().first(), Some(&WELCOME));
    let w = W::default().u8(MOD_WANT).u32(3).str("big");
    write_frame(&mut peer, &w.0).unwrap();
    let mut data = false;
    let ended = (0..200).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        match read_frame(&mut peer) {
            Ok(frame) => {
                data |= frame.first() == Some(&MOD_DATA);
                false
            }
            Err(e) => {
                e.kind() != std::io::ErrorKind::WouldBlock
                    && e.kind() != std::io::ErrorKind::TimedOut
            }
        }
    });
    assert!(ended && !data);
    host.close();
}

/// A name that is not in the host's offer is not sent, and no thread is made for it.
#[test]
fn a_mod_that_is_not_offered_is_not_sent() {
    let (host, port) = wire_host();
    host.set_mods_host(Arc::new(TestMods));
    let guest = joined_guest(port);
    guest.want_mods(&["not_offered".into()]);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(guest.mod_arrival("not_offered"), ModArrival::Waiting);
    assert_eq!(guest.mods_progress().0, 0);
    guest.close();
    host.close();
}

#[test]
fn the_hosts_stage_is_told_when_a_machine_joins_and_when_it_changes() {
    let (host, port) = wire_host();
    host.set_stage("mine:ridge", &[]);
    let early = joined_guest(port);
    wait_until(|| early.stage() == "mine:ridge");
    // A change reaches the machines that are there, and a machine that joins after is told it.
    host.set_stage("", b"order");
    wait_until(|| early.stage().is_empty() && early.course() == b"order");
    host.set_stage("mine:flat", &[]);
    let late = joined_guest(port);
    wait_until(|| {
        late.stage() == "mine:flat" && early.stage() == "mine:flat" && early.course().is_empty()
    });
    // Only the host chooses, and too long a text is not taken.
    late.set_stage("other:thing", &[]);
    host.set_stage(&"x".repeat(STAGE_TEXT_MOST + 1), &[]);
    host.set_stage("mine:long", &vec![0; COURSE_ORDER_MOST + 1]);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        (host.stage().as_str(), late.stage().as_str()),
        ("mine:flat", "mine:flat")
    );
    early.close();
    late.close();
    host.close();
}

#[test]
fn a_machine_of_the_old_protocol_is_refused_with_its_reason() {
    let (host, port) = wire_host();
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], b"RC2KNET7".to_vec()].concat()).unwrap();
    let answer = host_frame(&mut peer).unwrap();
    assert_eq!(answer.first(), Some(&REFUSE));
    host.close();
}

/// Guards the frame that tells a machine the stage: the kind, the text and the course order.
#[test]
fn the_stage_frame_is_frozen() {
    let (host, port) = wire_host();
    host.set_stage("mine:ridge", b"ab");
    let mut peer = connect(port);
    write_frame(&mut peer, &[vec![JOIN], MAGIC.to_vec()].concat()).unwrap();
    assert_eq!(host_frame(&mut peer).unwrap().first(), Some(&WELCOME));
    let frame = loop {
        let frame = read_frame(&mut peer).unwrap();
        if frame.first() == Some(&STAGE) {
            break frame;
        }
    };
    assert_eq!(
        frame,
        [
            vec![STAGE],
            le(&[10]),
            b"mine:ridge".to_vec(),
            le(&[2]),
            b"ab".to_vec()
        ]
        .concat()
    );
    host.close();
}

// ---- a transport that holds a bounded amount unsent (as Steam's relay connections do) ----

/// What `Buffered` may hold unsent (Steam's default send buffer).
const BUFFER_ROOM: usize = 512 << 10;
/// What a `Buffered` connection passes on each millisecond: far slower than the host writes.
const DRAIN_PER_MS: usize = 48 << 10;

/// The messages a `Buffered` connection holds and has not passed on yet.
#[derive(Default)]
struct Unsent {
    messages: VecDeque<Vec<u8>>,
    bytes: usize,
    /// How many times a message did not fit.
    refused: usize,
}

/// One end of an in-memory connection whose writes go into a buffer of `BUFFER_ROOM` bytes,
/// passed on slowly by a thread of its own; a message that does not fit is refused with Steam's
/// "limit exceeded", and the write waits and tries again as the Steam transport's does.
#[derive(Clone)]
struct Buffered {
    pipe: Pipe,
    unsent: Arc<Mutex<Unsent>>,
    over: Arc<AtomicBool>,
}

impl Buffered {
    fn new(pipe: Pipe) -> Buffered {
        let wire = Buffered {
            pipe,
            unsent: Arc::default(),
            over: Arc::default(),
        };
        let (mut out, unsent, over) = (wire.pipe.clone(), wire.unsent.clone(), wire.over.clone());
        std::thread::spawn(move || {
            while !over.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
                let mut passed = 0;
                let mut u = unsent.lock().unwrap();
                while passed < DRAIN_PER_MS
                    && let Some(message) = u.messages.pop_front()
                {
                    u.bytes -= message.len();
                    passed += message.len();
                    let _ = out.write(&message);
                }
            }
        });
        wire
    }
}

impl Read for Buffered {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        self.pipe.read(out)
    }
}

impl Write for Buffered {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        use rc2k_core::net::steam_callbacks::{RESULT_LIMIT_EXCEEDED, RESULT_OK};
        rc2k_core::net::steam_send::send_waiting(
            || {
                let mut u = self.unsent.lock().unwrap();
                if u.bytes + data.len() > BUFFER_ROOM {
                    u.refused += 1;
                    return RESULT_LIMIT_EXCEEDED;
                }
                u.bytes += data.len();
                u.messages.push_back(data.to_vec());
                RESULT_OK
            },
            || self.over.load(Ordering::SeqCst),
            Some(Duration::from_secs(5)),
            Instant::now,
            std::thread::sleep,
        )
        .map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Wire for Buffered {
    fn try_clone(&self) -> std::io::Result<Box<dyn Wire>> {
        Ok(Box::new(self.clone()))
    }

    fn shutdown(&self) -> std::io::Result<()> {
        self.over.store(true, Ordering::SeqCst);
        self.pipe.shutdown()
    }

    fn set_read_timeout(&self, limit: Option<Duration>) -> std::io::Result<()> {
        self.pipe.set_read_timeout(limit)
    }

    fn set_write_timeout(&self, _: Option<Duration>) -> std::io::Result<()> {
        Ok(())
    }
}

/// The size of `LargeMod`'s one mod.
const LARGE_MOD_BYTES: usize = 12 << 20;

/// A host with one mod of 12 MB.
struct LargeMod;

impl LargeMod {
    fn bundle_bytes() -> Vec<u8> {
        (0..LARGE_MOD_BYTES as u32)
            .map(|n| (n % 253) as u8)
            .collect()
    }
}

impl ModsHost for LargeMod {
    fn offer(&self) -> Vec<u8> {
        use rc2k_core::mods::fingerprint::Fingerprint;
        use rc2k_core::mods::id::ModId;
        use rc2k_core::mods::manifest::Version;
        use rc2k_core::mods::record::ModRecord;
        use rc2k_core::net::mod_sync::{Offer, Offered};
        Offer {
            mods: vec![Offered {
                record: ModRecord {
                    id: ModId::new("large").unwrap(),
                    version: Version {
                        major: 1,
                        minor: 0,
                        patch: 0,
                    },
                    fingerprint: Fingerprint(9),
                    areas: 0,
                    settings: Vec::new(),
                },
                bytes: LARGE_MOD_BYTES as u32,
                files: 1,
            }],
        }
        .encode()
    }

    fn bundle(&self, id: &str) -> Option<Vec<u8>> {
        (id == "large").then(Self::bundle_bytes)
    }
}

/// A 12 MB mod over a connection that holds 512 KB unsent and passes it on slowly arrives
/// whole: a full buffer is waited for, never taken for a lost machine.
#[test]
fn a_large_mod_arrives_whole_over_a_connection_with_a_small_send_buffer() {
    let host = Session::host_over(wire_desc(), 0, b"");
    host.set_mods_host(Arc::new(LargeMod));
    let (host_end, guest_end) = Pipe::pair();
    let host_end = Buffered::new(host_end);
    let unsent = host_end.unsent.clone();
    host.serve_wire(Box::new(host_end));
    let guest = Session::join_over(Box::new(guest_end), 0, b"").expect("joined");
    wait_until(|| guest.host_offer().is_some());
    guest.want_mods(&["large".into()]);
    let until = Instant::now() + Duration::from_secs(60);
    let arrived = loop {
        match guest.mod_arrival("large") {
            ModArrival::Arrived(bytes) => break bytes,
            ModArrival::Unavailable => panic!("the host does not send it"),
            ModArrival::Waiting => {}
        }
        assert!(!guest.is_lost(), "the host was lost");
        assert_eq!(guest.mods_failure(), None);
        assert!(Instant::now() < until, "not within a minute");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(arrived == LargeMod::bundle_bytes(), "the bytes as sent");
    assert!(
        unsent.lock().unwrap().refused > 0,
        "the buffer was full at times"
    );
    guest.close();
    host.close();
}
