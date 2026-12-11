//! The tabs of the Item panel for the line being edited: which tabs a line has for what is chosen
//! on it, which one shows, and the choice remembered per kind of line. A road line has Point,
//! Section, Line and Ford; a wall line Point, Look, Wall and Along the road; a line of poles Point,
//! Poles and Along the road; a stream Point and Stream. The tab chosen is kept for the kind: a tab the line does not have now
//! (no point chosen, no section there) shows the first the line has, and the chosen one comes back
//! when it applies again.

/// A tab of the Item panel's line view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// The chosen points' settings.
    Point,
    /// The section that starts at the chosen point.
    Section,
    /// The road line's own settings and looks.
    Line,
    /// The ford at the chosen point.
    Ford,
    /// The look of a wall line (the presets).
    Look,
    /// The wall line's own settings.
    Wall,
    /// The settings of a line of poles.
    Poles,
    /// The line's tie to a road.
    Along,
    /// The settings of a stream line.
    Stream,
}

impl Tab {
    /// The label on the tab.
    pub fn label(self) -> &'static str {
        match self {
            Tab::Point => "Point",
            Tab::Section => "Section",
            Tab::Line => "Line",
            Tab::Ford => "Ford",
            Tab::Look => "Look",
            Tab::Wall => "Wall",
            Tab::Poles => "Poles",
            Tab::Along => "Along the road",
            Tab::Stream => "Stream",
        }
    }
}

/// The kinds of line that keep a tab of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Road,
    Wall,
    Poles,
    Stream,
}

impl Kind {
    fn index(self) -> usize {
        self as usize
    }

    /// The tab that holds the line's own settings (the kind's tool options are there too).
    pub fn main_tab(self) -> Tab {
        match self {
            Kind::Road => Tab::Line,
            Kind::Wall => Tab::Wall,
            Kind::Poles => Tab::Poles,
            Kind::Stream => Tab::Stream,
        }
    }

    /// The tab a first use of the kind opens on: a wall line's look is the first thing to choose.
    fn first_tab(self) -> Tab {
        match self {
            Kind::Wall => Tab::Look,
            _ => self.main_tab(),
        }
    }
}

/// What is chosen on the line, as far as the tabs go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    /// Some points are chosen (and the line's points are its own to move: not a tied line's).
    pub points: bool,
    /// Exactly one point is chosen and a section starts there.
    pub section: bool,
    /// Exactly one point is chosen and a ford is there.
    pub ford: bool,
}

/// The tabs a line of `kind` has with `chosen`, in the order they are drawn.
pub fn tabs(kind: Kind, chosen: Chosen) -> Vec<Tab> {
    let mut tabs = Vec::with_capacity(4);
    if chosen.points {
        tabs.push(Tab::Point);
    }
    match kind {
        Kind::Road => {
            if chosen.section {
                tabs.push(Tab::Section);
            }
            tabs.push(Tab::Line);
            if chosen.ford {
                tabs.push(Tab::Ford);
            }
        }
        Kind::Wall => tabs.extend([Tab::Look, Tab::Wall, Tab::Along]),
        Kind::Poles => tabs.extend([Tab::Poles, Tab::Along]),
        Kind::Stream => tabs.push(Tab::Stream),
    }
    tabs
}

/// What to draw this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The tab that shows.
    pub shown: Tab,
    /// The tab has to be put up (the tabs changed since the last frame), not only drawn.
    pub put_up: bool,
}

/// The tab chosen for each kind of line, and the tabs drawn last frame.
#[derive(Clone, Debug)]
pub struct Tabs {
    chosen: [Tab; 4],
    last: Vec<Tab>,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            chosen: [Kind::Road, Kind::Wall, Kind::Poles, Kind::Stream].map(Kind::first_tab),
            last: Vec::new(),
        }
    }
}

impl Tabs {
    /// The tab that shows among `available` (the chosen one if the line has it, else the first), and
    /// whether the tab bar has to be told, because the tabs differ from the last frame's.
    pub fn plan(&mut self, kind: Kind, available: &[Tab]) -> Option<Plan> {
        let first = *available.first()?;
        let shown = if available.contains(&self.chosen[kind.index()]) {
            self.chosen[kind.index()]
        } else {
            first
        };
        let put_up = self.last != available;
        self.last = available.to_vec();
        Some(Plan { shown, put_up })
    }

    /// The player clicked `tab`: it is the one kept for `kind`.
    pub fn chose(&mut self, kind: Kind, tab: Tab) {
        self.chosen[kind.index()] = tab;
    }

    /// The tab bar is not drawn (no line): the next one is put up.
    pub fn forget_drawn(&mut self) {
        self.last.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Chosen = Chosen {
        points: false,
        section: false,
        ford: false,
    };

    #[test]
    fn a_road_line_with_no_point_chosen_has_only_its_line_tab() {
        assert_eq!(tabs(Kind::Road, NONE), [Tab::Line]);
    }

    #[test]
    fn a_road_point_shows_its_section_and_ford_only_where_they_are() {
        let point = Chosen {
            points: true,
            ..NONE
        };
        assert_eq!(tabs(Kind::Road, point), [Tab::Point, Tab::Line]);
        let all = Chosen {
            points: true,
            section: true,
            ford: true,
        };
        assert_eq!(
            tabs(Kind::Road, all),
            [Tab::Point, Tab::Section, Tab::Line, Tab::Ford]
        );
    }

    #[test]
    fn a_wall_line_has_look_wall_and_along_the_road() {
        assert_eq!(tabs(Kind::Wall, NONE), [Tab::Look, Tab::Wall, Tab::Along]);
        let point = Chosen {
            points: true,
            ..NONE
        };
        assert_eq!(
            tabs(Kind::Wall, point),
            [Tab::Point, Tab::Look, Tab::Wall, Tab::Along]
        );
    }

    #[test]
    fn a_stream_line_has_its_stream_tab_and_the_points_when_some_are_chosen() {
        assert_eq!(tabs(Kind::Stream, NONE), [Tab::Stream]);
        let point = Chosen {
            points: true,
            ..NONE
        };
        assert_eq!(tabs(Kind::Stream, point), [Tab::Point, Tab::Stream]);
    }

    #[test]
    fn the_tab_chosen_is_kept_and_comes_back_when_it_applies_again() {
        let mut tabs = Tabs::default();
        let with = [Tab::Point, Tab::Section, Tab::Line];
        let without = [Tab::Point, Tab::Line];
        tabs.chose(Kind::Road, Tab::Section);
        assert_eq!(tabs.plan(Kind::Road, &with).unwrap().shown, Tab::Section);
        // The point has no section: the first tab shows, the choice is kept.
        let plan = tabs.plan(Kind::Road, &without).unwrap();
        assert_eq!(plan.shown, Tab::Point);
        assert!(plan.put_up);
        let plan = tabs.plan(Kind::Road, &with).unwrap();
        assert_eq!(plan.shown, Tab::Section);
        assert!(plan.put_up);
    }

    #[test]
    fn the_tab_is_put_up_only_when_the_tabs_change() {
        let mut tabs = Tabs::default();
        let set = [Tab::Line];
        assert!(tabs.plan(Kind::Road, &set).unwrap().put_up);
        assert!(!tabs.plan(Kind::Road, &set).unwrap().put_up);
        tabs.forget_drawn();
        assert!(tabs.plan(Kind::Road, &set).unwrap().put_up);
    }

    #[test]
    fn each_kind_keeps_its_own_choice() {
        let mut tabs = Tabs::default();
        tabs.chose(Kind::Wall, Tab::Look);
        assert_eq!(
            tabs.plan(Kind::Road, &[Tab::Line]).unwrap().shown,
            Tab::Line
        );
        assert_eq!(
            tabs.plan(Kind::Wall, &[Tab::Look, Tab::Wall, Tab::Along])
                .unwrap()
                .shown,
            Tab::Look
        );
        assert_eq!(tabs.plan(Kind::Poles, &[]), None);
    }
}
