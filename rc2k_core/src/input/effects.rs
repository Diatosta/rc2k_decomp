//! The force feedback's requests: each of a device record's six effects takes a request dword:
//! what to do in the low byte (2 start, 3 set, 4 stop) and two signed 12-bit numbers above it.
//! The input thread hands each waiting change to the effect's function.

use crate::Invalid;

/// The number of effects a record has.
pub const EFFECTS: usize = 6;

/// What a change asks of an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Set the effect up (its parameters at their defaults).
    SetUp,
    Start,
    /// New values for its parameters.
    Set,
    Stop,
}

impl Change {
    /// The change a request's low byte names; `None` for a byte that names none.
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::SetUp),
            2 => Some(Self::Start),
            3 => Some(Self::Set),
            4 => Some(Self::Stop),
            _ => None,
        }
    }

    /// The byte a request carries it as.
    pub fn code(self) -> u32 {
        match self {
            Self::SetUp => 1,
            Self::Start => 2,
            Self::Set => 3,
            Self::Stop => 4,
        }
    }
}

/// A request's dword: `change | (a & 0xFFF) << 8 | (b & 0xFFF) << 20`.
pub fn request(change: Change, a: u32, b: u32) -> u32 {
    change.code() | (a & 0xFFF) << 8 | (b & 0xFFF) << 20
}

/// Whether a request is written for a record with effects `on`: "set" only while the race runs.
/// Refused: an effect past 5.
pub fn wanted(on: bool, race_on: bool, effect: usize, change: Change) -> Result<bool, Invalid> {
    if !on || (!race_on && change == Change::Set) {
        return Ok(false);
    }
    if effect >= EFFECTS {
        return Err(Invalid("an effect past the record's six"));
    }
    Ok(true)
}

/// A change as its function gets it: the low byte (`None`: it names no change), and the two
/// numbers sign-extended.
pub fn change(request: u32) -> (Option<Change>, i32, i32) {
    (
        Change::from_code(request & 0xFF),
        (request << 12) as i32 >> 20,
        request as i32 >> 20,
    )
}

/// One car's feedback on one device: the car (0 .. 7), the device's number, the view
/// block, and whether the device has effects (only then is it updated).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Load {
    pub car: u32,
    pub device: usize,
    pub view: u32,
    pub update: bool,
}

/// What decides the way: players A's and B's cars, one player, the two devices, the two
/// view blocks, whether the two devices are one player's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Players {
    pub cars: [u32; 2],
    pub one_player: bool,
    pub devices: [usize; 2],
    pub views: [u32; 2],
    pub one_players_devices: bool,
}

/// The loads, in order: car A on the first device; then car A again on the second when
/// the first has effects and both are one player's; else, unless one player, car B on the
/// second with its view. Refused (before any is used): a car past the eight sound objects.
pub fn loads(p: &Players, has_effects: impl Fn(usize) -> bool) -> Result<Vec<Load>, Invalid> {
    let checked = |car: u32, device: usize, view: u32| {
        if car >= 8 {
            return Err(Invalid("a car number past the eight sound objects"));
        }
        Ok(Load {
            car,
            device,
            view,
            update: has_effects(device),
        })
    };
    let first = checked(p.cars[0], p.devices[0], p.views[0])?;
    let mut out = vec![first];
    if first.update && p.one_players_devices {
        out.push(checked(p.cars[0], p.devices[1], p.views[0])?);
    } else if !p.one_player {
        out.push(checked(p.cars[1], p.devices[1], p.views[1])?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_and_loads() {
        assert_eq!(
            request(Change::Set, 0x1FFF, 0xABC),
            3 | 0xFFF << 8 | 0xABC << 20
        );
        assert_eq!(
            change(request(Change::Set, 0xFFF, 0x7FF)),
            (Some(Change::Set), -1, 0x7FF)
        );
        assert_eq!(change(0x9).0, None);
        assert_eq!(wanted(true, false, 2, Change::Set), Ok(false));
        assert_eq!(wanted(true, false, 2, Change::Start), Ok(true));
        assert!(wanted(true, true, 6, Change::Start).is_err());
        let p = Players {
            cars: [1, 2],
            devices: [1, 2],
            views: [5, 6],
            ..Players::default()
        };
        let l = loads(&p, |d| d == 1).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(
            (l[1].car, l[1].device, l[1].view, l[1].update),
            (2, 2, 6, false)
        );
        let l = loads(
            &Players {
                one_players_devices: true,
                ..p
            },
            |_| true,
        )
        .unwrap();
        assert_eq!((l[1].car, l[1].view), (1, 5));
        assert_eq!(
            loads(
                &Players {
                    one_player: true,
                    ..p
                },
                |_| false
            )
            .unwrap()
            .len(),
            1
        );
        assert!(loads(&Players { cars: [8, 0], ..p }, |_| true).is_err());
    }
}
