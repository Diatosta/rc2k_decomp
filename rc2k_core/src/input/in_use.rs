//! Whether the controller a player drives with is the one that has gone: what the race pauses for.
//!
//! A player with a controller chosen may still drive with the keyboard (both are read), so a
//! controller counts as in use only while it was the last of the two the player drove with. It is
//! in use from the race's start: a player who chose a controller is taken to drive with it until a
//! key says otherwise.

use crate::input::profile::RawInput;

/// How far an axis must go from where it was last seen to count as moved by the player: a quarter
/// of its half travel, well past the drift of a worn stick or a pedal's noise.
const AXIS_MOVED: i32 = 8192;

/// What a reading says of the controller in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It has gone.
    Lost,
    /// It is back.
    Back,
}

/// One device's use, from reading to reading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InUse {
    /// The controller's reading that later ones are measured from (`None`: not read yet).
    rest: Option<RawInput>,
    /// The keyboard was the last the player drove with.
    by_keys: bool,
    /// The controller has gone while it was in use, and has not come back.
    gone: bool,
}

impl InUse {
    /// A device not read yet.
    pub const fn new() -> Self {
        Self {
            rest: None,
            by_keys: false,
            gone: false,
        }
    }

    /// One reading of a device: `controller` whether the player has one chosen that the race took,
    /// `raw` what it reads (`None` once it has gone), `key_down` whether a key of the player's
    /// driving is down.
    pub fn read(
        &mut self,
        controller: bool,
        raw: Option<&RawInput>,
        key_down: bool,
    ) -> Option<Change> {
        if !controller {
            *self = Self::new();
            return None;
        }
        let Some(raw) = raw else {
            // Only a controller that was there can go.
            let was_there = self.rest.take().is_some();
            if !was_there || self.by_keys {
                return None;
            }
            self.gone = true;
            return Some(Change::Lost);
        };
        match &self.rest {
            None => self.rest = Some(*raw),
            Some(rest) if moved(rest, raw) => {
                self.rest = Some(*raw);
                self.by_keys = false;
            }
            Some(_) if key_down => self.by_keys = true,
            Some(_) => {}
        }
        std::mem::take(&mut self.gone).then_some(Change::Back)
    }
}

/// Whether the player moved something of the controller between the two readings.
fn moved(rest: &RawInput, now: &RawInput) -> bool {
    rest.buttons != now.buttons
        || rest.hats != now.hats
        || rest
            .axes
            .iter()
            .zip(&now.axes)
            .any(|(a, b)| (a - b).abs() >= AXIS_MOVED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steering(x: i32) -> RawInput {
        let mut raw = RawInput::default();
        raw.axes[0] = x;
        raw
    }

    const LOST: Option<Change> = Some(Change::Lost);

    #[test]
    fn a_controller_that_goes_is_lost_once_until_it_is_back() {
        let mut in_use = InUse::new();
        assert_eq!(in_use.read(true, Some(&steering(0)), false), None);
        assert_eq!(in_use.read(true, None, false), LOST);
        assert_eq!(in_use.read(true, None, false), None);
        assert_eq!(
            in_use.read(true, Some(&steering(0)), false),
            Some(Change::Back)
        );
        assert_eq!(in_use.read(true, Some(&steering(0)), false), None);
        assert_eq!(in_use.read(true, None, false), LOST, "a second time");
    }

    #[test]
    fn a_player_on_the_keyboard_loses_nothing() {
        // None chosen.
        let mut in_use = InUse::new();
        assert_eq!(in_use.read(false, None, true), None);
        assert_eq!(in_use.read(false, None, false), None);
        // One chosen, but the keys drive.
        in_use.read(true, Some(&steering(0)), false);
        in_use.read(true, Some(&steering(100)), true);
        in_use.read(true, Some(&steering(100)), false);
        assert_eq!(in_use.read(true, None, false), None);
        assert_eq!(in_use.read(true, Some(&steering(0)), false), None);
    }

    #[test]
    fn the_controller_is_in_use_again_once_it_moves() {
        let pressed = RawInput {
            buttons: 1,
            ..steering(0)
        };
        for moved in [steering(AXIS_MOVED), pressed] {
            let mut in_use = InUse::new();
            in_use.read(true, Some(&steering(0)), false);
            in_use.read(true, Some(&steering(0)), true);
            in_use.read(true, Some(&moved), false);
            assert_eq!(in_use.read(true, None, false), LOST);
        }
    }

    #[test]
    fn drift_is_not_driving() {
        let mut in_use = InUse::new();
        in_use.read(true, Some(&steering(0)), false);
        in_use.read(true, Some(&steering(0)), true);
        for x in [500, -900, 4000] {
            in_use.read(true, Some(&steering(x)), false);
        }
        assert_eq!(in_use.read(true, None, false), None);
    }

    #[test]
    fn a_controller_never_seen_is_not_lost() {
        assert_eq!(InUse::new().read(true, None, false), None);
    }
}
