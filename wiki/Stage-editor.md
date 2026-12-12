# Stage editor

*Category: [Modding](Modding)*

The stage editor opens one of the game's stages with the car on the start line, a free camera (every opening, a mod's mode on a course its program builds included, starts it behind the car, as C puts it) and
no race: no clock, no computer drivers, no results, and none of the race's HUD (countdown, clock,
gauges, map). You pick faces of the stage with the mouse or a gamepad, read what they are, take them
away or put them back, move them (or a single corner), add faces and walls, change their textures, and
save the changes into a [mod](Mods) as an edit list. The stage with that mod switched on loads with
those faces gone, those points moved, those faces and walls added and those textures changed; with the
mod off, or with no mod, it loads as the game has it, byte for byte. It can also make a **new stage** into a
mod, flat ground with a straight road or a copy of a stage, and open and save the stages a mod has, as whole
courses ([New stages](#new-stages)).

This page is the manual of the tool. The files it writes (the stage folder, `stage.toml`, the edit list, sections)
are described on [Stages of a mod](Mod-stages).

The editor's steps are taking faces and objects away, moving faces and corners, adding faces
and walls, changing textures, and new stages. The editor is part of the builds that have the
[debug window](The-debug-window) (the 64-bit desktop builds: it draws its panel with the same
toolkit); the advanced page has no stage editor row on the handheld, the phones, the web build and
the 32-bit Windows build.

## How to

The same steps are in the help window (F1), under "How to use the editor": a list of topics on the left (the steps, the keys, the gamepad, and one topic for each mod mode that works on the course open) and the text of the one chosen on the right, in short points, with the keys in tables. F1 (or the Help button) opens on the topic of the tool that is up: Move, Add a face or a wall, New objects, Sculpt the ground, Lines (a wall line opens "Lines: walls and presets", a road line "Lines: roads and junctions") or the topic of the mod mode's tool. The long explanations of the Item panel live there: the panel keeps one dim line, marked (?), for each, and hovering it shows the rest. Every tooltip wraps at one width.

## Placing the car

The car is never driven in the editor, but it can be put anywhere to see the stage from it. P (or "Place the car" on the tool shelf)
enters place mode; a click on the scene puts the car on the ground under the click: standing on the face the click hit, at its
height and on its slope with the wheels on it, and facing along the course at the nearest checkpoint of the route. Place mode then
ends. C puts the camera behind the car where it now stands, and the car's engine sound is placed where the car is, so it fades
with the distance from the camera. P again or Escape leaves place mode without placing, and a gamepad's pick button at the cross
places as a click does. A click on no face, on a wall or a fence, on a face the car does not drive on, or at a place the game
finds no ground of that face under (past the stage's limits) is refused, with the reason in the status bar. The place is not saved
in any document, and the next race starts on the start line as always. It works on a stage and on a mod's mode on a course a
program builds (the connected rally's join editor). A mode that has a command on P keeps it: the button on the shelf then enters place mode.

## The windows

The editor lays its windows out as Blender does, inside the game's window (800 by 600 as well as wide ones):

### The item panel

- **The Item panel on the right** (N shows and hides it). Its top does not scroll: a **header** of two lines, what is open
  ("Stage 73", a stage of a mod with the mod and the stage it looks like, or the target of a mod's mode such as "wales_fwd - Connected rally
  joins") with an "unsaved *" mark, and what is selected ("Face 1599", "3 faces selected", "Corner: point 12", "Road line 1: point 2 of 3", "Wall line 1 (not applied):
  no point chosen"); hovering the header tells what has been edited so far (faces taken away, points moved, faces and points added, looks and lights
  changed, and the open mode's entries). Under it is the **action row of the tool that is up**, so what ends the task is in reach however far the
  body is scrolled: with Move, "Take away" ("Delete" in a mod's mode, "Put back" when they are all away) and "Hide"; with New face,
  "Make the face (Enter)", "Last corner back" and "Clear"; with Lines, "Apply (Enter)" and "Take the line away", with what is wrong with the line (or that it
  is not applied) under them. With a line being edited **tabs** come next, each scrolling on its own: a road line has **Point** (the chosen points: bend radius, square corner, split, height, reach, a side road, the Junctions row, the buttons that start a section or make a ford, the Point box button), **Section** (only where a section starts at the chosen point), **Line** (the tool's options, the road's looks and widths) and **Ford** (only where a ford is); a wall line has Point, **Look** (the presets), **Wall** (the settings by hand) and **Along the road**; a line of poles has Point, **Poles** and Along the road; a stream line has Point and **Stream** (its widths, depth, bank, sink and pictures). The tab chosen is kept for the kind of line; a tab the chosen point does not have is left for the first one, and comes back when the point has it again. Without a line, or with another tool, the body scrolls (one scroll: the texture grid is the Textures window's) in a fixed order: **the
  tool's options** ("Tool: Lines", "Tool: Move" ...), the selection ("Item", for the Move, New face and New object tools: its
  coordinates, typed in place: for one corner its x, y (up) and z, for several corners their centre (a change moves them all by it); several selected faces have no one position, so the section only says how many they are.
  A value is taken when the field is left (Enter, Tab or a click elsewhere) and is one step of the session, with undo),
  "Face" (what the picked face is, and its switches: solid wall,
  the car does not drive on it, wet surface, on the selected faces, each with a tooltip saying what it does (a solid wall is
  an invisible wall at the face's edges; a wet surface gives the wheels the grip of wet ground whatever the texture, the
  face's looks do not change)), "Picture", "Light" (below), a mod's own sections, "Textures" (the picked face's pictures and the button that opens the
  [texture browser](#the-texture-browser), which has a window of its own), and the stage of a mod with the new stage form. With several faces selected the panel says how many, and what is changed there changes all of
  them as one step of undo: taking them away or putting them back (all away: put back; else the ones still there are taken
  away), a switch (one the faces differ in is marked "mixed", and a click sets it on all of them), and a texture clicked in
  the browser (the faces' places are not typed).

### The shelf, the status bar and the rest

- **The tool shelf on the left** (T shows and hides it) is a short bar that never scrolls and groups that fold. The bar: the tools as
  buttons (Move, Face, Object, Lines, Sculpt, keys 1 to 5 in their tooltips; the one that is up is lit), then **Save** (marked "*" while there are unsaved edits), **Undo** and **Redo**, then **Help** and **Close**.
  Under it the groups, each opened and folded with its header, in this order: **Stage and mod** (Sections, Stage details, the Textures, Objects and Outliner windows, Rallies, the mod's name and New stage: the stage's own menu, so it comes first), **Mod modes** (the modes the mods offer, and the open one's tools and commands, when there are any), **Workspaces** (see [Workspaces](#workspaces)), **Edit** (Show hidden, the merges, Copy picture;
  taking faces away and hiding them are in the Item panel's action row), **View** (the faces taken away and their list, wireframe, gaps, overlaps, a mode's overlays),
  **Camera** (behind the car, place the car, the whole stage, the map window, the views along an axis; its **Camera numbers** fold, closed at first, holds the camera's speed and place, copy and go to a view),
  **Reference pictures** (closed at first), and **Interface** (closed at first: the size and the **Reset the windows** button, see [Size of the interface, compact mode](#size-of-the-interface-and-compact-mode) and [Where the windows stand](#where-the-windows-stand)). A button whose label and key do not fit the shelf's width
  shows the key in its tooltip instead, so no label is cut.
- **Undo and redo** (Ctrl+Z, Ctrl+Y, the shelf's buttons, the Sections window's buttons) keep one timeline: the stage's
  edits, the Sections window's changes, an object kind's properties, an open mod mode's document and the road line's Apply
  are taken back one step at a time in the reverse of the order they were made, and done again in that order, whatever
  window has the focus. The status line says what was undone ("undone: ..." / "done again: ...").
- **The status bar along the bottom**: the last thing said (a step's own words stay: the scene being made again after it
  does not replace them), a refusal in red, "unsaved *" at its right while edits are
  not saved. A line too long for the bar is cut with dots: hover it for the whole text. A click on it opens the
  **Messages window**, the last 60 things said, newest first, each with its time of day (refusals in red).
  A refusal is also shown for four
  seconds in a box beside the mouse, and when it is about a line (an Apply that is refused) the line's points are ringed
  in red in the view. Sizes of files saved go to the log, not the line. Under it are the keys of the tool that is up, on one line. At the right of that line, in every tool, the
  **place under the mouse**: its x and z and its **height** in metres (the surface the mouse is over, not a panel); in the Lines
  tool with one point of the road line chosen, also that point's height (marked "fixed" when it is typed), the road's width
  there, how far along the road it is and its sidewalks.
- **A mod's modes work only on that mod's courses**: the shelf's "Mod modes" lists every mode the mods in force have, and
  a mode (the connected rally's join editor) can be opened on a course its mod's program built, or on a stage of its own mod; on
  any other stage it is greyed out and says so on hover. The help's mode topics list the modes of the course only.
- **What cannot work here is greyed out, with the reason on hover**, not refused after the click: the Sections and Stage details buttons of a course a mod's program builds (its looks and page are those of the stages it joins), the Lines tool's "the road" on a
  stage not made with New stage (or one that has its road line already), the Sculpt tool in a mode that does not take the editor's moves, Save
  while a mode's document cannot be written, the mode switches that are blocked by an open
  mode's unsaved entries, "Add it as a texture" with no texture chosen or on a stage of the game, "Create the stage in the mod"
  with no name, and in the Sections window a mod kept in an archive, a mod's sections while changes are unsaved, and the buttons
  that start a new mod with no (or a taken) name. The refusals stay for the keys that do the same.
- **The mode at the top right of the view**: "Picking: faces (Tab for corners)".
- **The help window** (F1, or the shelf's Help button; it opens on the topic of the tool that is up): the steps of "How to", the tools (New objects, Lines, walls and presets, roads and junctions), the keys and the gamepad as topics of a list, each in short points (the keys in a table of key and what it does), and a topic for each mod mode with its tools and commands.

The Tools panel shows the camera's place and the way it looks, live every frame as the camera flies ("View (x y z yaw pitch)": metres, then yaw and pitch in degrees, yaw 0 looking along +z). **Copy view** puts those five numbers on the clipboard; **Go to view** puts the camera at the view typed or pasted in the field above it (the clipboard's, when the field is empty), so a view someone shares can be reproduced exactly. `tools/remote.py editorcam "x y z yaw pitch"` does the same from a test.

The windows keep to the size of the game's window: they start inside it, and a window dragged past an edge stops at the edge (it never shows outside, and does not jump back when it is let go); when the game's window was made smaller since, a window found outside it is brought inside and one larger than it is cut to it, and a display of another size puts them at their first places. Drag a window by its title to move it, and its edge to size it; the places
are remembered with the debug window's own (`var/imgui.ini`). Each of the three has a close button, and N, T and F1 bring them back.

1. **Open it.** Press Enter on the "stage editor" row of the advanced options ([Opening it](#opening-it)) for the list of
   stages (the game's, then those of the mods in force, then "new stage") and choose one.
2. **Fly.** W A S D, E up, Q down, Shift four times faster; the keypad + and - change the speed (shown in the panel); the mouse wheel moves the camera forward and back along the view, a step a notch scaled by the speed; hold the right mouse button and move the mouse to turn.
3. **The whole stage.** M (or the button) shows every face of the stage at once from above; a click on the map puts the camera there; M again goes back to the camera.
4. **Pick.** Click a face: the Item panel says what it is. A click without Shift or Ctrl picks that one item and lets go of the others (a face, or in corner mode a corner), Shift+click adds to the selection, dragging a box chooses every face inside it that faces the camera and is not hidden behind other faces; picking corners, a box picks every corner place inside it, those at a face's surface and those up to a metre behind it (Shift+drag adds the places not picked yet, Ctrl+drag takes places away, a plain drag starts the picks again; Escape or a right click gives the box up), the box (dragged any way) is drawn as a faint fill with a white line in a thin dark rim, and stays a moment, fading, after it is let go; Alt+click again at the same place picks the next face under the cursor, Tab switches between picking faces and corners. **Ctrl+click picks a row** (as Blender's "pick shortest path"): with a face picked, Ctrl+click another face picks every face on the shortest way between the two over the edges faces share (the way is the one whose faces' centres lie nearest; faces taken away and hidden ones are not on it); with a corner picked, in corner mode, Ctrl+click another corner picks every corner on the shortest way between them along the edges of the faces. Shift+Ctrl+click adds the row to what is picked instead of replacing it. Nothing is picked, and the status line says why, when no row of shared edges joins the two (or no face or corner is under the click). **A face taken away is never picked** by a click, a box, Alt+click or a Ctrl+click row: it stays in the view as a faint outline while "Faces taken away" is ticked, and what lies behind it is picked as if it were not there. To pick one (to see what it is, or to bring it back) use the **Faces taken away** group of the [outliner](#the-outliner) (F4; the **Taken away (n)** button under that tick opens it): a click on a face picks it, and Put back (Del) brings it back (in a mod's mode, whose Delete makes an entry of the document, the face was taken away by the build, and its entry is deleted, from the outliner's group of entries, to bring it back). When the course is rebuilt (a mod's program run again), the picks of a face the rebuild has taken away or dropped are let go, so that no outline or panel is left of it.
5. **Take away.** With a face picked, Del (or the button) takes it away and puts it back. A stage whose every drawn face is taken away is still shown and edited (the car is not stepped while there is no ground, and the log says so); Apply of a road line builds the stage again from the lines.
6. **Move.** Drag an axis of the handle, or nudge with the arrow keys and Page Up / Down (Shift: ten steps).
7. **Add a face.** Pick the New face tool, choose a texture, click the ground for each corner round the edge, then click the
   first corner again to close the face (or press Enter or "Make the face"; three corners make a triangle). The status bar
   says what each click did, or why it was refused.
   **Add a wall.** Pick the Lines tool (4), click the ground along the wall point after point, choose its picture and
   whether it is a Fence, a Wall, Stands or a Tree wall, and press Enter (Apply): see [Lines](#lines).
   **Put an object.** Pick the New object tool (3), choose an object from the game's in its list, set the turn, click the ground: see [New objects](#new-objects).
   In the New face tool a drag draws a box that chooses faces (the first lends its lights); only clicks add corners, as their order is the shape. Undo takes the face away whole.
8. **Textures.** In the Textures window (K) click a texture to put it on the selected faces (and to use it for new faces).
9. **Save.** Name the mod (on the tool shelf) and press Save (Ctrl+S).
    **Place the car.** P enters place mode (the status bar and the top right of the view say so; the shelf's button does the same), a click on the ground or the road puts the car there, then leaves place mode. P again or Escape leaves it without placing. See [Placing the car](#placing-the-car).
10. **New stage.** Choose "new stage" in the list, name it in the form and create it.
11. **Put it in a rally.** (A stage of a mod appears in the menus only through a rally file of the mod.) Open the **Rallies** window (the shelf's Stage and mod group, or Ctrl+Space and "Rallies") and add the stage to a rally of the mod: see [Rallies](#rallies).
12. **Try it.** **Test drive** (F9, the shelf's File group, or step 6 of the [next-step strip](#the-next-step-strip)) saves the stage and races it as a time trial; Escape comes back ([Test drive](#test-drive)).
13. **Race it.** A mod's stage is raced through a rally of the mod, not on its own: save the stage, make a rally with it in the Rallies window (step 11), close the editor (Esc), and choose the rally in the stage choice (a mod the editor made is switched on already).

### Size of the interface and compact mode

The shelf's **Interface** group (folded at first) sets how large the editor's text and windows are. The windows are laid out in
multiples of the text's height, so they grow with it.

- **Size** is a slider from 0.5x to 4x (moved in steps of 0.05; it takes effect when the slider is let go, so the windows do not
  change under the mouse). **Ctrl+plus**, **Ctrl+minus** (the number row's or the keypad's) change it by 0.1, **Ctrl+0** gives 1x back.
- **Follow the window's height** (on at first): the text's size is the window's height over 720 pixels (never under 0.7), as the
  game's menus do, and Size multiplies it. A 2560 by 1440 window shows text twice as large as an 800 by 600 one does, so on a very
  wide window (5120 by 1440) the panels are wide at 1x; lower Size to give the view more room, or switch Follow off to have Size
  alone decide, 1x being 13 pixels. The text is drawn again at its new size from its outlines, not stretched.
- **Compact** tightens the space between the controls and the windows' padding, and shows each grey help note as a "(?)" mark whose
  hover has the note and its explanation, so a panel shows more at once.

The settings are the editor's own and are kept in `var/rc2k_editor_ui.toml` (`format = 1`, `scale`, `follow_height`, `compact`, and the
[tour](#the-first-run-tour)'s `tour_seen` and the [second view](#the-second-view)'s `inset`, `inset_corner` and `inset_share`, and `point_box_open`, whether the [box at the chosen road point](#the-box-at-the-chosen-point) is open, `windows_open`, the editor's windows that are open, `shelf_open`, the shelf's groups that are unfolded, `bands_open`, the bands of looks of the Item panel and the point box that are unfolded, and `last_stage_mod`, the mod the new-stage form last put a stage into):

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
windows_open = ["item", "browser", "shelf"]   # the windows left open: item, browser, shelf, help, outliner, sections, details, messages, paint, junctions, rallies, objects
shelf_open = ["Mod modes", "Workspaces", "Edit", "View", "Camera", "Stage and mod"]   # the shelf's groups left unfolded (also "Camera numbers", "Reference pictures", "Interface")
bands_open = ["line Road", "line Verge", "section Road", "box Picture turn"]   # the bands of looks left unfolded: "line" or "section" then Road, Verge, Sidewalk or Ground, and "box Picture turn"
last_stage_mod = "my-mod"    # the mod the new-stage form opens on (a mod id)
```

A file that cannot be read is refused with its reason on the Interface group, the first settings stand and the file is not written over.
The editor remembers which of its windows (the Item panel, the texture browser, the tool shelf, help, the outliner, Sections, Stage details, Messages, the paint window, the Objects window, the Item panel's Junctions row) are open and which of the shelf's groups are unfolded: they come back as they were left, each change being written at once (the second view and the overview map keep theirs the same way). A workspace put on still sets the windows it names. A file without these keys has the windows of a first run.
The other windows of the debug UI keep their own size while the editor is closed.

### Where the windows stand

The panels are opaque. At a first run (and after **Reset the windows**) no window covers another: the Tools shelf is at the left and the Item panel at the right; the Textures (or Objects) window is docked under the view between them; the **Outliner** is at the top left of the view, right of the shelf; Sections, Stage details and Rallies open **centred in the view** between the panels, beside the Outliner's column when the view is wide enough for both, each a title bar lower and to the right of the one before so that none hides another's title. The Junctions palette is not a window: it is a fold-out row of the Item panel's Point tab (the command "Junctions row" folds and opens it). **Reset the windows** (the Interface group's button, or the command palette, Ctrl+Space) puts every window back at its first place and size; a window you have moved stays where you put it otherwise.

The places are **remembered**. A window opens at those first places until you move or resize it; from then on it comes back where you left it, in this session and after a restart (the Item panel, the shelf, Textures, Objects, help, Sections, Stage details, the Outliner, Rallies, the Map window and Messages). They are kept in `var/rc2k_editor_ui.toml` as `[[window_place]]` entries (`window`, `x`, `y`, `width`, `height`, in pixels), written when you let go of the window; a file with an unknown window name, a repeated one or a figure that is not a sensible size is refused with its reason. When the display is smaller than it was, a remembered window is brought back inside it (and cut to it if larger), so it never opens off the screen. **Reset the windows** forgets every remembered place, so all the windows open at their first places again.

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
The **x** beside a saved layout takes it away (for a built-in's name, that gives the built-in back). The Sculpt tool is left out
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

The first time an editor opens (and not again while the program runs, whichever stage is opened next), three short notes appear
one at a time, each beside the control it is about with a line to it: **Fly** (the camera's keys), **Pick** (click a face; the Item
panel says what it is) and **Save** (the shelf's Save button, which puts the edits into the mod named at the foot of the shelf).
**Next** goes on (the last note's button is **Done**); the note's **x** closes it and the tour for now, and it comes back the next
time the program opens an editor; **Don't show again** (and Done, at the end) keeps `tour_seen = true` in the interface settings
above, so the tour does not come again. **Show the tour again** at the foot of the help window's list of topics (F1) brings it back
from its first note. A mod's mode (the connected rally's joins) has the same tour, since the notes are about the editor's own controls.
A copy of the game used by scripts that click in the editor should have `tour_seen = true` in that file, or the first note is in the way.

### The outliner

**F4**, or the shelf's **Outliner** button, opens one window that lists everything you have made, in groups, each with its
count in its header:

| Group | What is in it | Click | Eye |
| --- | --- | --- | --- |
| Lines | the road, wall and pole lines, with their points and the faces each made, and "not applied" for one not yet applied | chooses the line (the Lines tool comes up) and takes the camera to it | hides the faces it made |
| Objects | the objects you put (not those a line made) | picks it and takes the camera to it | hides it |
| Sections | the stage's sections | opens the Sections window on it and takes the camera to its checkpoint | none |
| Reference pictures | one per side | goes to that side's orthographic view, at the picture | the picture's own "shown" tick |
| Faces taken away | the faces you took away | picks the face (Put back, Del, brings it back) and takes the camera to it | hides its ghost |
| the mode's entries | in a mod's mode (the connected rally's joins, say), the document's entries, one group for each kind of entry that made them ("Merge corners", "Delete a face", ...) | chooses the entry (Ctrl adds) and takes the camera to its place when it names one (a place field, or a face named by its `centre x y z`) | none |

The **filter** box above the rows keeps the rows whose name has every word typed (case does not matter; a group's own name
keeps the group whole); the groups are then all unfolded and say "3 of 12". A group's header folds it, and the eye at the left of a header
hides or shows everything in the group at once. An eye shows a thing hidden by being struck out, and half open when only some of its
faces are hidden. Hiding is of the view only (it edits nothing, and is the same as H on the faces); **Alt+H** shows everything hidden.
An entry the build left out is red.

The rows are drawn through a clipper, so a document with hundreds of entries (the Wales joins have over 300) or a stage with
thousands of faces taken away is as quick as a short one. The window replaces three lists: the Lines tool's list of lines, the Entries list of a mode's
Item panel, and the "Taken away (n)" list under the Tools panel; each is now one button that opens the outliner on its group. The chosen
entry's fields, Go to and Delete stay in the Entries section. F4 is a key the editor keeps: a mod's tool or command may not take it.

### Rallies

The **Rallies** window (the shelf's Stage and mod group, or the command palette's "Rallies window"; it has no key of its own)
makes the rallies of the mod named in the shelf's Mod box (a new rally starts with the stage being edited as its first stage, once the mod holds the stage), so a stage made here can be raced in a rally without writing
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
- **Arcade level.** Three fields under the name set the rivals of the rally's arcade level: **Rivals** (1 to 89), and the **pace of the first** and **of the last** computer driver on the grid (0.6 to 1.0, the last not above the first; the pair is set together). Blank is the game's level of the rally of the first stage; a value outside its limit is shown in red with the reason, and the rally cannot be saved until it is put right. They are the `[arcade]` table of the [rally file](Mod-rallies-and-cars#arcade-the-rivals-of-the-arcade-level).
- **Remove** takes a stage out (the ones after it move up). **Delete the rally** asks first.
- **Save the rally** writes `rallies/<id>.toml` in the mod (made, with its manifest, when it is not there; a mod the editor did not make
  is asked about first, as the stage's Save does), whole or not at all. Before it, the text is read by the game's own rally reader, so
  the editor never writes a rally the game refuses (it has no count rule of its own: how few stages a rally may have is the game's reader's); the reader's reason is shown in red and the button greys out: a count the reader refuses
  (for example `a rally has 1 to 6 stages; this one has 0`), a name the menus cannot draw, a stage of the mod that is not saved in it yet, a stage of another mod that is not on.
  The game sees the file when the editor is closed.

A rally built by a course program or made of drives (the connected rally, say) is the mod author's: it is listed but not changed here.

### The next-step strip

On a stage of a mod a thin strip along the top of the view, between the shelf and the Item panel, lists the six jobs that make a stage that can be raced:
**1 Road**, **2 Details**, **3 Map**, **4 Rally**, **5 Mod on**, **6 Test drive**. Each is a button that opens the right tool or window: 1 puts the Lines tool up, 2 and 3 open
Stage details (the map is its "Make the map" button), 4 opens the Rallies window, 5 switches the mod on (when the editor is closed, as a mod the editor made is), 6 is the
[test drive](#test-drive). A job that is done is green and ticked `[x]`, and the next one that is not is blue. What counts is what is saved in the mod: a main road applied
(built), the stage's `stage.toml` setting a detail (a description with text, a length ...), the stage's own `map.sq`, a rally of the mod naming the stage, the mod on. The test
drive is never ticked: it is done each time. **Fold** shortens the strip to a line saying the next step; **Hide** takes it away. The strip's state is kept in
`var/rc2k_editor_ui.toml` (`steps_hidden`, `steps_folded` in `windows_open`); the shelf's Interface group has a **Next-step strip** tick and the command palette a
"Next-step strip" command to bring it back.

### Test drive

**Test drive** (F9, the "6 Test drive" button of the strip, or the command palette) saves the stage, closes the editor, races the stage as a time trial and opens the editor
again on it, at the camera and with the tool it had, when Escape leaves the race (Escape leaves at once, without the quit question; the undo history starts again from the
saved stage). The car starts from the checkpoint nearest where the camera looks when that is within 60 m of the road, else from the start line. The race is the
game's own on the saved files (a mod the editor made is switched on for it); it makes no record. It is refused with the reason for a stage not made yet, a mod that is
switched off (press "5 Mod on") and a course a mod's program builds.

## Opening it

In the game's menus choose Options, then "advanced": the first page's last row is "stage editor" (the builds that have no
editor have no such row). Enter (or the left or right key, or a tap) shows
the list of stages, on the screen of the replay slots: every stage at once, twenty to a page, in two columns. The
game's stages come first, each with its course number (the first digit is the rally, `41 Clocaenog centro`), then the
stages the mods in force have (`Flat (sample)`: the stage and its mod), then the targets the mods' editor modes have in their folders (`wales_fwd - Connected rally joins`: the mode and the target of its document, one for each file of the document's folder; a mod in an archive has none here, its own menus open them). "New stage" is the list's **first** row, one key press from where the list starts. A target opens the editor on that mode as the mods page does. The up and down keys, the
pad's stick and the mouse move the highlight; the page between the arrows (`2/3`: the page and how many
there are, and no more pages than the stages need) turns with the left and right keys when it is the highlighted row (the left and right keys on a stage move to the other column); the highlight goes over the empty rows of the last page; Enter, a click or the pad's confirm button opens the editor on the highlighted stage, and Escape (or "back")
leaves the list without opening it. The list opens on the page of the stage opened last: a stage of a mod too (found by its name, so a stage made or a mod switched on since does not move it), and a stage made in the editor is the one it opens on next time. The stage loads as for a
race, with its loading picture, then the editor draws it (a stage of a mod opens as the mod has it, with what was saved into it). "New stage" opens the editor on a blank flat stage, in the look of the last course of the game
opened from the list, with the panel's new stage form already open (see [New stages](#new-stages)).

Escape, or the Close button, leaves for the menus and closes the panel's window (the [debug window](The-debug-window)
stays as it was: open if it was open before the editor, closed if the editor opened it). Nothing is saved on leaving: the panel's
button saves. The car stands still, there only to show a size: the keys that fly the camera are not the car's, and it makes no sound (nor does anything else of the race) while an editor is open; the sounds come back with the next race.

## Flying

| Input | Does |
| --- | --- |
| W A S D | Fly forward, left, back, right along the way the camera looks |
| E, Q | Up, down |
| Shift | Four times faster |
| Keypad `+` and `-` | Faster, slower (5, 15, 40, 100, 300 units a second; the panel shows it) |
| Right mouse button held, mouse moved | Turn the camera |
| C, or the panel's button | Put the camera behind the car again |
| R, or the panel's button | Load the stage again now, when the panel says the scene shows edits late |

Holding a key moves the camera by the time of each frame, as the pad's stick does, and Shift counts
while it is held.

A unit is a metre of the stage.

## Views along an axis

The keypad's keys look along an axis with no perspective, as Blender's do (the mod editors have them too):

| Input | Does |
| --- | --- |
| Keypad 1, 3, 7 | Front (looking along +z, x to the right), right (looking along -x, z to the right), top (looking down, z up the picture), orthographic |
| Ctrl + keypad 1, 3, 7 | The opposite side: back, left, bottom |
| Keypad 9 | The view turned to the opposite side (a "User" view is turned half way round) |
| F3, Shift+F3 | The [second view](#the-second-view) shown or hidden; swapped with the main view |
| Keypad 5 | Perspective or orthographic, looking the same way at the middle of the picture, at the size it has |
| Wheel | Zoom about the cursor |
| Middle mouse button held, mouse moved | Drag the picture |
| W A S D | Pan (Shift: four times faster) |
| E, Q | Slide the slice of the stage that is drawn along the way the view looks (into and out of the picture) |
| Right mouse button held, mouse moved | Turn the view (it is then a "User" view) |

The shelf's "Camera" group has the same as buttons (Front, Right, Top, Back, Left, Bottom, Perspective or Orthographic, Opposite side, with the keypad key in their tooltip) for a keyboard with no keypad, and the view's name ("Top ortho", "User persp") is at the top left. The scene is drawn with the same scale at every depth, so a road is as wide at the far end of a front view as at the near one; the eye is put behind the middle of the picture by half of the draw distance and the faces within the draw distance of it are drawn (the slice, which E and Q slide). The sky behind the faces is drawn as the eye sees it, in perspective, and the distance does not fade the scene (no fog). Picking, the box, the move handle, the corner snaps and the outlines work as they do in perspective; the selection's outlines and handle are drawn through the same view.

### The second view

**F3** (or the picture's own **x**) shows a small second picture of the scene in a corner of the view: **perspective while the main
view is orthographic, and the other way round** (looking straight down from above when the main view is perspective). While a road is
drawn in the Top view it shows the road's heights and a wall's look without leaving the view. It looks at the spot the editor works at:
the chosen road point (the middle of the chosen points) in the Lines tool, else the middle of the selected faces, else what the main
view looks at; it follows the spot as the points are dragged and the selection changes. In an orthographic main view a ring marks the
spot and a line runs to where the second view's eye is. A mod's editor mode (the connected rally's joins) has it as well.

- **Drag the picture** to turn it about the spot, the **wheel** over it moves it nearer or farther (the same size on the ground an
  orthographic main view would show at that distance: the scene's perspective and orthographic views share one figure, the distance).
- **Drag the header** to another corner (a frame shows where it would dock; the picture docks in the corners of the part of the view
  between the shelf and the Item panel), **drag the small square at its free corner** to resize it, or use the header's **-** and **+**
  (a step of 0.05 of the width, between 0.15 and 0.6).
- **Swap** in the header, or **Shift+F3**, swaps the two: the main view becomes what the second one showed (its eye and direction, or its
  orthographic view at its scale) and the second shows what the main view showed. Nothing else changes.
- The picture is the scene drawn a second time from its own camera, at the screen's field of view, into a rectangle of the same shape as
  the screen; the faces, the sky and the fog are the main view's, so what is taken away, hidden or edited shows there at once. It has no
  marks or overlays (the points, outlines and reference pictures are the main view's only). Every renderer (GPU, GL ES and the software
  one) draws it the same, as a second view of the game's own, so none hides it. It costs a second pass of the scene (at 2560 by 1440 about a
  millisecond of the processor's time a frame with the GPU renderer, where the main view takes about two, and about a tenth of the
  software renderer's frame rate, since the picture is small); F3 hides it.

Whether it is shown, its corner and its size are kept in the interface settings ([above](#size-of-the-interface-and-compact-mode)), so
it comes back as it was. F3 is a key the editor keeps (and Shift+F3 with it): a mod's tool or command may not take it.

## Reference pictures

A picture can be laid on each side (front, back, right, left, top, bottom) to trace a road or a building from. The shelf's "Reference pictures" section lists every side, in any view, one fold-out each (the side the view is on comes first and opens by itself, and the others stay as they were), so that several pictures can be lined up from the perspective view too. A side's fold-out takes a picture file (a PNG, a JPEG or a PCX; a picture of more than 4096 pixels on a side is shrunk to that) typed or pasted as a path or chosen with the **Choose...** button, which opens the system's file picker (not shown where the system has none, as on the handheld). The picture is laid on the plane of that side: its middle (metres to the right and up of the view), its width in metres, its turn in degrees, its opacity and the place of its plane are set in the fold-out; "Middle at the view's" (in a view of that side) puts its middle at what the view looks at. The width, the turn, the middle and the plane are each one drag box shown with its unit ("3500.00 m", "90.0 deg"): drag it to change the figure live (0.05 m per pixel, 0.5 degree for the turn; Shift finer, Alt faster), or click it without moving (Ctrl+click works too) and type the number (Enter or Tab keeps it), and the opacity is a slider; every view shows the change at once. A picture stays where it is in the course: in the view of its side it moves and zooms with the view, and it is not shown in another side's view (or in perspective, unless the switch below asks). "Shown" hides it and "Remove" takes it off.

**Where they are kept**: a picture may hold personal things, so reference pictures are never saved inside a mod, and no path of your machine is saved in one. When a picture is loaded the editor copies it (at most 192 MB) into this machine's own folder `var/editor/reference/<mod id, or game>/<place>/`, under a safe name (letters, digits, `-`, `_` and `.`; a taken name gets a number), and the list of what lies where (`references.toml`) is saved there with the edits (Ctrl+S). The place is `stage-<id>` for a stage of the mod, `level<NN>` for an edit of a game stage and `course-<mode>-<target>` for a mode's course. To read a changed picture again, load it again; removing a picture takes its copy away. A `views.toml` found in a mod is refused (see [Mod stages](Mod-stages)): take it out of the mod's folder.

A picture is drawn one of two ways, chosen in the section. **In front of the scene** draws it over the 3D scene and under the editor's windows (an overlay in the view of its side). **Behind the faces** draws it in the 3D scene itself, as a textured polygon at the far end of the view with the depth test: the stage's faces hide it and it is seen where no face is (where the sky would be), and with the wireframe (Z) on it is seen over the faces, between the lines. **Also in perspective** lays the picture on its plane in the world (the "Plane at" field, the plane's place along the view's axis: the height of a top view's, the distance of a front view's) in the perspective views; the faces before the plane hide it, and with the wireframe on it is seen through them. The opacity counts in all of these. Both ways work with the GPU and the software renderers, and only in the editor (a race never draws them). The pictures are saved with the edits (Ctrl+S; the panel says "unsaved" while they are changed): for a stage of the game, in the edit list's folder as `srclvls/levelNN/cdat00c.views.toml`; for a stage of the mod's own, `stages/<name>/views.toml`; for the course a mod's mode builds, `editor/<mode>/<target>.views.toml`, all in the mod's folder. A picture inside the mod's folder is kept by its path relative to it; the picture files themselves are never copied or changed.

## The whole stage

M, or the panel's "The whole stage" button, swaps the scene for a view of every face of the stage at once, from
straight above and fitted to the stage's bounding box; M again (or "Back to the camera") returns to the fly camera
where it was. The game's own scene draws only the cells round the camera (its draw distance), which is far less than a
stage, so the editor draws the faces it holds itself in this view: each face a flat colour for what it is (the road
grey, the ground green, walls and fences warm, scenery dark green), lighter the higher it is, with dots for the
route's checkpoints, objects, replay cameras, lamps and sound spots, the picked and selected faces outlined in yellow
and the fly camera as a red dot with a line the way it looks. Faces taken away are not drawn. Past 70 000 faces in a frame
the scenery and then the ground are left out, and the caption at the bottom says how many were drawn.

| Input | Does |
| --- | --- |
| Left mouse button held, mouse moved | Pan |
| Left mouse click (no move) | Put the fly camera there, 8 units over the stage's ground (the heading is kept, looking down a little), and go back to the camera view; a place with no ground of the stage is refused, with the reason in the panel |
| Wheel | Zoom about the cursor |
| Right mouse button held, mouse moved | Turn and tilt (from straight above to a high slant) |
| W A S D | Pan (Shift: faster) |
| E, Q | Zoom in, out |
| Arrow keys | Turn (left, right) and tilt (up, down) |
| R | Fit the whole stage again |
| M | Back to the camera |

Picking, moving and the other editing wait for the camera.

### The map window

Shift+M, or the shelf's "Map window" button, opens a small window with the whole stage (in a mod's mode, the whole
course the mod's program built, the connected rally's included) seen from above, beside the 3D view, so that the
camera keeps working while the map is there. It is drawn in the same flat colours as the whole-stage view, once, into a
texture: it is drawn again only after the course changed and was left alone for a third of a second, so a drag does not
redraw it every frame (the log says how long a drawing took). Over it are drawn the camera as a red dot with a wedge for
the way it looks, the selected and the picked faces outlined in yellow, the Lines tool's lines (the one being edited in
orange), and the outline of the top reference picture while it is shown.

| Input | Does |
| --- | --- |
| Wheel | Zoom about the cursor (the picture is 2048 texels on its long side, so far in it is blurred) |
| Left mouse button held, mouse moved | Pan |
| Left mouse click (no move) | Move the camera over that place, as high over the ground as it was over the ground under it (kept between 2 and 150 units; 8 when it had none), with its heading and tilt kept; a place with no ground of the stage is refused, with the reason in the window |
| Double click | Put the camera 40 units behind that place (along its heading) and 24 over the ground, looking at it, and zoom the map to it (about 160 units across) |
| "Fit" | Fit the whole stage in the window again |
| Shift+M | Close it (the window's own close button too) |

The window is moved by its title bar and resized by its corner like the others, and stays inside the display. Whether it
is open is kept between runs in `var/rc2k_editor_map.toml`, its place and size in the debug UI's own settings.

### Gamepad

With a gamepad connected a cross is drawn at the middle of the screen: it is the cursor.

| Pad | Does |
| --- | --- |
| Left stick | Fly forward / back and sideways |
| Right stick | Turn the camera |
| Right / left trigger | Up / down |
| A | Pick the face (in the corner mode, the corner; with the new-face or wall tool, the corner or point) under the cross |
| X | The next face under the cross |
| B | Take the face away, or put it back |
| Y | Switches between moving faces and one corner (like Tab); with the new-face or wall tool, makes the face or the wall of the corners or points picked |
| Left / right shoulder | Undo / redo |
| D-pad | Nudge the selection: left / right along x, up / down along z |
| Left / right stick press | Nudge down / up (y) |
| Back | The next flying speed |
| Start | Save into the mod |
| Back and Start together | Close |

The panel has the same list under "Keys and gamepad".

## Picking

A left click selects the face under the cursor, outlined in yellow in the scene. The panel says
what it is, in words:

- the stage and the face's number in the stage's course file ([Course files](Course-files));
- what it is: **road**, **ground**, **wall**, **fence**, **scenery surface**, **object** (with its
  slot), a route checkpoint, a replay camera, a lamp or a sound spot;
- its type byte, its texture (and the second texture over it), its switches and the surface kinds
  its texture has (tarmac, gravel, grass ...).

The words are a reading of the bits, not the game's own classes: a face with the wall switches is a
wall; one the car does not drive on is a fence when it stands upright and scenery otherwise; one it
drives on is a road where its texture's surface is a hard one (tarmac, gravel, dust, cattle grid)
and ground elsewhere.

Several faces may lie along the line of sight: Alt+click again at the same place (or the panel's button) steps to the next one,
farther along it. Objects are picked within a small sphere about where they stand. Shift+click adds
the face under the cursor to the selection (or takes it out again): the move tool moves all of the
selected faces.

## Taking faces away

Delete, or the panel's "Take away" button, takes the picked face away: it disappears from the
stage at once and is drawn as a faint blue wireframe, a ghost, which can be clicked and put back
with the same key or button. The ghosts can be hidden with the checkbox. Ctrl+Z undoes and Ctrl+Y
redoes, any number of steps.

Drawn faces (ground, road, walls, fences) and **objects** (the signs, trees and the like that stand
on the stage: their marker) are taken away. Checkpoints, cameras, lamps and sound spots are picked and
described, and can be moved (a marker has one point), but not taken away: the route and the replay
cameras depend on them. A drawn face goes at once; an object goes when the scene is made again (see
"The scene made again" below), because the game makes its objects as the stage loads. A face the
editor added is not taken away but deleted: it is gone from the list, and undo brings it back.

## Moving

The move tool moves the points of what is chosen. The course's points are **shared**: a point is a
place that the faces which meet at it all use, so moving a face moves its corners, and every other
face that has one of those corners goes with them. The panel counts those faces and lists their numbers
("faces that follow"), and they are outlined in orange in the scene, so nothing moves without
being shown. (A ground point raised raises all the ground that meets at it: that is how the course is
built, one point for the faces that meet there. A corner a face shares with others cannot be moved for that
face alone.)

- **Faces selected** (default; Tab switches between this and one corner): all the corner points of the selected faces move together. The
  handle sits at the middle of the box they fill.
- **One corner**: pick a face, then one of its corners (click the small square at the corner). Only that point moves, and with it every face that uses it.

The handle has three axes, red x, green y (up) and blue z. Drag an axis with the left mouse button:
the points follow the mouse along it as you drag, as the line of sight allows (an axis that points
at the camera cannot be dragged: turn the view); letting go makes the drag one step. Escape or the
right button gives a drag up. "Snap drags to the step" rounds a drag to a multiple of the step.

For exact moves, the arrow keys nudge by the **step** (the panel's field, in units, 0.5 at first):
Left / Right along x, Down / Up along z, Page Down / Page Up along y; Shift makes it ten steps (the
status bar and F1 tell the keys; the Move tool's section holds the step and the snap). The directions are the course's own axes, the
panel shows the place of the point (x, y up, z). Each nudge is one step, and Ctrl+Z / Ctrl+Y undo
and redo moves with the rest. A point moved back to where the stage has it leaves the list.

A face moved a whole cell (32 units) or more is drawn from its new cell once the scene has been
made again (see below): the editor does that by itself a moment after the last edit, so the face is
shown right in the editor too, and saved and raced the stage rebuilds its cells from the moved points.

## The command palette and the right-click menu

Every action of the editor (a button of the shelf or the Item panel, a key) is one entry of a single table of
commands, with its label, its key and its group written once: the shelf's and the panels' buttons, the help's
Commands topic, the palette and the right-click menu all read that table, so a label or a key cannot differ between
them. Whether a command can be done now is decided by the rules that grey the buttons; a command that cannot be done
says why instead of failing after the click.

**The command palette (Ctrl+Space).** Ctrl+Space opens a box to type in, over the view (Ctrl+Space is not a key a
[mod](Program-editor-modes) can take). Type a few letters of what you want ("mirr", "wall", "light"): every command
whose label has the letters (a word of the label beginning with them first, then the inside of a word, then the
letters in order with gaps; the group's name counts too, and every word typed must match) is listed, best first,
those that can be done before equal ones that cannot. Up and Down choose (wrapping round), Enter does the chosen
command, Escape closes it. A command that cannot be done now is greyed with the reason in red (Enter on it puts the
reason in the status line and leaves the palette open). The open [mod mode](Program-editor-modes)'s tools and commands
are listed after the editor's own, in the group of the mode's name, with their keys and their own greying rule (the
connected rally's join editor is one: its commands are in the palette and the menu). Paint mode and the eyedropper
are held keys, so the palette lists them (with the key) but cannot do them. The palette also opens the windows (Stage details, Sections, Outliner, Messages, New stage, Rallies, Textures, Objects), folds the Junctions row, puts the windows back at their first places (Reset the windows), makes the stage's map, applies the line being edited, and sets what the Lines tool's next click starts (the road, a wall, poles).

**The right-click menu.** A right click in the view that does not move the mouse opens a menu at the cursor for the
selection. The right button held and moved is the camera's turn, so the two are told apart by the travel:
a press that stays within 4 pixels of where it went down (at the usual 13-pixel text; the reach grows with the text
size) is a click; one that goes farther is a turn for good, even if the mouse comes back. The menu's first line says
what is picked ("3 faces picked"); then Take away (Delete in a mod mode that deletes; Put back for faces already
away), Hide, Copy picture, Lay the picture from above, Light - and Light +, Wall line from these faces (which also puts
the Lines tool up so the new line is seen), Frame the picked face and Select nothing, then the open mode's commands.
Each shows its key at the right; a command that cannot be done is greyed with its reason in red. With the Move tool a
right click on a face that is not selected picks it first (as Blender does); on a selected face or on nothing the
selection stays. The menu closes with a click elsewhere or Escape. It does not open while a grab, a turn, a box, a
drag or a stroke is on (the right button cancels those), nor over the editor's windows, nor in the
whole-stage view.

**Every command.** The table (the same one the help's Commands topic shows):

**File**

| Command | Key | Does |
| --- | --- | --- |
| Save | Ctrl+S | saves the edits (and the mod's document) |
| Undo | Ctrl+Z | takes the last step back (a new face is taken away whole) |
| Redo | Ctrl+Y | puts the step back (Ctrl+Shift+Z does too) |
| Help | F1 | opens the help |
| Close the editor |  | closes the editor (it asks about edits not saved); Esc lets go first |
| Test drive | F9 | saves, then races the stage as a time trial from the checkpoint nearest the camera (the start line when the camera is away from the road); Esc comes back to the editor |
| Make the stage's map |  | draws the stage from above as the game's maps are drawn and shows it (the stage must be saved to write it) |

**Tools**

| Command | Key | Does |
| --- | --- | --- |
| Move tool | 1 | pick, move and dress faces and corners |
| New face tool | 2 | click corners to make a face |
| New object tool | 3 | puts objects on the ground |
| Lines tool | 4 | walls, fences, poles and roads drawn as lines |
| Apply the line |  | builds the line being edited (the Lines tool; Enter does it in the view) |
| Next line is the road |  | the Lines tool is up and the next click starts the road line |
| Next line is a wall |  | the Lines tool is up and the next click starts a wall line |
| Next line is poles |  | the Lines tool is up and the next click starts a row of poles |
| Next line is a stream |  | the Lines tool is up and the next click starts a stream line (a channel cut into the ground and laid with water) |
| Sculpt tool | 5 | raises and lowers the ground |

**Edit**

| Command | Key | Does |
| --- | --- | --- |
| Take away | Del | takes the picked faces away, again puts them back (a mode that deletes: deletes) |
| Hide | H | hides the picked faces in the view only |
| Show hidden | Alt+H | shows the hidden faces again |
| Select nothing | Alt+A | lets go of everything picked |
| Pick faces or corners | Tab | switches between picking faces and corners |
| Grab with the mouse | G | moves the selection with the mouse (X, Y, Z lock an axis, again its plane; type a distance; a click keeps it); in the Lines tool, the chosen points (Y raises or lowers a road there) |
| Merge corners | Ctrl+J | merges the picked corners (a menu: at first, last, middle) |
| Merge in pairs | Ctrl+Shift+J | merges two rows of picked corners in pairs (a menu) |
| Collapse the faces |  | collapses the shorter edges of a strip of picked faces |
| Copy picture | Ctrl+T | the face clicked last gives its picture to the other selected faces |
| Wall line from these faces |  | starts a wall line through the picked faces' corners at the foot |
| Join these lines |  | joins the line being edited with the line of its kind whose end meets one of its ends (within 1 m) into one line |
| Reverse the race direction |  | turns the main road line round: its last point becomes its first, so the start and the finish swap (the route, splits, checkpoints and cameras follow on the next Apply; the main road only) |
| Paint mode | X | hold it and sweep the left button over faces to give them the chosen picture, look or light |
| Eyedropper | I | hold it and click a face to take its look; the clicks after give it (Esc puts it down) |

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
| The whole stage | M | every face at once from above (editing waits for the camera) |
| Map window | Shift+M | a small map of the stage in a window |

**Camera**

| Command | Key | Does |
| --- | --- | --- |
| Frame the picked face | F | the camera in front of the picked face |
| Show the problem | Shift+P | the camera at the place a refused road line is at fault |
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
| Junctions row |  | opens or folds the row of the Item panel's Point tab that places a T, a crossroads, a square corner or a bend on the chosen road point |
| New stage window |  | shows or hides the window that makes a new stage of a mod from the stage open |
| Reset the windows |  | puts every window back at its first place and size (none covers another), as on a first run |
| Objects window |  | shows or hides the window of objects to put down (a filter and groups: this stage's, trees, buildings, signs, people) |
| Next-step strip |  | shows or hides the strip along the top of the view: road, details, map, rally, mod on, test drive |

**Interface**

| Command | Key | Does |
| --- | --- | --- |
| Bigger interface | Ctrl+= | the editor's text and windows one step bigger (Ctrl+keypad + too) |
| Smaller interface | Ctrl+- | the editor's text and windows one step smaller (Ctrl+keypad - too) |
| Interface at its usual size | Ctrl+0 | puts the interface scale back |

## Blender-style keys

The same words and keys as the join editor's.

| Key | Does |
| --- | --- |
| Ctrl+Space | Opens the command palette (see [The command palette and the right-click menu](#the-command-palette-and-the-right-click-menu)) |
| Right click (the mouse not moved) | Opens the menu of the selection's commands at the cursor; with the mouse moved the right button turns the camera |
| F5, F6, F7, F8 | Put on the workspace on that key (Dress, Road, Check at first; see [Workspaces](#workspaces)) |
| Ctrl+plus, Ctrl+minus, Ctrl+0 | The size of the editor's text and windows, and back to 1x (see [Size of the interface](#size-of-the-interface-and-compact-mode)) |
| Tab | Switches between picking faces and picking corners; the mode is shown at the top right of the screen |
| Esc (with nothing selected), the Close button, the window's own close, Back and Start together | Close the editor (the window's close then leaves the program too); with edits not saved, a small question asks first: Save (saves, then closes), Don't save (closes) or Cancel (stays; Esc is Cancel) |
| Mouse wheel | Moves the camera forward and back along the view, a step a notch scaled by the flying speed |
| Drag, Shift+drag, Ctrl+drag | A box: chooses the faces (corners) inside it that are not hidden; Shift adds, Ctrl takes away |
| Click, Shift+click | Pick; Shift adds to the selection. Picking corners, a click takes the nearest corner of the face under the mouse |
| Ctrl+click, Shift+Ctrl+click | Pick the row of faces (corners) from the one picked to the one clicked, over shared edges; Shift adds it to the picks |
| G | Grabs the selection (the faces, or the corner) and moves it with the mouse, on a plane facing the camera |
| X, Y, Z (while grabbing) | Lock the grab to that axis; the same key again lets it go |
| Click or Enter (while grabbing) | Keeps the move: one step of the session, with undo |
| Escape or right click (while grabbing) | Cancels the move |
| H, Alt+H | Hide the picked faces from view (nothing is edited, so nothing is saved); show them again. A hidden face is not picked by a click, a box or Alt+click, nor by the tools that click on faces (new face and wall corners, placing the car): the point of hiding is to pick what is behind it. They are picked again once shown |
| Z | Shows or hides the wireframe: the outlines of the faces within about 70 m of the camera (the faces taken away and the hidden ones are left out); drawn under the editor's windows, and not while the stage is loading again; also a checkbox in the panel |
| V | Shows or hides the gaps in red: stretches of a face's edge that no other face covers, so the sky may show (an edge is covered by a flat face next to it, even one that leaves it steeply or is narrow, and by one lying over or under it within 1.5 m, which hides it from above; a slit, a hole and a face further away than that are marked); drawn under the windows too; also a checkbox in the panel |
| B | Shows or hides the overlaps in magenta: faces lying on top of each other (the upper one filled, both outlined), which flicker in the game where they come close to each other (see Overlaps below); drawn under the windows too; also a checkbox in the panel, with the count of pairs over the whole stage, "Prev" and "Next" (also the comma and period keys, while the overlaps are shown) that put the camera at a pair and mark it in white, and "Pick overlapping faces" |
| O | Shows or hides the overlays the open mod mode draws in the view (only while a mode that offers some is open; the tool shelf's View group lists them, each with a box of its own) |
| Alt+click (again at the same place) | Picks the next face under the cursor |
| N, T, F1 | Show or hide the Item panel, the tool shelf, the help window |
| Ctrl+Y, Ctrl+Shift+Z | Redo |
| Escape | Lets go of a box, a turn, a grab, a drag, a place mode, the line being edited; then, with faces or corners selected, the selection (the status line says Escape again closes the editor); with nothing selected it closes the editor |
| [ and ] | With the Move tool: darkens / lightens the picked corners (or the corners of the selected faces) by the step |
| L, Shift+L | With the Move tool: lays the picture from above / along the longest edge (the Picture section's buttons) |
| , and . | With the Move tool: turns the picture left / right (while the overlaps are shown they jump to the previous and next overlap instead) |
| Ctrl+, and Ctrl+. | With the Move tool: repeats the picture half as often / twice as often |
| Ctrl+arrows | With the Move tool: shifts the picture's window by a quarter |
| F | With the Move tool: puts the camera in front of the picked face |
| Alt+A | Lets go of the selection |
| 1, 2, 3, 4, 5 | The Move, New face, New object, Lines and Sculpt tools; Enter makes the new face (with the Lines tool it applies the line) |
| R, then the mouse | With the New object tool: turns the object to put down (the mouse to the right turns it clockwise, half a degree a pixel); type degrees (digits, minus, point; Backspace), Enter or a click keeps the turn, Escape or the right button gives it back. With objects selected (any other tool): the same turn for the selected objects, a blue ghost showing the turn |
| Shift + wheel | With the New object tool: turns the object to put down 15 degrees a notch. With objects selected: turns them, each 15 degrees a notch from where it stands, as one undo step |
| Ctrl+J | Opens the merge menu at the mouse, once two corners are picked |
| Ctrl+Shift+J | Opens the menu that merges two rows of picked corners in pairs (see Merging in pairs) |
| Ctrl+T | The face picked last (the one clicked last) gives its own picture to the other selected faces (a picture over theirs stays); also the "Picture from the picked face" button of the Edit section. One undo step. The same gift as the eyedropper's with only the picture ticked |
| Hold X, left button | Paint mode: sweep over faces to give them the chosen picture, the taken look or a step of light (see Painting and the eyedropper) |
| Hold I, click | The eyedropper: takes the look of the face clicked; the clicks after it give the look (Esc puts it down) |

### Gaps

A flat face's edge is covered when a flat face lies within a quarter of a metre of a point 0.3 m outside it, or when a wall goes down from the edge (an upright face with an edge along the edge's line, within a quarter of a metre, that reaches at least 0.3 m lower; a face that only lies near it does not close it); an upright face (a wall, a fence) is only looked at along its foot, which is covered by any face under it. The red stretches are found within 60 m of the camera and found again after every edit (and when the camera has moved 12 m), not every frame.

### Overlaps

Two drawn faces overlap when they face the same way, every corner of each lies within 5 cm of the other's plane (so they are nearly in one plane, at an angle of no more than about 11 degrees), and the part of the plane they share is at least a tenth of a square metre (a sliver along a shared edge is not counted); a quad is taken as its two triangles, and faces back to back (the two sides of a fence) are not looked at, as one of them is always culled. The game draws faces with a depth test, so two faces that close fight over each pixel, and which one shows can change with the camera. The pairs are found over the whole stage and found again after every edit while the overlay is on (the faces taken away and the hidden ones are left out); the ones within 90 m of the camera are drawn. "Pick overlapping faces" selects the upper face of every pair (the one with the higher number; the lower of a pair stays unless it is the upper of another), so that Delete takes them away in one undo step (while a mod's mode is open, at most 96 at a time, the most its program takes in one deletion: press the button again once they are gone). It works the same in a mod's mode and on a course a program built, which are the same image of faces.

### Corners at one place

A place is picked once, however it is picked (a click, a box, a mod's command): points within a millimetre of each other are one place and one pick (so a point that several faces share is one pick), while points a few millimetres apart, as the two sides of a crack, are two places to merge. Where faces keep their own points at one spot, G moves every point within 2 cm of a picked place along with it, and the merge counts the place once (two corners already at one place are refused). The picks are numbered in the order they were made, one number to a place, and are dropped when a merge is made or the document of a mod's mode changes (undone, redone, reverted).

### Merging corners

With corners being picked, click the first corner, then Shift+click the second; both are marked on screen
and numbered 1 and 2 (a plain click picks that corner alone, Shift+click adds more corners, numbered on). Ctrl+J opens a small menu at the mouse: "At first" (the corner picked first), "At last" (the one picked last) and
"At middle" (the centre of the corners picked; halfway for two) say where the merged corner goes. Escape or a click outside closes it. The choice is one step of the session
(one undo): all the points move to the merged place, and every face that uses either of them follows, so the faces meet
exactly there. (The points stay points of the course, at one place.) When all the corners are on upright faces
and are the ends of their vertical edges (the end edges of walls), the whole edges are merged: tops together and feet
together, whichever of their corners were picked. Corners that are one point are refused, with the reason.

### Merging in pairs and collapsing a strip

A leftover strip of faces between two rows of corners is taken away in one step instead of one Ctrl+J for each pair. *Merge in pairs* (Ctrl+Shift+J, or the button of the Edit section): pick the corners of both rows (a box does it; the order does not matter, the corner picked first says which row is "first") and choose "Onto the row picked first", "Onto the row picked second" or "To the middle": each corner of the first row meets the corner of the other row nearest it along the rows, and the faces left with no area are taken away, all one undo step. The rows must be of the same number of corners (an even number, four or more) and each corner's partner must be its nearest in the other row; otherwise the merge is refused with the reason. *Collapse the faces* (the button; the strip of faces picked first): each of the strip's shorter edges collapses ("Onto the top", "Onto the bottom" or "To the middle" of the edge) and the strip's faces are taken away, the faces beside it kept joined. The faces must be one strip (a face whose sides are as long as each other, or faces that do not close together, are refused). While the mouse is on the button or on a menu entry the pairs that would meet are drawn as lines in the view. In a mod's mode (the connected rally's join editor) the same buttons and keys make *Merge corners* and *Delete a face* entries of the document (as many pairs as the call's 64 queries allow (about 29 pairs)).

## Adding faces

The tools on the shelf (keys 1, 2) choose what a click in the scene does: **Move** (picking and moving, as above)
and **New face**, which picks on the stage's drawn faces, nearest first (a face taken
away is not picked), and shows what is picked in green. Walls are made with the [Lines](#lines) tool.

- **New face**: click for each corner in turn, round the edge: a triangle (three corners) or a quad
  (four); a click on the first corner again closes the face and makes it (a corner already in the face
  is refused, with the reason). A corner within a unit of a point the stage already has joins that point, so the new face meets
  its neighbours exactly; else a new point is made at the place clicked. "Make the face" adds it. A flat face
  is turned to face up (the game's own ground faces wind that way). The first face selected lends its
  light bytes; the rest of its look is the "new faces" look below.
  A texture clicked in the list while the New face tool is up is always the one new faces get, also when the stage's table lacks it
  (it is added to the table; select no face first).

**The light of corners.** Each drawn face keeps a light for each of its four corners (0 dark to 255 full): the shade the corner is drawn
with, which is how the stages' ground is shaded at the foot of walls and hills. The Item panel's "Light" section sets the light of the
corners picked (Tab picks corners; with faces selected, every corner of them) to a value (the slider, which sets it when it is let go; keys [ and ] darken and lighten), or darkens or lightens
it by a step (Darken, Lighten). A corner is a point, and every face that uses the point takes the change at its own corner there
(the front light; the back light of a face drawn from both sides is not changed), so the shade stays even across the faces that meet;
the section says the light the corners have now, or "mixed" with the least and the greatest. One press is one step of undo. The lights
are saved in the edit list as `[[light]]` tables, one for each face (`face`, `from`: the four lights the file has, `to`: the four it
gets), checked against the file as a look is; a list without any is read as one with none. In a mod's mode that builds the course the mode has its own
entry kind (see [Mod programs](Connected-rally-internals#the-connected-rallys-join-editor)) and the panel here refuses, saying so.

**In a mod's mode every tool works.** In a course a mod's program builds (the connected rally's join editor) the tools of the stage editor all work as in a stage, and each of them is kept as entries of the mode's document instead of the stage's edit list: moving faces and single corners (with the arrow keys, the handle, G or the coordinates), Del, Ctrl+J, Ctrl+T, the texture list, the switches, the Light section, the picture over a face, New face, the Lines tool (walls too), and New object (an object put; an object moved, turned or deleted as any face is, by picking it). A tool's step is one step of undo (two when one move takes faces and objects together). [Mod programs](Connected-rally-internals#the-connected-rallys-join-editor) has the entries.

New faces and walls look like **the new faces' look**: a texture (clicked in [the texture browser](#the-texture-browser)), a type byte and switches.
"Copy the picked face's look" takes all three from the face picked; a texture clicked in the browser, or "Use for new
faces" under it, sets the texture. The panel names the texture's surface. A face or wall cannot be made before a
texture is chosen. What was made is selected, and one undo takes a face or wall away again whole
(its points, faces and the ground's wall bits together). The new points and faces are numbered after the
stage file's own, which the edit list keeps (see "The edit list").

## New objects

The **New object** tool (key 3) puts a new object (a tree, a post, a bale, a sign ...) on the ground. The **Objects window** lists **the
objects of every stage of the game**; it is built like the Textures window and docked under the view in the same place (the shelf's **Objects** button, the command palette's "Objects window" or the Item panel's button open and close it; it is shown while the New object tool, or a line of poles, is up). The first time the tool is up the editor reads the game's stages' tables of objects and the
models, a few every frame ("Reading the game's stages: 12 of 70"), and then each kind of object has a cell with **a small picture of
its model** (drawn as the game draws it, from the pictures of a stage that has it; it may take a few moments for all the pictures to appear)
and its name under it (its kind, the number of its model's file, [Object files](Object-files): the game's
data has no names for them; a model a mod adds shows its title). A **Filter** field narrows the cells by name, group or the stages that have the object, and the tabs choose what is listed: **This stage's** (first: the kinds the stage being edited has), **All**, and the groups **Trees**, **Buildings**, **Signs**, **People** and **Others**. The game does not say what an object is, so the groups are told by the shape of the model (its size and its number of faces): a tree or bush is the crossed planes of leaves, a sign is a narrow board about a metre high with a few faces, a person is a narrow upright figure and a crowd a long low strip as high as one, a building has many faces and is wide and high; what fits none (poles, fences, cones, walls) is in Others. Hovering a cell says how large the model is, which group it is in, which stages have it, which of the stage's own objects it is
(with right-click: the camera flies to one the stage has, a little way from it, about its size away, looking a little down; each click shows the next one of the kind) and the stage whose pictures draw it. An object whose picture the game does not have (object 487 asks for a picture no file holds) is drawn white, as the game draws it. The few objects of the game's files that cannot be read (a damaged stage, a model that is not there) are named once in the Messages window when the list is complete, not on every opening.

Choose an object, set the turn and click the ground: the object stands where the click met the face (the face under the click is the
ground it stands on), turned as set, and is picked. **The turn** is the slider (degrees), or **R**: the object is turned by the mouse
as Blender's rotate does (half a degree a pixel; type degrees and the typed number takes over; **Enter** or a click keeps it, **Escape**
or the right button gives back what it was), or **Shift and the wheel**, 15 degrees a notch. (The bracket keys the tool had are gone:
they are not on every keyboard.) One undo takes the object away, and it is shown in the scene when the course is made again.

**The preview.** While the tool is up and an object is chosen, the object is drawn as a blue ghost on the ground under the mouse, turned as set (the slider, R, Shift and the wheel turn the ghost), so that a click puts it where and as it is seen. The ghost is the model's shape, not its pictures.

**Objects already there.** The objects the stage has and those just put are edited like any other part of the course: with the Move tool a click picks an object (a marker is met before the ground it stands on; Alt+click, or "Next face under cursor", the next one under the cursor), and then
**G** (the mouse), the arrow keys and the handle move it, **Delete** takes it away, and the Item panel shows "*n* object(s) selected" with a **turn** slider (the turn is made when the slider is let go), -15 and +15 buttons and "Turn with the mouse (R)"; **R** and **Shift and the wheel** turn the selected objects as they turn the tool's. Each is one step of undo. A stage's own object that is turned is taken away and put again, turned, at the end of the course (the edit list holds the usual `remove` and `add_face` entries).

**Object properties.** With the New object tool up and an object chosen in its list, or with an object selected on the course, the Item panel has an "Object properties" section: what the object's kind does when a car hits it, by name (see [Object files](Object-files#what-a-kinds-record-does)): *Hit* (none, solid, shakes, falls, rises, touches, flashes), *Reach* (centre: only the place the object stands on is tried against the car, outline: every point of its model), *Sound* (0 to 11) and *Drawn to* (the distance in units, 0 for always). For one of the game's own objects they are only shown, with a note that they belong to the game: the table is the game's, one for the whole game, so a stage cannot give an object a record of its own. For a model a mod adds (the mod being a folder, not an archive) they are edited there: each change is one step of undo (Ctrl+Z, Ctrl+Y), the model's entry in the mod's `assets.toml` is written when the edits are saved (Ctrl+S), and the race uses the new values the next time the game starts a race after the editor is closed. The mod's `assets.toml` is read and written as a table, so comments in it are not kept.

How the stage draws it. A stage's table of objects has 54 slots (2 to 55); each holds the kind of the objects that stand as that slot,
and the stage's picture lists give the pictures the models name by a texture kind. An object of a kind the stage's table already holds
stands as that slot. An object of another kind **takes a free slot** (one that holds no kind, else one nothing on the course stands
as) and the table is set so; the places of the stage's picture lists the model names by texture kind that the stage leaves empty are given the pictures
of the stage the object is from, and a place the stage has a picture in keeps it (the object is then drawn in the stage's own look: the
message says which). A model that names a texture kind no list gives a picture (a lorry's kind 144 has no place in the lists and no fixed picture; a house's kind 107 has a place the source stage leaves empty) is drawn with the picture of the same number (`TX0144`), so the stage loads that picture as an `[[object_picture]]` entry: the object is drawn textured in the editor, in the thumbnail and in the race. **The limit**: the table has 54 slots; when objects stand as all of them the tool refuses with that reason ("take
away the objects of one kind first"). The models also have to fit the game's room for objects when the stage loads, as every
stage's do.

It is saved in the edit list as an `[[add_face]]` with a `marker` (below) and, for the table, `[[object_slot]]` (`slot`, `kind`) and
`[[object_skin]]` (`texture_kind`, `picture`) and `[[object_picture]]` (`picture`) entries (below), one step of undo with the object. The stage of a mod saves the same two
tables in its extended course file (`OBJS` and `SKIN`: [Course files](Course-files#the-extended-course-format)).

## Lines

The **Lines** tool (key 4, in the Tools window; it works in any stage and while a mod's mode is open, as the other tools do: in a course a mod's program builds, Apply lays the fence's faces, the ground it cuts and the poles as entries of the mode's document, building again takes the line's earlier entries away first, one Ctrl+Z takes it all back, and the line itself is kept with the document, in the mod's `programs/lines/<target>.toml`, with a mark of each entry it made, so after a restart it is edited and applied again, replacing its own entries; a fence that snaps to the ground's corners lays only the faces beside the edges it runs along, the same but for the wall bits, and cuts nothing) lays
a line of points on the ground and builds a wall (a fence, a wall, stands or a tree wall), a row of objects (poles) or a **stream** along it (see [The stream line](#the-stream-line)).

- **Laying a line.** Click the ground: the first click starts a line (a wall; choose "poles" or "streams" under "The next click starts:" first for a row of objects or a stream),
  each next click adds a point at its end. A click on the line's curve puts a point into it, there. Drag a point to move it
  (the others chosen move with it); Shift+click chooses several, a drag over empty ground is a box that chooses the points in it,
  **G** grabs the chosen points (see below), **Delete** takes the chosen points away, Escape lets go (a drag, the points, the line, then the tool). A point may be a **corner** or a
  **curve** (the line curves through it: a centripetal Catmull-Rom curve, worked out the same on every machine), and its height follows the ground
  unless a **fixed height** is typed for it (between two fixed heights the line slopes). The yellow line is the one being edited; its points are numbered; the other lines are light blue with a dark edge, so they show over a pale reference picture too.
- **Grabbing points with G.** With one point or several chosen (clicked or box-chosen), **G** grabs them as it grabs faces in the Move tool: they follow the mouse over the ground (the level plane through the first point), and a click or **Enter** keeps the move as one step of undo, **Escape** or a right click gives it back. **X**, **Y** and **Z** lock the move to that world axis (**Y** is up, so the height); the same key again, or **Shift** and the key, locks it to the plane without that axis (**Shift+Y** is the ground plane), and a third press lets the lock go. The axis is drawn through the point in red (x), green (y) or blue (z) while it is locked. With an axis locked, a **typed number** is the exact distance along it in metres (digits, a minus first, a point; **Backspace** takes the last back): "G Y 2 Enter" lifts the points 2 m. **Ctrl** (or the Snap switch) rounds the move to the step. The status bar names the move ("G: Y +1.25 m"). A move up or down sets each point's **fixed height** (the shown height plus the move; for a road, within the heights a road may have; a point that had none becomes a **bump**, see Heights), so Y is the way to raise or lower a road at a point, and points chosen together and lifted make a raised stretch; a move along the ground keeps the height rule the drag has. A tied line's points are the road's and are not grabbed. With the road's **Preview before Apply** on, the preview follows the grab.
- **Not in real time.** Nothing is built while the line is edited. **Apply** (the button or Enter) builds the line's faces and replaces
  the ones it made before, as one undo step; a line "(not applied)" is of older points or settings than its faces. Ctrl+Z undoes the
  points' edits one by one as well.
- **A wall** is made as a **Fence** (thin: one face seen from both sides, 1.5 m high), a **Wall** (a block 2 m high and 0.4 m thick,
  centred on the line), **Stands** (a tall block, 3 m high and 4 m thick, standing all to the right of the line) or a **Tree wall** (thin,
  three metres a layer, the layers piled up like the game's tree walls with pictures of the texture browser's Trees list that the stage has,
  the chosen texture first when it is one of them; refused when the stage has none): the four buttons at the top of a wall's panel set the
  height, thickness, stands and layers, and the picture, "Solid" and the snapping stay; each setting can then be changed.
  It has a picture (a texture of the stage: click one in the Textures window, the same list of pictures, favourites and
  collections the faces use, and the wall takes it; or press "Pick..." beside the picture and click one; the number field stays), a height, a post spacing (the length of a piece of wall between posts, the picture repeating on each) and "Solid".
  **Thickness** (metres): 0 makes one thin face seen from both sides; above 0 the wall is a solid block that thick, with a top and closed ends;
  at a bend the two pieces meet cleanly (a bend too sharp for the thickness, or a path that turns back on itself, is refused with the reason).
  **Limits of the numbers**: what is typed in a line's panel is clamped to the limits the edit list's loader holds, so the editor never saves a value its own loader refuses: height 1 mm to 20 m, a layer's height 1 mm to 20 m, post or pole spacing 0.5 m to 200 m, thickness 0 to 20 m, a pole's offset 100 m either side, the snap's reach 0.1 m to 20 m, and a tie's "From" and "To" (along the road, at least 1 m apart, at most 100 km) and "From the road's edge" (0 to 100 m). A file (`lines.toml`, the edit list) with a number past them is refused when read, with the number and its limit.
  **Stands** says where the block is in relation to the line as it was clicked, first to last: centred on the line, to its left or to its
  right, shown by a small picture (the arrow is the line walked, the grey block beside it); to one side, the block's inner face is on the
  line, so the ground's wall bits, which are on the line's edges, are where the car meets the wall's face (not inside the block).
  **Sides** and **Top** are two pictures, each with its thumbnail, a "Pick..." button and a number field: the top is "like the
  sides" until one is chosen (the **Top like the sides** button, greyed while it is so, takes the top's own picture away again); a texture clicked in the list does not change a thick wall, it goes to the sides or the top with their "Pick..." buttons.
  **Layers**: the wall's height is its first layer's; "Add a layer" puts a layer with its own height and
  picture above it (up to four layers), and "Take the layers from the picked wall" (select a face of a wall of the stage with the Move
  tool first; Thickness goes to 0, a wall of the game being thin) copies the height, picture and flags of that face's layer and of the
  layers standing on it or under it (a canopy that leans over is not copied).
- **Wall presets and columns.** A **Wall looks** section at the top of a wall's panel (open at first) lays a whole look on the wall line in one click.
  Each look is a row: a **picture** (the first column's pictures of its layers piled up, as tall as the layers are) with its whole name beside it; hover for the layers, columns and post spacing, click to lay it. With no wall line yet (new lines are walls) the section is there too, under "No lines yet.": a look chosen then is the next wall line's ("Next wall: ..."). The look chosen last has a yellow rim and **starts the next wall line** (kept while the program runs; skipped when the stage lacks one of its pictures, which only a click adds). The settings by hand (Make it, pictures, height, columns, thickness, snap) are under **Customise the wall**, closed at first. *Ready-made* are the game's own, grouped by what they look like: **Fences** (Wooden fence, Wire fence), **Stone walls** (Stone wall, Stone wall
  block), **Hedges** (hedge, low hedge, mixed hedge, hedge block) and **Tree walls** (pine wall, dense pine wall, spruce wall, low spruce wall,
  spruce wall with a white foot, tall spruce wall), each with the heights, the pictures and the repeat of them along the wall that the game's stages
  give it; the tooltip of each says its layers, columns, post spacing and whether it is a thin wall or a block. Each is laid with the make it needs: a
  thin wall (one face seen from both sides, its layers piled up) or, for the stone wall block and the hedge block, a block. *Yours* are the looks you saved: type a name and press
  **From this wall** (the wall line's settings as they are) or **From picked faces** (select a wall's faces with the Move tool: one stack of
  faces, or up to four stacks side by side along the wall; the layers, their pictures and how each picture lies are read from the faces, with
  the post spacing, thickness and "Solid" of the line), and the look is kept; each of yours has **Rename** and **Delete** (asked first).
  A preset holds the whole look: the make, each layer's height, the **pictures along the wall** (a pattern of 1 to 4 **columns**: the first piece
  between posts takes the first column's pictures, the next the second's, and so on round again, in every layer; a thick wall's sides and end
  caps take their piece's column too), how each picture lies (its **order**, 0 to 7: the turn and flip on the face, set with the slider under each
  picture), the picture of a block's top, the post spacing, the thickness, which side a block stands on and "Solid". A preset names its
  pictures by what they are (the game's texture number: the picture's number times 16 and its place on the sheet, and, for a picture a stage
  placed differently (its window, repeat or mirrored repeat), that texture's own record), not by the stage's texture numbers, which differ from stage to
  stage: laying it in a stage finds the stage's texture with that picture, or **adds one** to the stage (past its first 256, in a stage of a mod;
  see [More than 256 textures](#more-than-256-textures)), and says so. In a course a mod's program builds (the Connected rally's joins mode) the
  table is the program's: a picture its table has is used as it is, and one it lacks is added by a texture entry in the mode's document (with the
  texture's own record, when the picture has one), the course is built again with it and then the wall is laid; a mode that does not take textures
  refuses. It never takes another picture in its place: where the stage cannot take the textures (a game stage's edit list) or the preset names a picture that is
  not the game's, it is refused with the reason and nothing changes. A look whose pictures are a mod's own (a picture added by a mod, or a stage's
  own picture file) cannot be saved as a preset: it is refused with the reason. The panel also has **Columns along the wall** (a number) with a
  texture and an order for each layer in each column, and **Take the pattern from the picked faces**, which gives the line the layers and the
  columns of the picked faces at once. The faces are read from the end of the wall with the smaller x (then z), whatever order they were picked in;
  the order of each picture is worked out so that the line lays it as the picked face has it. A layer's height is the mean of the stacks' (a wall built over a slope has pieces of different heights); stacks whose layers differ much, or in number, are refused.
  Yours are kept in `var/rc2k_wall_presets.toml` (next to the texture sets): a small file with `format = 1` and a `[[preset]]` for each,
  by hand if you like:

  <!-- example: wall_presets -->
  ```toml
  format = 1

  [[preset]]
  name = "Pine wall"
  make = "tree wall"          # fence, wall, stands or tree wall
  spacing = 8000              # the length of a piece between posts, in millimetres (500 to 200000)
  thickness = 0               # millimetres, 0 to 50000; above 0 the wall is a block this thick
  stands = "centred"          # centred, left or right (only with a thickness)
  solid = true                # true when left out
  # top = { texture = "game:2948" }   # a block's top (only with a thickness)

  [[preset.layer]]            # from the ground up, 1 to 4 layers
  height = 10000              # millimetres, 1 to 20000
  columns = [{ texture = "game:2021", order = 1 }, { texture = "game:2020", order = 1 }]

  [[preset.layer]]
  height = 4188
  columns = [{ texture = "game:2017", order = 1 }, { texture = "game:2016", order = 1 }]
  ```

  `name`, `make`, `spacing` and at least one layer are needed; `thickness` (0), `stands` (centred) and `solid` (true) may be left out, and
  `stands` other than centred and `top` are taken only with a thickness. A name is at most 40 characters, with no space at its start or end;
  the layers together are less than 20000 millimetres high; the file holds at most 256 presets and 1 MB.
  Every layer has the same number of columns (1 to 4). A picture is `texture = "game:<number>"` (a texture kind of the game's own, 1 to 63999; any other number refuses the file) with an optional `order` (0 to 7, 0 when left
  out) and an optional `record` (the texture's own record, 256 hexadecimal digits, for a picture laid in a window of its own). A file that
  cannot be read (not this format, an unknown key, a name twice, a spacing, thickness, height or order out of range, a texture that is no texture) is left
  as it is and said in the panel with the reason, and nothing is written over it. The wall line's own settings in `lines.toml` hold the
  stage's texture numbers, and a `pattern` table (the columns, the extra columns' textures and the orders) when the wall has a pattern.
- **A wall line from faces.** "Wall line from the picked faces' corners" (above the list of lines) starts a wall line through the corners,
  at the foot, of the faces selected with the Move tool (a wall's, or the ground's): the corners are strung from the one farthest from
  their middle to the nearest one not taken yet, so a row of faces comes out in order; the points are then yours to move, add or take away.
  When the faces are a wall's (upright faces), the line follows the wall's foot, its points exactly on the foot's corners in order along the wall
  (stacked layers count once; end caps and fins, faces standing square across the wall with a foot of at most 5 m and no longer than the wall's own edge they meet, are left out, so picking a wall with its caps gives the same line; a wall that forks or whose pieces are apart falls back to the strung corners). The new line **takes the picked wall's
  look at once** (height, picture, layers, as a thin wall, as "Take the layers from the picked wall" does) and the status line says so; starting a
  wall line by a click does the same while a wall's faces are picked. The line's points are corners (it runs straight between them, not as a curve) and **Snap to the ground's corners is off**, so it keeps to the picked corners and does not wander along the ground's edges to other corners; switch Snap on to have it follow the ground's edges instead. A wall line with no picture says in its panel which buttons give it one.
- **Along the road.** In a stage made with New stage, a wall or a row of poles can be tied to a road line (the **Tie along the road** button at the top of the line's panel, one for each road line, ties it along that road from where it is; **Along the road** in the panel has the rest). When the first two points of a new wall or pole line lie beside a road (both within 12 m of its edge, on one side, running the road's way) the editor asks **Along Road line 1? Yes / No**: Yes ties the line, No leaves it as it is. The tie is the road, the side of it (right or left as the road is driven), the stretch of road (from and
  to, in metres along it) and the distance from the road's edge (from the outer edge of its sidewalk where it has one). A tied line's points
  are worked out from the road, a point every 3 m, not yours: three green circles on the road in the view drag the start, the end and the
  distance (one undo step each), and the fields of the panel type them. When the road line is applied again the line is laid along the new
  road in the same step (the road moved sideways or up, the wall goes with it, standing on the new ground) and built again with the other lines.
  **The cut:** where a road that meets the tied line's road makes its junction (the stretch the junction takes of the road) and where the
  road has a ford (its ramps and bottom), the line stops short and goes on beyond, so that no wall stands across a junction or in the
  water; the panel and the status line say how many places it was cut at, and a piece left between two cuts shorter than a metre is left out.
  A line tied to a road is not edited point by point (clicks and Delete are refused with the reason): **Untie** lets it go, its points staying
  where they are as a line of its own (a cut stays a cut). Taking the road line away leaves the tied line with the message to untie it.
  A line tied to a road is made as the road was last applied; one never applied is tied to the road line as it is.
  The game finds a wall where the car passes between two ground faces that carry its two wall bits, so a solid fence is made of
  those bits, and it keeps the ground looking as it was wherever it can. **Along edges.** Where the line runs along an edge the ground's
  faces already have (a corner of a face within 0.3 m of the line is taken as a place of the line, and two such corners that an edge joins make
  the stretch between them that edge), nothing is cut: the two faces beside the edge are made again just as they were, with the wall bits
  (the one on the line's left has one, the one on its right the other), so the road and the verge show exactly their pictures. A
  fence along the edge of the road, or across it on one of its cross edges, is solid this way; the solid part is then at most 0.3 m from
  the drawn fence. **Snap to the ground's corners** (a toggle of the fence, on for a new fence, with a reach in metres, 5 to start with, more than half the length of a road's faces, so that a point laid beside a road finds a corner; a wall saved before keeps the reach it has; a wall tied to a road does not snap, it follows the road's own edge):
  each point you click or drag goes to the nearest corner of any ground face within the reach (a corner on the ground's boundary, such as the foot of an existing wall, included: the new wall meets it exactly), and between two points the fence **always** follows the
  ground's edges from corner to corner: the way over edges that keeps nearest to the line you drew inside a corridor as wide as the reach on each side of it (the farthest corner of the way from the line as small as it can be, then the shortest of those; zigzags along edges are fine), over the edges a wall can stand on, else over the ground's boundary; where the corridor of the reach holds no way at all it is widened, up to half the stretch's length, and the nearest way then is taken (the preview shows the way before you Apply). Points that stand at one place, such as the copies of a corner that a mod's builder makes for the faces it fills a gap with, count as one corner, so a wall can run along ground the numbers do not join. So a fence along the side of a road needs
  only two rough clicks near its corners and divides nothing: the line and its points show in blue before Apply, and the drawn fence
  is the same path. **A snapped wall never stands across faces and never cuts or changes the ground**: where no way over edges joins two points' corners at all (or a point has no corner in reach) that stretch is ringed in red in the view and Apply is refused with "no way over the ground's edges joins points N and M: add a point between them or turn Snap off". On the edges the line runs along the two faces beside each edge are made again just as they were, with the wall bits (the one on the line's left has one, the one on its right the other), so the road and the verge show exactly their pictures; a stretch over the ground's boundary has one face beside it and is not solid. A chosen point's place in the Item panel names its height on the ground. **The foot follows the ground**: a wall's foot stands on the ground at every post and, between posts, also where the ground bends under it (a ridge or a dip of the ground's faces more than 2 cm off the straight foot gets a post of its own), so it does not float or sink between its posts ; a fence that snaps has no post for the spacing: its posts are the ground's corners it runs over (each face of the wall stands on one edge, with the same corners); a place within 3 mm of a ground face's edge counts as on it. The bits are not used when they would make a wall somewhere else (a face on both sides of the line, or one that
  meets a face with the other bit across an edge the line is not on): the wall is then not solid, with Snap on. **With Snap off the line cuts the ground faces it
  crosses** (each taken apart into its two triangles, the ones the line crosses cut into pieces along it: the pieces on one side of the
  line carry one wall bit, those on the other side the other; a straight stretch is one cut, a curve is followed to within 3 cm) and the
  pieces take the faces' place: the faces cut are taken away, the pieces are the line's. A corner point is a place of the wall and of the
  fence's posts, so the wall goes right up to the corner on both its sides. **The picture of a cut face.** A face has no texture coordinates of its own: it
  lays its picture on its four corners by one of eight orders (the low three bits of its type byte), so a piece cannot show the part of the
  picture it covered. A picture the game maps from the world's x and z (a setting of the texture) shows exactly as the game draws it on the
  pieces; any other is laid on each piece in the order that runs it the way it ran on the face, squeezed to fit the piece, so a face of such a
  picture shows a change along the wall. A face a route marker names as its ground is named as face 0 afterwards
  (as for any face taken away; only the computer driver's choice of surface reads it): the message says how many. A line
  that crosses no face it may cut is not solid (the message says so); only faces of the stage's own file are cut, not faces other lines or hand edits
  added. A fence that is not solid is only drawn.
- **Poles** stand on the ground every *spacing* metres along the line, *offset* to the left of the way it goes (negative: to
  the right), turned along the line plus the **Turn (degrees)** (-180 to 180), or across it with the **Faces across the line** switch. The object is chosen from the same grid as the New object tool's and
  takes a slot of the stage's table as it does.
- **What a line owns.** The faces and object markers a line makes are ordinary added faces that the line owns (the edit list's `[[line]]` keeps
  the points, the settings and the faces' numbers with a check number of each). Applying replaces only those. A face of a line
  that was **edited by hand** (another look, light or place) is kept when the line is built again and **flagged in red**
  (it stays the line's; delete it, or the line, to be rid of it). A face deleted by hand leaves the line.
  A line that would take the course past the game's room for faces is refused naming the line. In a course a mod's program builds
  (the connected rally's join editor) the tool has the same limits as the New object tool: the course is changed by the mode's entries alone.

### The stream line

A **stream** is a line whose channel is cut into the ground and laid with water, as the game's own stages make their streams: flat faces at the water's level with no picture of their own and a water picture over them (the water faces of a ford are the same), the bed below them taken by the wheels as a wet surface (the game's splash, sound and slowing happen by its own rules, as in a ford) and dimly lit as the game's beds are (the water's picture washes a brightly lit bed out to plain white), and banks that rise from the water's edge to the ground beside it. Only streams are made: there are no ponds. Choose "streams" under *The next click starts* (or "Next line is a stream" in the command palette) and click the ground; Apply (Enter) builds it, as for a wall. It works on any stage, the game's own included, and a new stage's water pictures are offered first.

- **Settings.** *Water width* (1 to 30 m, 4 by default), *Depth of the bed* below the water (0.1 to 3 m, 0.6), *Bank each side* (1 to 30 m, 4: the width from the water's edge to where the bank meets the ground) and *Water below the ground* (0.05 to 2 m, 0.3). The bed's sides slope at 45 degrees, so the water must be at least twice the depth plus half a metre wide (refused with the numbers otherwise). The **water's picture** is chosen like a ford's: "Pick..." opens the texture browser on its **Water** list (the game's water pictures), a texture of the stage's table is clicked, and the picture's number may be typed; a new stream starts from the first water picture the stage has. The **bed and banks** have the picture of the ground each lies on unless one is picked ("Use the ground's own picture" goes back).
- **How it lies.** The channel is laid in cross-sections two metres apart along the line (the line's points are corners or curves as for a wall; a bend radius works too). The water lies under the lowest ground of its stretch by *Water below the ground*, smoothed along the line so that it rises and falls gently with the land and is flat across; it lies the same on every machine. Each end of the stream that is the line's own end closes to the ground's own height over 8 m, so nothing is left open there (an end at a ford is walled up instead, see below). A stream's points have no height of their own (the water follows the ground); the height controls say so. A bend too sharp for the width (a corner of more than 120 degrees, or banks that would fold over each other) is refused naming the place.
- **The ground it takes.** The ground faces under the channel (water and banks) are cut along its outer edge and the part under the channel is taken away; what lies outside is made again as pieces that keep the face's picture, so there is no gap and nothing lies twice. As for a wall, only faces of the stage's own file are cut, not faces another line made (a stream laid over a wall's cut ground lies over the pieces: the overlaps view shows them). A marker standing on a face that was cut stands on the course's first face afterwards (the message says how many). A line with no ground under a place of its channel is refused naming the place. Taking the line away, or Apply again, puts the ground back first.
- **Roads.** A stream may not run onto a road. Where its channel comes within a metre of a road line's road (its verge and sidewalk counted) the road must have a **ford** there; the stream then stops short of the ford's bank (1 m beyond it), at its full width, with its end walled up (the ford's own water takes its place across the road), and goes on beyond the road as a stream of its own. Lay the line straight across the road, from a point on one side to a point on the other: the stretch of it that lies across the road and the ford's bank is left out. A road with no ford at the crossing refuses the stream naming the road and the place along it: make a ford at the road line's point near it ("Make a ford here") and apply again, or move the stream. On the game's own stages, which have no road line, the stream cuts what it crosses, roads included: keep it off the roads.
- **What it owns.** A stream line is saved and kept like the other lines (the edit list's `[[line]]` with `kind = "stream"`, its points and settings, the faces it made and the faces it cut), is listed in the outliner (F4) as "Stream line N", and when a road line is applied the stage is rebuilt and the stream is built again on the new ground. A face of it edited by hand is kept and flagged in red when it is built again.

### The road line

In a stage made with **New stage** (flat ground, a straight road), choose "the road" under *The next click starts* and lay a line of points: it is the
middle of the stage's road, laid on the stage's plane even beyond the ground the new stage has (that is only a strip). The tool draws the road's
edge and its verge's along the line. **Apply makes the whole stage again around the line**:

- the **road** (a face a few metres long across the whole road), a **verge** each side and **flat ground** beyond, out to 32 m past the verge, the
  looks being the road, verge and ground pictures of the line's settings (taken from the stage's own, "Take the looks from the stage as it is now",
  or any texture of the stage's list; the taken looks count only the ground a car drives on, never a fence's or a wall's faces, and a road's picture is turned to run along the road as the line lays it); the ground is narrower where the inside of a bend or another part of the road leaves no more room: where two parts of the road face each other (the two legs of a corner) their grounds **meet along the line halfway between them**, with no face on another and no gap; the same holds for **any two roads that do not meet**, main or secondary, one road line or two, when they pass near each other (side by side, or one passing the other's end): their grounds meet along the line halfway between the two roads' outer edges (the road, its kerb and sidewalk), and where the verges themselves would overlap the verge is cut back to that line and the ground there is none; the road surfaces keep what they cover, and two roads whose road surfaces (with their sidewalks) would come within 0.25 m of each other without a junction are refused, the message naming the two roads and how far along each the place is (draw them further apart or join them). Near a junction the junction's own rules hold. The line is found for every cut across a road, so where it curves (near the end of one road, or where the roads bend away from each other) the two grounds' edges are straight between their own cuts and may lie a little over each other; where they do the earlier road's face stays and the other's is cut to what it leaves, so no place has two faces. Beside the end of a road, a narrow sliver of the ground may be left open. Where the two roads are at different heights the ground of each still falls to the stage's flat height at its edge, so the edges meet without a step as long as each road is lower than its ground is wide; a bend made by a bend radius (below) has its ground end exactly at the arc's centre, and a tight bend made by the spline of a hairpin leaves a small gap in the ground at the bend's centre;
- the **route**: a run-up of seven checkpoints along the line's first direction, the start line at the first point, checkpoints about 8 m apart,
  splits at the spacing set (at most 14, the game's 16 timed places with the start and finish), the finish line at the last point and a run-out of seven
  checkpoints, both ways; the first car starts among the run-up's checkpoints as on any stage;
- the **gates**: the game's own posts stand each side of the road at the start line, at every split and at the finish line, as in all 36 of its stages (a pair of start posts, object kind 146, on the start line, a pair of split posts, kind 148, on each split, and the start pair again on the finish line turned back to face the cars coming to it); each post stands 0.5 m beyond the road's edge on its side at the road's level, turned along the road. The **Gates** checkbox of the main road's settings turns them off. The posts are the road line's own: Apply lays them again at the timed places, wherever the splits are now; a post you moved stays where you put it (hand work, below), and one you took away is not put back. The stage's table of objects takes a slot for a kind it does not hold, as the New object tool does;
- **replay cameras** beside the road every 24 checkpoints, and the **route map** (the game's map format at its scale, the route drawn in orange with
  the start, splits and finish marked, saved with the stage as `map.sq` and read in place of the base stage's map while the stage is selected; the
  markers carry its places).

**How the pictures lie against the road: Picture turn.** The verge, the sidewalk and the ground beside a road lie as the game's own stages lay their verge: each face's picture is laid by the face's corners, its right along the road and its edge on the road's side, on both sides of the road and round every bend. A junction's faces are laid the same way: the bands round a rounded corner are rings of faces (the ground beyond them a fan from the corner), each with its picture's edge on the nearest piece of the road's edge, and the pieces a junction cuts a road's verge and ground into keep the turn of the face they were cut from; the picture is laid over each face's own corners, so a small or odd-shaped face shows the whole picture squeezed into it, as at the game's own junctions. A **Picture turn** choice for the verge, the sidewalk, the ground and the kerb's face separately (in the Item panel each sits in its band's table, the label in one column and the list filling the other; in the point's box they are one table under a "Picture turn" header; the kerb's default lays its picture upright with its edge on the road, as Port Soderick's kerb faces have it) changes that for a stretch of road: **along** (the default), **across** (turned a quarter, so that its right runs across the road), **along mirrored** and **across mirrored** (the picture reversed along the road). The choice is in the Lines tool's road settings (the line's default), in the Item panel in a point's section (**Start a section here**, then the turn rows of its bands), and in the box at the chosen point; setting one at a point starts a section there from the road as it is just before, and the turn holds from that point to the next section that sets another (a stretch; the looks and widths of a section are the road's own where they were not changed). The faces of a junction in the stretch follow it. The turns are saved in the line's document (`turns` of the line's road and of a section: `verge`, `sidewalk`, `ground` and `kerb`, each `along`, `across`, `along_mirrored` or `across_mirrored`; left out is along).

**Bends: the bend radius.** A road line always **curves smoothly through its points** (so *Corners* and *Curves* (they make the chosen points corners or curves; a wall that snaps is straight between its posts either way), which are for fences and poles, are not shown for a road line). To make a **corner** or any bend of a set shape, choose the point and give it a **Bend radius** in the Item panel, one slider that also takes a typed number (drag it, or Ctrl+click it and type; 0 is none; the slider goes to 100 m, a typed number further): the road then runs **straight** from the point before to where an arc of that radius touches the line, **round the arc**, and **straight** on to the point after; the point itself stays where it was (it is the corner the arc rounds). So a 90 degree corner is two straights and an arc. The least radius is the road's half width plus 1 m (5 m for the defaults; the panel states it), and the arc needs a straight of the arc's tangent length (the radius times the tangent of half the turn) each side of the point, both stated in the refusal when they are missing; two bends next to each other share the straight between them. Inside a bend tighter than the verge and the ground need, the verge ends, and the ground is none, where the grounds of the two legs meet (as at a street corner of the game's stages), so the inner kerb corner keeps a small arc and no face lies on another. A hairpin needs more room: its ground between the legs may show a gap at the least radius. The bend radius is saved in the line's document (`radius` of the point, millimetres); a document without it is unchanged.

**A square junction corner (a T).** Instead of a bend radius a point may be a **Square junction corner**, a checkbox in the Item panel beside the bend radius (it clears the bend radius, and the other way round): the road runs **straight** to the point and meets there at a **square corner**: the outer edge of the road, its verge and its ground turn at a sharp mitre, so a side road that starts at the point makes a literal **T** (the stem of the T is a leg of the road, the crossing road runs straight across), not a curve. The bend radius rule (the road's half width plus 1 m) does not apply at such a point, any turn up to about 137 degrees is laid, and the legs next to the point are made straight for as far as the corner reaches (about the road's half width, its verge, the kerb radius and a few metres): you may draw them curving, the corner straightens the centre line there and blends it into the drawn curve without a kink, and the road still passes through every point: where a point is near, the straight stretch is only as long as the junction needs (without its few metres of margin) and the blend into the drawn curve is only as long as the drawn curve's distance from the straight needs (1.5 to 4 m), and only where no such bend exists the point is refused, naming it and how many metres from the junction it must be at the least. The **Kerb radius (m)** beside the checkbox rounds the corner's **inside**: 0 leaves it sharp, and a radius rounds it with an arc (the verge and the ground go round it by their own widths: along the arc where the radius is wider than they are, and with a sharp corner of their own where it is not). On the **first point of a side road** the same field is the radius of the kerbs at the side road's **mouth** (each corner where its edges meet the other road's edge is rounded by an arc of that radius); a corner between two of the main road's own legs takes the main road's point, a corner next to a side road that side road's first point. So the main road's point gives the corner between its own two legs, and the side road's first point the corners at its mouth. A kerb's arc is laid with as few chords as keep it within 0.45 m of the circle (two for a 3 m kerb at a right angle, four for a 6 m one, always an even number), so that the faces beside it stay well shaped; a corner whose arc would cut less than 12 cm off it, or turn less than about 29 degrees, is left sharp. The junction is laid as one **hub** of clean faces: the road between the roads' mouths is laid in parts (each road's own, from its mouth to the line between its two corners, and the core between those lines), nearly all quadrilaterals, and the verge and the ground round each corner are bands between lines that run round it, with their points at the same places along a road in every line (the cuts across the road, which are also made abeam of each line's corner), so a band is quadrilaterals from cut to cut and turns its corner with one more; triangles are left only where a band meets cuts made for the road's other side. Where the two mouths of a road are nearly but not quite abeam of each other (roads that cross a little off the square), the road's own strip begins 2 m further out, so that no sliver of a face lies between them. The junction's road takes the **look** most of the road round it has: every road leaving the junction counts with its width (a road that goes on through it counts twice), and on a tie the road the others meet gives its look; the verge and the ground beside each road have that road's own looks, and round a corner those of the road that gave the junction its look. The roads' own strips begin at the mouths (the road's edge, where it leaves the arc). On a sharp wedge the ground beside it is narrowed at the junction and widens again as the roads part. Every wedge between two roads next to each other at the point must be at least 40 degrees. Where a road is drawn bending near the junction, its road, verge and kerb are laid on a straight leg (about 12 m for an 8 m road, the corner's own reach for them) blended into the drawn curve, and its ground beyond follows the bending road out to its full width: the grounds of two legs meet along the line between them (a corner of the lines where the offset lines of the bending roads cross), so the wedge between two legs is filled and no ground is cut away. A **crossroads** is two side roads starting at one point of a road, one on each side (at any angles, each wedge at least 40 degrees), or a side road at a square corner. A road drawn as one line **across** another road (not ending on it) is a crossroads too, with no checkbox: the crossing is a hub of four legs, both roads split at it, laid exactly as above (a clean junction, the kerb radius of the crossing road's first point for its corners, each wedge at least 40 degrees, both roads made straight for as far as the hub reaches, a point too near refused with the metres it must move); the crossing must be at the roads' middles and not at a square corner, and two junctions on one road may be as near as their own areas allow (see "Junctions close together" below). The route (the cars, the cameras and the map) does not run the sharp corner: it takes a small arc of 8 m (less where the legs are short) round it on the centre line only. A side road leaving a straight stretch at a point with the checkbox is the same square T; so is a side road that starts or ends **within 1 m** of such a point (it is moved onto the point), however the road turns there: it may run in line with either leg of the corner (the two legs of the road in line with it are the crossing road, the other leg is the stem). A side road that starts at a sharp turn **without** the checkbox and runs along one of its legs is refused with the angle (under 40 degrees), and the refusal names the point and says to make it a square junction corner; a side road at a point with a bend radius is still the street corner on the arc, below. The corner is saved in the line's document (`corner` of the point, millimetres of the kerb radius; a document without it is unchanged).

**A side road from a point.** Choose a road line's point and press **Start a side road here**: a new secondary road line starts there and the clicks that follow add its points. A secondary road that starts (or ends) at a point of another road that has a bend radius (within 1 m of it, so a point put down with the mouse will do) **starts on the bend's arc, in its middle** (the mouth of the side road is on the outside of the corner; the junction is made as for any side road). The usual junction rules hold: the side road meets the road's middle at the angle between its direction and the road's direction at the arc's middle, which is half the bend's turn when it goes straight on, so a bend of less than 80 degrees (a side road straight on at less than 40 degrees) is refused with the angle; the road is level and near the flat ground there. A corner with a sidewalk needs room for it inside the arc.

**Choosing a line.** A click on a point or the curve of any line chooses that line (and the point), whichever line was edited last; so does its row in the [outliner](#the-outliner) (F4), and a box over empty ground chooses the points of the first line with some in it.

**Heights.** A road line is flat unless its points fix heights. Choose a point (or several) and type a **Fixed height (m)** in the Item panel
(the stage's flat ground is 10 m; a road's heights are -50 to 300 m), or hold **Alt** or **Ctrl** and drag the point up or down (a drag without the key
moves it along the ground), or grab it with **G** and **Y**; the tool shows a stem from the ground to the point with its height. A fixed height is one of two kinds, chosen per point with the **Part of the road's long slope** checkbox (the Item panel's and the point box's; off: a bump here only) and shown under the height. The Item panel's point block also has **Height along the road (side-on)**, a small strip with the road's height from its start (left) to its end (right): the points that fix a height are squares on it (the chosen point's is red), a bump's reach is a bar under the strip, and dragging a square up or down fixes that point's height (one undo step when the button is let go; a click chooses the point). The two kinds:
- A **bump** (the checkbox off; what a newly fixed height is) lifts or sinks the road at the point and **eases back to the height the road would have without it** over its **reach** each side (**Reach before (m)** and **Reach after (m)**, 30 m each unless set, 1 to 1000 m), with the same smooth curve that is level at the top; the road beyond the reach is as it was. Fixing one point at 12 m makes a local hump, not a road that climbs from the start to it. Points **next to each other** (no point between them that fixes nothing or slopes) that are all bumps make **one raised stretch**: the road runs smoothly from one to the next however far apart they are (level and flat on top when they are at one height), and eases back at the stretch's ends, by the first point's reach before and the last point's reach after; so a box of points chosen and lifted together with **G Y** is an elevated stretch. Where the reach of one stretch runs into the next stretch's, the road does not ease back to the ground between them but runs smoothly from the one to the other, so overlapping bumps are never added up and the road never goes higher than the highest bump (or lower than the lowest). A bump at an end of the line eases only inward. A point **put into** a road line (a click on its curve) between two bump points takes the height the road has there, as a bump of the same stretch, so it does not cut the stretch in two.
- A **slope** (the checkbox on) runs the road smoothly through its height to the next points that fix one: between two of them the height is a smooth curve that is **level at every crest and dip** and never overshoots, so a 15 m climb followed by a dip is a hill and a valley without kinks. The first and last point are at the flat ground unless they slope to a height, so one slope point lifts the whole road between the line's ends; a point with no height of its own follows the points around it. The bumps lie over this curve.
"Clear height" lets go of a fixed one (it is greyed out while no chosen point has one); before the first and after the last the road is level (the run-up and run-out). A junction needs the road within 0.5 m of the flat ground and level there: a bump whose reach lifts the road at a junction more than that is refused, naming the road and the metres, so keep a bump's reach off it. **When a climb is too steep, or the road is not level where a road meets it,** a small window in the view says so in plain words and has two buttons: **Set it (reach 60 m)** sets the reach of the bump that causes it (longer for a climb, and then both sides of the bump when both are too steep; shorter for a junction) to the nearest whole metre that mends it, and **Level the road here** lets go the fixed heights that reach the place (its tooltip names the points; Undo brings them back). The buttons appear only where they mend the refusal (a reach is offered only for a bump); a junction on a road that is raised above the flat ground stays refused in words. The road and its verge
are level across; the ground beyond eases from the verge's height to the stage's flat height at its outer edge (no steeper than 45 degrees where the ground is
narrow), and the route (checkpoints, start, finish), the replay cameras and the map follow. Applying is refused, naming the line and the place along it, when
the road would be **steeper than 20%** anywhere: fix the heights further apart or nearer each other in height. Two parts of the road that come near each other
at different heights have their grounds meet at one height each, so a road passing over another is not meant. A line with no heights is flat.

**A picture over the road, the verge, the sidewalk and the ground, and how it fades.** Each strip of a road line, as the line's settings have it (road, verge and ground) and as a section has it (road, verge and sidewalk's top; the ground's fade too, its picture being the line's), may carry a **picture over** its own, laid the way the face's own is (it is the face's second picture, the one the Face tool's "Face's over it" gives), and a **fade** across the strip: the **opacity near the road** and **far from the road**, 0 (clear) to 255 (the picture shows whole), set at the strip's two long edges so that the picture blends in across its width (the road's own, from the driver's left edge to the right one). A strip with a picture over and no fade shows it whole (255 and 255); with none, the faces are made exactly as they were. A new sidewalk starts as Port Soderick's town has them: the grass of the same stage over the top (added to the stage's texture list as the sidewalk's pictures are) fading from nothing at the kerb to 144 at the sidewalk's outer edge, and the town's verge has the same grass fading from 255 beside the sidewalk to nothing at its outer edge (the values measured on that stage's faces); **Take the looks from the stage as it is now** also takes the picture the stage lays over its verge beside the road and its fade, where the faces that touch the road have one. A junction's faces carry the pictures over their strips with the opacity half way across the fade, and the pieces cut from a face keep the opacity their corners would have had. The pictures and fades are saved in the line's document (the strip's look has `second_texture`; the road's and a section's `fades` have `road`, `verge`, `sidewalk` and `ground`, each `inner` and `outer`; a section's sidewalk has `kerb_angle`); a document without them has none, and a sidewalk with no `kerb_angle` has 127 degrees.

**Sections: the road changing along the line.** A point of the road line may **start a section** (choose the point; "Start a section here" in
the Item panel copies what is in force there, "Remove the section" takes it away). From that point on, until the next section, the road has the
section's **road look**, **verge look**, **half width**, **verge width**, the **ground on the right and on the left** (0 to 48 m, 32 m unless set: the flat ground beside the verge, 0 is none, it eases over the same run as the widths; at most 48 m so that a face stays under the game's 30 m) and **sidewalks**: none, left, right or both (as a driver sees the road), each
with a **kerb height** (0.02 to 0.4 m), a **sidewalk width** (0.5 to 8 m), a **sidewalk picture** (the flat top) and a **kerb picture** (the upright side; it is the sidewalk's picture until one is chosen, and "Kerb as the sidewalk's" goes back to that). A new sidewalk starts with Port Soderick's own pictures: picture 542 in its sidewalk-top kind (place 4, the stage's texture 82) for the top and in its kerb-face kind (place 8, texture 81) for the kerb (a third kind of the same picture, place 12, is in the game's tables but no face of Port Soderick's town uses it); a stage whose texture list lacks them has them added from the game's stage 21 (the same as "Add texture" does, the picture being loaded by the stage as it loads the other pictures), and if they cannot be added the sidewalk has no picture and the Item panel says so. The ground's look and the splits stay the line's.

**The Item panel's looks by band.** For a road line and for a section the looks are grouped by **band**, each under a small header that folds (whether it is open is kept between sessions in the interface settings file, `var/rc2k_editor_ui.toml`, as `bands_open`): **Road**, **Verge**, **Sidewalk** (a section that has sidewalks; a road line's own Sidewalk band has only the turns a new section starts with) and **Ground**. Each band is a two-column table, the label on the left and the widget on the right, so that the pictures, the buttons, the number fields and the lists line up: **Texture** (the picture, **Pick...**, the number), **Picture over** (the same, with **No picture over**, and the **Opacity near** and **Opacity far** sliders when there is one) and **Picture turn**. The sidewalk's band adds **Kerb height**, **Width**, **Top texture**, **Top turn**, **Kerb texture** (and **As the top**), **Kerb turn** and **Kerb angle**.

**Sides differ.** In a section's Sidewalk band the box **Sides differ** (off unless ticked) gives the right and the left sidewalk each their own set of those rows under "Right side" and "Left side": picture, picture over and fade, turns, kerb picture, kerb angle, kerb height and width. Ticking it copies the right side's settings to the left; unticking it drops the left's and both sides have the right's again. A sidewalk is made only on the sides the section's Sidewalks choice names. The left side's own block is saved in the section (`sidewalks.left`, with `kerb`, `kerb_angle`, `width`, `look`, `kerb_look`, `fade`, `turn` and `kerb_turn`); a section without it has the one sidewalk on both sides. Reversing a secondary road swaps the two blocks with the sides.
The first section of a line on its first point is what the run-up has too; the points with no section keep what the point before them (or the line)
has, so a line with no section is made exactly as it always was. The widths and the sidewalks **ease in over a short run** that begins at the section's point
(12 m, or less where the next section begins sooner) (a section that starts at a **square junction corner** takes its measures whole from the corner, with no ease: the junction brings a sidewalk that ends there down round the corner itself, and an ease beyond it would taper the sidewalk a second time along the leg's edge), and the road's and verge's **pictures change in one cut across the road** at the point; a **kerb
starts and ends with a ramp**: it grows from nothing over the run in, and shrinks to nothing over the run after the section that has no sidewalk (the sidewalk's
picture stays on the shrinking ramp). The sidewalk is made as Port Soderick's stage has it (the stage's right side of the road, cp 25 to 350 and its
last stretch): a **kerb** standing on the road's edge (one upright face of the kerb picture, seen from both sides, with no wall bits, so the car
meets it as a step it can climb, 0.1 to 0.2 m in the stage's own), the sidewalk's flat **top** at the kerb's height, and then the verge and the ground, which begin from that
height and ease down to the flat ground. The kerb's face **leans out** by the section's **Kerb angle** (it eases with the other measures over the ease of a section that follows one with a sidewalk on that side, and a sidewalk that starts or ends has its own angle from the first cut; 90 to 180 degrees between the road's surface and the kerb's face: 90 is an upright step, 180 a face lying flat; 127 unless set, which is what Port Soderick's kerbs measure, their faces about 53 degrees from flat): the sidewalk's top begins where the face ends, the kerb's height times the tangent of the lean out from the road's edge (0.11 m for a 0.15 m kerb at 127 degrees), and never further than the sidewalk reaches (at 180 the top has no width and the face is a ramp up to the sidewalk's outer edge). The car meets it as the same step it climbed, only sloped. A section's point is marked with a diamond and its sidewalks named in the tool's view; the status bar tells the
chosen point's width and sidewalks. A section's settings that cannot make a road (no picture, a kerb or a sidewalk out of range) are a problem of the line, named
by point, and Apply is refused; while the road cannot be made as it is, the **preview keeps the last road that could be made** and the Item panel says why (it never just disappears). A line with sections is saved with them in the edit list (`[[line]]` points with a `section`), and a list written before
sections reads as it did.

**Fords: the road dipping under water.** A point of a road line may **make a ford** (choose the point; "Make a ford here" in the Item panel, "Remove the ford" takes it away),
as the game's own stages have them (Isle of Man stage 2 at checkpoint 102 is the model). The ford is **centred on the point**: the
road's **bed is flat for the bottom's length** (2 to 60 m, default 8) **at the depth** below the water's level (0.2 to 2 m, default 0.8) and **eases up over a ramp each side** of about
10% (so a ramp is 8 m for the default depth); the water's level is the road's own height at the point. The faces **under the water** (the road, the verges and the bank up to the water) have the
switches bit that makes the wheels take a face as a **wet surface** whatever its picture, exactly as the game's ford beds have, so the game's own splash, sound, grip and wear for water
happen by its own rules (nothing of the ford is a rule of the editor's). The **water** is flat faces at the level over the road, the verges and the **bank** (3 m beyond the verge by default,
1 to 10 m): no picture of their own and a **water picture over them** shown whole, flagged as faces the car does not drive on and shaded to about a third, as the game's water faces are, over a bed that is dimly lit as the game's ford beds are (the water's picture washes out whatever is lit in full under it to plain white, which is how a ford showed in the editor's view and in a race before); a ford wider than 24 m has
several side by side. The **ground beside the ford** is banked up from the verge's lowered edge to the water's level over the bank's width (where the road is above the flat ground the bank's top
is lifted to the water by up to 0.6 m: a ford is not laid higher than that), and the ground beyond is as without a ford. The water's picture is chosen like the road's (the textures list; a new
stage's table has the water pictures of the stage it was made from, and the point's ford starts from the first of them). The route's checkpoints and the computer drivers follow the bed. A ford is made only on a new stage's road line;
a line with no ford is made exactly as it always was, and one with fords is saved with them in the edit list (a point's `ford`). Apply is refused, naming the ford and the place, when the **depth is out of range
(too deep)**, the ford **needs more road each side** of its point than the road has, the road under it is **too steep or uneven** to hold flat water (it may rise or fall by a quarter of the depth at the
most over the ford), two fords are **too near** each other, a **sidewalk** runs beside it, the water has no picture, or the ford is **on a junction** (a ford keeps 2 m clear of a junction's stretch). A point that makes a
ford is marked with a blue circle and "ford", and the preview shows the water in blue.

**The preview.** While a road line is edited and **not applied as it is**, the tool shows a **see-through shaded preview** of the road, its kerbs and
sidewalks, the verges and the ground beside them laid over the stage where Apply would put them (the road grey, the verge and ground green, the sidewalk
cream and the kerb orange); it is built again when a line or its settings change, which is when a point is let go (not while one is dragged). The **Preview before Apply**
switch of the road line's panel turns it off; a line that cannot be built shows the reason there instead. A line that was applied and not changed has no preview: it is the stage.

**Where a refusal is.** Every refusal of the road builder names its place: the line, how far along it and the points either side ("Road line 1 bends with a radius of 5.0 m, 943 m along it, between points 9 and 10: a bend needs the road's half width (4.0 m) and its sidewalk, plus 1 m"). In the view the place is a **red ring** with a short red stretch of the line round it, drawn over everything in every view, and the stretch of the preview's road at fault (15 m each side) is drawn red while the rest keeps its colours. The **Show the problem** button under the reason (also **Shift+P**, and a click on the red message in the status bar) puts the camera there: a top or other orthographic view keeps its direction and looks at the place, a perspective camera looks at it from a little above. The Messages window keeps the place with each such refusal and has a **Show the problem** button on its entry, so an old refusal can be shown again. (A click on the status bar's message opens the Messages window when the message has no place; right click opens it always.) A refusal about a junction names the road and the place along it; a bend-radius refusal names the point.

**Secondary roads and junctions.** The first road line of a stage is its **main road**: the route, the timed places, the replay cameras, the map and the computer drivers'
line are its. Every road line after it is a **secondary road**: the same road, verges and ground (and its own sections and sidewalks), laid beside the main road with **no route**.
"Reverse the race direction" (a button in the main road's panel, greyed on a secondary road with the reason, and a command in the palette) turns the main road round in one undo step: its last point becomes its first, so the start and the finish swap. The route, the timed places (the spaced splits are counted from the new start), the checkpoints and the replay cameras are made from the line, so they follow on the next Apply. A point keeps its height, bend radius, kerb radius, ford, split mark ("Split here") and gap; a section's widths and looks go with its stretch of road, its sidewalk (each side's own set with it) and ground sides swap (left becomes right) and its pictures' turns are mirrored along the road, so the pictures still lie the same way on the ground. The stage's computer drivers' times set per timed place (the fastest times and the times of single rivals in Stage details) cannot be mapped onto the reversed places: the command is refused, saying so, until they are cleared (the four class times and the gap are for the whole stage and stay); the arcade levels' numbers of a rally are not per timed place and stay. "Make this the main road" in a road line's panel changes which one is the main road (the stage has exactly one, and a stage with none or two is refused; taking the main road's line away makes the first road line left the main road; the road that stops being the main one gives up its **Split here** marks, since only the main road has splits, and a split mark on a secondary road is refused naming its point). Apply builds

**Joining two lines.** "Join these lines" (a command in the palette, and buttons in the Item panel's action row under Apply: "Join with Road line N" for each line of the kind whose end is within 1 m of one of this line's ends, and a list "Join with another line..." of the other lines of the kind) makes two lines of one kind (two road lines, two wall lines, two pole lines or two streams) one line, in one undo step. The points run on from the line that comes first to the other, the two meeting points are welded into one (the first line's place), and every point keeps its own settings: heights and bumps (the weld takes the height either end fixes, the first's when both do), bend and kerb radii, sections, splits, fords, gaps and picture turns. The joined line has the number and the line-wide settings of the line you were editing (the first chosen); a road whose settings (looks, widths, sidewalks, grounds, pictures) differ from where the first leaves off gets a section at the weld that carries the other's, so nothing changes on the ground, and when the first chosen line is the one that comes second, its own settings are the line's and the part before it carries a section. A wall, pole or stream line that has different settings takes the first chosen line's, and the message says so. If either line is the main road the joined line is the main road, with its gates and the spacing of its splits, and the main road is not turned round: its direction is the race's, so a line that meets its start runs before it (the race then starts earlier). A road or stream that runs against the other is turned round to run on; walls and pole lines are not (they stand on one side of their way), so two of those that run against each other are refused until you turn one round. Choose an end point of the line first and then a line in the list to weld that end and the nearer end of the other even when they are up to 20 m apart (the weld is at the first one's place). What either line had built is taken away (except faces you edited, which stay) and the joined line is applied again with Apply. Junctions of other roads that met either line keep meeting the joined line (they are found from where the roads lie when it is applied). The command is refused with the reason when the lines are of different kinds, no ends meet, several lines meet (choose in the Item panel), another road has a junction at the weld, a wall or pole line is tied to either road (or either is tied itself: take the tie off first), or the joined line would have more points than a line may.
all the stage's road lines together; a road line with no road yet (under two points) waits and is said to have been left out.
Where a secondary road **meets or crosses** the main road (or another secondary road) a **junction** is made like the game's own: the road faces of the two roads share their corner
points (no step, no seam), the main road's faces and its route are unchanged, and the verges and the ground of the two are put together so that no place has two roads over it
(road over verge over ground, and the road that goes on over the one that ends). A secondary road **ends on another** by having its last point on that road (the road is then taken
on to the other's middle), and **crosses** it by going over it (a crossing is laid as a crossroads hub, see the square junction corner above). A secondary road that ends on another is laid exactly like one that starts on it: a hub with kerb arcs, the **Kerb radius (m)** of its last point (3 m until set, 0 for sharp corners) rounding the corners at its mouth, at any angle from 40 degrees up (a meeting under that is refused with the angle), and a road may leave a road with a T and come back to end on it with another hub (a drawn point of the other road up to 1.5 m from the junction is the junction's own: the road is made straight through it). Only where no hub can be made (the legs cannot be made straight for as far as the hub reaches, or the junction would reach too far along a road) is the junction laid **by claims**, which rounds the mouth by the kerb radius when one is set. At a junction laid as a hub the **kerb and the sidewalk keep their height and turn the corner**: the kerb of the one road
follows the corner's arc (the kerb radius) into the other road's edge and goes on along it, the sidewalk beside it at the kerb's
height; only the mouth's road stays open, and on the side of a road that has no junction they run straight on. Where only one of the
roads has a sidewalk, the kerb and the sidewalk follow the corner's arc at full height and width and come down to the road's level in a ramp over the last 3 m of the arc (at most half of it), at the mouth of the road that has none. A kerb ramps
down only where a sidewalk ends (a section without sidewalks, the line's end) and at a junction laid by claims. The pictures round a corner are laid as along the straight stretches: the sidewalk's along the arc with its edge on the road's side and the picture over it fading from the kerb outwards, the kerb's upright at its angle and turned as the stretch says, and the road's pictures along the road they continue (a leg's along its leg, a hub's centre along the road that goes on through it, a square corner's two halves each along its own leg). When the roads of a junction differ in having sidewalks, the Lines panel notes it. A secondary road's heights meet the main road's, level, where they join: its own points may fix other heights further away.
**Junctions close together.** Real streets have junctions a few tens of metres apart, and the editor lays them so: each junction is a hub (road, verge, kerb arcs and the ground round the corners), and two hubs on one road must not overlap along it. A hub's reach along the road is the road's half width, the verge, the kerb radius and, on the inside of each corner, the ground, which is laid at full width where there is room. When two hubs on a road would overlap, the builder lays both again with less ground beside the junction (the ground narrows at the junction and widens again as the roads part, down to 2.5 m of it), then with smaller kerb radii (down to a sharp corner); the road, its verge and everything away from the junctions keep their drawn look. So the side roads of an 8 m road with a 4 m verge are laid whole on opposite sides of it or on the same side from about 21 m apart. Side roads nearer than that (10, 15 or 20 m apart, on one side or on opposite sides, on a straight road or a bend) are laid with the road's own faces, as junctions that share the room between them: each mouth keeps its kerb arc, the arcs of two mouths on one side are made no larger than half the road's edge between them (a sharp corner where there is no room), and the ground is filled between them; where the road has sidewalks, the kerb and the sidewalk come down once along both mouths (with a ramp at each end, as at one junction) and stand again beyond, and where the two stretches would leave less than 4 m of kerb standing between their ramps they are one; the builder lists such junctions among its notes as laid by claims. What cannot be laid is side roads whose road surfaces (and sidewalks) run into one another, which are refused naming both roads and the metres they need between their middles, and crossroads or square corners too close to another junction, which are refused naming the two places along the road and how many metres one of them must move.

Junctions are refused, naming the roads and the place, when the roads meet at **less than 5 degrees** (from 5 up to 40 degrees the side road is a **fork**, see below), when the road that goes on is **not level** there (it climbs or falls more than
10 cm over the junction) or is **more than 0.5 m above or below the stage's flat ground**, when a crossroads or a square corner is so close to another junction that even the narrowest ground and the smallest kerbs leave their areas overlapping (the message names the junctions' places along the road and how many metres one must move), when a point fixes a
height inside a junction that is not the other road's, when a road **runs along** another without a junction, when both roads end where they meet, or when the roads end on one another in a ring. The
preview shows the whole stage's roads together. What was done by hand on the stage is kept across Apply as it is for one road.

Settings: the **road's half width** (2 to 10 m), the **verge** (0.5 to 10 m), the **spacing of the splits** (at least 100 m). A point of the main road may also be a **split** of its own: the **Split here** checkbox in the Item panel and in the point box (not on the line's two ends) makes the chosen point a timed place, kept besides the spaced ones. The spacing fills the road around the placed splits: a spaced split nearer than 100 m to a placed one is left out. A placed split nearer than 100 m to the start, the finish or another placed split is refused, saying how many metres to move it, and so is a stage with more than 16 timed places (the start, the splits and the finish). The mark is saved with the point (`split = true` in `lines.toml`; a file without it has none). The road between the first and last
point is 64 m to 32 km long (the checkpoints a stage holds); a secondary road has no length of its own to keep, only what the course can hold: the game keeps at most about 40000 cuts across one road (a cut every 8 m at the most, so about 320 km) and 524287 faces in all. A road that would need more is refused at once, before it is worked out, naming the road and what it needs (`... km long: it needs at least <n> cuts across it ...` for one road, `the stage's roads are too long together ...` for all of them). Every point of a line must lie inside the stage's world box, 32 km from the origin on either axis (a click or a drag is held inside it; a file with a point outside is refused: `... is outside the stage's world box`). The roads are built on a thread of their own: Apply of a road shows a window "Building the road" with how far it has come and a Cancel button (Escape cancels too; nothing is applied then), and the road line's preview is built in the background while the panel shows the percentage and the last picture stays. Applying is refused, naming the line and the place, when the line **bends with a radius smaller than the road's half
width plus its verge (about 10 m for the defaults)**, when it **comes within about twice that of another part of itself** (a hairpin's two arms need
about 20 m between them, a crossing is refused), when the splits would be more than the game's timed places allow, when the route is wider than the
map's 19 km, or when the course would hold more faces than the game does. A stage has one **main road** and any number of **secondary roads** (below). Road lines are only for stages made with New
stage (the stage's file says so): on a stage of the game, or a copy of one, the road line is refused with the reason, and fences and poles are used there.
The maths is the same on every machine, so a line makes the same stage everywhere (and replays and network races agree). Apply keeps the stage's **hand work** (next paragraph) and is **one undo
step**: Ctrl+Z gives back the stage as it was before the Apply, with all its edits, and Ctrl+Y does the Apply again (a step done after the Apply is undone first). The
stages kept for this take memory (each is a whole stage): the editor keeps up to 256 MB of them and then lets the oldest go, saying in the message line and in
the road line's panel how many Applies can no longer be taken back; the Apply just made can always be taken back. The
line stays, so change it and Apply again. Other lines of the stage stood on the old ground and are applied again on the new. Save keeps the line with the stage
(`stage_lines`) and writes `map.sq` beside the course.

**Hand work kept by Apply.** What was done to the stage by hand is found by comparing the stage with what the road lines laid at its last Apply (face by face, by the place of its
corners seen from above, so it holds for a stage saved and opened again), and laid on the new stage. What was laid is kept with the stage (`stage_lines/<stage>/lines.laid`,
written with `lines.base` and `lines.toml`), so a new version of the editor, whose builder lays a junction or a picture turn differently, never turns the faces the
old builder made into your hand work: only what you changed since is carried. A stage whose roads were laid always has it; an Apply on a stage whose roads were laid before and that has none (a stage saved by an editor from before it was kept) is refused with "this stage's lines have no record of what they laid; make the lines again":

- **Objects** put with New object stand at the same x and z on the new ground, keeping their turn and their height above it.
- **Faces and walls made by hand** are kept; a corner that stood on the old ground stands on the new ground's height at its place, the other corners (the top of a wall) stay as they were.
- **Looks**: a face's picture, the picture over it, its opacity and its light, changed by hand, are given to the new face with the same corners, else to the new faces of the same
  look whose middle is inside it, else to the one under its middle. Faces taken away (or hidden by being taken away) are taken away from the new stage in the same way.
- Moved corners count as faces taken away and faces put; the heights of the ground sculpted are carried (see Sculpt).

What cannot be placed is **counted in red under the road line's settings**, with the list under "The hand work not placed", and told in the message, never dropped silently: a change of look or a removal where the new road
now runs (no face of that look is there), an object or a face standing where the new road or the edge of the ground is (these are kept where they were). The **Forget these** button
takes the ones kept where they were out of the stage (one undo step) and clears the list. A junction that cannot be laid as a curved hub (the road bends inside its reach, the
side road does not end at the middle of the other) is laid by claims, and said as a warning: the Lines panel lists each one with where it is and why, the status line after the Apply counts them, and the Messages window keeps each (the stage still saves; such a junction may look wrong at its corner). The heights of
the road and verge themselves are the new line's. A stage whose lines have no record of what they laid (a stage saved by an older editor) is refused ("this stage's lines have no record of what they laid; make the lines again"): nothing is changed.

**Lines and "Save the stage".** A stage of a mod saved whole keeps its lines: beside the stage the mod gets `stage_lines/<stage>/lines.base`
(the course as it was without what the lines made, the faces they cut put back) and `lines.toml` (a first line with the check number of
the stage's course file, then the edit list over `lines.base` that adds what the lines made, takes away what they cut and holds the lines).
Opening the stage applies the list to `lines.base`, which is the state the editor was in, so the lines can be edited and applied again;
if the stage's course is not the file the pair was made for (another tool changed it), the lines are not opened and the Item panel says so.

### The box at the chosen point

Choose **one point** of a road line (the Lines tool) and a small **label** ("Point 3 of Road line 1 (F2: its numbers)") shows **beside the point in the view**; press **F2** (or the **Point box (F2)** button of the Item panel's Point tab) and it opens into a box with the fields. The folded label takes no clicks at all: a click on it is a click on the road under it. It is collapsed at first so that it does not pop up each time a point is placed The box follows the point as the view moves. It holds the fields that belong to a road point, so that they are at hand where the point is and not in a panel at the other side of the screen:

- **Height**: the road's height at the point (a **Free** button next to it lets a fixed height go). Typing one fixes the height there, as the Item panel's Fixed height does. With a fixed height, **Part of the road's long slope** (off: a bump here only) and, for a bump, **Reach before (m)** and **Reach after (m)** (see Heights).
- **Bend radius**: 0 for none. At a point that is a square junction corner, and on the first point of a side road, the field is the **Kerb radius** instead (the radius of the corner's inside, or of the corners at the side road's mouth). A line's end points have no bend radius; at either end of a secondary road the field is the **Kerb radius (m)** of the kerbs where the road meets another road (3 m until set).
- **Road width**: the whole width of the road from the point on. It is the road's half width of the section that starts at the point (typing a width at a point where no section starts **starts one** there, as the road is just before it; the half width is kept between 2 and 10 m, so the width between 4 and 20 m, as the section's field in the Item panel is built).

Each of these is **one slider** over the range the road allows (a height from -20 to 100 m, a radius to 100 m, a width over the widths a road can have; the bend radius slider rests at the road's least radius as the Item panel's does) that also takes a typed number, shown with its unit ("12.50 m"): drag it and the value is set when it is let go, or Ctrl+click it (or reach it with Tab) and type, and Enter or Tab sets it; each is one step for Ctrl+Z. Under the fields it says how far along the road the point is. **Tab** goes to the next field, **Enter** sets the typed value (so does leaving the field with a click), **Escape** gives the typing up, and **F2** puts the cursor in the first field without the mouse. Every typed value is kept to the limits the Item panel's fields keep (a height to a thousand kilometres, a radius never below 0, the width as above); a bend radius under the road's least is refused when the road is built, as it is from the panel. The box stands **across the road** from the point (below or above it where the road runs across the view, beside it where the road runs up the view), away from the road ahead of the point, and stays inside the part of the view the Item panel and the status bar leave free. A refusal is not repeated in the box: it is in the status line, ringed in the view, and, for a road line, in the Item panel. The x folds the box back into its tab. Whether it is open or a tab is remembered between sessions (`point_box_open` in the [interface settings](#size-of-the-interface-and-compact-mode)), and it stays as it was from point to point. The panel's fields and the status line's numbers stay as they were. The box is the same in every stage the Lines tool is up in, a stage of a mod made with New stage as the others.

**Forks (a side road at a shallow angle).** A side road that starts on (or ends on) another road at **5 to 40 degrees** is laid as a fork, as real roads fork: the two roads share one carriageway that **widens** as the side road leaves (each keeps its own width, the shared stretch is the host's road over the side road's), and where their edges part there is a **gore**, the wedge of verge and ground between them, whose **nose is rounded** by the side road's kerb radius (an arc tangent to both edges, so the road fills the wedge up to it; a gentler angle makes a longer nose). No hub circle is made. A fork is laid by claims like any junction not made as a hub: the side road is made level with the host there. The kerbs and sidewalks of both roads come down only along the shared stretch up to the end of the gore's rounded nose (and ease back over 8 m); past it each road keeps its kerb along the gore's edge at full height, and the kerbs on the outer sides keep theirs all along. The pieces of road, verge and sidewalk the junction cuts share their corner points (no cracks between them); the road that fills the nose is laid as a strip of faces along each road's edge (half along the host's, half along the side road's), each with its picture running along that road, as the road's own faces have it, not as a fan of needles from the corner; a sidewalk or a kerb is never cut short by the other road's verge, so the sidewalk of the host's outer side runs on round the corner into the side road's; where the host's road cuts the side road's end (the fork's centre) the pieces are laid again as well-shaped triangles (new points inside the cut area only, never on its outline, so no crack opens) with each picture turned as the road's own face has it, instead of a fan of needles from one corner; the ground and verge of roads that do not meet (or of one road, at a tight bend and a corner's outer wedge) no longer lie on each other: the face laid later is cut by the one laid before it (so the Overlaps view of a clean build is empty); a very shallow fork (5 to 10 degrees, a nose tens of metres long) and the corners of a tight bend can still show a few long thin faces. The angle is the one the centre lines meet at: under 5 degrees is refused with the angle, and a fork's side road should leave on the **outside** of a host that bends (a straight side road on the inside of a bend is crossed by the host's curve a few tens of metres on and is refused as running along it). The **Fork** button of the Junctions window starts a side road at 15 degrees.

**Junctions on a bent road.** A side road that ends on a road that curves is laid as a hub whose kerb arcs are tangent to the host's **curved** edge, as long as the corner's lines meet within 25 m of the junction and no bend with a radius under 30 m lies within 25 m of it (a gentle bend, a road drawn as a curve through its points: the roads are not made straight there; the ground beside the junction is narrowed and widens as the roads part). Otherwise it is laid by claims, with its corners' arcs fitted tangent to the host's curved edge or to a bend's arc; a kerb radius too big for the bend is refused with the **largest radius that fits** ("make it that or smaller"), and the Lines panel lists the junctions laid by claims and why.

### The Junctions palette

The **Junctions** row (a fold-out row of the Item panel's Point tab, shown while a point of a road line is chosen; open or folded as you left it) has five things to place on the chosen point of the road line, which must be **between the road's ends**:

- **T**: a side road leaves the point. On a road that goes straight through it (it turns less than 15 degrees there) the side road leaves at a right angle on the side chosen under the buttons (**Left** or **Right**, looking along the road); on a road that turns at the point the point becomes a **square corner** and the side road goes straight on, the T of a road that turns.
- **Fork**: a side road peels off a road that goes straight through the point at 15 degrees, on the side chosen under the buttons (see *Forks* below).
- **Crossroads**: side roads on both sides of a road that goes straight through the point.
- **Square corner**: the road turns at the point with a square outer corner; the **Kerb radius** field of the row rounds its inside.
- **Bend**: the road turns at the point round an arc (20 m, or the road's least radius if that is more); the Bend radius field of the box changes it.

A side road starts with its first point at the junction (its kerb radius is the field of the row) and one more point 40 m away, and that point is **chosen**: drag it to lead the side road where it should go (the box beside it takes its fields), click the ground to add points. One press is one step: Ctrl+Z takes the whole junction back. A button that cannot be used is **greyed**, and hovering it says why, in the box beside the point too: the roads would meet at less than the 40 degrees a wedge needs (a turn so sharp that two legs of the road are closer than that), a crossroads where the road turns, a square corner or a bend where it does not, a point at an end, another road that starts or ends at the point already. What only the builder can tell (a point of the road too near the junction for the road to be made straight to it, a road with no room for the corner) is shown by the **preview**: the reason is written in red in the box at the point before Apply. The junction itself is laid as ever (the square corner, the side road and the hub: see "A square junction corner (a T)" above); the palette only sets the point's corner, its bend radius and the side roads' first points, and **Start a side road here** and the **Square junction corner** checkbox in the Item panel keep doing the same one at a time. (The palette places with a click; it does not take a thing dragged onto the point.)

## Sculpting the ground

The **Sculpt** tool (key 5) raises and lowers the ground within a circle, as Blender's proportional editing does, in any stage's
ground: a stage of the game (the edits are saved in a mod's edit list), a stage of a mod, and a stage made with a road line (sculpt after
Apply). The Item panel's Tool section sets how:

- **Stroke.** *Drag up / down*: press on the ground and drag the mouse up to raise the ground in the circle, down to lower it; the ground
  follows the mouse's height (Strength scales it) and the height reached is written beside the circle. *Brush*: hold the left button to
  raise the ground under the circle, Ctrl and the left button to lower it, and sweep the circle along. *Flatten*: hold the left button and
  sweep: the ground is levelled to the height of the place first clicked, or to a height typed in the panel.
- **The circle.** A ring on the ground under the mouse shows the radius, and white dots the points that will move (the bigger the dot the
  more of the stroke the point takes). The wheel sets the radius (1 to 300 m), Shift and the wheel in finer steps; Ctrl and the wheel
  move the camera along the view as in the other tools.
- **Curve.** How much of a stroke a point takes by its distance from the middle: *Smooth* (a rounded hill with a gentle foot), *Sphere* (a
  dome), *Sharp* (a peak) or *Linear* (a cone). The curves are whole-number maths, so the same stroke gives the same points on every machine.
- **What moves.** The points of the ground, and of the ground beyond the course's edge (the hills and banks the car does not drive on;
  the switch *Include the ground beyond the course* is on at first). An object (a tree, a sign) has no weight of its own: it rises and
  falls with the ground face it stands on, by as much as that face moved under it, and stays where that face did not move. The road, and
  the walls and fences, keep their points, and so does a point that ground shares with them (the edge of a verge stays level with the
  road); the switches *Include the road* and *Include walls and fences* let them move too (the road then moves with the ground, and a bump on the road is
  one the car drives over: the scene's collision follows the moved points as for any moved face).
- **Undo.** A stroke is one step (Ctrl+Z, Ctrl+Y); the points go into the edit list as moved points, the same as a hand move.
  The right button or Escape gives up a stroke while it is held. In a mode of a mod that takes the editor's moves (the connected rally's join editor) a stroke is an entry of the mode's document, *Ground sculpted* (the places it moved and how far, in as many entries as the text of each holds, one undo step; a stroke of more than 4096 places is refused with the reason, a smaller circle does it); the objects on the ground follow as in any stage and the stroke is shown at once, the course made again from the entries a moment later. A stroke is not begun while the last one is still being made.

**Road lines.** The ground of a stage made with a road line is sculpted after Apply. Applying the road line again makes the stage again: the
new ground takes the height the sculpted ground had over the flat at each place (ground the old stage did not reach stays flat), and the
Item panel says how many points were carried over; the stage's other lines are then applied on that ground, so fences and poles follow it.
Points of the road and verge, and anything sculpted with *Include the road*, are made flat again. A road line whose ground and road share one look cannot be told apart and gives flat ground.

## Painting and the eyedropper

Two gestures for dressing a stage without selecting faces one by one. Both work in a stage, in a mod's stage and in a mod's mode (the
connected rally's join editor, where the gift is kept as entries of the mode's document, one undo step like any other edit). Holding X or
I opens the **Paint and eyedropper** window (its close button puts both away until the next time X or I is held).

**The eyedropper (hold I).** Hold I and click a face: its whole look is taken, and the window lists it: the picture (the texture, with the
repeat and mirror its entry holds, and the picture over it), how the picture lies (its turn on the face), the four corner lights and
the switches. The look stays taken until another is, and the eyedropper is now up: a plain click on a face gives it the ticked parts of the
look (*picture*, *lay*, *light*, *switches*; the switches start unticked so that a stray click cannot make ground solid). The button
*Give to the selected faces* gives it to the selection. Escape (or the window's button) puts the eyedropper down so that clicks pick again.
Each gift is one undo step (the picture, lay, switches and the light together). Ctrl+T, the New face tool's "Copy the picked face's look"
and this are one code: Ctrl+T is the eyedropper's gift with only the picture ticked. A picture over a face's own stays unless *picture* and
*lay* are both given. In a mod's mode the lay is given with the picture only, the light is given as taken, each corner of a face getting the light of the taken face's matching corner (a bright top and a dark foot stay so), and the repeat and mirror of a mod's own texture entries are not carried. The lights go in the mode's document as corner-light entries (one for each light, a dozen corners to an entry), named by the faces' own centres, so a face is found again even when its texture was changed by an entry before. A Lighten or Darken stroke in a mode is asked a dozen picked faces at a time, one after the other as each rebuild ends, each a step of the document; the faces end up selected. A mode's course is rebuilt after each gift by the mod's program, which takes the time any entry of the document takes (about a second on a quiet machine).

**Paint mode (hold X).** Hold X and press the left button over the course, then sweep: a ring shows the brush (a sphere of the chosen radius
on the face under the mouse, 0.5 to 100 m; the wheel sets it while X is held, Shift and the wheel in finer steps) and the faces it will
touch are lit. What a stroke gives is set in the window: the *picture* chosen in the Textures window (Face's picture, not "Picture over
it"), the *taken look* (the eyedropper's ticked parts), *lighten* / *darken* by the light step (1 to 64 of 255, in every face that uses
the corners of the faces swept, as the Light section does), or *set light*: every corner of the faces swept is set to the value of the window's
Light slider (0 to 255; the same value as the Light section's Set uses, shared between them). A stroke keeps to faces of the kind it began on (ground, or walls), so a sweep
along the foot of a wall paints no wall; each face is given the gift once however often the brush passes over it. Nothing is changed until
the button is let go, and then the whole sweep is one undo step; the right button or Escape gives a stroke up.

Keys: X is already the grab's axis key (while a grab is going on it is that), and I is the editor's too; mods' commands may not use either (the mode
spec refuses them as it does the other keys the editor keeps).

## The texture browser

The browser is **a window of its own** (K shows and hides it, as does the button in the Item panel's "Textures" section),
docked by default under the view, between the shelf and the Item panel and above the status bar: a wide strip of
thumbnails, so there is one scroll (the grid's own) and no wheeling through the Item panel to find a texture. It can be moved and
resized like the other windows and stays where it is put. Its controls are in rows above the grid (Show, Filter, Size, how many are shown, what a click puts the
texture on, None, the texture chosen last, and the buttons "Collections..." and "By number or file..." that open the rest as small popups); a row
breaks where the window runs out, so a narrow window stacks what a wide one puts side by side. The Item panel's "Textures" section keeps the
picked face's two textures and, while the picture over a face is the target, the opacity controls. The window is for faces and lines: it is hidden
while the New object or Sculpt tool is up and while only objects are selected (the Lines tool uses it for a line's pictures: see "Pick..." below).

**"Pick..." buttons.** Where a line has a picture to choose (a wall's Sides, Top and layers, the road's, verge's, ground's, sidewalk's and kerb's pictures, a ford's water) its
button "Pick..." arms the browser: the button lights, the browser says "Click a texture for the section's verge (Escape gives up)" (the line's verge and the section's are two buttons, each with its own target), and the next texture
clicked there goes to that picture and nothing else changes (the faces selected and the texture new faces get are left alone). Escape, the same button
again or another tool gives the picking up. A texture the stage's table lacks is added first, as for a face. The number field stays. When a section's verge has the same picture as its sidewalks' top, the panel says so (the verge then looks like a second sidewalk) and suggests another picture for the verge.

- **The picked face's textures.** The picture of the face's texture (and of the second one over it, if it has one), with the
  texture's number in the stage's table, its picture and place on the sheet, its kind and its surfaces.
- **The grid.** A thumbnail of every texture of the game (each texture once, whatever stages have it) and of the pictures that
  the stages of the enabled mods bring. "Show" narrows it to everything, the favourites, a collection, this stage, a
  rally, a stage of the game or a mod; "Filter" takes words that must all be in a texture's name, its place of origin or its number; "Size"
  makes the thumbnails larger or smaller. Hovering a thumbnail names it and says where it comes from (the stages of the game
  that have it, or the mod and its stage). **A click puts the texture on the selected faces** as one step (undo takes it away
  again) and makes it the texture new faces get. A texture the stage's table does not have is added to the table first, as the
  [more than 256 textures](#more-than-256-textures) section says; a picture of another mod's stage is copied into this stage of a mod
  as a texture of its own, like the first selected face's (a mod in an archive cannot be copied from). With no faces selected a click only chooses the texture.
  The thumbnails are made as the grid scrolls to them (a few every frame) and kept; opening the panel waits for none. The picked face's two textures ("Face's texture", "over it") show their pictures too, including the fade textures a mod's course builder makes (kinds 16000 and up, which the game's own info has no record for): the thumbnail is the fade's sheet mixed from the pictures it names, cut at the place the course's own info record gives.
- **None.** The "None" button in the rows above the grid takes the picture the list is put on (the face's own, or the one over it) off the selected faces, as one undo step. A face with no picture of its own shows only its picture over it, as the game's water faces do (the picked face's panel says "none" for such a texture, not that it is missing).
- **Where a picture comes from.** Under the picked face's texture the panel says where it comes from: in a stage, the stage's table; in a course a mod's program builds, the source stage and its picture number (for a texture of a fade the builder made, "made by the builder" and the pictures it fades).
- **The browser's own lists.** "Show" offers "Default: Water", "Shadows", "Roads (tarmac)", "Gravel and dust", "Grass", "Verges" and "Trees", made from the game's textures (by the surfaces the game's texture info gives them (the grass: every cell of the texture is grass or none); the shadows are the shadow maps' pictures; the trees are the pictures the stages' tall tree walls are made of, trunks and foliage, found by looking at every stage's walls). They cannot be changed; "Copy to a collection of mine" makes a collection of the player's from the one shown.
- **Favourites and collections.** The star at the top right of a thumbnail (it shows when the mouse is over it, and stays on a
  favourite) makes it a favourite. A collection is a named list of textures: type a name and press "Make collection", then
  right-click a thumbnail to add it to a collection or take it out (in "Show", a collection is a list of its own, with "Rename" and "Delete"
  under it). The favourites and the collections are kept in `var/rc2k_texture_sets.toml` (the join editor will share it). A texture a list names that the
  game and the enabled mods no longer have (a mod taken away) stays in the list, shown red with the word "missing". A file the program
  cannot read is left as it is and said in the panel, with the reason, and nothing is written over it.

Wherever the editor names a stage of the game by its number (the browser's "This stage" and per-stage sources, the pickers' "in stage ...", the Rallies window, Stage details, messages), the stage's menu name follows the number: `21 Port Soderick`.

In the rows above the grid, "Use for new faces" and "Show a face with it" act on the texture chosen last.

**The picture over a face's own.** A drawn face may carry a second picture, laid over the first the way the first is laid and
showing by an opacity at each of the face's four corners (0 clear to 255 full; the connected rally's fades between two roads' pictures
are made so). The browser's switch "A click puts a texture on" chooses which picture a click sets: **Face's picture**
sets only the face's own (a picture over it stays),
**Picture over it** sets only the second picture of the selected faces (it shows whole at once on a face that showed none:
full opacity at its corners), as one step. With that choice the section offers the opacity: a slider and **Set**, which gives every
picked corner (Tab picks corners; with faces selected, every corner of them) that opacity in the faces that use it;
**Fade along the picked corners**, which makes the opacity go from 0 at the first corner picked to full (255) at the last,
each picked corner taking how far along the way from the first to the last it stands (a corner beyond an end takes that
end's), so a fade over a stretch of road is made by picking a corner at its start first and one at its end last, or boxing
the corners; and **Remove picture over it**, which takes the second picture and its opacities off the selected faces. The
opacity of the fourth corner shares its byte with the face's direction flags, so it can be a few below what is asked (249 at
most). Each is one undo step. They are saved as `[[change]]` entries (`second_texture`, and `second_kind`, the face's own turn) and `[[opacity]]` entries of the
[edit list](#the-edit-list); in a course a mod's program builds they are made by the program's mode (the connected rally's join
editor keeps them as entries of its document: [Mod programs](Connected-rally-internals#the-connected-rallys-join-editor)).

## Textures and surfaces

A face's **surface is the one its texture has** (the game keeps the surface kind with the texture, one per
cell of it, not with the face), so a surface is changed by putting a texture of that surface on the face:
select faces and click a texture in the browser. The scene shows the new texture at once; undo and
redo cover it. "Show a face with it" (under the browser) flies the camera to a face that uses the chosen texture. A face with a
second texture of its own gets the new one on both of its triangles. The look is saved as a `[[change]]`
(the old look is kept in the list as the check).

### The picture on a face

A face has no texture coordinates of its own: its type byte's low three bits (the *order*) say which corner of the picture each of its
four corners takes, and the eight orders are the eight ways of laying a square picture on a face (four turns, each mirrored or not).
The Item panel's **Picture** section (with faces selected; one undo step, saved as the faces' looks) changes how the picture lies:

| Button | What it does |
| --- | --- |
| Turn left, Turn right | A quarter turn of the picture on the face, counter-clockwise or clockwise as seen from above (the top view, z up) |
| Flip along, Flip across | The picture reversed end to end along the face's longest edge, or side to side across it |
| Lay along the longest edge | The picture's right runs along the face's longest edge (a picture laid from above is laid by the face's corners again), turned the least from how it lies; a road face turned across the road is set right with it |
| Lay from above | The picture is laid from the world's x and z at the scale nearest to how it is now (4, 8, 16 or 32 pixels a metre), so faces with it join without a seam whichever way they lie. The game repeats the whole texture page from above; a picture that is a part of a bigger page (a cell of it: most of the game's textures) gets a *place of its own* on its texture (below), so it repeats inside its own cell and never shows its neighbours |
| Repeat x2, Repeat /2 | The picture repeats twice as often or half as often: a picture laid from above goes to the next scale (the game has four); otherwise the part of the picture that shows grows or shrinks, and past its own place on the page it repeats inside the place |
| Mirror across, Mirror up/down (tick boxes) | Each repeated copy of the picture is flipped against its neighbour along the picture's u (across: sideways) or along its v (up and down), so the edges meet on that axis and a picture that does not tile shows no seam; across alone keeps trees upright. The boxes show their state for the selected faces (ticked when every face's picture has it, marked "mixed" when only some do; a click on a mixed box ticks all). They show only once the picture repeats (Repeat x2). A picture that is a whole page mirrors over the page, one that is a part of a page inside its own place |
| Shift < > ^ v | Moves the part of the picture that shows by a quarter of its width or height, and a picture shifted past its place wraps round inside it |

A button that cannot work on the faces selected (Repeat x2 on a picture that is a whole page, Shift or Turn on a picture laid from above, and so on) is greyed out before the click, and hovering it gives the reason the click would be refused with; the rule is the same one.

A texture of its own may carry a **place**: four u16 (least u, least v, most u, most v, 8.8 pixels) at byte `0x30` of its 0x80-byte info record (always 0 in the game's own records, which repeat the whole page). Every renderer wraps the texture coordinates of such a texture inside the place, holding them half a texel inside so the filter never reads the neighbouring picture (the smaller mip levels still mix a little at the place's edge). A texture's record may also ask for the **mirrored repeat**: bit 0 of the u32 at byte `0x38` mirrors across (along u), bit 1 up and down (along v), each alone or both (0 in the game's own records, a plain repeat); every renderer follows it by flipping each copy of the place against its neighbour on those axes (the same rule on the GPU, GL ES and software renderers). A picture mirrored on an axis moves by two places along it where a plain one moves by one, so Shift and Repeat keep what is drawn. The record travels as it is in the extended course's `TINF`, the edit list's `[[texture]]` and a mod program's entries, so old files read the same and need no new section; a program older than this change ignores the place and shows the neighbours. Repeats are limited by the record's 255.99 pixels (a 64 pixel place repeats up to 3 times, a 128 pixel one twice).

Turning, flipping and laying along only change the corner order (the faces' looks, as ever). Laying from above, repeating and
shifting need a **texture of their own** for the faces: the same picture with another mapping or window, made like a texture added
from another stage (it is numbered from 256, after the stage's own) and shared by every face given the same placement. A stage of a
mod keeps it in its course (the extended format); the edit list of a stage of the game keeps it as a `[[texture]]` entry (the
kind of the game's texture it shows and its info record in hexadecimal), in the same undo step as the faces' looks; the stage then
loads in the extended course format. A texture holds its picture's coordinates in 8.8 pixels up to 255.99 pixels, so a 256 pixel picture
can be zoomed into and moved inside but not repeated by Repeat x2 (that is what Lay from above is for; a smaller picture repeats up to
256 pixels); the button then says so. The table has room for 1024 textures: when it is full the button says so. A face whose picture is laid from the world does not turn or flip (the corners decide nothing):
Lay along the longest edge puts it back to the corners' layout first. In a course a mod's program builds (the connected rally's join editor) the Picture section makes *Texture of faces* entries of the mode's document (with `order`, `second_order` and, for a picture laid another way, a `record`) and the click on a texture of the game's list that the course's table lacks makes a *Texture added to the course's table* entry; the course built again carries them in its table past the first 256 (the course's own entries lay a kind's picture another way by a record of their own), and the texture is then chosen as on any stage (new faces and walls get it). The mode must take texture edits (the join editor does); another mode that does not refuses the section with that reason.

### More than 256 textures

A face names its texture with a byte, so a stage has 256 textures. A stage of a mod may have up to 1024: a texture of the
browser that the stage's table lacks is added to it when it is clicked (the panel's "By number, or from a file" form,
"Add: stage ... texture ...", does the same for texture *n* of the game's stage *s*): its kind (which picture and
which part of it) is listed in this stage's table as the next texture past the last (256, 257 ...), unless the stage has that
kind already. The scene is made again at once with the new texture, which is put on the selected faces at once (or can be chosen later and put on faces or
used for new faces) (undo and redo cover it as any texture). The texture's **picture is loaded with the stage**: the stage's
picture lists get the picture the kind names (the extended course lists it), so a texture of any stage draws. A texture that animates
in its stage (water, say) is added with its animation and brings the textures it shows in turn (the ones the stage has already are
used as they are); its tint comes with it.

**Your own picture.** In a stage of a mod, choose a texture in the browser (the new one is to be like it: its surface), open "By number, or
from a file", type the name of a PCX or PNG file in "Picture file" (a path, or a file inside the mod's folder, at most 256 x 256 pixels; the **Choose...** button under the box picks it with the system's file picker) and press "Add it as a texture".
The picture is made a PCX in the stage's folder (`stages/<name>/tx0902.pcx`, 0904 ... up to 0988: [a stage's own pictures](Mod-stages#the-stages-own-pictures)), the texture
is the whole picture, and it is listed as the next texture. The stage has to be saved in the mod first (a new stage is, as it is made).

**What is saved.** "Save the stage" writes the course in the plain format whenever every texture of its faces is below 256
(the stage of a mod then reads on the game's own format and the added textures not used are not kept), and in the
[extended course format](Course-files#the-extended-course-format) when a face uses one of 256 and on (the table's kinds up to
the highest used go with it, and the frames of the animations among them, with their pictures, records and tints). The edit list
of a game stage carries such a texture as a `[[texture]]` entry (a kind and a record); a list that names a texture the stage's table and its own entries lack is refused when saved
with that reason. The game reads either format from a stage's `cdat00c`; a file of the extended format that is not whole is
refused with the reason (the mod is refused at start, as for any course that is not one the game can run).

## The scene made again

Some edits cannot be shown by changing the stage's tables in place: faces added or deleted, objects taken
away or put back, a face moved into another cell. The panel then says so, and about a second after the last
edit (or at once with R or the button) the editor loads the stage again, with the edits in its course, and goes
on where it was: the camera, the selection and the undo steps stay. It takes a stage's loading time, with the
loading picture. Faces added in the meantime are drawn as green outlines. Edits of a look, a texture, a switch, a place
and taking a drawn face away are shown at once without it.

## Collision follows the moved geometry

There is no separate collision data. The game's ground search (which face is under a point and how
high it is), its wall contacts (the wall bits of a face's switches) and the contact when a point of
the car crosses the edge of the drivable ground all read the same course file as the picture does: the
faces (their four corner numbers and switches), the points they name, the cells the faces are grouped
into, and the faces' normals, which the stage load works out from the points. The edit list is
applied to the file before any of that, so the game builds the ground, the walls and their edges
from the moved points exactly as for a stage that had been made so: a wall moved in the editor stops
the car where it now stands. (A "wall" of the game is the shared edge between a ground face whose
switches have the one wall bit and another that has the other; the edge of the ground itself acts as
a wall too.) The wall the editor adds is made so: its ground faces get the wall bits, and the game's own code
(`rc2k_decomp`'s test) finds a probe crossing the line stopped by it, in either direction, and finds the same
ground under it as without the wall. The upright fence faces above only draw. The editor does not run physics, so its own view does not
show collision; race the stage with the mod on. A ground face given a wall bit stops a car at every edge it
shares with a face that has the other bit (or both): marking a face for one wall can make another edge of it a
wall too, where its other neighbour has the other bit.

## Saving

The panel's "Mod" field names the folder `mods/<name>/` the edits are saved into: the mod that
already holds an edit list of this stage (if one is in force), else `stage_edits`. "Save into the
mod" writes the stage's edit list there. A folder that is not there is made, with a `mod.toml`; a
new mod is switched on when the editor is closed (it holds only what was just made; a mod you switched off stays off, and the "5 Mod on" step of the strip switches it on). When the editor is closed the game reads the `mods`
folder again, so what was saved is in force at once, with no restart (a rally of the mod that names a saved stage
can be raced from the menus; a mod folder made by other means, outside the game, is still found at the next start). A mod that is a `.zip` is refused: archives are read, never written. A folder that exists but was not made by the editor (its `mod.toml` does not have the editor's author line, like a sample or downloaded mod) is asked about before the first save into it in a session: "Save into it anyway", "Choose another name" or "Cancel". After every save the panel's line names the mod's folder and display name, and when the mod is off says so: switch it on in the options menu's mods page to race it or open it in the editor (a new mod says it is switched on when the editor is closed). The list is the
whole of the stage's edits, so a face put back after an earlier save disappears from the file at the
next save, and a list with nothing in it removes the file. The saved list says what it holds: faces taken away,
points moved, faces and points added, looks changed. A point added for a face that was deleted again is left
out of the saved list (the others numbered anew), and a face that uses a texture the stage's table has no entry
for is refused when saved and when the stage loads.

If several mods hold an edit list for the same stage they are all applied in the mods' order; a mod whose list changes
what an earlier one's does is refused, with the reason on the mods page. The rules are in
[Several mods](Mod-stages#several-mods). The editor itself starts from the list of the one mod it saves into. The
mod's `mod.toml` that the editor makes, and what it writes where, are in
[What the stage editor writes into a mod](Mod-stages#what-the-stage-editor-writes-into-a-mod).

## The stage's map

The **Make the map** button at the foot of the Stage details window (for a stage saved in a mod) draws the stage from above as
the game's own maps are drawn, once, and writes it into the stage's folder in the mod in the two ways the game keeps its maps, so it
travels with the mod:

- the race's minimap, `map.sq`, in the map's own scale (the places the route's markers carry stay, so the car is where it
  was; it needs a stage made from a road line, whose route carries them);
- the stage page's picture, `menu.png` ([Mod stages](Mod-stages#menupng-the-stages-picture-on-the-stage-page)): the same map fitted to
  the page's room (turned a little where that makes it larger), the land fading softly into the page at its edge, the page's own two flags
  at the route's ends.

The map is coloured as the game's own minimaps are: open grass pale green, rough ground a yellower green, gravel and dust buff, mud
brown, snow white, ice pale blue, water blue and tarmac that is not a road grey, the colours running softly into each other
like a printed map's. Where the stage has no ground (beyond its land, the editor's flat filler) the nearest land's colour goes on,
fading toward the paper. Thin brown **contour lines** are drawn from the stage's ground heights (every 5, 10, 20, 50, 100 or 200 metres,
whichever cuts the stage's height range into 24 lines or fewer, every fifth bolder; a range past 4800 m is cut into 24 equal steps); where the stage has no ground the heights
are continued smoothly from the land's edge so the contours go on. Water stays blue over them, and the side roads (yellow with a
black casing) and the route (red with a yellow glow) lie over everything. Every line and edge is anti-aliased: the map is drawn at
four times its size and averaged down.
The window shows the picture first. "Save it in the mod" writes both files; when the stage already has either the window says so and the
button reads "Replace them", and "Leave it" (or Escape) changes nothing. The stage must be saved first. Nothing is drawn unless
the button is pressed, and the game never makes either file at the menu or in a race.

## New stages

A new stage is a **stage of a mod**: the folder `stages/<name>/` of the mod holds its `stage.toml`, its course
(`cdat00c`) and, optionally, its settings, route map, sections and pictures ([the folder](Mod-stages#the-stage-folder)).
The new stage is driven **as its base stage**: only the course is the mod's. A stage of a mod is raced from a
[rally of the mod](Mod-rallies-and-cars) that names it (`stage = "name"`, or `stage = "mod:name"` for another mod's),
or opened again in the editor (the stage choice lists the stages of the mods after the game's courses,
`name (mod id)`). The files are part of the mod's fingerprint: a replay made on the stage says so, and the replay checker
names the stage.

**Making one.** Choose "new stage" in the list of stages ([Opening it](#opening-it)): the editor opens on a blank flat stage (not on a stage of the game) with the form (a window of its own, "New stage of a mod") open. "Look from" names the game's stage whose textures, sky, light and weather the new stage has (they are its base stage's): choosing another opens the blank stage again in that look, and the scene shown is the preview. Choose the mod in the **Mod** list: the mods of the mods folder, the ones the editor made first and then the others marked "(not made by the editor)", each as its id with the mod's name beside it, so a stage is added to a mod that is there in two clicks; the list opens on the mod the last stage was made in (`last_stage_mod` of the [interface settings](#size-of-the-interface-and-compact-mode)), or on the tool shelf's Mod field's mod when that is one of the list. The entry "(a new mod...)" shows a field for the id of a mod to make; it is the list's first entry while the editor has made no mod yet, and the last once it has. A mod the editor did not make is asked about before the stage is written into it (as Save asks), and a stage name the mod has already is refused with the reason. Give the stage a **Name** (the one field: the stage page and the lists show it) and press "Create the stage in the mod" (the mod is the list's, which is also the tool shelf's "Mod" field). The stage's folder name follows the name (`Glen Ford` is `glen-ford`) until you press **Type a folder name** and type your own. The stage's description starts empty, not the base stage's text, and the stage page shows none until one is typed in Stage details ("Use the base stage's text" brings the base's back). Saving (Ctrl+S) before that opens the form and says what to fill in (the stage's name; the form has the same "Mod" field as the tool shelf). The same form is opened by the shelf's "New stage..." button (under the Mod field) and by the Item panel's "New stage of a mod from this one..." button on any stage of the game opened from the list, to make a copy of it. It is a window of its own with each label beside its field. When the stage is made, the form closes, the camera stands behind the car (not where it was in the old stage), the Lines tool is up and the status line says to draw the road:

- *Flat ground with a straight road*: tiles of 8 units, six tiles of ground each side of an eight-unit road, a
  route of checkpoints along it both ways (seven checkpoints to the start line, a split about every 30
  checkpoints, a finish, seven after it) and a replay camera every 24 checkpoints. The road's and the ground's
  look are the opened stage's (its road; its ground the look of the commonest *picture* among the ground faces that do not touch the road, with no picture over it, whichever way the faces turn it (a game stage lays its grass turned every way, so counting each turn apart would let a tidy paved look win): the faces beside the road carry the pictures that make its edge, which on all the ground would be a stripe on every tile). A road line started on the stage takes the same three looks; a line already saved keeps the pictures it has. A road line's verge, sidewalks and ground are laid by each face's corners with the picture's edge on the road's side, as the game's stages lay their verge, the far side mirrored (a picture of a stage that is laid from the world's x and z is given the same picture laid by the corners), so each picture runs along the road and round its bends, a picture once to a face as the road's own; the pieces a junction cuts the verge and ground into are laid from above instead (a picture laid by corners would squeeze on a piece of any shape), so beside a junction the picture changes direction. The form asks for the starting road's length in
  metres (the **Length of road (m)** box, shown with its checkpoint count: 8 to 4000 checkpoints, about 8 m each); it is only the straight road the blank stage
  starts with, and a road line laid later replaces it.
- *A copy of this stage as it is now*, with the edits made so far in it. The copy holds the game's own course data
  (made from the player's own files): keep it to yourself and do not share a mod that has one.

The stage is written into the mod (a mod that is not there is made, and switched on when the editor is closed), refused if the mod already has a stage of that name, and the editor goes
on in it, loaded again from the saved file: from then on the panel saves the **whole course** ("Save the
stage"), with every edit in it (faces taken away left out), and undo starts again from the saved file.

**What a saved stage must be.** The course must be one the game can run: both routes, a first checkpoint and a chain,
a timed place on each, every texture in the table, a size within the game's room. The rules and the refusals are in
[the course](Mod-stages#cdat00c-the-course); the mod is refused whole at start, naming the file, when its stage is not.

### Stage details

The Tools window's **Stage details** button (under "Extras") opens a window with what a stage of a mod sets itself over its base stage's, kept in its `stage.toml` ([the keys and ranges](Mod-stages#stagetoml)):

- **Description**: the stage page's text (up to 400 characters, shown on the page in at most five lines; the box wraps its lines and is as tall as those five); left empty, the base stage's.
- **Length** in metres (100 to 500000; the page shows it in the player's units; left as it is, the stage's route from the start line to the finish, which the box follows as the road changes), **Temperature** in degrees Celsius (-40 to 60) and **Start**, the time of day the stage starts at (`16:20`; the page's start and finish times follow it).
- **Total time** (`1:30`, or minutes): the page's total, and the finish is the start plus it. Blank is made from the class times (the hint shows it), as the game's stages' totals follow theirs ([how](Mod-stages#stagetoml)).
- **Road surface**: the shares of tarmac, gravel, mud and snow in per cent, all four, adding up to 100. Where the stage sets none, the boxes show the shares of the stage's own route (per cent of its length on each surface, from the faces it is driven on; the line under them names them), and that is what the page shows. **Fill from the road** makes them the stage's own (written to `stage.toml`, and kept when the road is changed later); **Back to the road's** (shown once they are set) takes the setting away again. A route with no road surface to count shows the base stage's.
- The fields are never empty: they show what the stage page shows. A stage of a mod shows its own figures where its `stage.toml` has them and the base stage's from the game's stage tables where it has not; a stage of the game, or the look a new stage takes from another stage, shows the game's own description, length, surfaces, temperature and start time. A figure that is not the base's is drawn in colour and the label says what the base's is. A figure left as the base's (or emptied) is not a setting and is not written; when the stage looked from changes, the figures that were the old base's follow the new one. A refusal under the fields says which figure is not right and why.
- "Save the details" writes the manifest of a stage already in the mod; for a new stage the details are written when it is created, and with every later save of the stage.

**Computer drivers' times.** The section under the road surface shows and sets the times of the computer drivers, ([the keys](Mod-stages#the-computer-drivers-times-times)). The times are typed as hundredths of a second (`8345`) or as minutes and seconds (`1:23.45`), each box labelled (Class 1 to 4, Split 1 and on, Finish) with the time it makes written beside it as `m:ss.cc`. The window reads the course: its timed places (the splits and the finish) and the route's length, with **Use the route's length** putting that in the Length field (the times are fitted from the Length field: the base stage's four class times scaled by the length over the base's, shown as "Fitted: ..."). The four **Class times** boxes show the fitted times as their hints; type all four to set them. **Quick mode**: one box per timed place for the fastest rival's time there (hints show the times the class time gives, by each place's share of the route), and a **Gap between rivals** (hint: a twelfth of the finish time, the game's own proportion); "Fill the fastest times from the class time" fills the boxes, "Clear the fastest times" empties them all. Every rival then has the fastest times plus the gap for each place down the field; the first ten make the stage's ten best times. **Full mode** shows the table of all 90 rivals by timed place, each row with Edit (type a row's times and press Set), and a row set by hand is drawn in colour, kept when the fastest times or the gap change, with "Back to the quick mode" to take it back. A refusal under the fields says what is wrong: a time out of range, times that do not rise along the stage (class times too, and rivals' finishes), fewer or more boxes than the course has timed places, a gap without fastest times, three class times of four. The times are saved with the other details (a `[times]` table; blank is not written). **Measure with the game's driver** (at the top of the section): the stage is driven once by the game's own computer driver, off screen and on a clock of its own (a hundredth of a second a step, nothing drawn or heard, so it takes some seconds and the same stage always gives the same times), and the times it took fill **all** the stage's times at once: the four class times, the fastest times at each timed place and the gap, and the arcade clock. The class times keep the proportion the game's own stages have between the driver and the classes (the driver's time on each of the game's 36 stages is built in, measured the same way), so a stage as hard as its base is as fast for the rivals as the base; the fastest rival is as fast as the driver on each part of the road, scaled to the first class time; the class times are also 5 per cent slower than that proportion (a new road is not one a player has practised); each arcade number is the seconds the driver took on that leg of the arcade's own run of the stage (which goes the other way round) with 30 per cent over, rounded up. The button needs a saved stage (the run reads the mod's files, with only that mod switched on), shows a bar and a **Cancel** while the two runs go (the single rally's, then the arcade's), and the result is kept in the stage's manifest (a `[measured]` table, [the keys](Mod-stages#what-the-stage-editor-measured-measured)) at once, so that it is not run again; **Measure again** runs it anew after the road has changed, and **Fill the times from the measure** puts the kept measure's times in the boxes again after you typed over them. Until a stage is measured the window says its times are estimates (from the route's length and the base stage's pace). A measure whose timed places are not the road's now (the splits changed) is shown in red. If the driver got stuck for good somewhere (up to three places in a run) it is put on further along, as it is in the test runs, and the window names the checkpoints: the times are then a little shorter than a driver that did not stick would take, and the place is worth a look. A driver stuck at more than three places cannot drive the road: nothing is filled, and the window lists the checkpoints so that the road there can be mended (a wall across it, a gap) before measuring again. A measure that fails says why in red under the button; **Cancel** stops the run and keeps what the stage had.

**Arcade clock.** The section under the computer drivers' times shows and sets the arcade's clock ([the keys](Mod-stages#the-arcade-clock-arcade)): the start time and one extension for each split of the course's route, in seconds, with the length of each leg (the way from one timed place to the next) shown. Blank boxes are the base stage's pace over each leg (the hints); "Fill from the base's pace" writes those numbers in the boxes to be changed, "Clear the clock" empties them. The numbers must be all typed or all blank, each 1 to 999, and as many as the route has legs (the start time and one for each split); a clock of another length than the route's is shown in red and is refused when the stage is saved, with the reason.

The name, the map picture (a road line's stage has its own route map, `map.sq`), the wind and the weather's words of the page and the pictures are the base stage's; the sky, light, fog and weather along the stage are the [Sections](#sections-look-and-weather-along-a-stage) window's.

## Sections: look and weather along a stage

The Tools window's **Sections** button (under "Extras") opens the Sections window. A stage of a mod can be cut into
[sections](Course-sections): stretches between two checkpoints, each with a look of its own (light, fog, sun,
the cars' lights, rain or snow and the sky) that changes gradually between two checkpoints or all at once.

- **The list** shows each section with where it starts, whether it has a look of its own and where its look changes.
  The first section always begins at checkpoint 0.
- **Add a section**: the checkpoint it starts at is typed, or "Here" (the checkpoint nearest the camera, the one the
  preview follows), or "Pick on the route" and a click on a dot of the route (a right click gives up). A name, and
  "Look of": the stage's own look, any stage of the game's, or a stage of a mod's. Where there is room the look comes in over the 20
  checkpoints before the section.
- **The selected section**: its name, its start, "The look changes gradually" with the number of checkpoints it takes
  (it is the section's own where the section starts; at most the room after the section before), its sky (the stage's object slot), a
  look to take (another stage's, whole) and the look's figures: the dark, lit and fog colours, the light's level and
  strength, the sky's and sun's turn, the sun's height, how much rain or snow (least and most) and whether it is snow,
  and whether the cars' lights are on. Delete takes the section away (the blend of the one after it with it, when it no longer fits).
- **On the route**: while the window is open each section is drawn along the route in its colour, a gradual change
  thick and passing from one colour to the next, the sections' starts with a name, the camera's checkpoint in white.
- **The preview**: "Show the look at the camera" makes the scene wear the look in force at the checkpoint nearest the
  camera (the same look the race puts on at a car's place), and the sky of the section; off, the stage's own look.
- **Undo and Redo** buttons of the window are the editor's own Ctrl+Z / Ctrl+Y: a change of the sections is a step on the editor's one timeline, taken back in the order it was made among the stage's edits, the object properties and a mode's document, whichever window has the focus; dragging a slider is one step.
- **Several mods with sections for a game stage**: when more than one mod, in force or only installed, keeps sections for the stage,
  the window lists them ("Mods with sections for this stage": the mod's name, its number of sections, and which one the race uses;
  hover for why). Clicking one loads its sections for editing (after the open ones are saved or undone) and makes it the mod
  Ctrl+S saves into. The race's rule does not change: it reads the first mod in force that has sections and leaves a later one out
  (the mods page says so); a mod only installed is not read by the race at all.
- **A new mod's sections**: on a stage of the game the list is always shown, with a name field and two buttons under it.
  "Start from the stage's own (a new mod)" drops the sections shown (after the open ones are saved or undone) and opens one plain
  section in the stage's own look to add sections to; "Copy into a new mod" puts the sections being edited, looks and all, into the
  new mod and leaves the mod they came from as it is. The name follows the rules of the tool shelf's mod name and is refused with the
  reason when it is not a mod's or an installed mod (folder or archive) has it. Ctrl+S makes the mod (as the shelf's mod is made) and saves
  the sections into it, and the mod then appears in the list. Saving into a new mod is allowed while another mod in force gives the stage
  sections: the race reads the first in force and leaves the later one out until the other is switched off.
- **Saving** (Ctrl+S) writes `sections.toml` and the look files into the stage's folder, which the race reads as it
  reads a hand-written file ([the files](Mod-stages#sections), [the format](Course-sections)); a stage with no
  sections (one section with the stage's own look) has neither file. A stage of the game is edited as an
  edit list: its sections are saved beside the list in the mod's folder (`srclvls/level<NN>/sections.toml` and the looks),
  and the race plays them on that stage while the mod is on (off, the stage's own look); they are opened again with the
  edits (also while the mod they are saved in is off, as a mod the editor has just made is: the editor shows what the mod keeps). A stage has one set of sections: when another mod in force already gives the stage some, the save is refused
  and says which mod to save into, and a mod that gives a stage sections an earlier mod gave is left out, as one whose edit list overlaps. A refused section (one that starts at
  or before the section before, a blend that begins before the section before's, a section at or past the finish) says why.

## The edit list

What the editor saves for one of the game's stages is an **edit list**: the file `srclvls/levelNN/cdat00c.edit.toml` of
the mod, applied as the stage's course is read. Its tables, keys, limits, refusals and a complete example are on
[the edit list](Mod-stages#the-edit-list) of [Stages of a mod](Mod-stages); the rules of several mods' lists for one
stage are in [Several mods](Mod-stages#several-mods). The list is applied before the game takes the course apart (the
points added, the faces added, the looks changed, the points moved, the faces taken out, the cells' records rebuilt), so
the route's markers keep to their faces. A stage with no list is not touched.

Code: `rc2k_core/src/stage_edit/` (the rules: the course file in lists, the edit list, undo and redo,
several mods' lists put together (`merge`), the move handle's geometry (`handle`), the gamepad's
mapping (`pad`), the words, picking and the view's projection), `src/mods/` (reads the mods' lists at
start), `src/editor/` (`load`: applying the list as a stage loads;
`run`: opening it, the loop and loading the stage again; `panel`: what the mouse and keys do and the overlay; `layout`, `item_panel`, `tool_ui`, `textures_ui`, `stage_ui` and `help`: the windows; `state`: what the scene was made from;
`save`: writing into the mod). `rc2k_core::stage_edit::build` makes the new faces and walls, `look` is a face's look and an added face.
