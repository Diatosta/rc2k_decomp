//! Choosing the graphics card the GPU renderer runs on.
//!
//! The system lists its cards (`GpuInfo`, in the order the driver loader gives them). The player's
//! choice is kept as a card's identity (`GpuInfo::id`, "vendor:device" in hex). SDL's GPU API has
//! no card index: its Vulkan driver ranks the cards by kind (and, for the high-performance
//! preference, by memory) and takes the best, so a card is made the one it takes by the
//! preference it is given (`selection_for`), and for a card neither preference reaches, by
//! showing the driver only that card.

/// What kind of card it is (Vulkan's own numbering).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuKind {
    Other,
    Integrated,
    Discrete,
    Virtual,
    Cpu,
}

impl GpuKind {
    /// The kind of Vulkan's `VkPhysicalDeviceType` number; anything unknown is `Other`.
    pub fn of_vulkan(number: u32) -> GpuKind {
        match number {
            1 => GpuKind::Integrated,
            2 => GpuKind::Discrete,
            3 => GpuKind::Virtual,
            4 => GpuKind::Cpu,
            _ => GpuKind::Other,
        }
    }

    /// How highly SDL's Vulkan driver ranks the kind: the high-performance preference's order.
    fn priority(self, low_power: bool) -> u64 {
        match (self, low_power) {
            (GpuKind::Other, _) => 0,
            (GpuKind::Integrated, false) => 3,
            (GpuKind::Integrated, true) => 4,
            (GpuKind::Discrete, false) => 4,
            (GpuKind::Discrete, true) => 3,
            (GpuKind::Virtual, _) => 2,
            (GpuKind::Cpu, _) => 1,
        }
    }
}

/// One card the system lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuInfo {
    /// The name the driver gives it.
    pub name: String,
    pub kind: GpuKind,
    /// The PCI vendor and device numbers (0 where the system gives none).
    pub vendor: u32,
    pub device: u32,
    /// The memory on the card itself, in megabytes.
    pub memory_mb: u64,
}

impl GpuInfo {
    /// The card's identity as the settings file keeps it: "vendor:device" in four hex digits
    /// each (lower case).
    pub fn id(&self) -> String {
        format!("{:04x}:{:04x}", self.vendor, self.device)
    }
}

/// The cards offered to the player of the ones the system lists: its software (CPU) devices left
/// out, for the game has its own software renderer, and such a device never outranks a real card
/// in the driver's pick.
pub fn offered(cards: Vec<GpuInfo>) -> Vec<GpuInfo> {
    cards
        .into_iter()
        .filter(|card| card.kind != GpuKind::Cpu)
        .collect()
}

/// The weight SDL's ranking gives a kind, per card the ranking has seen.
const KIND_WEIGHT: u64 = 1_000_000;

/// The card SDL's Vulkan driver takes from `cards` for a preference: the highest-ranked kind;
/// among cards of one kind, for the high-performance preference the first listed that has
/// memory (the driver's rank then includes the memory, which outranks a later card of the same
/// kind), else the last listed. `None` for no cards.
pub fn driver_pick(cards: &[GpuInfo], low_power: bool) -> Option<usize> {
    let mut best = None;
    let mut highest = 0;
    for (n, card) in cards.iter().enumerate() {
        let weight = card.kind.priority(low_power) * KIND_WEIGHT;
        if highest > weight {
            continue;
        }
        highest = weight;
        if !low_power {
            highest += card.memory_mb;
        }
        best = Some(n);
    }
    best
}

/// What the device is made with to get a card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// The driver's low-power preference (the integrated card over a discrete one).
    pub prefer_low_power: bool,
    /// Only the card with this vendor and device numbers is shown to the driver.
    pub only: Option<(u32, u32)>,
}

/// How to get card `wanted` of `cards`: nothing when the driver takes it already, the low-power
/// preference when that makes it the driver's pick, else only that card shown. `None` when
/// there is no such card.
pub fn selection_for(cards: &[GpuInfo], wanted: usize) -> Option<Selection> {
    let card = cards.get(wanted)?;
    if driver_pick(cards, false) == Some(wanted) {
        return Some(Selection::default());
    }
    if driver_pick(cards, true) == Some(wanted) {
        return Some(Selection {
            prefer_low_power: true,
            only: None,
        });
    }
    Some(Selection {
        prefer_low_power: false,
        only: Some((card.vendor, card.device)),
    })
}

/// The place in `cards` of the card the identity `id` names (the first, if two have it).
pub fn find(cards: &[GpuInfo], id: &str) -> Option<usize> {
    cards.iter().position(|card| card.id() == id)
}

/// The card the page shows: the one chosen (when the system still has it), else the one that
/// runs (`running`, its name), else the one the driver takes by default.
pub fn shown(cards: &[GpuInfo], chosen: Option<&str>, running: Option<&str>) -> Option<usize> {
    chosen
        .and_then(|id| find(cards, id))
        .or_else(|| running.and_then(|name| cards.iter().position(|card| card.name == name)))
        .or_else(|| driver_pick(cards, false))
}

/// The card one choice on (`up`) or back from `from`, round the list; `from` when there is
/// at most one card.
pub fn step(count: usize, from: usize, up: bool) -> usize {
    if count < 2 {
        return from;
    }
    if up {
        (from + 1) % count
    } else {
        (from + count - 1) % count
    }
}

/// The name as the page shows it in `most` characters: brand marks and a trailing driver note in
/// brackets left out, then shortened with ".." when still longer.
pub fn short_name(name: &str, most: usize) -> String {
    let mut text = name.to_owned();
    for mark in ["(R)", "(TM)", "(r)", "(tm)"] {
        text = text.replace(mark, "");
    }
    // A note in brackets ("(RADV GFX1201)") is the driver's.
    while let (Some(open), Some(close)) = (text.find('('), text.rfind(')')) {
        if open > close {
            break;
        }
        text.replace_range(open..=close, "");
    }
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for brand in ["NVIDIA ", "AMD "] {
        if let Some(rest) = text.strip_prefix(brand)
            && !rest.is_empty()
        {
            text = rest.to_owned();
        }
    }
    if text.chars().count() > most {
        let keep = most.saturating_sub(2);
        text = text
            .chars()
            .take(keep)
            .collect::<String>()
            .trim_end()
            .to_owned();
        text.push_str("..");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, kind: GpuKind, vendor: u32, device: u32, memory_mb: u64) -> GpuInfo {
        GpuInfo {
            name: name.into(),
            kind,
            vendor,
            device,
            memory_mb,
        }
    }

    fn laptop() -> Vec<GpuInfo> {
        vec![
            card("Intel UHD", GpuKind::Integrated, 0x8086, 0x9a60, 128),
            card("GeForce RTX", GpuKind::Discrete, 0x10de, 0x2520, 6144),
        ]
    }

    #[test]
    fn the_driver_takes_the_discrete_card_unless_low_power_is_preferred() {
        assert_eq!(driver_pick(&laptop(), false), Some(1));
        assert_eq!(driver_pick(&laptop(), true), Some(0));
        assert_eq!(driver_pick(&[], false), None);
    }

    #[test]
    fn two_cards_of_a_kind_the_first_with_memory_wins_and_the_last_when_low_power() {
        let two = vec![
            card("A", GpuKind::Discrete, 1, 1, 8000),
            card("B", GpuKind::Discrete, 2, 2, 16000),
        ];
        assert_eq!(driver_pick(&two, false), Some(0));
        assert_eq!(driver_pick(&two, true), Some(1));
    }

    #[test]
    fn software_devices_are_not_offered() {
        let list = vec![
            card("Intel", GpuKind::Integrated, 0x8086, 1, 100),
            card("llvmpipe", GpuKind::Cpu, 0x10005, 0, 0),
        ];
        let offered = offered(list.clone());
        assert_eq!(offered, list[..1].to_vec());
    }

    #[test]
    fn a_software_card_is_taken_only_alone() {
        let list = vec![
            card("llvmpipe", GpuKind::Cpu, 0x10005, 0, 0),
            card("Intel", GpuKind::Integrated, 0x8086, 1, 100),
        ];
        assert_eq!(driver_pick(&list, false), Some(1));
        assert_eq!(driver_pick(&list[..1], false), Some(0));
    }

    #[test]
    fn selections_are_the_least_that_gets_the_card() {
        let list = laptop();
        assert_eq!(selection_for(&list, 1), Some(Selection::default()));
        assert_eq!(
            selection_for(&list, 0),
            Some(Selection {
                prefer_low_power: true,
                only: None
            })
        );
        assert_eq!(selection_for(&list, 2), None);
        let two = vec![
            card("A", GpuKind::Discrete, 0x1002, 0x7550, 16000),
            card("B", GpuKind::Discrete, 0x10de, 0x2520, 6000),
        ];
        // A tie neither preference breaks for B (the first wins high performance, the
        // last wins low power: B is the low-power pick here).
        assert_eq!(selection_for(&two, 0), Some(Selection::default()));
        assert_eq!(
            selection_for(&two, 1),
            Some(Selection {
                prefer_low_power: true,
                only: None
            })
        );
        let three = vec![
            two[0].clone(),
            two[1].clone(),
            card("C", GpuKind::Discrete, 0x10de, 0x2504, 4000),
        ];
        assert_eq!(
            selection_for(&three, 1),
            Some(Selection {
                prefer_low_power: false,
                only: Some((0x10de, 0x2520))
            })
        );
    }

    #[test]
    fn identities_are_found_and_the_page_shows_the_right_card() {
        let list = laptop();
        assert_eq!(list[1].id(), "10de:2520");
        assert_eq!(find(&list, "8086:9a60"), Some(0));
        assert_eq!(find(&list, "ffff:0000"), None);
        assert_eq!(shown(&list, Some("8086:9a60"), None), Some(0));
        // A card that is gone: the one that runs, then the driver's own.
        assert_eq!(shown(&list, Some("ffff:0000"), Some("Intel UHD")), Some(0));
        assert_eq!(shown(&list, None, None), Some(1));
        assert_eq!(shown(&[], None, None), None);
    }

    #[test]
    fn stepping_goes_round_and_stays_with_one_card() {
        assert_eq!(step(3, 2, true), 0);
        assert_eq!(step(3, 0, false), 2);
        assert_eq!(step(1, 0, true), 0);
        assert_eq!(step(0, 0, false), 0);
    }

    #[test]
    fn names_are_shortened_for_the_page() {
        assert_eq!(
            short_name("NVIDIA GeForce RTX 3060 Laptop GPU", 40),
            "GeForce RTX 3060 Laptop GPU"
        );
        assert_eq!(
            short_name("AMD Radeon RX 9070 XT (RADV GFX1201)", 40),
            "Radeon RX 9070 XT"
        );
        assert_eq!(
            short_name("Intel(R) UHD Graphics 630", 40),
            "Intel UHD Graphics 630"
        );
        assert_eq!(
            short_name("Some Very Long Graphics Card", 12),
            "Some Very.."
        );
        assert_eq!(short_name("NVIDIA ", 40), "NVIDIA");
    }
}
