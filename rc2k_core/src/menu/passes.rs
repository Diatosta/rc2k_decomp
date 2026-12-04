//! The passes over the players after a stage (the inspection and the service area): who is looked
//! at, when the event is over, the service's minutes and money, and the pauses between the screens.

use super::player::Participation;

/// The pauses (ms): after the inspection's screen, after the fade in (service), after
/// an inspection page.
pub const SCREEN_PAUSE: u32 = 1000;
pub const FADE_PAUSE: u32 = 0xFA;
pub const INSPECTION_PAUSE: u32 = 0x4E2;

/// The keys the service area drops before its page.
pub const DROPPED_KEYS: u32 = 6;

/// The service's minutes: 900 more each service between stages; the
/// time trial's before its stage.
pub(crate) const SERVICE_MINUTES: u32 = 900;
pub const TIME_TRIAL_MINUTES: u32 = 0xA8C;

/// Whether a player's `entry` is taking part.
pub fn takes_part(entry: Participation) -> bool {
    entry == Participation::TakesPart
}

/// Whether a player's `entry` is that of one that failed the inspection.
pub fn failed_inspection(entry: Participation) -> bool {
    entry == Participation::FailedInspection
}

/// `service_pass`: a player is serviced when taking part and the service is due
/// (`EventState.service.due`; `due` asked only for a player taking part).
pub fn serviced(entry: Participation, due: impl FnOnce() -> bool) -> bool {
    takes_part(entry) && due()
}

/// The service's minutes after one more service.
pub fn more_minutes(minutes: u32) -> u32 {
    minutes.wrapping_add(SERVICE_MINUTES)
}

/// A serviced player's `service_spent`: the money spent times 100.
pub fn spent(money: u32) -> u32 {
    money.wrapping_mul(100)
}

/// The event goes on (`EventState.event_goes_on` stays 1) unless every player is out.
pub fn goes_on(out: u32, players: u32) -> bool {
    out != players
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        let (part, failed) = (Participation::TakesPart, Participation::FailedInspection);
        assert!(takes_part(part) && !takes_part(failed));
        assert!(failed_inspection(failed) && !failed_inspection(part));
        assert!(serviced(part, || true));
        assert!(!serviced(part, || false));
        assert!(!serviced(failed, || unreachable!()));
        assert_eq!(more_minutes(100), 1000);
        assert_eq!(more_minutes(u32::MAX), 899);
        assert_eq!(spent(0x0200_0000), 0x0800_0000u32.wrapping_mul(25));
        assert!(goes_on(1, 2) && !goes_on(2, 2));
    }
}
