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
/// Every kind from the first to the last of a pair (both included) is in the group; a kind in none is in Others.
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

/// The group of the game's object `kind`: the one the table sorted by hand gives; an object the
/// table does not name is in Others.
pub fn group_of_game_object(kind: u32) -> Group {
    sorted_by_hand(kind).unwrap_or(Group::Others)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn an_object_the_table_does_not_name_is_in_others() {
        assert_eq!(group_of_game_object(36), Group::Buildings);
        assert_eq!(group_of_game_object(5), Group::Others);
        assert_eq!(group_of_game_object(140), Group::Others);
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
