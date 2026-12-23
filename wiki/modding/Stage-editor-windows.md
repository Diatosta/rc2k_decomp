# Stage editor: the windows and the keys

*Category: [Modding](Modding)*

The editor's windows (the Item panel, the shelf, the status bar, workspaces, the outliner, the Rallies window, the next-step strip and the test drive) and the Blender-style keys. Part of the manual of the [stage editor](Stage-editor).

## The windows

The editor lays its windows out as Blender does, inside the game's window (800 by 600 as well as wide ones):

### The item panel

- **The Item panel on the right** (N shows and hides it). **Its top is the same rows in the same places whatever is chosen**, so no button slips from under the mouse as the choice changes; it does not scroll. First a **build status line**, always one line, empty while nothing is being built: "Up to date: applied" (green), "Changed, not applied" (amber; with the preview on it adds whether the preview shows the change yet), "Applying: 42%" or "Building the preview: 42%" (blue, while a build runs; once the roads are built an Apply goes on to "Applying: laying the stage on the new roads", "Applying: writing the new stage" and "Applying: the other lines built again, 2 of 5"), or the reason in red ("Cannot be built: ...", "Preview cannot be made: ...", and "Not applied: ..." for an Apply the builder refused after it started, which stays until the line changes or another Apply starts; the join editor's course says "Not built: ..." the same way; a **Show the problem** button comes beside it when the refusal has a place); in a program-built course it says "Building the course again: 42%" or "3 changes are not built yet: the course shown is the one built before". A line just begun, with fewer points than its kind is built from (two for every kind), is not a fault: the line says "Click the ground for the next point" in the plain colour until it has them. A text too long for the panel is cut with dots and its whole is in the hover.
  Then **what is chosen** ("Face 1599", "3 faces selected", "Corner: point 12", "Road line 1: point 2 of 3", "Wall line 1: no point chosen"), and **what is open** ("Stage 73", a stage of a mod with the mod and the stage it looks like, or the target of a mod's mode such as "wales_fwd - Connected rally joins") with an "unsaved *" mark, each one line cut with dots (whole in the hover); hovering the second tells what has been edited so far (faces deleted, points moved, faces and points added, looks and lights changed, and the open mode's entries).
  Then the **action row of the tool that is up**, always there (greyed while there is nothing to act on), so what ends the task is in reach however far the body is scrolled: with Move, "Delete" (also in a mod's mode; "Put back" when they are all away) and "Hide"; with New face, "Make the face (Enter)", "Last corner back" and "Clear"; with Lines, "Apply (Enter)" and "Delete the line"; with New object, the Objects window; with Sculpt, the kind of stroke.
  Then the **tool's own row**: with Lines, **New line: Road | Wall | Poles | Stream** (below); with Move, **Pick: Faces | Corners** (Tab switches); with the other tools and a mode's tools, the tool's short hint (the rest in its hover).
  **What comes and goes is at the panel's foot**, under the body, so nothing above it moves when it appears: the junction offer of a road just begun, the chosen line's attachments ("Attached to ...", "Let go") and joins, the warnings of the last build (each with Show it), and the note that the scene shows the edits a moment later; a foot longer than two fifths of the panel scrolls in its place.
  With a line being edited **tabs** come next, each scrolling on its own: a road line has **Point** (the chosen points: bend radius, square corner, split, height, reach, a side road, the Junctions row, the buttons that start a section or make a ford, the Point box button), **Section** (only where a section starts at the chosen point), **Line** (the tool's options, the road's looks and widths) and **Ford** (only where a ford is); a wall line has Point, **Look** (the presets), **Wall** (the settings by hand) and **Along the road**; a line of poles has Point, **Poles** and Along the road; a stream line has Point and **Stream** (its widths, depth, bank, sink and pictures). The tab chosen is kept for the kind of line; a tab the chosen point does not have is left for the first one, and comes back when the point has it again. Without a line, or with another tool, the body scrolls (one scroll: the texture grid is the Textures window's) in a fixed order: **the
  tool's options** ("Tool: Lines", "Tool: Move" ...), the selection ("Item", for the Move, New face and New object tools: its
  coordinates, typed in place: for one corner its x, y (up) and z, for several corners their centre (a change moves them all by it); several selected faces have no one position, so the section only says how many they are.
  A value is taken when the field is left (Enter, Tab or a click elsewhere) and is one step of the session, with undo),
  "Face" (what the picked face is, and its switches: solid wall,
  the car does not drive on it, wet surface, on the selected faces, each with a tooltip saying what it does (a solid wall is
  an invisible wall at the face's edges; a wet surface gives the wheels the grip of wet ground whatever the texture, the
  face's looks do not change)), "Picture", "Light" (below), a mod's own sections, "Textures" (the picked face's pictures and the button that opens the
  [texture browser](Stage-editor-objects-and-pictures#the-texture-browser), which has a window of its own), and the stage of a mod with the new stage form. With several faces selected the panel says how many, and what is changed there changes all of
  them as one step of undo: deleting them or putting them back (all away: put back; else the ones still there are taken
  away), a switch (one the faces differ in is marked "mixed", and a click sets it on all of them), and a texture clicked in
  the browser (the faces' places are not typed).

### The shelf, the status bar and the rest

- **The tool shelf on the left** (T shows and hides it) is a short bar that never scrolls and groups that fold. The bar: the tools as
  buttons (Move, Face, Object, Lines, Sculpt, keys 1 to 5 in their tooltips; the one that is up is lit), then **Save** (marked "*" while there are unsaved edits), **Undo** and **Redo**, then **Help** and **Close**.
  Under it the groups, each opened and folded with its header, in this order: **Stage and mod** (Sections, Stage details, Pace notes, the Textures, Objects and Outliner windows, Rallies, the mod's name and New stage: the stage's own menu, so it comes first), **Mod modes** (the modes the mods offer, and the open one's tools and commands, when there are any), **Workspaces** (see [Workspaces](#workspaces)), **Edit** (Show hidden, the merges, Copy picture;
  deleting faces and hiding them are in the Item panel's action row), **View** (the faces deleted and their list, wireframe, gaps, overlaps, a mode's overlays),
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

  **Searching the help.** The field at the top of the window (Ctrl+F while the help is open takes the keyboard to it) filters as you type: the list of topics keeps those whose name or text has every word typed (capitals and accents do not count: "extrude", "Extrude" and "EXTRUDE" are the same), and the right half lists the matching paragraphs of each, with the words marked, and above them the commands of the command palette whose name, key or short help has the words (so "extrude" finds "Extrude an edge (Ctrl+E)", "shift k" finds the knife). Click a result, or choose one with the Up and Down keys and press Enter: the topic opens scrolled to that paragraph (or to that command's row in the Commands topic) with the words still marked. **Clear** (beside the field) puts the search and the marks away. Every command of the palette is written up in some topic, with its key (a test keeps it so).

The Tools panel shows the camera's place and the way it looks, live every frame as the camera flies ("View (x y z yaw pitch)": metres, then yaw and pitch in degrees, yaw 0 looking along +z). **Copy view** puts those five numbers on the clipboard; **Go to view** puts the camera at the view typed or pasted in the field above it (the clipboard's, when the field is empty), so a view someone shares can be reproduced exactly. `tools/remote.py editorcam "x y z yaw pitch"` does the same from a test.

The windows keep to the size of the game's window: they start inside it, and a window dragged past an edge stops at the edge (it never shows outside, and does not jump back when it is let go); when the game's window was made smaller since, a window found outside it is brought inside and one larger than it is cut to it, and a display of another size puts them at their first places. Drag a window by its title to move it, and its edge to size it; the places
are remembered with the debug window's own (`var/imgui.ini`). Each of the three has a close button, and N, T and F1 bring them back.

1. **Open it.** Press Enter on the "stage editor" row of the advanced options ([Opening it](Stage-editor#opening-it)) for the list of
   stages (the game's, then those of the mods in force, then "new stage") and choose one.
2. **Fly.** W A S D, E up, Q down, Shift four times faster; the keypad + and - change the speed (shown in the panel); the mouse wheel moves the camera forward and back along the view, a step a notch scaled by the speed; hold the right mouse button and move the mouse to turn.
3. **The whole stage.** M (or the button) shows every face of the stage at once from above; a click on the map puts the camera there; M again goes back to the camera.
4. **Pick.** Click a face: the Item panel says what it is. A click without Shift or Ctrl picks that one item and lets go of the others (a face, or in corner mode a corner), Shift+click adds to the selection, dragging a box chooses every face inside it that faces the camera and is not hidden behind other faces; picking corners, a box picks every corner place inside it, those at a face's surface and those up to a metre behind it (Shift+drag adds the places not picked yet, Ctrl+drag lets go of places, a plain drag starts the picks again; Escape or a right click gives the box up), the box (dragged any way) is drawn as a faint fill with a white line in a thin dark rim, and stays a moment, fading, after it is let go; Alt+click again at the same place picks the next face under the cursor (Shift+Alt+click again keeps the other faces picked and swaps only the one it leaves), Tab switches between picking faces and corners (picking corners, **Delete deletes the faces whose corners are all picked**: a box round a sign takes the sign's faces, and an object stands for the one corner it has; a ground face with only some of its corners picked stays, and the status line says "no face has all its corners picked" when there is none, or how many faces went; Shift+click also keeps the face of every corner clicked picked, for Hide and the other commands on picked faces; a box that starts the picks again lets go of the faces clicked before). **Ctrl+click picks a row** (as Blender's "pick shortest path"): with a face picked, Ctrl+click another face picks every face on the shortest way between the two over the edges faces share (the way is the one whose faces' centres lie nearest; faces deleted and hidden ones are not on it); with a corner picked, in corner mode, Ctrl+click another corner picks every corner on the shortest way between them along the edges of the faces. Shift+Ctrl+click adds the row to what is picked instead of replacing it. Nothing is picked, and the status line says why, when no row of shared edges joins the two (or no face or corner is under the click). **A face deleted is never picked** by a click, a box, Alt+click or a Ctrl+click row: it stays in the view as a faint outline while "Faces deleted" is ticked, and what lies behind it is picked as if it were not there. To pick one (to see what it is, or to bring it back) use the **Faces deleted** group of the [outliner](#the-outliner) (F4; the **Deleted (n)** button under that tick opens it): a click on a face picks it, and Put back (Del) brings it back (in a mod's mode, whose Delete makes an entry of the document, the face was deleted by the build, and its entry is deleted, from the outliner's group of entries, to bring it back). There is no limit to how many faces and markers are picked: all of them stay picked through a move, an undo and a rebuild, found again by their places where the course is numbered anew. When the course is rebuilt (a mod's program run again), the picks of a face the rebuild has deleted or dropped are let go, so that no outline or panel is left of it, and the status line says how many ("3 picked faces not found again (deleted or moved off) and let go").
5. **Delete.** With a face picked, Del (or the button) deletes it and puts it back. A stage whose every drawn face is deleted is still shown and edited (the car is not stepped while there is no ground, and the log says so); Apply of a road line builds the stage again from the lines.
6. **Move.** Drag an axis of the handle, or press G: the selection follows the mouse; X, Y or Z locks an axis and a typed number is the distance in metres along it (Enter keeps it). The Item panel's coordinates take an exact place.
7. **Add a face.** Pick the New face tool, choose a texture, click the ground for each corner round the edge, then click the
   first corner again to close the face (or press Enter or "Make the face"; three corners make a triangle). A corner over
   empty space (a hole, the sky) lands on a corner or an edge near the mouse, else on the plane of the corners picked; a
   ring shows where before the click. The status bar says what each click did, or why it was refused.
   **Add a wall.** Pick the Lines tool (4), click the ground along the wall point after point, choose its picture and
   whether it is a Fence, a Wall, Stands or a Tree wall, and press Enter (Apply): see [Lines](Stage-editor-lines#lines).
   **Put an object.** Pick the New object tool (3), choose an object from the game's in its list, set the turn, click the ground: see [New objects](Stage-editor-objects-and-pictures#new-objects).
   In the New face tool a drag draws a box that chooses faces (the first lends its lights); only clicks add corners, as their order is the shape. Undo deletes the face whole.
8. **Textures.** In the Textures window (K) click a texture to put it on the selected faces (and to use it for new faces).
9. **Save.** Name the mod (on the tool shelf) and press Save (Ctrl+S).
    **Place the car.** P enters place mode (the status bar and the top right of the view say so; the shelf's button does the same), a click on the ground or the road puts the car there, then leaves place mode. P again or Escape leaves it without placing. See [Placing the car](Stage-editor#placing-the-car).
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
[tour](#the-first-run-tour)'s `tour_seen` and the [second view](Stage-editor#the-second-view)'s `inset`, `inset_corner` and `inset_share`, and `point_box_open`, whether the [box at the chosen road point](Stage-editor-roads#the-box-at-the-chosen-point) is open, `windows_open`, the editor's windows that are open, `shelf_open`, the shelf's groups that are unfolded, `bands_open`, the bands of looks of the Item panel and the point box that are unfolded, and `last_stage_mod`, the mod the new-stage form last put a stage into):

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

A file that cannot be read is refused with its reason on the Interface group, the first settings stand and the file is not written over.
The editor remembers which of its windows (the Item panel, the texture browser, the tool shelf, help, the outliner, Sections, Stage details, Messages, the paint window, the Objects window, Pace notes, the Item panel's Junctions row) are open and which of the shelf's groups are unfolded: they come back as they were left, each change being written at once (the second view and the overview map keep theirs the same way). A workspace put on still sets the windows it names. A file without these keys has the windows of a first run: the Item panel and the tool shelf open, the texture browser closed (K or its button opens it, in its usual place).
The other windows of the debug UI keep their own size while the editor is closed.

### Where the windows stand

The panels are opaque. At a first run (and after **Reset the windows**) no window covers another: the Tools shelf is at the left and the Item panel at the right; the Textures window is closed (K or its button opens it, docked under the view between them, where the Objects window docks too); the **Outliner** is at the top left of the view, right of the shelf; Sections, Rallies and Pace notes open **centred in the view** between the panels, Stage details between the panels as they stand, from under the steps strip down to the status bar (so it is whole on the display at 1920 by 1080 and over neither panel nor the strip), beside the Outliner's column when the view is wide enough for both, each a title bar lower and to the right of the one before so that none hides another's title. The Junctions palette is not a window: it is a fold-out row of the Item panel's Point tab (the command "Junctions row" folds and opens it). **Reset the windows** (the Interface group's button, or the command palette, Ctrl+Space) puts every window back at its first place and size; a window you have moved stays where you put it otherwise.

The places are **remembered**. A window opens at those first places until you move or resize it; from then on it comes back where you left it, in this session and after a restart (the Item panel, the shelf, Textures, Objects, help, Sections, Stage details, the Outliner, Rallies, the Map window, Messages and Pace notes; `window` names: shelf, item, browser, objects, help, sections, details, outliner, rallies, map, messages, pacenotes, repair). They are kept in `var/rc2k_editor_ui.toml` as `[[window_place]]` entries (`window`, `x`, `y`, `width`, `height`, in pixels), written when you let go of the window; a file with an unknown window name, a repeated one or a figure that is not a sensible size is refused with its reason. When the display is smaller than it was, a remembered window is brought back inside it (and cut to it if larger), so it never opens off the screen. **The side panels** (the shelf and the Item panel) keep their width as a **share of the display**, at most a third of it each (also when you widen one), and their distance from the side they are nearer to as a share too: a layout made on a 5120 pixel display opens on a 1920 one with the panels as wide in proportion and at the same sides, the view between them (the entries also keep `display_width` and `display_height`, the display the place was left on; an entry without them keeps its width, held to the third). **Reset the windows** forgets every remembered place, so all the windows open at their first places again.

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

The first time an editor opens (and not again while the program runs, whichever stage is opened next; on a new stage, once its New stage form is done), three short notes appear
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
quick as a short one. The Lines tool, the Entries section of a mode's Item panel and the Tools panel each have one button
("Deleted (n)" in the Tools panel's View group, always in its place and greyed while nothing is deleted, so the rows under it never move) that opens the outliner on its group. The chosen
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
- **Arcade level.** Four fields under the name set the rivals and the clock of the rally's arcade level: **Rivals** (1 to 89), the **pace of the first** and **of the last** computer driver on the grid (0.6 to 1.0, the last not above the first; the pair is set together), and **Clock**, the share of the game's clock the level gives (0.25 to 2). Blank is the game's level of the rally of the first stage and the game's clock; a value outside its limit is shown in red with the reason, and the rally cannot be saved until it is put right. They are the `[arcade]` table of the [rally file](Mod-rallies-and-cars#arcade-the-rivals-and-the-clock-of-the-arcade-level).
- **Remove** takes a stage out (the ones after it move up). **Delete the rally** asks first.
- **Save the rally** writes `rallies/<id>.toml` in the mod (made, with its manifest, when it is not there; a mod the editor did not make
  is asked about first, as the stage's Save does), whole or not at all. Before it, the text is read by the game's own rally reader, so
  the editor never writes a rally the game refuses (it has no count rule of its own: how few stages a rally may have is the game's reader's); the reader's reason is shown in red and the button greys out: a count the reader refuses
  (for example `a rally has 1 to 6 stages; this one has 0`), a name the menus cannot draw, a stage of the mod that is not saved in it yet, a stage of another mod that is not on.
  The game sees the file when the editor is closed.

A rally built by a course program or made of drives (the connected rally, say) is the mod author's: it is listed but not changed here.

### The next-step strip

On a stage of a mod a thin strip along the top of the view, between the shelf and the Item panel (laid anew each frame between them where they stand, so a panel moved or widened never covers it), lists the six jobs that make a stage that can be raced:
**1 Road**, **2 Details**, **3 Map**, **4 Rally**, **5 Mod on**, **6 Test drive**. Each is a button that opens the right tool or window: 1 puts the Lines tool up, 2 and 3 open
Stage details (the map is its "Make the map" button), 4 opens the Rallies window, 5 switches the mod on (when the editor is closed, as a mod the editor made is), 6 is the
[test drive](#test-drive). A job that is done is green and ticked `[x]`, and the next one that is not is blue. What counts is what is saved in the mod: a main road applied
(built), the stage's `stage.toml` setting a detail (a description with text, a length ...), the stage's own `map.sq`, a rally of the mod naming the stage, the mod on. The test
drive is never ticked: it is done each time. **Fold** shortens the strip to a line saying the next step; **Hide** deletes it. The strip's state is kept in
`var/rc2k_editor_ui.toml` (`steps_hidden`, `steps_folded` in `windows_open`); the shelf's Interface group has a **Next-step strip** tick and the command palette a
"Next-step strip" command to bring it back.

### Test drive

**Test drive** (F9, the "6 Test drive" button of the strip, or the command palette) saves the stage (when anything in it is unsaved: a stage with nothing unsaved is not written again), closes the editor, races the stage as a time trial and opens the editor
again on it as it was when Escape leaves the race (Escape leaves at once, without the quit question): every undo and redo step, the road lines' Apply history, the
unsaved marks, the picks, the tool, the windows and the view. The save before the race marks the steps saved, so undoing past it marks the stage unsaved again; a race
left any other way (finished, retired, or ended by a refusal of the game's) comes back the same way. The car starts from the checkpoint nearest where the camera looks when that is within 60 m of the road, else from the start line. The race is the
game's own on the saved files (a mod the editor made is switched on for it); it makes no record. It is refused with the reason for a stage not made yet, a mod that is
switched off (the message names the way on: the strip's "5 Mod on" button for a stage of a mod, the options menu's mods page for a game stage's edits; the key 5 is the Sculpt tool's, not this step) and a course a mod's program builds.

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
connected rally's join editor is one: its commands are in the palette and the menu). **Favourites**: each line has
a star at its right; a click on it (or Ctrl+F on the chosen line) makes the command a favourite, and a click on a
filled star takes it off. The favourites (a mode's commands too) are kept with the interface settings
(`favourites` in `var/rc2k_editor_ui.toml`, at most 64; a first run has Grab, Duplicate, Merge corners, Apply the
line and Place the car) and come first in the right-click menu. Paint mode and the eyedropper
are held keys, so the palette lists them (with the key) but cannot do them. The palette also opens the windows (Stage details, Sections, Outliner, Messages, New stage, Rallies, Textures, Objects), folds the Junctions row, puts the windows back at their first places (Reset the windows), makes the stage's map, applies the line being edited, and sets what the Lines tool's next click starts (the road, a wall, poles).

**The right-click menu.** A right click in the view that does not move the mouse opens a menu at the cursor for the
selection. The right button held and moved is the camera's turn, so the two are told apart by the travel:
a press that stays within 4 pixels of where it went down (at the usual 13-pixel text; the reach grows with the text
size) is a click; one that goes farther is a turn for good, even if the mouse comes back. The menu's first line says
what is picked ("3 faces picked"; in the Lines tool the point, the line or "the ground"); then **your favourites that are about what was right-clicked** (a face, an object,
a corner, a line's point or a line with the Lines tool, or nothing), each by the command's own kind: a face's commands (the
picture's, Knife, Collapse) on a face, Merge corners on a corner, Apply the line on a line's point, Place the car on
nothing, Grab on anything picked, and the commands of the whole stage, the view and the windows anywhere; a mode's
command over faces on a face or an object, over corners on a corner. A favourite that is about the click but cannot be
done now is greyed with its reason. Under a line come the rest: Delete (Delete in a mod mode that deletes; Put back
for faces already away), Hide, Copy picture, **Collapse the faces**, Lay the picture from above, Light - and Light +,
Wall line from these faces (which also puts the Lines tool up so the new line is seen), Frame the picked face and
Select nothing, then the open mode's commands (none of them twice). Collapse the faces opens the same choice as the
Edit section's button (Onto the top, Onto the bottom, To the middle), at the mouse; it is greyed with the reason when
the picked faces are not one strip whose shorter edges can be told. Each line shows its key at the right; a command
that cannot be done is greyed with its reason in red. With the Move tool a right click on a face that is not selected
picks it first (as Blender does); on a selected face or on nothing the selection stays. **In the Lines tool** the
menu is the line's own (see [Stage editor lines](Stage-editor-lines)): on a point, on a line's
curve or on the ground, each with its commands under the favourites about it. **The keyboard works the
menu**: Up and Down move the highlight (round the ends; the mouse moving over a line moves it too), Right or Enter
does the highlighted line (Enter on a greyed one puts its reason in the status line) or opens its choices, Left goes
back (from Collapse's choices to the menu; in the menu itself it closes it) and Escape closes. The merge menu
(Ctrl+J, Ctrl+Shift+J) and a mod's popup take the same keys. While any of them is open the editor's other keys wait,
so an arrow never moves anything. The menu closes with a click elsewhere or Escape. It does not open while a grab, a turn, a box, a
drag or a stroke is on (the right button cancels those), nor over the editor's windows, nor in the
whole-stage view.

**Every command.** The table (the same one the help's Commands topic shows):

**File**

| Command | Key | Does |
| --- | --- | --- |
| Save | Ctrl+S | saves the edits (and the mod's document) |
| Undo | Ctrl+Z | takes the last step back (a new face is deleted whole) |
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
| Next line is the road |  | the Lines tool is up and the next click starts a new road, wherever it lands |
| Next line is a wall |  | the Lines tool is up and the next click starts a new wall line, wherever it lands |
| Next line is poles |  | the Lines tool is up and the next click starts a new row of poles, wherever it lands |
| Next line is a stream |  | the Lines tool is up and the next click starts a new stream line (a channel cut into the ground and laid with water), wherever it lands |
| Sculpt tool | 5 | raises and lowers the ground |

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
| Merge corners | Ctrl+J | merges the picked corners (a menu: at first, last, middle) |
| Merge in pairs | Ctrl+Shift+J | merges two rows of picked corners in pairs (a menu) |
| Collapse the faces |  | collapses the shorter edges of a strip of picked faces |
| Copy picture | Ctrl+T | the face clicked last gives its picture to the other selected faces |
| Knife | Shift+K | cuts faces in two along a line drawn over the view (two clicks or a drag): the selected faces it crosses, or the faces under it |
| Split faces off | Y | the picked faces get points of their own where they meet faces not picked (outside a grab, where Y locks the axis) |
| Extrude an edge | Ctrl+E | a new face beyond the picked face's edge nearest the mouse (or the two picked corners' edge), the face carried on; the mouse places its far edge |
| Duplicate faces | Ctrl+D | copies of the picked faces that follow the mouse |
| Wall line from these faces |  | starts a wall line through the picked faces' corners at the foot |
| Join these lines |  | joins the line being edited with the line of its kind whose end meets one of its ends (within 1 m) into one line |
| Reverse the race direction |  | turns the main road line round: its last point becomes its first, so the start and the finish swap (the route, splits, checkpoints and cameras follow on the next Apply; the main road only) |
| Paint mode | X | hold it and sweep the left button over faces to give them the chosen picture, look or light |
| Eyedropper | I | hold it and click a face to take its look; the clicks after give it (Esc puts it down) |
| Add a pace note here |  | adds an auto corner call at the route's checkpoint nearest the camera, in the Pace notes window's direction |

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

**Lines tool (its right-click menu)**

| Command | Key | What it does |
| --- | --- | --- |
| Split here |  | splits the line at the right-clicked point (again: deletes the split) |
| Start line here |  | the race starts at the right-clicked point of the main road (again: deletes the mark) |
| Finish line here |  | the race finishes at the right-clicked point of the main road (again: deletes the mark) |
| T junction, left |  | a T junction at the point, its side road to the left (left and right as driven from point 1) |
| T junction, right |  | a T junction at the point, its side road to the right |
| Fork, left |  | a fork at the point, the new road leaving to the left (works on bends) |
| Fork, right |  | a fork at the point, the new road leaving to the right |
| Crossroads |  | a crossroads at the point |
| Square corner, left |  | a square corner at the point, turning left |
| Square corner, right |  | a square corner at the point, turning right |
| Start a side road here |  | a new secondary road starting at the point, at its height |
| Start a section here |  | a new section of looks starting at the point |
| Bend radius of the point |  | opens the point box with the cursor in the point's bend radius |
| Delete the point |  | takes the point out of its line |
| Delete the line |  | deletes the right-clicked line (one undo step) |
| Select the whole line |  | picks every point of the right-clicked line |
| Wall along this road |  | a new wall line tied along the whole right-clicked road line, on the side clicked, 4 m from its edge (Apply builds it) |
| Start the line here |  | the tied line being edited starts where its road was right-clicked (on the line or on its road) |
| End the line here |  | the tied line being edited ends where its road was right-clicked (on the line or on its road) |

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
| Junctions row |  | opens or folds the row of the Item panel's Point tab that places a T, a crossroads, a square corner or a bend on the chosen road point |
| New stage window |  | shows or hides the window that makes a new stage of a mod from the stage open |
| Reset the windows |  | puts every window back at its first place and size (none covers another), as on a first run |
| Objects window |  | shows or hides the window of objects to put down (a filter and groups: this stage's, all, trees, buildings, vehicles, signs, people, animals, others, the groups mods name) |
| Next-step strip |  | shows or hides the strip along the top of the view: road, details, map, rally, mod on, test drive |
| Pace notes window |  | shows or hides the window of the co-driver's calls of a mod's stage (place, words, sign, grade) |
| Play the pace note |  | says the selected pace note's call with the co-driver's recordings, as the race says it |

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
| Right click (the mouse not moved) | Opens the menu of the selection's commands at the cursor (your favourites about what was clicked first); with the mouse moved the right button turns the camera |
| Up, Down, Right or Enter, Left, Escape (a menu open) | In the right-click menu, the merge menu and a mod's popup: move the highlight, do the highlighted line (or open its choices), go back (Collapse's choices to the menu), close. The editor's other keys wait while a menu is open: the arrows move nothing |
| Ctrl+F (in the command palette) | Stars the chosen command as a favourite, or takes its star off (the star at the line's right does the same) |
| F5, F6, F7, F8 | Put on the workspace on that key (Dress, Road, Check at first; see [Workspaces](#workspaces)) |
| Ctrl+plus, Ctrl+minus, Ctrl+0 | The size of the editor's text and windows, and back to 1x (see [Size of the interface](#size-of-the-interface-and-compact-mode)) |
| Tab | Switches between picking faces and picking corners; the mode is shown at the top right of the screen |
| Esc (with nothing selected), the Close button, the window's own close, Back and Start together | Close the editor (the window's close then leaves the program too); with edits not saved, a small question asks first: Save (saves, then closes), Don't save (closes) or Cancel (stays; Esc is Cancel) |
| Mouse wheel | Moves the camera forward and back along the view, a step a notch scaled by the flying speed |
| Drag, Shift+drag, Ctrl+drag | A box: chooses the faces (corners) inside it that are not hidden; Shift adds, Ctrl lets go |
| Click, Shift+click | Pick; Shift adds to the selection. Picking corners, a click takes the nearest corner of the face under the mouse |
| Ctrl+click, Shift+Ctrl+click | Pick the row of faces (corners) from the one picked to the one clicked, over shared edges; Shift adds it to the picks |
| G | Grabs the selection (the faces, or the corner) and moves it with the mouse, on a plane facing the camera through the selection's middle; a selection behind the view or beside it (out of sight) is grabbed too, moved by the mouse on a plane as far ahead of the view as it is behind (2 m at least) |
| X, Y, Z (while grabbing) | Lock the grab to that axis; the same key again lets it go |
| Digits, minus, point, Backspace (grabbing along an axis) | Type the distance in metres along the locked axis: the move is that, whatever the mouse does (the status line shows it) |
| Click or Enter (while grabbing) | Keeps the move: one step of the session, with undo |
| Escape or right click (while grabbing) | Cancels the move |
| H, Alt+H | Hide the picked faces from view (nothing is edited, so nothing is saved); show them again. A hidden face is not picked by a click, a box or Alt+click, nor by the tools that click on faces (new face and wall corners, placing the car): the point of hiding is to pick what is behind it. They are picked again once shown |
| Z | Shows or hides the wireframe: the outlines of the faces within about 70 m of the camera (the faces deleted and the hidden ones are left out); drawn under the editor's windows, and not while the stage is loading again; also a checkbox in the panel |
| V | Shows or hides the gaps in red: stretches of a face's edge that no other face covers, so the sky may show (an edge is closed by a flat face that touches it (within 5 cm), even one that leaves it steeply or is narrow, and by one lying over or under it within 1.5 m, which hides it from above; a hole, a face further away than that and a slit wider than 5 cm between two faces are marked); drawn under the windows too; also a checkbox in the panel |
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
| Shift+K | The knife: click the two ends of a line (or drag it); the selected faces it crosses, or the faces under it, are cut in two along it (see Cutting faces: the knife). Escape or a right click puts it down |
| Y | Splits the picked faces off the faces they share corners with (outside a grab) |
| Ctrl+E | Extrudes the picked face's edge nearest the mouse (or the edge of the two picked corners); the mouse places the far edge, a click or Enter lays it, Escape lays it straight on |
| Ctrl+D | Duplicates the picked faces; the mouse places the copies, a click or Enter lays them, Escape lays them in place |
| Ctrl+T | The face picked last (the one clicked last) gives its own picture to the other selected faces (a picture over theirs stays); also the "Picture from the picked face" button of the Edit section. One undo step. The same gift as the eyedropper's with only the picture ticked |
| Hold X, left button | Paint mode: sweep over faces to give them the chosen picture, the taken look or a step of light (see Painting and the eyedropper) |
| Hold I, click | The eyedropper: takes the look of the face clicked; the clicks after it give the look (Esc puts it down) |

### Gaps

A flat face's edge is covered when a flat face lies within a quarter of a metre of a point 0.3 m outside it, or when a wall goes down from the edge (an upright face with an edge along the edge's line, within a quarter of a metre, that reaches at least 0.3 m lower; a face that only lies near it does not close it); an upright face (a wall, a fence) is only looked at along its foot, which is covered by any face under it. The red stretches are found within 60 m of the camera and found again after every edit (and when the camera has moved 12 m), not every frame.

### Overlaps

Two drawn faces overlap when they face the same way, every corner of each lies within 5 cm of the other's plane (so they are nearly in one plane, at an angle of no more than about 11 degrees), and the part of the plane they share is at least a tenth of a square metre (a sliver along a shared edge is not counted); a quad is taken as its two triangles, and faces back to back (the two sides of a fence) are not looked at, as one of them is always culled. The game draws faces with a depth test, so two faces that close fight over each pixel, and which one shows can change with the camera. The pairs are found over the whole stage and found again after every edit while the overlay is on (the faces deleted and the hidden ones are left out); the ones within 90 m of the camera are drawn. "Pick overlapping faces" selects the upper face of every pair (the one with the higher number; the lower of a pair stays unless it is the upper of another), so that Delete deletes them in one undo step (in a mod's mode too, however many they are). It works the same in a mod's mode and on a course a program built, which are the same image of faces.

### Road network

The **Road network** box of the View section shows how the road builder reads the stage's road lines before it lays anything. Each place where roads meet or end is a dot (red where roads meet, grey at a road's free end) with a short line for each leg, the way a road leaves the place, and a number on each leg: the road's place in the claim order there (1 wins). The order is the main road first, then a road that goes on through the place before one that ends there, and of two alike the older line (the lower number). Places whose regions touch (two junctions a few metres apart, a road joining another at a shallow angle) are drawn with one orange outline round the stretch of each road they share, the road's width, verge and blend included. The count in the panel says how many places and patches there are.

**Choosing which road runs through a place.** With the overlay on, a click on a place (a red dot) picks it: a small box lists the roads there in claim order (a road that ends there says so) and offers *Automatic* (the order above) or one radio button for each road that goes on through the place. Where two side roads cross, the road chosen comes first: the junction's middle shows its picture and the other road's fades into it. The choice is one undo step, kept with the lines (a `[[junction]]` table, see [Line files](Line-files#a-place-told-which-road-runs-through-it-junction)) and read by the next Apply, which rebuilds the roads. A place told is drawn with a green ring, the picked one with a white ring. A place with the main road has no choice (the main road always runs through), nor one where only one road goes on and the others end. A place told that the roads no longer have (the road moved, the road was deleted, a road with a lower number came to it) is listed under the overlay's checkbox in orange, with a ring where its road was and a *Forget it* button. Two roads that cross twice must be told at both crossings, or the build is refused (each road would go on past the other at one of them).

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

A leftover strip of faces between two rows of corners is deleted in one step instead of one Ctrl+J for each pair. *Merge in pairs* (Ctrl+Shift+J, or the button of the Edit section): pick the corners of both rows (a box does it; the order does not matter, the corner picked first says which row is "first") and choose "Onto the row picked first", "Onto the row picked second" or "To the middle": each corner of the first row meets the corner of the other row nearest it along the rows, and the faces left with no area are deleted, all one undo step. The rows must be of the same number of corners (an even number, four or more) and each corner's partner must be its nearest in the other row; otherwise the merge is refused with the reason. *Collapse the faces* (the button; the strip of faces picked first): each of the strip's shorter edges collapses ("Onto the top", "Onto the bottom" or "To the middle" of the edge) and the strip's faces are deleted, the faces beside it kept joined. The faces must be one strip (a face whose sides are as long as each other, or faces that do not close together, are refused). While the mouse is on the button or on a menu entry the pairs that would meet are drawn as lines in the view. In a mod's mode (the connected rally's join editor) the same buttons and keys make *Merge corners* and *Delete a face* entries of the document (however long the rows or the strip are: the mode asks about all the places in one question).
