//! The car choice screen a program asks for (`PickCar`): the picker is checked once, here, before
//! the game looks any car up.

use super::text::{check_id, check_text};
use crate::programs::Refusal;
use rc2k_program::limits::{
    MAX_ID_BYTES, MAX_PICKER_CARS, MAX_PICKER_NOTE_CHARS, MAX_PICKER_REASON_CHARS,
    MAX_PICKER_TITLE_CHARS, MAX_PLAYERS,
};
use rc2k_program::picker::CarPicker;
use std::collections::HashSet;

/// The words a text may have when it is a key of the mod's texts (`text:<key>`): the key's own
/// length, not the words it becomes.
const MAX_KEY_CHARS: usize = rc2k_program::limits::MAX_PICKER_TEXT_KEY_CHARS;

/// A text of the picker: at most `most` characters, or a text key (resolved later into the
/// player's language, and shortened to fit where it is drawn).
fn check_words(what: &str, text: &str, most: usize) -> Result<(), Refusal> {
    let most = if text.starts_with("text:") {
        most.max(MAX_KEY_CHARS)
    } else {
        most
    };
    check_text(what, text, most, false, true)
}

/// Checks a picker: the cars (one or more, each once, each a plain id), the starting car among
/// them, the texts within their lengths, the player who chooses one of four.
pub fn check_picker(picker: &CarPicker) -> Result<(), Refusal> {
    if picker.offers.is_empty() || picker.offers.len() > MAX_PICKER_CARS {
        return Err(Refusal::new(format!(
            "offers {} cars to pick from, not 1 to {MAX_PICKER_CARS}",
            picker.offers.len()
        )));
    }
    check_words("picker title", &picker.title, MAX_PICKER_TITLE_CHARS)?;
    let mut seen = HashSet::new();
    for offer in &picker.offers {
        check_id("a car id", &offer.car, MAX_ID_BYTES)?;
        if !seen.insert(offer.car.as_str()) {
            return Err(Refusal::new(format!(
                "offers the car {:?} twice",
                offer.car
            )));
        }
        check_words("car note", &offer.note, MAX_PICKER_NOTE_CHARS)?;
        check_words("car reason", &offer.reason, MAX_PICKER_REASON_CHARS)?;
    }
    if !picker.start.is_empty() && !seen.contains(picker.start.as_str()) {
        return Err(Refusal::new(format!(
            "starts the picker on {:?}, which is not one of its cars",
            picker.start
        )));
    }
    if picker.player == 0 || usize::from(picker.player) > MAX_PLAYERS {
        return Err(Refusal::new(format!(
            "gives the picker to player {}, not 1 to {MAX_PLAYERS}",
            picker.player
        )));
    }
    Ok(())
}

/// What is written beside a car: its note while it may be chosen; while it may not, its reason, or
/// the game's own words (`fallback`) when the program gave none.
pub fn beside<'a>(choosable: bool, note: &'a str, reason: &'a str, fallback: &'a str) -> &'a str {
    match (choosable, reason.is_empty()) {
        (true, _) => note,
        (false, true) => fallback,
        (false, false) => reason,
    }
}

/// Where the car shown is when the screen is left: the position among the picker's cars, or none
/// (the player left with Escape, or the position is past the cars).
pub fn chosen(left_by_key: bool, position: u32, cars: usize) -> Option<usize> {
    let at = usize::try_from(position).ok()?;
    (!left_by_key && at < cars).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::picker::CarOffer;

    fn offer(car: &str) -> CarOffer {
        CarOffer {
            car: car.into(),
            note: "100".into(),
            choosable: true,
            reason: String::new(),
        }
    }

    fn picker(cars: &[&str]) -> CarPicker {
        CarPicker {
            token: 1,
            title: "Cars".into(),
            start: String::new(),
            offers: cars.iter().map(|c| offer(c)).collect(),
            player: 1,
        }
    }

    #[test]
    fn a_plain_picker_passes() {
        assert!(check_picker(&picker(&["game:1", "pack:racer"])).is_ok());
        let mut with_start = picker(&["game:1", "game:2"]);
        with_start.start = "game:2".into();
        assert!(check_picker(&with_start).is_ok());
    }

    #[test]
    fn the_cars_are_one_or_more_each_once_and_plain() {
        assert!(check_picker(&picker(&[])).is_err());
        assert!(check_picker(&picker(&["game:1", "game:1"])).is_err());
        assert!(check_picker(&picker(&["Game 1"])).is_err());
        let many: Vec<String> = (0..=MAX_PICKER_CARS).map(|n| format!("game:{n}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(check_picker(&picker(&many)).is_err());
        assert!(check_picker(&picker(&many[..MAX_PICKER_CARS])).is_ok());
    }

    #[test]
    fn a_car_that_may_not_be_chosen_shows_its_reason_or_the_games_words() {
        assert_eq!(beside(true, "9000", "not allowed", "no"), "9000");
        assert_eq!(beside(true, "", "not allowed", "no"), "");
        assert_eq!(beside(false, "9000", "not allowed", "no"), "not allowed");
        assert_eq!(beside(false, "9000", "", "no"), "no");
    }

    #[test]
    fn the_screen_left_by_a_key_or_past_the_cars_chooses_none() {
        assert_eq!(chosen(false, 1, 3), Some(1));
        assert_eq!(chosen(true, 1, 3), None);
        assert_eq!(chosen(false, 3, 3), None);
        assert_eq!(chosen(false, u32::MAX, 3), None);
    }

    #[test]
    fn the_player_who_chooses_is_one_of_four() {
        let mut p = picker(&["game:1"]);
        for player in 1..=4 {
            p.player = player;
            assert!(check_picker(&p).is_ok());
        }
        for player in [0, 5] {
            p.player = player;
            assert!(check_picker(&p).is_err());
        }
    }

    #[test]
    fn the_start_is_one_of_the_cars() {
        let mut p = picker(&["game:1"]);
        p.start = "game:9".into();
        assert!(check_picker(&p).is_err());
    }

    #[test]
    fn texts_are_capped_but_a_text_key_may_be_longer_than_its_words() {
        let mut p = picker(&["game:1"]);
        p.offers[0].note = "x".repeat(MAX_PICKER_NOTE_CHARS + 1);
        assert!(check_picker(&p).is_err());
        p.offers[0].note = "x".repeat(MAX_PICKER_NOTE_CHARS);
        assert!(check_picker(&p).is_ok());
        p.offers[0].note = "text:a_key_longer_than_a_note".into();
        assert!(check_picker(&p).is_ok());
        p.offers[0].reason = "line\nbreak".into();
        assert!(check_picker(&p).is_err());
        p.offers[0].reason = "r".repeat(MAX_PICKER_REASON_CHARS + 1);
        assert!(check_picker(&p).is_err());
        p.offers[0].reason.clear();
        p.title = "t".repeat(MAX_PICKER_TITLE_CHARS + 1);
        assert!(check_picker(&p).is_err());
    }
}
