//! A network race's messages between the cars. Each step of the own car sends, by its step count,
//! its inputs ('JGSM'), its place and motion ('PGSM'), nine more dwords ('XGSM') or its wear and
//! damage ('DGSM'): a tag and dwords of its car block; the others' are put into their cars' blocks,
//! the place and axes through `net::smooth` (a place received far from where the car is taken at
//! once, a near one corrected toward over some steps).
//!
//! Each machine drives its own copy of every car and adds up the copy's wear and hits itself. The
//! sums of two copies part: a hit's size goes by the square of how deep a car is in what it met,
//! and a copy meets a wall at another speed and angle. 'DGSM' makes the owner's sums everyone's; what
//! a copy adds between two of them is its own.

/// A race message's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `'JGSM'`: the four inputs.
    Inputs,
    /// `'PGSM'`: the place, the matrix and 25 more dwords.
    Position,
    /// `'XGSM'`: nine dwords.
    Extra,
    /// `'DGSM'`: the wear and damage gauges, the dents and the parts still on the car.
    Damage,
}

/// How far a message's dwords may be from what a car could hold, by field: the game crate's
/// table of each kind's fields says which limit goes with each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Any value.
    Free,
    /// The gear: -1 reverse, 0 neutral, 1 .. 7.
    Gear,
    /// The dents, the orientation, the springs: a float of about 1 at most.
    Gauge,
    /// A wear or damage gauge: a float from 0 (whole) to `WEAR_MOST`.
    Wear,
    /// Spin, velocities, driven wheels, revs: a float below 1e7.
    Large,
    /// The pedals, the steering: a whole number within 0x4000_0000.
    Pedal,
    /// A coordinate of the car's place: a whole number in 1/65536 of a metre (negative west or
    /// south of the origin) within `POSITION_MOST`.
    Position,
    /// A checkpoint: at most the last a course can have (one past it reads past the
    /// checkpoint tables, which ends the game).
    Checkpoint,
}

impl Kind {
    pub fn tag(self) -> u32 {
        match self {
            Kind::Inputs => 0x4D53_474A,
            Kind::Position => 0x4D53_4750,
            Kind::Extra => 0x4D53_4758,
            Kind::Damage => 0x4D53_4744,
        }
    }

    /// The dwords after the tag.
    pub fn dwords(self) -> usize {
        match self {
            Kind::Inputs => 4,
            Kind::Position => 40,
            Kind::Extra => 9,
            Kind::Damage => 53,
        }
    }

    /// The kind of a message's first dword, if it is one.
    pub fn of(tag: u32) -> Option<Kind> {
        [Kind::Position, Kind::Inputs, Kind::Extra, Kind::Damage]
            .into_iter()
            .find(|k| k.tag() == tag)
    }

    /// Whether this kind goes out at the own car's step `count` (read afresh for each:
    /// every fourth step the inputs, at & 0x1F = 2 the place, at & 0xFF = 1 the rest, at
    /// & 0x7F = 0x12 the damage: midway between two of the inputs and two of the place, so that no
    /// step sends two and the damage adds to no other's burst), with the masked count.
    pub fn due(self, count: u32) -> (bool, u32) {
        let (mask, value) = match self {
            Kind::Inputs => (3, 0),
            Kind::Position => (0x1F, 2),
            Kind::Extra => (0xFF, 1),
            Kind::Damage => (0x7F, 0x12),
        };
        (count & mask == value, count & mask)
    }
}

/// Whether a car could hold what a message carries (`values`: its dwords after the tag,
/// `limits`: the limit of each field of its kind, in order). One that fails is not applied:
/// another machine's message is not to be believed (wiki: "A network message can end or stall
/// another player's race").
pub fn believable(limits: impl IntoIterator<Item = Limit>, values: &[u32]) -> bool {
    first_refused(limits, values).is_none()
}

/// The first field of a message a car could not hold: its number in the kind's fields, its
/// limit and its dwords; `None` when every field is believable.
pub fn first_refused(
    limits: impl IntoIterator<Item = Limit>,
    values: &[u32],
) -> Option<(usize, Limit, u32)> {
    let within = |value: u32, most: f32| f32::from_bits(value).abs() <= most; // NaN: false
    limits
        .into_iter()
        .zip(values)
        .enumerate()
        .find(|&(_, (limit, &value))| !match limit {
            Limit::Gear => (-1..=7).contains(&(value as i32)),
            Limit::Gauge => within(value, 2.0),
            Limit::Wear => (0.0..=WEAR_MOST).contains(&f32::from_bits(value)), // NaN: false
            Limit::Large => within(value, 1e7),
            Limit::Pedal => (value as i32).unsigned_abs() <= 0x4000_0000,
            Limit::Position => (value as i32).unsigned_abs() <= POSITION_MOST,
            Limit::Checkpoint => value <= crate::physics::splits::LAST_CHECKPOINT,
            Limit::Free => true,
        })
        .map(|(n, (limit, &value))| (n, limit, value))
}

/// The most a wear or damage gauge holds: a gauge is held at 100, and the wear of a tyre that has
/// just been lost is 256 until the next step holds it.
pub const WEAR_MOST: f32 = 256.0;

/// How far from the origin a car's place may be, in 1/65536 of a metre: the world the course's
/// cells address is the whole of a 32-bit number (32768 m either way), and a place within 2048 m
/// of its edge is refused, so that the sums of places and of their differences stay inside it.
pub const POSITION_MOST: u32 = 0x7800_0000;

/// The kinds in the order a step looks at them.
pub const SENT: [Kind; 4] = [Kind::Inputs, Kind::Position, Kind::Extra, Kind::Damage];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_no_car_could_hold_is_not_believed() {
        use Limit::*;
        let limits = [Free, Gear, Gauge, Large, Pedal, Checkpoint, Free];
        let honest = [
            7,
            3,
            0.5f32.to_bits(),
            0.5f32.to_bits(),
            0x100,
            crate::physics::splits::LAST_CHECKPOINT,
            (-1_000_000_000i32) as u32,
        ];
        assert!(believable(limits, &honest));
        for (field, value) in [
            (1, 8),
            (1, (-2i32) as u32),
            (2, f32::NAN.to_bits()),
            (2, 3.0f32.to_bits()),
            (3, f32::INFINITY.to_bits()),
            (3, 1e8f32.to_bits()),
            (4, 0x7FFF_FFFF),
            (5, crate::physics::splits::LAST_CHECKPOINT + 1),
            (5, u32::MAX),
        ] {
            let mut values = honest;
            values[field] = value;
            assert!(!believable(limits, &values), "{field} {value:#x}");
        }
        assert!(!believable([Gauge; 9], &[f32::NAN.to_bits(); 9]));
    }

    #[test]
    fn a_gauge_is_believed_from_whole_to_a_lost_tyres() {
        for gauge in [0.0, -0.0, 0.5, 100.0, WEAR_MOST] {
            assert!(believable([Limit::Wear], &[f32::to_bits(gauge)]), "{gauge}");
        }
        for gauge in [-0.1, 256.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!believable([Limit::Wear], &[gauge.to_bits()]), "{gauge}");
        }
    }

    /// No step sends two messages, the damage is more than a step from every other, and each kind
    /// fits a message with a bot's three bytes before it.
    #[test]
    fn the_damage_goes_between_the_other_messages() {
        let sends = |step: u32| SENT.into_iter().filter(|k| k.due(step).0).count();
        for step in 1..0x1000 {
            assert!(sends(step) <= 1, "{step:#x}");
            if Kind::Damage.due(step).0 {
                assert_eq!(sends(step - 1) + sends(step + 1), 0, "{step:#x}");
            }
        }
        for kind in SENT {
            let bytes = 3 + 4 * (1 + kind.dwords());
            assert!(bytes <= crate::net::protocol::MESSAGE_MOST, "{kind:?}");
            assert!(bytes - 3 <= crate::net::inbox::LONGEST as usize, "{kind:?}");
        }
    }

    /// Places are whole numbers in 1/65536 of a metre, read as bits: a negative one (a place
    /// west or south of the stage's origin) is believed like any other.
    #[test]
    fn a_negative_place_is_believed() {
        assert_eq!(
            first_refused([Limit::Free; 3], &[(-5i32) as u32, 7, i32::MIN as u32]),
            None
        );
        assert_eq!(
            first_refused([Limit::Free, Limit::Gear], &[0, 9]),
            Some((1, Limit::Gear, 9))
        );
    }

    #[test]
    fn kinds() {
        assert_eq!(Kind::of(0x4D53_4750), Some(Kind::Position));
        assert_eq!(Kind::of(0x4D53_4751), None);
        assert_eq!(Kind::Inputs.due(8), (true, 0));
        assert_eq!(Kind::Position.due(0x22), (true, 2));
        assert_eq!(Kind::Extra.due(0x102), (false, 2));
        assert_eq!(Kind::Damage.due(0x92), (true, 0x12));
    }
}
