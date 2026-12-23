# widgets_gallery: the program

The source of the sample mod [widgets_gallery](../../../mods/widgets_gallery/README.md): a page with every widget a
program's page can show. That page says what the player sees and how to try it; this one walks through the mod's
files and the program's code.

## The files

The mod has two halves: what the game loads, in `mods/widgets_gallery/`, and the program's source, here in
`tools/programs/widgets_gallery/`. The code names the files of the first half by their place in the mod's folder.

| File | What it is for |
| --- | --- |
| `mods/widgets_gallery/mod.toml` | the manifest: the mod's id, its name and description (keys of `lang/en.toml`), and its one program |
| `mods/widgets_gallery/lang/en.toml` | the words of every `text:` key the code names: the menu entry (`entry`), the pages' titles, labels, column heads, help lines and captions |
| `mods/widgets_gallery/programs/gallery.png` | the picture `PictureSource::Own("programs/gallery.png")` shows first in the carousel of page 4 |
| `mods/widgets_gallery/programs/welcome.png` | the picture page 5 shows on the game's welcome screen: 800 by 600 pixels, the size of the screen |
| `mods/widgets_gallery/programs/widgets_gallery.wasm` | the built program (made by the build, not kept in git) |
| `mods/widgets_gallery/README.md` | what the player sees and how to try it |
| `tools/programs/widgets_gallery/Cargo.toml` | the crate: its name and its one dependency, the API crate `rc2k_program` |
| `tools/programs/widgets_gallery/src/lib.rs` | the whole program |

## How it works

### The manifest

`mod.toml` names the program. The mod's name and description are keys of `lang/en.toml`:

```toml
id = "widgets_gallery"
name = "text:name"
description = "text:description"
default_language = "en"

[[programs]]
file = "programs/widgets_gallery.wasm"
api = 1
kind = "interface"
```

`kind = "interface"` is a program that adds to the game's menus, pages and HUD. `api = 1` is the version of the
API it was written for.

### The program, top to bottom

`src/lib.rs` is read from the top. It has five functions the game calls, and one for each page. A **page** is a
screen the program describes as a title and a list of widgets; the game lays it out in its own style, and it works
with keys, pads and the mouse as the game's own pages do. A **token** is a number the program chooses for a
widget; the game gives it back when the player changes that widget.

The file begins with the pages' numbers (`WIDGETS_PAGE` to `PICTURES_PAGE`), which the program chooses:
`Action::OpenPage` names one and `build_page` is asked for it by the same number. Then come the widgets' tokens
(`TOGGLE`, `CHOICE`, ...). Then a `thread_local!` block holds what the widgets show (`ON`, `CHOSEN`, `LAPS`,
`DAMAGE`, `DRIVER`, `PRESSES`, `SHOWN`). The program is started once and stays in memory while the mod is on, so
these keep their values between the game's calls. They start again each time the game starts; what must be there
the next day goes in the program's store ([career_test](../career_test/README.md)).

**1. `init`: which function the game calls for what.** The game calls `init` once, when it starts the program.
The answer is a `Handlers`, with one line for each event the program handles:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the rally modes menu opens, call `rally_modes_entries`: I add an entry to it."
    handlers.menu_entries(Place::RallyModes, rally_modes_entries);
    // "When the player picks my entry, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "When one of my pages is to be shown, call `build_page` for its widgets."
    handlers.page_build(build_page);
    // "When the player changes a widget of one of my pages, call `page_changed`."
    handlers.page_event(page_changed);
    // "When a game screen I showed is closed, call `screen_closed`."
    handlers.screen_closed(screen_closed);
    Ok(handlers)
}
```

The last line of the file, `rc2k_program::interface_program!(init);`, connects `init` to the game.

**2. `rally_modes_entries`: the menu entry.** The game calls it each time it builds the rally modes menu. The
answer adds one entry: its key (`gallery`, the program's own name for it) and its label (`text:entry`, the key
`entry` of `mods/widgets_gallery/lang/en.toml`, whose line `entry = "Widgets"` gives the words the menu shows).

```rust
fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    entries.add.push(Entry::new("gallery", "text:entry"));
    Ok(entries)
}
```

**3. `entry_picked`: the pick.** The game calls it when the player picks an entry of this program. The answer is
an `Action`, what the game does next: here, open the program's page number 1.

```rust
fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenPage(WIDGETS_PAGE))
}
```

**4. `build_page`: the page.** The game calls it each time it is about to show a page of the program, with the
page's number (the one `OpenPage` named). The answer is a `Page`: a title and a list of `Widget`s from the top of
the screen down. `build_page` only picks the function of the page asked for and gives a `Failure` for any other
number.

**5. `page_changed`: a change.** The game calls it when the player changes a widget or presses a button, with
the widget's token and its new value (`PageValue`). The program keeps the value and answers what happens next:

```rust
match (change.token, change.value) {
    // A switch tells its new state, a choice the place of its option, a number and a
    // slider their value, a text entry the text.
    (TOGGLE, PageValue::Bool(on)) => ON.set(on),
    (CHOICE, PageValue::Index(option)) => CHOSEN.set(option),
    (NUMBER, PageValue::Int(laps)) => LAPS.set(laps),
    (SLIDER, PageValue::Int(damage)) => DAMAGE.set(damage),
    (NAME, PageValue::Text(text)) => DRIVER.set(text),
    // A button tells nothing but that it was pressed.
    (BUTTON, PageValue::None) => PRESSES.set(PRESSES.get() + 1),
    // A question tells the answer: `true` is yes.
    (RESET, PageValue::Bool(true)) => LAPS.set(3),
    // A carousel tells the place of the picture now in front.
    (CAROUSEL, PageValue::Index(picture)) => SHOWN.set(picture),
    // The three buttons that open the other pages.
    (OPEN_RESULTS, PageValue::None) => return Ok(Action::OpenPage(RESULTS_PAGE)),
    (OPEN_COLUMNS, PageValue::None) => return Ok(Action::OpenPage(COLUMNS_PAGE)),
    (OPEN_PICTURES, PageValue::None) => return Ok(Action::OpenPage(PICTURES_PAGE)),
    (OPEN_SCREENS, PageValue::None) => return Ok(Action::OpenPage(SCREENS_PAGE)),
    // The two buttons of page 5 show a game screen each.
    (ASK_QUESTION, PageValue::None) => return Ok(question_screen()),
    (SHOW_PICTURE, PageValue::None) => return Ok(picture_screen()),
    // Anything else (a list or table row picked, a question answered no) changes nothing.
    _ => {}
}
Ok(Action::Nothing)
```

After `Action::Nothing` the game calls `build_page` again for the same page, which reads the new value back:
that is how the page follows the change.

**6. `widgets_page`** is page 1: one widget of each kind, each with a comment in the source. It builds the
table's `Column`s (a kind of cell, a head and a `weight`, the share of the width) and `TableRow`s (a cell for each
column; a row with a token can be picked; `highlight` draws it in the colour of the player's own row) and two
`ListItem`s (a label, a value, and `enabled = false` for a row that cannot be picked). The page is:

| Widget | What it is |
| --- | --- |
| `Heading` | a line of text that titles the widgets under it |
| `Toggle` | a switch: Enter turns it on and off |
| `Choice` | one of a few options: Enter goes to the next |
| `Number` | a whole number from 1 to 9: left and right change it by 1 |
| `Entry` | a text of at most 12 characters the player types |
| `Ask` | a row that asks a yes or no question when it is picked |
| `Slider` | a number from 0 to 100 shown as a bar: left and right change it by 10 |
| `Table` | the columns and rows above |
| `List` | the two rows above |
| `Button` | a button that counts its presses |
| `Fact` | a label and a value the player cannot change (the count of presses) |
| `State` | not a row: it changes how the row with its token is shown (a tick or cross for the switch, a colour for a list row, a line of help under the rows) |

The page ends with four buttons that open the other pages.

**7. `results_page`** is page 2: a table laid out as the game's results pages lay theirs. Its first widget is
`Widget::Layout(PageLayout::Results)`, which is not a row: it says how the page's rows are laid on the screen.
The columns are text, a flag, a name, a car and two of `ColumnKind::Figures`, which end at the column's right
edge. One row is made for each of nine drivers in a loop, and the row named "Player" is highlighted.

**8. `columns_page`** is page 3: `Widget::Layout(PageLayout::Columns)` puts the first half of the rows down the
left column and the rest down the right. It uses the same choice, switch, number and slider as page 1, with the
same tokens and the same statics, so a change here is seen there, and adds a `Gauge`, a bar the player cannot
change.

**9. `pictures_page`** is page 4: a `Widget::Carousel` with one picture of each kind a page can show, as a
`PictureSource`: `Own` (a PNG file of the mod's own `programs/` folder), `Slide` (a picture of the game's
slideshow of a car), `Car` (the 3D model of a car, turning) and `Stage` (the route of a stage, with the map of
its country or without). Left and right go from one to the next; the caption of the one in front is on the button
at the foot of the screen.

**10. `screens_page`** is page 5: fourteen buttons and a `Fact`, on two pages of the page selector. A page is the program's own (the game lays out its
widgets); the buttons show **game screens** instead: the game's own screens, with the mod's words, picture or
offer in place of the game's, and a line "mod: Widgets gallery" under their title. The buttons answer with
`question_screen()`, `picture_screen()`, `players_screen()`, `ring_screen()`, `stage_screen()`,
`stage_page_screen()`, `stage_pages_screen()`, `itinerary_screen()`, `results_screen()`,
`player_result_screen()`, `banner_screen()`, `players_results_screen(points)` and `best_times_screen()`:

```rust
fn question_screen() -> Action {
    let mut question = Question::new("text:q_text");
    question.title = "text:q_title".into();
    let spec = ScreenSpec::new(QUESTION_SCREEN, GameScreen::Question(question));
    Action::ShowScreen(Box::new(spec))
}
```

`GameScreen::Question` is the game's "are you sure?" screen with the question `q_text`; `GameScreen::Picture` (in
`picture_screen`) is the game's welcome screen with `programs/welcome.png` over the whole screen.
`GameScreen::Players` (in `players_screen`) is the single rally's ring of helmets offering two to four players;
`GameScreen::Ring` (in `ring_screen`) is the rally modes menu's ring with five `RingItem`s: a game object, a car, the
mod's `programs/gallery.png`, the object a mod's entry has when it names none, and a stopwatch that is `locked`;
`GameScreen::ChooseStage` (in `stage_screen`) is the stage choice with the rallies `game:0` and `game:3`:

```rust
fn stage_screen() -> Action {
    let mut choice = StageChoice::new(vec!["game:0".into(), "game:3".into()]);
    choice.title = "text:s_title".into();
    Action::ShowScreen(Box::new(ScreenSpec::new(
        STAGE_SCREEN,
        GameScreen::ChooseStage(choice),
    )))
}
```

`GameScreen::StageDetails` (in `stage_page_screen`) is the page a championship shows before a stage, for the game's
stage 62, with the mod's own line over it, start (7:45, in minutes after midnight), weather and description, and
without its best time and top speed (`records` false); the map, length, surface and temperature are the stage's own:

```rust
fn stage_page_screen() -> Action {
    let mut page = StagePage::new(vec![StageRef::new(62, false)], "text:sp_heading");
    page.title = "text:sp_title".into();
    page.start = Some(7 * 60 + 45);
    page.weather = "text:sp_weather".into();
    page.note = "text:sp_note".into();
    page.records = false;
    Action::ShowScreen(Box::new(ScreenSpec::new(
        STAGE_PAGE_SCREEN,
        GameScreen::StageDetails(page),
    )))
}
```

`stage_pages_screen` gives three stages and its heading (a stage page always gives its own: the page never shows the
name the game gives a stage's rally): the page is then the one the service area opens, its stage heading a button
whose arrows turn through the stages, everything else the stages' own. `GameScreen::Itinerary` (in
`itinerary_screen`) lists a rally of the mod's own: `ItineraryRow::Service` and `ItineraryRow::Stage` rows with
names, lengths in metres and start times in minutes after midnight; the second service has no name, so the game
gives it its own ("service area B"), and `marked` draws the third row in the marked colours:

```rust
ItineraryRow::Stage {
    name: "Forest loop".into(),
    metres: 12_750,
    start: at(9, 40),
},
```

`GameScreen::Results` (in `results_screen`) is the championship's results table with the drivers of the mod's own
rally: each `ResultRow` has a name, a flag's number, a car's id and a `ResultTime`, fastest first, then a driver who
retired and one who did not finish; the player's row is `marked`, so the table opens on its page (rows 11 to 15). The
title and the line over the table are required, as the game's own results always have them:

```rust
let mut player = ResultRow::new("text:rs_player", 0, "game:2", ResultTime::Time(3_995_010));
player.marked = true;
rows.insert(10, player);
rows.push(ResultRow::new("Nils Berg", 12, "game:1", ResultTime::Retired));
rows.push(ResultRow::new("Ann Kerr", 0, "game:5", ResultTime::NotFinished));
let mut table = ResultsTable::new("text:rs_title", "text:sp_heading", rows);
table.subheading = "text:rs_line".into();
```

The same table shows the mod's own standings (in `standings_screen`): with `points_heading` the column of the gaps
holds each row's `points` under the mod's own head, and the rows are in the program's order (here the most points
first), not their times':

```rust
row.points = points;
// ...
table.points_heading = Some("text:pp_points".into());
```

`GameScreen::PlayerResult` (in `player_result_screen`) is the single rally's result page of one driver, the
player of the mod's own rally: its title and heading (required, as on the results table), a second line, the name,
flag and car, the time in milliseconds and the top speed in tenths of a mile an hour (the game shows it in the
player's units). A page with no time (`None`) shows the game's words for it and no top speed:

```rust
let mut result = PlayerResult::new(
    "text:pr_title",
    "text:sp_heading",
    "text:rs_player",
    0,
    "game:2",
);
result.subheading = "text:pr_line".into();
result.time_ms = Some(192_450);
result.top_speed_tenths_mph = Some(987);
```

`GameScreen::Banner` (in `banner_screen`) is the arcade's "level lost" screen with the mod's words
`Banner::new("text:bn_text")` in the middle and its `second_line` under them, as the game's own banner has two;
its title may be left empty, as the game's own banner has none.

`GameScreen::PlayersResults` (in `players_results_screen`) is the results of the players of one stage: one to four
`PlayersRow`s, each with a name, a flag, a car, a time and a top speed (`None` for none) and points. Without
`points_heading` it is the time trial's page; with it, the single rally's page of three or four players, with a
points column under the mod's own head. The program gives every figure, the points too:

```rust
let mut table = PlayersTable::new("text:pp_title", "text:sp_heading", rows);
table.subheading = "text:pr_line".into();
if points {
    table.points_heading = Some("text:pp_points".into());
}
```

`GameScreen::BestTimes` (in `best_times_screen`) is the time trial's best times page with the mod's own list: up to
ten `BestTimeRow`s, fastest first, each with a name, a flag, a car and a time; `marked` draws a row in the game's
highlight (the player's own). The program keeps its list; the game keeps none of it:

```rust
let mut own = BestTimeRow::new("text:rs_player", 0, "game:2", 189_310);
own.marked = true;
```

`GameScreen::BestScores` (in `best_scores_screen`) is the championship's best scores page with the mod's own list:
up to ten `BestScoreRow`s, the highest score first, each with a name, a flag, a car and a score the program works
out; `marked` draws a row in the game's highlight (the player's new score):

```rust
let mut own = BestScoreRow::new("text:rs_player", 0, "game:2", 112);
own.marked = true;
```

`GameScreen::Review` (in `review_screen`) is the single rally's review menu with the mod's title and its two
items: `Review::new` takes the title and the leaving item, and `next` the label of the next item (`None`: no next
item, the menu starts on "view replay"). The game's "view replay", "save replay" and "options" are between them; the
replay items act on the last race driven when the program started it, so the page's "Drive a stage" button
(`gallery_race`, an `Action::StartRace` of the game's stage 41 as a time trial) comes first:

```rust
let mut review = Review::new("text:rv_title", "text:rv_leave");
if next {
    review.next = Some("text:rv_next".into());
}
```

`stage_times_screen` reads the game's own best times of its stage 41 with a query: they are rows of
`Topic::Records` (`RecordRow`), asked for by the stage and the list (`QueryArgs::stage_times`, `true` for the time
trial's), each time in hundredths of a second. It shows them on the best times page, in milliseconds, the stage's
name (a query of the stages) over the list; a row whose car is not in force is left out, since the page draws each
row's car:

```rust
let stage = StageRef::new(TIMES_STAGE, false);
let times = match guest::query::<RecordRow>(&QueryArgs::stage_times(stage, true), QUERY_ROOM) {
    Ok(times) => times,
    Err(e) => return message(format!("The stage's best times cannot be read: {e}")),
};
```

`QUESTION_SCREEN`, `PICTURE_SCREEN`, `PLAYERS_SCREEN`, `RING_SCREEN`, `STAGE_SCREEN`, `STAGE_PAGE_SCREEN`,
`STAGE_PAGES_SCREEN`, `ITINERARY_SCREEN`, `RESULTS_SCREEN`, `PLAYER_RESULT_SCREEN`, `BANNER_SCREEN`,
`PLAYERS_RESULTS_SCREEN`, `BEST_TIMES_SCREEN`, `STANDINGS_SCREEN`, `BEST_SCORES_SCREEN`, `REVIEW_SCREEN` and `STAGE_TIMES_SCREEN` are the screens' tokens, numbers the program chooses.

**11. `screen_closed`: a screen closed.** The game calls it when the player closes a game screen the program
showed, with the screen's token and the player's answer (`ScreenAnswer`): `Yes` or `No` for the question,
`Continue` for the picture, the stage pages, the itinerary, the results table (with points or not), the result page, the banner,
the players' results, the best times and the best scores, and the review's next item (the program answers it
with `gallery_race`: the stage again), `Leave` for the review's leaving item,
`Count(n)` for the players, `Index(i)` for the ring's item, `Stage(stage)` for the stage
(its number and way, as `CourseRef::Stage` takes it), and `Back` when the player left with Escape or a choice's way
back. The program keeps the words for it in `LAST_ANSWER`, for the line "Last answer" of page 5, and answers `Action::Nothing`: the player is back on page
5, which the game builds again. The `match` ends with `_ =>`, since a later version of the game may add answers.

### The texts

Every label is a key: `"text:toggle"` is shown as the words `toggle = "..."` has in `lang/en.toml`, or in the
file of the player's language when the mod has one. Add `lang/pt.toml` with the same keys to translate the
page.

## Building this sample

`tools/programs/build_mods.sh` builds the program with the other samples and copies it to
`mods/widgets_gallery/programs/widgets_gallery.wasm`. Its `Cargo.toml` names the API crate by its path, as every
sample of the repository does.

## Make your own

1. In the game's folder run `rc2k --new-mod my_page --mod-name "My page" --program`. It makes the mod
   (`mods/my_page/`) and a Rust project for its program (`mod_sources/my_page/`).
2. Build with the project's script: `./build.sh` (Linux, macOS, Steam Deck) or `build.cmd` (Windows). Do not use
   `cargo build`: cargo only compiles. The script also copies the program into the mod and has the game check it.
3. The new program draws a line of HUD. To make it a page instead, replace the handler in its `init` with the
   four of this sample (`menu_entries`, `menu_pick`, `page_build`, `page_event`) and copy the four functions
   with one widget, the `Button`. Take the `[[hud_pieces]]` table out of the mod's `mod.toml`.
4. Run the build script again. A page the game does not take stops the program with the reason, on the mods
   page and in `rc2k.log`.

## Wiki

- [Interface programs](../../../wiki/modding/Program-interface.md): menus, pages and every widget
- [Mod programs](../../../wiki/modding/Mod-programs.md)
- [The API](../../../wiki/modding/Program-API.md)
- [Mod texts](../../../wiki/modding/Mod-texts.md)
