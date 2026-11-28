//! How far the world is drawn to the sides and ahead: the course grid's size around the view and
//! the far cells' limit. The stage's own reach (its fog's end) sets the original's grid, a square
//! of twice the reach cells a side that a wide screen's view runs out of at its sides before the
//! fog hides the end; the farther choices draw a larger grid, with the fog unchanged.

use super::frame::GRID_SIDE;

/// The cells a side of the largest grid (the `Farthest` choice's, twice its half size).
pub const MAX_GRID_SIDE: u32 = 64;

/// The cells of the largest grid.
pub const MAX_GRID_CELLS: usize = (MAX_GRID_SIDE * MAX_GRID_SIDE) as usize;

/// The choices, kept in `rc2k.toml` (`draw_distance`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawDistance {
    /// The original's grid: the reach in cells each way.
    #[default]
    Original,
    /// One and a half times the reach, up to the original grid's own size (16 cells each way).
    Far,
    /// Two and a half times the reach, up to 32 cells each way.
    Farthest,
}

impl DrawDistance {
    /// The choices, in the order the page steps through them.
    pub const ALL: [DrawDistance; 3] = [
        DrawDistance::Original,
        DrawDistance::Far,
        DrawDistance::Farthest,
    ];

    /// The name `rc2k.toml` keeps.
    pub fn name(self) -> &'static str {
        match self {
            DrawDistance::Original => "original",
            DrawDistance::Far => "far",
            DrawDistance::Farthest => "farthest",
        }
    }

    /// The choice a stored name means; the original for any other.
    pub fn of(name: &str) -> DrawDistance {
        DrawDistance::ALL
            .into_iter()
            .find(|d| d.name() == name.trim())
            .unwrap_or_default()
    }

    /// The next choice, either way round.
    pub fn step(self, up: bool) -> DrawDistance {
        let at = DrawDistance::ALL
            .iter()
            .position(|&d| d == self)
            .unwrap_or(0);
        let n = DrawDistance::ALL.len();
        DrawDistance::ALL[if up { (at + 1) % n } else { (at + n - 1) % n }]
    }

    /// The reach's share, as a numerator over `SHARE_OVER`.
    fn share(self) -> u32 {
        match self {
            DrawDistance::Original => SHARE_OVER,
            DrawDistance::Far => SHARE_OVER * 3 / 2,
            DrawDistance::Farthest => SHARE_OVER * 5 / 2,
        }
    }

    /// The most cells each way of the choice's grid.
    fn most_half(self) -> u32 {
        match self {
            DrawDistance::Original | DrawDistance::Far => GRID_SIDE / 2,
            DrawDistance::Farthest => MAX_GRID_SIDE / 2,
        }
    }

    /// The grid's half size (cells each way) for the original's half: the original's unchanged,
    /// else its share held to the choice's most, never below the original's.
    pub fn half(self, original: u32) -> u32 {
        if self == DrawDistance::Original {
            return original;
        }
        let wide = (u64::from(original) * u64::from(self.share()) / u64::from(SHARE_OVER)) as u32;
        wide.min(self.most_half()).max(original)
    }

    /// How many entries the depth and sort lists take before the drawing refuses (and the margins
    /// beside it count from): the original's 0x1000, unchanged for the original choice, the lists'
    /// whole room for the others, whose larger grids gather more.
    pub fn list_room(self) -> u32 {
        if self == DrawDistance::Original {
            ORIGINAL_LIST_ROOM
        } else {
            super::faces::MOST_DEPTH_ENTRIES
        }
    }

    /// The far cells' limit for the original's `limit`, scaled as the grid's half is from the
    /// original's `original` to `half` (the original's unchanged).
    pub fn far_limit(self, limit: u32, original: u32, half: u32) -> u32 {
        if self == DrawDistance::Original || original == 0 {
            return limit;
        }
        (u64::from(limit) * u64::from(half) / u64::from(original)) as u32
    }

    /// Whether the far cells outside the view's cone are left out (the cell's own place decides;
    /// a record's faces can reach a long way from its cell, into the sight of a wide view). The
    /// original's choice keeps the cut up to `ORIGINAL_CONE_WIDENING_MOST` (16:9, as it has always
    /// been drawn); the farther choices and wider views leave it to the faces' own sight test.
    pub fn cuts_cells_to_cone(self, widening: f32) -> bool {
        self == DrawDistance::Original && widening <= ORIGINAL_CONE_WIDENING_MOST
    }

    /// Whether a face is hidden only when every one of its corners is out of sight (else its
    /// first corner decides): on every view wider than 4:3, and for the farther choices on all.
    pub fn tests_every_corner(self, widening: f32) -> bool {
        self != DrawDistance::Original || widening > 1.0
    }
}

/// The widest view (16:9 over 4:3, a little over for the rounding) whose far cells the original's
/// choice still cuts to the view's cone.
pub const ORIGINAL_CONE_WIDENING_MOST: f32 = 1.34;

/// The entries the sort lists hold at the original's draw distance.
pub const ORIGINAL_LIST_ROOM: u32 = 0x1000;

/// The cells a side of the grid for `half` cells each way: the original's 32 up to 16 each way,
/// else the largest.
pub fn grid_side(half: u32) -> u32 {
    if half <= GRID_SIDE / 2 {
        GRID_SIDE
    } else {
        MAX_GRID_SIDE
    }
}

/// The share's denominator.
const SHARE_OVER: u32 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_is_unchanged() {
        for reach in [0, 2, 5, 9, 12, 16, 40] {
            assert_eq!(DrawDistance::Original.half(reach), reach);
            assert_eq!(DrawDistance::Original.far_limit(16, reach, reach), 16);
        }
    }

    #[test]
    fn the_original_keeps_the_original_list_room() {
        assert_eq!(DrawDistance::Original.list_room(), 0x1000);
        assert!(DrawDistance::Far.list_room() > 0x1000);
        assert_eq!(
            DrawDistance::Farthest.list_room(),
            super::super::faces::MOST_DEPTH_ENTRIES
        );
    }

    #[test]
    fn the_wider_choices_grow_the_grid_within_their_sizes() {
        assert_eq!(DrawDistance::Far.half(5), 7);
        assert_eq!(DrawDistance::Far.half(9), 13);
        assert_eq!(DrawDistance::Far.half(12), 16);
        assert_eq!(DrawDistance::Farthest.half(9), 22);
        assert_eq!(DrawDistance::Farthest.half(12), 30);
        assert_eq!(DrawDistance::Farthest.half(20), 32);
        // A reach already past the choice's most is not shrunk.
        assert_eq!(DrawDistance::Far.half(20), 20);
    }

    #[test]
    fn the_cuts_to_the_sides_by_choice_and_view() {
        // 4:3, 16:10 and 16:9 keep the original's cone cut; 21:9 and 32:9 do not.
        for widening in [1.0, 1.2, 16.0 / 9.0 / (4.0 / 3.0)] {
            assert!(DrawDistance::Original.cuts_cells_to_cone(widening));
        }
        for widening in [21.0 / 9.0 / (4.0 / 3.0), 32.0 / 9.0 / (4.0 / 3.0)] {
            assert!(!DrawDistance::Original.cuts_cells_to_cone(widening));
        }
        assert!(!DrawDistance::Far.cuts_cells_to_cone(1.0));
        assert!(!DrawDistance::Farthest.cuts_cells_to_cone(1.0));
        assert!(!DrawDistance::Original.tests_every_corner(1.0));
        assert!(DrawDistance::Original.tests_every_corner(1.2));
        assert!(DrawDistance::Far.tests_every_corner(1.0));
    }

    #[test]
    fn the_side_fits_the_half() {
        assert_eq!(grid_side(16), 32);
        assert_eq!(grid_side(17), 64);
        assert_eq!(grid_side(32), 64);
    }

    #[test]
    fn the_limit_scales_with_the_grid() {
        assert_eq!(DrawDistance::Far.far_limit(16, 9, 13), 23);
        assert_eq!(DrawDistance::Farthest.far_limit(8, 4, 10), 20);
    }

    #[test]
    fn names_round_trip() {
        for d in DrawDistance::ALL {
            assert_eq!(DrawDistance::of(d.name()), d);
            assert_eq!(d.step(true).step(false), d);
        }
        assert_eq!(DrawDistance::of("x"), DrawDistance::Original);
    }
}
