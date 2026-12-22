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

impl ReadNote {
    /// What the editor tells of it.
    pub fn text(&self) -> String {
        self.upgrade.note(&self.line)
    }

    /// Whether reading it let go of something that differed (else it reads as it was).
    pub fn let_go(&self) -> bool {
        matches!(self.upgrade, Upgrade::LooksKept { pictures, widths } if pictures || widths)
    }

    /// Whether it tells of a line written in the older shape (else of a retired key).
    pub fn older_shape(&self) -> bool {
        !matches!(
            self.upgrade,
            Upgrade::LandKey | Upgrade::JunctionKeys | Upgrade::PointEase | Upgrade::SettingsMoved
        )
    }

    /// Whether it tells of the settings moved from the line to its sections and ends.
    pub fn settings_moved(&self) -> bool {
        self.upgrade == Upgrade::SettingsMoved
    }
}

impl Upgrade {
    /// What the editor tells of a line `label` read so.
    pub fn note(self, label: &str) -> String {
        match self {
            Upgrade::LandKey => format!(
                "{label} has the retired key `land`: it is passed over (every stage's land is one surface with its roads) and the next save writes the line without it"
            ),
            Upgrade::JunctionKeys => format!(
                "{label} has a retired key of the junctions' builders (`junctions` or `corner_fill`): it is passed over (every junction is laid as a middle the roads end at) and the next save writes the line without it; Apply builds the stage's junctions so"
            ),
            Upgrade::PointEase => format!(
                "{label} has the retired key `ease` in a point's land settings: it is passed over (land that follows the road keeps the road's height out to its Land width, with no ease to the flat ground) and the next save writes the point without it"
            ),
            Upgrade::SettingsMoved => format!(
                "{label} has the picture blend, the kerb radius or the junction blend on the line itself: they are each section's and each end's now (read as the same on every one, so the road is built the same) and the next save writes the line so"
            ),
            Upgrade::LooksMoved => format!(
                "{label} was saved before every road line had a first section: its looks are the section at point 1 now (the road is built the same)"
            ),
            Upgrade::LooksKept { pictures, widths } => {
                let differed = match (pictures, widths) {
                    (true, true) => {
                        "; the line's own road or verge picture and widths, which differed from the section's, are let go (they laid no face; the gates and a junction's marks, which went by the line's widths, go by the section's now)"
                    }
                    (true, false) => {
                        "; the line's own road or verge picture, which differed from the section's and laid no face, is let go"
                    }
                    (false, true) => {
                        "; the line's own widths, which differed from the section's, are let go (the gates and a junction's marks, which went by them, go by the section's now)"
                    }
                    (false, false) => "",
                };
                format!(
                    "{label} was saved before every road line had a first section: the section at point 1, which the road was made with, is its first section{differed}"
                )
            }
        }
    }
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
    use super::super::land_ease::{LandFrom, SetLand, SideLand};
    use super::super::lines::{Line, LinePoint, LineText, Spec};
    use super::super::look::Look;
    use super::super::road_line::{self, Road};
    use super::super::road_sections::{RoadSection, Sides};
    use super::*;

    /// A main road and a secondary road as the editor wrote them before every road line had a
    /// first section (taken from that editor's file, with the check numbers it gave them): the
    /// main road's looks on the line and a town section at point 3; the secondary road's looks on
    /// the line and, at its first point, a section of its own with another road and width.
    const OLD_MAIN: &str = r#"
id = 1
kind = "road"
half_width = 4000
verge_width = 4000
split_every = 240000
gates = true
made_for = 974919494
road = { kind = 4, texture = 68, switches = 0, second_kind = 0, second_texture = 0 }
verge = { kind = 4, texture = 80, switches = 0, second_kind = 0, second_texture = 0 }
ground = { kind = 4, texture = 87, switches = 0, second_kind = 0, second_texture = 0 }
[[points]]
x = 0
z = 0
smooth = true
[[points]]
x = 60000
z = 10000
smooth = true
[[points]]
x = 120000
z = 0
smooth = true
[points.section]
half_width = 5000
verge_width = 4000
ground_right = 32000
ground_left = 32000
road = { kind = 4, texture = 69, switches = 0, second_kind = 0, second_texture = 0 }
verge = { kind = 4, texture = 80, switches = 0, second_kind = 0, second_texture = 0 }
sidewalks = { sides = "both", kerb = 150, kerb_angle = 127, width = 2000, look = { kind = 4, texture = 96, switches = 0, second_kind = 0, second_texture = 0 } }
[[points]]
x = 180000
z = -10000
smooth = true
[[points]]
x = 240000
z = 0
smooth = true
[[points]]
x = 300000
z = 20000
smooth = true
"#;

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

    /// The check number (FNV-1a, 64 bits) and size of the course and map those two lines build
    /// (their junction as a middle the roads end at; taken again when the junctions' arms came to
    /// follow their roads, when the land that follows a road came to hold the road's height out to
    /// its width, laid there, and when a junction's middle came to take the picture most of its arms
    /// have: the three pictures there tie, and the main road's wider arm, its town section, gives it;
    /// and when the junctions' badly shaped faces came to be laid again evenly shaped).
    const OLD_COURSE: (u64, usize) = (0x07f6_2d62_b864_2589, 86812);

    fn look(kind: u8, texture: u16) -> Look {
        Look {
            kind,
            texture,
            ..Look::default()
        }
    }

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

    fn course_of(lines: &[&Line]) -> (u64, usize) {
        let roads: Vec<(&Line, Road)> = lines.iter().map(|l| (*l, road_of(l))).collect();
        let built = road_line::build_stage(&roads).unwrap();
        let file = built.image.pack();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in file.iter().chain(built.map.iter()) {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        (h, file.len())
    }

    fn straight(n: i32) -> Line {
        let mut line = Line::new(
            1,
            Spec::Road(Road {
                first: RoadSection {
                    road: look(4, 1),
                    verge: look(4, 2),
                    ..RoadSection::default()
                },
                ground: look(4, 3),
                ..Road::default()
            }),
        );
        line.points = (0..n).map(|k| LinePoint::new(k * 50_000, 0)).collect();
        line
    }

    #[test]
    fn an_old_file_reads_as_first_sections_builds_the_same_course_and_stays_built() {
        let mut notes = Vec::new();
        let main = read(OLD_MAIN, &mut notes);
        let side = read(OLD_SIDE, &mut notes);
        // The main road's looks on the line are its first section; the town section stays at
        // point 3, and the first point holds none of its own.
        let first = road_of(&main).first;
        assert_eq!((first.road, first.verge), (look(4, 68), look(4, 80)));
        assert_eq!((first.half_width, first.verge_width), (4000, 4000));
        assert_eq!(first.sidewalks.sides, Sides::None);
        assert!(main.points[0].section.is_none());
        assert_eq!(main.points[2].section.map(|s| s.half_width), Some(5000));
        // The secondary road's own section at its first point is its first section.
        let first = road_of(&side).first;
        assert_eq!((first.road, first.half_width), (look(7, 70), 3000));
        assert!(side.points[0].section.is_none());
        assert_eq!(course_of(&[&main, &side]), OLD_COURSE);
        // Both were built in the old shape and are in the new: nothing to apply again.
        assert!(main.is_built() && side.is_built());
        assert_eq!(
            notes,
            [
                ReadNote {
                    line: "Road line 1".to_owned(),
                    upgrade: Upgrade::LooksMoved,
                },
                ReadNote {
                    line: "Secondary road line 2".to_owned(),
                    upgrade: Upgrade::LooksKept {
                        pictures: true,
                        widths: true,
                    },
                },
            ]
        );
        assert!(!notes[0].let_go() && notes[1].let_go());
    }

    /// `line` as a file of the shape that had the picture blend, the kerb radius and the junction
    /// blend on the line would have it (`extra` is more of the line's own keys).
    fn with_line_wide_keys(line: &Line, extra: &str) -> String {
        let text = toml::to_string(&LineText::of(line)).unwrap();
        // (Keys of the line go before its tables.)
        text.replacen(
            "kind = \"road\"\n",
            &format!(
                "kind = \"road\"\n{extra}\nblend = {{ on = true, length = 3000 }}\nkerb_radius = 7000\nblend_length = 12000\n"
            ),
            1,
        )
    }

    #[test]
    fn the_line_wide_blend_kerb_radius_and_junction_blend_are_read_as_every_sections_and_both_ends()
    {
        let mut line = straight(5);
        let section = RoadSection {
            road: look(4, 9),
            ..RoadSection::default()
        };
        line.points[2].section = Some(section);
        line.points[4].section = Some(section);
        let Spec::Road(mut road) = line.spec else {
            unreachable!()
        };
        road.main = false;
        line.spec = Spec::Road(road);
        let old = with_line_wide_keys(&line, "");
        // (The keys are not toml's own order of a table: they sit in the file's line table.)
        assert!(old.contains("kerb_radius = 7000"), "{old}");
        let mut notes = Vec::new();
        let moved = read(&old, &mut notes);
        let blend = PictureBlend {
            on: true,
            length: 3000,
        };
        // Every section after the first has the blend; the first has nothing before it.
        assert_eq!(road_of(&moved).first.blend, PictureBlend::default());
        for k in [2, 4] {
            assert_eq!(moved.points[k].section.map(|s| s.blend), Some(blend), "{k}");
        }
        // Both ends have the kerb radius (a secondary road's) and the junction blend; no other point.
        for (k, p) in moved.points.iter().enumerate() {
            let end = k == 0 || k == 4;
            assert_eq!(p.corner, end.then_some(7000), "{k}");
            assert_eq!(p.junction_blend, end.then_some(12_000), "{k}");
        }
        assert_eq!(
            notes,
            [ReadNote {
                line: "Secondary road line 1".to_owned(),
                upgrade: Upgrade::SettingsMoved,
            }]
        );
        assert!(notes[0].settings_moved() && !notes[0].older_shape());
        // Written again, the line has none of the three keys of the line, and reads back as it is.
        let text = toml::to_string(&LineText::of(&moved)).unwrap();
        let table: toml::Table = text.parse().unwrap();
        for key in ["blend", "kerb_radius", "blend_length"] {
            assert!(!table.contains_key(key), "{key} on the line: {text}");
        }
        assert!(text.contains("junction_blend = 12000"), "{text}");
        let mut again = Vec::new();
        assert_eq!(read(&text, &mut again), moved);
        assert!(again.is_empty(), "{again:?}");
    }

    #[test]
    fn a_main_roads_line_wide_kerb_radius_sets_no_point_and_defaults_set_nothing() {
        let main = straight(3);
        let old = with_line_wide_keys(&main, "");
        let moved = read(&old, &mut Vec::new());
        assert!(moved.points.iter().all(|p| p.corner.is_none()));
        assert_eq!(moved.points[0].junction_blend, Some(12_000));
        assert_eq!(moved.points[2].junction_blend, Some(12_000));
        // The defaults of the old shape (not written then) leave the ends as they are.
        let plain = read_defaults(&main);
        assert!(
            plain
                .points
                .iter()
                .all(|p| p.corner.is_none() && p.junction_blend.is_none())
        );
    }

    fn read_defaults(line: &Line) -> Line {
        let text = toml::to_string(&LineText::of(line)).unwrap();
        let old = text.replacen(
            "kind = \"road\"\n",
            "kind = \"road\"\nkerb_radius = 3000\nblend_length = 8000\n",
            1,
        );
        read(&old, &mut Vec::new())
    }

    #[test]
    fn an_end_keeps_its_own_values_over_the_line_wide_ones() {
        let mut line = straight(3);
        line.points[0].junction_blend = Some(5000);
        let old = with_line_wide_keys(&line, "");
        let moved = read(&old, &mut Vec::new());
        assert_eq!(moved.points[0].junction_blend, Some(5000));
        assert_eq!(moved.points[2].junction_blend, Some(12_000));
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

    #[test]
    fn a_roads_retired_land_key_is_passed_over_told_and_not_written_and_any_other_is_refused() {
        let with_key =
            |text: &str, key: &str| text.replace("main = false", &format!("main = false\n{key}"));
        let old = with_key(OLD_SIDE, "land = \"eased\"");
        assert_ne!(old, OLD_SIDE);
        let (mut notes, mut plain_notes) = (Vec::new(), Vec::new());
        let (line, plain) = (read(&old, &mut notes), read(OLD_SIDE, &mut plain_notes));
        // The line reads as it does without the key, which is told once and not written again.
        assert_eq!((&line.spec, &line.points), (&plain.spec, &plain.points));
        let told: Vec<&ReadNote> = notes.iter().filter(|n| !n.older_shape()).collect();
        assert_eq!(told.len(), 1, "{notes:?}");
        assert!(
            told[0].text().contains("retired key `land`"),
            "{}",
            told[0].text()
        );
        assert!(plain_notes.iter().all(ReadNote::older_shape));
        let written = toml::to_string(&LineText::of(&line)).unwrap();
        assert!(!written.contains("land ="), "{written}");
        // Any other key that is not listed is refused.
        let why = toml::from_str::<LineText>(&with_key(OLD_SIDE, "lanes = 2"))
            .unwrap_err()
            .to_string();
        assert!(why.contains("unknown field `lanes`"), "{why}");
    }

    #[test]
    fn a_points_retired_ease_is_passed_over_told_once_and_not_written() {
        // A file saved when a point's land had an ease distance still reads: the key is passed
        // over, told once for its line, and the next save writes the point without it.
        let plain = include_str!("testdata/owner_track_1214_lines.toml");
        let second = plain.match_indices("[[line.points]]").nth(1).unwrap().0;
        let old = format!(
            "{}[line.points.land]\nease = 30000\noffset = -500\n\n{}",
            &plain[..second],
            &plain[second..]
        );
        let list = crate::stage_edit::edits::EditList::parse(&old).unwrap();
        let told: Vec<&ReadNote> = list
            .read_notes
            .iter()
            .filter(|n| n.upgrade == Upgrade::PointEase)
            .collect();
        assert_eq!(told.len(), 1, "{:?}", list.read_notes);
        assert!(told[0].text().contains("retired key `ease`"));
        let land = list.lines[0].points[0].land.unwrap();
        assert_eq!(land.offset, -500);
        let written = toml::to_string(&LineText::of(&list.lines[0])).unwrap();
        assert!(written.contains("offset = -500"), "{written}");
        assert!(!written.contains("[line.points.land]\nease"), "{written}");
        assert!(
            !written
                .lines()
                .skip_while(|l| !l.contains("points.land"))
                .take(3)
                .any(|l| l.starts_with("ease")),
            "{written}"
        );
        let plain_list = crate::stage_edit::edits::EditList::parse(plain).unwrap();
        assert!(
            !plain_list
                .read_notes
                .iter()
                .any(|n| n.upgrade == Upgrade::PointEase)
        );
        // Any other key in a point's land is refused.
        let other = old.replace("ease = 30000", "lean = 3");
        assert!(crate::stage_edit::edits::EditList::parse(&other).is_err());
    }

    #[test]
    fn the_retired_keys_of_the_junctions_builders_are_passed_over_told_and_not_written() {
        let with_key =
            |text: &str, key: &str| text.replace("main = false", &format!("main = false\n{key}"));
        for key in [
            "junctions = \"patch\"",
            "junctions = \"hubs\"",
            "corner_fill = \"arc\"",
            "junctions = \"patch\"\ncorner_fill = \"mirrored\"",
        ] {
            let old = with_key(OLD_SIDE, key);
            assert_ne!(old, OLD_SIDE);
            let (mut notes, mut plain_notes) = (Vec::new(), Vec::new());
            let (line, plain) = (read(&old, &mut notes), read(OLD_SIDE, &mut plain_notes));
            assert_eq!((&line.spec, &line.points), (&plain.spec, &plain.points));
            let told: Vec<&ReadNote> = notes.iter().filter(|n| !n.older_shape()).collect();
            assert_eq!(told.len(), 1, "{key}: {notes:?}");
            assert!(
                told[0]
                    .text()
                    .contains("retired key of the junctions' builders"),
                "{}",
                told[0].text()
            );
            let written = toml::to_string(&LineText::of(&line)).unwrap();
            assert!(
                !written.contains("junctions") && !written.contains("corner_fill"),
                "{written}"
            );
        }
    }

    #[test]
    fn a_line_built_with_the_land_that_followed_its_roads_stays_built() {
        // A built line as the file had it while the road's land had a key: the key in its place,
        // the check number taken with it.
        let mut notes = Vec::new();
        let line = read(OLD_MAIN, &mut notes);
        assert!(line.is_built());
        let saved_with = |land: &str| {
            let (mut spec, points) = spec_text(&line.spec, &line.points);
            if let SpecText::Road(road) = &mut spec {
                road.land = Some(land.to_owned());
            }
            let made_for = super::super::lines::fingerprint_of(&points, &spec, &line.tie);
            let mut text = LineText::of(&line);
            text.spec = spec;
            text.made_for = Some(made_for);
            toml::to_string(&text).unwrap()
        };
        let eased = saved_with("eased");
        assert!(eased.contains("land = \"eased\""), "{eased}");
        let back = read(&eased, &mut notes);
        assert!(back.is_built());
        assert_eq!(back, line);
        // The banked ground is laid no more: such a line is to be applied again.
        let banked = read(&saved_with("banked"), &mut notes);
        assert!(!banked.is_built());
        assert_eq!(banked.points, line.points);
    }

    #[test]
    fn a_sections_land_is_written_and_read_back() {
        let mut notes = Vec::new();
        // A section's land, each side its own, is written with the section and read back; a side
        // that follows the road with the default land width has no key.
        let mut line = read(OLD_MAIN, &mut notes);
        let mut section = line.points[2].section.unwrap();
        section.set_land(
            1,
            SideLand::Set(SetLand::new(-6000, LandFrom::Stage, 20_000)),
        );
        section.set_land(0, SideLand::default());
        line.points[2].section = Some(section);
        let text = toml::to_string(&LineText::of(&line)).unwrap();
        assert!(
            text.contains(
                "land_left = { height = -6000, from = \"stage\", ease = 20000, width = 48000 }"
            ) || text.contains("[points.section.land_left]"),
            "{text}"
        );
        assert!(!text.contains("land_right"), "{text}");
        assert_eq!(read(&text, &mut notes), line);
        // A side written before the land's width was kept has the default width, or its slope
        // width where that is wider.
        let with_land = |ease: i64| {
            let mut table: toml::Table = text.parse().unwrap();
            let point = &mut table["points"].as_array_mut().unwrap()[2];
            let land = point["section"]["land_left"].as_table_mut().unwrap();
            assert_eq!(land.remove("width"), Some(toml::Value::Integer(48_000)));
            land.insert("ease".into(), toml::Value::Integer(ease));
            toml::to_string(&table).unwrap()
        };
        assert_eq!(read(&with_land(20_000), &mut notes), line);
        let read_steep = read(&with_land(60_000), &mut notes);
        let land = read_steep.points[2].section.unwrap().land(1).set().unwrap();
        assert_eq!((land.ease, land.width), (60_000, 60_000));
        // A land width short of the slope width is refused.
        assert!(
            SetLand {
                width: 10_000,
                ..land
            }
            .problem()
            .is_some()
        );
        // A side that follows the road with a land width of its own has the width alone.
        section.set_land(0, SideLand::Follows { width: 30_000 });
        line.points[2].section = Some(section);
        let text = toml::to_string(&LineText::of(&line)).unwrap();
        assert!(
            text.contains("land_right = { width = 30000 }")
                || text.contains("[points.section.land_right]"),
            "{text}"
        );
        assert_eq!(read(&text, &mut notes), line);
        // A side with half of a set height's keys, or a follower's with a `from`, is refused.
        for (key, value) in [("height", 6000), ("ease", 12_000)] {
            let mut table: toml::Table = text.parse().unwrap();
            let point = &mut table["points"].as_array_mut().unwrap()[2];
            let land = point["section"]["land_right"].as_table_mut().unwrap();
            land.insert(key.into(), toml::Value::Integer(value));
            let bad = toml::to_string(&table).unwrap();
            assert!(toml::from_str::<LineText>(&bad).is_err(), "{key}");
        }
        let mut table: toml::Table = text.parse().unwrap();
        let point = &mut table["points"].as_array_mut().unwrap()[2];
        let land = point["section"]["land_right"].as_table_mut().unwrap();
        land.insert("from".into(), toml::Value::String("stage".into()));
        assert!(toml::from_str::<LineText>(&toml::to_string(&table).unwrap()).is_err());
    }

    #[test]
    fn an_old_file_is_written_in_the_new_shape_and_reads_back_with_nothing_to_tell() {
        let mut notes = Vec::new();
        let main = read(OLD_MAIN, &mut notes);
        let text = toml::to_string(&LineText::of(&main)).unwrap();
        let table: toml::Table = text.parse().unwrap();
        for key in [
            "road",
            "verge",
            "half_width",
            "verge_width",
            "turns",
            "fades",
        ] {
            assert!(!table.contains_key(key), "{key} on the line: {text}");
        }
        assert!(table.contains_key("ground"), "{text}");
        let first = &table["points"].as_array().unwrap()[0];
        assert!(first.get("section").is_some(), "{text}");
        let mut again = Vec::new();
        let back = read(&text, &mut again);
        assert_eq!(back, main);
        assert!(again.is_empty(), "{again:?}");
        assert!(back.is_built());
        assert_eq!(course_of(&[&back, &read(OLD_SIDE, &mut notes)]), OLD_COURSE);
    }

    #[test]
    fn an_old_line_that_was_not_built_still_is_not() {
        let changed = OLD_MAIN.replace("made_for = 974919494", "made_for = 1");
        let line = read(&changed, &mut Vec::new());
        assert_eq!(line.made_for, Some(1));
        assert!(!line.is_built());
    }

    #[test]
    fn some_of_the_old_looks_without_the_others_are_refused() {
        let partial = OLD_MAIN.replace("half_width = 4000\n", "");
        let text: LineText = toml::from_str(&partial).unwrap();
        let why = text.into_line(0..0).unwrap_err().0;
        assert!(
            why.contains("road, verge, half_width and verge_width"),
            "{why}"
        );
    }

    #[test]
    fn every_road_line_has_a_first_section_at_its_first_point() {
        let mut line = straight(4);
        let first = road_of(&line).first;
        assert_eq!(line.section_from(0), Some(first));
        assert_eq!(line.section_from(1), None);
        assert_eq!(line.section_at(3), Some(first));
        // A section at point 3 holds from there; the first point's is the road's first.
        let town = RoadSection {
            half_width: 6000,
            ..first
        };
        line.points[2].section = Some(town);
        assert_eq!(line.section_at(1), Some(first));
        assert_eq!(line.section_at(3), Some(town));
        if let Some(s) = line.section_from_mut(0) {
            s.verge_width = 2000;
        }
        assert_eq!(road_of(&line).first.verge_width, 2000);
        // A section left at the first point is the road's first.
        line.points[0].section = Some(town);
        line.settle_first_section();
        assert_eq!(road_of(&line).first, town);
        assert!(line.points[0].section.is_none());
        // A wall has no sections.
        let wall = Line::new(2, Spec::Wall(super::super::lines::Wall::default()));
        assert_eq!(wall.section_from(0), None);
        assert_eq!(wall.section_at(0), None);
    }

    #[test]
    fn taking_the_first_point_away_keeps_a_first_section() {
        use super::super::line_tool;
        use std::collections::BTreeSet;
        let mut line = straight(4);
        let first = road_of(&line).first;
        let town = RoadSection {
            half_width: 6000,
            ..first
        };
        line.points[1].section = Some(town);
        line_tool::remove_points(&mut line, &mut BTreeSet::from([0]));
        assert_eq!(road_of(&line).first, town);
        assert!(line.points.iter().all(|p| p.section.is_none()));
        // With no section at the new first point the road keeps its first section.
        let mut plain = straight(4);
        line_tool::remove_points(&mut plain, &mut BTreeSet::from([0]));
        assert_eq!(road_of(&plain).first, first);
    }

    #[test]
    fn a_road_line_with_no_points_keeps_its_first_section_in_the_file() {
        let mut line = straight(0);
        if let Spec::Road(r) = &mut line.spec {
            r.split_every = 300_000;
        }
        assert!(line.problem().is_some_and(|why| why.contains("needs 2")));
        let text = toml::to_string(&LineText::of(&line)).unwrap();
        let mut notes = Vec::new();
        let back = read(&text, &mut notes);
        assert!(notes.is_empty());
        assert!(back.points.is_empty());
        assert_eq!(back, line);
        assert!(text.contains("[section"), "{text}");
        // A first point given back holds it again.
        let mut again = back.clone();
        again.points.push(LinePoint::new(0, 0));
        let text = toml::to_string(&LineText::of(&again)).unwrap();
        assert!(!text.contains("\n[section"), "{text}");
        assert_eq!(read(&text, &mut notes), again);
        // Both a section of the line's own and points are refused.
        let mut both = LineText::of(&again);
        if let SpecText::Road(r) = &mut both.spec {
            r.section = Some(RoadSection::default());
        }
        let why = both.into_line(0..0).unwrap_err().0;
        assert!(why.contains("first point holds"), "{why}");
    }
}
