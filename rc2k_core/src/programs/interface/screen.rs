//! The game screens a program shows (`ShowScreen`): the spec is checked once, here, before the
//! game reads any picture it names; and how the player left the screen becomes the answer the
//! program is told (`screen.closed`).

use super::page::check_picture;
use super::text::check_text;
use crate::programs::Refusal;
use rc2k_program::limits::{MAX_QUESTION_CHARS, MAX_SCREEN_TEXT_KEY_CHARS, MAX_SCREEN_TITLE_CHARS};
use rc2k_program::page::PictureSource;
use rc2k_program::screen::{GameScreen, ScreenAnswer, ScreenSpec};

/// A text of a screen: at most `most` characters, or a text key (resolved later into the
/// player's language, and cut to fit where it is drawn). One line.
fn check_words(what: &str, text: &str, most: usize, may_be_empty: bool) -> Result<(), Refusal> {
    let most = if text.starts_with("text:") {
        most.max(MAX_SCREEN_TEXT_KEY_CHARS)
    } else {
        most
    };
    check_text(what, text, most, false, may_be_empty)
}

/// Checks a screen's spec: the texts within their lengths, a picture the screen can show.
pub fn check_screen(spec: &ScreenSpec) -> Result<(), Refusal> {
    match &spec.screen {
        GameScreen::Question(question) => {
            check_words(
                "screen title",
                &question.title,
                MAX_SCREEN_TITLE_CHARS,
                true,
            )?;
            check_words("question", &question.text, MAX_QUESTION_CHARS, false)?;
        }
        GameScreen::Picture(picture) => {
            check_words("screen title", &picture.title, MAX_SCREEN_TITLE_CHARS, true)?;
            if matches!(picture.picture, PictureSource::Car(_)) {
                return Err(Refusal::new(
                    "shows a car's model as a screen's picture (a car is an item of a page's carousel)"
                        .to_owned(),
                ));
            }
            check_picture(&picture.picture)?;
        }
    }
    Ok(())
}

/// How the player left the screen, as the program is told it: Escape is `Back` on every screen;
/// otherwise a question's answer is the one chosen, and a screen that only shows is `Continue`.
pub fn answer(screen: &GameScreen, left_by_escape: bool, said_yes: bool) -> ScreenAnswer {
    match (screen, left_by_escape, said_yes) {
        (_, true, _) => ScreenAnswer::Back,
        (GameScreen::Question(_), false, true) => ScreenAnswer::Yes,
        (GameScreen::Question(_), false, false) => ScreenAnswer::No,
        (GameScreen::Picture(_), false, _) => ScreenAnswer::Continue,
    }
}

/// A screen's title as the title bar shows it: in capitals, as the game's own titles are.
pub fn shown_title(title: &str) -> String {
    title.to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::screen::{PictureScreen, Question};

    fn question(text: &str) -> GameScreen {
        GameScreen::Question(Question::new(text))
    }

    fn picture(source: PictureSource) -> GameScreen {
        GameScreen::Picture(PictureScreen::new(source))
    }

    fn check(screen: GameScreen) -> Result<(), Refusal> {
        check_screen(&ScreenSpec::new(1, screen))
    }

    #[test]
    fn a_question_needs_words_within_their_lengths() {
        assert!(check(question("Sure?")).is_ok());
        assert!(check(question("")).is_err(), "a question with no words");
        assert!(check(question(&"x".repeat(MAX_QUESTION_CHARS))).is_ok());
        assert!(check(question(&"x".repeat(MAX_QUESTION_CHARS + 1))).is_err());
        assert!(check(question("two\nlines")).is_err(), "one line only");
        // A key may be longer than the words, up to its own limit.
        let key = format!("text:{}", "k".repeat(MAX_SCREEN_TEXT_KEY_CHARS - 5));
        assert!(check(question(&key)).is_ok());
        let mut titled = Question::new("Sure?");
        titled.title = "t".repeat(MAX_SCREEN_TITLE_CHARS + 1);
        assert!(check(GameScreen::Question(titled)).is_err());
    }

    #[test]
    fn a_picture_screen_shows_a_picture_and_never_a_cars_model() {
        assert!(check(picture(PictureSource::Own("programs/a.png".into()))).is_ok());
        assert!(check(picture(PictureSource::Own("other/a.png".into()))).is_err());
        assert!(check(picture(PictureSource::Slide { car: 0, number: 1 })).is_ok());
        assert!(check(picture(PictureSource::Slide { car: 0, number: 0 })).is_err());
        assert!(
            check(picture(PictureSource::Stage {
                place: 41,
                country: false
            }))
            .is_ok()
        );
        let car = check(picture(PictureSource::Car(3))).unwrap_err();
        assert!(car.0.contains("car's model"), "{car:?}");
    }

    #[test]
    fn escape_is_back_and_a_question_says_what_was_chosen() {
        let asked = question("Sure?");
        let shown = picture(PictureSource::Own("programs/a.png".into()));
        assert_eq!(answer(&asked, true, true), ScreenAnswer::Back);
        assert_eq!(answer(&asked, false, true), ScreenAnswer::Yes);
        assert_eq!(answer(&asked, false, false), ScreenAnswer::No);
        assert_eq!(answer(&shown, true, false), ScreenAnswer::Back);
        assert_eq!(answer(&shown, false, false), ScreenAnswer::Continue);
        assert_eq!(answer(&shown, false, true), ScreenAnswer::Continue);
    }

    #[test]
    fn a_title_is_shown_in_capitals() {
        assert_eq!(shown_title("Welcome à Wales"), "WELCOME À WALES");
    }
}
