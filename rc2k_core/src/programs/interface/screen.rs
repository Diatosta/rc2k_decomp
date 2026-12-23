//! The game screens a program shows (`ShowScreen`): the spec is checked once, here, before the
//! game reads any picture it names; and how the player left the screen becomes the answer the
//! program is told (`screen.closed`).

use super::page::check_picture;
use super::text::{check_id, check_text};
use crate::menu::event::MIN_SPLIT_PLAYERS;
use crate::programs::Refusal;
use rc2k_program::limits::{
    MAX_BANNER_CHARS, MAX_BEST_SCORE, MAX_BEST_SCORE_ROWS, MAX_BEST_TIMES,
    MAX_COLUMN_HEADING_CHARS, MAX_ID_BYTES, MAX_ITINERARY_METRES, MAX_ITINERARY_NAME_CHARS,
    MAX_ITINERARY_ROWS, MAX_LABEL_CHARS, MAX_PLAYERS, MAX_QUESTION_CHARS, MAX_REASON_CHARS,
    MAX_RESULT_NAME_CHARS, MAX_RESULT_POINTS, MAX_RESULT_TIME_MS, MAX_RESULTS_ROWS,
    MAX_REVIEW_ITEM_CHARS, MAX_RING_ITEMS, MAX_SCREEN_TEXT_KEY_CHARS, MAX_SCREEN_TITLE_CHARS,
    MAX_STAGE_CHOICE_RALLIES, MAX_STAGE_HEADING_CHARS, MAX_STAGE_NOTE_CHARS, MAX_STAGE_PAGE_STAGES,
    MAX_STAGE_WEATHER_CHARS, MAX_TOP_SPEED, MINUTES_IN_A_DAY,
};
use rc2k_program::page::{MAX_FLAG, PictureSource};
use rc2k_program::screen::{
    BestScoresTable, BestTimesTable, GameScreen, Itinerary, ItineraryRow, PlayerResult,
    PlayersScreen, PlayersTable, ResultTime, ResultsTable, Review, RingScreen, ScreenAnswer,
    ScreenSpec, StageChoice, StagePage,
};

/// A text of a screen: at most `most` characters, or a text key (resolved later into the
/// player's language, and cut to fit where it is drawn). One line.
fn check_words(what: &str, text: &str, most: usize, may_be_empty: bool) -> Result<(), Refusal> {
    check_text(what, text, key_room(text, most), false, may_be_empty)
}

/// The characters a text may have: `most`, or a key's own limit when it is a text key.
fn key_room(text: &str, most: usize) -> usize {
    if text.starts_with("text:") {
        most.max(MAX_SCREEN_TEXT_KEY_CHARS)
    } else {
        most
    }
}

/// A time of day in minutes after midnight: below a day's minutes.
fn check_time_of_day(what: &str, minutes: u32) -> Result<(), Refusal> {
    if minutes >= MINUTES_IN_A_DAY {
        return Err(Refusal::new(format!(
            "gives {what} at minute {minutes} of the day, and a day has {MINUTES_IN_A_DAY}"
        )));
    }
    Ok(())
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
        GameScreen::StageDetails(page) => check_stage_page(page)?,
        GameScreen::Itinerary(itinerary) => check_itinerary(itinerary)?,
        GameScreen::Results(table) => check_results(table)?,
        GameScreen::PlayerResult(result) => check_player_result(result)?,
        GameScreen::PlayersResults(table) => check_players_results(table)?,
        GameScreen::BestTimes(table) => check_best_times(table)?,
        GameScreen::BestScores(table) => check_best_scores(table)?,
        GameScreen::Review(review) => check_review(review)?,
        GameScreen::Banner(banner) => {
            check_words("screen title", &banner.title, MAX_SCREEN_TITLE_CHARS, true)?;
            check_words("banner", &banner.text, MAX_BANNER_CHARS, false)?;
            check_words(
                "banner's second line",
                &banner.second_line,
                MAX_BANNER_CHARS,
                true,
            )?;
        }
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

/// A program's stage page: one to `MAX_STAGE_PAGE_STAGES` stages, a heading of its own (the page
/// never shows the game's name of the stage's rally), its texts within their lengths (the
/// description may have line breaks), a start within the day. Whether each stage is
/// one the stage choice offers is for the game to find.
fn check_stage_page(page: &StagePage) -> Result<(), Refusal> {
    check_words("screen title", &page.title, MAX_SCREEN_TITLE_CHARS, true)?;
    let count = page.stages.len();
    if count == 0 || count > MAX_STAGE_PAGE_STAGES {
        return Err(Refusal::new(format!(
            "shows a stage page of {count} stages, and a stage page shows 1 to {MAX_STAGE_PAGE_STAGES}"
        )));
    }
    if page.heading.is_empty() {
        return Err(Refusal::new(
            "shows a stage page with no heading, and a program's stage page names its own rally",
        ));
    }
    check_words(
        "stage page's heading",
        &page.heading,
        MAX_STAGE_HEADING_CHARS,
        false,
    )?;
    check_words(
        "stage page's weather",
        &page.weather,
        MAX_STAGE_WEATHER_CHARS,
        true,
    )?;
    check_text(
        "stage page's description",
        &page.note,
        key_room(&page.note, MAX_STAGE_NOTE_CHARS),
        true,
        true,
    )?;
    if let Some(start) = page.start {
        check_time_of_day("a stage page's start", start)?;
    }
    Ok(())
}

/// A program's itinerary: one to `MAX_ITINERARY_ROWS` rows, each stage named, its length and
/// every time within bounds; the row marked one of the stages.
fn check_itinerary(itinerary: &Itinerary) -> Result<(), Refusal> {
    check_words(
        "screen title",
        &itinerary.title,
        MAX_SCREEN_TITLE_CHARS,
        true,
    )?;
    check_words(
        "itinerary's heading",
        &itinerary.heading,
        MAX_STAGE_HEADING_CHARS,
        true,
    )?;
    let count = itinerary.rows.len();
    if count == 0 || count > MAX_ITINERARY_ROWS {
        return Err(Refusal::new(format!(
            "shows an itinerary of {count} rows, and an itinerary has 1 to {MAX_ITINERARY_ROWS}"
        )));
    }
    for row in &itinerary.rows {
        match row {
            ItineraryRow::Stage {
                name,
                metres,
                start,
            } => {
                check_words(
                    "itinerary's stage name",
                    name,
                    MAX_ITINERARY_NAME_CHARS,
                    false,
                )?;
                if *metres > MAX_ITINERARY_METRES {
                    return Err(Refusal::new(format!(
                        "gives a stage of {metres} metres in its itinerary, and the most is {MAX_ITINERARY_METRES}"
                    )));
                }
                check_time_of_day("an itinerary's stage", *start)?;
            }
            ItineraryRow::Service { name, start } => {
                check_words(
                    "itinerary's service name",
                    name,
                    MAX_ITINERARY_NAME_CHARS,
                    true,
                )?;
                check_time_of_day("an itinerary's service area", *start)?;
            }
        }
    }
    if let Some(marked) = itinerary.marked {
        match itinerary.rows.get(marked as usize) {
            Some(ItineraryRow::Stage { .. }) => {}
            Some(ItineraryRow::Service { .. }) => {
                return Err(Refusal::new(format!(
                    "marks row {marked} of its itinerary, a service area: only a stage is marked"
                )));
            }
            None => {
                return Err(Refusal::new(format!(
                    "marks row {marked} of its itinerary, which has {count}"
                )));
            }
        }
    }
    Ok(())
}

/// A program's results table: its own title and heading (the table never shows the game's title
/// or a rally of the game's), one to `MAX_RESULTS_ROWS` rows, each named, of a nationality the game
/// has a flag for and a car named by a plain id (whether the car is in force is for the game to
/// find); the timed rows first, each no faster than the one before (the gaps are from the first
/// row's time), every row without a time after them.
fn check_results(table: &ResultsTable) -> Result<(), Refusal> {
    if table.title.is_empty() {
        return Err(Refusal::new(
            "shows a results table with no title, and a program's results table gives its own",
        ));
    }
    check_words("screen title", &table.title, MAX_SCREEN_TITLE_CHARS, false)?;
    if table.heading.is_empty() {
        return Err(Refusal::new(
            "shows a results table with no heading, and a program's results table names its own rally",
        ));
    }
    check_words(
        "results table's heading",
        &table.heading,
        MAX_STAGE_HEADING_CHARS,
        false,
    )?;
    check_words(
        "results table's second line",
        &table.subheading,
        MAX_STAGE_HEADING_CHARS,
        true,
    )?;
    check_points_heading("results table", table.points_heading.as_deref())?;
    let count = table.rows.len();
    if count == 0 || count > MAX_RESULTS_ROWS {
        return Err(Refusal::new(format!(
            "shows a results table of {count} rows, and a results table has 1 to {MAX_RESULTS_ROWS}"
        )));
    }
    // With a points column the rows are in the program's order: no gap is shown.
    let ranked_by_time = table.points_heading.is_none();
    let mut last_time: Option<u32> = Some(0);
    for (n, row) in table.rows.iter().enumerate() {
        check_words(
            "results row's name",
            &row.name,
            MAX_RESULT_NAME_CHARS,
            false,
        )?;
        if u32::from(row.nation) > MAX_FLAG {
            return Err(Refusal::new(format!(
                "gives row {n} of its results table the nationality {}, and the game's are 0 to {MAX_FLAG}",
                row.nation
            )));
        }
        check_id("a car id", &row.car, MAX_ID_BYTES)?;
        if row.points > MAX_RESULT_POINTS {
            return Err(Refusal::new(format!(
                "gives row {n} of its results table {} points, and the most is {MAX_RESULT_POINTS}",
                row.points
            )));
        }
        match (row.time, last_time) {
            (ResultTime::Time(ms), _) if ms > MAX_RESULT_TIME_MS => {
                return Err(Refusal::new(format!(
                    "gives row {n} of its results table a time of {ms} ms, and the most is {MAX_RESULT_TIME_MS}"
                )));
            }
            (_, _) if !ranked_by_time => {}
            (ResultTime::Time(_), None) => {
                return Err(Refusal::new(format!(
                    "gives row {n} of its results table a time after a row without one: the rows with a time come first"
                )));
            }
            (ResultTime::Time(ms), Some(before)) if ms < before => {
                return Err(Refusal::new(format!(
                    "gives row {n} of its results table a time faster than the row before it: the rows are in order, the fastest first"
                )));
            }
            (ResultTime::Time(ms), Some(_)) => last_time = Some(ms),
            (ResultTime::NotFinished | ResultTime::Retired, _) => last_time = None,
        }
    }
    Ok(())
}

/// The head of a points column of a program's `table` (none: no column): the program's own words,
/// within a column head's length.
fn check_points_heading(table: &str, head: Option<&str>) -> Result<(), Refusal> {
    let Some(head) = head else {
        return Ok(());
    };
    if head.is_empty() {
        return Err(Refusal::new(format!(
            "gives the points column of its {table} an empty head: no column is None"
        )));
    }
    check_words(
        "points column's head",
        head,
        MAX_COLUMN_HEADING_CHARS,
        false,
    )
}

/// A program's result page of one driver: its own title and heading, as a results table's; the
/// driver named, of a nationality the game has a flag for, in a car named by a plain id; the time
/// and the top speed within the game's.
fn check_player_result(result: &PlayerResult) -> Result<(), Refusal> {
    if result.title.is_empty() {
        return Err(Refusal::new(
            "shows a driver's result page with no title, and a program's result page gives its own",
        ));
    }
    check_words("screen title", &result.title, MAX_SCREEN_TITLE_CHARS, false)?;
    if result.heading.is_empty() {
        return Err(Refusal::new(
            "shows a driver's result page with no heading, and a program's result page names its own rally",
        ));
    }
    check_words(
        "result page's heading",
        &result.heading,
        MAX_STAGE_HEADING_CHARS,
        false,
    )?;
    check_words(
        "result page's second line",
        &result.subheading,
        MAX_STAGE_HEADING_CHARS,
        true,
    )?;
    check_words("driver's name", &result.name, MAX_RESULT_NAME_CHARS, false)?;
    if u32::from(result.nation) > MAX_FLAG {
        return Err(Refusal::new(format!(
            "gives the driver of its result page the nationality {}, and the game's are 0 to {MAX_FLAG}",
            result.nation
        )));
    }
    check_id("a car id", &result.car, MAX_ID_BYTES)?;
    if let Some(ms) = result.time_ms
        && ms > MAX_RESULT_TIME_MS
    {
        return Err(Refusal::new(format!(
            "gives its result page a time of {ms} ms, and the most is {MAX_RESULT_TIME_MS}"
        )));
    }
    if let Some(speed) = result.top_speed_tenths_mph
        && speed > MAX_TOP_SPEED
    {
        return Err(Refusal::new(format!(
            "gives its result page a top speed of {speed} tenths of a mile an hour, and the most is {MAX_TOP_SPEED}"
        )));
    }
    Ok(())
}

/// A program's players' results: its own title and heading, as a results table's; one to four
/// rows, each a driver as a result page's, the timed rows first in order, as a results table's;
/// points within the game's; the points column's head, when there is one, of words.
fn check_players_results(table: &PlayersTable) -> Result<(), Refusal> {
    if table.title.is_empty() {
        return Err(Refusal::new(
            "shows the players' results with no title, and a program's results give their own",
        ));
    }
    check_words("screen title", &table.title, MAX_SCREEN_TITLE_CHARS, false)?;
    if table.heading.is_empty() {
        return Err(Refusal::new(
            "shows the players' results with no heading, and a program's results name their own rally",
        ));
    }
    check_words(
        "players' results' heading",
        &table.heading,
        MAX_STAGE_HEADING_CHARS,
        false,
    )?;
    check_words(
        "players' results' second line",
        &table.subheading,
        MAX_STAGE_HEADING_CHARS,
        true,
    )?;
    check_points_heading("players' results", table.points_heading.as_deref())?;
    let count = table.rows.len();
    if count == 0 || count > MAX_PLAYERS {
        return Err(Refusal::new(format!(
            "shows the players' results of {count} rows, and they have 1 to {MAX_PLAYERS}"
        )));
    }
    let mut last_time: Option<u32> = Some(0);
    for (n, row) in table.rows.iter().enumerate() {
        check_words(
            "players' row's name",
            &row.name,
            MAX_RESULT_NAME_CHARS,
            false,
        )?;
        if u32::from(row.nation) > MAX_FLAG {
            return Err(Refusal::new(format!(
                "gives row {n} of its players' results the nationality {}, and the game's are 0 to {MAX_FLAG}",
                row.nation
            )));
        }
        check_id("a car id", &row.car, MAX_ID_BYTES)?;
        match (row.time_ms, last_time) {
            (Some(ms), _) if ms > MAX_RESULT_TIME_MS => {
                return Err(Refusal::new(format!(
                    "gives row {n} of its players' results a time of {ms} ms, and the most is {MAX_RESULT_TIME_MS}"
                )));
            }
            (Some(_), None) => {
                return Err(Refusal::new(format!(
                    "gives row {n} of its players' results a time after a row without one: the rows with a time come first"
                )));
            }
            (Some(ms), Some(before)) if ms < before => {
                return Err(Refusal::new(format!(
                    "gives row {n} of its players' results a time faster than the row before it: the rows are in order, the fastest first"
                )));
            }
            (Some(ms), Some(_)) => last_time = Some(ms),
            (None, _) => last_time = None,
        }
        if let Some(speed) = row.top_speed_tenths_mph
            && speed > MAX_TOP_SPEED
        {
            return Err(Refusal::new(format!(
                "gives row {n} of its players' results a top speed of {speed} tenths of a mile an hour, and the most is {MAX_TOP_SPEED}"
            )));
        }
        if row.points > MAX_RESULT_POINTS {
            return Err(Refusal::new(format!(
                "gives row {n} of its players' results {} points, and the most is {MAX_RESULT_POINTS}",
                row.points
            )));
        }
    }
    Ok(())
}

/// A program's best times: its own title and heading, as a results table's; one to ten times,
/// each a driver as a result page's, the best first.
fn check_best_times(table: &BestTimesTable) -> Result<(), Refusal> {
    if table.title.is_empty() {
        return Err(Refusal::new(
            "shows best times with no title, and a program's best times give their own",
        ));
    }
    check_words("screen title", &table.title, MAX_SCREEN_TITLE_CHARS, false)?;
    if table.heading.is_empty() {
        return Err(Refusal::new(
            "shows best times with no heading, and a program's best times name their own rally",
        ));
    }
    check_words(
        "best times' heading",
        &table.heading,
        MAX_STAGE_HEADING_CHARS,
        false,
    )?;
    check_words(
        "best times' second line",
        &table.subheading,
        MAX_STAGE_HEADING_CHARS,
        true,
    )?;
    let count = table.rows.len();
    if count == 0 || count > MAX_BEST_TIMES {
        return Err(Refusal::new(format!(
            "shows {count} best times, and the page shows 1 to {MAX_BEST_TIMES}"
        )));
    }
    let mut before = 0;
    for (n, row) in table.rows.iter().enumerate() {
        check_words("best time's name", &row.name, MAX_RESULT_NAME_CHARS, false)?;
        if u32::from(row.nation) > MAX_FLAG {
            return Err(Refusal::new(format!(
                "gives best time {n} the nationality {}, and the game's are 0 to {MAX_FLAG}",
                row.nation
            )));
        }
        check_id("a car id", &row.car, MAX_ID_BYTES)?;
        if row.time_ms > MAX_RESULT_TIME_MS {
            return Err(Refusal::new(format!(
                "gives best time {n} a time of {} ms, and the most is {MAX_RESULT_TIME_MS}",
                row.time_ms
            )));
        }
        if row.time_ms < before {
            return Err(Refusal::new(format!(
                "gives best time {n} a time faster than the one before it: the times are in order, the best first"
            )));
        }
        before = row.time_ms;
    }
    Ok(())
}

/// A program's best scores: its own title and heading, as a results table's; one to ten scores,
/// each a driver as a result page's, the best first.
fn check_best_scores(table: &BestScoresTable) -> Result<(), Refusal> {
    if table.title.is_empty() {
        return Err(Refusal::new(
            "shows best scores with no title, and a program's best scores give their own",
        ));
    }
    check_words("screen title", &table.title, MAX_SCREEN_TITLE_CHARS, false)?;
    if table.heading.is_empty() {
        return Err(Refusal::new(
            "shows best scores with no heading, and a program's best scores name their own",
        ));
    }
    check_words(
        "best scores' heading",
        &table.heading,
        MAX_STAGE_HEADING_CHARS,
        false,
    )?;
    check_words(
        "best scores' second line",
        &table.subheading,
        MAX_STAGE_HEADING_CHARS,
        true,
    )?;
    let count = table.rows.len();
    if count == 0 || count > MAX_BEST_SCORE_ROWS {
        return Err(Refusal::new(format!(
            "shows {count} best scores, and the page shows 1 to {MAX_BEST_SCORE_ROWS}"
        )));
    }
    let mut before = u32::MAX;
    for (n, row) in table.rows.iter().enumerate() {
        check_words("best score's name", &row.name, MAX_RESULT_NAME_CHARS, false)?;
        if u32::from(row.nation) > MAX_FLAG {
            return Err(Refusal::new(format!(
                "gives best score {n} the nationality {}, and the game's are 0 to {MAX_FLAG}",
                row.nation
            )));
        }
        check_id("a car id", &row.car, MAX_ID_BYTES)?;
        if row.score > MAX_BEST_SCORE {
            return Err(Refusal::new(format!(
                "gives best score {n} a score of {}, and the most is {MAX_BEST_SCORE}",
                row.score
            )));
        }
        if row.score > before {
            return Err(Refusal::new(format!(
                "gives best score {n} a score higher than the one before it: the scores are in order, the best first"
            )));
        }
        before = row.score;
    }
    Ok(())
}

/// A program's review menu: its own title and its own label of the leaving item, both required,
/// and the label of the next item, when it gives one, not empty.
fn check_review(review: &Review) -> Result<(), Refusal> {
    if review.title.is_empty() {
        return Err(Refusal::new(
            "shows a review with no title, and a program's review gives its own",
        ));
    }
    check_words("screen title", &review.title, MAX_SCREEN_TITLE_CHARS, false)?;
    if review.leave.is_empty() {
        return Err(Refusal::new(
            "shows a review with no label for its leaving item, and a program's review names where it leaves to",
        ));
    }
    check_words(
        "review's leaving item",
        &review.leave,
        MAX_REVIEW_ITEM_CHARS,
        false,
    )?;
    if let Some(next) = &review.next {
        if next.is_empty() {
            return Err(Refusal::new(
                "shows a review whose next item has no label (no next item is None)",
            ));
        }
        check_words("review's next item", next, MAX_REVIEW_ITEM_CHARS, false)?;
    }
    Ok(())
}

/// How the player left the screen, as the program is told it: Escape is `Back` on every screen;
/// otherwise what the player took on a choice (`taken`: the number of players, the ring's item,
/// the stage, a review's leaving item), a question's answer chosen, `Continue` for a screen that
/// only shows and for a review's next item; a choice left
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
        (
            GameScreen::Picture(_)
            | GameScreen::StageDetails(_)
            | GameScreen::Itinerary(_)
            | GameScreen::Results(_)
            | GameScreen::PlayerResult(_)
            | GameScreen::Banner(_)
            | GameScreen::PlayersResults(_)
            | GameScreen::BestTimes(_)
            | GameScreen::BestScores(_)
            | GameScreen::Review(_),
            None,
        ) => ScreenAnswer::Continue,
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
    fn a_stage_page_shows_its_stages_with_texts_within_their_lengths() {
        use rc2k_program::action::StageRef;
        let page = |edit: &dyn Fn(&mut StagePage)| {
            let mut page = StagePage::new(vec![StageRef::new(0, false)], "Cup rally");
            edit(&mut page);
            check(GameScreen::StageDetails(page))
        };
        assert!(page(&|_| {}).is_ok());
        assert!(
            page(&|p| {
                p.heading = "text:cup_rally".into();
                p.start = Some(MINUTES_IN_A_DAY - 1);
                p.weather = "Dry".into();
                p.note = "Two\nlines".into();
            })
            .is_ok()
        );
        assert!(page(&|p| p.stages.clear()).is_err(), "no stage");
        assert!(
            page(&|p| p.stages = vec![StageRef::new(1, true); MAX_STAGE_PAGE_STAGES + 1]).is_err()
        );
        assert!(page(&|p| p.start = Some(MINUTES_IN_A_DAY)).is_err());
        assert!(
            page(&|p| p.weather = "two\nlines".into()).is_err(),
            "one line"
        );
        assert!(page(&|p| p.heading = "h".repeat(MAX_STAGE_HEADING_CHARS + 1)).is_err());
        let no_heading = page(&|p| p.heading.clear()).unwrap_err().to_string();
        assert!(
            no_heading.contains("stage page with no heading"),
            "the game never names the rally on a program's page: {no_heading}"
        );
        assert!(page(&|p| p.note = "n".repeat(MAX_STAGE_NOTE_CHARS + 1)).is_err());
        let answer_of = |escape| {
            answer(
                &GameScreen::StageDetails(StagePage::new(vec![StageRef::new(0, false)], "Cup")),
                escape,
                false,
                None,
            )
        };
        assert_eq!(answer_of(false), ScreenAnswer::Continue);
        assert_eq!(answer_of(true), ScreenAnswer::Back);
    }

    #[test]
    fn an_itinerary_has_named_stages_times_of_the_day_and_marks_a_stage() {
        let stage = |name: &str, metres, start| ItineraryRow::Stage {
            name: name.into(),
            metres,
            start,
        };
        let service = ItineraryRow::Service {
            name: String::new(),
            start: 540,
        };
        let itinerary = |rows: Vec<ItineraryRow>, marked: Option<u32>| {
            let mut itinerary = Itinerary::new(rows);
            itinerary.marked = marked;
            check(GameScreen::Itinerary(itinerary))
        };
        assert!(itinerary(vec![service.clone(), stage("One", 12_000, 600)], Some(1)).is_ok());
        assert!(itinerary(vec![stage("One", 0, 0)], None).is_ok());
        assert!(itinerary(Vec::new(), None).is_err(), "no row");
        assert!(itinerary(vec![service.clone(); MAX_ITINERARY_ROWS + 1], None).is_err());
        assert!(itinerary(vec![service.clone(); MAX_ITINERARY_ROWS], None).is_ok());
        assert!(itinerary(vec![stage("", 1, 1)], None).is_err(), "no name");
        assert!(itinerary(vec![stage("Far", MAX_ITINERARY_METRES + 1, 1)], None).is_err());
        assert!(itinerary(vec![stage("Late", 1, MINUTES_IN_A_DAY)], None).is_err());
        let why = itinerary(vec![service.clone(), stage("One", 1, 1)], Some(0)).unwrap_err();
        assert!(why.0.contains("service area"), "{why:?}");
        assert!(itinerary(vec![stage("One", 1, 1)], Some(1)).is_err());
        assert_eq!(
            answer(
                &GameScreen::Itinerary(Itinerary::new(vec![service])),
                false,
                false,
                None
            ),
            ScreenAnswer::Continue
        );
    }

    #[test]
    fn a_results_table_has_its_own_words_and_its_rows_in_order() {
        use rc2k_program::screen::ResultRow;
        let row = |time| ResultRow::new("Ann", 0, "game:4", time);
        let table = |rows: Vec<ResultRow>, edit: &dyn Fn(&mut ResultsTable)| {
            let mut table = ResultsTable::new("Results", "Cup rally", rows);
            edit(&mut table);
            check(GameScreen::Results(table))
        };
        let ordered = vec![
            row(ResultTime::Time(60_000)),
            row(ResultTime::Time(60_000)),
            row(ResultTime::Time(MAX_RESULT_TIME_MS)),
            row(ResultTime::Retired),
            row(ResultTime::NotFinished),
        ];
        assert!(table(ordered.clone(), &|_| {}).is_ok());
        assert!(table(ordered, &|t| t.subheading = "text:stage_line".into()).is_ok());
        assert!(table(vec![row(ResultTime::NotFinished)], &|_| {}).is_ok());
        let why = |rows, edit: &dyn Fn(&mut ResultsTable)| table(rows, edit).unwrap_err().0;
        let one = || vec![row(ResultTime::Time(1))];
        assert!(why(one(), &|t| t.title.clear()).contains("with no title"));
        assert!(why(one(), &|t| t.heading.clear()).contains("with no heading"));
        assert!(
            table(one(), &|t| t.subheading =
                "s".repeat(MAX_STAGE_HEADING_CHARS + 1))
            .is_err()
        );
        assert!(table(Vec::new(), &|_| {}).is_err(), "no row");
        assert!(
            table(
                vec![row(ResultTime::Retired); MAX_RESULTS_ROWS + 1],
                &|_| {}
            )
            .is_err()
        );
        assert!(table(vec![row(ResultTime::Retired); MAX_RESULTS_ROWS], &|_| {}).is_ok());
        assert!(
            table(one(), &|t| t.rows[0].name.clear()).is_err(),
            "no name"
        );
        assert!(why(one(), &|t| t.rows[0].nation = MAX_FLAG as u8 + 1).contains("nationality"));
        assert!(table(one(), &|t| t.rows[0].car = "Game 4".into()).is_err());
        assert!(table(vec![row(ResultTime::Time(MAX_RESULT_TIME_MS + 1))], &|_| {}).is_err());
        let slower_first = vec![row(ResultTime::Time(2)), row(ResultTime::Time(1))];
        assert!(why(slower_first, &|_| {}).contains("faster than the row before"));
        let untimed_first = vec![row(ResultTime::Retired), row(ResultTime::Time(1))];
        assert!(why(untimed_first.clone(), &|_| {}).contains("after a row without one"));
        // A points column: the rows in the program's order, the points within the game's.
        let points = |t: &mut ResultsTable| t.points_heading = Some("Points".into());
        assert!(table(untimed_first, &points).is_ok());
        assert!(
            table(
                vec![row(ResultTime::Time(2)), row(ResultTime::Time(1))],
                &points
            )
            .is_ok()
        );
        assert!(
            table(one(), &|t| {
                points(t);
                t.rows[0].points = MAX_RESULT_POINTS;
            })
            .is_ok()
        );
        assert!(
            why(one(), &|t| {
                points(t);
                t.rows[0].points = MAX_RESULT_POINTS + 1;
            })
            .contains("points")
        );
        assert!(
            why(one(), &|t| t.rows[0].points = MAX_RESULT_POINTS + 1).contains("points"),
            "points past the game's, shown or not"
        );
        assert!(why(one(), &|t| t.points_heading = Some(String::new())).contains("empty head"));
        assert!(
            table(one(), &|t| t.points_heading =
                Some("p".repeat(MAX_COLUMN_HEADING_CHARS + 1)))
            .is_err()
        );
        assert!(
            table(vec![row(ResultTime::Time(MAX_RESULT_TIME_MS + 1))], &points).is_err(),
            "a time past the game's, ranked or not"
        );
        assert_eq!(
            answer(
                &GameScreen::Results(ResultsTable::new("R", "H", one())),
                false,
                false,
                None
            ),
            ScreenAnswer::Continue
        );
    }

    #[test]
    fn a_result_page_has_its_own_words_and_figures_in_range() {
        let page = |edit: &dyn Fn(&mut PlayerResult)| {
            let mut result = PlayerResult::new("Result", "Cup rally", "Ann", 0, "game:4");
            result.time_ms = Some(61_230);
            result.top_speed_tenths_mph = Some(1_200);
            edit(&mut result);
            check(GameScreen::PlayerResult(result))
        };
        assert!(page(&|_| {}).is_ok());
        assert!(page(&|r| r.subheading = "text:stage_line".into()).is_ok());
        assert!(
            page(&|r| {
                r.time_ms = None;
                r.top_speed_tenths_mph = None;
            })
            .is_ok()
        );
        assert!(page(&|r| r.time_ms = Some(MAX_RESULT_TIME_MS)).is_ok());
        assert!(page(&|r| r.top_speed_tenths_mph = Some(MAX_TOP_SPEED)).is_ok());
        let why = |edit: &dyn Fn(&mut PlayerResult)| page(edit).unwrap_err().0;
        assert!(why(&|r| r.title.clear()).contains("with no title"));
        assert!(why(&|r| r.heading.clear()).contains("with no heading"));
        assert!(page(&|r| r.name.clear()).is_err(), "no name");
        assert!(page(&|r| r.subheading = "s".repeat(MAX_STAGE_HEADING_CHARS + 1)).is_err());
        assert!(why(&|r| r.nation = MAX_FLAG as u8 + 1).contains("nationality"));
        assert!(page(&|r| r.car = "Game 4".into()).is_err());
        assert!(why(&|r| r.time_ms = Some(MAX_RESULT_TIME_MS + 1)).contains("a time of"));
        assert!(why(&|r| r.top_speed_tenths_mph = Some(MAX_TOP_SPEED + 1)).contains("top speed"));
        let result = PlayerResult::new("R", "H", "Bo", 0, "game:0");
        assert_eq!(
            answer(&GameScreen::PlayerResult(result), false, false, None),
            ScreenAnswer::Continue
        );
    }

    #[test]
    fn the_players_results_have_their_own_words_and_their_rows_in_order() {
        use rc2k_program::screen::PlayersRow;
        let row = |time: Option<u32>| {
            let mut row = PlayersRow::new("Ann", 0, "game:4");
            row.time_ms = time;
            row
        };
        let table = |rows: Vec<PlayersRow>, edit: &dyn Fn(&mut PlayersTable)| {
            let mut table = PlayersTable::new("Results", "Cup rally", rows);
            edit(&mut table);
            check(GameScreen::PlayersResults(table))
        };
        let ordered = vec![
            row(Some(60_000)),
            row(Some(60_000)),
            row(Some(MAX_RESULT_TIME_MS)),
            row(None),
        ];
        assert!(table(ordered.clone(), &|_| {}).is_ok());
        assert!(
            table(ordered.clone(), &|t| t.points_heading =
                Some("Points".into()))
            .is_ok()
        );
        assert!(table(ordered, &|t| t.rows[0].points = MAX_RESULT_POINTS).is_ok());
        let why = |rows, edit: &dyn Fn(&mut PlayersTable)| table(rows, edit).unwrap_err().0;
        let one = || vec![row(Some(1))];
        assert!(why(one(), &|t| t.title.clear()).contains("with no title"));
        assert!(why(one(), &|t| t.heading.clear()).contains("with no heading"));
        assert!(why(one(), &|t| t.points_heading = Some(String::new())).contains("empty head"));
        assert!(
            table(one(), &|t| t.points_heading =
                Some("p".repeat(MAX_COLUMN_HEADING_CHARS + 1)))
            .is_err()
        );
        assert!(table(Vec::new(), &|_| {}).is_err(), "no row");
        assert!(table(vec![row(None); MAX_PLAYERS + 1], &|_| {}).is_err());
        assert!(table(vec![row(None); MAX_PLAYERS], &|_| {}).is_ok());
        assert!(
            table(one(), &|t| t.rows[0].name.clear()).is_err(),
            "no name"
        );
        assert!(why(one(), &|t| t.rows[0].nation = MAX_FLAG as u8 + 1).contains("nationality"));
        assert!(table(one(), &|t| t.rows[0].car = "Game 4".into()).is_err());
        assert!(why(one(), &|t| t.rows[0].points = MAX_RESULT_POINTS + 1).contains("points"));
        assert!(
            why(one(), &|t| t.rows[0].top_speed_tenths_mph =
                Some(MAX_TOP_SPEED + 1))
            .contains("top speed")
        );
        assert!(table(vec![row(Some(MAX_RESULT_TIME_MS + 1))], &|_| {}).is_err());
        let slower_first = vec![row(Some(2)), row(Some(1))];
        assert!(why(slower_first, &|_| {}).contains("faster than the row before"));
        let untimed_first = vec![row(None), row(Some(1))];
        assert!(why(untimed_first, &|_| {}).contains("after a row without one"));
        assert_eq!(
            answer(
                &GameScreen::PlayersResults(PlayersTable::new("R", "H", one())),
                false,
                false,
                None
            ),
            ScreenAnswer::Continue
        );
    }

    #[test]
    fn best_times_have_their_own_words_and_are_in_order() {
        use rc2k_program::screen::BestTimeRow;
        let row = |ms| BestTimeRow::new("Ann", 0, "game:4", ms);
        let table = |rows: Vec<BestTimeRow>, edit: &dyn Fn(&mut BestTimesTable)| {
            let mut table = BestTimesTable::new("Best times", "Cup rally", rows);
            edit(&mut table);
            check(GameScreen::BestTimes(table))
        };
        assert!(table(vec![row(1), row(1), row(MAX_RESULT_TIME_MS)], &|_| {}).is_ok());
        assert!(
            table(vec![row(0); MAX_BEST_TIMES], &|t| t.subheading =
                "Stage".into())
            .is_ok()
        );
        let why = |rows, edit: &dyn Fn(&mut BestTimesTable)| table(rows, edit).unwrap_err().0;
        assert!(why(vec![row(1)], &|t| t.title.clear()).contains("with no title"));
        assert!(why(vec![row(1)], &|t| t.heading.clear()).contains("with no heading"));
        assert!(table(Vec::new(), &|_| {}).is_err(), "no time");
        assert!(table(vec![row(0); MAX_BEST_TIMES + 1], &|_| {}).is_err());
        assert!(why(vec![row(2), row(1)], &|_| {}).contains("faster than the one before"));
        assert!(table(vec![row(MAX_RESULT_TIME_MS + 1)], &|_| {}).is_err());
        assert!(
            why(vec![row(1)], &|t| t.rows[0].nation = MAX_FLAG as u8 + 1).contains("nationality")
        );
        assert!(table(vec![row(1)], &|t| t.rows[0].car = "Game 4".into()).is_err());
        assert!(table(vec![row(1)], &|t| t.rows[0].name.clear()).is_err());
        assert_eq!(
            answer(
                &GameScreen::BestTimes(BestTimesTable::new("B", "H", vec![row(1)])),
                false,
                false,
                None
            ),
            ScreenAnswer::Continue
        );
    }

    #[test]
    fn best_scores_have_their_own_words_and_are_in_order() {
        use rc2k_program::screen::BestScoreRow;
        let row = |score| BestScoreRow::new("Ann", 0, "game:4", score);
        let table = |rows: Vec<BestScoreRow>, edit: &dyn Fn(&mut BestScoresTable)| {
            let mut table = BestScoresTable::new("Best scores", "Cup", rows);
            edit(&mut table);
            check(GameScreen::BestScores(table))
        };
        assert!(table(vec![row(MAX_BEST_SCORE), row(5), row(5), row(0)], &|_| {}).is_ok());
        assert!(
            table(vec![row(0); MAX_BEST_SCORE_ROWS], &|t| t.subheading =
                "Class A".into())
            .is_ok()
        );
        let why = |rows, edit: &dyn Fn(&mut BestScoresTable)| table(rows, edit).unwrap_err().0;
        assert!(why(vec![row(1)], &|t| t.title.clear()).contains("with no title"));
        assert!(why(vec![row(1)], &|t| t.heading.clear()).contains("with no heading"));
        assert!(table(Vec::new(), &|_| {}).is_err(), "no score");
        assert!(table(vec![row(0); MAX_BEST_SCORE_ROWS + 1], &|_| {}).is_err());
        assert!(why(vec![row(1), row(2)], &|_| {}).contains("higher than the one before"));
        assert!(why(vec![row(MAX_BEST_SCORE + 1)], &|_| {}).contains("the most is"));
        assert!(
            why(vec![row(1)], &|t| t.rows[0].nation = MAX_FLAG as u8 + 1).contains("nationality")
        );
        assert!(table(vec![row(1)], &|t| t.rows[0].car = "Game 4".into()).is_err());
        assert!(table(vec![row(1)], &|t| t.rows[0].name.clear()).is_err());
        assert_eq!(
            answer(
                &GameScreen::BestScores(BestScoresTable::new("B", "H", vec![row(1)])),
                false,
                false,
                None
            ),
            ScreenAnswer::Continue
        );
    }

    #[test]
    fn a_banner_has_words() {
        use rc2k_program::screen::Banner;
        assert!(check(GameScreen::Banner(Banner::new("Level lost"))).is_ok());
        let mut titled = Banner::new("text:lost");
        titled.title = "Arcade".into();
        assert!(check(GameScreen::Banner(titled)).is_ok());
        assert!(check(GameScreen::Banner(Banner::new(""))).is_err());
        assert!(
            check(GameScreen::Banner(Banner::new(
                "w".repeat(MAX_BANNER_CHARS + 1)
            )))
            .is_err()
        );
        assert!(
            check(GameScreen::Banner(Banner::new(
                "w".repeat(MAX_BANNER_CHARS)
            )))
            .is_ok()
        );
        let two = |second: String| {
            let mut banner = Banner::new("Level lost");
            banner.second_line = second;
            check(GameScreen::Banner(banner))
        };
        assert!(two("Better luck next time".into()).is_ok());
        assert!(two("text:comfort".into()).is_ok());
        assert!(two("w".repeat(MAX_BANNER_CHARS)).is_ok());
        assert!(two("w".repeat(MAX_BANNER_CHARS + 1)).is_err());
        assert!(two("a\nb".into()).is_err(), "a line has no line break");
        assert_eq!(
            answer(&GameScreen::Banner(Banner::new("w")), true, false, None),
            ScreenAnswer::Back
        );
    }

    #[test]
    fn a_review_names_its_title_and_its_way_out_and_its_next_item_when_it_has_one() {
        let review = |title: &str, leave: &str, next: Option<&str>| {
            let mut review = Review::new(title, leave);
            review.next = next.map(str::to_owned);
            check(GameScreen::Review(review))
        };
        assert!(review("Review", "Main menu", None).is_ok());
        assert!(review("Review", "Main menu", Some("Next stage")).is_ok());
        assert!(review("", "Main menu", None).is_err(), "no title");
        assert!(review("Review", "", None).is_err(), "no way out");
        assert!(
            review("Review", "Main menu", Some("")).is_err(),
            "an empty next"
        );
        let long = "x".repeat(MAX_REVIEW_ITEM_CHARS + 1);
        assert!(review("Review", &long, None).is_err());
        assert!(review("Review", "Main menu", Some(&long)).is_err());
        assert!(review("Review", &"x".repeat(MAX_REVIEW_ITEM_CHARS), None).is_ok());
        assert!(
            review("Review", "two\nlines", None).is_err(),
            "one line only"
        );
        // A key may be longer than the words, up to its own limit.
        let key = format!("text:{}", "k".repeat(MAX_SCREEN_TEXT_KEY_CHARS - 5));
        assert!(review("Review", &key, Some(&key)).is_ok());
    }

    #[test]
    fn a_review_answers_continue_for_its_next_item_and_leave_for_its_way_out() {
        let review = GameScreen::Review(Review::new("Review", "Main menu"));
        assert_eq!(answer(&review, false, false, None), ScreenAnswer::Continue);
        assert_eq!(
            answer(&review, false, false, Some(ScreenAnswer::Leave)),
            ScreenAnswer::Leave
        );
        assert_eq!(answer(&review, true, false, None), ScreenAnswer::Back);
    }

    #[test]
    fn a_title_is_shown_in_capitals() {
        assert_eq!(shown_title("Welcome à Wales"), "WELCOME À WALES");
    }
}
