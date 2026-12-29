//! A joined machine's side of a session: joining, following the host's frames, asking it for
//! requests and losing the session.

use super::*;

impl Session {
    /// Joins the session whose host is at `at`, answering a locked host with `password`.
    pub fn join_with(at: SocketAddr, password: &[u8]) -> Result<Arc<Session>, NetError> {
        let stream = TcpStream::connect_timeout(&at, Duration::from_secs(5))
            .map_err(|_| NetError::NoConnection)?;
        let _ = stream.set_nodelay(true);
        Session::join_over(Box::new(stream), at.port(), password)
    }

    /// Joins over a connection already made to the host (`port` is what the session reports).
    pub fn join_over(
        mut stream: Box<dyn Wire>,
        port: u16,
        password: &[u8],
    ) -> Result<Arc<Session>, NetError> {
        write_frame(&mut stream, &W::default().u8(JOIN).raw(MAGIC).0)
            .map_err(|_| NetError::NoConnection)?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let answer = read_frame(&mut stream).map_err(|e| match e.kind() {
            // A host that ends the connection on the first frame is of an older version.
            std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::ConnectionAborted => NetError::Version,
            _ => NetError::Timeout,
        })?;
        let _ = stream.set_read_timeout(None);
        let mut answer = answer;
        if answer.first() == Some(&CHALLENGE) {
            // A locked session: the proof of the password for this challenge.
            let mut r = R(&answer[1..]);
            let (Some(salt), Some(challenge)) = (r.raw(), r.raw()) else {
                return Err(NetError::NoConnection);
            };
            let key = rc2k_core::net::password::key(&salt, password);
            let proof = rc2k_core::net::password::proof(&challenge, &key);
            write_frame(&mut stream, &W::default().u8(PROOF).raw(&proof).0)
                .map_err(|_| NetError::NoConnection)?;
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            answer = read_frame(&mut stream).map_err(|_| NetError::Timeout)?;
            let _ = stream.set_read_timeout(None);
        }
        let mut r = R(&answer);
        match r.u8() {
            Some(WELCOME) => {}
            Some(REFUSE) => {
                return Err(r.u32().map_or(NetError::NoNewPlayers, NetError::from_code));
            }
            _ => return Err(NetError::NoConnection),
        }
        let bad = NetError::NoConnection;
        let me = r.u32().ok_or(bad)?;
        // Machine 1 is the host: a joiner given that number (or none) would act as the host.
        if me < 2 {
            return Err(bad);
        }
        let desc = r.desc().ok_or(bad)?;
        let mut world = World {
            desc,
            ..Default::default()
        };
        // What the host lists is held to the limits every change is: a host that lists more, or
        // longer, is not one of this game's.
        let players = r.u32().ok_or(bad)?;
        if players as usize > PLAYERS_MOST {
            return Err(bad);
        }
        for _ in 0..players {
            let id = r.u32().ok_or(bad)?;
            let player = r.player().ok_or(bad)?;
            if !fits(&player.name, &player.data) {
                return Err(bad);
            }
            world.players.insert(id, player);
        }
        let groups = r.u32().ok_or(bad)?;
        if groups as usize > GROUPS_MOST {
            return Err(bad);
        }
        for _ in 0..groups {
            let id = r.u32().ok_or(bad)?;
            let group = r.group().ok_or(bad)?;
            if !fits(&group.name, &group.data) || group.members.len() > PLAYERS_MOST {
                return Err(bad);
            }
            world.groups.insert(id, group);
        }
        let _ = stream.set_write_timeout(Some(WRITE_WAIT));
        let session = Session::new(me, world, port, None);
        let reader = stream.try_clone().map_err(|_| bad)?;
        let link = Link::new(stream).ok_or(bad)?;
        session
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(1, Arc::new(link));
        let s = session.clone();
        std::thread::spawn(move || s.follow_host(reader, HOST_SILENCE));
        Ok(session)
    }

    /// The host's frames followed until the connection ends, or until nothing has come for
    /// `silence` (the host pings every second): the session is then lost.
    pub(super) fn follow_host(self: Arc<Self>, mut stream: Box<dyn Wire>, silence: Duration) {
        let _ = stream.set_read_timeout(Some(silence));
        while let Ok(frame) = read_frame(&mut stream) {
            let mut r = R(&frame);
            match r.u8() {
                Some(CHANGE) => {
                    let Some(change) = Change::read(&mut r) else {
                        break;
                    };
                    let events = {
                        let mut s = self.lock();
                        let messages = apply(&mut s.world, &change, self.me);
                        let to = s.events.keys().next().copied().unwrap_or(0);
                        for m in &messages {
                            s.wait(Incoming {
                                from: 0,
                                to,
                                data: m.clone(),
                            });
                        }
                        if messages.is_empty() {
                            vec![]
                        } else {
                            s.events.values().flatten().cloned().collect::<Vec<_>>()
                        }
                    };
                    for event in events {
                        event.set();
                    }
                }
                Some(KICKED) => {
                    // Put out by the host: the session is lost for this machine, with a line
                    // for the log saying why.
                    crate::program_log::log("net: the host put this machine out of the session");
                    break;
                }
                Some(DELIVER) => {
                    let (Some(from), Some(to), Some(data)) = (r.u32(), r.u32(), r.bytes()) else {
                        break;
                    };
                    let event = {
                        let mut s = self.lock();
                        s.wait(Incoming { from, to, data });
                        s.events.get(&to).cloned().flatten()
                    };
                    if let Some(event) = event {
                        event.set();
                    }
                }
                Some(REPLY) => {
                    let (Some(request), Some(result), Some(id)) = (r.u32(), r.u32(), r.u32())
                    else {
                        break;
                    };
                    let mut s = self.lock();
                    // only what was asked: a host cannot fill the map
                    if request < s.next_request {
                        s.replies.insert(request, answer_of(result, id));
                    }
                    drop(s);
                    self.answered.notify_all();
                }
                Some(PING) => {
                    let Some(stamp) = r.u32() else { break };
                    self.to_machine(1, &W::default().u8(PONG).u32(stamp).0);
                }
                Some(PINGS) => {
                    let Some(count) = r.u32() else { break };
                    let mut pings = HashMap::new();
                    let mut trips = HashMap::new();
                    for _ in 0..count.min(CONNECTIONS_MOST as u32) {
                        let (Some(machine), Some(ms), Some(last)) = (r.u32(), r.u32(), r.u32())
                        else {
                            break;
                        };
                        pings.insert(machine, ms);
                        trips.insert(machine, last);
                    }
                    let mut s = self.lock();
                    s.pings = pings;
                    s.trips = trips;
                }
                Some(MODS) => {
                    let Some(offer) = r.bytes() else { break };
                    self.take_mods_offer(offer);
                }
                Some(MOD_DATA) => {
                    let (Some(id), Some(total), Some(offset), Some(piece)) =
                        (r.str(), r.u32(), r.u32(), r.bytes())
                    else {
                        break;
                    };
                    self.take_mod_piece(&id, total, offset, &piece);
                }
                Some(MOD_UNAVAILABLE) => {
                    let Some(id) = r.str() else { break };
                    self.take_mod_unavailable(&id);
                }
                Some(STAGE) => {
                    let (Some(stage), Some(course)) = (r.str(), r.bytes()) else {
                        break;
                    };
                    self.take_stage(stage, course);
                }
                // A kind this machine does not know is passed over.
                Some(_) => {}
                None => break,
            }
        }
        if let Some(why) = stream.end_reason() {
            crate::program_log::log(&format!("net: the host's connection ended: {why}"));
            self.lock().lost_why = Some(why);
        }
        self.lose();
    }

    /// A joined machine: why the host's connection ended, when its transport told.
    pub fn lost_why(&self) -> Option<String> {
        self.lock().lost_why.clone()
    }

    /// The host's connection ended: the session lost.
    pub(super) fn lose(&self) {
        let events = {
            let mut s = self.lock();
            if s.lost {
                return;
            }
            s.lost = true;
            let to = s.events.keys().next().copied().unwrap_or(0);
            s.queue.push_back(Incoming {
                from: 0,
                to,
                data: system(&[DPSYS_SESSIONLOST], &[]),
            });
            s.events.values().flatten().cloned().collect::<Vec<_>>()
        };
        self.answered.notify_all();
        if !self.stop.is_set() {
            for event in events {
                event.set();
            }
        }
    }

    /// A request done by the host (here, or asked of it and waited for).
    pub(super) fn ask(&self, op: Op) -> Answer {
        if self.is_host() {
            return self.host_op(op, 1);
        }
        let request = {
            let mut s = self.lock();
            if s.lost {
                return Err(NetError::SessionLost);
            }
            let r = s.next_request;
            s.next_request += 1;
            r
        };
        self.to_machine(1, &op.write(W::default().u8(REQUEST).u32(request)).0);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut s = self.lock();
        loop {
            if let Some(answer) = s.replies.remove(&request) {
                return answer;
            }
            if s.lost {
                return Err(NetError::SessionLost);
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(NetError::Timeout);
            }
            s = self
                .answered
                .wait_timeout(s, deadline - now)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
    }
}
