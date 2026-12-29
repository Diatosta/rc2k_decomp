# Interface programs: pages and the game's screens

*Category: [Modding](Modding)*

The pages an [interface program](Program-interface) shows: pages of its own made of widgets, the game's own screens shown with the program's content, and the questions a program asks the game.

## Pages

A page is data: a title and widgets, laid out by the game in its own style under the mod's name.
A program makes its pages when the game asks (`page.build`, given the page's number) and opens one with the verb
`OpenPage(n)` from the pick of its entry, from a change on a page or from a result event.

| Widget | Fields |
| --- | --- |
| `Text` | a paragraph |
| `List` | items `ListItem { label, value, enabled, token }` |
| `Choice` | `token`, `label` (may be empty), `options` (1 to 64), `selected` |
| `Toggle` | `token`, `label`, `on` |
| `Number` | `token`, `label`, `min`, `max`, `step`, `value`, `decimals` (0 to 6) |
| `Slider` | `token`, `label`, `min`, `max`, `step`, `value` (whole numbers, `min` below `max`) |
| `Button` | `token`, `label` |
| `Entry` | `token`, `label`, `text`, `max` (1 to 24 characters; `text` no longer than `max`): a text the player types |
| `Ask` | `token`, `label`, `question`: a row that asks a yes or no question when picked |
| `Picture` | `source`, `rows` (2 to 8): a picture laid over that many rows of the page ([below](#picture-and-carousel)) |
| `Carousel` | `token`, `items` (1 to 12: `caption`, `source`), `selected`, `rows` (2 to 8): a choice among pictures and cars on a ring ([below](#picture-and-carousel)) |
| `Divider` | no fields: ends the page's header (at most one to a page) |
| `Backdrop` | `style` (`Panel` or `Frame`; at most one to a page, no row): one of the game's see-through blue backdrops behind the page ([below](#backdrop-and-layout)) |
| `Layout` | `layout` (`List`, `Results` or `Columns`; at most one to a page, no row): how the rows are laid on the screen ([below](#backdrop-and-layout)) |
| `Fact` | `label`, `value`: a line that cannot be changed |
| `Heading` | a line of text in the game's heading style, over the rows that follow |
| `Gauge` | `label`, `value`, `max`: a bar, filled to `value` of `max`, that cannot be changed |
| `State` | `token`, `enabled`, `highlight`, `tick`, `help`, `tip`: how the widget, list item or table row with that token is shown (not a row itself) |
| `Table` | `columns` (1 to 6: `head`, `weight` 1 to 8, `right`, `kind`, `color`), `rows` (`cells` as many as the columns, `highlight`, `token`) |

### Picture and carousel

A picture's `source`:

| `source` | The picture |
| --- | --- |
| `Own(file)` | A PNG of the mod's own `programs/` folder (`programs/car.png`). |
| `Slide { car, number }` | Picture `number` (1 to 99) of car `car` (0 to 23) of the game's car slideshow. |
| `Stage { place, country }` | The picture the stage page lays for a stage. `place` is one of the game's 36 course numbers (21 to 26, 31 to 36 ... 71 to 76, as the stage records give them) or a mod's stage from 1000 on. A stage of the game shows its route map; a mod's stage its own menu picture, or else its base stage's route map. With `country`, the game's map of the country is under it, as the stage page shows it. |

A `Carousel` is a choice among pictures:

- An item's `source` is a `Picture`'s, or `Car(number)`: a car of the game's from 0 to 255 whose 3D model turns
  on the ring as the car choice's cars do, drawn by the game's own car drawing. The cars the mods in force add
  count; a number of no car in force refuses the page. A `Car` is no `Picture`'s source.
- The chosen item's picture is laid over `rows` rows of the page as a `Picture` is. While the row is the one
  chosen, its caption is on the caption button at the foot of the screen with the arrows (where the page arrows'
  rows caption goes otherwise).
- Left, right and Enter step to the next or the item before, round the ends, and tell the program (`Index`, the
  item's place) with the page built again.
- A carousel mixes pictures and cars in one ring. It counts as a picture (a page holds two pictures and
  carousels together) and is refused on a layout other than the list's.
- The ring stands where the car choice's does: the chosen item in front, the one before and the next beside it
  and a little behind. A key turns the ring at the menus' own speed (with their click), the item that arrives
  coming forward as the one that leaves goes back.
- Every item's picture is read when the page is built.

### Backdrop and layout

A `Backdrop` puts one of the game's see-through blue backdrops behind the page, tinted into the page's
background so the page's pictures lie over it. Either style leaves the black title band at the top and the
black bar along the bottom of the menus' picture as they are.

| `style` | Covers |
| --- | --- |
| `Panel` | The whole page but the middle of the bottom bar, as the service area's and results pages have it. |
| `Frame` | The two-column pages' top bar, side bars and bottom bar, and, on a page with the `Columns` layout, the rule between the columns. |

A `Layout` says how the rows are laid on the screen:

| `layout` | The rows |
| --- | --- |
| `List` | The default: the mods' own list screen, its first row where the game's settings lists start. A page with a `Picture` has this layout (a picture lies over the list's rows: another layout with one is refused). |
| `Results` | As the game's results and standings pages: the first row, a table's head, where the game's results pages have their heads; a row each 23 pixels; a table running from the left margin to the right; the `Panel` backdrop behind unless the page names one. |
| `Columns` | The screen's ten rows in two columns as the game's two-column pages: the first five down the left column, the rest down the right; the first row where the game's saved-games page starts its names; a rule under each row; the `Frame` backdrop behind unless the page names one. |

### How the rows are drawn

A `Picture` takes its `rows` rows (blank, never picked) and the game draws the picture over them at the left, as large
as the rows' height and 320 pixels of width allow and in the picture's own proportions (a PNG of 8 bits a channel, with or without an alpha channel: a pixel's alpha lets the page show through, and no colour is clear in its place; the game's own slideshow pictures keep the game's pictures' magenta as clear). A picture never straddles the end of a screen of a long page: when the screen's last rows would cut it, the page puts blank rows before it, so that it starts the next screen (a picture in the header stays in the header). A page holds at most two pictures, a file may be at most 8 MiB and 2048 pixels on a
side; a picture whose file is missing, is not a PNG, or is too large stops the program with the reason (the mod's
page of refusals), and a page with a picture outside `programs/` or a number out of range is refused when it is built. A picture is drawn on
the screen where its first row is: on a page of several screens put it in the header (before the `Divider`) or at a screen's
start, since the rows a screen cuts off from it are blank on the next.

A `State` names a token that a widget, list item or table row has (once; otherwise the page is refused): `enabled: false`
makes the row grey and the moves pass it (any widget), `highlight` draws it in the player's own row's colour (a table row in the own row's font of the game's tables; any other row in its own size, the menu rows'), `tick` draws a
switch as the options checklist's tick or cross instead of "on" and "off", and a non-empty `help` replaces the keys' line
under the rows while the row is the one chosen. A non-empty `tip` is a **tooltip** of the row's control, which the stage editor's panel used to show;
the game's own screens have no pointer and use `help`. Leave it empty for none. It is a paragraph of at most 240 characters
(no new line, nothing a screen could be fooled by, as any text), is not counted in the page's text characters, and may be a `text:<key>`
of the mod's texts. A tip over the length refuses the page. Say first what the control is for, then at most a sentence or two
more (what it does with what is picked, what is kept); a button whose label says it all (Apply, Delete, Cancel) needs none.

```rust
Widget::Button { token: BARRIER, label: "Barrier run here".into() },
Widget::State {
    token: BARRIER,
    enabled: true,
    highlight: false,
    tick: false,
    help: String::new(),
    tip: "Makes a run of crash barrier along the road beside the picked face.".into(),
},
```

A choice's arrows are the page's own setting marker, drawn on every choice, switch and number row.

A column's `kind` is `Text`, `Flag`, `Car` or `Figures`: in a `Flag` column each cell is a nationality's number in decimal (0 to 39) and in a
`Car` column a car's number (0 to 255: the game's cars are 0 to 33, then come the cars the mods in force add, in the order the
car list has them), and the game draws the flag or the car's picture the way its own tables do (for a car that a mod added, the small
picture its `[pictures] results` gave, else its model's). A cell that is not a number in range makes the page refused when it is built,
and a page that names a car that is not in force (a number the car list does not reach) is refused when it is shown, with that reason.
A `Figures` cell is the figures of a time or a speed (1 to 12 of the digits and `: . , -`) and, after a space, a unit
(`1:02.31`, `143 km/h`): the cell is drawn in the table's font, the column always ending its cells (and its head) at its right edge so
that the figures of every row line up.
A column's `color` is `Plain` (the tables' usual text), `Own` (the colour of the player's own row) or `Grey` (the grey of
a row that cannot be used); the texts of a highlighted row are always in the own-row colour, and the head is not
coloured.
A table's columns share the width by their weights; a column with `right` ends its cells at its right edge (times,
points), the others begin them at its left. A row with a nonzero `token` can be picked (the program is told the row's place
in the table); a row with `highlight` is drawn in the colour the game gives the player's own row in its tables. A gauge's
`value` is 0 to `max`, `max` above 0. A table's rows count as list items against the 512 and their cells as text; tokens
of the rows are unique within the table (0 is no token).

A number's `min`, `max`, `step` and `value` are whole counts of the least unit shown: 12.50 with 2 decimals is 1250. A
page has at most 64 widgets, 512 list items in all and 4096 characters of text; labels are at most 64 characters; a
widget's token is its own in the page, a list's items each have their own within the list, and a table's rows
theirs within the table (0: none).

### Texts of a program

A program's texts may be keys of the mod's own texts ([Mod texts](Mod-texts)): a text that begins with `text:` is replaced by
the host, in the player's language, before the game uses it. This holds for a page's title and the labels, values,
options, paragraphs and tooltips of its widgets, for a menu entry's label and the reason of a locked entry and for the text of `ShowMessage`; the program learns
nothing of the language and reads no file. A key no language of the mod has makes the reply refused (the program is told
nothing, and counts it as a failed reply). A key is a whole text; a text that holds figures follows its key with the figures
after `|`s, `text:over|30|0:20`, and the text's `{0}`, `{1}` ... are replaced by them in order (`"{0} s (over {1})"` in
English, `"{0} s (acima de {1})"` in Portuguese), so a word order of the player's language is the language file's to give. The
figures are plain, not keys. The texts of a HUD piece's draw list and the texts a `TextWidth` ask names are looked up too (the plate
behind a label is then sized to the words of the player's language): each key is looked up once and kept while the
program stays loaded, so a frame costs nothing more; the words must be what the game's fonts can draw (ASCII and Latin-1, at
most the length of a drawn text), else the list is refused, naming the key. A label and its number are two texts
(a key is a whole text). The debug section's texts are not looked up. The protocol is not changed:
a program built for an earlier game works, its texts being plain. A program that cuts its labels to a length must leave a
`text:` key whole.

### The page screen

A page is shown on a list screen in the game's menu style and font (the one the Mods page uses): the page's title at
the top right with the line "mod: <the mod's name>" under it (a page cannot pass for the game's own), then a row for
each line of the widgets, ten rows to a screen, the rows well in from the left edge, on a clean blue backdrop (the `Panel`,
unless the page names another). A page of more than one screen
has the game's **page selector**, the range button with an arrow at each end that the game's results pages have, above
**back** on the right: it shows the screen's name (the text of the heading that starts the screen, when one does) or
"Page 2 of 3", takes
the cursor, and its left and right keys (or the pad's) turn the screens back and on, Enter on it turns them on; a page of one
screen has none. A page the player leaves (back, or a page opened over it) is found again as it was left: the same screen with the highlight on the same row. Left and right on a row they
change nothing on (a line to pick, a button, an entry, an ask) turn the screens back and on as well, round the ends; a page of one
screen does not turn, and a switch, a choice, a number or a slider keeps its own left and right. A table with its heading
(a `Heading` widget right before it) is kept whole: when a screen's end would cut it, it starts the next screen, as a picture
does (a table of more rows than a screen holds is cut where it must be). The **back** button and Escape both go one page back
(the page that opened this one), and leave the pages from the first. The highlight starts on the
first row that can be worked.

| Widget | Row | Keys |
| --- | --- | --- |
| `Text` | its lines, cut to the row's width (a blank line stays a blank row) | none: the moves pass it |
| `Fact` | label on the left, value on the right | none: the moves pass it |
| `List` | a row for each item: label, value | Enter picks the row (`page.event` with the item's token and its place in the list, `PageValue::Index`); a row with `enabled: false` is grey and the moves pass it |
| `Button` | its label | Enter (`PageValue::None`) |
| `Toggle` | label, "on" or "off" | Enter, left or right turn it over (`PageValue::Bool`) |
| `Slider` | label on the left; on the right a bar as the game's own sliders (the volume page's, the service area's setup bars) filled to the value's place between `min` and `max`, and the number beside it | right: up one `step`, left: down one, held at `min` and `max` (`PageValue::Int`); Enter does nothing |
| `Choice` | with a `label`: the label, and the selected option on the right; without: the selected option and "n/m" | Enter and right: the next option, left: the one before, round the ends (`PageValue::Index`) |
| `Entry` | label on the left, the text on the right | Enter starts the typing: the text with a `_` after it, characters typed (up to `max`; the game's own name fields' keys: Backspace takes one off, Delete clears, Escape gives up, a controller's on-screen keyboard as in the name fields); Enter ends it and tells the program the text (`PageValue::Text`) |
| `Ask` | label on the left | Enter puts the question in place of the rows, in the font of the game's own questions, with the answer chosen on the game's arrow button below it (no to begin with, as the game's "leave?" question shows it); the arrow keys turn it between yes and no, Enter answers with the one shown, the first key of the game's yes or no word answers at once, Escape answers no; the answer is told to the program (`PageValue::Bool`) |
| `Heading` | its text in the game's box-text font | none: the moves pass it |
| `Gauge` | label on the left, the bar of the sound page's volumes on the right | none: the moves pass it |
| `Table` | a head row (small font), then a row of cells for each table row (flags and car pictures where the columns say so); a highlighted row in the font of the player's own row in the game's best-times pages | Enter picks a row that has a token (`PageValue::Index`, its place in the table); the others are passed |
| `Number` | label, the number with its decimals ("12.50") | right: up one `step`, left: down one, held at `min` and `max` (a key that changes nothing tells the program nothing); Enter: up, and from the top round to `min` (`PageValue::Int`) |

A page may have a **header**: the widgets before its `Divider` are shown on every screen of a page of more than ten rows
(a service page can keep the time left and the penalty so), and the other widgets are shared among
the screens in the rows the header leaves (ten less the header's). A header too tall to leave three rows for the rest is
shown as any widgets are.

The pad works as the keys (the d-pad moves, the south button is Enter, the east button Escape); the game's menus take no
pointer, so the page does not either.
Escape closes the page shown, as the back button does; from the first page it leaves (back to
the rally modes menu, or to the options from the Mods page). After
**every** change the program answers with its verb, and the game asks it for the page again (`page.build`), so what the
program says drives what is shown: a program that ignores a change shows the same page. The verbs on a page:

- `Nothing`: the page is built again.
- `OpenPage(n)`: page `n` is put on top of the open ones and shown as it was left (the first time, from its first row). A page that is open already is gone
  back to, closing those opened after it (so a program that opens its home page from a deeper one does not pile pages up);
  16 pages at most: a 17th stops the program ("has more than 16 pages open").
- `ClosePage`: the page shown is closed and the one under it built again; when it is the first, the pages end and the
  rally modes menu (or the mod's entries on the Mods page) is shown.
- `StartRace`, `ShowMessage`, `SetOwnSetting`, `OpenEditor`: as from a menu entry; after a race the page is built again,
  and the page a result event asked for (`OpenPage` from `stage.finished`, `race.finished`, `rally.finished`, `rally.service` or `series.progress`) is shown on top. A race started from a page
  ends back on that page, also when the player chose the main menu on the race's own screens: after the race's own
  result screens (the times, the review menu with the replay offer) the player is on the page, never in the single stage's
  next round (its stage choice is not offered again).
- `OpenModSettings`: stops the program ("asked to open its settings from a page, which only the Mods page does").
- `PickCar`, `ShowScreen`: as from a menu entry. `RepairParts`, `SetSetup`: on a page a service opened
  ([Program races](Program-races)).
- `SetGameOption`, `CaptureKey`, `LoadSlot`, `SaveSlot`, `PlayReplay`: only a page may answer these
  ([The player's own options, keys and saves](Program-interface#the-players-own-options-keys-and-saves)).

A program that opens a page and registered no `page.build` or `page.event` handler is stopped ("opened a page but
registered no page.build handler").

An entry of the mod's page in the Mods list can open pages too (`OpenPage` from its pick); Escape from the first page
goes back to the entries. The sandbox limits hold: a `page.build` or `page.event` call is a menu call (20 million
instructions, 0.5 s, 256 KB), the page has at most 64 widgets, 512 list items and 4096 characters of text, and a program
whose page is refused is stopped with the reason.

### Starting races and the pages after them

[Program examples: starting races and handling what comes after](Program-race-examples) has the calls for each
mode (single rally, time trial, a whole rally, arcade) and for the pages after a race (results, a retired car, the
ranked times, the records).

### The widgets gallery

`mods/widgets_gallery` (program: `tools/programs/widgets_gallery`) is a sample mod whose one
page, picked as "Widgets" in the rally modes menu, shows every widget once, each labelled with what it is, with pages
for the results layout, the two-column layout and a picture carousel, to be looked at beside the game's own pages,
and a page "Game screens" whose buttons show the game's own question and welcome picture screens with the mod's words
and picture ([Showing the game's screens](#showing-the-games-screens)).

## Showing the game's screens

A page is the program's own: the game lays out its widgets. A **game screen** is one of the game's own screens, shown
with the program's words or picture in place of the game's. It looks and works as it does in the game, and a line in
its top right corner, under the title, says whose it is ("mod: Widgets gallery"), as on a page: a mod's screen never
passes for the game's.

The verb is `ShowScreen(ScreenSpec { token, screen })`. `token` is any number of the program's; it comes back when the
screen closes. `screen` is a `GameScreen`:

| Screen | Its fields |
| --- | --- |
| [`Question`](#question) | `Question { title, text }` |
| [`Picture`](#picture) | `PictureScreen { picture, title, speech }` |
| [`Players`](#players) | `PlayersScreen { title, fewest, most, split_screen }` |
| [`Ring`](#ring) | `RingScreen { title, items, start }` |
| [`ChooseStage`](#choosestage) | `StageChoice { title, rallies, backwards }` |
| [`StageDetails`](#stagedetails) | `StagePage { title, stages, heading, start, weather, note, records }` |
| [`Results`](#results) | `ResultsTable { title, heading, subheading, points_heading, rows }` |
| [`PlayerResult`](#playerresult) | `PlayerResult { title, heading, subheading, name, nation, car, time_ms, top_speed_tenths_mph }` |
| [`Banner`](#banner) | `Banner { title, text, second_line }` |
| [`PlayersResults`](#playersresults) | `PlayersTable { title, heading, subheading, points_heading, rows }` |
| [`BestTimes`](#besttimes) | `BestTimesTable { title, heading, subheading, rows }` |
| [`BestScores`](#bestscores) | `BestScoresTable { title, heading, subheading, rows }` |
| [`Review`](#review) | `Review { title, next, leave }` |
| [`Itinerary`](#itinerary) | `Itinerary { title, heading, rows, marked }` |

What each screen takes and answers:

#### Question

**The game's screen it is:** The "are you sure?" screen the game asks on before the player leaves a championship: the game's background, the question in the middle, the yes / no selector under it, starting on no.

**The program gives:**

- The title (up to 32 characters, empty for none) and the question (1 to 64 characters, one line).

**Answers:** `Yes`, `No`; `Back` for Escape

#### Picture

**The game's screen it is:** The welcome screen of a championship's rally: the picture stretched over the whole screen (800 by 600 menu pixels; the game's title bar is drawn over its top 85 rows), with the speech played as it opens (a WAVE of the mod's `programs/` folder, as `SeriesRally::speech`; none: silent).

**The program gives:**

- The picture (a `PictureSource`, as a page's), the title and the speech.

**Answers:** `Continue` for Enter; `Back` for Escape

#### Players

**The game's screen it is:** The single rally's ring of helmets, with the numbers of players taking turns from `fewest` to `most` only, and with `split_screen` the split screens of two to four within them (for a series on one split screen).

**The program gives:**

- The title, the fewest and most players (1 to 4, the fewest first), and whether the split screens are offered (refused when `most` is 1).

**Answers:** `Count(n)` for Enter on players taking turns, `SplitScreen(n)` on a split screen; `Back` for Escape or the way back

#### Ring

**The game's screen it is:** The rally modes menu's ring with the program's items in place of the game's objects, the label of the item in front at the bottom, and the way back.

**The program gives:**

- The title, 1 to 64 `RingItem { label, object, locked }` (the label, the item's object as an entry's, `Some(reason)` for one that cannot be taken) and the item in front at first (from 0).

**Answers:** `Index(i)` for Enter on item `i` (a locked one plays the "closed" sound); `Back` for Escape or the way back

#### ChooseStage

**The game's screen it is:** The single rally's stage choice: the map, the length, the surface and the best times of the stage shown, its rally row turning through the program's rallies only; with `backwards` false the set row does not change.

**The program gives:**

- The title, 1 to 64 rallies by their ids (`game:0`, `modid:name`), each once, and whether the stages may be driven backwards.

**Answers:** `Stage(StageRef { place, backwards })` for Enter, the stage as `CourseRef::Stage` takes it; `Back` for Escape, without the "leave?" question

#### StageDetails

**The game's screen it is:** The championship's page before a stage: the stage on the map with its start and finish, its time and length, its surface and weather, its description, its best time and top speed. With one stage it is the page with the "continue" button; with more it is the page the service area opens, whose heading button's arrows (Left, Right) turn through the stages.

**The program gives:**

- The title, 1 to 64 stages (`StageRef`), the line over the stage (required: 1 to 48 characters), its start (minutes after midnight, 0 to 1439), the weather's words (up to 64 characters, one line), the description (up to 320 characters, line breaks allowed) and whether the best time and top speed are shown.
- An empty weather or description, or `None` for the start, leaves the stage's own.

**Answers:** `Continue` for Enter; `Back` for Escape, without the "leave?" question

#### Results

**The game's screen it is:** The championship's results of a rally: ten rows to a page, each with its place (1, 2, 3 down the list), flag, name, car, time and gap to the first row ("retired" or "did not finish", in the player's language, for a row without a time), or with a points column the row's points in the gap's place; the page selector under the table turns the pages.

**The program gives:**

- The title (required: 1 to 32 characters), the line over the table (required: 1 to 48 characters), a second line under it (up to 48 characters, empty for none), a points column's head (`Some`, 1 to 16 characters; `None` for none) and 1 to 256 `ResultRow { name, nation, car, time, marked, points }`: the driver's name (1 to 31 characters), the flag's number (0 to 39), the car's id (a car in force: its small picture is drawn), `ResultTime::Time(ms)` (up to just under ten hours), `ResultTime::Retired` or `ResultTime::NotFinished`, whether the row is drawn in the marked colours, and the points (up to 99999, shown only with a points column). Without a points column the rows with a time come first, fastest first, the rows without one after them; with one, the rows are in the program's order.

**Answers:** `Continue` for Enter on "continue"; `Back` for Escape, without the "leave?" question

#### PlayerResult

**The game's screen it is:** The single rally's result after its stage: under the game's labels "driver", "time" and "top speed", the flag, the name and the car's small picture, the time and the top speed in the player's units ("retired", in the player's language, and no top speed for no time).

**The program gives:**

- The title (required: 1 to 32 characters), the line over the page (required: 1 to 48 characters), a second line under it (up to 48 characters, empty for none), the driver's name (1 to 31 characters), the flag's number (0 to 39), the car's id (a car in force), the time in milliseconds (`Some`, up to just under ten hours; `None` for no time) and the top speed in tenths of a mile an hour (`Some`, up to 500 miles an hour; `None` for none).

**Answers:** `Continue` for Enter; `Back` for Escape, without the "leave?" question

#### Banner

**The game's screen it is:** The arcade's "level lost" screen: the words in the game's large letters in the middle of the results background, the second line under them as on the game's own banner, each cut to the screen's width.

**The program gives:**

- The title (up to 32 characters, empty for none), the words (required: 1 to 64 characters) and a second line (up to 64 characters, empty for none).

**Answers:** `Continue` for Enter; `Back` for Escape

#### PlayersResults

**The game's screen it is:** The results of the players of one stage: a row for each driver with its place ("1st", ...), flag, name, car, time, gap to the first row and top speed; without points the time trial's page, with them the single rally's page of three or four players.

**The program gives:**

- The title and the line over the rows (required, as a results table's), a second line (empty for none), the points column's head (`Some`, 1 to 16 characters; `None` for no points column) and 1 to 4 `PlayersRow { name, nation, car, time_ms, top_speed_tenths_mph, points }`: as a result page's driver, and the points (up to 99999, shown only with a points column). The rows with a time come first, fastest first.

**Answers:** `Continue` for Enter; `Back` for Escape, without the "leave?" question

#### BestTimes

**The game's screen it is:** The time trial's best times: a row for each time with its place (1, 2, 3 down the list), name, time, car and flag.

**The program gives:**

- The title and the line over the list (required, as a results table's), a second line (empty for none) and 1 to 10 `BestTimeRow { name, nation, car, time_ms, marked }`: the driver's name, flag and car as a result page's, the time in milliseconds (required, up to just under ten hours) and whether the row is drawn in the marked colours. The best time comes first.

**Answers:** `Continue` for Enter; `Back` for Escape, without the "leave?" question

#### BestScores

**The game's screen it is:** The championship's best scores at its end: a row for each score with its place (1, 2, 3 down the list), name, score, car and flag.

**The program gives:**

- The title and the line over the list (required, as a results table's), a second line (empty for none) and 1 to 10 `BestScoreRow { name, nation, car, score, marked }`: the driver's name, flag and car as a result page's, the score (the program's own figure, up to 9999999) and whether the row is drawn in the marked colours. The highest score comes first.

**Answers:** `Continue` for Enter; `Back` for Escape, without the "leave?" question

#### Review

**The game's screen it is:** The single rally's review menu after its stage, by the turning object of the item in front: the program's next item, the game's "view replay", "save replay" and "options", then the program's leaving item. With no next item the menu starts on "view replay". The replay items act on the last race driven when the program started it ([below](#the-review-menu)).

**The program gives:**

- The title (required: 1 to 32 characters), the label of the next item (`Some`, 1 to 32 characters; `None` for no next item) and the label of the leaving item (required: 1 to 32 characters).

**Answers:** `Continue` for Enter on the next item, `Leave` on the leaving item, without the "leave?" question; `Back` for Escape, without it too

#### Itinerary

**The game's screen it is:** The championship's itinerary before a rally: the rows over the map of Britain, each stage numbered 1, 2, 3 down the list with its name, its length in the player's units and its start, each service with its name and time.

**The program gives:**

- The title, the line over the list (up to 48 characters), 1 to 13 rows, `ItineraryRow::Stage { name, metres, start }` or `ItineraryRow::Service { name, start }` (names up to 32 characters; a service's empty name is the game's own, "service area A", "B", ... in turn; lengths 0 to 1 000 000 metres, 0 for none; times in minutes after midnight), and the row in the marked colours (a stage's, from 0; `None` for none).

**Answers:** `Continue` for Enter; `Back` for Escape, without the "leave?" question


Every text may be a `text:<key>` of the mod's texts, in the player's language, and is cut to fit its place. The title
is drawn in capitals, as the game's own titles are. A `Picture`'s source is any `PictureSource` a page takes but
`Car` (a car's model is only a carousel's): a PNG of the mod's `programs/` folder, a slide of the game's slideshow, a
stage's route map. Its transparent parts show the game's menu background under it. The keys, the pad and the mouse
are the screen's own; Escape on the picture leaves it at once (the game's own welcome asks whether to leave the
championship).

The ring's items are checked as the rally modes menu's entries are ([The object of an entry](Program-interface#the-object-of-an-entry)):
a car not in force, a picture that does not read, a model no mod adds stop the program. A ring turns as the rally
modes menu does, one item at a time, however many items it has. The stage choice's rallies must be there, raced in
the single rally, and rallies of stages: a rally of drives, or of a course a program builds, has no stages to choose
and stops the program. A screen of a choice changes nothing of the game's own choices: the next time the player opens
the game's own players, rally modes or stage choice, they are as they were.

A stage page's stages are those the single rally's stage choice offers: the game's stages, either way round, and the
stages of the mods' rallies of stages. A number no such rally lists ("the stage N is not one the stage choice offers")
stops the program. Each is shown as the game shows it on that choice: its map (a mod stage's own picture when it has
one), its length, surface and temperature, and, with `records`, its best time and top speed from the game's tables
(a stage driven the other way has that way's records, as the stage choice shows them). What the program gives replaces only its own line: the heading
over the stage (required, given to `StagePage::new`: the page never shows the name the game gives the stage's rally, and an empty heading stops the program with "shows a stage page with no heading, ..."; a `text:` key whose words are empty leaves the line blank), the start (the finish moves with it), the weather's words and the
description (wrapped into its box, as a mod stage's `description`). The stage's heading ("stage 2/6: ...") is the
stage's own. The game's speech for its stages is not played. The itinerary's rows are the program's alone: nothing of
them is read from a rally. On the stage choice, the stage page, the itinerary, the results table, the driver's result page, the players' results, the best times and the best scores the line "mod: ..." is at the top
left, where these screens have room.

A results table's words and rows are the program's alone: the game ranks nothing and reads no record for it. Its
title and the line over the table are required, as the game's own results always have them: a program's table never
shows the game's title or the name of one of its rallies ("shows a results table with no title, ..." or "... with
no heading, ..." stops the program). The column heads ("pos.", "driver", "time") are the game's. The rows are
numbered down the list; a row's gap is its time less the first row's, so the rows with a time must come first and
in order, each no faster than the one before ("... a time faster than the row before it ..." or "... a time after a
row without one ..." stops the program). The page opens on the ten rows that hold the first marked row, as the
game's results open on the player's page; Down moves to the page selector, whose Left and Right turn the pages, as on
the game's own results. A car not in force stops the program ("the car game:99 of its results is not in force").

With `points_heading` the table is the program's standings: the column of the gaps holds each row's `points` under
the program's own head ("Points", "Score", ... in its words), and no gap is shown. The game ranks nothing and works
out no points: the rows are numbered 1, 2, 3 down the list in the order the program gives them (by its points, say),
whatever their times, and a row's time is still shown. An empty head stops the program ("gives the points column of
its results table an empty head ...").

A driver's result page is the program's alone too: its title and the line over the page are required, as a results
table's ("shows a driver's result page with no title, ..." or "... with no heading, ..." stops the program); the
labels ("driver", "time", "top speed") are the game's. The top speed is given in tenths of a mile an hour, the game's
own figure for it, and shown in the player's units. A banner's words are required; its second line and its title may
be empty, as the game's own banner has no title.

The players' results take one to four rows, as the game's take its players. Their points are the program's: the game
works out none, and shows them under the program's own head ("Score", "Points", ... in the program's words), so a
mod's series gives its own points per row. Without a head the page is the time trial's, with no points column.

Best times are the program's list alone: the game keeps none of them and reads none of its own tables for it. Their
title and the line over the list are required ("shows best times with no title, ..." or "... with no heading, ..."
stops the program), and the times come in order, the best first ("gives best time 2 a time faster than the one before
it ..." stops the program).

Best scores are the same: the program's list and its own scores (the game works out none, keeps none and reads none of
its tables of best scores for them), the title and the line over the list required ("shows best scores with no title,
..." or "... with no heading, ..."), the highest score first ("gives best score 2 a score higher than the one before it
..." stops the program).

```rust
// The program's own best scores, the player's new one marked.
let mut mine = BestScoreRow::new("text:you", 0, "game:2", 112);
mine.marked = true;
let mut table = BestScoresTable::new(
    "text:best_scores_title",
    "text:cup",
    vec![BestScoreRow::new("Ada Lindqvist", 12, "game:0", 120), mine],
);
table.subheading = "text:all_classes".into();
Action::ShowScreen(Box::new(ScreenSpec::new(BEST_SCORES_TOKEN, GameScreen::BestScores(table))))
```

### The review menu

The review is the menu the single rally shows after a stage, offered for the program's own flow: its next item and
its leaving item are the program's ("Next stage", "Back to the cup", ... in its words: a program brings its own
labels, as it brings its titles), and the items between them are the game's, working as on the game's own review.
"View replay" and "save replay" act on the replay of the last race driven, when that race is one the program
started (`StartRace`): the player watches or saves it and is back on the review after. When the last race driven is
not the program's (it started none; the player has driven another race since, or watched a saved replay, which takes
the last race's place), the two items do what the game's own "view replay" does with no replay: a short pause and
the "closed" sound. "Options" opens the game's options. The program decides what each answer leads to: `Continue` to its next
race, `Leave` to wherever its flow goes on (the main menu, its page), `Back` (Escape) where it likes; the game asks
no "leave?" question on the program's review, so a program that wants one shows its own `Question`.

A review is the program's to show after its race: the race events may not answer with `ShowScreen`, so it comes from
the page the player is back on after the race, or from the answer to another screen (the program's results, say).

```rust
// After the program's stage: its review, with the next stage when the rally has one.
let mut review = Review::new("text:cup_review", "text:back_to_cup");
if stage < STAGES {
    review.next = Some("text:next_stage".into());
}
Action::ShowScreen(Box::new(ScreenSpec::new(REVIEW_TOKEN, GameScreen::Review(review))))
```

```rust
// The page before the program's next stage, in its own words; the best times left out.
let mut page = StagePage::new(vec![StageRef::new(62, false)], "text:cup_rally");
page.start = Some(7 * 60 + 45); // 7:45
page.weather = "text:cup_weather".into();
page.records = false;
Action::ShowScreen(Box::new(ScreenSpec::new(NEXT_STAGE_TOKEN, GameScreen::StageDetails(page))))
```

```rust
// The results of the program's own rally: two drivers, the player marked, and a car that retired.
let mut me = ResultRow::new("text:you", 0, "game:2", ResultTime::Time(3_995_010)); // 1:06:35.01
me.marked = true;
let mut table = ResultsTable::new(
    "text:results_title",
    "text:cup_rally",
    vec![
        ResultRow::new("Ada Lindqvist", 12, "game:0", ResultTime::Time(3_812_440)),
        me,
        ResultRow::new("Nils Berg", 12, "game:1", ResultTime::Retired),
    ],
);
table.subheading = "text:after_stage_three".into();
Action::ShowScreen(Box::new(ScreenSpec::new(RESULTS_TOKEN, GameScreen::Results(table))))
```

```rust
// The program's standings: the same rows ranked by its own points, under its own head.
let mut ada = ResultRow::new("Ada Lindqvist", 12, "game:0", ResultTime::Time(3_812_440));
ada.points = 18;
let mut me = ResultRow::new("text:you", 0, "game:2", ResultTime::Time(3_995_010));
me.points = 25;
me.marked = true;
let mut table = ResultsTable::new("text:standings_title", "text:cup_rally", vec![me, ada]);
table.points_heading = Some("text:points".into());
Action::ShowScreen(Box::new(ScreenSpec::new(STANDINGS_TOKEN, GameScreen::Results(table))))
```

```rust
// The player's result after the program's stage: 3:12.45 and a top speed of 98.7 miles an hour.
let mut result = PlayerResult::new("text:your_result", "text:cup_rally", "text:you", 0, "game:2");
result.subheading = "text:stage_one".into();
result.time_ms = Some(192_450);
result.top_speed_tenths_mph = Some(987);
Action::ShowScreen(Box::new(ScreenSpec::new(RESULT_TOKEN, GameScreen::PlayerResult(result))))
```

```rust
// The program's own best times of its stage: the player's 3:09.31 marked, first of two.
let mut mine = BestTimeRow::new("text:you", 0, "game:2", 189_310);
mine.marked = true;
let rows = vec![mine, BestTimeRow::new("Ada Lindqvist", 12, "game:0", 192_450)];
let table = BestTimesTable::new("text:best_times", "text:cup_rally", rows);
Action::ShowScreen(Box::new(ScreenSpec::new(BEST_TOKEN, GameScreen::BestTimes(table))))
```

```rust
// The program's rally as the game's itinerary lists it: a service, then two stages, the first marked.
let mut itinerary = Itinerary::new(vec![
    ItineraryRow::Service { name: String::new(), start: 8 * 60 + 30 }, // "service area A"
    ItineraryRow::Stage { name: "Quarry run".into(), metres: 8_400, start: 9 * 60 },
    ItineraryRow::Stage { name: "Forest loop".into(), metres: 12_750, start: 9 * 60 + 40 },
]);
itinerary.heading = "text:cup_rally".into();
itinerary.marked = Some(1);
Action::ShowScreen(Box::new(ScreenSpec::new(ITINERARY_TOKEN, GameScreen::Itinerary(itinerary))))
```

When the screen is closed the game calls `screen.closed` with `ScreenClosedIn { token, answer }`, and runs the verb
the program answers, as for a pick: `Nothing` takes the player back where the verb came from (the menu, or the page,
built again), and another `ShowScreen` shows the next screen of the program's own flow.

```rust
// In a page.event handler: the button "Reset" was pressed.
let mut question = Question::new("text:reset_question");
question.title = "text:reset_title".into();
Action::ShowScreen(Box::new(ScreenSpec::new(RESET_TOKEN, GameScreen::Question(question))))
```

and the function given to `handlers.screen_closed(screen_closed)` is told the answer:

```rust
fn screen_closed(closed: ScreenClosedIn) -> Result<Action, Failure> {
    if closed.token == RESET_TOKEN && closed.answer == ScreenAnswer::Yes {
        /* reset */
    }
    Ok(Action::Nothing)
}
```

What the game does not do:

- **Not now**: while a network game is set up, or a race is being driven, no screen is shown. The player reads why
  ("a game screen is not shown while a network game is set up"), the program is not called back, and it goes on.
- **Not after a race**: the race events (`stage.finished`, `race.finished`, `rally.finished`, `rally.service`,
  `series.progress`) answer notices only; `ShowScreen` from them is refused and stops the program.
- **Nothing kept**: a screen changes nothing of the game's. It is not in a replay, and the game's records and saved
  games are never written from it (a mod keeps its own state in its [store](Program-interface#the-programs-own-store)).

The list of screens grows with the game (the results tables, the reviews, ...); a `match` over `GameScreen` or
`ScreenAnswer` needs a `_ =>` arm. [Sample mods: widgets gallery](Sample-mods) shows every screen from its page
"Game screens".

## Queries

A program may ask the game for read-only snapshots with `rc2k_program::guest::query::<Record>(&args, room)` during
`init` and during any call. The record type names the topic (`guest::query::<CarRecord>(..)` asks `Topic::Cars`; the
table is at `rc2k_program::query::Answer`), `args` is `QueryArgs::none()`, `QueryArgs::ids(&[..])` or
`QueryArgs::numbers(&[..])`, and `room` is the most bytes the answer may be. The answer is the topic's records, in the
game's order. On the wire it is a block of records; each record starts with its own version, and a newer version only
appends fields. The topics:

| Code | Topic | Answers | Arguments |
| --- | --- | --- | --- |
| 1 | `Rallies` | yes | ids (none: all) |
| 2 | `Stages` | yes | ids |
| 3 | `Cars` | yes | ids |
| 4 | `Modes` | yes | mode numbers (1 single rally, 2 time trial, 3 arcade) |
| 5 | `Settings` | yes: the mod's own settings (`guest::settings()` asks for all of them, to read by id: [reading a setting](Mod-settings#reading-a-setting-from-a-program)) | names |
| 7 | `TextWidth` | in presentation calls (not the course builder's); refused (-8) until the game has its fonts | the texts as ids, and the font as the one number |
| 8 | `ServiceTable` | in presentation calls; a car of the game only | the car's id (`game:N`): its service table (`rc2k_program::service::ServiceTable`): for each of the 14 parts the seconds of repair at the least damage and at the most, and the four flat times (gear ratio, tyre, ride height, stiffness) |
| 9 | `Mods` | in presentation calls | none: every mod installed, in the Mods page's order (`ModRecord`: id, name, version, author, the switch, whether its files are in use) |
| 10 | `Records` | in presentation calls; a table the game has not read is refused (-8); a stage no rally of stages in force lists is refused (-3) | two numbers: the table (0 the best scores, group 0 to 4; 1 the arcade levels' scores, level 0 to 6) and its group; or four numbers for a stage's best times ([below](#a-stages-best-times)): 2, the stage's number, 1 for backwards (0 forwards), the list (0 a rally's times, 1 the time trial's). The table's first ten rows (`RecordRow`: name, figure (a score, or a time in hundredths), nationality 0 to 39, car id, whether it is the player's own new entry) |
| 11 | `Standings` | in presentation calls; refused (-8) while the game holds no championship history | none, or one number, the class (0 to 3; 4 to 7 for [categories](Car-files#its-category)) to keep: a row for each driver (`StandingRow`: place, name, nationality, car id, class, player's, the six rounds' overall points and their total, the six rounds' stage points and their total) |
| 12 | `Ranking` | in presentation calls; refused (-8) while the game holds no ranked times | none, or the class to keep: the ranked times of the race or rally the game shows now (`RankingRow`: place, name, nationality, car id, class, player's, the stage time and the time over the rally, in hundredths of a second (`time_hundredths`, `rally_time_hundredths`); a driver with no result, retired or left, has `NO_TIME`, 3 600 000, in both) |
| 13 | `ArcadeLevels` | in presentation calls | none: the arcade's levels in the level choice's order (`ArcadeLevelRecord`: the level as `CourseRef::ArcadeLevel` names it, its name, how many stages it has, whether it is open now, the records key a race of it names) |
| 14 | `GameOptions` | in presentation calls | none: every option of the game's options pages a program may set, with its value now (`GameOptionRecord`: name, group (0 gameplay, 1 sound, 2 visual), kind (0 a switch, 1 a level), the least and most values, the value) |
| 15 | `Bindings` | in presentation calls | none: the driving keys of the first player (`BindingRecord`: the action's id, the key's name as the game's keys page shows it) |
| 16 | `Slots` | in presentation calls | one number, the list (0 saved games, 1 replays): the slots that hold something and the player's own empty ones (`SlotRecord`: slot, name, date as `YYYY-MM-DD hh:mm`, whether it holds a file, whether the player saves into it) |

Rallies, stages, cars and modes are the game's own with the mods' after them, in the order the menus show them. A
game row is `game:N` (its place in the game's table, from 0); a mod's is `modid:name`. Lengths are metres, power
bhp, mass kilograms; a car's class is `class0` to `class3`. A car's `secret` marks one of the game's secret cars, which its own car choices leave out until a cheat or an arcade win opens them; a program offering cars the way the game does leaves them out too (`cars.retain(|car| !car.secret)`). A topic the game has no data for is refused with -8,
never answered empty. A course builder has no queries: each answers `NotAllowed` (-4). Topic 6 and topics 17 and up do not exist. The tables of topics 9 to 16 are copied by the game before it calls a program (never for a HUD frame), so every query of a call sees the same tables; names are the Latin-1 letters of the game's fonts, a car is `game:N` (a mod's car by its own id), and a driver's nationality is the number a `Flag` cell takes.

`TextWidth` tells how wide texts are when the game draws them, so a program can size what lies behind a text (a
panel, a button) to the text: the fonts are not monospaced (an "I" is narrower than a "W"), and a label in another
language is not as long as the English one. The ids are not names here but the texts themselves (up to 8 of up to 64
characters, of the characters a draw list may draw: ASCII and the Latin-1 letters and signs, such as `é ç ã ü ñ ß`; any
other character is refused), the number is the font (`DrawCmd::Text`'s `font`, 0 or 1). The answer has one record per text, in the
order asked, each a share of the line's height in thousandths (`TextWidthRecord`): a text drawn `size` units high is
`thousandths / 1000 * size` units wide (`TextWidthRecord::units(size)`); the width is the one the drawing gives, kerning
and spacing included, so it also holds at any screen size and split. In a program, `guest::text_widths(font, &texts)`
asks and reads the answer. Ask once for every text the layout needs (a call may make 8 queries), and for the widest value
a text can have ("BODY 100") rather than the one it has now, so the layout does not move as the figures change.

### A stage's best times

`Records` also tells a stage's best times: the game's record rows for the stage, the ones its information menu's best
times page shows, for the game's own stages and the stages of the mods' rallies of stages in force (a mod's stage keeps
its times for each combination of its mod's settings: the ones in force now are told). A stage is named as a race
names it, by its number (`StageRecord::place`) and its way (`StageRef`), and has two lists, as on that page: the
times of the stage driven in a rally (single rally, championship: the page's "normal") and the time trial's. Driven
the other way a stage has that way's times. `QueryArgs::stage_times(stage, time_trial)` makes the four numbers (table
`RECORDS_STAGE_TIMES`, 2). The rows are the best first, at most ten, each time in hundredths of a second (`figure`);
a stage nobody has driven has the made-up times the game's pages show. Any stage the stage choice offers may be asked
for: they are the player's to see on the game's own pages, and asking changes nothing.

A program shows them on the game's best times page (`GameScreen::BestTimes`, whose times are milliseconds), or on a
page of its own:

```rust
// The time trial's best times of the game's stage 41, forwards, on the game's best times page.
let stage = StageRef::new(41, false);
let times = guest::query::<RecordRow>(&QueryArgs::stage_times(stage, true), 4 * 1024)?;
let rows = times
    .into_iter()
    .filter(|row| !row.car.is_empty()) // a car not in force: the page draws each row's car
    .map(|row| {
        let mut time = BestTimeRow::new(row.name, row.nation as u8, row.car, row.figure * 10);
        time.marked = row.own;
        time
    })
    .collect();
let table = BestTimesTable::new("text:best_times", "text:stage_41", rows);
Action::ShowScreen(Box::new(ScreenSpec::new(TIMES_TOKEN, GameScreen::BestTimes(table))))
```

A refused query gives the program a negative code and a line in the log; it never traps the program.

| Code | Meaning |
| --- | --- |
| -3 | An id that does not exist |
| -4 | Not allowed (a program that has no queries, such as a course builder) |
| -5 | An answer too big for the room given or the limits |
| -6 | Over the quota of the call |
| -7 | Arguments that are not valid |
| -8 | The game does not keep this now |
