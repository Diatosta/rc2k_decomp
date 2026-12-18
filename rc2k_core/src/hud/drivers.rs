//! Who drives each car of a race, as a mod's HUD piece is told it (`rc2k_program::hud::Driver`),
//! and the colour the game's own HUD marks each car in: the markers of the map disc and of the
//! progress bar.
//!
//! The game marks only the players' cars. In a split screen each player has a colour of the
//! marker table by their number (the first white); in a network race this computer's player is
//! white and each other player has a colour by their car's number, from the table's second on.
//! The computer's cars are never marked.

use crate::race::cars::DriverKind;
use rc2k_program::hud::Driver;

/// The HUD's marker colours, `0xRRGGBB`: white, red, orange, yellow, green, blue, cyan, violet.
pub const MARKER_COLOURS: [u32; 8] = [
    0xffffff, 0xff0300, 0xff8d00, 0xf0ff00, 0x00ca1b, 0x2700ff, 0x21dcde, 0x8b00ff,
];

/// How a race is shared among its players.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seats {
    /// The players of a network race, whose cars are the race's first ones; 0 outside a network
    /// race.
    pub network_players: usize,
    /// This computer's car in a network race (unused outside one).
    pub local_car: usize,
}

/// A car's driver and the colour of its marker (`None`: the HUD does not mark it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    pub driver: Driver,
    pub marker: Option<[u8; 4]>,
}

/// A marker colour as red, green, blue and alpha (opaque).
const fn rgba(colour: u32) -> [u8; 4] {
    [
        (colour >> 16) as u8,
        (colour >> 8) as u8,
        colour as u8,
        0xff,
    ]
}

/// The seat of each car of the race, `kinds[n]` being car `n`'s kind; none for a block with no
/// car. Outside a network race the players' cars are numbered in the race's order, as a split
/// screen gives its views.
pub fn seats(kinds: &[DriverKind], race: Seats) -> Vec<Option<Seat>> {
    let mut players = 0usize;
    kinds
        .iter()
        .enumerate()
        .map(|(n, kind)| match kind {
            DriverKind::Empty => None,
            DriverKind::Computer => Some(Seat {
                driver: Driver::Computer,
                marker: None,
            }),
            DriverKind::Player if race.network_players > 0 => Some(if n == race.local_car {
                Seat {
                    driver: Driver::Player(0),
                    marker: Some(rgba(MARKER_COLOURS[0])),
                }
            } else {
                Seat {
                    driver: Driver::Network,
                    marker: Some(rgba(MARKER_COLOURS[1 + n % (MARKER_COLOURS.len() - 1)])),
                }
            }),
            DriverKind::Player => {
                let player = players;
                players += 1;
                Some(Seat {
                    driver: Driver::Player(player.min(u8::MAX as usize) as u8),
                    marker: Some(rgba(MARKER_COLOURS[player % MARKER_COLOURS.len()])),
                })
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use DriverKind::{Computer, Empty, Player};

    const ALONE: Seats = Seats {
        network_players: 0,
        local_car: 0,
    };

    #[test]
    fn a_split_screens_players_have_their_own_colours_and_the_computers_cars_none() {
        let seats = seats(&[Player, Player, Computer, Empty, Computer], ALONE);
        let drivers: Vec<_> = seats.iter().map(|s| s.map(|s| s.driver)).collect();
        assert_eq!(
            drivers,
            [
                Some(Driver::Player(0)),
                Some(Driver::Player(1)),
                Some(Driver::Computer),
                None,
                Some(Driver::Computer)
            ]
        );
        assert_eq!(seats[0].unwrap().marker, Some([255, 255, 255, 255]));
        assert_eq!(seats[1].unwrap().marker, Some([255, 3, 0, 255]));
        assert_eq!(seats[2].unwrap().marker, None);
    }

    #[test]
    fn in_a_network_race_this_computers_player_is_white_and_the_others_by_their_car() {
        let race = Seats {
            network_players: 3,
            local_car: 1,
        };
        let seats = seats(&[Player, Player, Player, Computer], race);
        assert_eq!(seats[1].unwrap().driver, Driver::Player(0));
        assert_eq!(seats[1].unwrap().marker, Some(rgba(MARKER_COLOURS[0])));
        assert_eq!(seats[0].unwrap().driver, Driver::Network);
        assert_eq!(seats[0].unwrap().marker, Some(rgba(MARKER_COLOURS[1])));
        assert_eq!(seats[2].unwrap().marker, Some(rgba(MARKER_COLOURS[3])));
        assert_eq!(seats[3].unwrap().driver, Driver::Computer);
        assert!(!seats[3].unwrap().driver.is_human() && seats[0].unwrap().driver.is_human());
    }
}
