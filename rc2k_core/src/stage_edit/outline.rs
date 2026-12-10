//! The outliner's rules: what the player made, grouped, the rows a window shows of it (collapsed
//! groups, a filter), and whether a thing is hidden from view. The window itself is the editor's
//! (`outliner`); it fills the groups from the stage, the lines, the pictures and the open mode's
//! document, and asks here which rows to draw.

use std::collections::BTreeSet;

/// A group of the outline. The order is the order they are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GroupId {
    Lines,
    Objects,
    Sections,
    References,
    TakenAway,
    /// The open mode's document entries made by one kind of entry.
    Entries(u16),
}

/// One thing in a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemId {
    /// A line, by its number.
    Line(u32),
    /// An object the player put, by its face's number.
    Object(u32),
    /// A section, by its place in the list.
    Section(usize),
    /// A reference picture, by its place in the list.
    Reference(usize),
    /// A face taken away, by number.
    Face(u32),
    /// An entry of the mode's document, by its id.
    Entry(u32),
}

/// A group and what it holds, in order. Labels are not kept here: they are asked for when a row is
/// drawn or the filter is looked through (a document of hundreds of entries costs nothing for the
/// rows that are not on the screen).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub title: String,
    pub items: Vec<ItemId>,
}

impl Group {
    pub fn new(id: GroupId, title: impl Into<String>, items: Vec<ItemId>) -> Self {
        Self {
            id,
            title: title.into(),
            items,
        }
    }
}

/// The entries of a mode's document in groups by the kind that made them: the groups in the
/// order of the kinds' numbers, the entries in the document's order. A group is called `name_of`
/// its kind.
pub fn entry_groups(
    entries: impl IntoIterator<Item = (u32, u16)>,
    name_of: impl Fn(u16) -> String,
) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (id, kind) in entries {
        match groups.iter_mut().find(|g| g.id == GroupId::Entries(kind)) {
            Some(group) => group.items.push(ItemId::Entry(id)),
            None => groups.push(Group::new(
                GroupId::Entries(kind),
                name_of(kind),
                vec![ItemId::Entry(id)],
            )),
        }
    }
    groups.sort_by_key(|g| g.id);
    groups
}

/// A row of the window, as places in the groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// A group's header, with how many of its things the filter lets through.
    Header { group: usize, shown: usize },
    /// One of a group's things.
    Item { group: usize, item: usize },
}

/// Whether `text` has every word of `filter` (case does not matter); a blank filter lets all
/// through.
pub fn matches(filter: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    filter
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
}

/// The rows to show: every group with something to show, its header and, unless it is collapsed,
/// its things. With a filter, a group whose title matches is shown whole, any other only with the
/// things whose `label` matches, and no group stays collapsed (what was looked for is not hidden
/// behind a fold). Groups with nothing to show are left out, with or without a filter.
pub fn rows(
    groups: &[Group],
    collapsed: &BTreeSet<GroupId>,
    filter: &str,
    mut label: impl FnMut(&ItemId) -> String,
) -> Vec<Row> {
    let filtering = filter.split_whitespace().next().is_some();
    let mut out = Vec::new();
    for (g, group) in groups.iter().enumerate() {
        if group.items.is_empty() {
            continue;
        }
        let keep: Vec<usize> = if !filtering || matches(filter, &group.title) {
            (0..group.items.len()).collect()
        } else {
            (0..group.items.len())
                .filter(|&i| matches(filter, &label(&group.items[i])))
                .collect()
        };
        if keep.is_empty() {
            continue;
        }
        out.push(Row::Header {
            group: g,
            shown: keep.len(),
        });
        if filtering || !collapsed.contains(&group.id) {
            out.extend(keep.into_iter().map(|item| Row::Item { group: g, item }));
        }
    }
    out
}

/// A group's header: its title and the count, or `shown of count` when a filter cuts it down.
pub fn header_text(title: &str, count: usize, shown: usize) -> String {
    if shown == count {
        format!("{title} ({count})")
    } else {
        format!("{title} ({shown} of {count})")
    }
}

/// Whether a thing is hidden from view: it hides faces, and these are the ones hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    /// None of its faces is hidden (or it has none: there is nothing to hide).
    No,
    Part,
    All,
}

/// How much of `faces` is among the `hidden` ones (nothing is looked at when none is hidden).
pub fn hidden_of(faces: impl IntoIterator<Item = u32>, hidden: &BTreeSet<u32>) -> Hidden {
    if hidden.is_empty() {
        return Hidden::No;
    }
    let (mut count, mut all) = (0usize, 0usize);
    for f in faces {
        all += 1;
        count += usize::from(hidden.contains(&f));
    }
    if count == 0 {
        Hidden::No
    } else if count == all {
        Hidden::All
    } else {
        Hidden::Part
    }
}

/// What the eye does to a thing that is `state`: all hidden are shown again, else all are hidden.
pub fn eye_hides(state: Hidden) -> bool {
    state != Hidden::All
}

/// The place an entry's text names as `centre X Y Z` (metres): the word, then three numbers, as a
/// mode's entries name a face by where its middle is. None when the text has no such place.
pub fn centre_in_text(text: &str) -> Option<[f64; 3]> {
    let mut words = text.split_whitespace();
    while let Some(word) = words.next() {
        if word != "centre" {
            continue;
        }
        let mut place = [0.0f64; 3];
        let mut rest = words.clone();
        let all = place.iter_mut().all(|c| {
            rest.next()
                .and_then(|w| w.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .map(|v| *c = v)
                .is_some()
        });
        if all {
            return Some(place);
        }
    }
    None
}

/// The nearest a view is put to what it frames, and the share of its extent it stands back by.
pub const FRAME_NEAREST: f64 = 12.0;
pub const FRAME_BACK: f64 = 1.6;

/// How far a camera stands from what is `extent` units across (the larger side of its box),
/// that it is seen whole.
pub fn frame_distance(extent: f64) -> f64 {
    (extent * FRAME_BACK).max(FRAME_NEAREST)
}

/// The middle and the larger side of the box about `places`; none when there are none.
pub fn bounds(places: impl IntoIterator<Item = [f64; 3]>) -> Option<([f64; 3], f64)> {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    let mut any = false;
    for p in places {
        any = true;
        for k in 0..3 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    any.then(|| {
        let middle = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
        let extent = (0..3).map(|k| high[k] - low[k]).fold(0.0, f64::max);
        (middle, extent)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(kind: u16) -> String {
        match kind {
            1 => "Delete a face".to_owned(),
            5 => "Merge corners".to_owned(),
            n => format!("kind {n}"),
        }
    }

    #[test]
    fn entries_are_grouped_by_their_kind_in_the_kinds_order_and_keep_their_own() {
        let groups = entry_groups([(10, 5), (11, 1), (12, 5), (13, 9)], name);
        let seen: Vec<(GroupId, &str, Vec<ItemId>)> = groups
            .iter()
            .map(|g| (g.id, g.title.as_str(), g.items.clone()))
            .collect();
        assert_eq!(
            seen,
            vec![
                (
                    GroupId::Entries(1),
                    "Delete a face",
                    vec![ItemId::Entry(11)]
                ),
                (
                    GroupId::Entries(5),
                    "Merge corners",
                    vec![ItemId::Entry(10), ItemId::Entry(12)]
                ),
                (GroupId::Entries(9), "kind 9", vec![ItemId::Entry(13)]),
            ]
        );
        assert!(entry_groups([], name).is_empty());
    }

    #[test]
    fn the_filter_wants_every_word_whatever_the_case() {
        assert!(matches("", "anything"));
        assert!(matches("  ", "anything"));
        assert!(matches("wall 3", "Wall line 3"));
        assert!(matches("LINE wall", "Wall line 3"));
        assert!(!matches("wall 4", "Wall line 3"));
    }

    fn lines() -> Vec<Group> {
        vec![
            Group::new(
                GroupId::Lines,
                "Lines",
                vec![ItemId::Line(1), ItemId::Line(2), ItemId::Line(3)],
            ),
            Group::new(GroupId::Objects, "Objects", Vec::new()),
            Group::new(
                GroupId::TakenAway,
                "Faces taken away",
                vec![ItemId::Face(7), ItemId::Face(9)],
            ),
        ]
    }

    fn label(item: &ItemId) -> String {
        match item {
            ItemId::Line(n) => format!("Wall line {n}"),
            ItemId::Face(n) => format!("face {n}"),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn rows_are_the_headers_and_the_open_groups_things_and_empty_groups_are_left_out() {
        let groups = lines();
        let mut collapsed = BTreeSet::new();
        let all = rows(&groups, &collapsed, "", label);
        assert_eq!(all.len(), 2 + 3 + 2);
        assert_eq!(all[0], Row::Header { group: 0, shown: 3 });
        assert_eq!(all[1], Row::Item { group: 0, item: 0 });
        assert_eq!(all[4], Row::Header { group: 2, shown: 2 });
        collapsed.insert(GroupId::Lines);
        let folded = rows(&groups, &collapsed, "", label);
        assert_eq!(
            folded,
            vec![
                Row::Header { group: 0, shown: 3 },
                Row::Header { group: 2, shown: 2 },
                Row::Item { group: 2, item: 0 },
                Row::Item { group: 2, item: 1 },
            ]
        );
    }

    #[test]
    fn a_filter_cuts_the_things_opens_the_folds_and_a_matching_title_keeps_its_group_whole() {
        let groups = lines();
        let collapsed: BTreeSet<GroupId> = [GroupId::Lines].into_iter().collect();
        assert_eq!(
            rows(&groups, &collapsed, "line 2", label),
            vec![
                Row::Header { group: 0, shown: 1 },
                Row::Item { group: 0, item: 1 },
            ]
        );
        assert_eq!(
            rows(&groups, &collapsed, "taken", label),
            vec![
                Row::Header { group: 2, shown: 2 },
                Row::Item { group: 2, item: 0 },
                Row::Item { group: 2, item: 1 },
            ]
        );
        assert!(rows(&groups, &collapsed, "nothing like it", label).is_empty());
    }

    #[test]
    fn a_filter_asks_for_labels_only_when_it_is_typed() {
        let groups = lines();
        let mut asked = 0;
        rows(&groups, &BTreeSet::new(), "", |i| {
            asked += 1;
            label(i)
        });
        assert_eq!(asked, 0);
        rows(&groups, &BTreeSet::new(), "x", |i| {
            asked += 1;
            label(i)
        });
        assert_eq!(asked, 5);
    }

    #[test]
    fn header_text_counts_and_says_how_many_the_filter_leaves() {
        assert_eq!(header_text("Lines", 3, 3), "Lines (3)");
        assert_eq!(header_text("Lines", 3, 1), "Lines (1 of 3)");
    }

    #[test]
    fn the_eye_hides_all_unless_all_are_hidden_and_a_thing_with_no_faces_is_not_hidden() {
        let hidden: BTreeSet<u32> = [1, 2].into_iter().collect();
        assert_eq!(hidden_of([1, 2], &hidden), Hidden::All);
        assert_eq!(hidden_of([1, 3], &hidden), Hidden::Part);
        assert_eq!(hidden_of([3, 4], &hidden), Hidden::No);
        assert_eq!(hidden_of([], &hidden), Hidden::No);
        assert_eq!(hidden_of([1], &BTreeSet::new()), Hidden::No);
        assert!(!eye_hides(Hidden::All));
        assert!(eye_hides(Hidden::Part));
        assert!(eye_hides(Hidden::No));
    }

    #[test]
    fn a_centre_in_an_entrys_text_is_a_place() {
        assert_eq!(
            centre_in_text("centre -1217.39 165.11 634.22 kind 1 corner 0"),
            Some([-1217.39, 165.11, 634.22])
        );
        assert_eq!(centre_in_text("stage 41 face 1676 corner 1"), None);
        assert_eq!(centre_in_text("centre 1 2"), None);
        assert_eq!(
            centre_in_text("centre 1 x 3 centre 4 5 6"),
            Some([4.0, 5.0, 6.0])
        );
        assert_eq!(centre_in_text("centre inf 1 2"), None);
    }

    #[test]
    fn framing_stands_back_by_the_extent_and_never_closer_than_the_nearest() {
        let (middle, extent) = bounds([[0.0, 0.0, 0.0], [10.0, 2.0, -30.0]]).unwrap();
        assert_eq!(middle, [5.0, 1.0, -15.0]);
        assert_eq!(extent, 30.0);
        assert_eq!(frame_distance(extent), 30.0 * FRAME_BACK);
        assert_eq!(frame_distance(1.0), FRAME_NEAREST);
        assert!(bounds([]).is_none());
    }
}
