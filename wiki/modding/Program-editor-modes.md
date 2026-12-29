# Editor modes

*Category: [Modding](Modding)*

An editor mode lets a mod's program extend the stage editor: its own kinds of entries kept in a document file, tools,
commands, panel sections and drawings in the editor's view. The program describes the mode when it starts and answers
the editor's events; the game keeps the document, checks every answer and keeps undo and redo. This page is the
reference, with a walk through the smallest real example.

An editor mode is part of an interface program ([Program interface](Program-interface)). The stage editor is in the
builds that have the debug window (the 64-bit desktop builds); other builds ignore the modes, and `OpenEditor` there
shows "this build has no stage editor". How the player uses the editor is on [Stage editor](Stage-editor).

## What a mode is

A mode is a course source plus a set of documents and what the editor shows for it.

- The program never holds the document. It asks the game what it needs (queries), and answers with ops (data: add,
  replace or remove an entry, select, say a line); the game checks and applies them.
- An entry is one record of a kind the mode declares. Its fields are typed and bounded; there are no floats (a length is
  a count of thousandths of a metre).
- A mode on a course a program builds (`course` is `ModeCourse::Built` or `ModeCourse::BuiltInTwoPhases`) has its documents read from and saved to files
  ([Documents on disk](#documents-on-disk)), and the course is built from them
  ([Two phases](#two-phases-on-a-built-course)).
- A mode with no course of its own (`course` is `ModeCourse::OwnStage`) works on a stage of the mod's own in the stage editor. The mode
  works on courses of its own mod only. Its documents live in the session: the game does not write them to a file, and
  Save is refused when only such a document changed ("the mode's document cannot be written to a file yet; its entries
  stay in this session").

## Declaring a mode

A mode is made of two things: a `ModeSpec` that says what the mode is, and the functions the game calls for the mode's
events. A program makes an `EditorMode` of the spec, gives it a function for each event it handles, and adds it to its
handlers in `init`:

```rust
use rc2k_program::editor::calls::OpenIn;
use rc2k_program::editor::mode::ModeSpec;
use rc2k_program::editor::ops::Op;
use rc2k_program::guest::Failure;
use rc2k_program::handlers::{EditorMode, Handlers};
use rc2k_program::registration::InitIn;

fn init(_game: InitIn) -> Result<Handlers, Failure> {
    // The mode `notes` of the mod `my_mod`, on a stage of the mod's own.
    let mut mode = EditorMode::new(ModeSpec::new("my_mod:notes", "Notes"));
    // "Call `mode_opened` when the player opens the editor in this mode."
    mode.open(mode_opened);

    let mut handlers = Handlers::new();
    handlers.editor_mode(mode);
    Ok(handlers)
}

/// The handler of the editor's `open` event: a line on the editor's status bar.
fn mode_opened(_opened: OpenIn) -> Result<Vec<Op>, Failure> {
    Ok(vec![Op::Status {
        text: "The notes mode is open".into(),
        refused: false,
    }])
}

rc2k_program::interface_program!(init);
```

The functions of an `EditorMode`, one for each of the editor's events ([Events](#events)): `open`, `tool`, `command`,
`menu_pick`, `translate`, `panel`, `panel_event`, `overlay` and `places`. Each is given the event's record and returns the event's
answer. An event that changes the document answers a list of ops (`Result<Vec<Op>, Failure>`). What the mode makes
needs its function: tools a `tool` function, commands a `command` function, edits taken over (`host_edits`) a
`translate` function, panel sections a `panel` function, overlays an `overlay` function and places a `places` function; without it `init` fails and
the program does not start ("the editor mode my_mod:pins has tools and no EditorMode::tool"). A mode whose answer shows
a popup menu (`Op::Popup`) needs a `menu_pick` function, or that call fails. A program has at most 4 modes, and adds them in `init` only
([Program interface](Program-interface#changing-the-handlers-while-the-program-runs)).

`ModeSpec` has:

| Field | Meaning |
| --- | --- |
| `id` | `modid:name`: the registering mod's id, a colon, a name. Up to 80 bytes of `a-z 0-9 _ . : / -`. |
| `label` | The name in the editor, at most 64 characters. |
| `help` | A help text of at most 1024 characters (new lines allowed), listed in the editor's help. |
| `course` | The course the mode works on (`ModeCourse`): `OwnStage`, a stage of the mod's own; `Built`, the course the mod's course builder builds, in one call; `BuiltInTwoPhases`, the same in [two phases](#two-phases-on-a-built-course). |
| `documents` | At most 4 `DocumentSpec`. |
| `kinds` | At most 64 `EntryKind`. |
| `tools` | At most 16 `ToolSpec`. |
| `commands` | At most 32 `CommandSpec`. |
| `panels` | At most 8 `PanelSpec`. |
| `overlays` | At most 8 `OverlaySpec`. |
| `host_edits` | `HostEdits`: the editor's own edits the mode takes over. |

The builder tells its phases apart by its input: `EditorBuildIn::base` is the first phase's course in the second
phase and `None` in the first. The interface program's handlers have no number to give: the crate numbers them. A mode id twice, a
document, tool, command, panel or overlay name twice, a kind number twice, a kind naming a document the mode does
not have, or a kind applied after the build (`Phase::AfterBuild`) in a mode whose course is built in one call
(`ModeCourse::Built`, which has no second phase to apply it) refuses the program at its start.

### Documents

`DocumentSpec { name, template, max_bytes }`:

- `name`: letters, digits, `_` and `-`, at most 48 bytes. Entry kinds name the document they live in.
- `template`: the file's path in the mod, with `{target}` once, for example `markers/{target}.toml`. At most 96 bytes of
  lower-case letters, digits and `_ - . /`, ending in `.toml` (the game writes every document as TOML), with no empty part and no part that
  begins with a dot. Two documents may not share a file.
- `max_bytes`: 1 to 1 048 576, the most the file may be.

### Entry kinds and fields

`EntryKind { id, name, phase, document, fields, max_entries }`:

| Field | Meaning |
| --- | --- |
| `id` | The kind's number (`u16`), the mod's choice; never reuse a number for another meaning. |
| `name` | At most 64 characters. |
| `phase` | `BeforeBuild`: an input of the heavy build. `AfterBuild`: applied to the finished course. |
| `document` | The name of the document that keeps the kind's entries. |
| `fields` | At most 32. |
| `max_entries` | 1 to 8192: the most entries of the kind a document has. |

`Field { tag, key, label, ty, required }`: `tag` is the record tag of the value in a payload (not 0, not twice in a
kind); `key` is the name in the file (letters, digits, `_` and `-`, at most 48 bytes); `label` at most 64 characters.

| `FieldType` | Holds |
| --- | --- |
| `Metres { min, max, decimals }` | A length in thousandths of a metre in `min ..= max`, shown with up to 3 decimals. |
| `Int { min, max }` | A whole number in `min ..= max`. |
| `Bool` | true or false. |
| `Text { max_chars }` | Text of 1 to 256 characters. |
| `Enum { options }` | One of 1 to 64 different options (up to 64 characters each); written as the option's name. |
| `FaceRef` | A face of the course, by number. |
| `CornerRef` | A corner (0 to 3) of a face. |
| `Place` | Three coordinates in course units (65 536 to a metre). |
| `Model` | An object kind, 1 to 9999; written as the model's id when a mod added it. |
| `Pictures` | Up to 256 characters of picture numbers (`3000`, `18:3001`); a mod's pictures are written as ids. |

A payload is at most 4096 bytes, and a document holds at most 8192 entries and 4 MB. A payload is a block of one record
per field; `encode_payload` and `decode_payload` (`rc2k_program::editor::entry`) write and read it, and `Value` is
`Milli`, `Int`, `Bool`, `Text`, `Choice`, `Face`, `Corner` or `Place`. A required field must be present.

### Tools, commands, panels and overlays

| Spec | Fields | Notes |
| --- | --- | --- |
| `ToolSpec` | `id`, `label`, `key`, `pick`, `hint`, `tip` | One tool is active at a time; it stays active after a click. |
| `CommandSpec` | `id`, `label`, `key`, `enabled_when`, `tip` | A one-shot action. |
| `PanelSpec` | `id`, `title`, `when`, `order` | A section of the item panel; smaller `order` first. |
| `OverlaySpec` | `id`, `label`, `default_on`, `valid_for`, `tip` | A drawing in the view; the player switches it on and off. |

`hint` of a tool is its status line. `tip` of a tool, a command or an overlay is its tooltip: a paragraph of at most 240
characters (no new line) the editor shows when the pointer rests on the tool's, command's or overlay's control (the mode's
lists and the overlays' switches; the command palette shows it as the line under the entry), wrapped, in the style and
after the delay of the editor's own tooltips. Empty (the default) is none; a longer one refuses the mode. Say what the
control is for in the first sentence; a command whose label says it all needs none. A mode's panel section gives its
controls' tooltips with a `State` widget ([Pages](Program-pages#pages)).
Ids are names of letters, digits, `_` and `-`, at most 48 bytes.

- `PickMode` of a tool: `None` (the click's screen place only), `Face` (the face under the cursor and the point of it
  the click met), `CornerPlace` (the face, and the place of its corner nearest the click), `GroundPoint` (the point of
  the course the click met, with no face).
- `SelectionRule` of a command: `Anything`, `Faces(n)` (at least n faces), `Places(n)` (at least n corner places) or
  `Entry` (an entry of the document is chosen). A command is greyed until its rule holds.
- `PanelWhen`: `Always`, `Faces`, `Places` or `Entry`.
- `OverlayValidity`: `Static`, `UntilChange(mask)` with the bits `CHANGE_DOCUMENT` (1), `CHANGE_SELECTION` (2) and
  `CHANGE_COURSE` (4) (another bit refuses the program; with 0 the drawing is kept whatever changes), `Camera(metres)` (while the camera is within that distance of where it was), or `Every`.
- Keys: `Key::plain(b'J')` or `Key::with(KeyCode::Char(b'K'), CTRL)`. A function key can be written
  (`KeyCode::Function(n)`), but the editor keeps all twelve, so no mode can take one. The game keeps these: function
  keys F1, F2, F3 (the editor's second view; Shift+F3 swaps it with the main view), F4 (the editor's outliner) and F9 to F12, and F5 to F8 (the editor's workspaces); the letters W A S D Q E C M R T N G H X Y Z V B O I with no modifier but Shift, and L (lays the picture from above), F (frames the picked faces) and K (the texture browser; Shift+K the knife) the same way; the digits 1 to 5;
  Ctrl+S, Z, Y, W, F, T, E and D; Ctrl+0; Alt+H (shows the hidden faces) and Alt+A (lets go of the selection). (Ctrl+Space, the command palette, cannot be named: a key is a letter, a digit or F1 to F12; a mode's tools and commands are listed in the palette and the right-click menu with their keys.) (P and Ctrl+J are the editor's too, but a mode with a command on one of them has
  it while the mode is open.) A key on one of them, or on two specs of one mode, refuses the program.

### Places

A mode may list **places** of its course for the player to go to: the join editor lists the joins of a connected
course, the markers sample its markers. The game knows nothing of what a place is; the program decides what it lists.
The mode says it has places with `ModeSpec::places = Some(PlacesSpec::new("Go to a join"))` (the title of the list,
1 to 64 characters) and gives `EditorMode::places` a function (a mode with places and no function refuses the program at
its start). While the mode is open the game calls it (`editor.places`) when the mode opens, and again whenever the
document or the course changed and has been left alone for a moment; the function answers the list:

```rust
use rc2k_program::editor::places::{ModePlace, PlacesIn};
use rc2k_program::guest::Failure;

/// A course unit is 1/65 536 of a metre.
const UNIT: i32 = 65_536;

fn places(_asked: PlacesIn) -> Result<Vec<ModePlace>, Failure> {
    // "Join 41-42" at the first stage's finish, looking 30 m on along the road, with a note.
    let mut join = ModePlace::new("Join 41-42", [120 * UNIT, 0, 40 * UNIT], [150 * UNIT, 0, 40 * UNIT]);
    join.note = "3 entries".into();
    Ok(vec![join])
}
```

| `ModePlace` field | What it is |
| --- | --- |
| `name` | The name in the list and on the map, 1 to 64 characters, plain text, **each place's its own** (the editor keeps the place gone to last by it) |
| `at` | The place, in course units |
| `toward` | A place the view looks toward from `at` (along the road), in course units; the same x and z as `at` is no direction (the camera keeps its heading) |
| `note` | A few words beside the name ("3 entries"), at most 40 characters; may be empty |

The editor shows them, in the order given: a list as the first of the Item panel's sections, under the title, each
row a **go** button, the name and the note (with **Previous** and **Next** above it); a mark with the name at each place
on the map window (Shift+M), a click on a mark going there; and the keys PageDown and PageUp (the commands Next place and
Previous place of the palette) for the next and the previous place. Going to a place puts the camera 24 m behind `at`
(on the line from `toward` through it) and 10 m above it, looking down at it, so that the way on lies ahead in the
picture. The place gone to last on each course (the mode and its target) is kept in `var/rc2k_editor_places.toml`; when
the mode opens on that course again the editor goes back to it once the first list has come.

`PlacesIn` holds the document's and the course's revisions the list is asked for; the function asks the game for the
rest (the document's entries, the route's checkpoints) with queries, as an overlay's does. The answer is checked as a
whole: more than 256 places (`MAX_EDITOR_PLACES`), a name that is empty, too long, not plain or the same as another
place's, a note of more than 40 characters (`MAX_EDITOR_PLACE_NOTE_CHARS`), or a place more than `MAX_EDITOR_COORDINATE`
from 0 (32 768 m, all the course's numbers reach) fails the call; the list and the status bar then say why. A mode in the raw form answers `editor.places` with
`places::places_reply(&list)`.

### Host edits

`HostEdits` is a set of bits for the editor's own tools. On a built course those tools do not change the course (the
document does), so a mode that wants a tool to work says it takes the edit over: the game then calls the mode's
`editor.translate` with the edit and the program answers with ops that make entries of it. A tool whose bit the mode
does not take is refused with "not changed: this course is built by a mod's program".

| Constant | The edit |
| --- | --- |
| `MOVE_CORNERS` | Moving and merging corners, and the Sculpt tool's strokes |
| `HIDE` | Deleting faces (Del) |
| `TEXTURE` | Changing a face's texture |
| `ADD_FACES` | The faces the editor's tools lay (New face, New wall, the line tools) with the switches beside them |
| `OBJECTS` | Objects put, moved, turned and deleted |
| `SWITCHES` | The switches of faces (solid wall, no driving, wet surface) |
| `LIGHT` | The light of corners |
| `LAMP` | The lamp light of corners (the Light section's Set lamp light and Clear lamp light, `HostEditIn::LampTo`: 1 to 255 sets, 0 clears): how much of a night stage's lamp colours a lamp-lit face adds to its corners' light. The section shows the lamp controls only to a mode that takes this |
| `OVER` | The picture over a face's own and its opacity |
| `LOOKS` | Whole looks given faces in one step: the Face tool's **Light shaft** (`HostEditIn::Looks`: each face with its type bytes, the kinds of its two pictures, its switches and the opacity of the picture over at its four corners, as the editor works the shaft out; at most 4096 faces, `MOST_LOOKED`) |
| `SPLIT` | Faces split off the faces they share corners with (`HostEditIn::Split`; `rc2k_program::face_copy::split_points`) |
| `CUT` | The knife: faces cut in two along a line (`HostEditIn::Cut`: a place on the cut, a direction square to it, the faces, and whether the exact look is kept; `rc2k_program::knife` works out the pieces as the editor does) |

`HostEdits(0)` takes none; `HostEdits::ALL` takes all. A mode on a stage of its own (`ModeCourse::OwnStage`) takes
none: the editor's tools change the stage itself there, and a mode that names any refuses the program at its start.

A mode is offered on the course it works on: a mode on a stage of its own on the stages of its mod, a mode on a built
course only on the course built for it ("works on the course its mod's builder makes: open it from the mod's entry").

## Events

The editor's events are numbered 32 to 42 and are of the presentation class. The function the game calls is the one the
mode's `EditorMode` was given for the event (the method of the same name, in the third column).

| Event | Code | Method | Given | Answers |
| --- | --- | --- | --- | --- |
| `editor.open` | 32 | `open` | `OpenIn`: the mode, the target, how many faces the course has | ops |
| `editor.tool` | 35 | `tool` | `ToolIn`: the tool and `ToolEvent` (Activate, Deactivate, Click, Confirm, Cancel) | ops |
| `editor.command` | 36 | `command` | `CommandIn`: the command, the modifier bits, the entries chosen | ops |
| `editor.menu_pick` | 37 | `menu_pick` | `MenuPickIn`: the command, the token of the popup item picked, the entries chosen | ops |
| `editor.translate` | 38 | `translate` | `TranslateIn`: a `HostEditIn` | ops |
| `editor.panel` | 39 | `panel` | `PanelIn`: the section, the two revisions, the entries chosen | a `Page` |
| `editor.panel_event` | 40 | `panel_event` | `PanelEventIn`: the section, the widget's token, the `PageValue` | ops |
| `editor.overlay` | 41 | `overlay` | `OverlayIn`: the overlay's id and the three revisions | a drawing |
| `editor.places` | 42 | `places` | `PlacesIn`: the document's and the course's revisions | the places ([Places](#places)) |

- The revisions in `PanelIn` and `OverlayIn` count how many times the course, the document and the selection changed.
- `editor.open` comes once, when the mode opens on a target, after its documents are read.
- A `ClickIn` holds the face under the cursor (hidden faces are not picked), a place in course units (the point of the
  face the click met, the ground point, or the corner place, by the tool's `PickMode`), the screen place in pixels and
  the modifier bits (`SHIFT`, `CTRL`, `ALT`).
- Only `open`, `tool`, `command`, `menu_pick`, `translate` and `panel_event` may return ops (`Vec<Op>`). Panel pages are the
  widgets of [Program interface](Program-pages#pages), under the same limits.
- `editor.translate` is called only for the bits of `host_edits` the mode takes (the edits: `Texture`, `Switches`,
  `OverTexture`, `OverRemove`, `OverOpacity`, `OverFade`, `OverCorners`, `LightTo`, `LightStep`, `LightCorners`, `LampTo`, `Looks`, `Hide`, `Merge`, `MergePairs`,
  `Collapse`, `Move`, `Laid`, `PutObject`, `ObjectsAway`, `ObjectsMoved`, `ObjectsPosed`, `Placed`, `TextureAdd`,
  `Sculpted`, `MovedEach`). `MovedEach` (the `MOVE_CORNERS` bit, and `OBJECTS` for its objects) is the editor's turn or
  scale of a selection (R): `places` lists the places of drawn faces' corners, each with how far everything there moves
  (`PlaceMove`: `at`, `by`, course units; at most 512, `MOST_MOVED_PLACES`), and `objects` the places of the objects
  among the picked faces with how far each moves (their stance kept; at most `MOST_OBJECTS`), as one step. `ObjectsPosed` gives each object (by its place) its whole stance after the editor's lean or size: `turn`,
  `lean` (0 to 180) and `lean_heading` in degrees, `size` in sixteenths of its model (`PosedObject`).
  An `ObjectsAway`, `ObjectsMoved` or `ObjectsPosed` edit names up to 1024 objects (`MOST_OBJECTS`: an entry for each object fits half
  a call's 2048 ops), and the editor refuses a step of more; a `Laid` edit holds 64 faces of each of its lists, and a
  plan of more comes in several edits, one after the other.
- A handler that fails 3 of its last 20 calls is switched off until the mods are read again, with a notice that names
  the mod. Any failure counts: an answer the checks refuse, running out of instructions or time, and a call the program
  ends with an error (`Err(Failure)`): the call is refused and the program stays on. A trap, memory that runs out or a
  host fault switches the handler off at once and the program is made again for its next call (it loses what it held
  in memory); its other handlers, its HUD pieces and its pages go on. The same holds for a HUD piece ([HUD pieces at
  the limit](Program-limits#hud-pieces-at-the-limit)).

### Ops

A reply is a list of ops (a `Vec<Op>`), applied in order. An op changes nothing outside the mode: it cannot name a
path, a file, another mod, the race, a verb or a setting.

| Op | Does |
| --- | --- |
| `Add { kind, payload }` | A new entry; the game numbers it. |
| `Replace { id, payload }` | Replaces an entry's payload. |
| `Remove { id }` | Removes an entry. |
| `Move { id, position }` | Moves an entry to a place in the document's order. |
| `Group { label, ops }` | Ops that are one step of undo. A group does not hold a group, and is not empty. |
| `Select(Selection)` | Selects faces, corner places or entries of the document. |
| `FocusCamera(place)` | Looks at a place. |
| `Status { text, refused }` | A line for the status bar (at most 256 characters); `refused` shows it as a refusal. |
| `Popup { items }` | A menu at the mouse (1 to 16 items); the pick comes back as `editor.menu_pick`. |
| `Hide { faces }` | Hides faces for the session, as the editor's own H does. |

An op list that fails any check is refused whole and nothing of it is done. Limits: at most 2048 ops a call (a group
counts its ops too), a group of at most 1 MB, an entry's payload at most 4096 bytes, a selection at most 8192 items, a
place within `MAX_EDITOR_COORDINATE` either way (`i32::MAX` course units: 32 768 m, all the course's numbers reach). Two
such places may be farther apart than an `i32` holds: add and subtract places in `i64`.

## Queries

During an editor call the program asks the game about the open course with `rc2k_program::guest::editor_query(&query,
room)`, which gives an `EditorAnswer<T>`: the `header` (the revisions the answer is of, and the count of all items)
and the `items`, read as records of the type `T` (`FaceRecord`, `SelectionRecord`, `EntryRecord`, ...: the table
below). `room` is the most bytes the answer may take, and `query.answer_room()` a room that holds any answer the
game may give to the query (an answer past the room is `Error::TooBig`). The room is reserved in the program's memory
for the question alone, not filled, and freed when the answer is read: a room of a whole call's 8 MiB costs the program
that much of its 64 MiB once, however many questions it asks. A `T` that is not the query's record is
`Error::BadArgument`, and the game is not asked:

```rust
let answer: EditorAnswer<SelectionRecord> = guest::editor_query(&EditorQuery::Selection, EditorQuery::Selection.answer_room())?;
```

Outside a call of an editor event of the mode a query is refused with `Error::NotAllowed`. The topics are 32 to 45; lengths in arguments are whole millimetres, and places in answers are course units.

| Topic | Query | Answers | Limit |
| --- | --- | --- | --- |
| 32 | `Info` | The counts of faces and points, the box they lie in, the sources faces come from | |
| 33 | `Faces { start, count }` | A run of faces by number | 2048 a query |
| 34 | `Points { start, count }` | A run of points by number | 4096 a query |
| 35 | `FacesNear { x_mm, z_mm, radius_mm }` | The faces with a corner in a circle | radius to 400 m; 2048 faces |
| 36 | `FacesOfOrigin { source, number }` | The faces that came from one source's face | |
| 37 | `Selection` | The faces and corner places selected, the face under the cursor, the active tool | 8192 |
| 38 | `Camera` | The editor's camera and view of the last frame | "no frame has been drawn yet" (-8) before the first |
| 39 | `Pick { x, y }` | The faces a line of sight through a screen pixel meets, hidden ones left out | 16 hits |
| 40 | `Gaps { x_mm, z_mm, radius_mm, rules_mm }` | Edges near a place no face covers | radius to 200 m; 4096 gaps |
| 41 | `Document { name, start, count }` | A run of a document's entries (each with `waiting`: an entry of phase `BeforeBuild` the course shown is not built with yet) | 512 a query |
| 42 | `FacesByNumber { numbers }` | The faces with the numbers listed, one record for each number, in the list's order | 32 768 numbers a query; the call's bytes |
| 43 | `PointsByNumber { numbers }` | The points with the numbers listed (faces' corners), in the list's order | 32 768 numbers a query; the call's bytes |
| 44 | `FacesNearPlaces { radius_mm, places_mm }` | The faces with a corner within the radius of any of the places (x and z), each face once, in the order of their numbers | 16 384 places a query; radius to 400 m; the call's bytes |
| 45 | `Route { backward, start, count }` | A run of the checkpoints of the course's route in the order driven (the forwards route, or the backwards one): each its number along the route, its marker face's number and its place (`CheckpointRecord`). The header's total is the route's length; a course with no route answers none | 4096 a query |

- `Route` is how a mode measures a place against the road: the checkpoints' places are the route on the plan, and a
  checkpoint's marker face, asked for with `FacesByNumber`, says where it came from (its source), so a mode on a
  course built of several stages can tell which stage each stretch of the route is. A route longer than one query
  holds is asked for in runs (`start` at the count read so far, until the header's total is reached).
- Each answer starts with a header record: how many times the course, the document and the selection changed, and how
  many items there are in all.
- `Gaps` uses the editor's own distances unless `rules_mm` gives three: how far a wall must go down from a flat face's
  edge to close it, how near a face must lie to cover a point, and how far apart the points looked at lie (each 20 to
  8000 mm). A flat face's edge is closed only by a neighbour touching it, within 5 cm.
- A document that the mode does not have is refused with -3.
- `FacesByNumber` and `PointsByNumber` refuse the whole list (-7) when it names a number the course has none of;
  the log names the number.
- A refused query gives the program a code and a line in the log: -4 outside an editor call, -6 over the quota, -7 for
  arguments that are not valid, -8 for what the editor has none of, -5 for an answer past a limit.

| Quota | Value |
| --- | --- |
| Queries and bytes of one call | 64, 8 MiB (the allowance starts again with every call; nothing is counted over a whole session) |

### A command over the whole selection

A command works on what the player selected, and that may be thousands of faces (8192 at most: the `Selection` query
of a larger selection is refused with `Error::TooBig`, and the command can tell the player to select fewer). Ask about them with
the three list queries, which answer a whole list in one question: the count of questions never bounds a command.
What bounds it is the bytes of the call's answers, 8 MiB together. A face's record takes 46 bytes of an answer and a
point's 24 (and each answer 32 bytes besides: `EditorQuery::answer_room` is the room to give any query: the whole
answer of a by-number one, the most records of a circle, a pick or the gaps, and the call's 8 MiB for the questions
whose answers only the course bounds), so the largest selection (8192 faces, 0.4 MiB), its points (four a face, 0.8 MiB) and the faces round all its
corners with their points fit in one call several times over. A list longer than one query takes (32 768 numbers,
16 384 places) is asked in parts.

```rust
use rc2k_program::editor::query::{
    EditorAnswer, EditorQuery, FaceRecord, NO_CORNER, PointRecord, SelectionRecord,
};
use rc2k_program::error::Error;
use rc2k_program::guest;

/// Every selected face and the places of its corners, in three questions.
fn selected() -> Result<(Vec<FaceRecord>, Vec<PointRecord>), Error> {
    let picked: EditorAnswer<SelectionRecord> =
        guest::editor_query(&EditorQuery::Selection, EditorQuery::Selection.answer_room())?;
    let numbers = picked.items.first().map(|s| s.faces.clone()).unwrap_or_default();

    let query = EditorQuery::FacesByNumber { numbers };
    let faces: EditorAnswer<FaceRecord> = guest::editor_query(&query, query.answer_room())?;

    let corners: Vec<u32> = faces
        .items
        .iter()
        .flat_map(|face| face.corners)
        .filter(|&corner| corner != NO_CORNER)
        .collect();
    let query = EditorQuery::PointsByNumber { numbers: corners };
    let points: EditorAnswer<PointRecord> = guest::editor_query(&query, query.answer_room())?;
    Ok((faces.items, points.items))
}
```

`FacesNearPlaces` finds the faces that meet at the corners a command moves or lights, for all the corners at once
(a radius of a few millimetres finds the faces with a corner at the place itself). Its answer does not say which
place a face is near: tell it from the corners' points. How many faces it finds is the course's to say (where walls
and pieces added by entries meet, a dozen faces or more share a corner), so give it `query.answer_room()`, the room
that holds any answer; a smaller guess fails with `Error::TooBig` at such a corner.

The other end of a command is its ops: 2048 a call and 1 MB of output. A command over thousands of faces should
keep them in few entries (a kind whose text fields hold a packed list of faces, as the connected rally's *Delete
faces* does), not make an entry for each face: a document holds 8192 entries.

Only a call is bounded: there is no limit on the queries a program makes over the whole time a document is open, and
that is intended. A program that runs away is stopped by the call's time and instruction allowance, and a limit per
open document could break a big stage build; the quota above starts again with every call.

Time the game spends answering counts toward the call's time.

## Overlays

An overlay is a drawing in the course's own space, in metres, projected with the editor's view, drawn under the editor's
windows and asked for again only when its validity (`valid_for`) is over. `editor.overlay` answers with
a list of `Overlay3Cmd`:

| Command | Does |
| --- | --- |
| `Origin([f64; 3])` | The place the offsets after it are from (an `f64`, so a far corner keeps its precision). |
| `Line { a, b, width, rgba }` | A line, 1 to 8 pixels wide. |
| `Poly { points, rgba, filled }` | 3 to 16 corners, outline or filled (a fill is meant for a convex polygon). |
| `Marker { at, shape, size, rgba }` | A cross, square, circle or diamond of 1 to 32 pixels. |
| `Label { at, text, rgba }` | Text of at most 64 characters. |

- At most 2048 commands and 16 000 vertices (a line counts 2, a polygon its corners, a marker or a label 1).
- Every number is finite and within 32 768 m of the origin of the course, or the whole drawing is refused.
- Blending is alpha only. A line or polygon that crosses the near plane is cut there, not dropped.
- A label, a marker and a short line (up to 5 m: a pole under a marker) are hidden when the course's faces stand
  between them and the camera (looked at a few labels a frame and again when the camera has moved a metre), and fade out
  between 60 and 240 m from the camera. One within 3 m of the camera is always shown.

### The time of a call

| Call | Instructions | Processor time |
| --- | --- | --- |
| `editor.overlay` | 40 000 000 | 20 ms |
| The other events (tools, commands, menus, panels) | 100 000 000 | 1000 ms |
| `editor.translate` (an edit of the whole selection is translated at once) | 2 000 000 000 | 5000 ms |

The time is the processor time of the game's thread for the call, as for every program call ([Interface
programs](Program-limits#calls-allowances-and-what-stops-a-program)): a machine busy with other programs does not
make a call run out of it. A call that runs out of time (the game says so in milliseconds) is a failure. An overlay
that runs out of *time* (a slow machine) is not held against its handler: that frame's drawing is skipped (the one before stays) and the next frame asks again.
Running out of instructions or any other failure counts toward the switch-off of 3 in 20. The output of a call is at
most 1 MB.

## Documents on disk

The game writes and reads every document the same way, as TOML, so a mod needs no codec. Before a file is written the
game reads the text back and compares it with the entries.

- The file is the document's `template` with `{target}` replaced by the target's key (1 to 48 of `a-z 0-9 _ -`).
- A mod in a folder is saved into its folder (`mods/<id>/<file>`). A mod in an archive is saved into the player's store,
  `var/mods/<mod id>/documents/<the same file name>`; the game puts a document there only under the mod's id and only a plain name
  of a `.toml`, `.txt` or `.json` file up to 1 MB.
- What a build of that mod reads of its own data (`programs/...`) is the store's copy when there is one, else the mod's
  file. The store's copies count as the mod's files everywhere: in its fingerprint (replays, records, a network game),
  in its size and in what a host sends (see [Mods in play](Mods-in-play)). The mods are read again after a save.
- The old file is kept as `<name>.bak`; the new one is written beside it and moved into place, so a failed save never
  leaves half a file.
- "Revert to the mod's file" (a button in the Entries section) asks, then drops the unsaved changes (for a mod in a
  folder) or deletes the store copy (for an archive), and reads the documents again.
- A file the mod does not have is a document with no entries.

A document, as the game writes it. The kind's number is first, its name after the `#`; then a key for each field the
kind has, in the kind's order. Lengths are thousandths of a metre, places are course units, a choice is its option's
name.

<!-- example: toml -->
```toml
# The entries of the document "markers" of the mode markers:course.
format = 1
mode = "markers:course"
document = "markers"

[[entry]]
kind = 1     # Marker
name = "Start"
at = [6553600, 655360, 13107200]
height = 3000
colour = "red"

[[entry]]
kind = 1     # Marker
name = "Water"
at = [6881280, 589824, 13369344]
height = 2500
colour = "blue"
```

## Opening a mode

- **A mode with a course builder** is opened by a menu entry of the mod: the pick returns `Action::OpenEditor { mode,
  target }`. From the pick of a menu entry or an event of a page (a button of the mod's page), only a mode of the mod's own program, a target of `a-z 0-9 _ -` up to
  48 characters. The target is the document of a drive of a rally in force whose course the mod's builder makes: the
  game gives the program those documents with the menu's entries (`menu.drive_documents`: each a target and a title),
  and the course built is that drive's stages. So a mod with such a mode has a rally whose `[course]` names its builder
  ([Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds)). Any other target is answered with the
  notice "The editor does not open: no drive of a rally in force has that document (is its mod on?)". The stage
  editor's own list of stages has the same targets after the stages. No race, replay or network game is involved.
  The game builds the course on the programs' worker (the loading bar shows how far the program says it is, and the
  window keeps answering the system; **Escape** stops the build and goes back to the menu), keeps the build on disk
  like a race's, and opens the stage editor on it at the editor's camera.
- **A mode with no course builder** is chosen in the stage editor's shelf, on a stage of the mod's own. The shelf
  greys a mode out with the reason when it works on courses of its own mod only, and when another mode's document has
  unsaved entries.
- On a course a program builds, a mode is open for the whole session: the editor closes to leave it.

## Two phases on a built course

A race on the mod's rally is built the same way when the drive's document has entries: the game reads the drive's
document from the mod's files (the file the editor saves, by the mode's `DocumentSpec` template), as the editor does
when it opens, gives the first phase the entries of phase `BeforeBuild` and the second those of phase `AfterBuild`
(with `pack` set). So the course raced is the course edited, and the builder's code is the same for both. A drive whose
document has no entries (or no file) is raced on a course built in one call, with `job.editor` `None`. The faces and
points a second phase adds after the last ones lie in no cell of the course file; for a race the game files every face
into the cell of its first corner and every point into its own, so they are drawn and driven on. The kept build is
built again when the document's file changes. A mod with several modes on a built course has the entries of each
mode's documents, the modes in the order the program registered them.

The course builder (`course_builder!`, see [Program course builders](Program-course-builders)) is called twice over the
same program. The editor's records are added to its input, and the crate reads them into `job.editor` of the
`BuildIn` it gives the builder (`EditorBuildIn`): the `target` (`IN_TARGET` on the wire), the `entries` (`IN_ENTRY`: phase, kind, id, payload) and, for the second phase, the `base` (`IN_EDIT_BASE`:
the first phase's whole output, which `Course::parse` reads back as a `Course`).

The first phase:

- is the heavy build, from the target and the entries of kinds with phase `BeforeBuild`;
- is kept on disk by the programs' cache (the key holds the target and the entries);
- runs again when the player asks: a change of a `BeforeBuild` entry is not shown at once (the build takes its time).
  The editor says so in the status line (a status line the mode's own command said of the change it made stays) and,
  until the course is built again, counts the changes not built yet in a banner at the top of the view ("3 changes
  are not built yet: the view may be out of date", with the button), in the Entries section and at the right of the
  status line ("3 changes not built"). The entries that wait are told to the mode's program: an `EntryRecord` of the
  `Document` query has `waiting` set for an entry of the phase the course shown was built before it was made or
  last changed, so that an overlay can draw what it will do (the join editor's *Changes not built yet*). The count compares the document's entries of the phase with those the course
  was built with, by kind and values (an entry's id does not count): an entry changed is one change, one added or
  deleted one, and a new order of the same entries one. The Entries section's (and the banner's) **Build the course again** button runs the
  first phase on the worker for the document as it is (**Stop the build** leaves the course as it was), then the
  second phase on its result, and makes the scene from that at the same camera; what was picked is found again by its
  place. A mode with no `BeforeBuild` kind has no such button. A build that fails leaves the course shown and says
  why; when it is the second phase that fails on the new course, the new course is shown without the document's
  `AfterBuild` entries and the document is left as it is;
- may carry an `Origins` part: a table of up to 66 sources (stage, road, ...) with a label of at most 64 bytes and,
  for each face in the course's order, its source and number there. The editor shows it in the picked face's facts and
  the queries answer with it.

The second phase:

- is given the first phase's whole output and the entries of kinds with phase `AfterBuild`, and answers with a full
  result;
- runs again at every change of such an entry, on the worker, 150 ms after the last change; a newer change cancels the
  build that is running;
- must keep the first phase's numbers. A face it deletes keeps its place and is given a type byte nothing draws; a
  texture or a lift changes the face or its points in place; new faces and points stand after the last;
- is told, when it is a race's second phase (`pack`), that the numbers need not be kept;
- is run once when the editor opens, with the document's entries, before the stage loads, so the first frame shows the
  course the document makes (a second phase that fails there leaves the first phase's course; the editor asks again
  and says why); the entries that build left out are shown red and counted as soon as the mode opens.

What the game does with the second phase's result:

- It reads it as an edit list over the first (`rc2k_core::stage_edit::rebuild`). Looks, moved points and hidden faces
  (a hidden face whose look, light or fade an earlier entry changed is only hidden: its look does not show)
  change the scene as it is, with the camera and the selection kept; added faces make the scene again at the same
  camera.
- A result that does not keep the numbers (or changes the textures past the 256th) is not an edit list: the editor
  begins again from its course, which costs the selection and a scene made again.
- A document that has entries when the editor opens is held the same way from the start (the first phase's course and
  the list of what the second phase did), and so is the course of a scene made again: the first edit after either is
  shown in the scene as it is.
- The entries a command of the mode or a control of its panel adds are chosen in the Entries section, for the player
  to set their fields, unless the answer chooses entries itself (`Op::Select`). The editor's own edits that a mode
  translates leave the choice alone.
- A result the game refuses (a trap, a time out, a result that does not check) undoes the document's last step and
  says why in red; the scene keeps the last course that was good.
- An entry the program cannot apply (it names a face the builder no longer makes, say) is not a refusal. The program
  leaves it out, applies the rest and lists it in a `Skipped` part: up to 64 entries, each the entry's number and a
  reason of one printable line of at most 240 bytes, an entry once. The editor shows such an entry in red in the
  outliner (F4) and Entries section, with the reason beside it, and its status line says how many did not apply.
  The Entries section's **Delete the entries that did not apply** deletes the listed ones from the document in one
  step of undo; the editor never removes them by itself.
- The course is shown again at once after each change. Undo and redo take the document's steps and the stage editor's
  own, in the order they were made.
- The editor's own tools are refused on such a course unless the mode takes the edit over (`HostEdits`).

## Limits

| Limit | Value |
| --- | --- |
| Modes a program adds | 4 |
| Documents, kinds, tools, commands, panels, overlays of a mode | 4, 64, 16, 32, 8, 8 |
| Fields of a kind, options of an enum | 32, 64 |
| Text field, metres decimals | 256 characters, 3 |
| Mode help, tool hint | 1024 characters, 128 characters |
| Tooltip of a tool, command or overlay | 240 characters |
| Document file, template, target | 1 MB, 96 bytes, 48 bytes |
| Entries of a document, payload of an entry, all of a document | 8192, 4096 bytes, 4 MB |
| History of a document | 200 steps, 8 MB |
| Ops of a call, bytes of a group | 2048, 1 MB |
| Status line, selection | 256 characters, 8192 |
| Popup items | 16 |
| Places of a mode, note of a place | 256, 40 characters |
| Output of an editor call | 1 MB |
| Queries and bytes of a call | 64 and 8 MiB |
| Faces, points of a query of a run or a circle | 2048, 4096 |
| Numbers, places of a list query | 32 768, 16 384 (the faces and points they answer: the call's bytes) |
| Entries of a `Document` query, pick hits, gaps, checkpoints of a `Route` query | 512, 16, 4096, 4096 |
| Radius of `FacesNear`, of `Gaps` | 400 m, 200 m |
| Sources of an origins table | 66 |
| Skipped entries, reason | 64, 240 bytes |
| Overlay commands, vertices | 2048, 16 000 |
| Overlay label, line width, marker size | 64 characters, 8 px, 32 px |
| Overlay distance from the origin | 32 768 m |
| Failures that switch a handler off | 3 of the last 20 calls |

The sandbox's limits are on [Program API](Program-API); the interface program's on
[Program interface](Program-limits#limits).

## A walk through the smallest example

`mods/markers/` is a complete editor mod, its program written in Rust (`tools/programs/markers/`). It is a sample for
modders and comes with the game's builds. Its parts:

```text
mods/markers/
  README.md             what the mod does and how to try it
  mod.toml              the mod's manifest
  rallies/sample.toml   the rally whose course the mode opens on
tools/programs/markers/
  README.md             a walk through the mod's files and the program, function by function
  modes/                the interface program with the modes (about 600 lines)
  builder/              the course builder
  kinds/                the kind of entry both use
```

What it does: a tool (key J) puts a named marker where a face is clicked; a command (P) puts one at the picked corner;
another (Ctrl+K) renames the chosen marker from a popup menu; a panel section lists the markers and sets what new ones
look like; an overlay draws each as a pole with its name.

The manifest, `mods/markers/mod.toml`, lists the interface program and a course builder:

<!-- example: manifest -->
```toml
id = "markers"
name = "Markers"
version = "1.0.0"
author = "Sample"
description = "The sample of a stage editor mode: named markers put on a course with a tool, commands, a panel and an overlay. A race on its rally shows a pole at each marker."
game = ">= 0.1"

[[programs]]
file = "programs/markers.wasm"
api = 1
kind = "interface"

# The course builder of the mod's rally (rallies/sample.toml), whose course the editor mode
# "markers:course" opens on: the course of a stage of the game, with a pole at each marker of the
# drive's document, in the editor and in a race.
[[programs]]
file = "programs/markers_builder.wasm"
api = 1
kind = "course_builder"
```

The program has two modes. The first, `markers:place`, has the course `ModeCourse::OwnStage`: the editor's shelf offers
it on a stage of the mod itself (the sample ships none; a stage made in the editor with the mod chosen has it). The
second, `markers:course`, is the same mode with the course `ModeCourse::BuiltInTwoPhases`, built by
`markers_builder.wasm`: its first phase is the course of a stage of the game, its second a square pole at each
marker, as tall as the marker and of its colour, so a race on the rally shows the markers.
The game opens a mode on a built course only on the document of a rally's drive whose course the mod's builder makes,
so the mod has a rally, `rallies/sample.toml`, whose `[course]` names its builder:

<!-- example: rally mod=markers id=sample -->
```toml
name = "Markers sample"

# The mod's own course builder: the mod's id, a colon, the kind of the program.
[course]
program = "markers:course_builder"

# A rally with a `[course]` lists 2 to 64 stages. This builder makes its course of the first one.
[[stage]]
course = 71

[[stage]]
course = 34
```

The rally is one drive, raced as any stage, and its document is `markers__sample_fwd`
([the drive's document](Mod-rallies-and-cars#course-a-course-a-program-builds)). The game gives a program the documents
of its mod's drives with the mods page's entries (`menu.drive_documents`), and the sample makes an entry of each, whose
pick opens the editor on it:

```rust
fn mods_page_entries(menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    for document in menu.drive_documents {
        // The entry's key is the document's target: `entry_picked` is told it.
        let label = format!("Markers on: {}", document.title);
        entries.add.push(Entry::new(document.target, label));
    }
    Ok(entries)
}

fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenEditor {
        mode: COURSE_MODE.into(),
        target: picked.pick.key,
    })
}
```

In the game: options, mods, the mod's own page, "menu entries", then "Markers on: Markers sample, forwards". The stage
editor's list of stages has the course too.

The entry kind (`kinds/src/lib.rs`):

```rust
fn marker_kind() -> EntryKind {
    let mut kind = EntryKind::new(KIND_MARKER, "Marker", Phase::AfterBuild, DOCUMENT, MOST_MARKERS);
    // Each field: its tag, its key, its label, its type, and whether an entry must have it.
    kind.fields = vec![
        Field::new(F_NAME, "name", "Name", FieldType::Text { max_chars: 24 }, true),
        Field::new(F_AT, "at", "Place", FieldType::Place, true),
        Field::new(F_HEIGHT, "height", "Height",
                   FieldType::Metres { min: 500, max: 20_000, decimals: 2 }, false),
        Field::new(F_COLOUR, "colour", "Colour", FieldType::Enum { options: /* red, yellow, blue */ }, false),
    ];
    kind
}
```

The mode is described in `init` (`modes/src/lib.rs`, shortened): one document, one tool, three commands, one panel section,
one overlay.

```rust
// The mode on a stage of the mod: what the editor shows for it.
let mut place_mode = ModeSpec::new(PLACE_MODE, "Markers");
place_mode.help = "Put named markers on the stage. J is the Put tool: ...".into();
// The document the markers are kept in: a file of the mod's store for each stage
// (`{target}` is the stage's key), and the one kind of entry it holds.
place_mode.documents = vec![DocumentSpec::new(DOCUMENT, "markers/{target}.toml", DOCUMENT_BYTES)];
place_mode.kinds = vec![marker_kind()];
// The tool on the editor's shelf: key J, a click picks a face.
let mut put_tool = ToolSpec::new("put", "Put a marker", PickMode::Face);
put_tool.key = Some(Key::plain(b'J'));
put_tool.hint = "Click a face to put a marker there".into();
put_tool.tip = "Puts a marker pole on the face you click. Pick its height and colour in the Markers section first.".into();
place_mode.tools = vec![put_tool];

place_mode.commands = vec![/* at_corner (P), rename (Ctrl+K), clear */];

// The section of the editor's panel, shown whatever is picked.
let mut list_section = PanelSpec::new("list", "Markers", PanelWhen::Always);
list_section.order = 1;
place_mode.panels = vec![list_section];
// The overlay: its drawing stays good until the document changes, and it starts switched on.
let mut pins = OverlaySpec::new("pins", "Marker poles", OverlayValidity::UntilChange(CHANGE_DOCUMENT));
pins.default_on = true;
place_mode.overlays = vec![pins];
```

`init` then makes an `EditorMode` of each of the two specs, gives it one function for each editor event the mode
handles, and adds it to the program's handlers. It also gives a function for `menu.entries` at `mods.pages` and one for
`menu.pick`, whose answer is `Action::OpenEditor` for the course mode:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the mods page shows this mod, call `mods_page_entries`: I add an entry to it."
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // "When the player picks my entry, call `entry_picked`."
    handlers.menu_pick(entry_picked);

    // ... `place_mode` as above, and `course_mode`, a copy with a course builder's numbers ...

    for spec in [place_mode, course_mode] {
        let mut mode = EditorMode::new(spec);
        // "When the editor opens in the mode, call `mode_opened`."
        mode.open(mode_opened);
        // "When the player takes the mode's tool, clicks with it or puts it away, call `tool_used`."
        mode.tool(tool_used);
        // "When the player runs one of the mode's commands, call `command_run`."
        mode.command(command_run);
        // "When the player picks an item of a popup a command opened, call `rename_picked`."
        mode.menu_pick(rename_picked);
        // "When the panel shows the mode's section, call `panel_section` for its widgets, and
        // `panel_changed` when the player changes one."
        mode.panel(panel_section);
        mode.panel_event(panel_changed);
        // "When the overlay is to be drawn, call `draw_pins`."
        mode.overlay(draw_pins);
        handlers.editor_mode(mode);
    }
    Ok(handlers)
}
```

Each function is given its event's record and returns its answer: `mode_opened(OpenIn) -> Result<Vec<Op>, Failure>`,
`panel_section(PanelIn) -> Result<Page, Failure>`, `draw_pins(OverlayIn) -> Result<Vec<Overlay3Cmd>, Failure>`, and so
on. The markers are not edits of the course's faces, so the mode has no `translate` function.

To read the document the program asks a query (`EditorQuery::Document { name, start, count }`), reads the records as an
`EditorAnswer<EntryRecord>` and decodes each payload with `decode_payload`. To put a
marker it answers `Op::Add { kind, payload }` with the payload from `encode_payload`, and a `Status` line. The overlay
turns each marker's place from course units into metres (divide by 65 536) and answers a `Line` (the pole), a `Marker`
(the top) and a `Label` (the name).

To build it, run `tools/programs/build_mods.sh`: it builds every sample program (one cargo workspace,
`tools/programs/`) and copies `markers.wasm` and the course builder `markers_builder.wasm` into
`mods/markers/programs/`. Their source is `tools/programs/markers/`: `modes/` the interface program, `builder/` the
course builder and `kinds/` the library both use (the kind of entry and the colours). The `.wasm` files are ignored
by git. Copy `mods/markers` into the game's `mods` folder to try it (a built game has it
already). `mods/markers/README.md` says how to try it; `tools/programs/markers/README.md` walks through the programs
function by function.

### The rebuild test

`mods/rebuild_test/` is the sample for the two phases. The mod has two programs, and each is a crate of
`tools/programs/rebuild_test/` named as its `.wasm` file: `builder/` is the course builder `rebuild_builder` (the
course of a stage of the game as the first phase; the second phase applies the document's entries, in the editor and
in a race) and `modes/` is the interface program `rebuild_modes`, the mode that offers the entries. What both need, the
kinds of entry, is a third crate, the library `kinds/`. `tools/programs/rebuild_test/README.md` walks through the three;
the mod's `README.md` says how to try it. Its rally, `rallies/sample.toml`, names the builder, so the course is raced ("Rebuild test" in the stage
choice) and the mode has a drive's document to open on, as the markers' has. The mode `rebuild_test:course` has the
document `edits` (`edits/{target}.toml`) and four kinds, all of phase `AfterBuild`:

| Kind | Number | Command | Does |
| --- | --- | --- | --- |
| Hide | 10 | key 6 | Deletes the picked faces |
| Texture | 11 | key 7 | Gives them a texture |
| Lift | 12 | key 8 | Lifts them by 1.5 m |
| Quad | 13 | key 9 | Adds a quad at the picked corner |

Its builder reads `job.editor` (the `EditorBuildIn`): with `base` set it is the second phase and applies the entries
to that output, else it is the first phase (or a race on a drive with no entries), which get the same course. A race
on a drive whose document has entries is built in the two phases, so the race drives the edited course. The game's test `src/programs/rebuild_test.rs` runs it against an install of
the game (it is ignored by default; it needs `RC2K_GOLDEN_INSTALL` and `RC2K_REBUILD_WASM`).
