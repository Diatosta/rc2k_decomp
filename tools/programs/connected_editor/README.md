# connected_editor: the join editor and the route bar

The interface program of the sample mod [connected](../../../mods/connected/README.md): the join editor, a mode of
the stage editor for the course the mod's builder makes, the mods page's entries that open it, the HUD piece
"Route bar" and a section of the debug window. That page says what the player sees and how to try it; this one
walks through the program's code. The mod's course builder is [connected_builder](../connected_builder/README.md);
the road builder both use is the crate `rc2k_joined`, which this page does not walk through.

Words used below. A **handler** is a function of the program that the game calls when something happens. A
**document** is a list of entries that the game keeps for a mode of the stage editor, with undo and redo, and
saves. An **entry** is one hand-made change of the course ("hide this face", "merge these corners"). An **op** is
one thing a handler asks the game to do (add an entry, show a line in the status bar, group ops into one undo
step). A **query** is a question a handler asks the game while it runs (the course's counts, the picked faces,
the points of some corners). A **place** is a point of the course where the corners of faces meet. The course's
**units** are 65536 to a metre (`UNITS`).

## The files

The mod has two halves: what the game loads, in `mods/connected/`, and the programs' source, here in
`tools/programs/connected_editor/` and in `tools/programs/connected_builder/`. The words the editor and the mods page
show are plain words in the code: the mod has no language files.

| File | What it is for |
| --- | --- |
| `mods/connected/mod.toml` | the manifest: the setting `damage`, the two programs, and the HUD piece `id = "route_bar"` that `ROUTE_BAR_PIECE` names |
| `mods/connected/rallies/connected.toml` | the rally: six drives, each with the name of its document (`document = "wales"`); the mods page has an entry for each document |
| `mods/connected/programs/joins/<drive>_fwd.toml` | the join editor's document of a drive, driven forwards: what an entry's key names, and what the editor reads and saves |
| `mods/connected/programs/joins/<drive>_back.toml` | the same, driven backwards |
| `mods/connected/programs/joins.toml` | the builder's file of hand-fixed joins (only the format, in comments); not this program's |
| `mods/connected/programs/connected_editor.wasm` | this program, built (made by the build, not kept in git) |
| `mods/connected/programs/connected_builder.wasm` | the course builder, built from [connected_builder](../connected_builder/README.md) |
| `mods/connected/README.md` | what the player sees and how to use the join editor |
| `tools/programs/connected_editor/Cargo.toml` | the crate: its name and its two dependencies, the API crate `rc2k_program` and the road builder `rc2k_joined` |
| `tools/programs/connected_editor/src/lib.rs` | the modules, and the mod's files the program works with |
| `tools/programs/connected_editor/src/program.rs` | `init`, the mods page's entries, the join editor's mode |
| `tools/programs/connected_editor/src/route.rs` | the HUD piece (the route bar) and the debug window's section |
| `tools/programs/connected_editor/src/merge.rs` | which corners a merge of places joins |
| `tools/programs/connected_editor/src/cheap_hash.rs` | a fast hash table for the overlay |

## How it works

### The manifest

`mod.toml` names the program and the piece of HUD it draws:

```toml
[[programs]]
file = "programs/connected_editor.wasm"
api = 1
kind = "interface"

[[hud_pieces]]
id = "route_bar"
name = "text:route_bar"         # "Route bar", "Barra do percurso" (lang/)
per_player = true
default_on = true
replaces = "progress_bar"
# Only in races on a course this mod's builder made (or a mod's that needs this one).
races = "own"
# It sits where the game's bar sits: only who sees it can be chosen.
options = ["players"]
```

`replaces = "progress_bar"` draws the piece instead of the game's bar. `races = "own"` keeps it to the courses
of this mod and of mods that depend on it.

### The document

The hand work of a drive is a document, a TOML file named by the drive's `document` and its way:
`programs/joins/wales_fwd.toml`. In a mod in a folder it is saved there. In a zip it goes to the player's store
(`var/mods/connected/documents/`). The twelve files of the mod hold only their header. The format of an entry is
in the wiki. The program never holds the document: the game keeps it, with undo and redo, and the builder applies
the entries the next time it builds.

### `lib.rs`

It declares the five modules and has `#![deny(unsafe_code)]`.

### `program.rs`, top to bottom

The file begins with constants. `ROUTE_BAR_PIECE` is the piece's `id`. `ROOM`, `SMALL_ROOM`, `FACE_ROOM` and
`POINT_ROOM` are the bytes kept for an answer. `MOST_FACES`, `MOST_STRIP_FACES`, `MOST_TRANSLATED`
and `MOST_PLACES` limit how much one command works on, `POINT_SPAN`, `FACE_SPAN`,
`MOST_POINT_QUESTIONS`, `POINT_GAP` and `RUNG_RESERVE` limit how many records one question asks for and how many
questions a command keeps. `NEAR_MM` is how near a corner is to a place to be at it. A call may ask the game only
`MAX_EDITOR_QUERIES_PER_CALL` queries, so most of the file counts and spares them. `MOST_NEW_READS`,
`MOST_NEW_FACES`, `MOST_ENTRIES_MARKED` and `MOST_NEW_DRAWS` limit what one drawing of the overlay does, because
a call may run only so many instructions, and `MOST_READ` limits how many entries' readings it keeps. Some
`thread_local!` cells keep what must outlast a call.

**1. `begin_call`** sets the count of queries asked in this call to 0. **`questions_left`** says how many more
the call may ask. **`ask`** sends one `EditorQuery` to the game, counted against the call, and answers the game's
records of the type asked for (an `EditorAnswer<T>`: the answer's header and its items), or a reason in words once
the questions are used; the room it gives the answer depends on the kind of query.

**2. `status`** makes an `Op::Status`: a line in the editor's status bar, `refused` for a message that says why
a command did nothing.

**3. `init`** is called once, when the game starts the program:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the mods page shows this mod, call `mods_page_entries`: I add entries to it."
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // "When the player picks one of my entries, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "While a race is on the screen, call `route::draw_route_bar` to draw the piece route_bar
    // (as `mod.toml` lists it), and tell it the course's timed places and each car's way along
    // it." In the raw form: it reads the game's block and writes its drawing's block itself.
    handlers.hud_frame_raw(ROUTE_BAR_PIECE, &[HudInput::Course], route::draw_route_bar);
    // "When the debug window opens in a race, call `route::debug_section` for my section of it."
    handlers.debug_section(route::debug_section);
    // The join editor, a mode of the stage editor. ...
    handlers.editor_mode_raw(editor_mode::mode(), join_editor);
    Ok(handlers)
}
```

The mode is given to the game in the raw form (`editor_mode_raw`): one function, `join_editor`, is given every
editor event of the mode as the game's own block of bytes and answers the block the game reads. The typed form,
`EditorMode` with a function for each event, writes an overlay's whole drawing anew on every call. This overlay
keeps each entry's marks as written bytes from one call to the next and puts the kept pieces together
(`drawing`), so that a document of hundreds of entries stays within what a call may run. A mode written from
scratch uses `EditorMode`: [markers](../markers/README.md).

**4. `mods_page_entries`** is called when the mods page shows the mod. It adds one entry for each document in
`menu.drive_documents`, the documents of the drives whose course this mod's builder makes: the entry's key is the
document's target and its label is "Joins: " and the document's title. **`entry_picked`** answers a pick with
`Action::OpenEditor`: the stage editor in the mode `connected:joins`, on that document's target.

**5. `join_editor`** is called for every event of the mode. It calls `begin_call` and `answer`.

**What the game says about the course.**

- `info` asks `EditorQuery::Info` (the course's counts and its sources, the stages it is made of) and tells
  `StageNames` which numbers the mod's stages have now, because the document names a mod's stages by their ids.
- `selection` asks what is picked (faces, places).
- `faces(numbers)` asks for the faces with these numbers, however many they are and wherever they lie, in one
  question (`EditorQuery::FacesByNumber`; one more for each of the game's longest lists), and answers them in the
  order asked.
- `corners_of(face)` is a drawn face's corner points in the engine's order (a triangle has three); a marker face
  has none.
- `faces_at(places)` asks for the faces with a corner at any of the places, each once, in one question
  (`EditorQuery::FacesNearPlaces`).
- `corners_at_places(places, points)` gives each place with the corners of the faces that have one there, in two
  questions for all of them (the faces, then the points of their corners): a face whose corners were brought
  together has two or more there.
- `one_of_each_face` keeps one corner of each face of a place's corners: what a merge joins.
- `Points` is the points of the course the command has asked for. `Points::get` finds one; `fetch` asks for the
  points `numbers` name that are not known yet, in one question (`EditorQuery::PointsByNumber`).

**How a face is named in the document.** An entry names its faces. A face of one of the stages is named by its
stage and its number in that stage's file; a face the builder made is named by where its centre is, to the
hundredth of a metre, and its picture.

- `centre_from(corners)` is a face's centre in metres, rounded to hundredths (how the builder finds a face it
  made again); `centre_of` does it from the points the command asked for.
- `name_at(face, sources, corners)` makes the name (a `FaceRef`) by that rule. `stage_of` says which stage a face
  is of, if it is one of a stage's own. `name_of` names a face as the course is now; `name_of_known` does not ask
  for the corners of a stage's face, whose name has none.
- `course_places(sources)` lists the stages of the course in the order driven, with their way.
- `join_of(names)` says under which join an entry about the named faces is filed: the join after the first
  stage face named (the one before it for the last stage; the course's first join when no face is a stage's). A
  course that takes each stage once and goes one way names it by its first stage alone; any other names both
  stages and the ends it joins.
- `entry_op(entry, names)` wraps an `Entry` with its join, encodes it (`doc_entries::encode`) and answers an
  `Op::Add`.

**The commands.** The mode has no tools, commands, menus or panel buttons of its own: the editor's own keys and
panels do the work, and the program is told the edit (`translate`) and turns it into entries.

- `picked_faces` reads the picked faces (at most `MOST_FACES`; none or a marker is refused with a reason) with
  their records and names. `named_faces` and `named_records` do it for faces given by number (at most
  `MOST_TRANSLATED`).
- `translate(call)` is the handler of the editor's `Translate` event. The call says which edit the editor made;
  `translate` turns it into ops by a `match`: a texture, a picture laid another way, a texture added to the
  course's table, switch bits, the picture over, its opacity and fade, hide, merge, merge in pairs, collapse,
  move, laid faces, objects put, away and moved, a sculpt stroke, and the corners' light. An edit it has no entry
  for answers a refused status line. An error in a command is shown the same way, so the player reads the reason.
- `placed` makes the entries for faces given a texture with its picture laid another way, one entry for each
  dozen faces with the same corner orders, all one step.
- `texture_add` adds a texture of the game's table to the course's.
- `faces_entries(numbers, make, label)` is what the plain face edits use: the entries `make` gives for the
  faces, a dozen to an entry, as one step.
- `object_name`, `object_name_at` and `object_entry` name an object by where it stands and make the entry of an
  object put on the course. `looks(faces)` makes the *Look of faces* entries of the Face tool's light shafts (the faces
  of one look together, one step). `put_object`, `objects_away`, `objects_moved` and `objects_posed` answer the entries for
  an object put, taken away, moved or turned, and leant or sized (an *An object's stance* entry each).
- `sculpted(moves)` makes the entries of the ground a Sculpt stroke moved: the places and how far, as many in
  each entry as its text holds, one step.
- `laid` makes the entries for what a tool made: faces laid (each with its record and corners), objects put,
  faces taken away and switches changed on the faces beside them.
- `hide(numbers)` leaves the faces out of the build.
- `picked_places` reads every picked place with the corners of the faces that have one there (at most
  `MOST_PLACES`).
- `merge_at(token)` turns the number of the command (0 first, 1 last, 2 middle) into the place the corners meet
  at (`MergeAt`).
- `Merged` is what merging made: entries, or "places of one face only", or "already at one place".
- `geometry_of` keeps the faces' corners as they are while the entries apply one after the other, because an
  entry moves corners and a later entry names its faces as they will then be.
- `merge_entries` makes the merge entries of the places, using `merge_places` from `merge.rs` to group the
  corners; `merged_units` is where the builder brings corners that are merged as the place says. A corner of a
  face the builder made is written with its place (`... corner 2 at x y z`, to the millimetre): faces lying on one
  another share a name, and the place tells the builder which of them the entry means.
- `merge(token)` merges the picked places; `merge_pairs(token)` merges the picked places in pairs along two
  rows; `collapse(token, numbers)` collapses a strip of faces along its shorter edges; `merge_rungs` merges each
  pair of places, first leaving out of the build the faces that have no area after it, all one step.
- `move_places(units)` moves the picked places' corners, or with no place picked the corners of the picked faces.
  `places_of_picked_faces` finds the places of the picked faces' corners and `faces_round` finds the faces round
  them in one question.
- `light_places(light)` sets or steps the light at the picked places' corners. `light_corners(lights, numbers)`
  gives the corners of the faces the light each has in `lights`, a taken look's.
- `Opacity` is what the picture over the faces' own is given at the picked corners (one value, or a fade from
  clear at the first place to full at the last); `opacity_places` makes the entries.

**The panel.** `panel` answers the page of the Item panel: the document's name, how many entries it has and a
text that says which keys do the work.

**The overlay** marks in the world the faces the entries name: a line, a diamond and a word over each.

- `names_of(entry)` lists the faces an entry changes, each with the word and the colour of its mark.
- `Read` is what the overlay keeps of an entry: its marks and the records that draw them (`Drawn`).
  `Read::is_stale` says whether the records are to be made again. `read_of(kind, payload, reads)` finds the kept
  `Read` of an entry or reads it now, if the call has not read `MOST_NEW_READS` yet.
- `to_ask(name)` gives the stage and number of a face whose place is to be asked of the game. `find_centres`
  asks for the centres of such faces and keeps what it finds. `place_of(name)` gives a mark's place in metres
  when it is known.
- `marks_block(marks)` writes the records of the marks as `Overlay3Cmd::Line`, `Marker` and `Label`.
- `drawing` is the reply of an overlay call. It reads the newest `MOST_ENTRIES_MARKED` entries of the document,
  reads or finds what is not yet known within the limits above, and appends the kept records of each entry. A
  note says how many entries were not marked yet; the next change of the document marks more.

**The second overlay**, *Changes not built yet* (`editor_mode::WAITING_OVERLAY`), draws the entries the course is
built from that wait for its build. `waiting_drawing` reads the document in runs of `ENTRIES_A_QUESTION` and keeps the
records the game marks `waiting`, the newest first; `route_at` asks for the route as a frame (with the checkpoints'
heights) once a course revision; for each of the newest `MOST_PREVIEWED` it draws, at every place of its join
(`build_preview::join_places_of`), the shapes `build_preview::preview` gives (road edge `ROAD_EDGE` where the entry
names no distance), coloured by `preview_colour`, with a word.

**The mode's own commands.** `command(id)` runs one of the commands `rc2k_joined::editor_mode::COMMANDS` lists (a
key, the menu, or its button of the panel: `panel_event(token)`, a button's token being its command's place in that
list). `foot_to_ground` takes the two lowest corners of the picked face down to the ground under them
(`rc2k_joined::ground_under`, among the faces `FacesNear` finds that have no corner at the foot), as corner entries
for every corner at those places (`corner_entries`, which `move_places` uses too). `join_picked_ends` pairs the
nearest ends of the two picked upright quads (`join_edit::join_ends`) and merges each pair at the middle
(`merge_rungs`). `entry_here(kind)` makes a barrier run, tree wall, ground or light entry for the stretch of road
about the picked face or the camera (`place_here`): `route_frame` asks the game for the route (`EditorQuery::Route`,
in runs) and for the checkpoints' marker faces, whose sources say which stage each is of
(`join_frame::spans_of_checkpoints`), and `Place::stretch` gives the stage's end, the side and the metres.

**The events.** `opened(open)` keeps the target and answers a status line that names the keys: Ctrl+J merges
places, Del deletes faces, Ctrl+G takes a foot to the ground, Ctrl+U joins ends. `answer(input)` reads the event and
answers: `Open` runs `opened`; `Command` runs `command` and `PanelEvent` `panel_event`; `MenuPick` answers a refused
status line, since the mode asks for no menu; `Tool`
answers nothing; `Translate` runs `translate`; `Panel` answers `panel`; `Overlay` answers `drawing`. The last line
of the file connects `init` to the game: `rc2k_program::interface_program!(init);`.

### `route.rs`

The route bar replaces the game's progress bar. It uses only what any course gives a HUD call
(`rc2k_program::course`): the course's timed places (start, split and finish lines, with how far along each
lies) and each car's way along it.

The main bar is a window of 21.6 km of the course (`WINDOW_METRES`) with the car a third of the way in
(`CAR_SHARE`), drawn as the game draws its stage bar: a frame, parts with their borders, colours by how the car
did at the place that ends each, a line between parts. A stage's start is marked by two white lines and its
finish by a chequer; a road (a finish line to the next start line) is striped. A thin bar under it shows the
whole course. A call may cost `MAX_RECTS` rectangles of the view's 512 vertices, and `MARK_RECTS` of them are kept
for the car's mark on the thin bar, which is always drawn. What does not fit is simplified before it is left
out: the road stripes go first, then the thin bar's edges between parts, then the thin bar's narrowest parts are
merged into their neighbours (the bar has `THIN_BUDGET` rectangles however many parts the course has), and last
the band's rightmost stretches are cut.

The bar is drawn again whenever a car's way along the course changes, so its calls must stay well within a HUD
call's instructions on the longest course (see "How instructions are counted" in the wiki's Program interface
page): what follows from the places alone is worked out once and kept until the course changes, the frame and
the thin bar are written once and put into each drawing as written, a call looks only at the places in the
window, and the rectangles are written straight into the drawing's block. The test `connected_route_bar`
(`tools/programs/connected_goldens/`) measures the calls on the longest courses and fails one past half a HUD
call's instructions.

- `Span` is where the bar's parts lie across the strip. `Span::of` takes the game's bar of the view, `right` its
  right end and `pixel` a place across it (`round` rounds as `f64::round` does, in fewer instructions).
- `alpha` and `alpha_of` give a colour an alpha.
- `Route` is the course's timed places, the course's parts (`Part`, a stage or a road), the parts the thin bar
  draws (`drawn`: the parts, or those merged by `merged`, and whether they have edges) and how many rectangles
  the thin bar has. `Route::of` makes it from the course and answers none for a course with fewer than two places
  or places out of order; `fit` places the parts across a bar's width and `shape_thin` chooses what the thin bar
  draws there, within its budget. `length` is the course's length,
  `road_after(i)` says whether the stretch after place `i` is a road, and `window(at)` is the window with the car
  a third in, held inside the course.
- `Kept` (in the thread-local `KEPT`) is what a call keeps for the next: the route, the frame (a `Piece`) and the
  thin bar (a `ThinBar`). A `Piece` is rectangles written once, of which a drawing takes as many as it has room
  for. A `ThinBar` writes its parts only as far as the drawings have needed them, and writes a part's fill again
  in its place when the car passes the part's end.
- `Canvas` writes rectangles into a block (or only counts them), with the rectangles the drawing has cost and
  the most it may have (`limit`: `BODY_RECTS` until the marks, then `MAX_RECTS`): `Canvas::rect` adds one, `put`
  puts a piece in, and `room` and `full` say whether more fit.
- `kind(figures, i)` gives the colour of the stretch that ends at place `i + 1`, from the figures the car made
  there (the game's split colours).
- `frame` draws the strip's frame, with its end pieces and the black line under it reaching the screen's edges;
  `screen_edges` gives those edges.
- `line_mark` draws a start line's two white lines or a finish line's chequer.
- `main_band` draws the main bar's quads for the window (`stretch` one stretch between places) and answers the
  car's place across the bar.
- `thin_tab`, `thin_part` and `thin_fill` draw the thin bar under the strip: its tab and borders, and a part for
  each stage and each road, driven ones coloured; `thin_marks` the window's two ends and the car's mark.
- `car_of` is the viewed car's course, or the first car's.
- `draw_route_bar` is the handler of the HUD piece. It answers a `DrawCmd::Meta` that keeps the drawing until the
  course input changes, anchors at the top centre, puts in the frame, draws the band (without the stripes when,
  counted first, they do not fit), puts in the thin bar, draws its marks and a triangle over the band at the
  car's place. A course with no usable places answers only the first command.
- `debug_section` is the handler of the debug window's section "Stages and joins": a button and a mark for the
  start of each stage and for the middle of each join (a finish line and the start line after it); the button
  puts the car there.

### `merge.rs`, `cheap_hash.rs`

- `merge::merge_places(places)` takes the corners of each chosen place (each a face and the corner's number in it)
  and returns the groups of corners to merge: each group has corners of different faces, at most one from each
  place, in the places' order; a group of one corner is never made, so places of one face only give none; and a
  group is made once. `CornerAt` is a corner's face and number. Tests cover pairs, single corners, twelve places,
  repeated groups and places with nothing to meet.
- `cheap_hash::Cheap` is a hasher (FNV-1a, the 64-bit form) and `CheapMap` a `HashMap` that uses it. The overlay's
  tables are asked for every entry of every drawing, and the standard hash costs the program many instructions
  per key; the keys are the program's own, so nothing needs the standard hash's guard against colliding keys.

The tests of `merge` and `cheap_hash` run on your machine: `cargo test -p connected_editor --target
<your machine's target>` in `tools/programs` (`rustc -vV` prints the target as `host`).

## Building this sample

`tools/programs/build_mods.sh` builds both programs of the mod with the other samples and copies them to
`mods/connected/programs/`.

## Make your own

Start with [markers](../markers/README.md) for a mode of the stage editor and with
[connected_builder](../connected_builder/README.md) for the course builder; the steps to start a mod of your own
are under "Make your own" there.

## Wiki

- [Connected rally, internals](../../../wiki/contributing/Connected-rally-internals.md): the builder
- [The join editor](../../../wiki/modding/Connected-join-editor.md): the editor mode and its documents
- [Editor modes](../../../wiki/modding/Program-editor-modes.md)
- [Interface programs](../../../wiki/modding/Program-interface.md): pages, HUD pieces and the draw commands
- [Mod programs](../../../wiki/modding/Mod-programs.md), [The API](../../../wiki/modding/Program-API.md)
