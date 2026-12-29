//! A machine's outgoing side: frames go into a queue that a thread of its own writes to the
//! connection, in the order they were queued. Sending never waits for the machine, so one that
//! has stopped reading holds up nobody else; a connection whose write fails (or whose queue
//! fills) is cut, which ends its reader.

use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};

use super::*;

/// How many frames may wait for one machine before it is given up as too slow.
const QUEUED_MOST: usize = 4096;
/// How many frames of a mod's transfer wait for one machine at a time: the rest of the transfer
/// is queued as these are written, so a transfer never holds more than this in memory.
const BULK_QUEUED_MOST: usize = 4;

/// How long the connection stays after the last frame, for the machine to read it: ended at once,
/// the frame could be lost with it (`wire::tell_and_end`).
const LAST_FRAME_STAYS: Duration = Duration::from_millis(150);

enum Outgoing {
    /// A frame to write.
    Frame(Vec<u8>),
    /// A last frame to write, the connection cut after it.
    Last(Vec<u8>),
}

pub(super) struct Link {
    queue: SyncSender<Outgoing>,
    /// Another handle on the connection, to cut it.
    wire: Mutex<Box<dyn Wire>>,
    /// Told once the writer has ended.
    ended: Mutex<Receiver<()>>,
    /// The cut for a full queue has been logged.
    full_logged: AtomicBool,
    /// The frames queued and not yet written.
    waiting: Arc<AtomicUsize>,
    /// False once the writer has ended.
    alive: Arc<AtomicBool>,
}

impl Link {
    /// The queue and its writing thread over `wire`; `None` when the connection cannot be
    /// duplicated.
    pub(super) fn new(wire: Box<dyn Wire>) -> Option<Link> {
        let mut writer = wire.try_clone().ok()?;
        let (queue, frames) = sync_channel::<Outgoing>(QUEUED_MOST);
        let (done, ended) = std::sync::mpsc::channel();
        let waiting = Arc::new(AtomicUsize::new(0));
        let written = waiting.clone();
        let alive = Arc::new(AtomicBool::new(true));
        let writer_alive = alive.clone();
        std::thread::spawn(move || {
            while let Ok(next) = frames.recv() {
                let (bytes, last) = match next {
                    Outgoing::Frame(bytes) => (bytes, false),
                    Outgoing::Last(bytes) => (bytes, true),
                };
                let result = write_frame(&mut writer, &bytes);
                written.fetch_sub(1, Ordering::Relaxed);
                if result.is_err() {
                    break;
                }
                if last {
                    std::thread::sleep(LAST_FRAME_STAYS);
                    break;
                }
            }
            // Whatever ended the writing, the connection ends with it.
            writer_alive.store(false, Ordering::Relaxed);
            let _ = writer.shutdown();
            let _ = done.send(());
        });
        Some(Link {
            queue,
            wire: Mutex::new(wire),
            ended: Mutex::new(ended),
            full_logged: AtomicBool::new(false),
            waiting,
            alive,
        })
    }

    /// `bytes` as a frame after those queued. A machine that has let the queue fill is cut.
    pub(super) fn send(&self, bytes: &[u8]) {
        self.waiting.fetch_add(1, Ordering::Relaxed);
        match self.queue.try_send(Outgoing::Frame(bytes.to_vec())) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                self.waiting.fetch_sub(1, Ordering::Relaxed);
                if !self.full_logged.swap(true, Ordering::Relaxed) {
                    crate::program_log::log("net: a machine is too slow to follow and is cut");
                }
                self.cut();
            }
            // The writer has ended and the connection with it.
            Err(TrySendError::Disconnected(_)) => {
                self.waiting.fetch_sub(1, Ordering::Relaxed);
            }
        }
    }

    /// `bytes` as a frame of a bulk transfer: waits until few frames are queued before it, so a
    /// long transfer is queued as it is written. False when the connection has ended or `stop`
    /// says the session is over (the frame is not sent).
    pub(super) fn send_bulk(&self, bytes: &[u8], stop: &Closing) -> bool {
        while self.waiting.load(Ordering::Relaxed) >= BULK_QUEUED_MOST {
            if stop.wait(Duration::from_millis(2)) || self.queue_ended() {
                return false;
            }
        }
        self.send(bytes);
        !self.queue_ended()
    }

    /// The connection is cut.
    fn cut(&self) {
        let _ = self
            .wire
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .shutdown();
    }

    /// Whether the writer has ended.
    fn queue_ended(&self) -> bool {
        !self.alive.load(Ordering::Relaxed)
    }

    /// `bytes` as the last frame: written after those queued, then the connection is cut.
    pub(super) fn send_last(&self, bytes: &[u8]) {
        self.waiting.fetch_add(1, Ordering::Relaxed);
        if self.queue.try_send(Outgoing::Last(bytes.to_vec())).is_err() {
            self.waiting.fetch_sub(1, Ordering::Relaxed);
            self.cut();
        }
    }

    /// Waits up to `limit` for the writer to end (after `send_last`); the connection is cut
    /// at once if it has not.
    pub(super) fn wait_sent(&self, limit: Duration) {
        let ended = self
            .ended
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .recv_timeout(limit);
        if ended.is_err() {
            self.cut();
        }
    }
}
