//! Telling that Steam has taken the controller. When the program starts Steam's library as an
//! application (Spacewar, the one network play runs as) and Steam Input is on for that
//! application, the client hides the real pad and offers a virtual one made after the
//! application's own controller settings, which may send nothing the menus use. SDL then reports
//! the real pad removed, or a "Steam" pad added, in the moments after the start.

/// How long after the library started a pad change still counts as Steam's doing (ms): the
/// client switches the controllers over within a few seconds.
pub const WINDOW_MS: u64 = 20_000;

/// A change in the devices SDL lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadChange<'a> {
    /// A device appeared, with its name.
    Added(&'a str),
    /// A device went.
    Removed,
}

/// Whether a device is one Steam makes (its virtual gamepad, or a Steam Controller).
pub fn is_steam_device(name: &str) -> bool {
    name.to_ascii_lowercase().contains("steam")
}

/// Whether `change`, `since_start_ms` after the Steam library started (None: it has not), is
/// Steam taking the controller: a device gone, or a Steam device come, in the window.
pub fn steam_took_pad(since_start_ms: Option<u64>, change: PadChange) -> bool {
    let Some(since) = since_start_ms else {
        return false;
    };
    if since > WINDOW_MS {
        return false;
    }
    match change {
        PadChange::Removed => true,
        PadChange::Added(name) => is_steam_device(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_going_soon_after_steam_started_is_steams() {
        assert!(steam_took_pad(Some(500), PadChange::Removed));
        assert!(steam_took_pad(Some(WINDOW_MS), PadChange::Removed));
    }

    #[test]
    fn a_steam_virtual_pad_coming_is_steams() {
        assert!(steam_took_pad(
            Some(2000),
            PadChange::Added("Steam Virtual Gamepad")
        ));
        assert!(!steam_took_pad(
            Some(2000),
            PadChange::Added("XInput Controller #1")
        ));
    }

    #[test]
    fn nothing_before_the_start_or_long_after_it_is() {
        assert!(!steam_took_pad(None, PadChange::Removed));
        assert!(!steam_took_pad(Some(WINDOW_MS + 1), PadChange::Removed));
        assert!(!steam_took_pad(
            Some(WINDOW_MS + 1),
            PadChange::Added("Steam Virtual Gamepad")
        ));
    }
}
