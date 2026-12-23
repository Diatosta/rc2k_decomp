//! The game's own screens, shown by a program with its words and pictures.
//!
//! The game has screens of its own: the question that asks "are you sure?" with a yes and a no,
//! the full-screen picture that welcomes the player to a rally, the choice of how many players
//! race, the rally modes menu's ring of objects, the stage choice, the results tables, the stage
//! pages, and more. A program can show some of them with what it gives instead of the game's
//! data, by answering with the verb [`Action::ShowScreen`]. The screen looks and works as the
//! game's own does; a line in its top right corner says which mod it is from
//! ("mod: <the mod's name>"), so that a mod's screen never passes for the game's.
//!
//! The screens a program can show so far are the variants of [`GameScreen`]. The list grows
//! with the game.
//!
//! # How it works
//!
//! 1. The program answers a pick of its menu entry ([`Event::MenuPick`]), the work of a widget
//!    of its page ([`Event::PageEvent`]), the end of a car choice ([`Event::CarPicked`]), a
//!    refused race ([`Event::RaceRefused`]) or the end of another screen
//!    ([`Event::ScreenClosed`]) with [`Action::ShowScreen`] and a [`ScreenSpec`]. The race
//!    events may not answer with it.
//! 2. The game checks the [`ScreenSpec`] and reads what it names (a picture). One it cannot
//!    show stops the program, and no screen is shown
//!    ([When a handler fails](crate::event::Event#when-a-handler-fails)).
//! 3. The player sees the screen, answers it or leaves it with Esc.
//! 4. The game calls the handler of [`Event::ScreenClosed`] with a [`ScreenClosedIn`]: the
//!    spec's token and the player's [`ScreenAnswer`]. The handler answers with an [`Action`],
//!    as the handler of a pick does: nothing, a message, a page, another screen.
//! 5. Then the player is back where the verb came from: the menu or the page.
//!
//! A program that shows a screen and gave [`Handlers::screen_closed`] no function is stopped
//! when the screen is closed.
//!
//! When the game cannot show a screen now (a network game is set up, a race is being driven),
//! nothing is shown: the player reads why, the program is not called back, and it goes on.
//!
//! Nothing a screen shows or answers is part of a race: no replay holds it, and the game's
//! records are never written from it.
//!
//! # A whole example
//!
//! This program adds the entry "Reset" to the rally modes menu. Picking it asks the player
//! with the game's question screen; a yes forgets what the program kept.
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::action::{Action, MessageKind};
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::Handlers;
//! use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
//! use rc2k_program::registration::InitIn;
//! use rc2k_program::screen::{GameScreen, Question, ScreenAnswer, ScreenClosedIn, ScreenSpec};
//!
//! /// This program's number for its question, told back in `screen.closed`.
//! const RESET_QUESTION: u64 = 1;
//!
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `rally_modes_entries` each time the rally modes menu opens."
//!     handlers.menu_entries(Place::RallyModes, rally_modes_entries);
//!     // "Call `entry_picked` when the player picks one of my entries."
//!     handlers.menu_pick(entry_picked);
//!     // "Call `screen_closed` when a game screen I showed is closed."
//!     handlers.screen_closed(screen_closed);
//!     Ok(handlers)
//! }
//!
//! /// The handler of `Event::MenuEntries`: the entry "Reset".
//! fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
//!     let mut answer = EntriesOut::new();
//!     answer.add.push(Entry::new("reset", "Reset"));
//!     Ok(answer)
//! }
//!
//! /// The handler of `Event::MenuPick`: the entry asks the question.
//! fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
//!     let mut question = Question::new("Start your season again?");
//!     question.title = "Reset".into();
//!     let spec = ScreenSpec::new(RESET_QUESTION, GameScreen::Question(question));
//!     Ok(Action::ShowScreen(Box::new(spec)))
//! }
//!
//! /// The handler of `Event::ScreenClosed`: what the player answered.
//! fn screen_closed(closed: ScreenClosedIn) -> Result<Action, Failure> {
//!     match (closed.token, closed.answer) {
//!         (RESET_QUESTION, ScreenAnswer::Yes) => {
//!             // ... forget the season here ...
//!             Ok(Action::ShowMessage {
//!                 text: "Your season starts again.".into(),
//!                 kind: MessageKind::Info,
//!             })
//!         }
//!         // No, or Esc: nothing changes.
//!         _ => Ok(Action::Nothing),
//!     }
//! }
//!
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! [`Action`]: crate::action::Action
//! [`Action::ShowScreen`]: crate::action::Action::ShowScreen
//! [`Event::MenuPick`]: crate::event::Event::MenuPick
//! [`Event::PageEvent`]: crate::event::Event::PageEvent
//! [`Event::CarPicked`]: crate::event::Event::CarPicked
//! [`Event::RaceRefused`]: crate::event::Event::RaceRefused
//! [`Event::ScreenClosed`]: crate::event::Event::ScreenClosed
//! [`Handlers::screen_closed`]: crate::handlers::Handlers::screen_closed

use crate::action::StageRef;
use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::menu::MenuObject;
use crate::page::PictureSource;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// What a program asks the game to show ([`Action::ShowScreen`](crate::action::Action::ShowScreen)):
/// one of the game's screens and the program's number for it. Build one with [`ScreenSpec::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ScreenSpec {
    /// A number of the program's own choice, that the game gives back unchanged in
    /// [`ScreenClosedIn::token`]: a program that shows screens for several reasons tells them
    /// apart by it.
    pub token: u64,
    /// The screen, with what it shows.
    pub screen: GameScreen,
}

impl ScreenSpec {
    /// The screen `screen`; `token` is given back in [`ScreenClosedIn::token`] when it closes.
    pub fn new(token: u64, screen: GameScreen) -> ScreenSpec {
        ScreenSpec { token, screen }
    }
}

impl ScreenSpec {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u64(self.token);
        self.screen.write(out);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ScreenSpec> {
        Some(ScreenSpec {
            token: f.u64()?,
            screen: GameScreen::read(f)?,
        })
    }
}

/// One of the game's screens, with what the program gives it to show.
///
/// Every text may be written `text:<key>` for the words that the mod's language files give for
/// `<key>` in the player's language (a key they lack stops the program). A key may be up to
/// [`MAX_SCREEN_TEXT_KEY_CHARS`](crate::limits::MAX_SCREEN_TEXT_KEY_CHARS) characters long;
/// the words it becomes, and any words too wide for their place, are cut to fit.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum GameScreen {
    /// The game's yes or no question: the screen the game asks "are you sure?" on before the
    /// player leaves a championship. Its background is the game's, its words the program's.
    ///
    /// The answer chosen at first is no, as on the game's own question. Left and right turn it
    /// over, Enter gives it. Answers: [`ScreenAnswer::Yes`], [`ScreenAnswer::No`], or
    /// [`ScreenAnswer::Back`] when the player leaves with Esc.
    Question(Question),
    /// The game's welcome picture screen: the screen that welcomes the player to a rally with
    /// the rally's picture over the whole screen, under the game's title bar. The picture is
    /// the program's.
    ///
    /// Enter (or a click) closes it with [`ScreenAnswer::Continue`], Esc with
    /// [`ScreenAnswer::Back`]. Unlike the game's own welcome, it does not ask whether to leave;
    /// it plays the program's speech ([`PictureScreen::speech`]) when it names one.
    Picture(PictureScreen),
    /// The game's choice of how many players race: the single rally's ring of helmets, one to
    /// four players taking turns. The ring shows the numbers from
    /// [`PlayersScreen::fewest`] to [`PlayersScreen::most`] only. With
    /// [`PlayersScreen::split_screen`] it also shows the game's split screen choices in that
    /// range (two, three and four players together on one screen), for a series
    /// ([`Series::split_screen`](crate::action::Series::split_screen)); without it they are left
    /// out.
    ///
    /// Left and right turn the ring, Enter takes the item in front: [`ScreenAnswer::Count`] for
    /// players taking turns, [`ScreenAnswer::SplitScreen`] for players on one split screen.
    /// Esc, or the ring's way back, gives [`ScreenAnswer::Back`].
    Players(PlayersScreen),
    /// The rally modes menu's ring with the program's own objects in place of the game's: one
    /// for each [`RingItem`], named at the bottom by its label, and the way back. It turns as the
    /// rally modes menu does, one item at a time, however many items there are.
    ///
    /// Enter on an item gives its place in [`RingScreen::items`] (from 0):
    /// [`ScreenAnswer::Index`]. A locked item plays the game's "closed" sound and is not taken.
    /// Esc, or the ring's way back, gives [`ScreenAnswer::Back`].
    Ring(RingScreen),
    /// The single rally's stage choice with the program's rallies in place of the game's list:
    /// the UK map with the stage, its length, its surface and the best times, as the game shows
    /// them, the rally row turning through [`StageChoice::rallies`] only.
    ///
    /// Enter takes the stage shown: [`ScreenAnswer::Stage`], the stage by its number and the way
    /// it is driven, as a [`StartSpec`](crate::action::StartSpec) takes it
    /// ([`CourseRef::Stage`](crate::action::CourseRef::Stage)). Esc gives
    /// [`ScreenAnswer::Back`], without the game's "leave?" question.
    ChooseStage(StageChoice),
    /// The game's stage page: the page a championship shows before each of its stages, with the
    /// stage on the map of Britain, its start and finish, its time and length, its surface and
    /// weather, its description, and the stage's best time and top speed. The stages are the
    /// program's ([`StagePage::stages`]), and so is the heading over the stage; the start, the
    /// weather and the description are the program's where it gives them, the stage's own where
    /// it does not.
    ///
    /// With one stage it is the page before a stage, with its "continue" button. With several it
    /// is the page the championship's service area opens: the stage's heading is a button whose
    /// arrows (Left and Right) turn through the stages, round the ends.
    ///
    /// Enter (or a click on the button) gives [`ScreenAnswer::Continue`]; Esc gives
    /// [`ScreenAnswer::Back`], without the game's "leave?" question.
    StageDetails(StagePage),
    /// The game's itinerary: the page a championship shows before a rally, with the rally's name
    /// and its list of stages and service areas over the map of Britain, each stage with its
    /// number, its name, its length and the time of day it starts, each service area with its
    /// name and time. The rows are the program's ([`Itinerary::rows`]); the stages are numbered
    /// 1, 2, 3 down the list, as the game numbers its own.
    ///
    /// Enter (or a click) gives [`ScreenAnswer::Continue`]; Esc gives [`ScreenAnswer::Back`],
    /// without the game's "leave?" question.
    Itinerary(Itinerary),
    /// The game's results table: the page a championship shows after a stage and at the end of a
    /// rally, with the ranked drivers ten to a page, each with the place, the flag, the name, the
    /// car's small picture, the time and the gap to the first. The title, the two lines over the
    /// table and the rows are the program's ([`ResultsTable`]); the column heads are the game's.
    /// With [`ResultsTable::points_heading`] the gap's column holds the rows' points instead,
    /// under the program's head.
    ///
    /// The page opens on the ten rows that hold the first marked row
    /// ([`ResultRow::marked`]), or on the first ten. Down moves to the page selector under the
    /// table, whose Left and Right turn the pages, as on the game's own results. Enter on
    /// "continue" gives [`ScreenAnswer::Continue`]; Esc gives [`ScreenAnswer::Back`], without the
    /// game's "leave?" question.
    Results(ResultsTable),
    /// The game's result page of one driver: the page a single rally shows after its stage, with
    /// two lines over it (where the game names the rally and the stage), and under the game's
    /// labels "driver", "time" and "top speed" the driver's flag, name and car's small picture,
    /// the time and the top speed. The title, the two lines and the driver's figures are the
    /// program's ([`PlayerResult`]).
    ///
    /// Enter (or a click) gives [`ScreenAnswer::Continue`]; Esc gives [`ScreenAnswer::Back`],
    /// without the game's "leave?" question.
    PlayerResult(PlayerResult),
    /// The game's banner: the page an arcade level ends on when it is lost, one or two lines of
    /// large words in the middle of the results background (the game's own has two: "you lost",
    /// and a word of comfort under it). The words are the program's ([`Banner`]).
    ///
    /// Enter (or a click) gives [`ScreenAnswer::Continue`]; Esc gives [`ScreenAnswer::Back`].
    Banner(Banner),
    /// The game's results of the players of one stage: the page a time trial and a single rally
    /// of several players show after the stage, one row for each of one to four drivers, with
    /// the place ("1st", "2nd", ...), the flag, the name, the car's small picture, the time, the
    /// gap to the first and the top speed. With [`PlayersTable::points_heading`] it has a column
    /// of points too, as the single rally's page of three or four players has; without, it is
    /// the time trial's page. The title, the two lines over the rows, the points' head and the
    /// rows are the program's ([`PlayersTable`]); the other column heads are the game's.
    ///
    /// Enter (or a click) gives [`ScreenAnswer::Continue`]; Esc gives [`ScreenAnswer::Back`],
    /// without the game's "leave?" question.
    PlayersResults(PlayersTable),
    /// The game's best times of a stage: the page a time trial shows after its stage, the ten
    /// best times with each its place, flag, name, car's small picture and time, the player's
    /// own in the marked colours. The title, the two lines over the list and the rows are the
    /// program's ([`BestTimesTable`]): the game reads no record for it and keeps none from it.
    ///
    /// Enter (or a click) gives [`ScreenAnswer::Continue`]; Esc gives [`ScreenAnswer::Back`],
    /// without the game's "leave?" question.
    BestTimes(BestTimesTable),
    /// The game's best scores: the page a championship shows at its end, the ten best scores with
    /// each its place, flag, name, car's small picture and score, the player's own in the marked
    /// colours. The title, the two lines over the list and the rows are the program's
    /// ([`BestScoresTable`]): the game reads no record for it and keeps none from it.
    ///
    /// Enter (or a click) gives [`ScreenAnswer::Continue`]; Esc gives [`ScreenAnswer::Back`],
    /// without the game's "leave?" question.
    BestScores(BestScoresTable),
    /// The game's review menu: the menu a single rally shows after its stage's results, its list
    /// of items on the right of the turning object of the item in front. It offers the game's
    /// own items for the race the program ran last ("watch the replay", "save the replay",
    /// "options") between the program's two: [`Review::next`], first, when the program has a next
    /// race to go on to, and [`Review::leave`], last, the way out of the program's flow. The
    /// title and the two items' labels are the program's ([`Review`]).
    ///
    /// The replay items act on the replay of the last race driven, when that race is one this
    /// program started ([`Action::StartRace`](crate::action::Action::StartRace)): watching it
    /// and saving it work as on the game's own review, and the player is back on the review
    /// after. When the last race driven is not the program's (it started none, or the player
    /// has driven another race or watched a saved replay since), the two items do nothing but
    /// a short pause and the game's "closed" sound, as the game's own "view replay" does when
    /// there is no replay. The
    /// options item opens the game's options, as on the game's own review.
    ///
    /// Enter on the next item gives [`ScreenAnswer::Continue`], on the leaving item
    /// [`ScreenAnswer::Leave`] (without the game's "leave?" question: the program asks its own,
    /// if it wants one). Esc gives [`ScreenAnswer::Back`], without the question too.
    Review(Review),
}

impl GameScreen {
    fn write(&self, out: &mut Out) {
        match self {
            GameScreen::Question(question) => {
                out.u8(0).text(&question.title).text(&question.text);
            }
            GameScreen::Picture(picture) => {
                out.u8(1).text(&picture.title);
                picture.picture.write(out);
                crate::action::write_option_text(out, picture.speech.as_deref());
            }
            GameScreen::Players(players) => {
                out.u8(2)
                    .text(&players.title)
                    .u8(players.fewest)
                    .u8(players.most)
                    .bool(players.split_screen);
            }
            GameScreen::Ring(ring) => {
                out.u8(3).text(&ring.title).u32(ring.start);
                out.count(ring.items.len());
                for item in &ring.items {
                    out.text(&item.label);
                    MenuObject::write(&item.object, out);
                    match &item.locked {
                        None => out.bool(false),
                        Some(reason) => out.bool(true).text(reason),
                    };
                }
            }
            GameScreen::ChooseStage(choice) => {
                out.u8(4).text(&choice.title).bool(choice.backwards);
                out.count(choice.rallies.len());
                for rally in &choice.rallies {
                    out.text(rally);
                }
            }
            GameScreen::StageDetails(page) => {
                out.u8(5)
                    .text(&page.title)
                    .text(&page.heading)
                    .text(&page.weather)
                    .text(&page.note)
                    .bool(page.records);
                write_option_u32(out, page.start);
                out.count(page.stages.len());
                for stage in &page.stages {
                    stage.write(out);
                }
            }
            GameScreen::Itinerary(itinerary) => {
                out.u8(6).text(&itinerary.title).text(&itinerary.heading);
                write_option_u32(out, itinerary.marked);
                out.count(itinerary.rows.len());
                for row in &itinerary.rows {
                    match row {
                        ItineraryRow::Stage {
                            name,
                            metres,
                            start,
                        } => out.u8(0).text(name).u32(*metres).u32(*start),
                        ItineraryRow::Service { name, start } => out.u8(1).text(name).u32(*start),
                    };
                }
            }
            GameScreen::Results(table) => {
                out.u8(7)
                    .text(&table.title)
                    .text(&table.heading)
                    .text(&table.subheading);
                crate::action::write_option_text(out, table.points_heading.as_deref());
                out.count(table.rows.len());
                for row in &table.rows {
                    out.text(&row.name)
                        .u8(row.nation)
                        .text(&row.car)
                        .bool(row.marked)
                        .u32(row.points);
                    row.time.write(out);
                }
            }
            GameScreen::PlayerResult(result) => {
                out.u8(8)
                    .text(&result.title)
                    .text(&result.heading)
                    .text(&result.subheading)
                    .text(&result.name)
                    .u8(result.nation)
                    .text(&result.car);
                write_option_u32(out, result.time_ms);
                write_option_u32(out, result.top_speed_tenths_mph);
            }
            GameScreen::Banner(banner) => {
                out.u8(9)
                    .text(&banner.title)
                    .text(&banner.text)
                    .text(&banner.second_line);
            }
            GameScreen::BestTimes(table) => {
                out.u8(11)
                    .text(&table.title)
                    .text(&table.heading)
                    .text(&table.subheading);
                out.count(table.rows.len());
                for row in &table.rows {
                    out.text(&row.name)
                        .u8(row.nation)
                        .text(&row.car)
                        .u32(row.time_ms)
                        .bool(row.marked);
                }
            }
            GameScreen::BestScores(table) => {
                out.u8(12)
                    .text(&table.title)
                    .text(&table.heading)
                    .text(&table.subheading);
                out.count(table.rows.len());
                for row in &table.rows {
                    out.text(&row.name)
                        .u8(row.nation)
                        .text(&row.car)
                        .u32(row.score)
                        .bool(row.marked);
                }
            }
            GameScreen::Review(review) => {
                out.u8(13).text(&review.title).text(&review.leave);
                crate::action::write_option_text(out, review.next.as_deref());
            }
            GameScreen::PlayersResults(table) => {
                out.u8(10)
                    .text(&table.title)
                    .text(&table.heading)
                    .text(&table.subheading);
                crate::action::write_option_text(out, table.points_heading.as_deref());
                out.count(table.rows.len());
                for row in &table.rows {
                    out.text(&row.name).u8(row.nation).text(&row.car);
                    write_option_u32(out, row.time_ms);
                    write_option_u32(out, row.top_speed_tenths_mph);
                    out.u32(row.points);
                }
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<GameScreen> {
        Some(match f.u8()? {
            0 => GameScreen::Question(Question {
                title: String::from(f.text()?),
                text: String::from(f.text()?),
            }),
            1 => GameScreen::Picture(PictureScreen {
                title: String::from(f.text()?),
                picture: PictureSource::read(f)?,
                speech: crate::action::read_option_text(f)?,
            }),
            2 => GameScreen::Players(PlayersScreen {
                title: String::from(f.text()?),
                fewest: f.u8()?,
                most: f.u8()?,
                split_screen: f.bool()?,
            }),
            3 => {
                let title = String::from(f.text()?);
                let start = f.u32()?;
                let count = f.u16()?;
                let mut items = Vec::new();
                for _ in 0..count {
                    let label = String::from(f.text()?);
                    let object = MenuObject::read(f)?;
                    let locked = if f.bool()? {
                        Some(String::from(f.text()?))
                    } else {
                        None
                    };
                    items.push(RingItem {
                        label,
                        object,
                        locked,
                    });
                }
                GameScreen::Ring(RingScreen {
                    title,
                    items,
                    start,
                })
            }
            4 => {
                let title = String::from(f.text()?);
                let backwards = f.bool()?;
                let count = f.u16()?;
                let mut rallies = Vec::new();
                for _ in 0..count {
                    rallies.push(String::from(f.text()?));
                }
                GameScreen::ChooseStage(StageChoice {
                    title,
                    rallies,
                    backwards,
                })
            }
            5 => {
                let title = String::from(f.text()?);
                let heading = String::from(f.text()?);
                let weather = String::from(f.text()?);
                let note = String::from(f.text()?);
                let records = f.bool()?;
                let start = read_option_u32(f)?;
                let count = f.u16()?;
                let mut stages = Vec::new();
                for _ in 0..count {
                    stages.push(StageRef::read(f)?);
                }
                GameScreen::StageDetails(StagePage {
                    title,
                    stages,
                    heading,
                    start,
                    weather,
                    note,
                    records,
                })
            }
            6 => {
                let title = String::from(f.text()?);
                let heading = String::from(f.text()?);
                let marked = read_option_u32(f)?;
                let count = f.u16()?;
                let mut rows = Vec::new();
                for _ in 0..count {
                    rows.push(match f.u8()? {
                        0 => ItineraryRow::Stage {
                            name: String::from(f.text()?),
                            metres: f.u32()?,
                            start: f.u32()?,
                        },
                        1 => ItineraryRow::Service {
                            name: String::from(f.text()?),
                            start: f.u32()?,
                        },
                        _ => return None,
                    });
                }
                GameScreen::Itinerary(Itinerary {
                    title,
                    heading,
                    rows,
                    marked,
                })
            }
            7 => {
                let title = String::from(f.text()?);
                let heading = String::from(f.text()?);
                let subheading = String::from(f.text()?);
                let points_heading = crate::action::read_option_text(f)?;
                let count = f.u16()?;
                let mut rows = Vec::new();
                for _ in 0..count {
                    rows.push(ResultRow {
                        name: String::from(f.text()?),
                        nation: f.u8()?,
                        car: String::from(f.text()?),
                        marked: f.bool()?,
                        points: f.u32()?,
                        time: ResultTime::read(f)?,
                    });
                }
                GameScreen::Results(ResultsTable {
                    title,
                    heading,
                    subheading,
                    points_heading,
                    rows,
                })
            }
            8 => GameScreen::PlayerResult(PlayerResult {
                title: String::from(f.text()?),
                heading: String::from(f.text()?),
                subheading: String::from(f.text()?),
                name: String::from(f.text()?),
                nation: f.u8()?,
                car: String::from(f.text()?),
                time_ms: read_option_u32(f)?,
                top_speed_tenths_mph: read_option_u32(f)?,
            }),
            9 => GameScreen::Banner(Banner {
                title: String::from(f.text()?),
                text: String::from(f.text()?),
                second_line: String::from(f.text()?),
            }),
            11 => {
                let title = String::from(f.text()?);
                let heading = String::from(f.text()?);
                let subheading = String::from(f.text()?);
                let count = f.u16()?;
                let mut rows = Vec::new();
                for _ in 0..count {
                    rows.push(BestTimeRow {
                        name: String::from(f.text()?),
                        nation: f.u8()?,
                        car: String::from(f.text()?),
                        time_ms: f.u32()?,
                        marked: f.bool()?,
                    });
                }
                GameScreen::BestTimes(BestTimesTable {
                    title,
                    heading,
                    subheading,
                    rows,
                })
            }
            12 => {
                let title = String::from(f.text()?);
                let heading = String::from(f.text()?);
                let subheading = String::from(f.text()?);
                let count = f.u16()?;
                let mut rows = Vec::new();
                for _ in 0..count {
                    rows.push(BestScoreRow {
                        name: String::from(f.text()?),
                        nation: f.u8()?,
                        car: String::from(f.text()?),
                        score: f.u32()?,
                        marked: f.bool()?,
                    });
                }
                GameScreen::BestScores(BestScoresTable {
                    title,
                    heading,
                    subheading,
                    rows,
                })
            }
            13 => GameScreen::Review(Review {
                title: String::from(f.text()?),
                leave: String::from(f.text()?),
                next: crate::action::read_option_text(f)?,
            }),
            10 => {
                let title = String::from(f.text()?);
                let heading = String::from(f.text()?);
                let subheading = String::from(f.text()?);
                let points_heading = crate::action::read_option_text(f)?;
                let count = f.u16()?;
                let mut rows = Vec::new();
                for _ in 0..count {
                    rows.push(PlayersRow {
                        name: String::from(f.text()?),
                        nation: f.u8()?,
                        car: String::from(f.text()?),
                        time_ms: read_option_u32(f)?,
                        top_speed_tenths_mph: read_option_u32(f)?,
                        points: f.u32()?,
                    });
                }
                GameScreen::PlayersResults(PlayersTable {
                    title,
                    heading,
                    subheading,
                    points_heading,
                    rows,
                })
            }
            _ => return None,
        })
    }
}

/// An optional number on the wire: a flag, then the number when there is one.
fn write_option_u32(out: &mut Out, value: Option<u32>) {
    match value {
        None => out.bool(false),
        Some(value) => out.bool(true).u32(value),
    };
}

fn read_option_u32(f: &mut Fields<'_>) -> Option<Option<u32>> {
    Some(if f.bool()? { Some(f.u32()?) } else { None })
}

/// What the game's question screen asks ([`GameScreen::Question`]). Build one with
/// [`Question::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Question {
    /// The screen's title, in the title bar at the top right, in capitals as the game's own
    /// titles are: 0 to [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS)
    /// characters. Empty: no title.
    pub title: String,
    /// The question, one line in the middle of the screen: 1 to
    /// [`MAX_QUESTION_CHARS`](crate::limits::MAX_QUESTION_CHARS) characters. Words wider than
    /// the screen are cut.
    pub text: String,
}

impl Question {
    /// The question `text`, with no title. Set the fields to change the rest.
    pub fn new(text: impl Into<String>) -> Question {
        Question {
            title: String::new(),
            text: text.into(),
        }
    }
}

/// What the game's welcome picture screen shows ([`GameScreen::Picture`]). Build one with
/// [`PictureScreen::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PictureScreen {
    /// The picture, stretched over the whole screen (800 by 600 of the game's menu pixels) and
    /// laid over the game's own background by its transparency. A picture of 800 by 600 pixels
    /// fills it as it is; the game's title bar is drawn over its top 85 rows.
    ///
    /// [`PictureSource::Own`], [`PictureSource::Slide`] and [`PictureSource::Stage`] may be
    /// shown; [`PictureSource::Car`] (a car's model, which only a page's carousel shows) is
    /// refused. A picture the game cannot read stops the program, as on a page (see
    /// [`PictureSource`]).
    pub picture: PictureSource,
    /// The screen's title, in the title bar at the top right, in capitals: 0 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Empty: no
    /// title.
    pub title: String,
    /// The speech played as the screen opens, as the game's co-driver speaks on its own welcome
    /// screens: a WAVE sound of the mod's `programs/` folder (`programs/welcome.wav`), mono, 16
    /// bits, 8000 to 48000 samples a second, at most
    /// [`MAX_SPEECH_FILE_BYTES`](crate::limits::MAX_SPEECH_FILE_BYTES). A sound the game cannot
    /// play stops the program, as a picture it cannot read does. It may be given in several
    /// languages, as [`SeriesRally::speech`](crate::action::SeriesRally::speech) says. `None`:
    /// the screen is silent.
    pub speech: Option<String>,
}

impl PictureScreen {
    /// The picture `picture`, with no title and no speech. Set the fields to change the rest.
    pub fn new(picture: PictureSource) -> PictureScreen {
        PictureScreen {
            picture,
            title: String::new(),
            speech: None,
        }
    }
}

/// What the game's choice of players offers ([`GameScreen::Players`]). Build one with
/// [`PlayersScreen::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlayersScreen {
    /// The screen's title, in the title bar at the top right, in capitals: 0 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Empty: no
    /// title.
    pub title: String,
    /// The fewest players the player may choose: 1 to [`PlayersScreen::most`].
    pub fewest: u8,
    /// The most players the player may choose: [`PlayersScreen::fewest`] to
    /// [`MAX_PLAYERS`](crate::limits::MAX_PLAYERS).
    pub most: u8,
    /// Whether the ring also offers the split screen: the game's items of two, three and four
    /// players on one screen, those from [`PlayersScreen::fewest`] to [`PlayersScreen::most`]
    /// (one player is never on a split screen). Taken, they give
    /// [`ScreenAnswer::SplitScreen`]. [`PlayersScreen::new`] leaves it off.
    pub split_screen: bool,
}

impl PlayersScreen {
    /// The choice of `fewest` to `most` players, with no title. Set the fields to change the rest.
    pub fn new(fewest: u8, most: u8) -> PlayersScreen {
        PlayersScreen {
            title: String::new(),
            fewest,
            most,
            split_screen: false,
        }
    }
}

/// The program's own ring of objects ([`GameScreen::Ring`]). Build one with [`RingScreen::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RingScreen {
    /// The screen's title, in the title bar at the top right, in capitals: 0 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Empty: no
    /// title.
    pub title: String,
    /// The ring's items, in the order the ring turns through them: 1 to
    /// [`MAX_RING_ITEMS`](crate::limits::MAX_RING_ITEMS).
    pub items: Vec<RingItem>,
    /// The item in front when the screen opens, by its place in [`RingScreen::items`] (from 0).
    pub start: u32,
}

impl RingScreen {
    /// The ring of `items`, the first in front, with no title. Set the fields to change the rest.
    pub fn new(items: Vec<RingItem>) -> RingScreen {
        RingScreen {
            title: String::new(),
            items,
            start: 0,
        }
    }
}

/// One item of a program's ring ([`RingScreen::items`]): what the player reads and sees. Build one
/// with [`RingItem::new`].
///
/// The game checks the item's object as it checks the object of an entry of the rally modes menu
/// (see [`MenuObject`] for what is refused), and the item's words as an entry's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RingItem {
    /// The words at the bottom of the screen while the item is in front: 1 to
    /// [`MAX_LABEL_CHARS`](crate::limits::MAX_LABEL_CHARS) characters, or `text:<key>`.
    pub label: String,
    /// The object that stands for the item on the ring. `None`: the object the game shows for
    /// a program's entry of the rally modes menu.
    pub object: Option<MenuObject>,
    /// `Some(reason)`: the item is on the ring and cannot be taken; the player reads the reason
    /// after the label: 1 to [`MAX_REASON_CHARS`](crate::limits::MAX_REASON_CHARS) characters,
    /// or `text:<key>`.
    pub locked: Option<String>,
}

impl RingItem {
    /// The item `label`, with the game's object for it, that can be taken. Set the fields to
    /// change the rest.
    pub fn new(label: impl Into<String>) -> RingItem {
        RingItem {
            label: label.into(),
            object: None,
            locked: None,
        }
    }
}

/// What the game's stage choice offers ([`GameScreen::ChooseStage`]). Build one with
/// [`StageChoice::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StageChoice {
    /// The screen's title, in the title bar at the top right, in capitals: 0 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Empty: no
    /// title.
    pub title: String,
    /// The rallies whose stages the player chooses among, in the order the rally row turns
    /// through them, by their ids ([`RallyRecord::id`](crate::query::RallyRecord::id): `game:0`
    /// to `game:5`, `modid:name`): 1 to
    /// [`MAX_STAGE_CHOICE_RALLIES`](crate::limits::MAX_STAGE_CHOICE_RALLIES), each once. The
    /// first is shown first, at its first stage. A rally that is not there, or is not a rally of
    /// stages in the single rally's stage choice (a rally of drives, or of a course a program
    /// builds), stops the program.
    pub rallies: Vec<String>,
    /// `true`: the choice's first row lets the player drive the stages backwards, as the game's
    /// own choice does. `false`: the stages are driven the way their rallies list them, and that
    /// row does not change.
    pub backwards: bool,
}

impl StageChoice {
    /// The choice among the stages of `rallies`, either way round, with no title. Set the fields
    /// to change the rest.
    pub fn new(rallies: Vec<String>) -> StageChoice {
        StageChoice {
            title: String::new(),
            rallies,
            backwards: true,
        }
    }
}

/// What the game's stage page shows ([`GameScreen::StageDetails`]). Build one with
/// [`StagePage::new`].
///
/// Every text may be `text:<key>`. The heading is the program's own; an empty weather or note,
/// and a `None` start, leave the stage's own in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StagePage {
    /// The screen's title, in the title bar at the top right, in capitals: 0 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Empty: no
    /// title.
    pub title: String,
    /// The stages the page shows, the first at first: 1 to
    /// [`MAX_STAGE_PAGE_STAGES`](crate::limits::MAX_STAGE_PAGE_STAGES). Each is a stage the
    /// single rally's stage choice offers (the game's stages, and the stages of the mods'
    /// rallies of stages), driven the way it names: its map, figures and records are the game's
    /// for it. A stage the choice does not offer (none of that number, or only a part of a
    /// course a program builds) stops the program.
    pub stages: Vec<StageRef>,
    /// The line over the stage's heading, where the game names the rally on its own pages: 1 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to
    /// its place. Required: the page never shows the name the game gives the stage's rally (an
    /// empty heading stops the program).
    pub heading: String,
    /// The time of day the stage starts, in minutes after midnight: 0 to
    /// [`MINUTES_IN_A_DAY`](crate::limits::MINUTES_IN_A_DAY) less one. The finish shown is the
    /// start and the stage's time. `None`: the stage's own start.
    pub start: Option<u32>,
    /// The words of the weather, under its temperature and wind: 0 to
    /// [`MAX_STAGE_WEATHER_CHARS`](crate::limits::MAX_STAGE_WEATHER_CHARS) characters, one line.
    /// Empty: the stage's own.
    pub weather: String,
    /// The description, in the small words over the best time: 0 to
    /// [`MAX_STAGE_NOTE_CHARS`](crate::limits::MAX_STAGE_NOTE_CHARS) characters; a line break
    /// (`\n`) starts a new line. The page wraps it into its box. Empty: the stage's own.
    pub note: String,
    /// `true`: the page shows the stage's best time and top speed, as the game keeps them.
    /// `false`: those two rows are left out (a program's stage whose times the game's records
    /// do not hold).
    pub records: bool,
}

impl StagePage {
    /// The page of `stages` under `heading`, with the stages' own start, weather and description
    /// and their records, and no title. Set the fields to change the rest.
    pub fn new(stages: Vec<StageRef>, heading: impl Into<String>) -> StagePage {
        StagePage {
            title: String::new(),
            stages,
            heading: heading.into(),
            start: None,
            weather: String::new(),
            note: String::new(),
            records: true,
        }
    }
}

/// What the game's itinerary lists ([`GameScreen::Itinerary`]). Build one with
/// [`Itinerary::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Itinerary {
    /// The screen's title, in the title bar at the top right, in capitals: 0 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Empty: no
    /// title.
    pub title: String,
    /// The line over the list, where the game names the rally: 0 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, or
    /// `text:<key>`, cut to its place. Empty: none.
    pub heading: String,
    /// The rows, top to bottom: 1 to [`MAX_ITINERARY_ROWS`](crate::limits::MAX_ITINERARY_ROWS).
    pub rows: Vec<ItineraryRow>,
    /// The row drawn in the game's marked colours (the next stage, as the game marks its own),
    /// by its place in [`Itinerary::rows`] (from 0). Only a stage's row is marked. `None`: no
    /// row.
    pub marked: Option<u32>,
}

impl Itinerary {
    /// The itinerary of `rows`, with no title, no heading and no row marked. Set the fields to
    /// change the rest.
    pub fn new(rows: Vec<ItineraryRow>) -> Itinerary {
        Itinerary {
            title: String::new(),
            heading: String::new(),
            rows,
            marked: None,
        }
    }
}

/// One row of a program's itinerary ([`Itinerary::rows`]).
///
/// A name is 0 to [`MAX_ITINERARY_NAME_CHARS`](crate::limits::MAX_ITINERARY_NAME_CHARS)
/// characters, or `text:<key>`, cut to its column. A time is a time of day, in minutes after
/// midnight: 0 to [`MINUTES_IN_A_DAY`](crate::limits::MINUTES_IN_A_DAY) less one.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ItineraryRow {
    /// A stage: its number (counted down the list's stages), its name, its length and its start.
    Stage {
        /// The stage's name: 1 character or more.
        name: String,
        /// The stage's length, in metres, shown in the player's units: 0 to
        /// [`MAX_ITINERARY_METRES`](crate::limits::MAX_ITINERARY_METRES). 0: no length shown.
        metres: u32,
        /// The time of day the stage starts.
        start: u32,
    },
    /// A service area: its name and the time of day it opens.
    Service {
        /// The service area's name. Empty: the game's own names, in turn down the list
        /// ("service area A", "service area B", and so on, in the player's language).
        name: String,
        /// The time of day the service area opens.
        start: u32,
    },
}

/// What the game's results table shows ([`GameScreen::Results`]). Build one with
/// [`ResultsTable::new`].
///
/// Every text may be `text:<key>`. The title and the heading are the program's own and required:
/// the table never shows the game's title or the name of a rally of the game's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ResultsTable {
    /// The screen's title, in the title bar at the top right, in capitals: 1 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Required:
    /// an empty title stops the program.
    pub title: String,
    /// The first line over the table, where the game names the rally: 1 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to its
    /// place. Required: an empty heading stops the program.
    pub heading: String,
    /// The second line, under the heading, where the game names the stage after a stage
    /// ("stage 1/6: ..."): 0 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to its
    /// place. Empty: no second line, as on the game's results of a whole rally.
    pub subheading: String,
    /// The head of a points column: 1 to
    /// [`MAX_COLUMN_HEADING_CHARS`](crate::limits::MAX_COLUMN_HEADING_CHARS) characters, cut to
    /// its place, the program's own words for what the numbers are. The column stands where the
    /// gap to the first is shown otherwise, and holds each row's [`ResultRow::points`]; the
    /// table then shows no gaps. `None`: no points column, the gaps shown. An empty head stops
    /// the program.
    pub points_heading: Option<String>,
    /// The rows, first place first: 1 to
    /// [`MAX_RESULTS_ROWS`](crate::limits::MAX_RESULTS_ROWS). They are numbered 1, 2, 3 down the
    /// list.
    ///
    /// Without a points column, the rows with a time come first, each no faster than the one
    /// before it (the gap shown is a row's time less the first row's); the rows without one
    /// ([`ResultTime::NotFinished`], [`ResultTime::Retired`]) come after them. A list out of that
    /// order stops the program. With a points column the rows are in the program's own order
    /// (by its points, say): the game ranks nothing.
    pub rows: Vec<ResultRow>,
}

impl ResultsTable {
    /// The table of `rows` under the title `title` and the heading `heading`, with no second
    /// line and no points column. Set the fields to change the rest.
    pub fn new(
        title: impl Into<String>,
        heading: impl Into<String>,
        rows: Vec<ResultRow>,
    ) -> ResultsTable {
        ResultsTable {
            title: title.into(),
            heading: heading.into(),
            subheading: String::new(),
            points_heading: None,
            rows,
        }
    }
}

/// One row of a program's results table ([`ResultsTable::rows`]). Build one with
/// [`ResultRow::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ResultRow {
    /// The driver's name: 1 to [`MAX_RESULT_NAME_CHARS`](crate::limits::MAX_RESULT_NAME_CHARS)
    /// characters, or `text:<key>`, one line, cut to its column.
    pub name: String,
    /// The driver's nationality, by the game's number of it, 0 to
    /// [`MAX_FLAG`](crate::page::MAX_FLAG) (0 Great Britain, 1 Argentina, ...; the flags of the
    /// game's results are in this order).
    pub nation: u8,
    /// The car, by its id ([`CarRecord::id`](crate::query::CarRecord::id)), such as `game:4`:
    /// its small picture is drawn in the row, as the game's results draw a car's. A car that is
    /// not in force stops the program.
    pub car: String,
    /// The row's time, or why it has none.
    pub time: ResultTime,
    /// `true`: the row is drawn in the game's marked colours, as the game marks the players' own
    /// rows. The page opens on the first marked row.
    pub marked: bool,
    /// The row's points, shown in the points column when the table has one
    /// ([`ResultsTable::points_heading`]): 0 to
    /// [`MAX_RESULT_POINTS`](crate::limits::MAX_RESULT_POINTS). The program gives them: the game
    /// works out none.
    pub points: u32,
}

impl ResultRow {
    /// The row of the driver `name` of the nationality `nation` in the car `car`, with the time
    /// `time`, not marked, with 0 points. Set the fields to change the rest.
    pub fn new(
        name: impl Into<String>,
        nation: u8,
        car: impl Into<String>,
        time: ResultTime,
    ) -> ResultRow {
        ResultRow {
            name: name.into(),
            nation,
            car: car.into(),
            time,
            marked: false,
            points: 0,
        }
    }
}

/// The time of a row of a program's results table ([`ResultRow::time`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ResultTime {
    /// The time, in milliseconds: 0 to
    /// [`MAX_RESULT_TIME_MS`](crate::limits::MAX_RESULT_TIME_MS). The game shows hundredths of a
    /// second: a time is cut to them.
    Time(u32),
    /// No time: the driver did not finish (the game's words for it, "did not finish" in the
    /// player's language).
    NotFinished,
    /// No time: the driver retired (the game's words for it, "retired" in the player's
    /// language).
    Retired,
}

impl ResultTime {
    fn write(self, out: &mut Out) {
        match self {
            ResultTime::Time(ms) => out.u8(0).u32(ms),
            ResultTime::NotFinished => out.u8(1),
            ResultTime::Retired => out.u8(2),
        };
    }

    fn read(f: &mut Fields<'_>) -> Option<ResultTime> {
        Some(match f.u8()? {
            0 => ResultTime::Time(f.u32()?),
            1 => ResultTime::NotFinished,
            2 => ResultTime::Retired,
            _ => return None,
        })
    }
}

/// What the game's result page of one driver shows ([`GameScreen::PlayerResult`]). Build one
/// with [`PlayerResult::new`].
///
/// Every text may be `text:<key>`. The title and the heading are the program's own and required:
/// the page never shows the game's title or the name of a rally of the game's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlayerResult {
    /// The screen's title, in the title bar at the top right, in capitals: 1 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Required:
    /// an empty title stops the program.
    pub title: String,
    /// The first line over the page, where the game names the rally: 1 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to its
    /// place. Required: an empty heading stops the program.
    pub heading: String,
    /// The second line, under the heading, where the game names the stage ("stage 1/6: ..."): 0
    /// to [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to
    /// its place. Empty: no second line.
    pub subheading: String,
    /// The driver's name: 1 to [`MAX_RESULT_NAME_CHARS`](crate::limits::MAX_RESULT_NAME_CHARS)
    /// characters, or `text:<key>`, one line, cut to its place.
    pub name: String,
    /// The driver's nationality, by the game's number of it, 0 to
    /// [`MAX_FLAG`](crate::page::MAX_FLAG), as [`ResultRow::nation`].
    pub nation: u8,
    /// The car, by its id ([`CarRecord::id`](crate::query::CarRecord::id)), such as `game:4`:
    /// its small picture is drawn after the name. A car that is not in force stops the program.
    pub car: String,
    /// The time, in milliseconds: 0 to [`MAX_RESULT_TIME_MS`](crate::limits::MAX_RESULT_TIME_MS),
    /// shown in hundredths of a second. `None`: no time; the page shows the game's words for it
    /// ("retired" in the player's language) and no top speed, as the game's own page does.
    pub time_ms: Option<u32>,
    /// The top speed, in tenths of a mile an hour (the game's own figure for it), shown in the
    /// player's units: 0 to [`MAX_TOP_SPEED`](crate::limits::MAX_TOP_SPEED). `None`: no top
    /// speed is shown.
    pub top_speed_tenths_mph: Option<u32>,
}

impl PlayerResult {
    /// The page of the driver `name` of the nationality `nation` in the car `car`, under the
    /// title `title` and the heading `heading`, with no second line, no time and no top speed.
    /// Set the fields to change the rest.
    pub fn new(
        title: impl Into<String>,
        heading: impl Into<String>,
        name: impl Into<String>,
        nation: u8,
        car: impl Into<String>,
    ) -> PlayerResult {
        PlayerResult {
            title: title.into(),
            heading: heading.into(),
            subheading: String::new(),
            name: name.into(),
            nation,
            car: car.into(),
            time_ms: None,
            top_speed_tenths_mph: None,
        }
    }
}

/// What the game's banner shows ([`GameScreen::Banner`]). Build one with [`Banner::new`].
///
/// Every text may be `text:<key>`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Banner {
    /// The screen's title, in the title bar at the top right, in capitals: 0 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Empty: no
    /// title, as on the game's own banner.
    pub title: String,
    /// The words, a line in the middle of the screen in the game's large letters: 1 to
    /// [`MAX_BANNER_CHARS`](crate::limits::MAX_BANNER_CHARS) characters, cut to the screen's
    /// width. Required: an empty banner stops the program.
    pub text: String,
    /// The second line, under the first, as on the game's own banner: 0 to
    /// [`MAX_BANNER_CHARS`](crate::limits::MAX_BANNER_CHARS) characters, cut to the screen's
    /// width. Empty: the banner has one line.
    pub second_line: String,
}

impl Banner {
    /// The banner of the words `text`, one line, with no title. Set the fields to change the
    /// rest.
    pub fn new(text: impl Into<String>) -> Banner {
        Banner {
            title: String::new(),
            text: text.into(),
            second_line: String::new(),
        }
    }
}

/// What the game's results of the players of one stage show ([`GameScreen::PlayersResults`]).
/// Build one with [`PlayersTable::new`].
///
/// Every text may be `text:<key>`. The title and the heading are the program's own and required:
/// the page never shows the game's title or the name of a rally of the game's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlayersTable {
    /// The screen's title, in the title bar at the top right, in capitals: 1 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Required:
    /// an empty title stops the program.
    pub title: String,
    /// The first line over the rows, where the game names the rally: 1 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to its
    /// place. Required: an empty heading stops the program.
    pub heading: String,
    /// The second line, under the heading, where the game names the stage ("stage 1/6: ..."): 0
    /// to [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to
    /// its place. Empty: no second line.
    pub subheading: String,
    /// The head of the points column: 1 to
    /// [`MAX_COLUMN_HEADING_CHARS`](crate::limits::MAX_COLUMN_HEADING_CHARS) characters, cut to
    /// its place, the program's own words for what the numbers are. `None`: no points column (the
    /// time trial's page); [`PlayersRow::points`] is then not shown. An empty head stops the
    /// program.
    pub points_heading: Option<String>,
    /// The rows, first place first: 1 to [`MAX_PLAYERS`](crate::limits::MAX_PLAYERS). They are
    /// placed "1st", "2nd", ... down the list. The rows with a time come first, each no faster
    /// than the one before it (the gap shown is a row's time less the first row's); the rows
    /// without one come after them. A list out of that order stops the program.
    pub rows: Vec<PlayersRow>,
}

impl PlayersTable {
    /// The page of `rows` under the title `title` and the heading `heading`, with no second line
    /// and no points column. Set the fields to change the rest.
    pub fn new(
        title: impl Into<String>,
        heading: impl Into<String>,
        rows: Vec<PlayersRow>,
    ) -> PlayersTable {
        PlayersTable {
            title: title.into(),
            heading: heading.into(),
            subheading: String::new(),
            points_heading: None,
            rows,
        }
    }
}

/// One row of a program's players' results ([`PlayersTable::rows`]). Build one with
/// [`PlayersRow::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlayersRow {
    /// The driver's name: 1 to [`MAX_RESULT_NAME_CHARS`](crate::limits::MAX_RESULT_NAME_CHARS)
    /// characters, or `text:<key>`, one line, cut to its column.
    pub name: String,
    /// The driver's nationality, by the game's number of it, 0 to
    /// [`MAX_FLAG`](crate::page::MAX_FLAG), as [`ResultRow::nation`].
    pub nation: u8,
    /// The car, by its id ([`CarRecord::id`](crate::query::CarRecord::id)), such as `game:4`:
    /// its small picture is drawn in the row. A car that is not in force stops the program.
    pub car: String,
    /// The time, in milliseconds: 0 to [`MAX_RESULT_TIME_MS`](crate::limits::MAX_RESULT_TIME_MS),
    /// shown in hundredths of a second. `None`: no time; the row shows the game's words for it
    /// ("retired" in the player's language), no gap and no top speed.
    pub time_ms: Option<u32>,
    /// The top speed, in tenths of a mile an hour, shown in the player's units, as
    /// [`PlayerResult::top_speed_tenths_mph`]: 0 to [`MAX_TOP_SPEED`](crate::limits::MAX_TOP_SPEED).
    /// `None`: none is shown.
    pub top_speed_tenths_mph: Option<u32>,
    /// The row's points, shown in the points column when the page has one
    /// ([`PlayersTable::points_heading`]): 0 to
    /// [`MAX_RESULT_POINTS`](crate::limits::MAX_RESULT_POINTS). The program gives them: the game
    /// works out none.
    pub points: u32,
}

impl PlayersRow {
    /// The row of the driver `name` of the nationality `nation` in the car `car`, with no time,
    /// no top speed and 0 points. Set the fields to change the rest.
    pub fn new(name: impl Into<String>, nation: u8, car: impl Into<String>) -> PlayersRow {
        PlayersRow {
            name: name.into(),
            nation,
            car: car.into(),
            time_ms: None,
            top_speed_tenths_mph: None,
            points: 0,
        }
    }
}

/// What the game's best times of a stage show ([`GameScreen::BestTimes`]). Build one with
/// [`BestTimesTable::new`].
///
/// Every text may be `text:<key>`. The title and the heading are the program's own and required:
/// the page never shows the game's title or the name of a stage of the game's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BestTimesTable {
    /// The screen's title, in the title bar at the top right, in capitals: 1 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Required:
    /// an empty title stops the program.
    pub title: String,
    /// The first line over the list, where the game names the rally: 1 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to its
    /// place. Required: an empty heading stops the program.
    pub heading: String,
    /// The second line, under the heading, where the game names the stage: 0 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to its
    /// place. Empty: no second line.
    pub subheading: String,
    /// The times, the best first: 1 to [`MAX_BEST_TIMES`](crate::limits::MAX_BEST_TIMES), each no
    /// faster than the one before it. They are numbered 1, 2, 3 down the list. A list out of
    /// that order stops the program.
    pub rows: Vec<BestTimeRow>,
}

impl BestTimesTable {
    /// The list of `rows` under the title `title` and the heading `heading`, with no second line.
    /// Set the fields to change the rest.
    pub fn new(
        title: impl Into<String>,
        heading: impl Into<String>,
        rows: Vec<BestTimeRow>,
    ) -> BestTimesTable {
        BestTimesTable {
            title: title.into(),
            heading: heading.into(),
            subheading: String::new(),
            rows,
        }
    }
}

/// One time of a program's best times ([`BestTimesTable::rows`]). Build one with
/// [`BestTimeRow::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BestTimeRow {
    /// The driver's name: 1 to [`MAX_RESULT_NAME_CHARS`](crate::limits::MAX_RESULT_NAME_CHARS)
    /// characters, or `text:<key>`, one line, cut to its column.
    pub name: String,
    /// The driver's nationality, by the game's number of it, 0 to
    /// [`MAX_FLAG`](crate::page::MAX_FLAG), as [`ResultRow::nation`].
    pub nation: u8,
    /// The car, by its id ([`CarRecord::id`](crate::query::CarRecord::id)), such as `game:4`:
    /// its small picture is drawn in the row. A car that is not in force stops the program.
    pub car: String,
    /// The time, in milliseconds: 0 to [`MAX_RESULT_TIME_MS`](crate::limits::MAX_RESULT_TIME_MS),
    /// shown in hundredths of a second.
    pub time_ms: u32,
    /// `true`: the row is drawn in the game's marked colours, as the game marks the player's own
    /// best times.
    pub marked: bool,
}

impl BestTimeRow {
    /// The time `time_ms` of the driver `name` of the nationality `nation` in the
    /// car `car`, not marked. Set the fields to change the rest.
    pub fn new(
        name: impl Into<String>,
        nation: u8,
        car: impl Into<String>,
        time_ms: u32,
    ) -> BestTimeRow {
        BestTimeRow {
            name: name.into(),
            nation,
            car: car.into(),
            time_ms,
            marked: false,
        }
    }
}

/// What the game's best scores show ([`GameScreen::BestScores`]). Build one with
/// [`BestScoresTable::new`].
///
/// Every text may be `text:<key>`. The title and the heading are the program's own and required:
/// the page never shows the game's title or the name of a championship of the game's.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BestScoresTable {
    /// The screen's title, in the title bar at the top right, in capitals: 1 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Required:
    /// an empty title stops the program.
    pub title: String,
    /// The first line over the list, where the game names the championship or the class: 1 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to its
    /// place. Required: an empty heading stops the program.
    pub heading: String,
    /// The second line, under the heading: 0 to
    /// [`MAX_STAGE_HEADING_CHARS`](crate::limits::MAX_STAGE_HEADING_CHARS) characters, cut to its
    /// place. Empty: no second line, as on the game's own page.
    pub subheading: String,
    /// The scores, the best (the highest) first: 1 to
    /// [`MAX_BEST_SCORE_ROWS`](crate::limits::MAX_BEST_SCORE_ROWS), each no higher than the one before
    /// it. They are numbered 1, 2, 3 down the list. A list out of that order stops the program.
    pub rows: Vec<BestScoreRow>,
}

impl BestScoresTable {
    /// The list of `rows` under the title `title` and the heading `heading`, with no second line.
    /// Set the fields to change the rest.
    pub fn new(
        title: impl Into<String>,
        heading: impl Into<String>,
        rows: Vec<BestScoreRow>,
    ) -> BestScoresTable {
        BestScoresTable {
            title: title.into(),
            heading: heading.into(),
            subheading: String::new(),
            rows,
        }
    }
}

/// One score of a program's best scores ([`BestScoresTable::rows`]). Build one with
/// [`BestScoreRow::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BestScoreRow {
    /// The driver's name: 1 to [`MAX_RESULT_NAME_CHARS`](crate::limits::MAX_RESULT_NAME_CHARS)
    /// characters, or `text:<key>`, one line, cut to its column.
    pub name: String,
    /// The driver's nationality, by the game's number of it, 0 to
    /// [`MAX_FLAG`](crate::page::MAX_FLAG), as [`ResultRow::nation`].
    pub nation: u8,
    /// The car, by its id ([`CarRecord::id`](crate::query::CarRecord::id)), such as `game:4`:
    /// its small picture is drawn in the row. A car that is not in force stops the program.
    pub car: String,
    /// The score, the program's own figure: 0 to
    /// [`MAX_BEST_SCORE`](crate::limits::MAX_BEST_SCORE). The game works out none.
    pub score: u32,
    /// `true`: the row is drawn in the game's marked colours, as the game marks the player's new
    /// scores.
    pub marked: bool,
}

impl BestScoreRow {
    /// The score `score` of the driver `name` of the nationality `nation` in the car `car`, not
    /// marked. Set the fields to change the rest.
    pub fn new(
        name: impl Into<String>,
        nation: u8,
        car: impl Into<String>,
        score: u32,
    ) -> BestScoreRow {
        BestScoreRow {
            name: name.into(),
            nation,
            car: car.into(),
            score,
            marked: false,
        }
    }
}

/// What the game's review menu offers ([`GameScreen::Review`]). Build one with [`Review::new`].
///
/// Every text may be `text:<key>`. The title and the leaving item's label are the program's own
/// and required: the menu never shows the game's title or the game's words for where the player
/// goes next.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Review {
    /// The screen's title, in the title bar at the top right, in capitals: 1 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Required:
    /// an empty title stops the program.
    pub title: String,
    /// The label of the first item, which goes on to the program's next race ("next stage",
    /// "on to round 3"): 1 to [`MAX_REVIEW_ITEM_CHARS`](crate::limits::MAX_REVIEW_ITEM_CHARS)
    /// characters. `None`: the program has no next race, and the menu has no such item (it
    /// opens on "watch the replay"). An empty label stops the program.
    pub next: Option<String>,
    /// The label of the last item, which leaves the review to where the program's flow goes on
    /// ("main menu", "back to the season"): 1 to
    /// [`MAX_REVIEW_ITEM_CHARS`](crate::limits::MAX_REVIEW_ITEM_CHARS) characters. Required: an
    /// empty label stops the program.
    pub leave: String,
}

impl Review {
    /// The review under the title `title` whose last item, labelled `leave`, leaves it, with no
    /// next race. Set [`Review::next`] to offer one.
    pub fn new(title: impl Into<String>, leave: impl Into<String>) -> Review {
        Review {
            title: title.into(),
            next: None,
            leave: leave.into(),
        }
    }
}

/// How the player closed a screen a program showed ([`ScreenClosedIn::answer`]). Which answers
/// a screen gives is said at its variant of [`GameScreen`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ScreenAnswer {
    /// The player went on (Enter, or a click) from a screen that only shows something, or took
    /// the next item of [`GameScreen::Review`] ([`Review::next`]).
    Continue,
    /// The player left the screen with Esc, without answering it.
    Back,
    /// The player answered yes to a question.
    Yes,
    /// The player answered no to a question.
    No,
    /// The number the player chose: the players of [`GameScreen::Players`], from
    /// [`PlayersScreen::fewest`] to [`PlayersScreen::most`], taking turns.
    Count(u32),
    /// The number of players the player chose to race together on one split screen
    /// ([`PlayersScreen::split_screen`]): 2 to 4, within [`PlayersScreen::fewest`] to
    /// [`PlayersScreen::most`].
    SplitScreen(u32),
    /// The item the player took on [`GameScreen::Ring`], by its place in [`RingScreen::items`]
    /// (from 0).
    Index(u32),
    /// The stage the player took on [`GameScreen::ChooseStage`]: its number and the way it is
    /// driven.
    Stage(StageRef),
    /// The player took the item that leaves [`GameScreen::Review`] ([`Review::leave`]).
    Leave,
}

impl ScreenAnswer {
    fn write(self, out: &mut Out) {
        match self {
            ScreenAnswer::Continue => out.u8(0),
            ScreenAnswer::Back => out.u8(1),
            ScreenAnswer::Yes => out.u8(2),
            ScreenAnswer::No => out.u8(3),
            ScreenAnswer::Count(count) => out.u8(4).u32(count),
            ScreenAnswer::Index(index) => out.u8(5).u32(index),
            ScreenAnswer::Stage(stage) => {
                out.u8(6);
                stage.write(out);
                out
            }
            ScreenAnswer::SplitScreen(count) => out.u8(7).u32(count),
            ScreenAnswer::Leave => out.u8(8),
        };
    }

    fn read(f: &mut Fields<'_>) -> Option<ScreenAnswer> {
        Some(match f.u8()? {
            0 => ScreenAnswer::Continue,
            1 => ScreenAnswer::Back,
            2 => ScreenAnswer::Yes,
            3 => ScreenAnswer::No,
            4 => ScreenAnswer::Count(f.u32()?),
            5 => ScreenAnswer::Index(f.u32()?),
            6 => ScreenAnswer::Stage(StageRef::read(f)?),
            7 => ScreenAnswer::SplitScreen(f.u32()?),
            8 => ScreenAnswer::Leave,
            _ => return None,
        })
    }
}

/// What the handler of [`Event::ScreenClosed`](crate::event::Event::ScreenClosed) is told: how a
/// screen the program showed was closed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ScreenClosedIn {
    /// The token the program wrote in its [`ScreenSpec`].
    pub token: u64,
    /// What the player did: one of the answers the screen gives.
    pub answer: ScreenAnswer,
}

impl ScreenClosedIn {
    /// The input of the end of the screen `token`, closed with `answer`. For a program's own
    /// tests, which call its handlers with inputs of their making: the game makes the ones a
    /// handler is given.
    pub fn new(token: u64, answer: ScreenAnswer) -> ScreenClosedIn {
        ScreenClosedIn { token, answer }
    }
}

impl ScreenClosedIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        out.u64(self.token);
        self.answer.write(&mut out);
        let mut block = BlockWriter::new();
        block.record(tag::IN_SCREEN_CLOSED, &out.finish()?)?;
        Ok(block.finish())
    }

    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<ScreenClosedIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_SCREEN_CLOSED).ok()?)?;
        Some(ScreenClosedIn {
            token: rec.fields.u64()?,
            answer: ScreenAnswer::read(&mut rec.fields)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> [ScreenSpec; 19] {
        let mut question = Question::new("Sure?");
        question.title = "Leave".into();
        let mut picture = PictureScreen::new(PictureSource::Own("programs/a.png".into()));
        picture.title = "text:welcome".into();
        picture.speech = Some("programs/welcome.wav".into());
        let mut players = PlayersScreen::new(1, 3);
        players.title = "Drivers".into();
        players.split_screen = true;
        let mut locked = RingItem::new("Final");
        locked.object = Some(MenuObject::Picture("programs/cup.png".into()));
        locked.locked = Some("Win the cup first".into());
        let mut car = RingItem::new("text:car");
        car.object = Some(MenuObject::Car(4));
        let mut ring = RingScreen::new(alloc::vec![RingItem::new("Cup"), locked, car]);
        ring.start = 2;
        let mut choice = StageChoice::new(alloc::vec!["game:0".into(), "sample:cup".into()]);
        choice.backwards = false;
        let mut page = StagePage::new(
            alloc::vec![StageRef::new(3, false), StageRef::new(1000, true)],
            "text:cup",
        );
        page.title = "Next".into();
        page.start = Some(13 * 60 + 5);
        page.weather = "Dry and cold".into();
        page.note = "Two\nlines".into();
        page.records = false;
        let mut itinerary = Itinerary::new(alloc::vec![
            ItineraryRow::Service {
                name: String::new(),
                start: 9 * 60,
            },
            ItineraryRow::Stage {
                name: "Cup stage".into(),
                metres: 12_345,
                start: 9 * 60 + 40,
            },
        ]);
        itinerary.heading = "Cup rally".into();
        itinerary.marked = Some(1);
        let mut mine = ResultRow::new("text:me", 39, "sample:van", ResultTime::Retired);
        mine.marked = true;
        let mut results = ResultsTable::new(
            "Results",
            "Cup rally",
            alloc::vec![
                ResultRow::new("Ann", 0, "game:4", ResultTime::Time(61_230)),
                mine,
                ResultRow::new("Bo", 7, "game:0", ResultTime::NotFinished),
            ],
        );
        results.subheading = "Stage 2/6: Quarry run".into();
        let mut standings = results.clone();
        standings.points_heading = Some("text:points".into());
        standings.rows[0].points = 99_999;
        standings.rows[2].points = 7;
        let mut player = PlayerResult::new("Result", "Cup rally", "text:me", 3, "sample:van");
        player.subheading = "Stage 1/1: Quarry run".into();
        player.time_ms = Some(183_450);
        player.top_speed_tenths_mph = Some(1_234);
        let mut banner = Banner::new("text:lost");
        banner.title = "Level 3".into();
        banner.second_line = "Better luck next time".into();
        let mut ann = PlayersRow::new("Ann", 0, "game:4");
        ann.time_ms = Some(61_230);
        ann.top_speed_tenths_mph = Some(1_000);
        ann.points = 10;
        let mut stage_players = PlayersTable::new(
            "Results",
            "Cup rally",
            alloc::vec![ann, PlayersRow::new("text:me", 39, "sample:van")],
        );
        stage_players.subheading = "Stage 1/1".into();
        stage_players.points_heading = Some("text:points".into());
        let mut mine = BestTimeRow::new("text:me", 39, "sample:van", 61_500);
        mine.marked = true;
        let mut best = BestTimesTable::new(
            "Best times",
            "Cup rally",
            alloc::vec![BestTimeRow::new("Ann", 0, "game:4", 61_230), mine],
        );
        best.subheading = "Stage 1/1".into();
        let mut mine = BestScoreRow::new("text:me", 39, "sample:van", 120);
        mine.marked = true;
        let mut scores = BestScoresTable::new(
            "Best scores",
            "Cup",
            alloc::vec![BestScoreRow::new("Ann", 0, "game:4", 9_999_999), mine],
        );
        scores.subheading = "Class A".into();
        let mut review = Review::new("Review", "text:season");
        review.next = Some("Round 3".into());
        [
            ScreenSpec::new(7, GameScreen::Question(question)),
            ScreenSpec::new(u64::MAX, GameScreen::Picture(picture)),
            ScreenSpec::new(
                0,
                GameScreen::Picture(PictureScreen::new(PictureSource::Stage {
                    place: 41,
                    country: true,
                })),
            ),
            ScreenSpec::new(3, GameScreen::Players(players)),
            ScreenSpec::new(4, GameScreen::Ring(ring)),
            ScreenSpec::new(5, GameScreen::ChooseStage(choice)),
            ScreenSpec::new(6, GameScreen::StageDetails(page)),
            ScreenSpec::new(
                7,
                GameScreen::StageDetails(StagePage::new(
                    alloc::vec![StageRef::new(0, false)],
                    "Cup",
                )),
            ),
            ScreenSpec::new(8, GameScreen::Itinerary(itinerary)),
            ScreenSpec::new(9, GameScreen::Results(results)),
            ScreenSpec::new(15, GameScreen::Results(standings)),
            ScreenSpec::new(10, GameScreen::PlayerResult(player)),
            ScreenSpec::new(
                11,
                GameScreen::PlayerResult(PlayerResult::new("R", "H", "Bo", 0, "game:0")),
            ),
            ScreenSpec::new(12, GameScreen::Banner(banner)),
            ScreenSpec::new(13, GameScreen::PlayersResults(stage_players)),
            ScreenSpec::new(14, GameScreen::BestTimes(best)),
            ScreenSpec::new(16, GameScreen::BestScores(scores)),
            ScreenSpec::new(17, GameScreen::Review(review)),
            ScreenSpec::new(18, GameScreen::Review(Review::new("R", "Leave"))),
        ]
    }

    #[test]
    fn a_spec_round_trips_and_a_cut_one_is_refused() {
        for spec in samples() {
            let mut out = Out::new(1);
            spec.write(&mut out);
            let bytes = out.finish().unwrap();
            assert_eq!(
                ScreenSpec::read(&mut Rec::open(&bytes).unwrap().fields),
                Some(spec.clone())
            );
            for cut in 2..bytes.len() {
                assert_eq!(
                    ScreenSpec::read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                    None,
                    "cut at {cut}"
                );
            }
        }
        // A screen of a code no screen has is no spec.
        let mut out = Out::new(1);
        out.u64(1).u8(200);
        let bytes = out.finish().unwrap();
        assert_eq!(
            ScreenSpec::read(&mut Rec::open(&bytes).unwrap().fields),
            None
        );
    }

    #[test]
    fn every_answer_round_trips_and_an_unknown_one_is_refused() {
        for answer in [
            ScreenAnswer::Continue,
            ScreenAnswer::Back,
            ScreenAnswer::Yes,
            ScreenAnswer::No,
            ScreenAnswer::Count(3),
            ScreenAnswer::Index(u32::MAX),
            ScreenAnswer::Stage(StageRef::new(1004, true)),
            ScreenAnswer::SplitScreen(4),
            ScreenAnswer::Leave,
        ] {
            let given = ScreenClosedIn::new(9, answer);
            assert_eq!(ScreenClosedIn::parse(&given.block().unwrap()), Some(given));
        }
        let mut out = Out::new(1);
        out.u64(1).u8(9);
        let mut block = BlockWriter::new();
        block
            .record(tag::IN_SCREEN_CLOSED, &out.finish().unwrap())
            .unwrap();
        assert_eq!(ScreenClosedIn::parse(&block.finish()), None);
        assert_eq!(ScreenClosedIn::parse(&[]), None);
    }
}
