# Stage editor: the windows and the keys

*Category: [Modding](Modding)*

The editor's windows (the Item panel, the shelf, the status bar, workspaces, the outliner, the Rallies window, the next-step strip and the test drive) and the Blender-style keys. Part of the manual of the [stage editor](Stage-editor).

## The windows

The editor lays its windows out as Blender does, inside the game's window (800 by 600 as well as wide ones): the tool
shelf on the left, the Item panel on the right, the status bar along the bottom and the view between them.

### The item panel

The Item panel is on the right (N shows and hides it). **Its top is the same rows in the same places whatever is
chosen**, so no button slips from under the mouse as the choice changes. The top does not scroll.

| Row | What it shows |
| --- | --- |
| 1. The build status | One line, empty while nothing is being built (the table below). |
| 2. What is chosen | "Face 1599", "3 faces selected", "Corner: point 12", "Road line 1: point 2 of 3", "Wall line 1: no point chosen". |
| 3. What is open | "Stage 73", a stage of a mod with the mod and the stage it looks like, or the drive of a mod's mode, with an "unsaved *" mark. Hovering it tells what has been edited so far: faces deleted, points moved, faces and points added, looks and lights changed, and the open mode's entries. |
| 4. The action row of the tool that is up | Always there, greyed while there is nothing to act on, so what ends the task is in reach however far the body is scrolled. Move: "Delete" (also in a mod's mode; "Put back" when the picked faces are all away) and "Hide". New face: "Make the face (Enter)", "Last corner back" and "Clear". Lines: "Apply (Enter)" and "Delete the line". New object: the Objects window. Sculpt: the kind of stroke. |
| 5. The tool's own row | Lines: **New line: Road, Wall, Poles, Stream**. Move: **Pick: Faces, Corners** (Tab switches). The other tools and a mode's tools: the tool's short hint (the rest in its hover). |

A text too long for the panel is cut with dots, and its whole is in the hover.

**The build status line**

| It says | Colour | When |
| --- | --- | --- |
| "Up to date: applied" | green | the line is built as it stands |
| "Changed, not applied" | amber | the line changed since its Apply. With the preview on: "Changed, not applied: the preview shows it" or "... the preview follows" |
| "Building the preview: 42%" | blue | the preview is being made |
| "Applying: 42%", then "Applying: laying the stage on the new roads", "Applying: writing the new stage", "Applying: the other lines built again, 2 of 5" | blue | an Apply runs |
| "Cannot be built: ...", "Preview cannot be made: ..." | red | the reason the line or its preview cannot be made |
| "Not applied: ..." | red | an Apply the builder refused after it started. It stays until the line changes or another Apply starts |
| "Click the ground for the next point" | plain | a line just begun, with fewer points than its kind is built from (two for every kind): not a fault |

A course a mod's program builds (the join editor's) says "Up to date: built", "Building the course again: 42%", "3
changes are not built yet: the course shown is the one built before", "To be built again: the course shown is the one
built before" or "Not built: ..." the same way. A **Show the problem** button comes beside the line when the refusal
has a place.

**Under the top rows** comes one of two things:

- **With a line being edited: tabs**, each scrolling on its own.

  | Line | Tabs |
  | --- | --- |
  | Road | **Point** (the chosen points: bend radius, square corner, split, height, reach, a side road, the Junctions row, the buttons that start a section or make a ford, the Point box button), **Section** (only where a section starts at the chosen point), **Line** (the tool's options, the road's looks and widths), **Ford** (only where a ford is) |
  | Wall | Point, **Look** (the presets), **Wall** (the settings by hand), **Along the road** |
  | Poles | Point, **Poles**, Along the road |
  | Stream | Point, **Stream** (its widths, depth, bank, sink and pictures) |

  The tab chosen is kept for the kind of line. A tab the chosen point does not have is left for the first one, and
  comes back when the point has it again.

- **Without a line, or with another tool: the body**, which scrolls as one (the texture grid is the Textures window's),
  in a fixed order:

  1. **The tool's options** ("Tool: Lines", "Tool: Move" ...).
  2. **Item** (the Move, New face and New object tools): the selection's coordinates, typed in place. For one corner
     its x, y (up) and z; for several corners their centre (a change moves them all by it). Several selected faces have
     no one position, so the section only says how many they are. A value is taken when the field is left (Enter, Tab
     or a click elsewhere) and is one step of undo.
  3. The properties of a picked object's kind ([New objects](Stage-editor-objects-and-pictures#new-objects)).
  4. **Face**: what the picked face is, and its switches, each with a tooltip saying what it does:

     | Switch | Does |
     | --- | --- |
     | solid wall | an invisible wall at the face's edges |
     | the car does not drive on it | the car falls through it to the ground under it |
     | wet surface | the wheels have the grip of wet ground whatever the texture; the face's looks do not change |

  5. **Picture** ([Pictures](Stage-editor-objects-and-pictures)).
  6. **Light** ([The light of corners](Stage-editor#the-light-of-corners)).
  7. A mod's own sections.
  8. **Textures**: the picked face's pictures and the button that opens the
     [texture browser](Stage-editor-objects-and-pictures#the-texture-browser), which has a window of its own.
  9. On a stage of a mod, the new stage form.

**What comes and goes is at the panel's foot**, under the body, so nothing above it moves when it appears: the junction
offer of a road just begun, the chosen line's attachments ("Attached to ...", "Let go") and joins, the warnings of the
last build (each with Show it), and the note that the scene shows the edits a moment later. A foot longer than two
fifths of the panel scrolls in its place.

**With several faces selected** the panel says how many, and what is changed there changes all of them as one step of
undo:

- deleting them or putting them back (all away: put back; else the ones still there are deleted);
- a switch (one the faces differ in is marked "mixed", and a click sets it on all of them);
- a texture clicked in the browser.

The faces' places are not typed.

### The shelf, the status bar and the rest

**The tool shelf** is on the left (T shows and hides it; its window's title is "Tools"). It is a short bar that never
scrolls, and groups that fold.

- **The bar**: the tools as buttons (Move, Face, Object, Lines, Sculpt, keys 1 to 5 in their tooltips; the one that is
  up is lit), then **Save** (marked "*" while there are unsaved edits), **Undo** and **Redo**, then **Help** and
  **Close**.
- **The groups**, each opened and folded with its header, in this order:

  | Group | Holds |
  | --- | --- |
  | **Stage and mod** | Sections, Stage details, Pace notes, the Textures, Objects and Outliner windows, Rallies, the **Mod** box (the mod the edits are saved into), **New mod...** and New stage. The stage's own menu, so it comes first. |
  | **Mod modes** | The modes the mods offer, and the open one's tools and commands. Only when there are any. |
  | **Workspaces** | [Workspaces](#workspaces). |
  | **Edit** | Show hidden, Merge corners, Merge in pairs, Collapse the faces, Copy picture, Extrude an edge, Duplicate faces, Split faces off, Knife. Deleting and hiding faces are in the Item panel's action row. |
  | **View** | Deleted faces and the button to their list, Wireframe, Gaps, Overlaps, Work light and its slider, Road network, a mode's overlays. |
  | **Camera** | Behind the car, Place the car, the whole stage, the map window, the views along an axis. Its **Camera numbers** fold, closed at first, holds the camera's speed and place (below). |
  | **Reference pictures** | Closed at first ([Reference pictures](Stage-editor#reference-pictures)). |
  | **Interface** | Closed at first: the size and the **Reset the windows** button ([Size of the interface](#size-of-the-interface-and-compact-mode), [Where the windows stand](#where-the-windows-stand)). |

  A button whose label and key do not fit the shelf's width shows the key in its tooltip instead, so no label is cut.

- **Camera numbers.** The fold shows the camera's place and the way it looks, live as the camera flies ("View (x y z
  yaw pitch)": metres, then yaw and pitch in degrees, yaw 0 looking along +z). **Copy view** puts those five numbers on
  the clipboard. **Go to view** puts the camera at the view typed or pasted in the field above it (the clipboard's,
  when the field is empty), so a view someone shares can be reproduced exactly.
  `tools/remote.py editorcam "x y z yaw pitch"` does the same from a test.

**Undo and redo** (Ctrl+Z, Ctrl+Y, the shelf's buttons, the Sections window's buttons) keep one timeline. The stage's
edits, the Sections window's changes, an object kind's properties, an open mod mode's document and the road line's
Apply are taken back one step at a time in the reverse of the order they were made, and done again in that order,
whatever window has the focus. The status line says what was undone ("undone: ..." / "done again: ...").

**The status bar** is along the bottom.

- Its first line is the last thing said, a refusal in red, with "unsaved *" at its right while edits are not saved. A
  step's own words stay: the scene being made again after it does not replace them. A line too long for the bar is cut
  with dots: hover it for the whole text.
- A click on it opens the **Messages window**: the last 60 things said, newest first, each with its time of day
  (refusals in red). When the refusal shown names a place, a click shows the problem and a right click opens the
  Messages window.
- A refusal is also shown for four seconds in a box beside the mouse. When it is about a line (an Apply that is
  refused) the line's points are ringed in red in the view.
- Sizes of files saved go to the log, not the line.
- Under it are the keys of the tool that is up, on one line. At the right of that line, in every tool, is the **place
  under the mouse**: its x and z and its **height** in metres (the surface the mouse is over, not a panel). In the
  Lines tool with one point of the road line chosen it adds that point's height (marked "fixed" when it is typed), the
  road's width there, how far along the road it is and its sidewalks.

**The mode at the top right of the view**: "Picking: faces (Tab for corners)".

**A mod's modes work only on that mod's courses.** The shelf's "Mod modes" lists every mode the mods in force have. A
mode (the connected rally's join editor) can be opened on a course its mod's program built, or on a stage of its own
mod; on any other stage it is greyed out and says so on hover. The help's mode topics list the modes of the course
only.

**What cannot work here is greyed out, with the reason on hover**, not refused after the click:

- the Sections and Stage details buttons of a course a mod's program builds (its looks and page are those of the stages
  it joins);
- the Lines tool's "the road" on a stage not made with New stage (or one that has its road line already);
- the Sculpt tool in a mode that does not take the editor's moves;
- Save while a mode's document cannot be written;
- the mode switches that are blocked by an open mode's unsaved entries;
- "Add it as a texture" with no texture chosen or on a stage of the game;
- "Create the stage in the mod" with no name;
- in the Sections window: a mod kept in an archive, a mod's sections while changes are unsaved, and the buttons that
  start a new mod with no (or a taken) name.

The refusals stay for the keys that do the same.

**The help window** (F1, or the shelf's Help button) opens on the topic of the tool that is up. Its topics are a list:
the steps of "How to", the tools (New objects, Lines, walls and presets, roads and junctions), the keys and the gamepad,
and a topic for each mod mode with its tools and commands. Each is in short points, the keys in a table of key and
what it does.

- **Searching the help.** The field at the top of the window (Ctrl+F while the help is open takes the keyboard to it)
  filters as you type. The list of topics keeps those whose name or text has every word typed. Capitals and accents do
  not count: "extrude", "Extrude" and "EXTRUDE" are the same.
- The right half lists the matching paragraphs of each topic, with the words marked. Above them are the commands of the
  command palette whose name, key or short help has the words: "extrude" finds "Extrude an edge (Ctrl+E)", "shift k"
  finds the knife.
- Click a result, or choose one with the Up and Down keys and press Enter: the topic opens scrolled to that paragraph
  (or to that command's row in the Commands topic) with the words still marked.
- **Clear** (beside the field) puts the search and the marks away.
- Every command of the palette is written up in some topic, with its key (a test keeps it so).

**The windows keep to the size of the game's window.** They start inside it, and a window dragged past an edge stops at
the edge. When the game's window was made smaller since, a window found outside it is brought inside, and one larger
than it is cut to it. Drag a window by its title to move it, and its edge to size it: the places are remembered
([Where the windows stand](#where-the-windows-stand)). The shelf, the Item panel and the help have a close button each,
and T, N and F1 bring them back.

The steps of a first stage, from opening the editor to racing the stage, are in
[How to](Stage-editor#how-to).

### The Repair window

A mod the game refuses has no race. When what is wrong is in a stage of the mod, the stage can be opened in the editor
to put it right: from the mod's row on the mods page (its page lists up to five such stages under its switch), or from
the editor's list of stages (the "repair" rows). Opening it changes no file.

The **Repair** window then stays open. It lists each thing that is wrong, in the refusal's own words, with what to do
about it and a button that does it or goes there:

| What is wrong | The window offers |
| --- | --- |
| the stage's name | **Open Stage details**: type a name, then "Save the details" |
| the stage's details (texts, numbers, times) | **Open Stage details**: correct it, then "Save the details" |
| faces with a texture that is not there | **Pick the faces and go there**: give them another texture and save |
| a timed place (split) of the route | **Go there** and **Take the split off** (it becomes an ordinary checkpoint; **Put the split back** undoes it), then save; or lay the main road again |
| a picture of the stage's own that is missing | a field for a PNG or PCX file (or a path in the mod's folder) and **Put the picture back** |
| the sections | **Open Sections**: correct them and save. When the file cannot be read at all: correct the line in a text editor, or **Start again without the sections...** |
| the pace notes, when the file cannot be read | correct the line in a text editor, or **Start again without the pace notes...** |
| a rally of the mod | **Open Rallies**: take the stage out of the rally or put another in its place, and save the rally |
| something in another stage | the stage's name: close this one and open that one |
| anything else | nothing: it is put right in the mod's folder, and the file is left as it is |

- "Start again without ..." asks first (**Delete them at the next save**): the next save deletes the file, so copy it
  before if you want to keep it.
- After every save the mod is read again ("Reading the mod again..."), and the list is of the files as they are on the
  disk.
- When nothing is left the window says "Nothing is wrong any more.": the game takes the mod when the editor closes. If
  the mod is switched off, switch it on in the mods page.

### Size of the interface and compact mode

The shelf's **Interface** group (folded at first) sets how large the editor's text and windows are. The windows are laid out in
multiples of the text's height, so they grow with it.

- **Size** is a slider from 0.5x to 4x (moved in steps of 0.05; it takes effect when the slider is let go, so the windows do not
  change under the mouse). **Ctrl+plus**, **Ctrl+minus** (the number row's or the keypad's) change it by 0.1, **Ctrl+0** gives 1x back.
- **Follow the window's height** (on at first): the text's size is the window's height over 720 pixels (never under 0.7), as the
  game's menus do, and Size multiplies it. A 2560 by 1440 window shows text twice as large as a 1280 by 720 one does, so on a very
  wide window (5120 by 1440) the panels are wide at 1x; lower Size to give the view more room, or switch Follow off to have Size
  alone decide, 1x being 13 pixels. The text is drawn again at its new size from its outlines, not stretched.
- **Compact** tightens the space between the controls and the windows' padding, and shows each grey help note as a "(?)" mark whose
  hover has the note and its explanation, so a panel shows more at once.

The settings are the editor's own and are kept in `var/rc2k_editor_ui.toml`:

| Key | What it is | Without it |
| --- | --- | --- |
| `format` | 1 | refused |
| `scale` | Size, 0.5 to 4 | 1 |
| `follow_height` | Follow the window's height | true |
| `compact` | Compact | false |
| `tour_seen` | the [tour](#the-first-run-tour) is not shown again | false |
| `inset`, `inset_corner`, `inset_share` | the [second view](Stage-editor#the-second-view): shown, its corner, its width as a share of the free part of the view (0.15 to 0.6) | not shown, top-right, 0.3 |
| `point_box_open` | whether the [box at the chosen road point](Stage-editor-roads#the-box-at-the-chosen-point) is open | false |
| `knife_exact_look` | the [knife](Stage-editor#cutting-faces-the-knife)'s "exact look" tick | false |
| `windows_open` | the editor's windows that are open, and the [next-step strip](#the-next-step-strip)'s `steps_hidden` and `steps_folded` | a first run's windows |
| `shelf_open` | the shelf's groups that are unfolded | a first run's groups |
| `bands_open` | the bands of looks of the Item panel and the point box that are unfolded | none |
| `last_stage_mod` | the mod the new-stage form last put a stage into (a mod id) | none |
| `favourites` | the [command palette](#the-command-palette-and-the-right-click-menu)'s favourites, 64 at most | a first run's five |
| `[[window_place]]` | a window's place and size ([Where the windows stand](#where-the-windows-stand)) | its first place |

<!-- example: editor_ui -->
```toml
format = 1
scale = 1.0
follow_height = true
compact = false
tour_seen = false
inset = true
inset_corner = "top-right"   # top-left, top-right, bottom-left or bottom-right
inset_share = 0.3            # the picture's width as a share of the free part of the view, 0.15 to 0.6
point_box_open = false       # the box at the chosen road point: false is a small tab, true the open box
windows_open = ["item", "browser", "shelf"]   # the windows left open: item, browser, shelf, help, outliner, sections, details, messages, paint, junctions, rallies, objects, pacenotes
shelf_open = ["Mod modes", "Workspaces", "Edit", "View", "Camera", "Stage and mod"]   # the shelf's groups left unfolded (also "Camera numbers", "Reference pictures", "Interface")
bands_open = ["line Road", "line Verge", "section Road", "box Picture turn"]   # the bands of looks left unfolded: "line" or "section" then Road, Verge, Sidewalk or Ground, "section Road run" and "box Picture turn"
last_stage_mod = "my-mod"    # the mod the new-stage form opens on (a mod id)
```

A file that cannot be read is refused with its reason on the Interface group; the first settings stand and the file is
not written over. It is refused for: more than 8192 bytes, another `format`, a key the editor does not know, a `scale`
outside 0.5 to 4, an `inset_share` outside 0.15 to 0.6, an `inset_corner` that is not one of the four, a
`last_stage_mod` that is not a mod id, and a name the editor does not know in `windows_open`, `shelf_open` or
`bands_open`.

The editor remembers which of its windows are open and which of the shelf's groups are unfolded: they come back as they
were left, each change being written at once (the second view and the overview map keep theirs the same way). A
workspace put on still sets the windows it names. A file without these keys has the windows of a first run: the Item
panel and the tool shelf open, the texture browser closed (K or its button opens it, in its usual place).

The other windows of the debug UI keep their own size while the editor is closed.

### Where the windows stand

The panels are opaque. At a first run (and after **Reset the windows**) no window covers another:

| Window | Its first place |
| --- | --- |
| The tool shelf | at the left |
| The Item panel | at the right |
| Textures | closed; K or its button opens it, docked under the view between the two panels. The Objects window docks there too |
| The Outliner | at the top left of the view, right of the shelf |
| Sections, Rallies, Pace notes | centred in the view between the panels |
| Stage details | between the panels as they stand, from under the steps strip down to the status bar, beside the Outliner's column when the view is wide enough for both |

Each window that opens in the middle is a title bar lower and to the right of the one before, so that none hides
another's title. The Junctions palette is not a window: it is a fold-out row of the Item panel's Point tab (the command
"Junctions row" folds and opens it).

**Reset the windows** (the Interface group's button, or the command palette, Ctrl+Space) puts every window back at its
first place and size, and forgets every remembered place.

**The places are remembered.** A window opens at its first place until you move or resize it. From then on it comes
back where you left it, in this session and after a restart.

- They are kept in `var/rc2k_editor_ui.toml` as `[[window_place]]` entries, written when you let go of the window:
  `window`, `x`, `y`, `width`, `height` in pixels, and `display_width` and `display_height` (both or neither), the
  display the place was left on.
- The `window` names: `shelf`, `item`, `browser`, `objects`, `help`, `sections`, `details`, `outliner`, `rallies`,
  `map`, `messages`, `pacenotes`, `repair`.
- Refused with its reason: an unknown window name, a repeated one, a side under 40 pixels, a figure over 20000.
- When the display is smaller than it was, a remembered window is brought back inside it (and cut to it if larger), so
  it never opens off the screen.
- **The side panels** (the shelf and the Item panel) keep their width as a **share of the display**, at most a third of
  it each (also when you widen one), and their distance from the side they are nearer to as a share too. A layout made
  on a 5120 pixel display opens on a 1920 one with the panels as wide in proportion and at the same sides, the view
  between them. An entry without `display_width` and `display_height` keeps its width, held to the third.

### Workspaces

A workspace is a named layout of the editor that one key puts on: the tool that is up, the view the camera looks along
(perspective, or orthographic along an axis), the overlays (wireframe, gaps, overlaps), which of the Item panel, the tool shelf
and the texture browser are shown, and whether the reference picture of that view is shown. What a workspace does not say is left
as it is. Three come with the editor, on the keys **F5**, **F6** and **F7**:

| Workspace | Puts on |
| --- | --- |
| Dress (F5) | Move tool, perspective, the Item panel and the textures strip, the shelf away, no overlays |
| Road (F6) | Lines tool, the Top view, the Item panel and the shelf, no texture strip, the Top view's reference picture shown (when the stage has one), no overlays |
| Check (F7) | Move tool, the gaps and the overlaps drawn, the Item panel and the shelf, no texture strip |

The shelf's **Workspaces** group lists them as buttons (the one the editor is laid out as is lit; hovering says what each puts on).
**Save layout** keeps the editor as it is now under the name typed above it, with a key (F5 to F8, or none) chosen beside it: a name
that is in use is saved over ("Save over it"), a name of a built-in one stands in its place, and a key another layout has is taken from it.
The **x** beside a saved layout deletes it (for a built-in's name, that gives the built-in back). The Sculpt tool is left out
where the editor would grey its button (a course a mod's program builds), and the line after a workspace says so. F5 to F8 do not act
while a grab, a drag or a turn is in progress, and a mod's tool or command may not take them. Workspaces work in the join editor and
every other mode, as they only set what the editor itself keeps.

The saved ones are in `var/rc2k_editor_workspaces.toml`, a versioned file that is also written by hand:

<!-- example: workspaces -->
```toml
format = 1

[[workspace]]
name = "Walls"
key = 8                # F5 to F8
tool = "lines"         # move, face, object, lines, sculpt
view = "perspective"   # perspective, front, back, right, left, top, bottom
gaps = true            # wireframe, gaps, overlaps: the overlays
item = true            # item, shelf, browser: the windows
browser = false
reference = false      # the reference picture of the view
```

Every field but `name` may be left out. A file with an unknown field or value, a name used twice (case does not tell names apart),
a name that is blank, has a space at either end, a control character or more than 24 characters, a key that is not 5 to 8 or given to two layouts, more than 32 layouts, a file over 64 KB, or another `format` is refused with the line and the reason:
the saved layouts are then none, the built-in three work, and the file is not written over until it is fixed or deleted.

### The first-run tour

The first time an editor opens, three short notes appear one at a time, each beside the control it is about with a
line to it:

1. **Fly**: the camera's keys.
2. **Pick**: click a face; the Item panel says what it is.
3. **Save**: the shelf's Save button, which puts the edits into the mod named in the shelf's Stage and mod group.

| Button | Does |
| --- | --- |
| **Next** (the last note's is **Done**) | goes on |
| the note's **x** | closes the note and the tour for now: it comes back the next time the program opens an editor |
| **Don't show again** (and Done, at the end) | keeps `tour_seen = true` in the interface settings, so the tour does not come again |
| **Show the tour again**, at the foot of the help window's list of topics (F1) | brings it back from its first note |

- The tour comes once while the program runs, whichever stage is opened next. On a new stage it comes once the New
  stage form is done.
- A mod's mode (the connected rally's joins) has the same tour, since the notes are about the editor's own controls.
- A copy of the game used by scripts that click in the editor should have `tour_seen = true` in that file, or the first
  note is in the way.

### The outliner

**F4**, or the shelf's **Outliner** button, opens one window (its title is "Outline") that lists everything you have
made, in groups, each with its count in its header:

| Group | What is in it | Click | Eye |
| --- | --- | --- | --- |
| Lines | the road, wall and pole lines, with their points and the faces each made, and "not applied" for one not yet applied | chooses the line (the Lines tool comes up) and takes the camera to it | hides the faces it made |
| Objects | the objects you put (not those a line made) | picks it and takes the camera to it (Ctrl adds it to the picks, or lets it go, and leaves the camera) | hides it |
| Sections | the stage's sections | opens the Sections window on it and takes the camera to its checkpoint | none |
| Reference pictures | one per side | goes to that side's orthographic view, at the picture | the picture's own "shown" tick |
| Deleted faces | the faces you deleted | picks the face (Put back, Del, brings it back) and takes the camera to it (Ctrl adds it to the picks, or lets it go, and leaves the camera) | hides its ghost |
| the mode's entries | in a mod's mode (the connected rally's joins, say), the document's entries, one group for each kind of entry that made them ("Merge corners", "Delete a face", ...) | chooses the entry (Ctrl adds) and takes the camera to its place when it names one (a place field, or a face named by its `centre x y z`) | none |

The **filter** box above the rows keeps the rows whose name has every word typed (case does not matter; a group's own name
keeps the group whole); the groups are then all unfolded and say "3 of 12". A group's header folds it, and the eye at the left of a header
hides or shows everything in the group at once. An eye shows a thing hidden by being struck out, and half open when only some of its
faces are hidden. Hiding is of the view only (it edits nothing, and is the same as H on the faces); **Alt+H** shows everything hidden.
An entry the build left out is red.

A document with hundreds of entries (the Wales joins have over 300) or a stage with thousands of faces deleted is as
quick as a short one. The Lines tool, the Entries section of a mode's Item panel and the tool shelf each have one button
("Deleted (n)" in the shelf's View group, always in its place and greyed while nothing is deleted, so the rows under it never move) that opens the outliner on its group. The chosen
entry's fields, Go to and Delete stay in the Entries section. F4 is a key the editor keeps: a mod's tool or command may not take it.

### Rallies

The **Rallies** window (the shelf's Stage and mod group, or the command palette's "Rallies window"; it has no key of its own)
makes the rallies of the mod named in the shelf's Mod box (a new rally starts with the stage being edited as its first stage, once the mod holds the stage, and with the name "*stage name* rally" in the name box, which is yours to type over: the id follows it until you type one), so a stage made here can be raced in a rally without writing
a file by hand. It lists the mod's `rallies/` files (a file the game cannot read is red, and a hover says why), makes a new
rally (a **name**, which the stage choice shows, and an **id**, which is the file's name and follows the name, cut at 24 characters, until it is typed; a typed id may be up to 48 characters),
and opens one. A new rally starts with the stage being edited in its first slot, and **Make and save the rally** does both steps at once when that stage is saved in the mod (without it, the button only makes the rally, and the problem is told). An open rally shows its stages (up to six) in order by their names, with one row more, "(add a stage)", while there is room: the game's stages as their menu names (`21 Port Soderick`),
a stage of the mod as `its folder name: its name` (`line-stage: Line Stage`) and a stage of another mod with that mod's id in front.

- **Fill a slot.** Click a slot, or the "(add a stage)" row (it turns blue), then **Add this stage** (the stage being edited; greyed until the stage is saved in
  the mod) or click a stage of the filtered list under it, which holds the game's 36 stages, the mod's own stages and the stages of the
  mods in force; the filter takes words in any case. The "(add a stage)" row is then ready for the next pick.
- **Reorder.** Drag a slot onto another to swap them, or use the slot's **up** and **down** buttons.
- **Direction.** Each slot has a **forward / reverse** button: the stage is driven that way in the simulation (a stage of a rally of one to six
  stages has its own direction, as `direction` in the [rally file](Mod-rallies-and-cars)).
- **Arcade level.** Four fields under the name set the rivals and the clock of the rally's arcade level: **Rivals** (3 to 89), the **pace of the first** and **of the last** computer driver on the grid (0.6 to 1.0, the last not above the first; the pair is set together), and **Clock**, the share of the game's clock the level gives (0.25 to 2). Blank is the game's level of the rally of the first stage and the game's clock; a value outside its limit is shown in red with the reason, and the rally cannot be saved until it is put right. They are the `[arcade]` table of the [rally file](Mod-rallies-and-cars#arcade-the-rivals-and-the-clock-of-the-arcade-level).
- **Remove** takes a stage out (the ones after it move up). **Delete the rally** asks first.
- **Save the rally** writes `rallies/<id>.toml` in the mod (made, with its manifest, when it is not there; a mod the editor did not make
  is asked about first, as the stage's Save does), whole or not at all. Before it, the text is read by the game's own rally reader, so
  the editor never writes a rally the game refuses (it has no count rule of its own: how few stages a rally may have is the game's reader's); the reader's reason is shown in red and the button greys out: a count the reader refuses
  (for example `a rally has 1 to 6 stages; this one has 0`), a name the menus cannot draw, a stage of the mod that is not saved in it yet, a stage of another mod that is not on.
  The game sees the file when the editor is closed.

A rally built by a course program or made of drives (the connected rally, say) is the mod author's: it is listed but not changed here.

### The next-step strip

On a stage of a mod a thin strip along the top of the view, between the shelf and the Item panel, lists the six jobs
that make a stage that can be raced. Each is a button that opens the right tool or window. A job that is done is green
and ticked `[x]`, and the next one that is not is blue. What counts is what is saved in the mod:

| Job | Its button | Done when |
| --- | --- | --- |
| **1 Road** | puts the Lines tool up | a main road is applied (built) |
| **2 Details** | opens Stage details | the stage's `stage.toml` sets a detail (a description with text, a length ...) |
| **3 Map** | opens Stage details (the map is its "Make the map" button) | the stage has its own `map.sq` |
| **4 Rally** | opens the Rallies window | a rally of the mod names the stage |
| **5 Mod on** | switches the mod on (when the editor is closed, as a mod the editor made is) | the mod is on |
| **6 Test drive** | the [test drive](#test-drive) | never ticked: it is done each time |

- **Fold** shortens the strip to a line saying the next step; **Hide** hides it. The shelf's Interface group has a
  **Next-step strip** tick and the command palette a "Next-step strip" command to bring it back.
- The strip's state is kept in `var/rc2k_editor_ui.toml` (`steps_hidden`, `steps_folded` in `windows_open`).
- It is laid anew each frame between the two panels where they stand, so a panel moved or widened never covers it.

### Test drive

**Test drive** (F9, the "6 Test drive" button of the strip, or the command palette):

1. saves the stage, when anything in it is unsaved (a stage with nothing unsaved is not written again);
2. closes the editor and races the stage as a time trial. The car starts from the checkpoint nearest where the camera
   looks when that is within 60 m of the road, else from the start line;
3. opens the editor again on the stage when Escape leaves the race (at once, without the quit question). A race left
   any other way (finished, retired, or ended by a refusal of the game's) comes back the same way.

- The editor comes back as it was: every undo and redo step, the road lines' Apply history, the unsaved marks, the
  picks, the tool, the windows and the view. The save before the race marks the steps saved, so undoing past it marks
  the stage unsaved again.
- The race is the game's own on the saved files (a mod the editor made is switched on for it). It makes no record.
- **Refused**, with the reason: a stage not made yet, a course a mod's program builds, and a mod that is switched off.
  The message names the way on: the strip's "5 Mod on" button for a stage of a mod, the options menu's mods page for a
  game stage's edits (the key 5 is the Sculpt tool's, not this step).

## The command palette and the right-click menu

Every action of the editor (a button of the shelf or the Item panel, a key) is one entry of a single table of
commands, with its label, its key and its group written once: the shelf's and the panels' buttons, the help's
Commands topic, the palette and the right-click menu all read that table, so a label or a key cannot differ between
them. Whether a command can be done now is decided by the rules that grey the buttons; a command that cannot be done
says why instead of failing after the click.

### The command palette

Ctrl+Space opens a box to type in, over the view (Ctrl+Space is not a key a [mod](Program-editor-modes) can take).

- **Type a few letters** of what you want ("mirr", "wall", "light"). Every command whose label has the letters is
  listed, best first: a word of the label beginning with them, then the inside of a word, then the letters in order
  with gaps. The group's name counts too, and every word typed must match. Commands that can be done come before equal
  ones that cannot.
- **Up and Down** choose (wrapping round), **Enter** does the chosen command, **Escape** closes the box.
- A command that cannot be done now is greyed with the reason in red. Enter on it puts the reason in the status line
  and leaves the palette open.
- The open [mod mode](Program-editor-modes)'s tools and commands are listed after the editor's own, in the group of the
  mode's name, with their keys and their own greying rule (the connected rally's join editor is one).
- Paint mode and the eyedropper are held keys, so the palette lists them (with the key) but cannot do them.

**Favourites.** Each line has a star at its right. A click on it (or Ctrl+F on the chosen line) makes the command a
favourite, and a click on a filled star takes it off. The favourites (a mode's commands too) are kept with the interface
settings (`favourites` in `var/rc2k_editor_ui.toml`, at most 64) and come first in the right-click menu. A first run
has Grab, Duplicate, Merge corners, Apply the line and Place the car.

### The right-click menu

A right click in the view that does not move the mouse opens a menu at the cursor for the selection.

- **Click or turn.** The right button held and moved is the camera's turn, so the two are told apart by the travel. A
  press that stays within 4 pixels of where it went down (at the usual 13-pixel text; the reach grows with the text
  size) is a click. One that goes farther is a turn for good, even if the mouse comes back.
- **With the Move tool** a right click on a face that is not selected picks it first (as Blender does). On a selected
  face or on nothing the selection stays.
- **It does not open** while a grab, a turn, a box, a drag or a stroke is on (the right button cancels those), nor over
  the editor's windows, nor in the whole-stage view.
- **It closes** with a click elsewhere or Escape.

What it lists, from the top:

1. What is picked ("3 faces picked"; in the Lines tool the point, the line or "the ground").
2. **Your favourites that are about what was right-clicked**, each by the command's own kind:

   | Right-clicked | Favourites listed |
   | --- | --- |
   | a face | a face's commands (the picture's, Knife, Collapse); a mode's commands over faces |
   | an object | a mode's commands over faces |
   | a corner | Merge corners; a mode's commands over corners |
   | a line's point, with the Lines tool | Apply the line |
   | nothing | Place the car |
   | anything picked | Grab |
   | anywhere | the commands of the whole stage, the view and the windows |

   A favourite that is about the click but cannot be done now is greyed with its reason.
3. Under a line, the rest: Delete (Put back for faces already away), Hide, Copy picture, **Collapse the faces**, Lay the
   picture from above, Light - and Light +, Wall line from these faces (which also puts the Lines tool up so the new
   line is seen), Frame the picked face and Select nothing.
4. The open mode's commands (none of them twice).

Each line shows its key at the right; a command that cannot be done is greyed with its reason in red. Collapse the
faces opens the same choice as the Edit group's button (Onto the top, Onto the bottom, To the middle), at the mouse; it
is greyed with the reason when the picked faces are not one strip whose shorter edges can be told.

**In the Lines tool** the menu is the line's own ([Stage editor lines](Stage-editor-lines)), each with the favourites
about it first:

| Right-clicked | Lists |
| --- | --- |
| a point of the line being edited | Split here, Start line here, Finish line here, the seven junctions, Start a side road here, Start a section here, Bend radius of the point, Delete the point, Numbers of the chosen road point |
| a line's curve | Join these lines, Reverse the race direction, Apply the line, Delete the line, Select the whole line, Wall along this road, Start the line here, End the line here |
| the ground | Start a road line here, Start a wall line here, Start a pole line here, Start a stream line here |

A switch that is on says what a click takes off: "No split here", "Start line back to its run-up", "Finish line back
to its run-out".

**The keyboard works the menu.**

| Key | Does |
| --- | --- |
| Up, Down | move the highlight, round the ends (the mouse moving over a line moves it too) |
| Right or Enter | does the highlighted line, or opens its choices. Enter on a greyed one puts its reason in the status line |
| Left | goes back from Collapse's choices to the menu; in the menu itself it closes it |
| Escape | closes |

The merge menu (Ctrl+J, Ctrl+Shift+J) and a mod's popup take the same keys. While any of them is open the editor's
other keys wait, so an arrow never moves anything.

### Every command

 The table, with the words of the help's Commands topic. The commands of the Lines tool's right-click menu are in the
group Edit.

**File**

| Command | Key | Does |
| --- | --- | --- |
| Save | Ctrl+S | saves the edits (and the mod's document) |
| Undo | Ctrl+Z | takes the last step back (a new face is deleted whole) |
| Redo | Ctrl+Y | puts the step back (Ctrl+Shift+Z does too) |
| Help | F1 | opens the help |
| Close the editor |  | closes the editor (it asks about edits not saved); Esc lets go first |
| Make the stage's map |  | draws the stage from above as the game's maps are drawn and shows it (the stage must be saved to write it) |
| Test drive | F9 | saves, then races the stage as a time trial from the checkpoint nearest the camera (the start line when the camera is away from the road); Esc comes back to the editor |

**Tools**

| Command | Key | Does |
| --- | --- | --- |
| Move tool | 1 | pick, move and dress faces and corners |
| New face tool | 2 | click corners to make a face |
| New object tool | 3 | puts objects on the ground |
| Lines tool | 4 | walls, fences, poles and roads drawn as lines |
| Sculpt tool | 5 | raises and lowers the ground |
| Apply the line |  | builds the line being edited (the Lines tool; Enter does it in the view) |
| Next line is the road |  | the Lines tool is up and the next click starts a new road, wherever it lands |
| Next line is a wall |  | the Lines tool is up and the next click starts a new wall line, wherever it lands |
| Next line is poles |  | the Lines tool is up and the next click starts a new row of poles, wherever it lands |
| Next line is a stream |  | the Lines tool is up and the next click starts a new stream line (a channel cut into the ground and laid with water), wherever it lands |

**Edit**

| Command | Key | Does |
| --- | --- | --- |
| Delete | Del | deletes the picked faces, again puts them back (a mode that deletes: deletes) |
| Hide | H | hides the picked faces in the view only |
| Show hidden | Alt+H | shows the hidden faces again |
| Select nothing | Alt+A | lets go of everything picked |
| Pick faces or corners | Tab | switches between picking faces and corners |
| Grab with the mouse | G | moves the selection with the mouse (X, Y, Z lock an axis, again its plane; type a distance; a click keeps it); in the Lines tool, the chosen points (Y raises or lowers a road there) |
| Turn or scale | R | turns the picked faces or corners about their middle with the mouse (X, Y, Z choose the axis; S scales, then X, Y, Z along one axis; type degrees or a factor; a click keeps it); objects alone are turned in their own stance (X, Z tip them, S sizes them) |
| Knife | Shift+K | cuts faces in two along a line drawn over the view (two clicks or a drag): the selected faces it crosses, or the faces under it; Escape or a right click puts it down |
| Extrude an edge | Ctrl+E | a new face beyond the picked face's edge nearest the mouse (or the edge of the two picked corners), the face carried on: the mouse places its far edge, a click lays it, Escape lays it straight on |
| Duplicate faces | Ctrl+D | copies of the picked faces that follow the mouse: a click lays them, Escape lays them where the faces are |
| Split faces off | Y | the picked faces get points of their own where they meet faces not picked, so that moving them leaves those where they are (Y locks the axis during a grab) |
| Merge corners | Ctrl+J | merges the picked corners (a menu: at first, last, middle) |
| Merge in pairs | Ctrl+Shift+J | merges two rows of picked corners in pairs (a menu) |
| Collapse the faces |  | collapses the shorter edges of a strip of picked faces |
| Copy picture | Ctrl+T | the face clicked last gives its picture to the other selected faces |
| Wall line from these faces |  | starts a wall line through the picked faces' corners at the foot |
| Reverse the race direction |  | turns the main road line round: its last point becomes its first, so the start and the finish swap (the route, splits, checkpoints and cameras follow on the next Apply; main road only) |
| Join these lines |  | joins the line being edited with the line of its kind whose end meets one of its ends (within 1 m) into one line |
| Paint mode | X | hold it and sweep the left button over faces to give them the chosen picture, look or light |
| Eyedropper | I | hold it and click a face to take its look; the clicks after give it (Esc puts it down) |
| Add a pace note here |  | adds an auto corner call at the route's checkpoint nearest the camera, in the Pace notes window's direction |
| Split here |  | a timed place of the stage at the chosen point of the main road (again: none there); the Point tab's "Split here" |
| Start line here |  | the main road's start line at the chosen point (a road whose ends are at its points; again: back to the run-up's length) |
| Finish line here |  | the main road's finish line at the chosen point (a road whose ends are at its points; again: back to the run-out's length) |
| T junction, left |  | a T on the chosen road point, its side road leaving on the left as you drive from point 1 (the Junctions row) |
| T junction, right |  | a T on the chosen road point, its side road leaving on the right as you drive from point 1 (the Junctions row) |
| Fork, left |  | a fork on the chosen road point, its side road peeling off on the left (the Junctions row) |
| Fork, right |  | a fork on the chosen road point, its side road peeling off on the right (the Junctions row) |
| Crossroads |  | a crossroads on the chosen road point: side roads on both sides (the Junctions row) |
| Square corner, left |  | a square corner on the chosen road point, the road turning left there (the Junctions row) |
| Square corner, right |  | a square corner on the chosen road point, the road turning right there (the Junctions row) |
| Start a side road here |  | a new secondary road starting at the chosen road point, its first point attached to it: click the ground for its next points |
| Start a section here |  | a section of the road starting at the chosen point, as the road is there (its Section tab sets its looks) |
| Bend radius of the point |  | opens the chosen road point's box with the cursor in its bend radius |
| Delete the point |  | deletes the chosen points of the line (Del does too; Apply builds the line again) |
| Delete the line |  | deletes the line being edited, with what it made (faces edited by hand stay) |
| Select the whole line |  | chooses every point of the line being edited (to grab or delete them together) |
| Wall along this road |  | a new wall line tied to the road line being edited, along the whole road on the side clicked (Apply builds it) |
| Start the line here |  | the tied line being edited starts where its road was clicked (right-click the line or its road) |
| End the line here |  | the tied line being edited ends where its road was clicked (right-click the line or its road) |

**Picture**

| Command | Key | Does |
| --- | --- | --- |
| Lay the picture from above | L | lays the picture from the world's x and z, as the neighbouring faces |
| Lay the picture along the longest edge | Shift+L | lays the picture with its right along the face's longest edge |
| Turn the picture left | , | a quarter turn (comma and period jump between overlaps while those are shown) |
| Turn the picture right | . | a quarter turn |
| Flip the picture along the face |  | turns the picture the other way round along the longest edge |
| Flip the picture across the face |  | turns the picture the other way round across the face |
| Mirror the picture across when it repeats |  | each repeated copy flipped sideways against its neighbour (a switch: again puts it off) |
| Mirror the picture up and down when it repeats |  | each repeated copy flipped up and down against its neighbour (a switch: again puts it off) |
| Repeat the picture twice as often | Ctrl+. | twice as many copies of the picture on the face |
| Repeat the picture half as often | Ctrl+, | half as many copies of the picture on the face |
| Shift the picture's window left | Ctrl+Left | moves the picture's window a share of its width |
| Shift the picture's window right | Ctrl+Right | moves the picture's window a share of its width |
| Shift the picture's window up | Ctrl+Up | moves the picture's window a share of its height |
| Shift the picture's window down | Ctrl+Down | moves the picture's window a share of its height |

**Light**

| Command | Key | Does |
| --- | --- | --- |
| Light - | [ | darkens the picked corners by the step |
| Light + | ] | lightens the picked corners by the step |

**View**

| Command | Key | Does |
| --- | --- | --- |
| Wireframe | Z | the wireframe round the camera |
| Gaps in red | V | edges no other face covers, in red |
| Overlaps in magenta | B | faces lying on each other, in magenta |
| Work light | Alt+L | the view lit brighter and its fog thinned (the stage's own light is kept) |
| The whole stage | M | every face at once from above (editing waits for the camera) |
| Map window | Shift+M | a small map of the stage in a window |

**Camera**

| Command | Key | Does |
| --- | --- | --- |
| Frame the picked face | F | the camera in front of the picked face |
| Show the problem | Shift+P | the camera at the place a refused road line is at fault |
| Next place | PageDown | the camera at the next place the open mod mode lists (the next join of a connected course) |
| Previous place | PageUp | the camera at the place before in the open mod mode's list |
| Camera behind the car | C | puts the camera behind the car |
| Place the car | P | click the ground or the road to put the car there; P or Escape leaves |
| Fly faster | Keypad + | the next flying speed |
| Fly slower | Keypad - | the previous flying speed |
| Numbers of the chosen road point | F2 | the cursor in the first field of the box beside the chosen road point (Lines tool) |

**Windows**

| Command | Key | Does |
| --- | --- | --- |
| Item panel | N | shows or hides the Item panel |
| Tool shelf | T | shows or hides the tool shelf |
| Textures window | K | shows or hides the textures window |
| Rallies window |  | shows or hides the window that makes the mod's rallies (the stages of each, in order) |
| Stage details window |  | shows or hides the window with the stage's page, times and classes |
| Sections window |  | shows or hides the window with the stage's look along its route (light, fog, weather, sky) |
| Outliner |  | shows or hides the outliner (F4): everything made, by group |
| Messages window |  | shows or hides the window with the editor's last messages and refusals |
| Junctions row |  | opens or folds the row of the Item panel's Point tab that places a T, a fork, a crossroads or a square corner on the chosen road point |
| New stage window |  | shows or hides the window that makes a new stage of a mod from the stage open |
| Next-step strip |  | shows or hides the strip along the top of the view: road, details, map, rally, mod on, test drive |
| Reset the windows |  | puts every window back at its first place and size (none covers another), as on a first run |
| Objects window |  | shows or hides the window of objects to put down (a filter and groups: this stage's, all, trees, buildings, vehicles, signs, people, animals, others, the groups mods name) |
| Pace notes window |  | shows or hides the window of the co-driver's calls of a mod's stage (place, words, sign, grade) |
| Play the pace note |  | says the selected pace note's call with the co-driver's recordings, as the race says it |

**Interface**

| Command | Key | Does |
| --- | --- | --- |
| Bigger interface | Ctrl+= | the editor's text and windows one step bigger (Ctrl+keypad + too) |
| Smaller interface | Ctrl+- | the editor's text and windows one step smaller (Ctrl+keypad - too) |
| Interface at its usual size | Ctrl+0 | puts the interface scale back |
## Blender-style keys

The mouse, the keys that are not commands, and what the [command table](#every-command)'s short rows leave out. The
help window (F1) has the keys in its topic "Keys".

**The mouse**

| Do | Does |
| --- | --- |
| Click, Shift+click | Pick; Shift adds to the selection. Picking corners, a click takes the nearest corner of the face under the mouse |
| Ctrl+click, Shift+Ctrl+click | Pick the row of faces (corners) from the one picked to the one clicked, over shared edges; Shift adds it to the picks |
| Alt+click (again at the same place) | Picks the next face under the cursor |
| Drag, Shift+drag, Ctrl+drag | A box: chooses the faces (corners) inside it that are not hidden; Shift adds, Ctrl lets go |
| Right click (the mouse not moved) | Opens [the right-click menu](#the-right-click-menu); with the mouse moved the right button turns the camera |
| Mouse wheel | Moves the camera forward and back along the view, a step a notch scaled by the flying speed |
| Shift + wheel | With the New object tool: turns the object to put down 15 degrees a notch. With objects selected: turns them, each 15 degrees a notch from where it stands, as one undo step |

**While grabbing (G)**

G moves the selection (the faces, or the corner) on a plane facing the camera through the selection's middle. A
selection behind the view or beside it (out of sight) is grabbed too, moved on a plane as far ahead of the view as it
is behind (2 m at least).

| Key | Does |
| --- | --- |
| X, Y, Z | Lock the grab to that axis; the same key again lets it go |
| Digits, minus, point, Backspace (along an axis) | Type the distance in metres along the locked axis: the move is that, whatever the mouse does (the status line shows it) |
| Click or Enter | Keeps the move: one step of undo |
| Escape or right click | Cancels the move |

**Other keys**

| Key | Does |
| --- | --- |
| Ctrl+Space | Opens [the command palette](#the-command-palette) |
| Ctrl+F (in the command palette) | Stars the chosen command as a favourite, or takes its star off |
| F5, F6, F7, F8 | Put on the workspace on that key (Dress, Road, Check at first; see [Workspaces](#workspaces)) |
| F4 | The [outliner](#the-outliner) |
| Enter | With the New face tool: makes the face. With the Lines tool: applies the line |
| O | Shows or hides the overlays the open mod mode draws in the view (only while a mode that offers some is open; the tool shelf's View group lists them, each with a box of its own) |
| R, then the mouse | With the New object tool: turns the object to put down (the mouse to the right turns it clockwise, half a degree a pixel); type degrees (digits, minus, point; Backspace), Enter or a click keeps the turn, Escape or the right button gives it back. With objects selected (any other tool): the same turn for the selected objects, a blue ghost showing the turn |
| Escape | One thing at a time: closes the help window; gives up a box, a turn, a grab, a drag, place mode, an armed "Pick..." of the texture browser, a mod's tool, the line being edited; then lets go of the selection (the status line says Escape again closes the editor); with nothing selected it closes the editor |

**Closing the editor**: Escape with nothing selected, the Close button, the window's own close (which then leaves the
program too), or Back and Start together on a gamepad. With edits not saved, a small question asks first:

| Answer | Does |
| --- | --- |
| Save | saves, then closes |
| Don't save | closes |
| Cancel (Escape) | stays |

**What the command table's rows leave out**

- **With the Move tool only**, and not during a grab or a drag: [ and ], L and Shift+L, comma and period, Ctrl+comma
  and Ctrl+period, Ctrl+arrows (a quarter of the picture's window a press), F and Alt+A.
- **1 to 5** (the tools) do nothing during a grab or a drag.
- **H** hides the picked faces from view: nothing is edited, so nothing is saved. A hidden face is not picked by a
  click, a box or Alt+click, nor by the tools that click on faces (New face corners, placing the car): the point of
  hiding is to pick what is behind it. Alt+H shows them again.
- **Z**, the wireframe: the outlines of the faces within about 70 m of the camera (the deleted faces and the hidden
  ones are left out). It is drawn under the editor's windows, and not while the stage is loading again. Also a tick in
  the shelf's View group, as the next two are.
- **V**, the gaps in red: see [Gaps](#gaps). Drawn under the windows too.
- **B**, the overlaps in magenta: see [Overlaps](#overlaps). The shelf's View group has the count of pairs over the
  whole stage, "Prev" and "Next" (also the comma and period keys, while the overlaps are shown), which put the camera
  at a pair and mark it in white, and "Pick overlapping faces".
- **Ctrl+T**, Copy picture: the face clicked last gives its own picture to the other selected faces (a picture over
  theirs stays). One undo step. The same gift as the eyedropper's with only the picture ticked.
- **Ctrl+J** opens the merge menu at the mouse once two corners are picked ([Merging corners](#merging-corners));
  **Ctrl+Shift+J** the menu that merges two rows in pairs
  ([Merging in pairs](#merging-in-pairs-and-collapsing-a-strip)).
- **Shift+K**, **Y**, **Ctrl+E**, **Ctrl+D**: [the knife](Stage-editor#cutting-faces-the-knife) and
  [splitting, extruding and duplicating](Stage-editor#splitting-extruding-and-duplicating-faces).
- **Hold X** and **hold I**: [painting and the eyedropper](Stage-editor-objects-and-pictures#painting-and-the-eyedropper).

### Gaps

The gaps overlay (V) marks in red the stretches of a face's edge that no other face covers, so the sky may show.

A flat face's edge is closed:

- by a flat face that touches it (within 5 cm) and goes on outwards, even one that leaves it steeply or is narrow.
  The surface is looked for 0.3 m outside the edge, and a face covers a point within a quarter of a metre of it;
- by a flat face lying over or under it within 1.5 m, which hides it from above;
- by a wall that goes down from the edge: an upright face with an edge along the edge's line, within a quarter of a
  metre, that reaches at least 0.3 m lower. A face that only lies near it does not close it.

Marked: a hole, a face further away than that, and a slit wider than 5 cm between two faces. An upright face (a wall, a
fence) is only looked at along its foot, which is covered by any face under it.

The red stretches are found within 60 m of the camera and found again after every edit (and when the camera has moved
12 m), not every frame.

### Overlaps

Two drawn faces overlap when:

- they face the same way (faces back to back, the two sides of a fence, are not looked at, as one of them is always
  culled);
- every corner of each lies within 5 cm of the other's plane, so they are nearly in one plane, at an angle of no more
  than about 11 degrees;
- the part of the plane they share is at least a tenth of a square metre (a sliver along a shared edge is not counted).
  A quad is taken as its two triangles.

The game draws faces with a depth test, so two faces that close fight over each pixel, and which one shows can change
with the camera.

The pairs are found over the whole stage and found again after every edit while the overlay is on (the deleted faces
and the hidden ones are left out); the ones within 90 m of the camera are drawn (1500 at most).

"Pick overlapping faces" selects the upper face of every pair (the one with the higher number; the lower of a pair
stays unless it is the upper of another), so that Delete deletes them in one undo step, however many they are. It works
the same in a mod's mode and on a course a program built, which are the same image of faces.

### Road network

The **Road network** box of the shelf's View group shows how the road builder reads the stage's road lines before it lays anything. Each place where roads meet or end is a dot (red where roads meet, grey at a road's free end) with a short line for each leg, the way a road leaves the place, and a number on each leg: the road's place in the claim order there (1 wins). The order is the main road first, then a road that goes on through the place before one that ends there, and of two alike the older line (the lower number). Places whose regions touch (two junctions a few metres apart, a road joining another at a shallow angle) are drawn with one orange outline round the stretch of each road they share, the road's width, verge and blend included. The count in the panel says how many places and patches there are.

**Choosing which road runs through a place.** With the overlay on, a click on a place (a red dot) picks it. A small
box lists the roads there in claim order (a road that ends there says so) and offers *Automatic* (the order above) or
one radio button for each road that goes on through the place.

- Where two side roads cross, the road chosen comes first: the junction's middle shows its picture and the other road's
  fades into it.
- The choice is one undo step, kept with the lines (a `[[junction]]` table, see
  [Line files](Line-files#a-place-told-which-road-runs-through-it-junction)) and read by the next Apply, which rebuilds
  the roads.
- A place told is drawn with a green ring, the picked one with a white ring.
- No choice: a place with the main road (the main road always runs through), and one where only one road goes on and
  the others end.
- A place told that the roads no longer have (the road moved, the road was deleted, a road with a lower number came to
  it) is listed under the overlay's checkbox in orange, with a ring where its road was and a *Forget it* button.
- Two roads that cross twice must be told at both crossings, or the build is refused (each road would go on past the
  other at one of them).

### Corners at one place

A place is picked once, however it is picked (a click, a box, a mod's command): points within a millimetre of each other are one place and one pick (so a point that several faces share is one pick), while points a few millimetres apart, as the two sides of a crack, are two places to merge. Where faces keep their own points at one spot, G moves every point within 2 cm of a picked place along with it, and the merge counts the place once (corners exactly at one place are refused; corners a centimetre apart merge). The picks are numbered in the order they were made, one number to a place, and are dropped when a merge is made or the document of a mod's mode changes (undone, redone, reverted).

### Merging corners

With corners being picked, click the first corner, then Shift+click the second; both are marked on screen
and numbered 1 and 2 (a plain click picks that corner alone, Shift+click adds more corners, numbered on). Ctrl+J opens a small menu at the mouse: "At first" (the corner picked first), "At last" (the one picked last) and
"At middle" (the centre of the corners picked; halfway for two) say where the merged corner goes. Escape or a click outside closes it. The choice is one step of the session
(one undo): all the points move to the merged place, and every face that uses either of them follows, so the faces meet
exactly there. (The points stay points of the course, at one place.) When all the corners are on upright faces
and are the ends of their vertical edges (the end edges of walls), the whole edges are merged: tops together and feet
together, whichever of their corners were picked. Corners that are one point are refused, with the reason.

### Merging in pairs and collapsing a strip

A leftover strip of faces between two rows of corners is deleted in one step instead of one Ctrl+J for each pair.

**Merge in pairs** (Ctrl+Shift+J, or the button of the shelf's Edit group):

1. Pick the corners of both rows. A box does it; the order does not matter, but the corner picked first says which row
   is "first".
2. Choose "Onto the row picked first", "Onto the row picked second" or "To the middle".

Each corner of the first row meets the corner of the other row nearest it along the rows, and the faces left with no
area are deleted, all one undo step. The rows must be of the same number of corners (an even number in all, four or
more) and each corner's partner must be its nearest in the other row; otherwise the merge is refused with the reason.

**Collapse the faces** (the button, with the strip of faces picked): each of the strip's shorter edges collapses ("Onto
the top", "Onto the bottom" or "To the middle" of the edge) and the strip's faces are deleted, the faces beside it kept
joined. The faces must be one strip: a face whose sides are as long as each other, or faces that do not close together,
are refused.

While the mouse is on the button or on a menu entry the pairs that would meet are drawn as lines in the view.

In a mod's mode (the connected rally's join editor) the same buttons and keys make *Merge corners* and *Delete a face*
entries of the document, however long the rows or the strip are: the mode asks about all the places in one question.
