//! A texture picked for a named place: a "Pick..." button in a panel arms the texture browser, the
//! next click on a texture there is given to that button (which puts it where it belongs), and
//! Escape gives the picking up. No chosen-texture state has to be carried between the browser and
//! the button.

/// The one place a "Pick..." button puts its texture. Every button has its own, so two buttons that
/// read alike (a line's verge and a section's verge) can never be mistaken for each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickTarget {
    LineRoad,
    LineVerge,
    LineGround,
    SectionRoad,
    SectionVerge,
    SectionSidewalk,
    SectionKerb,
    LineRoadOver,
    LineVergeOver,
    LineGroundOver,
    SectionRoadOver,
    SectionVergeOver,
    SectionSidewalkOver,
    SectionSidewalkLeft,
    SectionKerbLeft,
    SectionSidewalkOverLeft,
    FenceSides,
    FenceTop,
    FordWater,
    StreamWater,
    StreamBed,
    StreamBanks,
    BridgeArch,
    BridgeStone,
    WallLayer,
}

impl PickTarget {
    /// The target of a button by its kebab-case name (the remote's way of pressing one).
    #[cfg(feature = "remote")]
    pub fn by_name(name: &str) -> Option<Self> {
        Some(match name {
            "line-road" => Self::LineRoad,
            "line-verge" => Self::LineVerge,
            "line-ground" => Self::LineGround,
            "section-road" => Self::SectionRoad,
            "section-verge" => Self::SectionVerge,
            "section-sidewalk" => Self::SectionSidewalk,
            "section-kerb" => Self::SectionKerb,
            "line-road-over" => Self::LineRoadOver,
            "line-verge-over" => Self::LineVergeOver,
            "line-ground-over" => Self::LineGroundOver,
            "section-road-over" => Self::SectionRoadOver,
            "section-verge-over" => Self::SectionVergeOver,
            "section-sidewalk-over" => Self::SectionSidewalkOver,
            "section-sidewalk-left" => Self::SectionSidewalkLeft,
            "section-kerb-left" => Self::SectionKerbLeft,
            "section-sidewalk-over-left" => Self::SectionSidewalkOverLeft,
            "fence-sides" => Self::FenceSides,
            "fence-top" => Self::FenceTop,
            "ford-water" => Self::FordWater,
            "stream-water" => Self::StreamWater,
            "stream-bed" => Self::StreamBed,
            "stream-banks" => Self::StreamBanks,
            "bridge-arch" => Self::BridgeArch,
            "bridge-stone" => Self::BridgeStone,
            "wall-layer" => Self::WallLayer,
            _ => return None,
        })
    }

    /// What the browser says it is picking for.
    pub fn label(self) -> &'static str {
        match self {
            Self::LineRoad => "the line's road",
            Self::LineVerge => "the line's verge",
            Self::LineGround => "the line's ground",
            Self::SectionRoad => "the section's road",
            Self::SectionVerge => "the section's verge",
            Self::SectionSidewalk => "the section's sidewalk top",
            Self::SectionKerb => "the section's kerb",
            Self::LineRoadOver => "the line's picture over the road",
            Self::LineVergeOver => "the line's picture over the verge",
            Self::LineGroundOver => "the line's picture over the ground",
            Self::SectionRoadOver => "the section's picture over the road",
            Self::SectionVergeOver => "the section's picture over the verge",
            Self::SectionSidewalkOver => "the section's picture over the sidewalk top",
            Self::SectionSidewalkLeft => "the section's left sidewalk top",
            Self::SectionKerbLeft => "the section's left kerb",
            Self::SectionSidewalkOverLeft => "the section's picture over the left sidewalk top",
            Self::FenceSides => "the wall's sides",
            Self::FenceTop => "the wall's top",
            Self::FordWater => "the ford's water",
            Self::StreamWater => "the stream's water",
            Self::StreamBed => "the stream's bed",
            Self::StreamBanks => "the stream's banks",
            Self::BridgeArch => "the bridge's arch",
            Self::BridgeStone => "the bridge's stone",
            Self::WallLayer => "a new wall layer",
        }
    }
}

/// Which button is picking, and the texture it was given.
#[derive(Debug, Default)]
pub struct TexturePick {
    /// The button waiting for a texture.
    armed: Option<PickTarget>,
    /// The texture a click gave and the button it is for, until that button takes it.
    given: Option<(PickTarget, u16)>,
}

impl TexturePick {
    /// The button `target` starts picking (or stops, when it was picking already).
    pub fn toggle(&mut self, target: PickTarget) {
        if self.armed == Some(target) {
            self.armed = None;
        } else {
            self.armed = Some(target);
        }
        self.given = None;
    }

    /// The target of the button that is picking.
    pub fn armed(&self) -> Option<PickTarget> {
        self.armed
    }

    /// Picking is given up; true when it was on.
    pub fn disarm(&mut self) -> bool {
        self.given = None;
        self.armed.take().is_some()
    }

    /// A texture clicked in the browser: given to the button that is picking, which stops picking.
    /// False when no button was picking (the click goes where it goes otherwise).
    pub fn give(&mut self, texture: u16) -> bool {
        match self.armed.take() {
            Some(target) => {
                self.given = Some((target, texture));
                true
            }
            None => false,
        }
    }

    /// The texture given to the button `target`, once.
    pub fn take(&mut self, target: PickTarget) -> Option<u16> {
        match &self.given {
            Some((to, _)) if *to == target => self.given.take().map(|(_, texture)| texture),
            _ => None,
        }
    }

    /// A texture nobody took is dropped (the button was not drawn).
    pub fn forget_given(&mut self) {
        self.given = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_goes_to_the_button_that_is_picking_once() {
        let mut pick = TexturePick::default();
        assert!(!pick.give(5));
        pick.toggle(PickTarget::SectionVerge);
        assert_eq!(pick.armed(), Some(PickTarget::SectionVerge));
        assert!(pick.give(7));
        assert_eq!(pick.armed(), None);
        assert_eq!(pick.take(PickTarget::LineRoad), None);
        assert_eq!(pick.take(PickTarget::SectionVerge), Some(7));
        assert_eq!(pick.take(PickTarget::SectionVerge), None);
    }

    #[test]
    fn a_line_verge_and_a_section_verge_do_not_share_a_click() {
        let mut pick = TexturePick::default();
        pick.toggle(PickTarget::SectionVerge);
        assert!(pick.give(9));
        assert_eq!(pick.take(PickTarget::LineVerge), None);
        assert_eq!(pick.take(PickTarget::SectionVerge), Some(9));
    }

    #[test]
    fn toggling_twice_and_disarming_give_the_picking_up() {
        let mut pick = TexturePick::default();
        pick.toggle(PickTarget::FenceTop);
        pick.toggle(PickTarget::FenceTop);
        assert_eq!(pick.armed(), None);
        pick.toggle(PickTarget::FenceTop);
        pick.toggle(PickTarget::FenceSides);
        assert_eq!(pick.armed(), Some(PickTarget::FenceSides));
        assert!(pick.disarm());
        assert!(!pick.disarm());
    }
}
