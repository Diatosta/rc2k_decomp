//! The race cars' lights and parts' sounds: whether a car's lights are drawn, its light word,
//! the light at a place and the face corners' colours.

use crate::Invalid;

/// Whether a race car's lights are drawn: it has lights, it is drawn (any car in modes 0 and 2,
/// else the shown car), and the shown car is not standing nor hidden; each asked only when needed.
pub fn lights_drawn(
    has_lights: bool,
    mode: u32,
    shown: bool,
    standing: impl FnOnce() -> bool,
    hidden: impl FnOnce() -> bool,
) -> bool {
    has_lights
        && (mode == 2 || mode == 0 || shown)
        && !(shown && standing())
        && !(shown && hidden())
}

/// The light word's nibble that holds the lamps' pattern (bits 0 ..= 3).
const PATTERN_NIBBLE: u32 = 0;
/// The nibble that holds whether the lights are on (bits 4 ..= 7; 2 on, 1 on with the beams).
const ON_NIBBLE: u32 = 1;
/// The nibble that holds the high beam's state (bits 8 ..= 11).
const HIGH_NIBBLE: u32 = 2;

/// `word` with its nibble `nibble` (0 the lowest) set to `value` (at most 0xF).
fn put_nibble(word: u32, nibble: u32, value: u32) -> u32 {
    let at = 4 * nibble;
    (word & !(0xF << at)) | (value << at)
}

/// A drawn car's light word from `prev`: on 2, pattern 1; for the shown car with beams on 1 and
/// pattern 2, then 4 unless the kind is 1, then 1 unless it is 2 or 3; then 1 in the high nibble,
/// 2 with `high` (the shown car only).
pub fn light_word(
    prev: u32,
    shown: bool,
    beams: impl FnOnce() -> bool,
    kind: impl FnOnce() -> u32,
    high: u32,
) -> u32 {
    let mut w = put_nibble(prev, ON_NIBBLE, 2);
    w = put_nibble(w, PATTERN_NIBBLE, 1);
    if shown && beams() {
        w = put_nibble(w, ON_NIBBLE, 1);
        w = put_nibble(w, PATTERN_NIBBLE, 2);
        let kind = kind();
        if kind != 1 {
            w = put_nibble(w, PATTERN_NIBBLE, 4);
            if kind != 2 && kind != 3 {
                w = put_nibble(w, PATTERN_NIBBLE, 1);
            }
        }
    }
    w = put_nibble(w, HIGH_NIBBLE, 1);
    if high != 0 && (high != 1 || shown) {
        w = put_nibble(w, HIGH_NIBBLE, 2);
    }
    w
}

/// The light word's bit for lights on (set in every drawn car's).
pub(crate) const LIGHTS_ON: u32 = 0x20;

/// Whether a car's lights are drawn, from its light word.
pub fn lights_on(word: u32) -> bool {
    word & LIGHTS_ON != 0
}

/// The depth entries one car's lights may add (its own and its flares).
pub(crate) const ENTRIES_A_CAR: u32 = 25;

/// What the car lights refuse: no race cars or more than eight, and a depth list without room
/// for every car's entries.
pub fn check_car_lights(cars: u32, count: u32, room: u32) -> Result<(), Invalid> {
    if cars == 0 || cars > 8 {
        return Err(Invalid("no race cars or more than eight"));
    }
    if count > room - ENTRIES_A_CAR * cars {
        return Err(Invalid("the depth list has no room for the cars' lights"));
    }
    Ok(())
}

/// The count from which a car part's sound wakes.
pub(crate) const WAKE_COUNT: u32 = 10;

/// What happens to one part slot's sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartWake {
    /// Already awake (flag set) or not yet counted to 10.
    Left,
    /// Flag set to 1.
    Woken,
    /// Flag set, and the count exactly 10: the car's sound object may wake too.
    WokenNow,
}

/// A part slot by its wake flag and its count.
pub fn part_wake(left: bool, count: u32) -> PartWake {
    if left || count < WAKE_COUNT {
        PartWake::Left
    } else if count == WAKE_COUNT {
        PartWake::WokenNow
    } else {
        PartWake::Woken
    }
}

/// Two colours added byte by byte, each held to 0xFF.
pub fn add_colours(a: u32, b: u32) -> u32 {
    let mut out = a;
    for k in 0..4 {
        let s = ((a >> (8 * k)) & 0xFF) + ((b >> (8 * k)) & 0xFF);
        out = (out & !(0xFF << (8 * k))) | (s.min(0xFF) << (8 * k));
    }
    out
}

/// Two colours multiplied byte by byte, (a x b) >> 8.
pub fn multiply_colours(a: u32, b: u32) -> u32 {
    let mut out = 0;
    for k in 0..4 {
        let p = (((a >> (8 * k)) & 0xFF) * ((b >> (8 * k)) & 0xFF)) >> 8;
        out |= p << (8 * k);
    }
    out
}

/// A whole number held to 0 ..= 0xFF (signed).
pub(crate) fn clamp_byte(v: u32) -> u32 {
    (v as i32).clamp(0, 0xFF) as u32
}

/// The run kinds whose cars share the road and collide: 0 (a network race is one) and 2, the
/// arcade race. There every player's car can be seen from every view; in the others each view has
/// its own car alone.
pub fn cars_together(run_kind: u32) -> bool {
    matches!(run_kind, 0 | 2)
}

/// The cars of a network race's players (on this machine and the others), bit n for car n; the
/// computer's cars are not among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerCars(pub u8);

impl PlayerCars {
    /// How many players there are.
    fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// Whether `car` is a player's.
    fn has(self, car: u32) -> bool {
        car < u8::BITS && self.0 & (1 << car) != 0
    }
}

/// The cars whose lamps light what a view shows: the road (the headlights' pools on it) and the
/// lit objects (the cars, the scenery). The headlights option "all cars" adds every other car
/// (`LampCars::light`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampCars {
    /// One car's: on a network race's machine, its own car.
    One(u32),
    /// A race's players' cars: its first so many (the players' cars come before the computer's).
    FirstPlayers(u32),
    /// A network race's replay, shown in one view or split: every player's car of the race, shown
    /// in a view or not, each lit as a player's car of a split-screen race (where every car on the
    /// road is a player's and lights it). The replay is watched as a race of all its players, not
    /// from one of its machines.
    Players(PlayerCars),
}

impl LampCars {
    /// The rule for a view: in a network race this machine's car (`network_car`); in a network
    /// race's replay its players' cars (`network_replay`), whatever the views; else the race's
    /// players (`players`, asked only then).
    pub fn of_view(
        network_car: Option<u32>,
        network_replay: Option<PlayerCars>,
        players: impl FnOnce() -> u32,
    ) -> Self {
        match (network_car, network_replay) {
            (Some(car), _) => Self::One(car),
            (None, Some(cars)) => Self::Players(cars),
            (None, None) => Self::FirstPlayers(players()),
        }
    }

    /// How many players' cars there are.
    fn players(self) -> u32 {
        match self {
            Self::One(_) => 1,
            Self::FirstPlayers(count) => count,
            Self::Players(cars) => cars.count(),
        }
    }

    /// Whether `car` is one of the players' cars.
    fn is_player(self, car: u32) -> bool {
        match self {
            Self::One(lit) => car == lit,
            Self::FirstPlayers(count) => car < count,
            Self::Players(cars) => cars.has(car),
        }
    }

    /// Whether `car`'s lamps light what the view shows. One car's: that car, or every car with
    /// `all`. Else the players' cars (every car with `all`) but `skipped` (the object being lit,
    /// which its own lamps do not light; None for the road); of those every one with one player
    /// or the cars together on the road (`cars_together` of `run_kind`), else only the view's own
    /// car (`view_car`). `run_kind` and `view_car` are asked only when needed.
    pub fn light(
        self,
        car: u32,
        all: bool,
        skipped: Option<u32>,
        run_kind: impl FnOnce() -> u32,
        view_car: impl FnOnce() -> u32,
    ) -> bool {
        if let Self::One(lit) = self {
            return car == lit || all;
        }
        (all || self.is_player(car))
            && skipped != Some(car)
            && (self.players() == 1 || cars_together(run_kind()) || car == view_car())
    }
}

/// The most cars a race has.
pub const MOST_CARS: usize = 8;

/// A car whose headlights light the view: its number and the marks count its headlight strength
/// is scaled by (`headlight_index`).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Headlight {
    pub car: u32,
    pub marks_count: u32,
}

/// The cars whose headlights light a view's places (those with their lights on that
/// `LampCars::light` names), in the cars' order: worked out once for the view, as nothing it
/// reads changes while the view is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HeadlightPlan {
    lights: [Headlight; MOST_CARS],
    count: usize,
}

impl HeadlightPlan {
    /// A plan with no headlights.
    pub const fn new() -> Self {
        Self {
            lights: [Headlight {
                car: 0,
                marks_count: 0,
            }; MOST_CARS],
            count: 0,
        }
    }

    /// Adds the next car's headlight; refused past the eight cars.
    pub fn push(&mut self, light: Headlight) -> Result<(), Invalid> {
        let slot = self
            .lights
            .get_mut(self.count)
            .ok_or(Invalid("more than eight headlights"))?;
        *slot = light;
        self.count += 1;
        Ok(())
    }

    /// The headlights, in the cars' order.
    pub fn lights(&self) -> &[Headlight] {
        &self.lights[..self.count]
    }
}

impl Default for HeadlightPlan {
    fn default() -> Self {
        Self::new()
    }
}

/// The strength of a car's headlights at the place, an index into the car light table: from the
/// spread ahead, the height off the beam and the car's marks.
pub fn headlight_index(spread: u32, side: u32, marks: u32) -> u32 {
    let mut beam = clamp_byte(((spread >> 2).wrapping_sub(0x100)).wrapping_neg());
    beam = beam.wrapping_add(beam);
    let side = (side as i32).wrapping_abs() as u32;
    let f = clamp_byte(((0x10_0000u32.wrapping_sub(side)) as i32 >> 12) as u32);
    let mut strength = f.wrapping_mul(beam) >> 8;
    strength = strength.wrapping_mul(marks) >> 8;
    clamp_byte(strength)
}

/// The grey of a lamp at the place: ((0x200000 - distance) x strength) >> 17, held to
/// 0 ..= 0xFF, in the three colour bytes. The product is not cut to 32 bits: a lamp far off (past
/// the lamp's reach) gives no light, where the product's wrap once made it full white for the
/// strengths and distances that overflow.
pub fn lamp_grey(distance: u32, strength: u32) -> (u32, u32) {
    let product = (0x20_0000u32.wrapping_sub(distance) as i32 as i64) * (strength as i32 as i64);
    let grey = (product >> 0x11).clamp(0, 0xFF) as u32;
    (
        (grey << 16 | grey << 8 | grey) & 0xFF_FFFF,
        (product >> 32) as u32,
    )
}

/// The lamps there are at most (the light colour refuses past them).
pub(crate) const MOST_LIGHT_LAMPS: u32 = 16;

/// The light colour's refusals: no cars, more than eight, a null block, more than 16 lamps.
pub fn check_light_colour(
    cars: u32,
    block: impl Fn(u32) -> u32,
    lamps: impl FnOnce() -> u32,
) -> Result<(), Invalid> {
    if cars == 0 || cars > 8 {
        return Err(Invalid("no race cars or more than eight"));
    }
    if (0..cars).any(|n| block(n) == 0) {
        return Err(Invalid("a null car block"));
    }
    check_lamp_count(lamps())
}

/// The light colour's refusal for the lamps gathered: more than 16.
pub fn check_lamp_count(lamps: u32) -> Result<(), Invalid> {
    if lamps > MOST_LIGHT_LAMPS {
        return Err(Invalid("more than 16 lamps"));
    }
    Ok(())
}

/// A corner's colour, its light and with the face's flag 4 the two extra lights.
pub fn corner_colour(light: u32, lit: bool, extra: impl FnOnce() -> (u32, u32)) -> u32 {
    if !lit {
        return light;
    }
    let (a, b) = extra();
    add_colours(add_colours(light, a), b)
}

/// The face's switches flag (+2) for the extra lights.
pub const EXTRA_LIGHTS: u16 = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(add_colours(0x80_F0_10_20, 0x90_20_F0_01), 0xFF_FF_FF_21);
        assert_eq!(
            multiply_colours(0xFF_80_40_FF, 0x80_80_FF_02),
            0x7F_40_3F_01
        );
        assert_eq!(clamp_byte(0x1234), 0xFF);
        assert_eq!(clamp_byte(u32::MAX), 0);
        assert_eq!(headlight_index(0x400, 0, 0x100), 0);
        assert_eq!(headlight_index(0, 0, 0x100), 0xFF);
        // spread 0: 0x100 less nothing held to 0xFF, doubled; side 0: 0xFF.
        assert_eq!(
            headlight_index(0, 0, 0x20),
            (((0xFF * 0x1FE) >> 8) * 0x20) >> 8
        );
        assert_eq!(lamp_grey(0x20_0000, 5), (0, 0));
        assert_eq!(lamp_grey(0, 0x100), (0xFF_FFFF, 0));
        assert_eq!(lamp_grey(0x10_0000, 0x2), (0x10_1010, 0));
        assert_eq!(lamp_grey(0x40_0000, 0x7FFF_FFFF), (0, 0xFFF0_0000));
    }

    /// A lamp 2.6 km off (a distance of 0xA047301) with the strength 13 made a 32-bit product that
    /// wrapped to a large positive one and lit the whole view white for a few frames; far lamps
    /// give no light at any strength.
    #[test]
    fn a_far_lamp_gives_no_light() {
        for strength in 1..=0xFF {
            for distance in [0x20_0001, 0xA04_7301, 0xAD8_5435, 0x1000_0000, u32::MAX / 2] {
                assert_eq!(
                    lamp_grey(distance, strength).0,
                    0,
                    "{distance:#x} x {strength}"
                );
            }
        }
        assert_eq!(lamp_grey(0xA04_7301, 13).0, 0);
    }

    #[test]
    fn light_colour_checks() {
        assert!(check_light_colour(0, |_| 1, || 0).is_err());
        assert!(check_light_colour(1, |_| 0, || 0).is_err());
        assert!(check_light_colour(1, |_| 1, || 17).is_err());
        assert!(check_light_colour(1, |_| 1, || 16).is_ok());
        assert!(check_lamp_count(16).is_ok());
        assert!(check_lamp_count(17).is_err());
        assert_eq!(corner_colour(5, false, || unreachable!()), 5);
        assert_eq!(corner_colour(5, true, || (1, 2)), 8);
    }

    #[test]
    fn headlight_plans_keep_their_order_up_to_eight() {
        let mut plan = HeadlightPlan::new();
        assert!(plan.lights().is_empty());
        for car in 0..MOST_CARS as u32 {
            plan.push(Headlight {
                car,
                marks_count: car + 10,
            })
            .unwrap();
        }
        assert_eq!(plan.lights().len(), MOST_CARS);
        assert_eq!(plan.lights()[3].car, 3);
        assert_eq!(plan.lights()[3].marks_count, 13);
        assert!(plan.push(Headlight::default()).is_err());
    }

    /// The cars of 0 .. 8 that `lamps` lights in a view of `view_car`.
    fn lit(lamps: LampCars, all: bool, skipped: Option<u32>, kind: u32, view_car: u32) -> Vec<u32> {
        (0..8)
            .filter(|&car| lamps.light(car, all, skipped, || kind, || view_car))
            .collect()
    }

    #[test]
    fn lamp_cars_in_races() {
        // A network race: the machine's own car, every car with the option; itself too.
        let own = LampCars::One(2);
        assert!(own.light(2, false, Some(2), || unreachable!(), || unreachable!()));
        assert_eq!(lit(own, false, None, 1, 0), [2]);
        assert_eq!(lit(own, true, None, 1, 0), [0, 1, 2, 3, 4, 5, 6, 7]);
        // A split-screen race of two: both players' cars in every view where the cars share the
        // road, only the view's own elsewhere; the computer's cars never without the option.
        let two = LampCars::FirstPlayers(2);
        assert!(two.light(1, false, None, || 0, || unreachable!()));
        assert!(!two.light(3, false, None, || unreachable!(), || unreachable!()));
        assert_eq!(lit(two, false, None, 0, 0), [0, 1]);
        assert_eq!(lit(two, false, None, 2, 1), [0, 1]);
        assert_eq!(lit(two, false, None, 1, 1), [1]);
        assert_eq!(lit(two, true, None, 1, 1), [1]);
        // An object is not lit by its own car's lamps.
        let three = LampCars::FirstPlayers(3);
        assert_eq!(lit(three, false, Some(1), 0, 0), [0, 2]);
        assert_eq!(lit(three, false, Some(7), 1, 2), [2]);
        // One player: the player's car, and every car with the option, in any run kind.
        let one = LampCars::FirstPlayers(1);
        assert_eq!(lit(one, false, None, 1, 5), [0]);
        assert_eq!(lit(one, true, Some(0), 1, 2), [1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn lamp_cars_in_network_replays() {
        let eight = PlayerCars(0xFF);
        // Every player's car in every view where the cars share the road, in one view as split
        // between players, the cars not shown in a view too; only the view's own car elsewhere.
        let lamps = LampCars::of_view(None, Some(eight), || unreachable!());
        assert_eq!(lamps, LampCars::Players(eight));
        for view_car in 0..8 {
            assert_eq!(
                lit(lamps, false, None, 0, view_car),
                [0, 1, 2, 3, 4, 5, 6, 7]
            );
            assert_eq!(lit(lamps, false, None, 1, view_car), [view_car]);
        }
        // An object is not lit by its own car's lamps.
        assert_eq!(lit(lamps, false, Some(6), 2, 4), [0, 1, 2, 3, 4, 5, 7]);
        // Five players and three computer cars: the computer's light nothing without the option.
        let five = LampCars::of_view(None, Some(PlayerCars(0x1F)), || unreachable!());
        assert_eq!(lit(five, false, None, 0, 1), [0, 1, 2, 3, 4]);
        assert_eq!(lit(five, true, Some(0), 0, 1), [1, 2, 3, 4, 5, 6, 7]);
        // Two players: both cars.
        let pair = LampCars::of_view(None, Some(PlayerCars(0b11)), || unreachable!());
        assert_eq!(lit(pair, false, None, 0, 1), [0, 1]);
        // A network race and a race keep their rules.
        assert_eq!(
            LampCars::of_view(Some(3), Some(eight), || unreachable!()),
            LampCars::One(3)
        );
        assert_eq!(
            LampCars::of_view(None, None, || 4),
            LampCars::FirstPlayers(4)
        );
        assert!(PlayerCars(0b100).has(2) && !PlayerCars(0b100).has(3) && !PlayerCars(0xFF).has(8));
    }

    #[test]
    fn drawn() {
        assert!(lights_drawn(
            true,
            0,
            false,
            || unreachable!(),
            || unreachable!()
        ));
        assert!(!lights_drawn(
            true,
            1,
            false,
            || unreachable!(),
            || unreachable!()
        ));
        assert!(!lights_drawn(
            false,
            0,
            true,
            || unreachable!(),
            || unreachable!()
        ));
        assert!(!lights_drawn(true, 1, true, || true, || unreachable!()));
        assert!(!lights_drawn(true, 1, true, || false, || true));
        assert!(lights_drawn(true, 1, true, || false, || false));
    }

    #[test]
    fn words() {
        assert_eq!(
            light_word(0, false, || unreachable!(), || unreachable!(), 0),
            0x121
        );
        assert_eq!(
            light_word(0xF000_0FFF, false, || unreachable!(), || unreachable!(), 1),
            0xF000_0121
        );
        assert_eq!(light_word(0, true, || true, || 1, 1), 0x212);
        assert_eq!(light_word(0, true, || true, || 2, 0), 0x114);
        assert_eq!(light_word(0, true, || true, || 7, 2), 0x211);
        assert_eq!(light_word(0, true, || false, || unreachable!(), 0), 0x121);
    }

    #[test]
    fn car_lights() {
        assert!(lights_on(0x121) && !lights_on(0x111));
        assert!(check_car_lights(0, 0, 0x1000).is_err());
        assert!(check_car_lights(9, 0, 0x1000).is_err());
        assert!(check_car_lights(8, 0x1000 - 200, 0x1000).is_ok());
        assert!(check_car_lights(8, 0x1000 - 199, 0x1000).is_err());
    }

    #[test]
    fn parts() {
        assert_eq!(part_wake(true, 20), PartWake::Left);
        assert_eq!(part_wake(false, 9), PartWake::Left);
        assert_eq!(part_wake(false, 10), PartWake::WokenNow);
        assert_eq!(part_wake(false, 11), PartWake::Woken);
    }
}
