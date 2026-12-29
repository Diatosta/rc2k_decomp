# Stage editor

*Category: [Modding](Modding)*

The stage editor opens one of the game's stages with the car on the start line, a free camera and no race: no clock,
no computer drivers, no results, and none of the race's HUD (countdown, clock, gauges, map). The camera starts behind
the car, as C puts it, at every opening (a mod's mode on a course its program builds included).

You pick faces of the stage with the mouse or a gamepad, read what they are, take them
away or put them back, move them (or a single corner), add faces and walls, change their textures, and
save the changes into a [mod](Mods) as an edit list. The stage with that mod switched on loads with
those faces gone, those points moved, those faces and walls added and those textures changed; with the
mod off, or with no mod, it loads as the game has it, byte for byte. It can also make a **new stage** into a
mod, flat ground with a straight road or a copy of a stage, and open and save the stages a mod has, as whole
courses ([New stages](Stage-editor-stages#new-stages)).

This page is the manual of the tool. The files it writes (the stage folder, `stage.toml`, the edit list, sections)
are described on [Stages of a mod](Mod-stages).

The editor is part of the builds that have the [debug window](The-debug-window): the 64-bit desktop builds (it draws
its windows with the same toolkit). The advanced page has no stage editor row on the handheld, the phones, the web
build and the 32-bit Windows build.

## The pages of the manual

| Page | What it holds |
| --- | --- |
| This page | Opening a stage, flying, views, the work light, reference pictures, picking, deleting, moving, the knife, splitting and extruding, adding faces, sculpting, collision |
| [Windows and keys](Stage-editor-windows) | The editor's windows (the Item panel, the shelf, the status bar, workspaces, the outliner, the Rallies window, the next-step strip and the test drive), the command palette and the right-click menu, the Blender-style keys and the stage's checks (gaps, overlaps, the road network). |
| [Objects, painting and textures](Stage-editor-objects-and-pictures) | New objects, paint mode and the eyedropper, the texture browser, the picture on a face, light shafts, more than 256 textures. |
| [Lines, walls and streams](Stage-editor-lines) | The Lines tool: wall, fence and pole lines, presets, stream lines. |
| [Roads](Stage-editor-roads) | The road line: the stage's road, heights, the land beside it, sections and looks, fords, the preview, refusals and warnings, hand work. |
| [Junctions](Stage-editor-junctions) | Side roads, T junctions, forks, crossroads, square corners, joining and attaching lines, the Junctions palette. |
| [Saving, maps, new stages, sections and pace notes](Stage-editor-stages) | Saving into a mod, the stage's map, new stages and the Stage details, the Sections window, the pace notes and the edit list. |


## How to

The same steps are in the help window (F1), under "How to use the editor": a list of topics on the left (the steps, the keys, the gamepad, and one topic for each mod mode that works on the course open) and the text of the one chosen on the right, in short points, with the keys in tables. F1 (or the Help button) opens on the topic of the tool that is up: Move, Add a face or a wall, New objects, Sculpt the ground, Lines (a wall line opens "Lines: walls and presets", a road line "Lines: roads and junctions") or the topic of the mod mode's tool. The long explanations of the Item panel live there: the panel keeps one dim line, marked (?), for each, and hovering it shows the rest. Every tooltip wraps at one width.

1. **Open it.** Press Enter on the "stage editor" row of the advanced options ([Opening it](#opening-it)) for the list
   of stages ("new stage" first, then the game's, then those of the mods in force) and choose one.
2. **Fly.** W A S D, E up, Q down, Shift four times faster; the keypad + and - change the speed; the mouse wheel moves
   the camera forward and back along the view; hold the right mouse button and move the mouse to turn
   ([Flying](#flying)).
3. **The whole stage.** M (or the button) shows every face of the stage at once from above; a click on the map puts the
   camera there; M again goes back to the camera ([The whole stage](#the-whole-stage)).
4. **Pick.** Click a face: the Item panel says what it is. Shift+click adds to the selection, a dragged box chooses
   every face inside it, Tab switches between faces and corners ([Picking](#picking)).
5. **Delete.** With a face picked, Del (or the button) deletes it ([Deleting faces](#deleting-faces)).
6. **Move.** Drag an axis of the handle, or press G: the selection follows the mouse; X, Y or Z locks an axis and a
   typed number is the distance in metres along it (Enter keeps it). The Item panel's coordinates take an exact place
   ([Moving](#moving)).
7. **Add a face.** Pick the New face tool (2), choose a texture, click the ground for each corner round the edge, then
   click the first corner again to close the face, or press Enter or "Make the face"
   ([Adding faces](#adding-faces)).
8. **Add a wall.** Pick the Lines tool (4), click the ground along the wall point after point, choose its picture and
   whether it is a Fence, a Wall, Stands or a Tree wall, and press Enter (Apply): see [Lines](Stage-editor-lines#lines).
9. **Put an object.** Pick the New object tool (3), choose an object in its list, set the turn, click the ground: see
   [New objects](Stage-editor-objects-and-pictures#new-objects).
10. **Textures.** In the Textures window (K) click a texture to put it on the selected faces (and to use it for new
    faces).
11. **Save.** Name the mod (the Mod box of the shelf's Stage and mod group) and press Save (Ctrl+S).
12. **Place the car.** P, then a click on the ground or the road ([Placing the car](#placing-the-car)).
13. **New stage.** Choose "new stage" in the list, name it in the form and create it
    ([New stages](Stage-editor-stages)).
14. **Put it in a rally.** A stage of a mod appears in the menus only through a rally file of the mod. Open the
    **Rallies** window (the shelf's Stage and mod group, or Ctrl+Space and "Rallies") and add the stage to a rally of
    the mod: see [Rallies](Stage-editor-windows#rallies).
15. **Try it.** **Test drive** (F9, the command palette, or step 6 of the
    [next-step strip](Stage-editor-windows#the-next-step-strip)) saves the stage and races it as a time trial; Escape
    comes back ([Test drive](Stage-editor-windows#test-drive)).
16. **Race it.** A mod's stage is raced through a rally of the mod, not on its own: save the stage, make a rally with
    it (step 14), close the editor, and choose the rally in the stage choice (a mod the editor made is switched on
    already).

## Opening it

1. In the game's menus choose Options, then "advanced". The first page's last row is "stage editor" (the builds
   that have no editor have no such row).
2. Enter (or the left or right key, or a tap) shows the list of stages, on the screen of the replay slots.
3. Move the highlight to a stage and press Enter (or click it, or press the pad's confirm button). The stage
   loads as for a race, with its loading picture, then the editor draws it. A stage of a mod opens as the mod
   has it, with what was saved into it.

Escape (or "back") leaves the list without opening a stage.

The list holds every stage at once, twenty to a page, in two columns, in this order:

| Rows | What they are |
| --- | --- |
| "New stage", the list's **first** row | Opens the editor on a blank flat stage, in the look of the last course of the game opened from the list, with the panel's new stage form already open ([New stages](Stage-editor-stages#new-stages)). |
| The game's stages | Each with its course number; the first digit is the rally (`41 Clocaenog centro`). |
| The stages of the mods in force | The stage and its mod (`Flat (sample)`). |
| The stages of refused mods that can be put right | "repair" and the stage: it opens in the editor, which says what is wrong ([Repairing a stage of a refused mod](Stage-editor-stages#repairing-a-stage-of-a-refused-mod)). |
| The targets of the mods' editor modes | The mode and the drive (`Joins: Wales, forwards`), one for each drive of a rally in force whose course the mode's mod builds, also one with nothing saved yet. A target opens the editor on that mode as the mods page does. A mod in an archive has none here: its own menus open them. |

The list has 100 rows at most. When there are more, the stages to repair are left out first (the log says how many).

| Input | Does |
| --- | --- |
| Up, down, the pad's stick, the mouse | Move the highlight; it goes over the empty rows of the last page |
| Left, right on a stage | Move to the other column |
| Left, right on the page row (`2/3`: the page and how many there are) | Turn the page |

The list opens on the page of the stage opened last. That holds for a stage of a mod too (it is found by its name,
so a stage made or a mod switched on since does not move it), and a stage made in the editor is the one the list
opens on next time.

### Leaving

The Close button leaves for the menus. So does Escape, once nothing is in hand or selected: Escape first closes the
help window, gives up what is in hand (a grab, an armed "Pick...", a mod's tool) and lets go of the selection.

- With edits not saved the editor asks first: **Save**, **Don't save** or **Cancel**.
- The [debug window](The-debug-window) stays as it was: open if it was open before the editor, closed if the editor
  opened it.

The car stands still, there only to show a size: the keys that fly the camera are not the car's. Neither the car
nor anything else of the race makes a sound while an editor is open; the sounds come back with the next race.

## Placing the car

The car is never driven in the editor, but it can be put anywhere to see the stage from it.

1. Press **P** (or "Place the car" on the tool shelf): place mode.
2. Click the scene. The car is put on the ground under the click: standing on the face the click hit, at its height and
   on its slope with the wheels on it, facing along the course at the nearest checkpoint of the route. Place mode then
   ends. A gamepad's pick button at the cross places as a click does.
3. Press **C** to put the camera behind the car where it now stands.

P again or Escape leaves place mode without placing.

- **Refused**, with the reason in the status bar: a click on no face, on a wall or a fence, on a face the car does not
  drive on, at a place the game finds no ground of that face under (past the stage's limits), and a course with no
  route to face along. A hidden face is not clicked: the click goes to what is behind it.
- The place is not saved in any document, and the next race starts on the start line as always.
- It works on a stage and on a mod's mode on a course a program builds (the connected rally's join editor). A mode that
  has a command on P keeps it: the button on the shelf then enters place mode.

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

- **Without a keypad**: the shelf's "Camera" group has the same as buttons (Front, Right, Top, Back, Left, Bottom,
  Perspective or Orthographic, Opposite side, with the keypad key in their tooltip). The view's name ("Top ortho",
  "User persp") is at the top left.
- **The scale** is the same at every depth, so a road is as wide at the far end of a front view as at the near one.
- **The slice.** The eye is put behind the middle of the picture by half of the draw distance, and the faces within the
  draw distance of it are drawn. E and Q slide that slice.
- **The sky** behind the faces is drawn as the eye sees it, in perspective, and the distance does not fade the scene
  (no fog).
- **Picking**, the box, the move handle, the corner snaps and the outlines work as they do in perspective.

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
  the screen; the faces, the sky and the fog are the main view's, so what is deleted, hidden or edited shows there at once. It has no
  marks or overlays (the points, outlines and reference pictures are the main view's only). Every renderer (GPU, GL ES and the software
  one) draws it the same, as a second view of the game's own, so none hides it. It costs a second pass of the scene (at 2560 by 1440 about a
  millisecond of the processor's time a frame with the GPU renderer, where the main view takes about two, and about a tenth of the
  software renderer's frame rate, since the picture is small); F3 hides it.

Whether it is shown, its corner and its size are kept in the [interface settings](Stage-editor-windows#size-of-the-interface-and-compact-mode), so
it comes back as it was. F3 is a key the editor keeps (and Shift+F3 with it): a mod's tool or command may not take it.

## The work light

A dark stage (a night look, a dusk section, a join built in the dark) is hard to work on: the faces are near black
and the fog closes in. **Work light** (the tool shelf's View group, or Alt+L; also in the command palette) lights
the editor's picture: every face is drawn brighter, those dark by their own corner light too, the stage's tint gives
way to plain light, and the fog thins. While it is on, a slider under it sets the brightness, from 10 to 100 per
cent (50 to start with): at 100 the stage is in plain light, its darkest corners at half light, with no fog. Every
renderer shows it, in the stage editor and in a mod's mode such as the join editor.

It is only the view. Nothing of it is saved in the stage, the mod or the joins, and it marks nothing unsaved; a test
drive (F9) and the race keep the stage's own light, and the Sections window's look and the corners' light are
edited as they are. Like the other View switches it is off each time the editor opens; after a test drive it comes
back as it was.

## Reference pictures

A picture can be laid on each side (front, back, right, left, top, bottom) to trace a road or a building from.

1. Open the shelf's "Reference pictures" group. It lists every side, in any view, one fold-out each. The side the view
   is on comes first and opens by itself; the others stay as they were. So several pictures can be lined up from the
   perspective view too.
2. In a side's fold-out, type or paste the path of a picture file and press **Load**, or press **Choose...**, which
   opens the system's file picker (not shown where the system has none, as on the handheld). The file is a PNG, a JPEG
   or a PCX. A picture of more than 4096 pixels on a side is shrunk to that; a JPEG of more than 16384 pixels on a side
   is refused.
3. Place it. The picture is laid on the plane of that side:

   | Field | What it is | Dragging the box |
   | --- | --- | --- |
   | the middle | metres to the right and up of the view. "Middle at the view's" (in a view of that side) puts it at what the view looks at | 0.05 m a pixel |
   | the width | in metres ("3500.00 m"), 0.01 m at least | 0.05 m a pixel |
   | the turn | in degrees ("90.0 deg") | 0.5 degree a pixel |
   | "Plane at" | the place of its plane along the view's axis: the height of a top view's, the distance of a front view's | 0.05 m a pixel |
   | the opacity | a slider | |

   Drag a box to change its figure live (Shift finer, Alt faster), or click it without moving (Ctrl+click works too)
   and type the number (Enter or Tab keeps it). Every view shows the change at once.

- A picture stays where it is in the course: in the view of its side it moves and zooms with the view. It is not shown
  in another side's view, or in perspective unless "Also in perspective" asks.
- "Shown" hides it and "Delete" takes it off.

**Where they are kept**: a picture may hold personal things, so reference pictures are never saved inside a mod, and no path of your machine is saved in one. When a picture is loaded the editor copies it (at most 192 MB) into this machine's own folder `var/editor/reference/<mod id, or game>/<place>/`, under a safe name (letters, digits, `-`, `_` and `.`; a taken name gets a number), and the list of what lies where (`references.toml`) is saved there with the edits (Ctrl+S). The place is `stage-<id>` for a stage of the mod, `level<NN>` for an edit of a game stage and `course-<mode>-<target>` for a mode's course. To read a changed picture again, load it again; deleting a picture deletes its copy. A `views.toml` found in a mod is refused (see [Mod stages](Mod-stages)): take it out of the mod's folder.

A picture is drawn one of two ways, chosen in the section.

**In front of the scene** draws it over the 3D scene and under the editor's windows (an overlay in the view of its side).

**Behind the faces** draws it in the 3D scene itself, as a textured polygon at the far end of the view with the depth test: the stage's faces hide it and it is seen where no face is (where the sky would be), and with the wireframe (Z) on it is seen over the faces, between the lines.

**Also in perspective** lays the picture on its plane in the world (the "Plane at" field) in the perspective views; the
faces before the plane hide it, and with the wireframe on it is seen through them.

The opacity counts in all of these. Every way works with the GPU and the software renderers, and only in the editor (a
race never draws them). Ctrl+S saves the list with the edits; the Item panel says "unsaved" while it is changed.

## The whole stage

M, or the panel's "The whole stage" button, swaps the scene for a view of every face of the stage at once, from
straight above and fitted to the stage's bounding box; M again (or "Back to the camera") returns to the fly camera
where it was. The game's own scene draws only the cells round the camera (its draw distance), which is far less than a
stage, so the editor draws the faces it holds itself in this view: each face a flat colour for what it is (the road
grey, the ground green, walls and fences warm, scenery dark green), lighter the higher it is, with dots for the
route's checkpoints, objects, replay cameras, lamps and sound spots, the picked and selected faces outlined in yellow
and the fly camera as a red dot with a line the way it looks. Faces deleted are not drawn. Past 70 000 faces in a frame
the scenery and then the ground are left out, and the caption at the bottom says how many were drawn.

| Input | Does |
| --- | --- |
| Left mouse button held, mouse moved | Pan |
| Left mouse click (no move) | Put the fly camera there, 8 units over the stage's ground (the heading is kept, looking down a little), and go back to the camera view; a place with no ground of the stage is refused, with the reason in the panel |
| Wheel | Zoom about the cursor |
| Right mouse button held, mouse moved | Turn and tilt (from straight above to a high slant) |
| W A S D | Pan (Shift: three times faster) |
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
is open is kept between runs in `var/rc2k_editor_map.toml`, its place and size with the other windows' in
`var/rc2k_editor_ui.toml` ([Where the windows stand](Stage-editor-windows#where-the-windows-stand)).

### A mode's places

A mod's mode may list **places** to go to: the connected rally's join editor lists the course's joins ("Join 41-42",
in the order driven, each with how many hand-made entries the document has for it), the markers sample its markers. They
are in a list at the top of the Item panel's sections (under the mode's title for them, "Go to a join"), with
**Previous** and **Next** above it, and marked on the map window with their names (a dot, a tick the way the place
looks, and the name; the place gone to last in green).

| Input | Does |
| --- | --- |
| **go**, or a click on a place's name | Puts the camera behind the place and above it (24 m back, 10 m up), looking at it along its way: at a join, behind the first stage's finish looking along the road to the next stage |
| A click on a mark of the map | The same, for that place |
| PageDown, PageUp (Next place, Previous place) | The next and the previous place of the list, round from the last to the first |

The place gone to last is kept for each course in `var/rc2k_editor_places.toml`: when the mode opens on that course
again, the camera goes back there. How a mode lists its places: [Program editor modes](Program-editor-modes#places).

### Gamepad

With a gamepad connected a cross is drawn at the middle of the screen: it is the cursor.

| Pad | Does |
| --- | --- |
| Left stick | Fly forward / back and sideways |
| Right stick | Turn the camera |
| Right / left trigger | Up / down |
| A | Pick the face (in the corner mode, the corner; with the New face tool, the corner) under the cross. With the Sculpt tool it only says that the tool is used with the mouse. |
| X | The next face under the cross |
| B | Delete the face, or put it back |
| Y | Switches between moving faces and one corner (like Tab); with the New face tool, makes the face of the corners picked |
| Left / right shoulder | Undo / redo |
| D-pad | Nudge the selection by the step: left / right along x, up / down along z (not while a menu is open) |
| Left / right stick press | Nudge down / up (y) |
| Back | The next flying speed |
| Start | Save into the mod |
| Back and Start together | Close |

The help window (F1) has the same list in its topic "Gamepad".

## Picking

A left click selects the face under the cursor, outlined in yellow in the scene. The Item panel says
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

An object is picked anywhere on its model ([New objects](Stage-editor-objects-and-pictures#new-objects)). There is no
limit to how many faces and markers are picked.

### Clicks and the box

| Do | Picks |
| --- | --- |
| Click | that one item (a face, or in corner mode a corner), and lets go of the others |
| Shift+click | adds the face under the cursor to the selection, or takes it out again: the Move tool moves all of the selected faces |
| Alt+click again at the same place (or the Item panel's button) | the next face under the cursor, farther along the line of sight. Shift+Alt+click keeps the other faces picked and swaps only the one it leaves |
| Drag a box | every face inside it that faces the camera and is not hidden behind other faces |
| Shift+drag, Ctrl+drag | adds what is not picked yet; lets go of what is inside |
| Tab | switches between picking faces and picking corners |

The box is drawn as a faint fill with a white line in a thin dark rim, and stays a moment, fading, after it is let go.
Escape or a right click gives it up.

### Picking corners

- A box picks every corner place inside it: those at a face's surface and those up to a metre behind it. A plain drag
  starts the picks again (and lets go of the faces clicked before).
- **Delete deletes the faces whose corners are all picked**: a box round a sign takes the sign's faces, and an object
  stands for the one corner it has. A ground face with only some of its corners picked stays. The status line says how
  many faces went, or "no face has all its corners picked".
- Shift+click also keeps the face of every corner clicked picked, for Hide and the other commands on picked faces.

### A row: Ctrl+click

As Blender's "pick shortest path":

- With a face picked, Ctrl+click another face picks every face on the shortest way between the two over the edges
  faces share (the way whose faces' centres lie nearest; deleted and hidden faces are not on it).
- With a corner picked, in corner mode, Ctrl+click another corner picks every corner on the shortest way between them
  along the edges of the faces.
- Shift+Ctrl+click adds the row to what is picked instead of replacing it.

Nothing is picked, and the status line says why, when no row of shared edges joins the two (or no face or corner is
under the click).

### A deleted face is not picked

A deleted face is never picked by a click, a box, Alt+click or a Ctrl+click row. It stays in the view as a faint
outline while "Deleted faces" is ticked (the shelf's View group), and what lies behind it is picked as if it were not
there. To pick one (to see what it is, or to bring it back) use the **Deleted faces** group of the
[outliner](Stage-editor-windows#the-outliner) (F4; the **Deleted (n)** button under that tick opens it): a click on a
face picks it, and Put back (Del) brings it back.

In a mod's mode, whose Delete makes an entry of the document, the face was deleted by the build: delete its entry, in
the outliner's group of entries, to bring it back.

### What stays picked

What is picked stays picked through an edit, also one that numbers the faces anew: faces added or
deleted, undo and redo, the stage made again (Save, Apply), and in a mod's mode (the connected
rally's join editor) every rebuild an edit asks for. A face is found again by its number where the
edit keeps it, else by where its corners stand; a picked corner is its face's same corner (so
corners moved on one axis and then on another stay picked), else the corner standing at its place.
A face the knife cut is followed by its pieces, and a cut undone picks the face again.

Only what the edit deletes is let go, so that no outline or panel is left of it. The status line says how many ("3
picked faces not found again (deleted or moved off) and let go").

## Deleting faces

Delete, or the Item panel's "Delete" button, deletes the picked face: it disappears from the
stage at once and is drawn as a faint blue wireframe, a ghost. A ghost is not clicked: it is picked and put back from
the outliner ([A deleted face is not picked](#a-deleted-face-is-not-picked)). The "Deleted faces" tick of the shelf's
View group hides the ghosts. Ctrl+Z undoes and Ctrl+Y redoes, any number of steps.

A stage whose every drawn face is deleted is still shown and edited (the car is not stepped while there is no ground,
and the log says so); Apply of a road line builds the stage again from the lines.

Drawn faces (ground, road, walls, fences) and **objects** (the signs, trees and the like that stand
on the stage: their marker) are deleted. Checkpoints, cameras, lamps and sound spots are picked and
described, and can be moved (a marker has one point), but not deleted: the route and the replay
cameras depend on them. A drawn face goes at once; an object goes when the scene is made again (see
"The scene made again" below), because the game makes its objects as the stage loads. A face the
editor added leaves no ghost: Delete takes it out of the edit list, and undo brings it back.

## Moving

The move tool moves the points of what is chosen. The course's points are **shared**: a point is a
place that the faces which meet at it all use, so moving a face moves its corners, and every other
face that has one of those corners goes with them. The Item panel counts those faces and lists their numbers
("3 other faces share these points and move with them (orange): ...", twelve numbers at most), and they are outlined in
orange in the scene, so nothing moves without being shown. (A ground point raised raises all the ground that meets at it: that is how the course is
built, one point for the faces that meet there. A corner a face shares with others cannot be moved for that
face alone.)

- **Faces selected** (default; Tab switches between this and one corner): all the corner points of the selected faces move together. The
  handle sits at the middle of the box they fill.
- **One corner**: pick a face, then one of its corners (click the small square at the corner). Only that point moves, and with it every face that uses it.

The handle has three axes, red x, green y (up) and blue z. Drag an axis with the left mouse button:
the points follow the mouse along it as you drag, as the line of sight allows (an axis that points
at the camera cannot be dragged: turn the view); letting go makes the drag one step. Escape or the
right button gives a drag up. "Snap drags to the step" rounds a drag to a multiple of the step.

For exact moves, press **G** and lock an axis with X, Y or Z: a number typed then (digits, a minus first, one point;
Backspace edits) is the distance in metres along that axis, whatever the mouse does, and the status line shows it; a
click or Enter keeps the move, Escape or a right click gives it up. The Item panel's coordinates take an exact place
(x, y up, z: the course's own axes). The arrow keys and Page Up / Down do not move the selection: they work the
[right-click menu](Stage-editor-windows#the-command-palette-and-the-right-click-menu). A gamepad's D-pad nudges by the
**step** (the Move tool's field, in units, 0.5 at first), which also rounds a drag when "Snap drags to the step" is on.
Each move is one step, and Ctrl+Z / Ctrl+Y undo and redo moves with the rest. A point moved back to where the stage
has it leaves the list.

### Turning and scaling

With faces or corners picked (the Move tool), **R** turns them about their middle, as Blender's rotate does, and **R then
S** scales them:

- **R** turns about the upright axis (y); then **X**, **Y** or **Z** turns about that axis of the course instead. The mouse
  turns half a degree a pixel to the right, Shift and the wheel 15 degrees a notch, and a typed number (digits, a minus
  first, one point; Backspace edits) is the degrees exactly, whatever the mouse does: the degrees more than the faces or
  corners have (they have no angle of their own to set, so the status line says "from where they are"). A positive turn goes the way the same
  degrees turn (y) or tip (x, z) an object, so faces and objects turned together go alike; a turn by a whole number of
  quarter turns is exact (the corners keep whole places, and four quarter turns give them back).
- **S** (while R is on) scales along every axis; then **X**, **Y** or **Z** scales along that axis only, and the same key
  again along all of them. The mouse doubles the size every 200 pixels to the right (halves it to the left), Shift and the
  wheel add a tenth a notch, and a typed number is the factor (1.5). A factor of 0 along one axis flattens the selection
  onto a plane through its middle (a sloping strip made level); a negative factor (the faces would be turned inside out,
  and a face is seen from one side) and 0 along every axis are refused.
- **R** again turns about y again. Each of these keys starts again from where the points were when R was pressed.

The middle (the pivot) is the centre of the box the picked corners fill, where the handle sits; it is marked with a yellow
ring and cross while the change goes on, with the axis line through it in the axis's colour. The status line shows what is
done and how much ("turning about x: 30.0 degrees"). The points move live; a click or Enter keeps the change as one step of
undo, and Escape or a right click gives it back. While R is on its keys are the only ones: the camera does not fly (S scales)
and the digits of the number row and the keypad type the number.

As with G, every corner of the picked faces moves, and with it every face that uses it (a corner shared with faces not
picked goes with the selection, so nothing tears); the points of other faces kept apart at the same places go too. The
objects among the picked faces go to their turned or scaled places, standing as they stood (their own turn, lean and size
are kept; R on objects alone turns them in their own stance, see [New objects](Stage-editor-objects-and-pictures#new-objects)). In the connected rally's join
editor the change is recorded as corner entries (*Move a corner*, one for each corner of a picked place, each by
its own distance, and one for each object), so "Build the course again" keeps it.

A face moved a whole cell (32 units) or more is drawn from its new cell once the scene has been
made again (see below): the editor does that by itself a moment after the last edit, so the face is
shown right in the editor too, and saved and raced the stage rebuilds its cells from the moved points.

## Cutting faces: the knife

**Shift+K** (or the Edit section's **Knife** button, or the palette) takes up the knife: click the two ends of a
line over the view, or drag it. The line and the eye make a plane, and the faces it cuts are cut in two along it,
edge to edge:

- with faces selected, the selected faces whose outline on the screen the line crosses (a long strip of ground can
  be cut across in one stroke, however many faces it holds);
- with nothing selected, the faces under the line (the nearest one under each point of it).

The knife cuts into the **simplest pieces**: a quad cut across from edge to edge becomes two quads; a corner cut
off is a triangle, the rest a quad and a triangle; a triangle becomes a triangle and a quad. A line within 2 cm of
a corner goes through the corner, so no sliver is left beside it. The new corners lie on the face's edges and take
the light and the opacity of the picture over the face mixed along the edge, and each piece shows its part of the
face's picture. The game draws a quad as two triangles (corners 0, 1, 2 and 3, 2, 1) and mixes the light, the
opacity and the picture across each, so pieces drawn along other diagonals can shade a little differently inside;
the surface and the picture stay where they were as long as the face is flat and its picture lies on it evenly. So a
quad is cut into the simplest pieces only when it is **flat** (its fourth corner within 3 cm of the plane of the
other three) and each picture laid by its corners **lies on it as on one triangle** (at the fourth corner, within a
sixteenth of the picture, 16 of its 256 pixels, of where the first triangle's laying puts it; a picture laid from
the world always does); another quad (a fold, a picture stretched over a strong trapeze) is cut as below.

**Keep the exact look** (the Move tool's option *Knife: keep the exact look*, kept in the editor's interface
settings, `knife_exact_look` in `var/rc2k_editor_ui.toml`): the knife cuts each of the face's two triangles on its
own, so every piece lies within one of them (or is two of them, drawn as they were) and the cut face looks exactly as
it did, its shading too. A quad cut across from edge to edge then becomes two triangles and two quads (a new corner
on its diagonal too). Use it where the shading must not change at all.

In both, each piece shows its part of the face's picture (a picture laid by the face's corners is given to the pieces as picture corners
of their own, saved in the extended course's `FPIC`; one laid from the world needs none; the picture over a face's
own, such as a join's fade, gets corners of its own where it is laid otherwise), so the stage looks the same
until the pieces' light is changed. A face beside one cut that shares the edge the cut crosses gets the new corner on
that edge too and is laid again as a triangle and a quad (or three triangles), so no gap opens between
them (the Gaps view stays clean). The pieces are
picked afterwards, ready for the Light section; the cut is one step of undo (undo picks the face again, redo its
pieces). Escape or a right click puts the knife down. Refused, with the reason: a line that crosses none of the faces,
a face crossed twice (bent in), a texture whose record cannot be read, a cut that would make pieces of more than 4096
faces (those cut and those beside them).

In a mod's mode that takes cuts (the connected rally's join editor) the cut is an entry of the mode's document,
*Cut faces* (`[[join.knife]]`, see [Connected rally internals](Connected-join-editor#the-connected-rallys-join-editor)),
which names the faces by their centres and the cut's plane, and carries `exact_look = true` when the option was on;
the course built again shows the pieces, which are picked.

## Splitting, extruding and duplicating faces

**Y** (or the Edit section's **Split faces off**) splits the picked faces off the faces they share corners with:
each corner a picked face shares with a face that is not picked gets a point of its own for the picked faces, at
the same place. Moving them afterwards (G, the handle, the coordinates) leaves the others where they are: a tree
wall whose foot is welded to the top of a fence can be moved back from it. The faces stay picked; one undo step. (Y
locks the Y axis while a grab is going on, as X and Z do.) In a stage the faces are laid again as added faces on the
new points (the face deleted and its copy added, as the knife does).

**Ctrl+E** (**Extrude an edge**) carries a face on across one of its edges: with one face picked, the edge nearest
the mouse; picking corners (Tab), the edge between the two corners picked. The new face shares the edge (its two
corners are the edge's own points, so no gap opens) and is the face moved across it: the next fence panel beside a
fence, the next strip of ground. It has the face's record: the picture laid the same way (so it repeats as the next
tile of the face's own), the light of each corner, the type byte and the switches (a fence stays a fence the car
does not drive on, a wall stays solid), and the face's own picture corners if it has them. Its far edge then
follows the mouse, on a plane facing the camera through it: a click or Enter lays it there, Escape or a right click
lays it straight on, as long as the face. **Ctrl+D** (**Duplicate faces**) copies the picked faces, which follow the
mouse whole: a click or Enter lays them, Escape or a right click lays them where the faces are. Each is one undo
step, and what was laid is picked.

In a mod's mode that takes them (the connected rally's join editor): Split is a *Split faces off* entry
(`[[join.split]]`, faces named by their centres; there corners that only stand at the same place count as shared
too, since the join editor moves every corner at a picked place, and the split corners are set apart by the least
step the course holds, a 65536th of a metre), and the faces extruded or duplicated are *Face laid by a tool*
entries (`[[join.lay]]`: their corners' places, record and pictures by kind), as New face makes; the course built
again shows them and they are picked.

## Adding faces

The tools on the shelf (keys 1 to 5: Move, Face, Object, Lines, Sculpt) choose what a click in the scene does.
**Move** picks and moves, as above. **New face** (key 2) picks on the stage's drawn faces, nearest first (a face taken
away is not picked), and shows what is picked in green. Walls are made with the [Lines](Stage-editor-lines#lines) tool.

- **New face**: click for each corner in turn, round the edge: a triangle (three corners) or a quad
  (four); a click on the first corner again closes the face and makes it (a corner already in the face
  is refused, with the reason). A corner within a unit of a point the stage already has joins that point, so the new face meets
  its neighbours exactly; else a new point is made at the place clicked. **A corner over empty space** (a hole in
  the ground, the sky), once the first corner is picked, is not refused: it lands on a corner of the stage within 8
  pixels of the mouse, else on a face's edge within 8 pixels (a new point on the edge), else on the plane through the
  three corners picked (with one or two, or three in a line, on the level of the last one), as far as 2 km along the
  line of sight; a place on the plane within a unit of a point of the stage joins that point, and the ring is yellow there. While corners are being picked, a ring under the mouse shows where such a click would land (yellow
  on a corner or an edge, blue with a cross on the plane). So the fourth corner of a quad over a hole is clicked
  where the hole's corner is. "Make the face" adds it. A flat face
  is turned to face up (the game's own ground faces wind that way). The first face selected lends its
  light bytes; the rest of its look is the "new faces" look below.
  A texture clicked in the list while the New face tool is up is always the one new faces get, also when the stage's table lacks it
  (it is added to the table; select no face first).

New faces and walls look like **the new faces' look**: a texture (clicked in [the texture browser](Stage-editor-objects-and-pictures#the-texture-browser)), a type byte and switches.
"Copy the picked face's look" takes all three from the face picked; a texture clicked in the browser, or "Use for new
faces" under it, sets the texture. The Item panel names the texture's surface. A face or wall cannot be made before a
texture is chosen. What was made is selected, and one undo deletes a face or wall again whole
(its points, faces and the ground's wall bits together). The new points and faces are numbered after the
stage file's own, which the edit list keeps ([The edit list](Stage-editor-stages#the-edit-list)).

## The light of corners

Each drawn face keeps a light for each of its four corners (0 dark to 255 full): the shade the corner is drawn with,
which is how the stages' ground is shaded at the foot of walls and hills. The Item panel's "Light" section sets the
light of the corners picked (Tab picks corners; with faces selected, every corner of them):

| Control | Does |
| --- | --- |
| the **Light** slider (0 to 255, 128 at first) | sets the light to its value when it is let go |
| **Darken**, **Lighten**, or the keys [ and ] | darken or lighten by the step |
| the **Step** slider | the step, 1 to 128 (16 at first) |

- A corner is a point, and every face that uses the point takes the change at its own corner there, so the shade stays
  even across the faces that meet. It is the front light: the back light of a face drawn from both sides is not changed.
- The section says the light the corners have now, or "mixed" with the least and the greatest.
- One press is one step of undo.
- The lights are saved in the edit list as `[[light]]` tables, one for each face (`face`, `from`: the four lights the
  file has, `to`: the four it gets), checked against the file as a look is. A list without any is read as one with
  none.
- In a mod's mode that builds the course the mode has its own entry kind
  ([the join editor](Connected-join-editor#the-connected-rallys-join-editor)).
- In the connected rally's join editor the section also sets and clears the picked corners' **lamp light**: the light
  of a night stage's street lamps, added to a lamp-lit face's corners by an amount at each (*Lamp light of corners*
  entries, see [the join editor](Connected-join-editor#the-connected-rallys-join-editor)).

## In a mod's mode

In a course a mod's program builds (the connected rally's join editor) the tools of the stage editor all work as in a
stage. Each of them is kept as entries of the mode's document instead of the stage's edit list:

- moving faces and single corners (with the handle, G or the coordinates);
- Del, Ctrl+J, Ctrl+T, the texture list, the switches, the Light section, the picture over a face;
- New face, the Lines tool (walls too), and New object (an object put; an object moved, turned or deleted as any face
  is, by picking it).

A tool's step is one step of undo (two when one move takes faces and objects together).
[The join editor](Connected-join-editor#the-connected-rallys-join-editor) has the entries.

## Sculpting the ground

The **Sculpt** tool (key 5) raises and lowers the ground within a circle, as Blender's proportional editing does, in any stage's
ground: a stage of the game (the edits are saved in a mod's edit list), a stage of a mod, and a stage made with a road line (sculpt after
Apply). The Item panel's Tool section sets how:

- **Stroke.** *Drag up / down*: press on the ground and drag the mouse up to raise the ground in the circle, down to lower it; the ground
  follows the mouse's height (**Strength**, 0.1 to 3, scales it: 1 is the normal pace) and the height reached is written beside the circle. *Brush*: hold the left button to
  raise the ground under the circle, Ctrl and the left button to lower it, and sweep the circle along. *Flatten*: hold the left button and
  sweep: the ground is levelled to the height of the place first clicked, or to a height typed in the panel (tick
  *Flatten to a typed height*).
- **The circle.** A ring on the ground under the mouse shows the radius, and white dots the points that will move (the bigger the dot the
  more of the stroke the point takes). The wheel sets the radius (1 to 300 m, 30 m at first), Shift and the wheel in finer steps; Ctrl and the wheel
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
  The right button or Escape gives up a stroke while it is held.
- **In a mode of a mod** that takes the editor's moves (the connected rally's join editor) a stroke is an entry of the
  mode's document, *Ground sculpted*: the places it moved and how far, in as many entries as the text of each holds, one
  undo step. A stroke of more than 4096 places is refused with the reason: a smaller circle does it. The objects on the
  ground follow as in any stage. The stroke is shown at once, and the course is made again from the entries a moment
  later. A stroke is not begun while the last one is still being made.

**Bumps.** The fourth stroke, *Bumps*, lays bumps over the ground: rolling land, mounds or hollows. It makes them from a noise
(gradient noise in up to four layers, worked out with whole-number hashing and plain arithmetic), so the same settings and seed give the
same land on every machine; nothing about it is random or depends on the time. The Item panel sets:

- **Where.** *Box*: press on the ground and drag a box. *Outline*: click the ground at each corner; click the first corner again (a ring
  marks it) or press **Enter** to close it. *Brush*: hold the left button and sweep the circle (the wheel sets its radius, as for a stroke);
  more strokes add to the bumps shown. *Along a road* (a stage made with road lines): click a road, or beside it, for a band beside that
  road, or press **Every road**; the band lies **From** and **To** metres (0 to 500) beyond the edge of what the road lays (its surface, verges and
  sidewalks), on **Both sides**, the **Left side** or the **Right side** (as the road line runs).
- **How.** **Height** (0.1 to 30 m): the most a place rises or falls. **Size** (2 to 500 m): about the width of one bump. **Detail** (1 to 4):
  layers of bumps each half the size and half the height of the one before. **Seed**: another number, other bumps (**Next seed** adds 1).
  **Shape**: *Rolling* (up and down), *Mounds* (up only, the ground between them as it was) or *Hollows* (down only).
- **The edges.** The bumps rise from nothing at the border of a box, an outline or a band over its **Edge** (1 to 200 m), and fade out to a
  brush's rim, so no border leaves a step. **Keep clear of the roads** (0 to 100 m) brings them down to nothing at the edge of what the roads
  lay over that distance.
- **What moves.** The ground's points (with *Include the ground beyond the course*, the banks beyond the course's edge too). The road, its
  verges and sidewalks, the walls and fences never move, and neither does a point the ground shares with them, so the land beside a road
  stays joined to its edge with no gap. Where two pieces of ground meet without sharing their points (a corner of one lying on the
  other's edge), the corner follows that edge, so no crack opens; an Apply that carries sculpted or bumped ground does the same. In a
  stage made with a road line only the road line's own ground moves (the points an Apply carries over, see below). Objects rise and fall with the ground face they stand on. The points move, none are added: bumps smaller than about
  twice the spacing of the ground's points (16 m on the eased land of a road line) cannot show. A road line's **Land face size** lays that
  land finer, down to 1 m (see [Land face size](Stage-editor-roads#land-face-size)): choose it, Apply the road line, then bump.
- **Shown before they are applied.** What is drawn shows the bumps at once in the view, and every change of a setting shows them again.
  **Enter** or **Apply bumps** makes them one step of undo (moved points in the edit list, as a stroke); **Escape**, the right button or
  **Drop** drops them, and so does another tool, another stroke, an undo or any other change of the stage. In a mode of a mod that takes the
  editor's moves they are *Ground sculpted* entries like a stroke (more than 4096 points are refused: a smaller area).

**Road lines.** The ground of a stage made with a road line is sculpted after Apply. Applying the road line again makes the stage again: the
new ground takes the height the sculpted (or bumped) ground had over the flat at each place (ground the old stage did not reach stays flat), and the
Item panel says how many points were carried over; the stage's other lines are then applied on that ground, so fences and poles follow it.
Points of the road and verge, and anything sculpted with *Include the road*, are made flat again. A road line whose ground and road share one look cannot be told apart and gives flat ground.

## The scene made again

Some edits cannot be shown by changing the stage's tables in place: faces added or deleted, objects taken
away or put back, a face moved into another cell. The panel then says so, and about a second after the last
edit (or at once with R, with nothing picked, or the button) the editor loads the stage again, with the edits in its course, and goes
on where it was: the camera, the selection and the undo steps stay. It takes a stage's loading time, with the
loading picture. Faces added in the meantime are drawn as green outlines. Edits of a look, a texture, a switch, a place
and deleting a drawn face are shown at once without it.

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
(in a test of the game's code) finds a probe crossing the line stopped by it, in either direction, and finds the same
ground under it as without the wall. The upright fence faces above only draw. The editor does not run physics, so its own view does not
show collision; race the stage with the mod on. A ground face given a wall bit stops a car at every edge it
shares with a face that has the other bit (or both): marking a face for one wall can make another edge of it a
wall too, where its other neighbour has the other bit.
