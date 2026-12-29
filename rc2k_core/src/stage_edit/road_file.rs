//! A line's kind and settings as a lines file holds them, and the road line's two shapes there.
//!
//! A road line keeps its looks in sections, and always has a first one: in memory it is the road's
//! `first`, in the file the first point's `section`. The line itself writes only what holds for the
//! whole line (the ground's picture, the main road, the splits' spacing, the ends, the junctions,
//! the land, the gates). A section keeps its own picture blend, and an end point its own kerb radius
//! (`corner`) and junction blend (`junction_blend`).
//!
//! A file written before had the looks on the line (`road`, `verge`, `half_width`, `verge_width`,
//! `turns`, `fades`): they are read as the first section, which the road was made with when the first
//! point started no section of its own, so such a line builds the same course. Where the first point
//! did start a section, the road was made with that, and it stays the first section. Either way the
//! reading is told (`Upgrade`), so that the editor says the file will be written in the new shape;
//! the check number of what a built line was made from is carried over to the new shape when it
//! matched the old one, so that a line read so is still built.
//!
//! A file written before the picture blend was a section's, and the kerb radius and junction blend
//! a road end's, had those three on the line (`blend`, `kerb_radius`, `blend_length`): they are read
//! as the blend of every section after the first, and as the kerb radius (of a secondary road) and
//! junction blend of both ends, which builds the same stage.

use super::EditError;
use super::land_grain::DEFAULT_LAND_STEP;
use super::lines::{LinePoint, Poles, Spec, Wall};
use super::lines_tie::Tie;
use super::look::Look;
use super::road_blend::PictureBlend;
use super::road_line::{DEFAULT_BLEND_LENGTH, DEFAULT_KERB_RADIUS, Road};
use super::road_looks::PictureTurns;
use super::road_over::Fades;
use super::road_route::RoadEnds;
use super::road_sections::RoadSection;
use super::stream::Stream;
use serde::{Deserialize, Serialize};

/// What a line is, as the file writes it (`Spec`, with a road's settings as `RoadText`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SpecText {
    Wall(Wall),
    Poles(Poles),
    Road(RoadText),
    Stream(Stream),
}

/// A road line's settings as the file writes them. The keys of the older shape (the looks on the
/// line) are read and never written; the order of the keys is the one the older shape was written
/// in, so that the check number of an older line can be taken again (`legacy_fingerprint`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadText {
    /// Older shape: the road's look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub road: Option<Look>,
    /// Older shape: the verge's look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verge: Option<Look>,
    pub ground: Look,
    /// Older shape: the road's half width and the verge's width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half_width: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verge_width: Option<i32>,
    pub split_every: i32,
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub main: bool,
    /// Older shape: the pictures' turns and fades.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<PictureTurns>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fades: Option<Fades>,
    /// Older shape: the picture blend of every section after the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend: Option<PictureBlend>,
    #[serde(default = "yes")]
    pub gates: bool,
    /// Older shape: the kerb radius of a secondary road's ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerb_radius: Option<i32>,
    /// Older shape: the junction blend of both ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend_length: Option<i32>,
    /// Retired: which of two builders laid the stage's junctions, and what one of them showed in
    /// its rounded corners (there is one builder now). Read, told (`Upgrade::JunctionKeys`) and
    /// passed over: a line saved with either is not what its stage was made from, so its check
    /// number stays the old one and the stage is built again.
    #[serde(default, skip_serializing)]
    pub junctions: Option<Retired>,
    #[serde(default, skip_serializing)]
    pub corner_fill: Option<Retired>,
    #[serde(default, skip_serializing_if = "RoadEnds::is_default")]
    pub ends: RoadEnds,
    /// Retired: how the whole road's land was laid (`"banked"` or `"eased"`; every stage's land is
    /// one surface with its roads now). Read, told (`Upgrade::LandKey`) and passed over; held, in
    /// the place it was written in, only to take again the check number of a line saved with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land: Option<String>,
    #[serde(
        default = "default_land_step",
        skip_serializing_if = "is_default_land_step"
    )]
    pub land_step: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_reach: Option<i32>,
    /// The first section of a line with no points (with points, the first point holds it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<RoadSection>,
}

/// The value of a retired key that is read and passed over: whatever text the file has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub struct Retired;

impl From<String> for Retired {
    fn from(_: String) -> Self {
        Retired
    }
}

/// The value of the retired key `land` of a road whose land followed its roads, as it is laid now.
const EASED_LAND: &str = "eased";

fn yes() -> bool {
    true
}

fn is_yes(value: &bool) -> bool {
    *value
}

fn default_land_step() -> i32 {
    DEFAULT_LAND_STEP
}

fn is_default_land_step(mm: &i32) -> bool {
    *mm == DEFAULT_LAND_STEP
}

impl RoadText {
    /// The line-wide settings of `road`, as the file writes them (its first section goes with the
    /// first point; `section` is set apart for a line with none).
    pub fn of(road: &Road) -> Self {
        Self {
            road: None,
            verge: None,
            ground: road.ground,
            half_width: None,
            verge_width: None,
            split_every: road.split_every,
            main: road.main,
            turns: None,
            fades: None,
            blend: None,
            gates: road.gates,
            kerb_radius: None,
            blend_length: None,
            junctions: None,
            corner_fill: None,
            ends: road.ends,
            land: None,
            land_step: road.land_step,
            land_reach: road.land_reach,
            section: None,
        }
    }

    /// The looks of the older shape as the section they were, if the settings have them: the four
    /// that were needed are all there or none is (`label` names the line in the refusal).
    fn legacy_section(&self, label: &str) -> Result<Option<RoadSection>, EditError> {
        match (self.road, self.verge, self.half_width, self.verge_width) {
            (Some(road), Some(verge), Some(half_width), Some(verge_width)) => {
                Ok(Some(RoadSection {
                    road,
                    verge,
                    half_width,
                    verge_width,
                    turns: self.turns.unwrap_or_default(),
                    fades: self.fades.unwrap_or_default(),
                    ..RoadSection::default()
                }))
            }
            (None, None, None, None) if self.turns.is_none() && self.fades.is_none() => Ok(None),
            _ => Err(EditError::new(format!(
                "{label} has some of the looks a road line held before its sections did (road, verge, half_width and verge_width go together, with turns and fades): put all four on the line, or none and the looks in the first point's section"
            ))),
        }
    }

    /// The road these settings and `first` make.
    fn road(&self, first: RoadSection) -> Road {
        Road {
            first,
            ground: self.ground,
            split_every: self.split_every,
            main: self.main,
            gates: self.gates,
            ends: self.ends,
            land_step: self.land_step,
            land_reach: self.land_reach,
        }
    }

    /// The settings as the older shape wrote them, for its check number: a turn, fade, blend,
    /// kerb radius or junction blend left at what it is unless set was not written.
    fn as_written_before(&self) -> Self {
        Self {
            turns: self.turns.filter(|t| !t.is_default()),
            fades: self.fades.filter(|f| !f.is_default()),
            blend: self.blend.filter(|b| !b.is_default()),
            kerb_radius: self.kerb_radius.filter(|&mm| mm != DEFAULT_KERB_RADIUS),
            blend_length: self.blend_length.filter(|&mm| mm != DEFAULT_BLEND_LENGTH),
            ..self.clone()
        }
    }

    /// Whether the settings have a key that the picture blend, the kerb radius and the junction
    /// blend were written under before they were a section's and an end's.
    fn has_line_wide_keys(&self) -> bool {
        self.blend.is_some() || self.kerb_radius.is_some() || self.blend_length.is_some()
    }

    /// Puts the line-wide picture blend, kerb radius and junction blend of the older shape where
    /// they live now: the blend on every section after the first (`points` hold those of the
    /// points after the first, whose section the first is), the kerb radius (of a secondary road)
    /// and the junction blend on both end points, where an end has none of its own.
    fn move_line_wide(&self, points: &mut [LinePoint]) {
        if let Some(blend) = self.blend {
            for section in points.iter_mut().filter_map(|p| p.section.as_mut()) {
                section.blend = blend;
            }
        }
        // (A road's own kerb radius matters at the ends of a secondary road only: the mouths where
        // it meets another.)
        let kerb = self
            .kerb_radius
            .filter(|&mm| !self.main && mm != DEFAULT_KERB_RADIUS);
        let blend = self.blend_length.filter(|&mm| mm != DEFAULT_BLEND_LENGTH);
        let last = points.len().saturating_sub(1);
        for end in [0, last] {
            if let Some(p) = points.get_mut(end) {
                if let Some(mm) = kerb {
                    p.corner = p.corner.or(Some(mm));
                }
                if let Some(mm) = blend {
                    p.junction_blend = p.junction_blend.or(Some(mm));
                }
            }
        }
    }
}

/// `spec` and `points` as the file writes them: a road's first section is its first point's.
pub fn spec_text(spec: &Spec, points: &[LinePoint]) -> (SpecText, Vec<LinePoint>) {
    let mut points = points.to_vec();
    let text = match spec {
        Spec::Wall(w) => SpecText::Wall(*w),
        Spec::Poles(p) => SpecText::Poles(*p),
        Spec::Stream(s) => SpecText::Stream(*s),
        Spec::Road(road) => {
            let mut text = RoadText::of(road);
            // (A section left on the first point is what the road is built with: it is the
            // first, as `Line::settle_first_section` makes it.)
            match points.first_mut() {
                Some(p) => p.section = Some(p.section.unwrap_or(road.first)),
                None => text.section = Some(road.first),
            }
            SpecText::Road(text)
        }
    };
    (text, points)
}

/// What reading a road line in the older shape found to tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    /// The looks on the line are its first section now.
    LooksMoved,
    /// The first point had a section of its own, which the road was made with: it is the first
    /// section, and the looks on the line are let go. They laid no face (the section's did); their
    /// turns and fades nothing at all.
    LooksKept {
        /// The line's road or verge picture was not the section's.
        pictures: bool,
        /// The line's widths were not the section's: they placed the gates and a junction's marks,
        /// which go by the section's now.
        widths: bool,
    },
    /// The line had the retired key `land`: it is passed over, and not written again.
    LandKey,
    /// The line had a retired key of the junctions' builders (`junctions`, `corner_fill`): it is
    /// passed over, and not written again.
    JunctionKeys,
    /// A point of the line had the retired key `ease` in its land settings: it is passed over, and
    /// not written again.
    PointEase,
    /// The line had the picture blend, the kerb radius or the junction blend on the line itself:
    /// they are the sections' and the ends' now, read as the same on each, and the next save
    /// writes them so.
    SettingsMoved,
}

/// A line read in an older shape: its label and what there is to tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadNote {
    pub line: String,
    pub upgrade: Upgrade,
}

/// A line's kind and points as read from the file: the spec, the points (a road's first point with
/// no section of its own), the check number carried over to the new shape, and what there is to
/// tell of an older shape.
pub struct Read {
    pub spec: Spec,
    pub points: Vec<LinePoint>,
    pub made_for: Option<u32>,
    pub upgrade: Option<Upgrade>,
    /// Whether the line had the retired key `land` (`Upgrade::LandKey`).
    pub retired_land: bool,
    /// Whether the line had a retired key of the junctions' builders (`Upgrade::JunctionKeys`).
    pub retired_junctions: bool,
    /// Whether the line had the picture blend, kerb radius or junction blend on the line itself
    /// (`Upgrade::SettingsMoved`).
    pub moved_settings: bool,
}

/// The line `label` as the file has it: `spec`, `points`, its check number `made_for` and its `tie`.
pub fn read(
    label: &str,
    spec: SpecText,
    mut points: Vec<LinePoint>,
    made_for: Option<u32>,
    tie: &Option<Tie>,
) -> Result<Read, EditError> {
    let text = match spec {
        SpecText::Wall(w) => return Ok(plain(Spec::Wall(w), points, made_for)),
        SpecText::Poles(p) => return Ok(plain(Spec::Poles(p), points, made_for)),
        SpecText::Stream(s) => return Ok(plain(Spec::Stream(s), points, made_for)),
        SpecText::Road(text) => text,
    };
    let retired_land = text.land.is_some();
    let retired_junctions = text.junctions.is_some() || text.corner_fill.is_some();
    // A line saved with the land that followed its roads was made as it is made now.
    let same_land = text.land.as_deref() == Some(EASED_LAND);
    let legacy = text.legacy_section(label)?;
    let own = match (points.first_mut(), text.section) {
        (Some(_), Some(_)) => {
            return Err(EditError::new(format!(
                "{label} has a `section` of its own and points: the first point holds the first section"
            )));
        }
        (Some(p), None) => p.section.take(),
        (None, section) => section,
    };
    let (first, upgrade) = match (own, legacy) {
        (Some(own), None) => (own, None),
        (None, None) => (RoadSection::default(), None),
        (None, Some(legacy)) => (legacy, Some(Upgrade::LooksMoved)),
        (Some(own), Some(legacy)) => {
            let upgrade = Upgrade::LooksKept {
                pictures: own.road != legacy.road || own.verge != legacy.verge,
                widths: own.half_width != legacy.half_width
                    || own.verge_width != legacy.verge_width,
            };
            (own, Some(upgrade))
        }
    };
    let spec = Spec::Road(text.road(first));
    // The line-wide blend, kerb radius and junction blend go to the sections and the ends.
    let moved = text.has_line_wide_keys();
    let mut moved_points = points.clone();
    if moved {
        text.move_line_wide(&mut moved_points);
    }
    // A line built in the older shape, or with the retired key of the land it still has, is built
    // in the new: what it was made from is the same.
    let made_for = match made_for {
        Some(old) if upgrade.is_some() || same_land || moved => {
            let (before, written) = if upgrade.is_some() || moved {
                let mut before = points.clone();
                if let (Some(p), Some(_)) = (before.first_mut(), own) {
                    p.section = own;
                }
                (before, SpecText::Road(text.as_written_before()))
            } else {
                // (In the new shape the first section is written on the first point, or on a line
                // with no points; the key in the place it was written in.)
                let (mut written, before) = spec_text(&Spec::Road(text.road(first)), &points);
                if let SpecText::Road(road) = &mut written {
                    road.land.clone_from(&text.land);
                }
                (before, written)
            };
            let was = super::lines::fingerprint_of(&before, &written, tie);
            if was == old {
                let (now_spec, now_points) = spec_text(&spec, &moved_points);
                Some(super::lines::fingerprint_of(&now_points, &now_spec, tie))
            } else {
                Some(old)
            }
        }
        other => other,
    };
    Ok(Read {
        spec,
        points: moved_points,
        made_for,
        upgrade,
        retired_land,
        retired_junctions,
        moved_settings: moved,
    })
}

fn plain(spec: Spec, points: Vec<LinePoint>, made_for: Option<u32>) -> Read {
    Read {
        spec,
        points,
        made_for,
        upgrade: None,
        retired_land: false,
        retired_junctions: false,
        moved_settings: false,
    }
}

/// What a road line's stage was last made from, as the file writes it (`RoadMade`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadMadeText {
    pub points: Vec<LinePoint>,
    pub road: RoadText,
}

impl RoadMadeText {
    pub fn of(made: &super::lines::RoadMade) -> Self {
        let (spec, points) = spec_text(&Spec::Road(made.road), &made.points);
        let SpecText::Road(road) = spec else {
            unreachable!("a road's settings are written as a road's")
        };
        Self { points, road }
    }

    /// What it was made from (an older shape read as `read` reads a line's).
    pub fn into_made(self, label: &str) -> Result<super::lines::RoadMade, EditError> {
        let mut points = self.points;
        let legacy = self.road.legacy_section(label)?;
        let own = match points.first_mut() {
            Some(p) => p.section.take(),
            None => self.road.section,
        };
        let first = own.or(legacy).unwrap_or_default();
        self.road.move_line_wide(&mut points);
        Ok(super::lines::RoadMade {
            points,
            road: self.road.road(first),
        })
    }
}
#[cfg(test)]
mod tests {

    use super::super::lines::{Line, LineText, Spec};

    use super::super::road_line::Road;

    use super::*;

    const OLD_SIDE: &str = r#"
id = 2
kind = "road"
half_width = 4000
verge_width = 4000
split_every = 240000
main = false
gates = true
made_for = 2145014764
road = { kind = 4, texture = 68, switches = 0, second_kind = 0, second_texture = 0 }
verge = { kind = 4, texture = 80, switches = 0, second_kind = 0, second_texture = 0 }
ground = { kind = 4, texture = 87, switches = 0, second_kind = 0, second_texture = 0 }
[[points]]
x = 120000
z = 0
smooth = true
[points.section]
half_width = 3000
verge_width = 4000
ground_right = 32000
ground_left = 32000
road = { kind = 7, texture = 70, switches = 0, second_kind = 0, second_texture = 0 }
verge = { kind = 4, texture = 80, switches = 0, second_kind = 0, second_texture = 0 }
sidewalks = { sides = "none", kerb = 150, kerb_angle = 127, width = 2000, look = { kind = 0, texture = 0, switches = 0, second_kind = 0, second_texture = 0 } }
[[points]]
x = 125000
z = 60000
smooth = true
[[points]]
x = 130000
z = 120000
smooth = true
"#;

    fn read(text: &str, notes: &mut Vec<ReadNote>) -> Line {
        let text: LineText = toml::from_str(text).unwrap();
        text.into_line_noting(0..0, notes).unwrap()
    }

    fn road_of(line: &Line) -> Road {
        match line.spec {
            Spec::Road(r) => r,
            _ => panic!("not a road"),
        }
    }

    #[test]
    fn a_reach_is_written_only_when_set() {
        let text =
            |extra: &str| OLD_SIDE.replace("main = false", &format!("main = false\n{extra}"));
        let unset = read(&text("land_step = 2000"), &mut Vec::new());
        assert_eq!(road_of(&unset).land_reach, None);
        assert!(
            !toml::to_string(&LineText::of(&unset))
                .unwrap()
                .contains("land_reach")
        );
        let set = read(
            &text("land_step = 2000\nland_reach = 50000"),
            &mut Vec::new(),
        );
        assert_eq!(road_of(&set).land_reach, Some(50_000));
        assert!(
            toml::to_string(&LineText::of(&set))
                .unwrap()
                .contains("land_reach = 50000")
        );
    }
}
