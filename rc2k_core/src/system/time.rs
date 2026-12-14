//! The time stamp in save files: the local date and time to the minute in one dword (year,
//! then 4 bits of month, 5 of day, 5 of hour, 6 of minute). Also the start time, the
//! millisecond clock's override, and `system::wait_or_key`'s time running out.

/// The local time as Windows gives it (`SYSTEMTIME`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub weekday: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

/// The start time's nine bytes: weekday, day, month, the year as a word, hour, minute,
/// second, hundredths.
pub fn start_time(t: &LocalTime) -> [u8; 9] {
    let year = t.year.to_le_bytes();
    [
        t.weekday as u8,
        t.day as u8,
        t.month as u8,
        year[0],
        year[1],
        t.hour as u8,
        t.minute as u8,
        t.second as u8,
        (t.milliseconds as u32 / 10) as u8,
    ]
}

/// The game's clock: the override's time while there is one, else the host's `now`.
pub fn clock(now: Millis, overridden: Option<Millis>) -> Millis {
    overridden.unwrap_or(now)
}

pub fn pack(year: u16, month: u16, day: u16, hour: u16, minute: u16) -> u32 {
    let mut stamp = year as u32;
    for (bits, field) in [(4, month), (5, day), (5, hour), (6, minute)] {
        stamp = (stamp << bits) | field as u32;
    }
    stamp
}

/// A packed stamp's year, month, day, hour and minute (the inverse of `pack`).
pub fn unpack(stamp: u32) -> (u16, u16, u16, u16, u16) {
    let minute = (stamp & 0x3F) as u16;
    let hour = ((stamp >> 6) & 0x1F) as u16;
    let day = ((stamp >> 11) & 0x1F) as u16;
    let month = ((stamp >> 16) & 0xF) as u16;
    let year = (stamp >> 20) as u16;
    (year, month, day, hour, minute)
}

/// A packed stamp as `YYYY-MM-DD hh:mm`; empty for a stamp that is no date (no month or day).
pub fn stamp_text(stamp: u32) -> String {
    let (year, month, day, hour, minute) = unpack(stamp);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return String::new();
    }
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

/// A reading of the game's millisecond clock: a count of ms that wraps round at 2^32. Readings
/// are only compared by their difference, never by size, so a wrap between two of them is
/// harmless.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Millis(u32);

impl Millis {
    /// The reading `ms` on the clock.
    pub const fn new(ms: u32) -> Self {
        Millis(ms)
    }

    /// The clock's count of ms, for the records that keep it as a number.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The ms from the `earlier` reading to this one (wrapping).
    pub fn since(self, earlier: Millis) -> u32 {
        self.0.wrapping_sub(earlier.0)
    }

    /// The reading `ms` after this one (wrapping): the time a wait of `ms` from now ends.
    pub fn after(self, ms: u32) -> Millis {
        Millis(self.0.wrapping_add(ms))
    }

    /// Whether this reading is at or past `end` (a signed difference, so that the clock may
    /// wrap): the time of a wait is up.
    pub fn has_reached(self, end: Millis) -> bool {
        self.since(end) as i32 >= 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_and_clock() {
        let t = LocalTime {
            year: 2026,
            month: 10,
            weekday: 3,
            day: 21,
            hour: 13,
            minute: 5,
            second: 59,
            milliseconds: 999,
        };
        assert_eq!(start_time(&t), [3, 21, 10, 0xEA, 0x07, 13, 5, 59, 99]);
        assert_eq!(clock(Millis::new(5), Some(Millis::new(7))), Millis::new(7));
        assert_eq!(clock(Millis::new(5), None), Millis::new(5));
    }

    #[test]
    fn pack() {
        assert_eq!(
            super::pack(2026, 10, 21, 13, 5),
            ((((2026 << 4 | 10) << 5 | 21) << 5 | 13) << 6) | 5
        );
    }

    #[test]
    fn waits() {
        let end = |start: u32, ms: u32| Millis::new(start).after(ms);
        assert!(!Millis::new(149).has_reached(end(100, 50)));
        assert!(Millis::new(150).has_reached(end(100, 50)));
        assert!(Millis::new(0x10).has_reached(end(0xFFFF_FFF0, 0x20)));
        assert!(!Millis::new(0x0F).has_reached(end(0xFFFF_FFF0, 0x20)));
        assert!(!Millis::new(0x7FFF_FFFF).has_reached(end(0, 0x8000_0000)));
        assert_eq!(end(0xFFFF_FFF0, 0x20), Millis::new(0x10));
    }

    #[test]
    fn differences_wrap() {
        assert_eq!(Millis::new(0x10).since(Millis::new(0xFFFF_FFF0)), 0x20);
        assert_eq!(Millis::new(5).since(Millis::new(5)), 0);
        // A reading before the other is a huge difference, not a negative one.
        assert_eq!(
            Millis::new(0xFFFF_FFF0).since(Millis::new(0x10)),
            0xFFFF_FFE0
        );
        assert_eq!(Millis::new(0xFFFF_FFF0).get(), 0xFFFF_FFF0);
    }
}

#[cfg(test)]
mod stamp_tests {
    use super::*;

    #[test]
    fn a_stamp_is_its_date_and_time_to_the_minute() {
        let stamp = pack(2026, 12, 14, 9, 5);
        assert_eq!(unpack(stamp), (2026, 12, 14, 9, 5));
        assert_eq!(stamp_text(stamp), "2026-12-14 09:05");
        assert_eq!(stamp_text(0), "");
        assert_eq!(stamp_text(pack(2026, 13, 1, 0, 0)), "");
        assert_eq!(stamp_text(pack(2026, 1, 1, 24, 0)), "");
    }
}
