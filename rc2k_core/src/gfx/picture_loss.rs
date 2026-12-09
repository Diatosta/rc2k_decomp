//! What the player is told when a mod's replacement picture cannot be held: which mod and which
//! picture it is, and why, so that the mod can be switched off. The picture is never drawn white
//! and the game never stops for it: the game's own copy of the picture is drawn instead.

/// Whether a picture of `width` x `height` is more than a card whose textures take `most` pixels
/// a side can hold.
pub fn exceeds_card(width: u32, height: u32, most: u32) -> bool {
    width > most || height > most
}

/// The cause when a picture is more than the card's textures take.
pub fn card_cause(most: u32) -> String {
    format!("more than the graphics card takes ({most} pixels a side)")
}

/// The reason given for a picture that could not be had, whatever the cause (the memory for its
/// pixels, the card's refusal): its size and the cause in words.
pub fn failure(width: u32, height: u32, cause: &str) -> String {
    format!("{width} x {height} pixels, {cause}")
}

/// Which picture of which mod, as the notice names it.
pub fn label(mod_id: &str, picture: &str) -> String {
    format!("{mod_id} ({picture})")
}

/// The mod a `label` names.
pub fn mod_of(label: &str) -> &str {
    label.split_once(" (").map_or(label, |(mod_id, _)| mod_id)
}

/// The most notices a run shows for one mod's pictures that cannot be held, each naming its
/// picture: a mod with hundreds of such pictures would otherwise be hundreds of panels to answer.
pub const MOST_NOTICES_A_MOD: usize = 3;

/// The reason of the one notice that follows a mod's last picture notice.
pub const REST_IN_LOG: &str =
    "more of its pictures cannot be held; the rest are listed in the program's log only";

/// What the player is shown for one more picture of a mod that cannot be held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Telling {
    /// A notice naming the picture.
    Picture,
    /// One notice saying that the rest are only in the log (`REST_IN_LOG`).
    Rest,
    /// Nothing more on the screen: the log has it.
    LogOnly,
}

/// How many pictures of each mod the player was told of in this run.
#[derive(Debug, Default)]
pub struct Told(std::collections::BTreeMap<String, usize>);

impl Told {
    pub const fn new() -> Self {
        Self(std::collections::BTreeMap::new())
    }

    /// What to show for one more picture of `mod_id` that cannot be held.
    pub fn next(&mut self, mod_id: &str) -> Telling {
        let count = self.0.entry(mod_id.to_owned()).or_insert(0);
        *count = count.saturating_add(1);
        match (*count).cmp(&(MOST_NOTICES_A_MOD + 1)) {
            std::cmp::Ordering::Less => Telling::Picture,
            std::cmp::Ordering::Equal => Telling::Rest,
            std::cmp::Ordering::Greater => Telling::LogOnly,
        }
    }
}

/// The text a notice is given: the label and the reason.
pub fn detail(label: &str, reason: &str) -> String {
    format!("{label}: {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_too_big_for_a_card_when_either_side_is() {
        assert!(!exceeds_card(8192, 8192, 8192));
        assert!(exceeds_card(8193, 100, 8192));
        assert!(exceeds_card(100, 16384, 8192));
    }

    #[test]
    fn a_mod_with_many_lost_pictures_is_a_few_notices_and_one_for_the_rest() {
        let mut told = Told::new();
        let shown: Vec<Telling> = (0..300).map(|_| told.next("big_skins")).collect();
        assert!(
            shown[..MOST_NOTICES_A_MOD]
                .iter()
                .all(|t| *t == Telling::Picture)
        );
        assert_eq!(shown[MOST_NOTICES_A_MOD], Telling::Rest);
        assert!(
            shown[MOST_NOTICES_A_MOD + 1..]
                .iter()
                .all(|t| *t == Telling::LogOnly)
        );
        // Another mod is told of on its own count.
        assert_eq!(told.next("other"), Telling::Picture);
        assert_eq!(mod_of(&label("big_skins", "SKY (2).png")), "big_skins");
        assert_eq!(mod_of("plain"), "plain");
    }

    #[test]
    fn the_notice_names_the_mod_the_picture_and_the_reason() {
        let text = detail(
            &label("big_skins", "SKY.png"),
            &failure(8192, 4096, &card_cause(4096)),
        );
        assert_eq!(
            text,
            "big_skins (SKY.png): 8192 x 4096 pixels, more than the graphics card takes (4096 pixels a side)"
        );
        assert_eq!(
            failure(20000, 20000, "a picture too large for the memory there is"),
            "20000 x 20000 pixels, a picture too large for the memory there is"
        );
    }
}
