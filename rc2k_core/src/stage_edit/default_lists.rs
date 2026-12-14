//! The lists the texture browser has of its own, made from the game's textures: water, shadows, added light,
//! roads, gravel, grass, verges and trees. They are not the player's (nothing is added to them or taken away): a list
//! can be copied to a collection of the player's, which is then theirs to change.

use super::light_shaft::DrawKind;

/// What is known of a texture's kind from the game's texture info.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The surface kinds its four cells have, each once (0 is none).
    pub surfaces: Vec<u8>,
    /// How its picture is drawn over another (none when the record is not known).
    pub draw: Option<DrawKind>,
}

/// A list the browser offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultList {
    Water,
    Shadows,
    Light,
    Roads,
    Gravel,
    Grass,
    Verges,
    Trees,
}

/// The surface kinds.
const WATER: u8 = 5;
/// The surfaces of a made road: tarmac and cattle grid. (Gravel and dust are also the surfaces of
/// plain ground, so they are a list of their own.)
const ROAD: [u8; 2] = [1, 10];
/// The surfaces of gravel and dust.
const GRAVEL: [u8; 2] = [2, 6];
/// The surface kind of grass.
const GRASS: u8 = 7;
/// The surfaces of a verge: mud, snow, grass, rough, ice, thick snow, snow gravel.
const VERGE: [u8; 7] = [3, 4, 7, 8, 9, 11, 12];

/// The textures the game's tree walls are made of (trunks, foliage, the tops that stand over them): the
/// kinds that the stages' tall wall stacks (a few metres up to forty, one picture over another) use
/// throughout the rallies, found by looking at every stage's walls.
const TREES: [u32; 34] = [
    2016, 2017, 2020, 2021, 2032, 2033, 2040, 2041, 2044, 2045, 2968, 2970, 2973, 3104, 3105, 3106,
    3107, 3116, 3117, 3118, 3119, 3348, 3350, 5856, 5857, 5860, 5861, 5868, 5869, 5873, 5876, 5877,
    5884, 5885,
];

impl DefaultList {
    pub const ALL: [DefaultList; 8] = [
        DefaultList::Water,
        DefaultList::Shadows,
        DefaultList::Light,
        DefaultList::Roads,
        DefaultList::Gravel,
        DefaultList::Grass,
        DefaultList::Verges,
        DefaultList::Trees,
    ];

    /// The list's name.
    pub fn name(self) -> &'static str {
        match self {
            DefaultList::Water => "Water",
            DefaultList::Shadows => "Shadows",
            DefaultList::Light => "Light (added)",
            DefaultList::Roads => "Roads (tarmac)",
            DefaultList::Gravel => "Gravel and dust",
            DefaultList::Grass => "Grass",
            DefaultList::Verges => "Verges",
            DefaultList::Trees => "Trees",
        }
    }

    /// Whether the texture of kind `kind`, with these facts, is in the list.
    pub fn has(self, kind: u32, facts: &Facts) -> bool {
        let any = |kinds: &[u8]| facts.surfaces.iter().any(|s| kinds.contains(s));
        let only = |kinds: &[u8]| {
            facts
                .surfaces
                .iter()
                .filter(|&&s| s != 0)
                .all(|s| kinds.contains(s))
                && facts.surfaces.iter().any(|&s| s != 0)
        };
        match self {
            DefaultList::Water => any(&[WATER]),
            DefaultList::Roads => only(&ROAD),
            DefaultList::Gravel => only(&GRAVEL),
            DefaultList::Grass => only(&[GRASS]),
            DefaultList::Verges => only(&VERGE),
            DefaultList::Shadows => facts.draw == Some(DrawKind::Shadow),
            DefaultList::Light => facts.draw == Some(DrawKind::Added),
            DefaultList::Trees => TREES.contains(&kind),
        }
    }
}

/// The surface kinds of the four cells of texture `kind`'s record in the course info (`record`: the
/// kind's `KIND_RECORD` bytes), each once.
pub fn surfaces_of(record: &[u8]) -> Vec<u8> {
    let mut kinds: Vec<u8> = Vec::new();
    for &cell in record.get(0x20..0x24).unwrap_or_default() {
        let kind = cell & 0xF;
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(surfaces: &[u8]) -> Facts {
        Facts {
            surfaces: surfaces.to_vec(),
            draw: None,
        }
    }

    #[test]
    fn surfaces_are_the_four_cells_each_once() {
        let mut record = [0u8; 0x80];
        record[0x20..0x24].copy_from_slice(&[0x15, 5, 1, 0x11]);
        assert_eq!(surfaces_of(&record), vec![5, 1]);
        assert_eq!(surfaces_of(&[0; 4]), Vec::<u8>::new());
    }

    #[test]
    fn shadows_and_light_are_by_how_the_record_draws() {
        let drawn = |draw| Facts {
            draw: Some(draw),
            ..facts(&[0])
        };
        // Pictures 588 to 591 all hold shadow kinds: the record says so, not the picture's number.
        assert!(DefaultList::Shadows.has(591 * 16 + 4, &drawn(DrawKind::Shadow)));
        assert!(!DefaultList::Shadows.has(589 * 16, &drawn(DrawKind::Blended)));
        assert!(!DefaultList::Shadows.has(589 * 16, &facts(&[0])));
        assert!(DefaultList::Light.has(0x2E00, &drawn(DrawKind::Added)));
        assert!(!DefaultList::Light.has(0x2E00, &drawn(DrawKind::Shadow)));
    }

    #[test]
    fn trees_are_the_tree_wall_pictures_only() {
        // Picture 126 place 5 (trunks and leaves of a stage's tree wall) and 194 place 0; not a
        // stone fence's picture or the grass.
        assert!(DefaultList::Trees.has(126 * 16 + 5, &facts(&[0])));
        assert!(DefaultList::Trees.has(194 * 16, &facts(&[8])));
        assert!(!DefaultList::Trees.has(181 * 16 + 2, &facts(&[0])));
        assert!(!DefaultList::Trees.has(0, &facts(&[0])));
        assert!(
            TREES.windows(2).all(|w| w[0] < w[1]),
            "the kinds stay in order"
        );
    }

    #[test]
    fn lists_pick_by_surface() {
        assert!(DefaultList::Water.has(0, &facts(&[0, 5])));
        assert!(!DefaultList::Water.has(0, &facts(&[1])));
        assert!(DefaultList::Roads.has(0, &facts(&[1, 10])));
        assert!(DefaultList::Roads.has(0, &facts(&[0, 1])));
        assert!(!DefaultList::Roads.has(0, &facts(&[1, 2])));
        assert!(DefaultList::Gravel.has(0, &facts(&[2, 6])));
        assert!(!DefaultList::Roads.has(0, &facts(&[1, 7])));
        assert!(!DefaultList::Roads.has(0, &facts(&[0])));
        assert!(DefaultList::Grass.has(0, &facts(&[0, 7])));
        assert!(!DefaultList::Grass.has(0, &facts(&[7, 8])));
        assert!(!DefaultList::Grass.has(0, &facts(&[2])));
        assert!(DefaultList::Verges.has(0, &facts(&[7, 8])));
        assert!(!DefaultList::Verges.has(0, &facts(&[1])));
    }
}
