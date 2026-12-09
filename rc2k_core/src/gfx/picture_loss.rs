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
