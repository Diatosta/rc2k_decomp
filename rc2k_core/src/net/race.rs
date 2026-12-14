//! A network race's messages between the cars. Each step of the own car sends, by its step count,
//! its inputs ('JGSM'), its place and motion ('PGSM') or nine more dwords ('XGSM'): a tag and
//! dwords of its car block; the others' are put into their cars' blocks, a place received far from
//! where the car is taken at once, a near one glided to over 32 steps.

/// A race message's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `'JGSM'`: the four inputs.
    Inputs,
    /// `'PGSM'`: the place, the matrix and 25 more dwords.
    Position,
    /// `'XGSM'`: nine dwords.
    Extra,
}

/// How far a message's dwords may be from what a car could hold, by field: the game crate's
/// table of each kind's fields says which limit goes with each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Any value.
    Free,
    /// The gear: -1 reverse, 0 neutral, 1 .. 7.
    Gear,
    /// The gauges, the orientation, the springs: a float of about 1 at most.
    Gauge,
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
        }
    }

    /// The dwords after the tag.
    pub fn dwords(self) -> usize {
        match self {
            Kind::Inputs => 4,
            Kind::Position => 40,
            Kind::Extra => 9,
        }
    }

    /// The kind of a message's first dword, if it is one.
    pub fn of(tag: u32) -> Option<Kind> {
        [Kind::Position, Kind::Inputs, Kind::Extra]
            .into_iter()
            .find(|k| k.tag() == tag)
    }

    /// Whether this kind goes out at the own car's step `count` (read afresh for each:
    /// every fourth step the inputs, at & 0x1F = 2 the place, at & 0xFF = 1 the rest),
    /// with the masked count.
    pub fn due(self, count: u32) -> (bool, u32) {
        let (mask, value) = match self {
            Kind::Inputs => (3, 0),
            Kind::Position => (0x1F, 2),
            Kind::Extra => (0xFF, 1),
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
            Limit::Large => within(value, 1e7),
            Limit::Pedal => (value as i32).unsigned_abs() <= 0x4000_0000,
            Limit::Position => (value as i32).unsigned_abs() <= POSITION_MOST,
            Limit::Checkpoint => value <= crate::physics::splits::LAST_CHECKPOINT,
            Limit::Free => true,
        })
        .map(|(n, (limit, &value))| (n, limit, value))
}

/// How far from the origin a car's place may be, in 1/65536 of a metre: the world the course's
/// cells address is the whole of a 32-bit number (32768 m either way), and a place within 2048 m
/// of its edge is refused, so that the sums of places and of their differences stay inside it.
pub const POSITION_MOST: u32 = 0x7800_0000;

/// The kinds in the order a step looks at them.
pub const SENT: [Kind; 3] = [Kind::Inputs, Kind::Position, Kind::Extra];

/// How far a place received may be from where the car is and still be glided to.
pub const NEAR: f32 = 10.0;

/// What a place received does to the car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// The car is put there at once.
    Jump,
    /// A 32nd of the way to it a step, 32 steps.
    Glide([u32; 3]),
}

/// A place received (`wanted`) against the car's (`now`): in the car's first 1000 steps
/// (signed), or when it is less than `near` away (unordered counts as less), glided to; else
/// jumped to. The distance test is exact in `f64`: the differences are whole numbers below 2^33
/// and the squares' sum is exact near `near` squared.
pub fn arrival(wanted: [u32; 3], now: [u32; 3], steps: u32, near: f32) -> Arrival {
    let early = (steps.wrapping_sub(1000) as i32) < 0;
    let d = |k: usize| wanted[k] as i32 as f64 - now[k] as i32 as f64;
    // Order of the sum: the last two squares, then the first.
    let distance = (d(0) * d(0) + (d(1) * d(1) + d(2) * d(2))).sqrt();
    let near = near as f64;
    let closer = distance < near || distance.is_nan() || near.is_nan();
    if early || closer {
        Arrival::Glide(std::array::from_fn(|k| {
            ((wanted[k] as i32).wrapping_sub(now[k] as i32) >> 5) as u32
        }))
    } else {
        Arrival::Jump
    }
}

/// The distance past which a place received is snapped to rather than glided to: ten metres, in
/// the place's own units (1/65536 of a metre). A fixed bug: see the wiki's "Cars warp and jerk in
/// network races".
pub const SNAP_FROM: f32 = 10.0 * 65536.0;

/// The steps of a glide.
pub const GLIDE: u32 = 0x20;

/// A remote car's glide step (`follow_remote`): with the network race on and steps left,
/// one less and a 32nd of the way added to the place; `None` otherwise.
pub fn glide(
    on: bool,
    steps_left: u32,
    place: [u32; 3],
    step: [u32; 3],
) -> Option<(u32, [u32; 3])> {
    (on && steps_left != 0).then(|| {
        (
            steps_left.wrapping_sub(1),
            std::array::from_fn(|k| place[k].wrapping_add(step[k])),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_glides_to_a_place_metres_off_and_snaps_to_one_far_off() {
        let metre = 65536u32;
        let at = [1000 * metre, 0, 1000 * metre];
        let near = [at[0] + 3 * metre, 0, at[2]];
        assert!(matches!(
            arrival(near, at, 5000, SNAP_FROM),
            Arrival::Glide(_)
        ));
        let far = [at[0] + 11 * metre, 0, at[2]];
        assert!(matches!(arrival(far, at, 5000, SNAP_FROM), Arrival::Jump));
    }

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
    }

    #[test]
    fn places() {
        assert_eq!(arrival([100, 0, 0], [0, 0, 0], 2000, NEAR), Arrival::Jump);
        assert_eq!(
            arrival([100, 0, 0], [0, 0, 0], 999, NEAR),
            Arrival::Glide([3, 0, 0])
        );
        assert_eq!(arrival([6, 8, 0], [0, 0, 0], 2000, NEAR), Arrival::Jump);
        assert_eq!(
            arrival([6, 7, 0], [0, 0, 0], 2000, NEAR),
            Arrival::Glide([0, 0, 0])
        );
        assert_eq!(
            arrival([0, 0, 0], [64, 0, 0], 2000, f32::NAN),
            Arrival::Glide([u32::MAX - 1, 0, 0])
        );
        assert_eq!(
            glide(true, 3, [1, 2, 3], [1, u32::MAX, 0]),
            Some((2, [2, 1, 3]))
        );
        assert_eq!(glide(false, 3, [1, 2, 3], [1, 1, 1]), None);
        assert_eq!(glide(true, 0, [1, 2, 3], [1, 1, 1]), None);
    }
}
