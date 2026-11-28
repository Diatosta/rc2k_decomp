//! A developer switch that turns the view's cuts off, to see what they take away:
//! `RC2K_VIEW_CUTS` is a comma list of `cells` (the cells outside the view's cone are not left
//! out), `hidden` (a face is not hidden by its first point's place), `corners` (a face is not
//! left out when none of its corners is in sight), `distance` (the far cells' limit), `depth`
//! (the far depth every polygon is clipped at); `sight` is the first three and `all` the five.
//! Unset, the game cuts as it always does. Read once; not a player's option.

use std::sync::OnceLock;

/// Which of the view's cuts are off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewCutsOff {
    pub cells: bool,
    pub hidden: bool,
    pub corners: bool,
    pub distance: bool,
    pub depth: bool,
}

impl ViewCutsOff {
    /// The switch's value read.
    fn parse(value: &str) -> Self {
        let mut off = Self::default();
        for name in value.split(',') {
            let sight = matches!(name, "sight" | "all");
            off.cells |= sight || name == "cells";
            off.hidden |= sight || name == "hidden";
            off.corners |= sight || name == "corners";
            off.distance |= name == "all" || name == "distance";
            off.depth |= name == "all" || name == "depth";
        }
        off
    }
}

/// The cuts the environment turned off.
pub fn off() -> ViewCutsOff {
    static OFF: OnceLock<ViewCutsOff> = OnceLock::new();
    *OFF.get_or_init(|| {
        std::env::var("RC2K_VIEW_CUTS")
            .map(|value| ViewCutsOff::parse(&value))
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_values() {
        assert_eq!(ViewCutsOff::parse(""), ViewCutsOff::default());
        assert_eq!(ViewCutsOff::parse("x"), ViewCutsOff::default());
        let sight = ViewCutsOff::parse("sight");
        assert!(sight.cells && sight.hidden && sight.corners && !sight.distance);
        let some = ViewCutsOff::parse("cells,distance");
        assert!(some.cells && !some.hidden && !some.corners && some.distance);
        let all = ViewCutsOff::parse("all");
        assert!(all.distance && all.depth);
        let depth = ViewCutsOff::parse("depth");
        assert!(depth.depth && !depth.distance && !depth.cells);
    }
}
