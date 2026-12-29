//! A game screen a mod's program shows (`ShowScreen`): the game's own screen runs with the
//! program's words, picture or offer in place of the game's. The question is the "leave?"
//! question's screen (`menu::leave_question_loop`); the picture is the welcome screen
//! (`menu::welcome_loop`), with no speech and no question on Escape; the players are the single
//! rally's ring of helmets with the program's numbers only (and its split screen items when the
//! program offers them); the ring is the rally modes menu with
//! the program's items in place of the game's objects and the mods' entries; the stage choice is the
//! single rally's, its rally row turning through the program's rallies; the stage page is the
//! championship's page before a stage (one stage) or the service area's stage page (several, its
//! arrows turning through them), with the program's stages and texts; the itinerary is the
//! championship's list of a rally's stages, with the program's rows; the results table is the
//! championship's overall results of a rally, with the program's lines and rows, paged as the
//! game's own; the driver's result page is the single rally's result after its stage, with the
//! program's lines and driver; the banner is the arcade's lost level, with the program's words;
//! the players' results are the time trial's results (or, with a points column, the single
//! rally's of three or four players), with the program's lines and rows; the best times are the
//! time trial's best times, and the best scores the championship's overall best scores, with the
//! program's lines and rows; the review is the single rally's review menu, its first item the
//! program's next (or none) and its last the program's way out, its replay items acting on the
//! last race only when the program started it.
//! While one is open the screen's own title is blank, and `DrawProgramScreen` draws
//! the program's title, the mod's line ("mod: <name>") and the question's words. With none open
//! the screens are as they always were.
//!
//! The program's half (checking the spec, reading the picture, telling the program the answer) is
//! `programs::screens`.

use crate::errors::Refused;
use crate::menu::event_store::EventWord;
use crate::menu::menus_store::LabelList;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_items_store::slot;
use crate::menu::screen_loop::{Entry, run_screen};
use crate::owners::Owners;
use rc2k_core::gfx::big_picture::BigPicture;
use rc2k_core::menu::mode_ring::ENTRY_ITEM;
use rc2k_core::menu::places::Row;
use rc2k_core::menu::program_choices::{
    ChoiceRally, choice_sub, chosen_stage, players_items, seats_choice, seats_offered, step_rally,
};
use rc2k_core::menu::starters::Seats;
use rc2k_program::screen::ScreenAnswer;
use std::sync::{Arc, Mutex, MutexGuard};

/// What the screen shows, the program's texts in the player's language.
#[derive(Clone)]
pub enum Shown {
    /// The question's screen: its words, in the middle.
    Question { text: String },
    /// The welcome screen: the picture, over the whole screen, and the stream key of the speech
    /// it plays as it opens.
    Picture {
        picture: Arc<BigPicture>,
        speech: Option<u32>,
    },
    /// The single rally's players: the numbers of players in turn from `fewest` to `most`, and
    /// on one split screen too when `split`.
    Players { fewest: u8, most: u8, split: bool },
    /// The rally modes menu's ring with the program's items alone (`rows`, the objects checked),
    /// `start` in front; `models` the menu's own models, kept from before the items were checked.
    Ring {
        rows: Vec<Row>,
        start: usize,
        models: crate::menu::ring_models::Kept,
    },
    /// The single rally's stage choice with the program's rallies.
    Stage(StageOffer),
    /// The stage page with the program's stages and texts: the next stage's page for one stage,
    /// the service area's stage page, turning through them, for more.
    StagePage(StagePageOffer),
    /// The itinerary with the program's rows.
    Itinerary(rc2k_program::screen::Itinerary),
    /// The results table with the program's lines and rows.
    Results(ResultsOffer),
    /// The driver's result page with the program's lines and driver.
    PlayerResult(PlayerResultOffer),
    /// The banner with the program's words: its line and its second line (empty: none).
    Banner { text: String, second_line: String },
    /// The players' results with the program's lines and rows.
    PlayersResults(PlayersOffer),
    /// The best times with the program's lines and rows.
    BestTimes(BestTimesOffer),
    /// The best scores with the program's lines and rows.
    BestScores(BestScoresOffer),
    /// The review menu with the program's items.
    Review(ReviewOffer),
}

/// A program's review menu: the labels of its next item (none: no such item) and of its leaving
/// item, in the player's language and cut to their length, and whether the last race driven is
/// one the program started (its replay items act on it only then).
#[derive(Clone)]
pub struct ReviewOffer {
    pub next: Option<String>,
    pub leave: String,
    pub own_race: bool,
}

/// A program's best scores (its texts in the player's language) and the sprite number of each of
/// its rows' cars, in the rows' order.
#[derive(Clone)]
pub struct BestScoresOffer {
    pub table: rc2k_program::screen::BestScoresTable,
    pub cars: Vec<u32>,
}

/// A program's best times (its texts in the player's language) and the sprite number of each of
/// its rows' cars, in the rows' order.
#[derive(Clone)]
pub struct BestTimesOffer {
    pub table: rc2k_program::screen::BestTimesTable,
    pub cars: Vec<u32>,
}

/// A program's players' results (its texts in the player's language) and the sprite number of
/// each of its rows' cars, in the rows' order.
#[derive(Clone)]
pub struct PlayersOffer {
    pub table: rc2k_program::screen::PlayersTable,
    pub cars: Vec<u32>,
}

/// A program's result page of one driver (its texts in the player's language) and the sprite
/// number of its car.
#[derive(Clone)]
pub struct PlayerResultOffer {
    pub result: rc2k_program::screen::PlayerResult,
    pub car: u32,
}

/// A program's results table (its texts in the player's language) and the sprite number of each
/// of its rows' cars, in the rows' order.
#[derive(Clone)]
pub struct ResultsOffer {
    pub table: rc2k_program::screen::ResultsTable,
    pub cars: Vec<u32>,
}

/// A stage of a program's stage page, where the stage choice has it: its set (`group`), its rally
/// in the set (`sub`) and its number in the rally (from 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageStage {
    pub group: u32,
    pub sub: u32,
    pub number: u32,
}

/// A program's stage page: its stages, in its order, and its texts in the player's language (the
/// heading always its own; the other texts, empty: the stage's own).
#[derive(Clone)]
pub struct StagePageOffer {
    pub stages: Vec<PageStage>,
    pub heading: String,
    /// The start, in minutes after midnight.
    pub start: Option<u32>,
    pub weather: String,
    pub note: String,
    pub records: bool,
}

/// A program's stage choice: its rallies, in its order, and whether the stages may be driven the
/// other way.
#[derive(Clone)]
pub struct StageOffer {
    pub rallies: Vec<ChoiceRally>,
    pub backwards: bool,
}

/// The screen that is open.
#[derive(Clone)]
struct Open {
    /// The mod's name, for the line that says whose the screen is.
    mod_name: String,
    /// The title for the title bar; empty for none.
    title: String,
    shown: Shown,
    /// What the player took on a choice, when the screen is left by taking it.
    taken: Option<ScreenAnswer>,
    /// The stage choice's rally shown, by its place in the offer.
    rally: usize,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open_screen() -> MutexGuard<'static, Option<Open>> {
    OPEN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What the screen's title, its words and the mod's line are, while one is open.
pub struct View {
    pub mod_name: String,
    pub title: String,
    /// The question's words; none on the other screens.
    pub question: Option<String>,
    /// The mod's line stands at the top left: the stage choice has its first row, and the stage
    /// page, the itinerary and the result pages their heading, where the line stands on the
    /// other screens.
    pub mod_line_left: bool,
}

pub fn view() -> Option<View> {
    open_screen().as_ref().map(|open| View {
        mod_name: open.mod_name.clone(),
        title: open.title.clone(),
        question: match &open.shown {
            Shown::Question { text } => Some(text.clone()),
            _ => None,
        },
        mod_line_left: matches!(
            open.shown,
            Shown::Stage(_)
                | Shown::StagePage(_)
                | Shown::Itinerary(_)
                | Shown::Results(_)
                | Shown::PlayerResult(_)
                | Shown::PlayersResults(_)
                | Shown::BestTimes(_)
                | Shown::BestScores(_)
                | Shown::Review(_)
        ),
    })
}

/// Whether a program's screen is open: its screen then has none of the game's speech (only the
/// program's, `speech`), and Escape leaves it with no question.
pub fn is_open() -> bool {
    open_screen().is_some()
}

/// The program's picture, when a picture screen is open.
pub fn picture() -> Option<Arc<BigPicture>> {
    match &open_screen().as_ref()?.shown {
        Shown::Picture { picture, .. } => Some(picture.clone()),
        _ => None,
    }
}

/// The stream key of the program's speech, when a picture screen that has one is open.
pub fn speech() -> Option<u32> {
    match &open_screen().as_ref()?.shown {
        Shown::Picture { speech, .. } => *speech,
        _ => None,
    }
}

/// The screen is left with `answer` taken (the menus' way back, as Enter on the game's own
/// choices goes on).
fn take(o: Owners<'static>, answer: ScreenAnswer) {
    if let Some(open) = open_screen().as_mut() {
        open.taken = Some(answer);
    }
    crate::menu::go_back::go_back(o.menus);
}

// ---- The players ----

/// The players' items shown, when a program's choice of players is open.
pub fn players_items_shown() -> Option<Vec<u32>> {
    match open_screen().as_ref()?.shown {
        Shown::Players {
            fewest,
            most,
            split,
        } => Some(players_items(fewest, most, split)),
        _ => None,
    }
}

/// Whether the single rally's players' item of `seats` is left out: a program's choice of players
/// is open and does not offer it.
pub fn seats_hidden(seats: Seats) -> bool {
    match open_screen().as_ref().map(|open| &open.shown) {
        Some(Shown::Players {
            fewest,
            most,
            split,
        }) => !seats_offered(seats, *fewest, *most, *split),
        _ => false,
    }
}

/// Enter on a players' item of the single rally while a program's choice of players is open: the
/// number of players is taken and the screen left. False when no such choice is open (the item
/// starts the game's single rally).
pub fn players_taken(o: Owners<'static>, seats: Seats) -> bool {
    let open = matches!(
        open_screen().as_ref().map(|open| &open.shown),
        Some(Shown::Players { .. })
    );
    if !open {
        return false;
    }
    let answer = match seats_choice(seats) {
        (count, true) => ScreenAnswer::SplitScreen(count),
        (count, false) => ScreenAnswer::Count(count),
    };
    take(o, answer);
    true
}

// ---- The ring ----

/// Whether a program's own ring is open on the rally modes menu.
pub fn ring_open() -> bool {
    matches!(
        open_screen().as_ref().map(|open| &open.shown),
        Some(Shown::Ring { .. })
    )
}

/// How many of the game's objects stand on the rally modes menu's ring before the programs'
/// entries: none on a program's own ring, the game's five otherwise.
pub fn ring_game_objects() -> u32 {
    if ring_open() {
        0
    } else {
        rc2k_core::menu::places::RALLY_MODES.len() as u32
    }
}

/// Enter on the item `index` of a program's own ring: the item is taken and the screen left.
pub fn ring_picked(o: Owners<'static>, index: usize) {
    take(o, ScreenAnswer::Index(index as u32));
}

// ---- The stage choice ----

/// Whether a program's stage choice is open.
pub fn stage_choice_open() -> bool {
    matches!(
        open_screen().as_ref().map(|open| &open.shown),
        Some(Shown::Stage(_))
    )
}

/// The stage choice's rally, set and stage made those of the program's rally `k` in the set
/// `group`, its stage number kept within the rally's stages.
fn show_choice_rally(o: Owners<'static>, rally: &ChoiceRally, group: u32) {
    let event = &o.menus.screens.event;
    EventWord::StageGroup.set(event, group);
    EventWord::StageSub.set(event, choice_sub(rally.at, group));
    let number = EventWord::StageNumber.get(event);
    EventWord::StageNumber.set(
        event,
        rc2k_core::menu::steps::stage_number_within(number, rally.stages.len() as u32),
    );
}

/// Left or right on the stage choice's rally row while a program's choice is open: the program's
/// rally after or before, round the ends; then the map is drawn again.
pub fn step_choice_rally(o: Owners<'static>, right: bool) -> Result<(), Refused> {
    let (rally, group) = {
        let mut open = open_screen();
        let Some(Open {
            shown: Shown::Stage(offer),
            rally,
            ..
        }) = open.as_mut()
        else {
            return Ok(());
        };
        *rally = step_rally(*rally, offer.rallies.len(), right);
        (
            offer.rallies[*rally].clone(),
            EventWord::StageGroup.get(&o.menus.screens.event),
        )
    };
    show_choice_rally(o, &rally, group);
    crate::menu::stage_choice::draw_stage_map(o)
}

/// Left or right on the stage choice's set row while a program's choice is open: the other set,
/// the same rally of the program's; the closed sound when the program keeps its stages the way
/// their rallies list them.
pub fn switch_choice_set(o: Owners<'static>) -> Result<(), Refused> {
    let rally = {
        let open = open_screen();
        let Some(Open {
            shown: Shown::Stage(offer),
            rally,
            ..
        }) = open.as_ref()
        else {
            return Ok(());
        };
        offer.backwards.then(|| offer.rallies[*rally].clone())
    };
    let Some(rally) = rally else {
        crate::sound::play_menu_sound::play_menu_sound(
            o.sound,
            o.audio,
            o.menus,
            &o.system.session.picture_clock,
            rc2k_core::menu::arcade::CLOSED_SOUND,
        );
        return Ok(());
    };
    let group = EventWord::StageGroup.get(&o.menus.screens.event) ^ 1;
    show_choice_rally(o, &rally, group);
    crate::menu::stage_choice::draw_stage_map(o)
}

/// Enter on the stage choice while a program's choice is open: the stage shown is taken and the
/// screen left. False when no such choice is open.
pub fn stage_taken(o: Owners<'static>) -> bool {
    let stage = {
        let open = open_screen();
        let Some(Open {
            shown: Shown::Stage(offer),
            rally,
            ..
        }) = open.as_ref()
        else {
            return false;
        };
        let event = o.menus.screens.event.read();
        chosen_stage(
            &offer.rallies[*rally],
            event.stage.group,
            event.stage.number,
        )
    };
    match stage {
        Some(stage) => take(o, ScreenAnswer::Stage(stage)),
        None => crate::menu::go_back::go_back(o.menus),
    }
    true
}

// ---- The stage page, the itinerary and the result pages ----

/// The program's stage page, when one is open: the stage at `index` among its stages (the page
/// turned to, kept in `event.stage_in_section` while the page is open) and the page's texts.
pub fn stage_page(index: u32) -> Option<(PageStage, StagePageOffer)> {
    match &open_screen().as_ref()?.shown {
        Shown::StagePage(offer) => {
            let stage = *offer.stages.get(index as usize)?;
            Some((stage, offer.clone()))
        }
        _ => None,
    }
}

/// How many stages the program's stage page turns through, when one is open.
pub fn stage_page_count() -> Option<u32> {
    match &open_screen().as_ref()?.shown {
        Shown::StagePage(offer) => Some(offer.stages.len() as u32),
        _ => None,
    }
}

/// The record of a stage of a program's stage page: the stage choice's.
pub fn page_record(
    stages: &crate::records::stages_store::StageTables,
    stage: PageStage,
) -> Result<crate::records::stages_store::RecordRef, crate::errors::BadInput> {
    crate::records::stages_store::row(
        stages,
        stages.group_event_table(stage.group, stage.sub)?,
        stage.number,
    )
}

/// The program's itinerary, when one is open.
pub fn itinerary() -> Option<rc2k_program::screen::Itinerary> {
    match &open_screen().as_ref()?.shown {
        Shown::Itinerary(itinerary) => Some(itinerary.clone()),
        _ => None,
    }
}

/// The program's results table, when one is open.
pub fn results() -> Option<ResultsOffer> {
    match &open_screen().as_ref()?.shown {
        Shown::Results(offer) => Some(offer.clone()),
        _ => None,
    }
}

/// The program's result page of one driver, when one is open.
pub fn player_result() -> Option<PlayerResultOffer> {
    match &open_screen().as_ref()?.shown {
        Shown::PlayerResult(offer) => Some(offer.clone()),
        _ => None,
    }
}

/// The program's players' results, when they are open.
pub fn players_results() -> Option<PlayersOffer> {
    match &open_screen().as_ref()?.shown {
        Shown::PlayersResults(offer) => Some(offer.clone()),
        _ => None,
    }
}

/// The program's best times, when they are open.
pub fn best_times() -> Option<BestTimesOffer> {
    match &open_screen().as_ref()?.shown {
        Shown::BestTimes(offer) => Some(offer.clone()),
        _ => None,
    }
}

/// The program's best scores, when they are open.
pub fn best_scores() -> Option<BestScoresOffer> {
    match &open_screen().as_ref()?.shown {
        Shown::BestScores(offer) => Some(offer.clone()),
        _ => None,
    }
}

// ---- The review ----

/// The program's review, when one is open.
fn review() -> Option<ReviewOffer> {
    match &open_screen().as_ref()?.shown {
        Shown::Review(offer) => Some(offer.clone()),
        _ => None,
    }
}

/// The words of a text of the open program screen (`strings::own::PROGRAM_SCREEN_FIRST ..`), in
/// the game's bytes; nothing when no screen that has it is open.
pub fn item_text(id: u32) -> Vec<u8> {
    use rc2k_core::strings::own::{PROGRAM_REVIEW_LEAVE, PROGRAM_REVIEW_NEXT};
    let words = review().and_then(|offer| match id {
        PROGRAM_REVIEW_NEXT => offer.next,
        PROGRAM_REVIEW_LEAVE => Some(offer.leave),
        _ => None,
    });
    words.map_or_else(Vec::new, |words| {
        rc2k_core::strings::letters::bytes_of(&words)
    })
}

/// Whether `item` is the review menu's first item (the game's "choose another stage") while a
/// program's review with no next race is open: it is then left out of the menu.
pub fn review_item_hidden(item: &rc2k_core::menu::tables::MenuItem) -> bool {
    if review().is_none_or(|offer| offer.next.is_some()) {
        return false;
    }
    crate::menu::menus_store::MenuHandle::SINGLE_RALLY_REVIEW
        .fixed_item(REVIEW_NEXT_ITEM)
        .is_some_and(|next| std::ptr::eq(next, item))
}

/// Enter on the review's leaving item ("main menu") while a program's review is open: the review is
/// left with `Leave`, without the game's question. False when no such review is open (the game
/// asks whether to leave).
pub fn review_left(o: Owners<'static>) -> bool {
    if review().is_none() {
        return false;
    }
    take(o, ScreenAnswer::Leave);
    true
}

/// Enter on a replay item of the review while a program's review is open whose program did not
/// start the last race driven: the replay is not the program's to offer, and the item does what the
/// game's own "view replay" does with no replay (a short pause, then the "closed" sound). False when the item may
/// go on (no program's review is open, or the last race is the program's).
pub fn review_replay_refused(o: Owners<'static>) -> bool {
    if review().is_none_or(|offer| offer.own_race) {
        return false;
    }
    crate::system::pause::pause_keeping_key(o, NO_REPLAY_PAUSE_MS);
    crate::sound::play_menu_sound::play_menu_sound(
        o.sound,
        o.audio,
        o.menus,
        &o.system.session.picture_clock,
        NO_REPLAY_SOUND,
    );
    true
}

/// The program's banner's line and second line (empty: none), when one is open.
pub fn banner() -> Option<(String, String)> {
    match &open_screen().as_ref()?.shown {
        Shown::Banner { text, second_line } => Some((text.clone(), second_line.clone())),
        _ => None,
    }
}

// ---- Running a screen ----

/// The review menu's first item (the game's "choose another stage") and its last ("main menu").
const REVIEW_NEXT_ITEM: u32 = 1;
const REVIEW_LEAVE_ITEM: u32 = 5;
/// What the review's replay items do with no replay: the pause (in milliseconds) and the menu's
/// sound after it, as `menu::replay_items` does.
const NO_REPLAY_PAUSE_MS: u32 = 500;
const NO_REPLAY_SOUND: u32 = 8;

/// The screen's own title (a label of the menus' tables) blank while the program's screen is open,
/// and the screen closed, however it ended.
struct Closing {
    label: &'static LabelList,
    string: u32,
}

impl Drop for Closing {
    fn drop(&mut self) {
        self.label.set(crate::menu::menus_store::LabelData {
            string: self.string,
            ..self.label.get()
        });
        *open_screen() = None;
    }
}

/// How the player left the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Left {
    /// With Escape.
    pub by_escape: bool,
    /// With the answer yes chosen (a question).
    pub said_yes: bool,
    /// What was taken on a choice, if the screen was left by taking something.
    pub taken: Option<ScreenAnswer>,
}

/// What a choice screen changes of the game's own memory of that screen (the item last chosen,
/// the stage shown, the rally modes' entries), kept to be put back when it is left, so that the
/// game's own screen opens later as the player left it.
enum KeptChoice {
    None,
    Players {
        item: u32,
    },
    Ring {
        item: u32,
        front: usize,
        rows: Vec<Row>,
        models: crate::menu::ring_models::Kept,
    },
    Stage {
        item: u32,
        group: u32,
        sub: u32,
        number: u32,
        map: rc2k_core::menu::event::MapStage,
    },
    StagePage {
        stage_in_section: u32,
        page: u32,
        pages: u32,
        first_on_page: u32,
        map: rc2k_core::menu::event::MapStage,
    },
    Results {
        item: u32,
        rows: crate::menu::champ_store::ResultRows,
        champ_row: u32,
        caption: Box<[u8; 0x100]>,
    },
    /// The item chosen last and the two items' own texts (the program's are put in their place).
    Review {
        item: u32,
        next: u32,
        leave: u32,
    },
}

impl KeptChoice {
    /// What the screen of `shown` changes is kept, and the screen made ready for it.
    fn begin(o: Owners<'static>, shown: &Shown) -> KeptChoice {
        let screens = &o.menus.screens;
        match shown {
            Shown::Question { .. }
            | Shown::Picture { .. }
            | Shown::Itinerary(_)
            | Shown::PlayerResult(_)
            | Shown::PlayersResults(_)
            | Shown::BestTimes(_)
            | Shown::BestScores(_)
            | Shown::Banner { .. } => KeptChoice::None,
            Shown::Review(offer) => {
                use rc2k_core::strings::own::{PROGRAM_REVIEW_LEAVE, PROGRAM_REVIEW_NEXT};
                let tables = &o.menus.tables.menus;
                let menu = tables.single_rally_review.id();
                let string = |n: u32, own: u32| {
                    menu.item(tables, n).map_or(own, |item| {
                        let kept = item.string_id().get();
                        item.string_id().set(own);
                        kept
                    })
                };
                let kept = KeptChoice::Review {
                    item: screens.items.current(slot::SINGLE_RALLY_REVIEW),
                    next: string(REVIEW_NEXT_ITEM, PROGRAM_REVIEW_NEXT),
                    leave: string(REVIEW_LEAVE_ITEM, PROGRAM_REVIEW_LEAVE),
                };
                // The review opens on its first item: the next, or with none "watch the replay".
                let first = if offer.next.is_some() {
                    REVIEW_NEXT_ITEM
                } else {
                    REVIEW_NEXT_ITEM + 1
                };
                screens.items.set_current(slot::SINGLE_RALLY_REVIEW, first);
                kept
            }
            Shown::StagePage(_) => {
                let mut event = screens.event.write();
                let kept = KeptChoice::StagePage {
                    stage_in_section: event.stage_in_section,
                    page: event.stage.page,
                    pages: event.stage.pages,
                    first_on_page: event.stage.first_on_page,
                    map: o.menus.play.champ_view.read().stage_mode,
                };
                // The page opens at the program's first stage.
                event.stage_in_section = 0;
                event.stage.page = 0;
                kept
            }
            Shown::Results(offer) => {
                let champ = &o.menus.play.champ_view;
                let kept = KeptChoice::Results {
                    item: screens.items.current(slot::OVERALL_RALLY_RESULTS),
                    rows: champ.read().rows,
                    champ_row: screens.loop_flags.read().champ_row,
                    caption: Box::new(o.menus.text_buffers.caption.read()),
                };
                // The table opens on its marked page, at "continue", as the game's own results.
                {
                    let mut champ = champ.write();
                    champ.rows.count = offer.table.rows.len() as u32;
                    champ.rows.first_row =
                        rc2k_core::screens::results_pages::program_first_row(&offer.table);
                }
                screens.items.set_current(slot::OVERALL_RALLY_RESULTS, 1);
                kept
            }
            Shown::Players {
                fewest,
                most,
                split,
            } => {
                let item = screens.items.current(slot::SIMPLE_SELECT_PLAYERS);
                let first = players_items(*fewest, *most, *split)[0];
                screens
                    .items
                    .set_current(slot::SIMPLE_SELECT_PLAYERS, first);
                KeptChoice::Players { item }
            }
            Shown::Ring {
                rows,
                start,
                models,
            } => {
                let item = screens.items.current(slot::START_RALLY);
                let front = crate::menu::rally_modes::front();
                let kept_rows = crate::programs::menus::swap_rally_mode_rows(rows.clone());
                let models = models.clone();
                screens.items.set_current(slot::START_RALLY, ENTRY_ITEM);
                crate::menu::rally_modes::stand_for(*start);
                KeptChoice::Ring {
                    item,
                    front,
                    rows: kept_rows,
                    models,
                }
            }
            Shown::Stage(offer) => {
                let event = screens.event.read();
                let kept = KeptChoice::Stage {
                    item: screens.items.current(slot::SELECT_STAGE),
                    group: event.stage.group,
                    sub: event.stage.sub,
                    number: event.stage.number,
                    map: o.menus.play.champ_view.read().stage_mode,
                };
                EventWord::StageNumber.set(&screens.event, 1);
                show_choice_rally(o, &offer.rallies[0], 0);
                screens.items.set_current(slot::SELECT_STAGE, 2);
                kept
            }
        }
    }

    /// What was kept is put back.
    fn put_back(self, o: Owners<'static>) -> Result<(), Refused> {
        let screens = &o.menus.screens;
        match self {
            KeptChoice::None => {}
            KeptChoice::Players { item } => {
                screens.items.set_current(slot::SIMPLE_SELECT_PLAYERS, item);
            }
            KeptChoice::Ring {
                item,
                front,
                rows,
                models,
            } => {
                screens.items.set_current(slot::START_RALLY, item);
                crate::menu::rally_modes::stand_for(front);
                crate::programs::menus::swap_rally_mode_rows(rows);
                crate::menu::ring_models::put_back(o, models)?;
            }
            KeptChoice::Stage {
                item,
                group,
                sub,
                number,
                map,
            } => {
                screens.items.set_current(slot::SELECT_STAGE, item);
                EventWord::StageGroup.set(&screens.event, group);
                EventWord::StageSub.set(&screens.event, sub);
                EventWord::StageNumber.set(&screens.event, number);
                o.menus.play.champ_view.write().stage_mode = map;
            }
            KeptChoice::StagePage {
                stage_in_section,
                page,
                pages,
                first_on_page,
                map,
            } => {
                let mut event = screens.event.write();
                event.stage_in_section = stage_in_section;
                event.stage.page = page;
                event.stage.pages = pages;
                event.stage.first_on_page = first_on_page;
                o.menus.play.champ_view.write().stage_mode = map;
            }
            KeptChoice::Results {
                item,
                rows,
                champ_row,
                caption,
            } => {
                screens.items.set_current(slot::OVERALL_RALLY_RESULTS, item);
                o.menus.play.champ_view.write().rows = rows;
                screens.loop_flags.write().champ_row = champ_row;
                o.menus.text_buffers.caption.write(&caption);
            }
            KeptChoice::Review { item, next, leave } => {
                screens.items.set_current(slot::SINGLE_RALLY_REVIEW, item);
                let tables = &o.menus.tables.menus;
                let menu = tables.single_rally_review.id();
                for (n, string) in [(REVIEW_NEXT_ITEM, next), (REVIEW_LEAVE_ITEM, leave)] {
                    menu.item(tables, n)?.string_id().set(string);
                }
            }
        }
        Ok(())
    }
}

/// Runs the screen that shows `shown` with `title` (empty: none) for the mod `mod_name`; how the
/// player left it. The question, the leaving switches, the Escape flag and the event's end flag of
/// the screen it is shown from are put back as they were, and what a choice screen changes of the
/// game's own memory of it, so that the screen under it goes on as if nothing had run.
pub fn show(
    o: Owners<'static>,
    mod_name: &str,
    title: &str,
    shown: Shown,
) -> Result<Left, Refused> {
    let menus = o.menus;
    let labels = &menus.tables.menus.labels;
    let (id, label) = match &shown {
        Shown::Question { .. } => (ScreenId::LeaveQuestion, &labels.leave_question_labels),
        Shown::Picture { .. } => (ScreenId::Welcome, &labels.welcome_labels),
        Shown::Players { .. } => (
            ScreenId::SimpleSelectPlayers,
            &labels.simple_select_players_labels,
        ),
        Shown::Ring { .. } => (ScreenId::StartRally, &labels.start_rally_labels),
        Shown::Stage(_) => (ScreenId::SelectStage, &labels.select_stage_labels),
        Shown::StagePage(StagePageOffer { stages, .. }) if stages.len() == 1 => {
            (ScreenId::NextStage, &labels.next_stage_labels)
        }
        Shown::StagePage(_) => (ScreenId::ViewStage, &labels.view_stage_labels),
        Shown::Itinerary(_) => (ScreenId::RallyStages, &labels.rally_stages_labels),
        Shown::Results(_) => (
            ScreenId::OverallRallyResults,
            &labels.overall_rally_results_labels,
        ),
        Shown::PlayerResult(_) => (ScreenId::StageResult, &labels.stage_result_labels),
        Shown::Banner { .. } => (
            ScreenId::ArcadeLevelEndResults,
            &labels.arcade_level_end_results_labels,
        ),
        Shown::PlayersResults(offer) if offer.table.points_heading.is_some() => (
            ScreenId::SingleRallyThreeFourResults,
            &labels.single_rally_three_four_results_labels,
        ),
        Shown::PlayersResults(_) => (
            ScreenId::TimeTrialResults,
            &labels.time_trial_results_labels,
        ),
        Shown::BestTimes(_) => (
            ScreenId::TimeTrialBestTimes,
            &labels.time_trial_best_times_labels,
        ),
        Shown::BestScores(_) => (
            ScreenId::BestOverallScores,
            &labels.best_overall_scores_labels,
        ),
        Shown::Review(_) => (
            ScreenId::SingleRallyReview,
            &labels.single_rally_review_labels,
        ),
    };
    let label: &'static LabelList = label;
    let kept_choice = KeptChoice::begin(o, &shown);
    *open_screen() = Some(Open {
        mod_name: mod_name.to_owned(),
        title: title.to_owned(),
        shown,
        taken: None,
        rally: 0,
    });
    let closing = Closing {
        label,
        string: label.get().string,
    };
    label.set(crate::menu::menus_store::LabelData {
        string: rc2k_core::strings::own::id::BLANK,
        ..label.get()
    });
    // A page the screen was asked from is still open under it: the screen has the keys.
    let _handed_over = crate::menu::advanced_items::HandedOver::begin();
    let before = crate::menu::leaving::Kept::take(menus);
    let event_over = menus.screens.event.read().event_over;
    crate::menu::leaving::begin_question(menus);
    let ran = run_screen(id, &Entry::new(o));
    let left = Left {
        by_escape: menus.tables.captions.read().left_by_key,
        said_yes: menus.tables.pages.read().said_yes,
        taken: open_screen().as_ref().and_then(|open| open.taken),
    };
    before.put_back(menus);
    menus.screens.event.write().event_over = event_over;
    drop(closing);
    kept_choice.put_back(o)?;
    ran?;
    Ok(left)
}

/// The whole screen the menus draw on, 800 by 600: a picture screen's picture fills it.
const WHOLE_SCREEN: (u32, u32, u32, u32) = (0, 0, 800, 600);

/// The background of a mod's picture screen: the game's own menus' background, the program's
/// picture over the whole of it, and the title bar over that, as the welcome screen lays its
/// rally's picture. A background the game cannot load is the welcome's fatal error.
pub fn load_picture(o: Owners<'static>) -> Result<(), Refused> {
    let menus = o.menus;
    let Some(picture) = picture() else {
        return Ok(());
    };
    let lay = |gfx: &crate::gfx::owner::Gfx| {
        crate::menu::page_pictures::lay_box(gfx, &picture, WHOLE_SCREEN)
    };
    if crate::gfx::load_picture_with_overlay::load_picture_under_overlay_in(
        &menus.texts.leave_question_picture,
        &menus.texts.titlebar_png,
        &lay,
        o.gfx,
        o.system,
        o.strings,
    )? {
        return Err(crate::errors::FatalError {
            code: 0x8071_2345,
            message: "",
        }
        .into());
    }
    crate::gfx::convert_picture::convert_picture_now_in(o.gfx)?;
    Ok(())
}
