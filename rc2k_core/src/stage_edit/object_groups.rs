//! The groups the Objects window lists the objects in.

/// A group of the game's objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Trees,
    Buildings,
    Vehicles,
    Signs,
    People,
    Animals,
    Others,
}

impl Group {
    /// Every group, in the order the window lists them.
    pub const ALL: [Group; 7] = [
        Group::Trees,
        Group::Buildings,
        Group::Vehicles,
        Group::Signs,
        Group::People,
        Group::Animals,
        Group::Others,
    ];

    /// The name on the group's tab.
    pub fn label(self) -> &'static str {
        match self {
            Group::Trees => "Trees",
            Group::Buildings => "Buildings",
            Group::Vehicles => "Vehicles",
            Group::Signs => "Signs",
            Group::People => "People",
            Group::Animals => "Animals",
            Group::Others => "Others",
        }
    }

    /// The game's group a name is (without regard to ASCII case), if it is one.
    pub fn named(name: &str) -> Option<Group> {
        Group::ALL
            .into_iter()
            .find(|g| g.label().eq_ignore_ascii_case(name.trim()))
    }
}

/// The groups of the game's objects that were sorted by hand (looking at each one), by object kind.
/// Every kind from the first to the last of a pair (both included) is in the group; a kind in none is sorted by its shape (`classify`).
const SORTED_BY_HAND: [(Group, &[(u32, u32)]); 6] = [
    (
        Group::Trees,
        &[(10, 11), (16, 17), (21, 22), (73, 73), (125, 125)],
    ),
    (
        Group::Buildings,
        &[
            (36, 36),
            (39, 43),
            (50, 50),
            (62, 62),
            (64, 64),
            (74, 77),
            (79, 81),
            (83, 84),
            (143, 145),
        ],
    ),
    (
        Group::Vehicles,
        &[
            (34, 34),
            (38, 38),
            (46, 47),
            (56, 56),
            (68, 69),
            (86, 86),
            (466, 480),
            (487, 487),
        ],
    ),
    (Group::Animals, &[(87, 88)]),
    (Group::Others, &[(44, 44), (52, 54), (59, 59), (72, 72)]),
    (Group::Signs, &[(163, 163)]),
];

/// The group the table sorted by hand puts the game's object `kind` in, if it has it.
pub fn sorted_by_hand(kind: u32) -> Option<Group> {
    SORTED_BY_HAND
        .iter()
        .find(|(_, ranges)| {
            ranges
                .iter()
                .any(|&(first, last)| (first..=last).contains(&kind))
        })
        .map(|&(group, _)| group)
}

/// The most characters a group's name a mod gives may have.
pub const MOST_GROUP_LEN: usize = 24;

/// Whether `name` is a group name a mod may give: 1 to `MOST_GROUP_LEN` characters, letters, digits,
/// spaces, `-`, `_` and `'`, starting with a letter or digit and ending with one (so the tab shows
/// what was written).
pub fn check_group_name(name: &str) -> Result<(), String> {
    let count = name.chars().count();
    if count == 0 || count > MOST_GROUP_LEN {
        return Err(format!(
            "a group name has 1 to {MOST_GROUP_LEN} characters, not {count}"
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\''))
    {
        return Err("a group name may hold letters, digits, spaces, - _ and ' only".to_owned());
    }
    let edge = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    if !edge(name.chars().next()) || !edge(name.chars().next_back()) {
        return Err("a group name starts and ends with a letter or a digit".to_owned());
    }
    Ok(())
}

/// The tabs of the window's groups: the game's, then the names the mods gave that are not the
/// game's, one tab for a name however it is written (the first spelling met is shown), in order met.
pub fn tab_names<'a>(given: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut tabs: Vec<String> = Group::ALL.iter().map(|g| g.label().to_owned()).collect();
    for name in given {
        if !tabs.iter().any(|t| t.eq_ignore_ascii_case(name)) {
            tabs.push(name.to_owned());
        }
    }
    tabs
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

/// The group of the game's object `kind`: the one the table sorted by hand gives, else the one its
/// shape tells.
pub fn group_of_game_object(kind: u32, shape: Shape) -> Group {
    sorted_by_hand(kind).unwrap_or_else(|| classify(shape))
}

/// The group an object is in, from its shape: people (a standing person, a crowd's strip), signs,
/// trees and bushes (the crossed planes of leaves), buildings (many faces, wide and high); the rest
/// are Others. (Vehicles and animals are told by the table only: no shape says them.)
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
        // Objects 5 (a tree), a bush, 140 (a spectator), 90 (a crowd), 147 (a sign), 49 and 304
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
    fn the_owner_s_hand_sorting_is_the_table() {
        let kinds = |ranges: &[std::ops::RangeInclusive<u32>]| -> Vec<u32> {
            ranges.iter().cloned().flatten().collect()
        };
        let wanted: [(Group, Vec<u32>); 6] = [
            (Group::Trees, vec![10, 11, 16, 17, 21, 22, 73, 125]),
            (
                Group::Buildings,
                kinds(&[
                    36..=36,
                    39..=43,
                    50..=50,
                    62..=62,
                    64..=64,
                    74..=77,
                    79..=81,
                ]),
            ),
            (
                Group::Vehicles,
                kinds(&[34..=34, 38..=38, 46..=47, 56..=56, 68..=69, 86..=86]),
            ),
            (Group::Animals, vec![87, 88]),
            (Group::Others, kinds(&[44..=44, 52..=54, 59..=59, 72..=72])),
            (Group::Signs, vec![163]),
        ];
        for (group, list) in wanted {
            for kind in list {
                assert_eq!(sorted_by_hand(kind), Some(group), "object {kind}");
            }
        }
        for kind in [83, 84, 143, 144, 145] {
            assert_eq!(
                sorted_by_hand(kind),
                Some(Group::Buildings),
                "object {kind}"
            );
        }
        for kind in (466..=480).chain([487]) {
            assert_eq!(sorted_by_hand(kind), Some(Group::Vehicles), "object {kind}");
        }
        assert_eq!(sorted_by_hand(5), None);
        assert_eq!(sorted_by_hand(481), None);
    }

    #[test]
    fn no_kind_is_sorted_into_two_groups() {
        let mut seen = std::collections::BTreeSet::new();
        for (_, ranges) in SORTED_BY_HAND {
            for &(first, last) in ranges {
                for kind in first..=last {
                    assert!(seen.insert(kind), "object {kind} is in two groups");
                }
            }
        }
    }

    #[test]
    fn a_kind_sorted_by_hand_ignores_its_shape() {
        // Object 36 has a bush's shape; the table says a building.
        assert_eq!(
            group_of_game_object(36, shape(8.9, 5.5, 30)),
            Group::Buildings
        );
        assert_eq!(group_of_game_object(5, shape(5.8, 15.0, 32)), Group::Trees);
    }

    #[test]
    fn group_names_a_mod_gives_are_checked_plainly() {
        for good in ["Vehicles", "Tractors", "Old 2-stroke", "Rock's", "a"] {
            assert!(check_group_name(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            " x",
            "x ",
            "-x",
            "a/b",
            "tab\tx",
            "<b>",
            "x\u{202e}y",
            &"n".repeat(25),
        ] {
            assert!(check_group_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn mod_groups_make_tabs_after_the_game_s_one_per_name() {
        let tabs = tab_names(["vehicles", "Tractors", "tractors", "ANIMALS", "Boats"]);
        assert_eq!(tabs.len(), Group::ALL.len() + 2);
        assert_eq!(&tabs[Group::ALL.len()..], ["Tractors", "Boats"]);
        assert_eq!(Group::named(" animals "), Some(Group::Animals));
    }

    #[test]
    fn every_group_has_a_label_and_the_others_come_last() {
        assert_eq!(Group::ALL.last(), Some(&Group::Others));
        assert!(Group::ALL.iter().all(|g| !g.label().is_empty()));
    }
}
