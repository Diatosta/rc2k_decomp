//! The game screens a program shows (`ShowScreen`): the spec is checked once, here, before the
//! game reads any picture it names; and how the player left the screen becomes the answer the
//! program is told (`screen.closed`).

use super::page::check_picture;
use super::text::check_text;
use crate::menu::event::MIN_SPLIT_PLAYERS;
use crate::programs::Refusal;
use rc2k_program::limits::{
    MAX_ID_BYTES, MAX_LABEL_CHARS, MAX_PLAYERS, MAX_QUESTION_CHARS, MAX_REASON_CHARS,
    MAX_RING_ITEMS, MAX_SCREEN_TEXT_KEY_CHARS, MAX_SCREEN_TITLE_CHARS, MAX_STAGE_CHOICE_RALLIES,
};
use rc2k_program::page::PictureSource;
use rc2k_program::screen::{
    GameScreen, PlayersScreen, RingScreen, ScreenAnswer, ScreenSpec, StageChoice,
};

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
            if let Some(speech) = &picture.speech
                && !super::draw::is_own_file(speech, super::draw::SPEECH_ENDINGS)
            {
                return Err(Refusal::new(format!(
                    "plays the speech \"{}\" on a screen, which is not a .wav file of its programs/ folder",
                    crate::mods::clip(speech)
                )));
            }
        }
        GameScreen::Players(players) => check_players(players)?,
        GameScreen::Ring(ring) => check_ring(ring)?,
        GameScreen::ChooseStage(choice) => check_stage_choice(choice)?,
        // A screen of a later version of the API than this game's.
        #[allow(unreachable_patterns, reason = "the list is closed for the game")]
        _ => {
            return Err(Refusal::new(
                "shows a game screen this game does not know".to_owned(),
            ));
        }
    }
    Ok(())
}

/// The choice of players: one to four, the fewest no more than the most.
fn check_players(players: &PlayersScreen) -> Result<(), Refusal> {
    check_words("screen title", &players.title, MAX_SCREEN_TITLE_CHARS, true)?;
    let (fewest, most) = (usize::from(players.fewest), usize::from(players.most));
    if fewest == 0 || most > MAX_PLAYERS || fewest > most {
        return Err(Refusal::new(format!(
            "asks for {fewest} to {most} players, and a choice of players is of 1 to {MAX_PLAYERS}, the fewest first"
        )));
    }
    if players.split_screen && most < MIN_SPLIT_PLAYERS as usize {
        return Err(Refusal::new(format!(
            "offers a split screen to at most {most} player: a split screen has {MIN_SPLIT_PLAYERS} to {MAX_PLAYERS}"
        )));
    }
    Ok(())
}

/// A program's ring: one to `MAX_RING_ITEMS` items, each with its label, its reason when locked
/// and an object a ring can show; the item in front at first one of them.
fn check_ring(ring: &RingScreen) -> Result<(), Refusal> {
    check_words("screen title", &ring.title, MAX_SCREEN_TITLE_CHARS, true)?;
    if ring.items.is_empty() || ring.items.len() > MAX_RING_ITEMS {
        return Err(Refusal::new(format!(
            "shows a ring of {} items, and a ring has 1 to {MAX_RING_ITEMS}",
            ring.items.len()
        )));
    }
    if ring.start as usize >= ring.items.len() {
        return Err(Refusal::new(format!(
            "starts its ring at item {}, and the ring has {}",
            ring.start,
            ring.items.len()
        )));
    }
    for (n, item) in ring.items.iter().enumerate() {
        check_words("ring item's label", &item.label, MAX_LABEL_CHARS, false)?;
        if let Some(reason) = &item.locked {
            check_words("ring item's lock reason", reason, MAX_REASON_CHARS, false)?;
        }
        if let Some(object) = &item.object {
            super::entries::check_ring_object(&format!("ring item {n}"), object)?;
        }
    }
    Ok(())
}

/// A program's stage choice: one to `MAX_STAGE_CHOICE_RALLIES` rallies, each named once by an id
/// of a rally's shape. Whether each is there, and a rally of stages, is for the game to find.
fn check_stage_choice(choice: &StageChoice) -> Result<(), Refusal> {
    check_words("screen title", &choice.title, MAX_SCREEN_TITLE_CHARS, true)?;
    let count = choice.rallies.len();
    if count == 0 || count > MAX_STAGE_CHOICE_RALLIES {
        return Err(Refusal::new(format!(
            "offers the stages of {count} rallies, and a stage choice offers 1 to {MAX_STAGE_CHOICE_RALLIES}"
        )));
    }
    for (n, rally) in choice.rallies.iter().enumerate() {
        if rally.is_empty() || rally.len() > MAX_ID_BYTES {
            return Err(Refusal::new(format!(
                "names the rally {rally:?} in its stage choice, and a rally's id is 1 to {MAX_ID_BYTES} bytes"
            )));
        }
        if choice.rallies[..n].contains(rally) {
            return Err(Refusal::new(format!(
                "names the rally {rally} twice in its stage choice"
            )));
        }
    }
    Ok(())
}

/// How the player left the screen, as the program is told it: Escape is `Back` on every screen;
/// otherwise what the player took on a choice (`taken`: the number of players, the ring's item,
/// the stage), a question's answer chosen, `Continue` for a screen that only shows; a choice left
/// by its way back, with nothing taken, is `Back`.
pub fn answer(
    screen: &GameScreen,
    left_by_escape: bool,
    said_yes: bool,
    taken: Option<ScreenAnswer>,
) -> ScreenAnswer {
    if left_by_escape {
        return ScreenAnswer::Back;
    }
    match (screen, taken) {
        (_, Some(taken)) => taken,
        (GameScreen::Question(_), None) if said_yes => ScreenAnswer::Yes,
        (GameScreen::Question(_), None) => ScreenAnswer::No,
        (GameScreen::Picture(_), None) => ScreenAnswer::Continue,
        (_, None) => ScreenAnswer::Back,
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
        let mut spoken = PictureScreen::new(PictureSource::Own("programs/a.png".into()));
        spoken.speech = Some("programs/a.wav".into());
        assert!(check(GameScreen::Picture(spoken.clone())).is_ok());
        spoken.speech = Some("programs/a.ogg".into());
        assert!(check(GameScreen::Picture(spoken.clone())).is_err());
        spoken.speech = Some("sounds/a.wav".into());
        assert!(check(GameScreen::Picture(spoken)).is_err());
        let car = check(picture(PictureSource::Car(3))).unwrap_err();
        assert!(car.0.contains("car's model"), "{car:?}");
    }

    #[test]
    fn escape_is_back_and_a_question_says_what_was_chosen() {
        let asked = question("Sure?");
        let shown = picture(PictureSource::Own("programs/a.png".into()));
        assert_eq!(answer(&asked, true, true, None), ScreenAnswer::Back);
        assert_eq!(answer(&asked, false, true, None), ScreenAnswer::Yes);
        assert_eq!(answer(&asked, false, false, None), ScreenAnswer::No);
        assert_eq!(answer(&shown, true, false, None), ScreenAnswer::Back);
        assert_eq!(answer(&shown, false, false, None), ScreenAnswer::Continue);
        assert_eq!(answer(&shown, false, true, None), ScreenAnswer::Continue);
        // A choice gives what was taken, or Back when it was left by its way back.
        let players = GameScreen::Players(PlayersScreen::new(1, 4));
        let taken = Some(ScreenAnswer::Count(2));
        assert_eq!(
            answer(&players, false, false, taken),
            ScreenAnswer::Count(2)
        );
        assert_eq!(answer(&players, true, false, taken), ScreenAnswer::Back);
        assert_eq!(answer(&players, false, false, None), ScreenAnswer::Back);
    }

    #[test]
    fn a_choice_of_players_is_of_one_to_four_the_fewest_first() {
        assert!(check(GameScreen::Players(PlayersScreen::new(1, 4))).is_ok());
        assert!(check(GameScreen::Players(PlayersScreen::new(2, 2))).is_ok());
        for (fewest, most) in [(0, 2), (1, 5), (3, 2)] {
            let why = check(GameScreen::Players(PlayersScreen::new(fewest, most))).unwrap_err();
            assert!(why.0.contains("1 to 4"), "{why:?}");
        }
        let mut split = PlayersScreen::new(1, 4);
        split.split_screen = true;
        assert!(check(GameScreen::Players(split.clone())).is_ok());
        split.most = 1;
        let why = check(GameScreen::Players(split)).unwrap_err();
        assert!(why.0.contains("split screen"), "{why:?}");
    }

    #[test]
    fn a_ring_has_items_with_words_and_objects_a_ring_shows() {
        use rc2k_program::menu::{MENU_OBJECTS, MenuObject};
        use rc2k_program::screen::RingItem;
        let ring = |items: Vec<RingItem>, start: u32| {
            let mut ring = RingScreen::new(items);
            ring.start = start;
            check(GameScreen::Ring(ring))
        };
        let mut locked = RingItem::new("Final");
        locked.locked = Some("Win the cup first".into());
        locked.object = Some(MenuObject::Picture("programs/cup.png".into()));
        assert!(ring(vec![RingItem::new("Cup"), locked.clone()], 1).is_ok());
        assert!(ring(Vec::new(), 0).is_err(), "no item");
        assert!(ring(vec![RingItem::new("x"); MAX_RING_ITEMS + 1], 0).is_err());
        assert!(ring(vec![RingItem::new("x"); MAX_RING_ITEMS], 0).is_ok());
        assert!(
            ring(vec![RingItem::new("Cup")], 1).is_err(),
            "start past the items"
        );
        assert!(ring(vec![RingItem::new("")], 0).is_err(), "no label");
        let mut no_reason = locked.clone();
        no_reason.locked = Some(String::new());
        assert!(ring(vec![no_reason], 0).is_err());
        let mut far = RingItem::new("Far");
        far.object = Some(MenuObject::Game(MENU_OBJECTS));
        let why = ring(vec![far], 0).unwrap_err();
        assert!(why.0.contains("ring item 0"), "{why:?}");
        let mut outside = RingItem::new("Out");
        outside.object = Some(MenuObject::Picture("cup.png".into()));
        assert!(ring(vec![outside], 0).is_err());
    }

    #[test]
    fn a_stage_choice_names_each_of_its_rallies_once() {
        let choice = |rallies: &[&str]| {
            check(GameScreen::ChooseStage(StageChoice::new(
                rallies.iter().map(|r| (*r).to_owned()).collect(),
            )))
        };
        assert!(choice(&["game:0", "sample:cup"]).is_ok());
        assert!(choice(&[]).is_err());
        assert!(choice(&["game:0", "game:0"]).is_err());
        assert!(choice(&[""]).is_err());
        let many: Vec<String> = (0..=MAX_STAGE_CHOICE_RALLIES)
            .map(|n| format!("m:r{n}"))
            .collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(choice(&many).is_err());
        assert!(choice(&many[..MAX_STAGE_CHOICE_RALLIES]).is_ok());
    }

    #[test]
    fn a_title_is_shown_in_capitals() {
        assert_eq!(shown_title("Welcome à Wales"), "WELCOME À WALES");
    }
}
