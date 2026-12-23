//! Sending one message over a connection whose library keeps a bounded buffer of unsent data and
//! refuses a message that does not fit (Steam's networking sockets answer "limit exceeded"):
//! the sender waits while the buffer drains and tries again, as a blocking socket's write waits
//! for the line. It gives up when the connection ends, when the buffer stays full too long, or
//! on any other refusal.

use super::steam_callbacks::{RESULT_LIMIT_EXCEEDED, RESULT_OK};
use std::fmt;
use std::time::{Duration, Instant};

/// How long a sender waits before it tries a refused message again.
pub const RETRY_EVERY: Duration = Duration::from_millis(2);

/// Why a message was not sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendFailure {
    /// The connection ended (or was closed here) before the message went.
    Ended,
    /// The buffer stayed full for this long: the other machine takes nothing.
    Stalled(Duration),
    /// The library refused the message with this result (Steam's `EResult`).
    Refused(i32),
}

impl fmt::Display for SendFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SendFailure::Ended => write!(f, "the connection had ended"),
            SendFailure::Stalled(for_how_long) => {
                write!(f, "nothing could be sent for {} s", for_how_long.as_secs())
            }
            SendFailure::Refused(result) => write!(f, "Steam refused it (result {result})"),
        }
    }
}

/// Sends a message: `try_send` makes one try and gives the library's result. A full buffer is
/// tried again every `RETRY_EVERY` (`pause` waits) until the message is taken, `ended` says the
/// connection is over, or the buffer has stayed full for `stall_most` (`None`: for as long as
/// the connection lasts). `now` is the clock.
pub fn send_waiting(
    mut try_send: impl FnMut() -> i32,
    ended: impl Fn() -> bool,
    stall_most: Option<Duration>,
    mut now: impl FnMut() -> Instant,
    mut pause: impl FnMut(Duration),
) -> Result<(), SendFailure> {
    let started = now();
    loop {
        if ended() {
            return Err(SendFailure::Ended);
        }
        match try_send() {
            RESULT_OK => return Ok(()),
            RESULT_LIMIT_EXCEEDED => {}
            other => return Err(SendFailure::Refused(other)),
        }
        let waited = now().saturating_duration_since(started);
        if let Some(most) = stall_most
            && waited >= most
        {
            return Err(SendFailure::Stalled(waited));
        }
        pause(RETRY_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A library buffer of `room` bytes that drains `per_pause` bytes each time the sender
    /// waits, on a clock that moves only when it waits.
    struct FakeBuffer {
        room: usize,
        held: Cell<usize>,
        per_pause: usize,
        clock: Cell<Duration>,
        start: Instant,
    }

    impl FakeBuffer {
        fn new(room: usize, per_pause: usize) -> FakeBuffer {
            FakeBuffer {
                room,
                held: Cell::new(0),
                per_pause,
                clock: Cell::new(Duration::ZERO),
                start: Instant::now(),
            }
        }

        fn send(&self, len: usize, stall_most: Option<Duration>) -> Result<(), SendFailure> {
            send_waiting(
                || {
                    if self.held.get() + len > self.room {
                        RESULT_LIMIT_EXCEEDED
                    } else {
                        self.held.set(self.held.get() + len);
                        RESULT_OK
                    }
                },
                || false,
                stall_most,
                || self.start + self.clock.get(),
                |d| {
                    self.clock.set(self.clock.get() + d);
                    self.held
                        .set(self.held.get().saturating_sub(self.per_pause));
                },
            )
        }
    }

    #[test]
    fn a_full_buffer_is_waited_for_and_every_message_goes() {
        // 512 KB of room, 32 KB messages, a slow line: 12 MB goes whole.
        let buffer = FakeBuffer::new(512 << 10, 256);
        let mut sent = 0usize;
        while sent < 12 << 20 {
            buffer
                .send(32 << 10, Some(Duration::from_secs(5)))
                .expect("sent after a wait");
            sent += 32 << 10;
        }
        assert!(
            buffer.clock.get() > Duration::ZERO,
            "the buffer was full at times"
        );
    }

    #[test]
    fn a_buffer_that_never_drains_gives_up_after_the_stall_limit() {
        let buffer = FakeBuffer::new(10, 0);
        buffer.send(10, None).expect("fits");
        assert_eq!(
            buffer.send(1, Some(Duration::from_secs(5))),
            Err(SendFailure::Stalled(Duration::from_secs(5)))
        );
    }

    #[test]
    fn an_ended_connection_or_another_refusal_ends_the_send_at_once() {
        let start = Instant::now();
        let tries = Cell::new(0);
        let ended = send_waiting(
            || {
                tries.set(tries.get() + 1);
                RESULT_LIMIT_EXCEEDED
            },
            || tries.get() >= 3,
            None,
            || start,
            |_| {},
        );
        assert_eq!(ended, Err(SendFailure::Ended));
        assert_eq!(tries.get(), 3);
        let refused = send_waiting(|| 3, || false, None, || start, |_| panic!("no wait"));
        assert_eq!(refused, Err(SendFailure::Refused(3)));
    }
}
