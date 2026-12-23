//! What the game's wall pictures are of, in a word: how the list of a stage's walls names each look
//! ("Trees 9.9 m", "Hedge 1.9+0.6 m"). The pictures were looked at one by one: they are the
//! pictures of every row of upright faces the game's stages have along their roads.

use super::default_lists::{DefaultList, Facts};

/// What a wall's picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stuff {
    Trees,
    Hedge,
    Grass,
    Fence,
    Stone,
    Concrete,
    Logs,
    Bank,
    Rock,
}

/// The texture kinds of each, as (first, last) stretches.
const PICTURED: [(Stuff, &[(u32, u32)]); 9] = [
    (
        Stuff::Trees,
        &[
            (2016, 2045),
            (2080, 2081),
            (3104, 3119),
            (5608, 5615),
            (5856, 5885),
            (6912, 6912),
            (6929, 6929),
        ],
    ),
    (
        Stuff::Hedge,
        &[
            (1300, 1301),
            (2499, 2499),
            (2884, 2885),
            (2944, 2949),
            (2960, 2966),
            (2972, 2972),
            (6148, 6149),
            (6801, 6801),
        ],
    ),
    (
        Stuff::Grass,
        &[
            (194, 194),
            (1811, 1811),
            (2880, 2881),
            (3006, 3006),
            (6144, 6145),
            (7522, 7522),
        ],
    ),
    (
        Stuff::Fence,
        &[
            (193, 193),
            (562, 563),
            (849, 849),
            (1617, 1617),
            (1696, 1697),
            (2096, 2097),
            (2895, 2898),
            (3323, 3323),
            (6071, 6071),
            (6227, 6227),
        ],
    ),
    (
        Stuff::Stone,
        &[
            (356, 357),
            (1172, 1175),
            (2500, 2500),
            (2868, 2869),
            (2928, 2930),
            (6244, 6247),
            (6272, 6273),
            (8693, 8694),
            (11637, 11638),
        ],
    ),
    (
        Stuff::Concrete,
        &[
            (105, 105),
            (9088, 9088),
            (9973, 9973),
            (11652, 11652),
            (11656, 11656),
            (11669, 11669),
            (11673, 11673),
        ],
    ),
    (Stuff::Logs, &[(3169, 3172)]),
    (
        Stuff::Bank,
        &[
            (304, 307),
            (1168, 1168),
            (7890, 7890),
            (7907, 7907),
            (9361, 9361),
            (9856, 9856),
            (9984, 9984),
        ],
    ),
    (
        Stuff::Rock,
        &[(708, 715), (6080, 6101), (7766, 7767), (7802, 7803)],
    ),
];

impl Stuff {
    /// What the game's texture kind `kind` shows, when it is one of the pictures its walls have.
    pub fn of(kind: u32) -> Option<Self> {
        PICTURED
            .iter()
            .find(|(_, kinds)| kinds.iter().any(|&(a, b)| (a..=b).contains(&kind)))
            .map(|&(stuff, _)| stuff)
            .or_else(|| {
                DefaultList::Trees
                    .has(kind, &Facts::default())
                    .then_some(Stuff::Trees)
            })
    }

    pub fn word(self) -> &'static str {
        match self {
            Stuff::Trees => "Trees",
            Stuff::Hedge => "Hedge",
            Stuff::Grass => "Grass",
            Stuff::Fence => "Fence",
            Stuff::Stone => "Stone wall",
            Stuff::Concrete => "Concrete",
            Stuff::Logs => "Logs",
            Stuff::Bank => "Bank",
            Stuff::Rock => "Rock",
        }
    }
}

/// The word for a wall of a picture that is none of the game's walls' (a mod's, say).
pub const UNKNOWN: &str = "Wall";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stretches_are_in_order_and_no_picture_is_two_things() {
        let mut all: Vec<(u32, u32)> = PICTURED.iter().flat_map(|(_, k)| k.to_vec()).collect();
        all.sort_unstable();
        assert!(all.iter().all(|(a, b)| a <= b));
        assert!(all.windows(2).all(|w| w[0].1 < w[1].0), "{all:?}");
    }

    #[test]
    fn the_games_pictures_have_their_words() {
        // The broad trees, the hedge's foot, a wire fence, and a picture of no wall.
        assert_eq!(Stuff::of(5868), Some(Stuff::Trees));
        assert_eq!(Stuff::of(2948), Some(Stuff::Hedge));
        assert_eq!(Stuff::of(1697), Some(Stuff::Fence));
        assert_eq!(Stuff::of(1), None);
    }
}
