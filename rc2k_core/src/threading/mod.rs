//! The game's threads: the shutdown's rules.

/// The quit switch once the game is shutting down.
pub const QUITTING: u32 = 1;

/// `threading::request_quit`: the shutdown thread starts only on the first request.
pub fn starts_shutdown(was: u32) -> bool {
    was != QUITTING
}

/// The threads the shutdown waits for (input, audio, the network's receiving thread), and
/// for how long at most (all of them, milliseconds).
pub(crate) const WAITED: usize = 3;
pub const WAIT_MS: u64 = 3000;

/// The thread handles as the wait gets them: the slots' handles pushed in order, so the last
/// first; let go in that order too.
pub fn wait_order<T>(handles: [T; WAITED]) -> [T; WAITED] {
    let [a, b, c] = handles;
    [c, b, a]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutdown() {
        assert!(starts_shutdown(0) && starts_shutdown(2) && !starts_shutdown(1));
        assert_eq!(wait_order([1, 2, 3]), [3, 2, 1]);
    }
}
