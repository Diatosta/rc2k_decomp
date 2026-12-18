//! The championship's points: handed out in the standings' order from 0x14 down by one, kept or
//! not, and each entry's total of its six sections.

/// The points of a section not scored yet (-1; the totals leave it out).
pub const NOT_SCORED: u32 = u32::MAX;

/// The points of a section's winner.
pub const WINNER_POINTS: u32 = 0x14;

/// What is handed out (`seconds`): from 0x14 down by one, not below 0 (signed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Points(pub u32);

impl Default for Points {
    fn default() -> Self {
        Points(WINNER_POINTS)
    }
}

impl Points {
    /// The next entry's points.
    pub fn take(&mut self) -> u32 {
        let p = self.0;
        if (p as i32) > 0 {
            self.0 = p - 1;
        }
        p
    }
}

/// Hands out points place by place: the game's own (`Points`, 20 down by one) or a series' table
/// (the place `n` scores `table[n - 1]`, a place past the table 0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scorer {
    Game(Points),
    Table { points: Vec<u32>, next: usize },
}

impl Scorer {
    /// The game's own points, or `table`'s when there is one.
    pub fn new(table: Option<&[u32]>) -> Scorer {
        match table {
            Some(points) => Scorer::Table {
                points: points.to_vec(),
                next: 0,
            },
            None => Scorer::Game(Points::default()),
        }
    }

    /// The next entry's points.
    pub fn take(&mut self) -> u32 {
        match self {
            Scorer::Game(points) => points.take(),
            Scorer::Table { points, next } => {
                *next += 1;
                crate::programs::race_setup::place_points(points, *next as u32)
            }
        }
    }
}

/// A stage's points as the entry and its driver or player keep them: both the points when
/// the owner's switch (a driver's `in_event`, a player's `entry`) is 1, else both 0.
pub fn kept(points: u32, keeps: bool) -> u32 {
    if keeps { points } else { 0 }
}

/// An entry's total of its six sections' points, the negative ones left out.
pub fn total(sections: [u32; 6]) -> u32 {
    sections
        .iter()
        .map(|&v| v as i32)
        .filter(|&v| v >= 0)
        .fold(0u32, |s, v| s.wrapping_add(v as u32))
}

/// `menu::find_section_player`: the first of the four players whose points for the section are 0x14
/// (a reading: the section's winner).
pub fn section_player(points: [u32; 4]) -> Option<u32> {
    points
        .iter()
        .position(|&p| p == WINNER_POINTS)
        .map(|n| n as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points() {
        let mut p = Points::default();
        let first: Vec<u32> = (0..22).map(|_| p.take()).collect();
        assert_eq!(first[0], 0x14);
        assert_eq!(first[19], 1);
        assert_eq!(first[20..], [0, 0]);
        let mut odd = Points(u32::MAX);
        assert_eq!((odd.take(), odd.0), (u32::MAX, u32::MAX));
        assert_eq!((kept(7, true), kept(7, false)), (7, 0));
        assert_eq!(total([1, 2, u32::MAX, 3, 0, 4]), 10);
    }

    #[test]
    fn a_table_scores_place_by_place_and_nothing_past_it() {
        let mut game = Scorer::new(None);
        assert_eq!((game.take(), game.take()), (20, 19));
        let mut table = Scorer::new(Some(&[10, 8, 6]));
        let given: Vec<u32> = (0..5).map(|_| table.take()).collect();
        assert_eq!(given, [10, 8, 6, 0, 0]);
    }

    #[test]
    fn section_winner() {
        assert_eq!(section_player([3, 0x14, 0x14, 0]), Some(1));
        assert_eq!(section_player([3, 2, 1, 0]), None);
    }
}
