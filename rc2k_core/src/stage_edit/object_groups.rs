//! The groups the Objects window lists the objects in.

/// A group of objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Trees,
    Buildings,
    Signs,
    People,
    Others,
}

impl Group {
    /// Every group, in the order the window lists them.
    pub const ALL: [Group; 5] = [
        Group::Trees,
        Group::Buildings,
        Group::Signs,
        Group::People,
        Group::Others,
    ];

    /// The name on the group's tab.
    pub fn label(self) -> &'static str {
        match self {
            Group::Trees => "Trees",
            Group::Buildings => "Buildings",
            Group::Signs => "Signs",
            Group::People => "People",
            Group::Others => "Others",
        }
    }
}

/// What the game's files say of an object's shape: its size and the faces of its model. The game gives
/// its objects no names or kinds of thing, so the groups are told by the shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// How far across the model is, in metres.
    pub across: f32,
    /// How high it is, in metres.
    pub high: f32,
    /// The faces of the model.
    pub faces: usize,
}

/// The range of faces a tree's model has (crossed picture planes), the least across and height a tree
/// or bush has, and the largest across of a single standing person.
const TREE_FACES: std::ops::RangeInclusive<usize> = 20..=32;
const TREE_LEAST_ACROSS: f32 = 0.9;
const TREE_LEAST_HIGH: f32 = 1.0;
const PERSON_MOST_ACROSS: f32 = 0.6;
const PERSON_HIGH: std::ops::RangeInclusive<f32> = 1.0..=2.0;
/// A crowd's strip is a row of people as high as a standing person and long.
const CROWD_HIGH: std::ops::RangeInclusive<f32> = 1.7..=1.9;
const CROWD_LEAST_ACROSS: f32 = 2.0;
/// A sign (or a flag on a pole) is narrow, about as high as a person's chest and made of a few faces.
const SIGN_MOST_ACROSS: f32 = 1.0;
const SIGN_HIGH: std::ops::RangeInclusive<f32> = 1.2..=1.6;
const SIGN_MOST_FACES: usize = 7;
/// A building has many faces and is wide and high.
const BUILDING_LEAST_FACES: usize = 33;
const BUILDING_LEAST_ACROSS: f32 = 3.0;
const BUILDING_LEAST_HIGH: f32 = 2.5;

/// The group an object is in, from its shape: people (a standing person, a crowd's strip), signs,
/// trees and bushes (the crossed planes of leaves), buildings (many faces, wide and high); the rest
/// are Others.
pub fn classify(shape: Shape) -> Group {
    let Shape {
        across,
        high,
        faces,
    } = shape;
    if (across <= PERSON_MOST_ACROSS && PERSON_HIGH.contains(&high))
        || (CROWD_HIGH.contains(&high) && across >= CROWD_LEAST_ACROSS && faces <= SIGN_MOST_FACES)
    {
        Group::People
    } else if across <= SIGN_MOST_ACROSS && SIGN_HIGH.contains(&high) && faces <= SIGN_MOST_FACES {
        Group::Signs
    } else if TREE_FACES.contains(&faces) && across >= TREE_LEAST_ACROSS && high >= TREE_LEAST_HIGH
    {
        Group::Trees
    } else if faces >= BUILDING_LEAST_FACES
        && across >= BUILDING_LEAST_ACROSS
        && high >= BUILDING_LEAST_HIGH
    {
        Group::Buildings
    } else {
        Group::Others
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(across: f32, high: f32, faces: usize) -> Shape {
        Shape {
            across,
            high,
            faces,
        }
    }

    #[test]
    fn the_game_s_objects_fall_into_their_groups_by_shape() {
        // Objects 5 (a tree), 36 (a bush), 140 (a spectator), 90 (a crowd), 147 (a sign), 49 and 304
        // (buildings), 99 (a tall thin pole), 466 (a low wall piece).
        assert_eq!(classify(shape(5.8, 15.0, 32)), Group::Trees);
        assert_eq!(classify(shape(8.9, 5.5, 30)), Group::Trees);
        assert_eq!(classify(shape(0.5, 1.2, 1)), Group::People);
        assert_eq!(classify(shape(2.7, 1.8, 1)), Group::People);
        assert_eq!(classify(shape(0.8, 1.3, 2)), Group::Signs);
        assert_eq!(classify(shape(24.0, 7.0, 84)), Group::Buildings);
        assert_eq!(classify(shape(10.8, 5.3, 78)), Group::Buildings);
        assert_eq!(classify(shape(0.7, 32.0, 4)), Group::Others);
        assert_eq!(classify(shape(4.3, 1.3, 58)), Group::Others);
    }

    #[test]
    fn every_group_has_a_label_and_the_others_come_last() {
        assert_eq!(Group::ALL.last(), Some(&Group::Others));
        assert!(Group::ALL.iter().all(|g| !g.label().is_empty()));
    }
}
