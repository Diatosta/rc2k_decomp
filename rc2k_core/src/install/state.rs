//! What the installation record says the installation is.

/// Whether the game is installed, as the record's status number says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstallState {
    /// Nothing is installed.
    #[default]
    None,
    /// The installation is whole.
    Installed,
    /// An install or an uninstall is under way (or was cut short).
    Working,
}

impl InstallState {
    /// The number the record file holds for an installed installation.
    const INSTALLED: u8 = 1;
    /// The number the record file holds while the work is under way.
    const WORKING: u8 = 0x80;

    /// The state a record's status number stands for: 0 none, 1 installed, any other number an
    /// unfinished piece of work.
    pub fn from_record(status: u8) -> InstallState {
        match status {
            0 => InstallState::None,
            Self::INSTALLED => InstallState::Installed,
            _ => InstallState::Working,
        }
    }

    /// The number the record file holds for the state.
    pub fn record_status(self) -> u8 {
        match self {
            InstallState::None => 0,
            InstallState::Installed => Self::INSTALLED,
            InstallState::Working => Self::WORKING,
        }
    }

    /// Whether anything is recorded as installed or being installed.
    pub fn is_recorded(self) -> bool {
        self != InstallState::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_numbers_are_the_ones_it_always_held() {
        for (status, state) in [
            (0, InstallState::None),
            (1, InstallState::Installed),
            (0x80, InstallState::Working),
        ] {
            assert_eq!(InstallState::from_record(status), state);
            assert_eq!(state.record_status(), status);
        }
    }

    #[test]
    fn another_number_reads_as_work_under_way() {
        for status in [2, 7, 0x7F, 0xFF] {
            let state = InstallState::from_record(status);
            assert_eq!(state, InstallState::Working);
            assert!(state.is_recorded());
        }
        assert!(!InstallState::None.is_recorded());
    }
}
