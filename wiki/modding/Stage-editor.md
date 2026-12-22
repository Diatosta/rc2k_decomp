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
courses ([New stages](Stage-editor-stages#new-stages)).

This page is the manual of the tool. The files it writes (the stage folder, `stage.toml`, the edit list, sections)
are described on [Stages of a mod](Mod-stages).

The editor's steps are taking faces and objects away, moving faces and corners, adding faces
and walls, changing textures, and new stages. The editor is part of the builds that have the
[debug window](The-debug-window) (the 64-bit desktop builds: it draws its panel with the same
toolkit); the advanced page has no stage editor row on the handheld, the phones, the web build and
the 32-bit Windows build.

## The pages of the manual

| Page | What it holds |
| --- | --- |
| This page | Opening a stage, flying, views, the work light, picking, taking away, moving, the command palette, adding faces and objects, sculpting, painting, textures, collision |
| [Windows and keys](Stage-editor-windows) | The editor's windows (the Item panel, the shelf, the status bar, workspaces, the outliner, the Rallies window, the next-step strip and the test drive), the Blender-style keys and the stage's checks (gaps, overlaps, the road network). |
| [Lines, roads and streams](Stage-editor-lines) | The Lines tool: wall, pole and stream lines, and the road line with its sections, fords, junctions and heights. |
| [Saving, maps, new stages, sections and pace notes](Stage-editor-stages) | Saving into a mod, the stage's map, new stages and the Stage details, the Sections window, the pace notes and the edit list. |


## How to

The same steps are in the help window (F1), under "How to use the editor": a list of topics on the left (the steps, the keys, the gamepad, and one topic for each mod mode that works on the course open) and the text of the one chosen on the right, in short points, with the keys in tables. F1 (or the Help button) opens on the topic of the tool that is up: Move, Add a face or a wall, New objects, Sculpt the ground, Lines (a wall line opens "Lines: walls and presets", a road line "Lines: roads and junctions") or the topic of the mod mode's tool. The long explanations of the Item panel live there: the panel keeps one dim line, marked (?), for each, and hovering it shows the rest. Every tooltip wraps at one width.

## Opening it

1. In the game's menus choose Options, then "advanced". The first page's last row is "stage editor" (the builds
   that have no editor have no such row).
2. Enter (or the left or right key, or a tap) shows the list of stages, on the screen of the replay slots.
3. Move the highlight to a stage and press Enter (or click it, or press the pad's confirm button). The stage
   loads as for a race, with its loading picture, then the editor draws it. A stage of a mod opens as the mod
   has it, with what was saved into it.

Escape (or "back") leaves the list without opening a stage.

The list holds every stage at once, twenty to a page, in two columns:

| Rows | What they are |
| --- | --- |
| "New stage", the list's **first** row | Opens the editor on a blank flat stage, in the look of the last course of the game opened from the list, with the panel's new stage form already open ([New stages](Stage-editor-stages#new-stages)). |
| The game's stages | Each with its course number; the first digit is the rally (`41 Clocaenog centro`). |
| The stages of the mods in force | The stage and its mod (`Flat (sample)`). |
| The targets of the mods' editor modes | The mode and the target of its document (`wales_fwd - Connected rally joins`), one for each file of the document's folder. A target opens the editor on that mode as the mods page does. A mod in an archive has none here: its own menus open them. |

| Input | Does |
| --- | --- |
| Up, down, the pad's stick, the mouse | Move the highlight; it goes over the empty rows of the last page |
| Left, right on a stage | Move to the other column |
| Left, right on the page row (`2/3`: the page and how many there are) | Turn the page |

The list opens on the page of the stage opened last. That holds for a stage of a mod too (it is found by its name,
so a stage made or a mod switched on since does not move it), and a stage made in the editor is the one the list
opens on next time.

### Leaving

Escape, or the Close button, leaves for the menus and closes the panel's window. The
[debug window](The-debug-window) stays as it was: open if it was open before the editor, closed if the editor
opened it. Nothing is saved on leaving: the panel's button saves.

The car stands still, there only to show a size: the keys that fly the camera are not the car's. Neither the car
nor anything else of the race makes a sound while an editor is open; the sounds come back with the next race.

## Placing the car

The car is never driven in the editor, but it can be put anywhere to see the stage from it. P (or "Place the car" on the tool shelf)
enters place mode; a click on the scene puts the car on the ground under the click: standing on the face the click hit, at its
height and on its slope with the wheels on it, and facing along the course at the nearest checkpoint of the route. Place mode then
ends. C puts the camera behind the car where it now stands. P again or Escape leaves place mode without placing, and a gamepad's pick button at the cross
places as a click does. A click on no face, on a wall or a fence, on a face the car does not drive on, or at a place the game
finds no ground of that face under (past the stage's limits) is refused, with the reason in the status bar. The place is not saved
in any document, and the next race starts on the start line as always. It works on a stage and on a mod's mode on a course a
program builds (the connected rally's join editor). A mode that has a command on P keeps it: the button on the shelf then enters place mode.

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

Whether it is shown, its corner and its size are kept in the interface settings ([above](Stage-editor-windows#size-of-the-interface-and-compact-mode)), so
it comes back as it was. F3 is a key the editor keeps (and Shift+F3 with it): a mod's tool or command may not take it.

## The work light

A dark stage (a night look, a dusk section, a join built in the dark) is hard to work on: the faces are near black
and the fog closes in. **Work light** (the Tools window's View group, or Alt+L; also in the command palette) lights
the editor's picture: every face is drawn brighter, those dark by their own corner light too, the stage's tint gives
way to plain light, and the fog thins. While it is on, a slider under it sets the brightness, from 10 to 100 per
cent (50 to start with): at 100 the stage is in plain light, its darkest corners at half light, with no fog. Both
renderers show it, in the stage editor and in a mod's mode such as the join editor.

It is only the view. Nothing of it is saved in the stage, the mod or the joins, and it marks nothing unsaved; a test
drive (F9) and the race keep the stage's own light, and the Sections window's look and the corners' light are
edited as they are. Like the other View switches it is off each time the editor opens; after a test drive it comes
back as it was.

## Reference pictures

A picture can be laid on each side (front, back, right, left, top, bottom) to trace a road or a building from. The shelf's "Reference pictures" section lists every side, in any view, one fold-out each (the side the view is on comes first and opens by itself, and the others stay as they were), so that several pictures can be lined up from the perspective view too. A side's fold-out takes a picture file (a PNG, a JPEG or a PCX; a picture of more than 4096 pixels on a side is shrunk to that) typed or pasted as a path or chosen with the **Choose...** button, which opens the system's file picker (not shown where the system has none, as on the handheld). The picture is laid on the plane of that side: its middle (metres to the right and up of the view), its width in metres, its turn in degrees, its opacity and the place of its plane are set in the fold-out; "Middle at the view's" (in a view of that side) puts its middle at what the view looks at. The width, the turn, the middle and the plane are each one drag box shown with its unit ("3500.00 m", "90.0 deg"): drag it to change the figure live (0.05 m per pixel, 0.5 degree for the turn; Shift finer, Alt faster), or click it without moving (Ctrl+click works too) and type the number (Enter or Tab keeps it), and the opacity is a slider; every view shows the change at once. A picture stays where it is in the course: in the view of its side it moves and zooms with the view, and it is not shown in another side's view (or in perspective, unless the switch below asks). "Shown" hides it and "Remove" takes it off.

**Where they are kept**: a picture may hold personal things, so reference pictures are never saved inside a mod, and no path of your machine is saved in one. When a picture is loaded the editor copies it (at most 192 MB) into this machine's own folder `var/editor/reference/<mod id, or game>/<place>/`, under a safe name (letters, digits, `-`, `_` and `.`; a taken name gets a number), and the list of what lies where (`references.toml`) is saved there with the edits (Ctrl+S). The place is `stage-<id>` for a stage of the mod, `level<NN>` for an edit of a game stage and `course-<mode>-<target>` for a mode's course. To read a changed picture again, load it again; removing a picture takes its copy away. A `views.toml` found in a mod is refused (see [Mod stages](Mod-stages)): take it out of the mod's folder.

A picture is drawn one of two ways, chosen in the section.

**In front of the scene** draws it over the 3D scene and under the editor's windows (an overlay in the view of its side).

**Behind the faces** draws it in the 3D scene itself, as a textured polygon at the far end of the view with the depth test: the stage's faces hide it and it is seen where no face is (where the sky would be), and with the wireframe (Z) on it is seen over the faces, between the lines.

**Also in perspective** lays the picture on its plane in the world (the "Plane at" field, the plane's place along the view's axis: the height of a top view's, the distance of a front view's) in the perspective views; the faces before the plane hide it, and with the wireframe on it is seen through them. The opacity counts in all of these. Both ways work with the GPU and the software renderers, and only in the editor (a race never draws them). The pictures are saved with the edits (Ctrl+S; the panel says "unsaved" while they are changed): for a stage of the game, in the edit list's folder as `srclvls/levelNN/cdat00c.views.toml`; for a stage of the mod's own, `stages/<name>/views.toml`; for the course a mod's mode builds, `editor/<mode>/<target>.views.toml`, all in the mod's folder. A picture inside the mod's folder is kept by its path relative to it; the picture files themselves are never copied or changed.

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
| A | Pick the face (in the corner mode, the corner; with the new-face or wall tool, the corner or point) under the cross |
| X | The next face under the cross |
| B | Take the face away, or put it back |
| Y | Switches between moving faces and one corner (like Tab); with the new-face or wall tool, makes the face or the wall of the corners or points picked |
| Left / right shoulder | Undo / redo |
| D-pad | Nudge the selection by the step: left / right along x, up / down along z (not while a menu is open) |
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

What is picked stays picked through an edit, also one that numbers the faces anew: faces added or
deleted, undo and redo, the stage made again (Save, Apply), and in a mod's mode (the connected
rally's join editor) every rebuild an edit asks for. A face is found again by its number where the
edit keeps it, else by where its corners stand; a picked corner is its face's same corner (so
corners moved on one axis and then on another stay picked), else the corner standing at its place.
A face the knife cut is followed by its pieces, and a cut undone picks the face again. Only what the
edit takes away is let go.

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

For exact moves, press **G** and lock an axis with X, Y or Z: a number typed then (digits, a minus first, one point;
Backspace edits) is the distance in metres along that axis, whatever the mouse does, and the status line shows it; a
click or Enter keeps the move, Escape or a right click gives it up. The Item panel's coordinates take an exact place
(x, y up, z: the course's own axes). The arrow keys and Page Up / Down do not move the selection (they work the
[right-click menu](#the-command-palette-and-the-right-click-menu) instead); a gamepad's D-pad still nudges by the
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
are kept; R on objects alone turns them in their own stance, see [New objects](#new-objects)). In the connected rally's join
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
a face crossed twice (bent in), a texture whose record cannot be read.

In a mod's mode that takes cuts (the connected rally's join editor) the cut is an entry of the mode's document,
*Cut faces* (`[[join.knife]]`, see [Connected rally internals](Connected-rally-internals#the-connected-rallys-join-editor)),
which names the faces by their centres and the cut's plane, and carries `exact_look = true` when the option was on;
the course built again shows the pieces, which are picked.

## Splitting, extruding and duplicating faces

**Y** (or the Edit section's **Split faces off**) splits the picked faces off the faces they share corners with:
each corner a picked face shares with a face that is not picked gets a point of its own for the picked faces, at
the same place. Moving them afterwards (G, the handle, the coordinates) leaves the others where they are: a tree
wall whose foot is welded to the top of a fence can be moved back from it. The faces stay picked; one undo step. (Y
locks the Y axis while a grab is going on, as X and Z do.) In a stage the faces are laid again as added faces on the
new points (the face taken away and its copy added, as the knife does).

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
done now is greyed with its reason. Under a line come the rest: Take away (Delete in a mod mode that deletes; Put back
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
| Next line is the road |  | the Lines tool is up and the next click starts a new road, wherever it lands |
| Next line is a wall |  | the Lines tool is up and the next click starts a new wall line, wherever it lands |
| Next line is poles |  | the Lines tool is up and the next click starts a new row of poles, wherever it lands |
| Next line is a stream |  | the Lines tool is up and the next click starts a new stream line (a channel cut into the ground and laid with water), wherever it lands |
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
| Split here |  | splits the line at the right-clicked point (again: takes the split away) |
| Start line here |  | the race starts at the right-clicked point of the main road (again: takes the mark away) |
| Finish line here |  | the race finishes at the right-clicked point of the main road (again: takes the mark away) |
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
| Take the line away |  | takes the right-clicked line away (one undo step) |
| Select the whole line |  | picks every point of the right-clicked line |
| Wall along this road |  | a new wall line tied along the whole right-clicked road line, on the side clicked, 4 m from its edge (Apply builds it) |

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

## Adding faces

The tools on the shelf (keys 1, 2) choose what a click in the scene does: **Move** (picking and moving, as above)
and **New face**, which picks on the stage's drawn faces, nearest first (a face taken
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

**The light of corners.** Each drawn face keeps a light for each of its four corners (0 dark to 255 full): the shade the corner is drawn
with, which is how the stages' ground is shaded at the foot of walls and hills. The Item panel's "Light" section sets the light of the
corners picked (Tab picks corners; with faces selected, every corner of them) to a value (the slider, which sets it when it is let go; keys [ and ] darken and lighten), or darkens or lightens
it by a step (Darken, Lighten). A corner is a point, and every face that uses the point takes the change at its own corner there
(the front light; the back light of a face drawn from both sides is not changed), so the shade stays even across the faces that meet;
the section says the light the corners have now, or "mixed" with the least and the greatest. One press is one step of undo. The lights
are saved in the edit list as `[[light]]` tables, one for each face (`face`, `from`: the four lights the file has, `to`: the four it
gets), checked against the file as a look is; a list without any is read as one with none. In a mod's mode that builds the course the mode has its own
entry kind (see [Mod programs](Connected-rally-internals#the-connected-rallys-join-editor)) and the panel here refuses, saying so.
In the connected rally's join editor the section also sets and clears the picked corners' **lamp light** (the light of a night
stage's street lamps, added to a lamp-lit face's corners by an amount at each; *Lamp light of corners* entries, see
[the join editor](Connected-rally-internals#the-connected-rallys-join-editor)).

**In a mod's mode every tool works.** In a course a mod's program builds (the connected rally's join editor) the tools of the stage editor all work as in a stage, and each of them is kept as entries of the mode's document instead of the stage's edit list: moving faces and single corners (with the handle, G or the coordinates), Del, Ctrl+J, Ctrl+T, the texture list, the switches, the Light section, the picture over a face, New face, the Lines tool (walls too), and New object (an object put; an object moved, turned or deleted as any face is, by picking it). A tool's step is one step of undo (two when one move takes faces and objects together). [Mod programs](Connected-rally-internals#the-connected-rallys-join-editor) has the entries.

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
data has no names for them; a model a mod adds shows its title). A **Filter** field narrows the cells by name, group or the stages that have the object, and the tabs choose what is listed: **This stage's** (first: the kinds the stage being edited has), **All**, and the groups **Trees**, **Buildings**, **Vehicles**, **Signs**, **People**, **Animals** and **Others**, then one tab for each other group name a mod gives its models (`group` in the mod's `assets.toml`, [Adding models and pictures](Adding-models-and-pictures); a mod may also name a game group, in any case, to put its model there). The game does not say what an object is, so the groups of the game's objects were sorted by hand, looking at each one: a table of the object numbers (all the vehicles, such as lorries and cars, the two animals, the buildings and sheds, the trees and bushes, a few signs and the odd objects that are Others). An object that is not in the table is in Others. Hovering a cell says how large the object is drawn (below), which group it is in, which stages have it, which of the stage's own objects it is
(with right-click: the camera flies to one the stage has, a little way from it, about its size away, looking a little down; each click shows the next one of the kind) and the stage whose pictures draw it. An object whose picture the game does not have (object 487 asks for a picture no file holds) is drawn white, as the game draws it. Only the records of a stage's objects are read for the list, so the game's test stages that are in none of its rallies (11 to 16) give theirs too, although some of their courses' faces name points that are not there (objects 33 and 495 stand only in those stages). A stage or a model that cannot be read at all (a course shorter than its counts, a model that is not there) is named once in the Messages window when the list is complete, not on every opening.

Choose an object, set the turn and click the ground: the object stands where the click met the face (the face under the click is the
ground it stands on), turned as set, and is picked. **The turn** is the slider (degrees), or **R**: the object is turned by the mouse
as Blender's rotate does (half a degree a pixel; type degrees and the typed number takes over; **Enter** or a click keeps it, **Escape**
or the right button gives back what it was), or **Shift and the wheel**, 15 degrees a notch. (The bracket keys the tool had are gone:
they are not on every keyboard.) One undo takes the object away, and it is shown in the scene when the course is made again.

**Lean and size.** While R is on, an axis key chooses what the mouse (and a typed number, and Shift and the wheel) changes, as
Blender's R and S with an axis do: **X** or **Z** tips the object about that level axis of the course (the mouse half a degree a
pixel and the wheel 15 degrees a notch, both tipping it that much more than it was when R was pressed; a typed number *sets* the
tip about that axis, see below), **Y** turns it about the upright axis again (as R alone; a typed number is the turn itself), and
**S** sizes it (the mouse a tenth of a sixteenth of the model a pixel, a typed number how many times the model: 1.5,
the wheel a sixteenth a notch). A typed number is always the value itself, never a change: the turn, the tip about the axis or
the size (times the model, 1 is its natural size), whatever the object had before; the mouse and the wheel are relative. Each axis key starts again from the pose the object had when R was pressed. S alone still flies the
camera back: the camera does not fly while R is on. The tool's panel has **Lean (degrees)**, **Lean heading (degrees)** and
**Size (sixteenths)** sliders (with "Usual size" to go back to the kind's usual size): a new object still starts upright at its
kind's usual size until they are set.

A record holds one lean (how far the object tips from upright, up to 180 degrees) about a level line of one heading (0: the
course's x axis), after its turn about the vertical. One tip is that lean exactly. A tip of an object that leans already (X, then
Z in a second R) is made exactly too: the new lean and heading are where the object's own up now points, and the turn about the
vertical takes the twist that two tips about different axes give (so the turn changes a little: tipping 30 degrees about x and then
25 about z leans the object 38 degrees and turns it about 7 degrees); only the record's bytes round it (a 256th of a turn).

**The tip about an axis.** A typed tip is the *tip about x* or *about z* the object ends with: the angle at which its own up
leans from the vertical when seen along that axis (the up's tilt in the plane of that axis and the vertical; about x positive tips
the up toward -z, about z toward -x). An object tipped about one axis only has that tip equal to its lean. Typing a tip about x
keeps the tip about z (and the other way about), as a tilt up to half a turn (an object typed upside down keeps the other tip's
way, not its side), and the object swings the shortest way, so its turn about its own up changes only as much as the record's one
lean needs. The tip about x of an object that is tipped a quarter turn about z cannot be told (its up lies level along x): the
up then stays level. Typing 0 stands it up again. The turn stays what it was.

**The preview.** While the tool is up and an object is chosen, the object is drawn as a blue ghost on the ground under the mouse, turned as set (the slider, R, Shift and the wheel turn the ghost), so that a click puts it where and as it is seen. The ghost is the model's shape, not its pictures, placed by the rule the race draws an object by: its record's turn, lean, size and shift from its point; so the ghost, the object put in the editor and the object in the race stand in the same place at the same size (the ghost of selected objects being turned too, a stage's own leaning or enlarged ones included).

**Its size and stance.** A stage's record of an object gives its size (in sixteenths of the model as it is modelled: the game draws the same model at different sizes, a pipe at 16 in most stages and at 36 in one) and may lean it. An object put stands upright (no lean, whatever the stage it is from does) at the size the game's stages draw its kind at most often (of sizes as common, the one nearest the model's own); a model a mod adds is put at its own size. The size in the cell's tooltip and the tool's line is that size.

**Objects already there.** The objects the stage has and those just put are edited like any other part of the course: with the Move tool a click picks an object where its model is drawn: the model as it stands (turned, leant, sized), every face of it whole, the see-through parts of its pictures too, so a long object (a row of spectators) is picked anywhere along it; a face only from the side the race draws (a row of spectators seen from behind is not there, and a click goes through it); an object the race turns to the eye (a spectator drawn as one picture) is met turned to the view, as it is seen; the nearest of what the click meets wins, an object before the ground behind it (an object whose model the editor cannot read is met within a small sphere about its foot, as before). The object a click would pick is outlined in yellow under the cursor. Alt+click, or "Next face under cursor", picks the next one under the cursor, and then
**G** (the mouse, or a typed distance along a locked axis) and the handle move it, **Delete** takes it away, and the Item panel shows "*n* object(s) selected" with a **turn** slider (the turn is made when the slider is let go), -15 and +15 buttons, "Turn with the mouse (R)" and the **Lean**, **Lean heading** and **Size** sliders (each sets all the selected objects to the value when let go); **R** and **Shift and the wheel** turn the selected objects as they turn the tool's, all to the first one's turn; **R then X or Z** tips each about the course's axis from its own pose, **R then S** gives them all the size shown. A blue ghost of each shows the change while R is on. Each is one step of undo. A stage's own object that is turned, leant or sized is taken away and put again, so, at the end of the course (the edit list holds the usual `remove` and `add_face` entries, the marker carrying the record's turn, lean and size).

**In the race.** The race draws an object and hits it as it stands: its test of a car against an object turns the model's points by the record's turn, lean and lean heading and sizes them by its size, as the drawing does (and the reach within which the points are tried grows with the size), so a leant or enlarged object is hit where it is seen.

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

**Bumps.** The fourth stroke, *Bumps*, lays bumps over the ground: rolling land, mounds or hollows. It makes them from a noise
(gradient noise in up to four layers, worked out with whole-number hashing and plain arithmetic), so the same settings and seed give the
same land on every machine; nothing about it is random or depends on the time. The Item panel sets:

- **Where.** *Box*: press on the ground and drag a box. *Outline*: click the ground at each corner; click the first corner again (a ring
  marks it) or press **Enter** to close it. *Brush*: hold the left button and sweep the circle (the wheel sets its radius, as for a stroke);
  more strokes add to the bumps shown. *Along a road* (a stage made with road lines): click a road, or beside it, for a band beside that
  road, or press **Every road**; the band lies **From** and **To** metres beyond the edge of what the road lays (its surface, verges and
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
  land finer, down to 1 m (see [Stage editor lines](Stage-editor-lines), "Land face size"): choose it, Apply the road line, then bump.
- **Shown before they are applied.** What is drawn shows the bumps at once in the view, and every change of a setting shows them again.
  **Enter** or **Apply bumps** makes them one step of undo (moved points in the edit list, as a stroke); **Escape**, the right button or
  **Drop** drops them, and so does another tool, another stroke, an undo or any other change of the stage. In a mode of a mod that takes the
  editor's moves they are *Ground sculpted* entries like a stroke (more than 4096 points are refused: a smaller area).

**Road lines.** The ground of a stage made with a road line is sculpted after Apply. Applying the road line again makes the stage again: the
new ground takes the height the sculpted (or bumped) ground had over the flat at each place (ground the old stage did not reach stays flat), and the
Item panel says how many points were carried over; the stage's other lines are then applied on that ground, so fences and poles follow it.
Points of the road and verge, and anything sculpted with *Include the road*, are made flat again. A road line whose ground and road share one look cannot be told apart and gives flat ground.

## Painting and the eyedropper

Two gestures for dressing a stage without selecting faces one by one. Both work in a stage, in a mod's stage and in a mod's mode (the
connected rally's join editor, where the gift is kept as entries of the mode's document, one undo step like any other edit). Holding X or
I opens the **Paint and eyedropper** window (its close button puts both away until the next time X or I is held).

**The eyedropper (hold I).** Hold I and click a face: its whole look is taken, and the window lists it: the picture (the texture, with the
repeat and mirror its entry holds, and the picture over it with its opacity at the four corners), how the picture lies (its turn on the
face, or picture corners of its own, which a piece the knife or a builder cut carries), the four corner lights and the switches. The look stays taken until another is (also when the course is built again or saved and loaded: its pictures are found again in the new table by their kinds), and the eyedropper is now up: a plain click on a face gives it the ticked parts of the
look (*picture*, *lay*, *light*, *switches*, and *opacity* when the taken face has a picture over; the switches start unticked so
that a stray click cannot make ground solid, the opacity ticked). The button
*Give to the selected faces* gives it to the selection. Escape (or the window's button) puts the eyedropper down so that clicks pick again.
Each gift is one undo step (the picture, lay, switches and the light together). Ctrl+T, the New face tool's "Copy the picked face's look"
and this are one code: Ctrl+T is the eyedropper's gift with only the picture ticked. A picture over a face's own stays unless *picture* and
*lay* are both given: then the face gets the taken face's picture over, laid as it lies there, or loses its own when the taken face has
none, so that it shows what the taken face shows (the window says "no picture over it" for such a face). *Opacity* gives the opacity of
the picture over corner for corner, as the light is given: each corner of a face gets the taken face's matching corner's (corner 0 that
of corner 0, and so on). The picture over is laid in the taken face's corner order, so a corner shows the same corner of that picture on
both faces and its opacity follows the picture: a fade across a strip (clear by the road, whole at the verge) carries on along faces that
lie the same way; a face laid the other way round gets it the other way round, as its picture is. It goes to the faces that have a
picture over after the gift (the taken one, or their own when the picture is not given) and to no other. With the picture and the lay
both given, a face's own picture corners become the taken face's (or are taken away when it has none, so that the picture is laid by
its entry as on the taken face); a game stage's edit list keeps no picture corners for the stage's own faces, so such a gift to one of
them is refused with the reason. In a mod's mode the lay is given with the picture only, the light and the opacity are given as taken
(the opacities as corner-opacity entries, beside the corner-light ones), and a mod's own texture entry (one with a record of its own:
a picture laid another way, repeated, mirrored) is given with its record, so the faces get the same entry, not the first of the kind.
A face's own picture corners are not given in a mod's mode (the mode's document has no entry for them: the builder makes them when it
cuts tiles; the window and the message say so), nor the record of the picture over's entry (its entry names the kind only). The lights go in the mode's document as corner-light entries (for each light, the corners that get it), named by the faces' own centres, so a face is found again even when its texture was changed by an entry before. In a mode the parts of one gift (the picture over, the picture with its lay, the switches, the lights, the opacities) are one step of the document: if the mod's program refuses any of them, nothing of the gift is kept and its reason is said. A Lighten or Darken stroke in a mode is asked of all its faces at once, one step of the document; the faces end up selected. A mode's course is rebuilt after each gift by the mod's program, which takes the time any entry of the document takes (about a second on a quiet machine).

**Paint mode (hold X).** (Not while a G grab is going: X, Y and Z then only lock the grab to an axis, and I does nothing.) Hold X and press the left button over the course, then sweep: a ring shows the brush (a sphere of the chosen radius
on the face under the mouse, 1 cm to 100 m on a logarithmic slider, and 0 for the face under the mouse alone, however small it is; the wheel sets it while X is held and the camera stays, Shift and the wheel in finer steps, one notch below 1 cm is the face-only brush and one notch up from it is 1 cm again) and the faces it will
touch are lit. What a stroke gives is set in the window: the *picture* chosen in the Textures window (Face's picture, not "Picture over
it"), the *taken look* (the eyedropper's ticked parts; taking a look with I switches paint to it), *lighten* / *darken* by the light step (1 to 64 of 255, in every face that uses
the corners of the faces swept, as the Light section does), or *set light*: every corner of the faces swept is set to the value of the window's
Light slider (0 to 255; the same value as the Light section's Set uses, shared between them). A stroke keeps to faces of the kind it began on (ground, or walls), so a sweep
along the foot of a wall paints no wall; each face is given the gift once however often the brush passes over it. Nothing is changed until
the button is let go, and then the whole sweep is one undo step; the right button or Escape gives a stroke up.

Keys: X is already the grab's axis key (while a grab is going on it is that), and I is the editor's too; mods' commands may not use either (the mode
spec refuses them as it does the other keys the editor keeps).

## The texture browser

The browser is **a window of its own** (K shows and hides it, as does the button in the Item panel's "Textures" section and
the shelf's; it is closed the first time the editor opens, so the view's lower part is free, and then stays as it was left),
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
- **The browser's own lists.** "Show" offers "Default: Water", "Shadows", "Light (added)", "Roads (tarmac)", "Gravel and dust", "Grass", "Verges" and "Trees", made from the game's textures (by the surfaces the game's texture info gives them (the grass: every cell of the texture is grass or none); the shadows are the textures whose record draws them as shadows (byte `0x24` is 1: every shadow map, in all four shadow pictures), the light ones those whose record adds their light (byte `0x24` is 2); a thumbnail of either has a small mark ("+light over", "darkens over", shortened on a small thumbnail; the tooltip and the picked face's texture line say "adds light when laid over", "darkens when laid over": the record's byte acts only when the texture is laid over another), as the picked face's texture line has; the trees are the pictures the stages' tall tree walls are made of, trunks and foliage, found by looking at every stage's walls). They cannot be changed; "Copy to a collection of mine" makes a collection of the player's from the one shown.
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
full opacity at its corners), as one step. The section shows the face's two pictures in two boxes side by side (a box is crossed when the face has none there) and always offers the opacity (greyed, with the reason on hover, while the picked face has no picture over its own): a line saying what the picked corners show now (one value, or *mixed* lowest..highest, counting only the faces with a picture over their own; the slider starts at it, the lowest when they differ), a slider and **Set**, which gives every
picked corner (Tab picks corners; with faces selected, every corner of them) that opacity in the faces that use it;
**Fade along the picked corners**, which makes the opacity go from 0 at the first corner picked to full (255) at the last,
each picked corner taking how far along the way from the first to the last it stands (a corner beyond an end takes that
end's), so a fade over a stretch of road is made by picking a corner at its start first and one at its end last, or boxing
the corners; and **Remove picture over it**, which takes the second picture and its opacities off the selected faces. The
opacity of the fourth corner shares its byte with the face's direction flags, so it can be a few below what is asked (249 at
most). Each is one undo step. They are saved as `[[change]]` entries (`second_texture`, and `second_kind`, the face's own turn) and `[[opacity]]` entries of the
[edit list](Stage-editor-stages#the-edit-list); in a course a mod's program builds they are made by the program's mode (the connected rally's join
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
| Turn left, Turn right | A quarter turn of the picture on the face, counter-clockwise or clockwise as seen from above (the top view, z up); on a face that stands upright (a wall, an arch), as seen by someone in front of it, the front being the side its first three corners run counter-clockwise from |
| Flip along, Flip across | The picture reversed end to end along the face's longest edge, or side to side across it |
| Lay along the longest edge | The picture's right runs along the face's longest edge (a picture laid from above is laid by the face's corners again), turned the least from how it lies; a road face turned across the road is set right with it |
| Lay from above | The picture is laid from the world's x and z at the scale nearest to how it is now (4, 8, 16 or 32 pixels a metre), so faces with it join without a seam whichever way they lie. The game repeats the whole texture page from above; a picture that is a part of a bigger page (a cell of it: most of the game's textures) gets a *place of its own* on its texture (below), so it repeats inside its own cell and never shows its neighbours |
| Repeat x2, Repeat /2 | The picture repeats twice as often or half as often: a picture laid from above goes to the next scale (the game has four); otherwise the part of the picture that shows grows or shrinks, and past its own place on the page it repeats inside the place |
| Mirror across, Mirror up/down (tick boxes) | Each repeated copy of the picture is flipped against its neighbour along the picture's u (across: sideways) or along its v (up and down), so the edges meet on that axis and a picture that does not tile shows no seam; across alone keeps trees upright. The boxes show their state for the selected faces (ticked when every face's picture has it, marked "mixed" when only some do; a click on a mixed box ticks all). They show only once the picture repeats (Repeat x2). A picture that is a whole page mirrors over the page, one that is a part of a page inside its own place |
| Shift < > ^ v | Moves the part of the picture that shows by a quarter of its width or height, and a picture shifted past its place wraps round inside it |

A button that cannot work on the faces selected (Repeat x2 on a picture that is a whole page, Shift or Turn on a picture laid from above, and so on) is greyed out before the click, and hovering it gives the reason the click would be refused with; the rule is the same one.

A texture of its own may carry a **place**: four u16 (least u, least v, most u, most v, 8.8 pixels) at byte `0x30` of its 0x80-byte info record (always 0 in the game's own records, which repeat the whole page). Every renderer wraps the texture coordinates of such a texture inside the place, holding them half a texel inside so the filter never reads the neighbouring picture (the smaller mip levels still mix a little at the place's edge). A texture's record may also ask for the **mirrored repeat**: bit 0 of the u32 at byte `0x38` mirrors across (along u), bit 1 up and down (along v), each alone or both (0 in the game's own records, a plain repeat); every renderer follows it by flipping each copy of the place against its neighbour on those axes (the same rule on the GPU, GL ES and software renderers). A picture mirrored on an axis moves by two places along it where a plain one moves by one, so Shift and Repeat keep what is drawn. The record travels as it is in the extended course's `TINF`, the edit list's `[[texture]]` and a mod program's entries. Repeats are limited by the record's 255.99 pixels (a 64 pixel place repeats up to 3 times, a 128 pixel one twice).

Turning, flipping and laying along only change the corner order (the faces' looks, as ever). Laying from above, repeating and
shifting need a **texture of their own** for the faces: the same picture with another mapping or window, made like a texture added
from another stage (it is numbered from 256, after the stage's own) and shared by every face given the same placement. A stage of a
mod keeps it in its course (the extended format); the edit list of a stage of the game keeps it as a `[[texture]]` entry (the
kind of the game's texture it shows and its info record in hexadecimal), in the same undo step as the faces' looks; the stage then
loads in the extended course format (the Format line lists why). A texture holds its picture's coordinates in 8.8 pixels up to 255.99 pixels, so a 256 pixel picture
can be zoomed into and moved inside but not repeated by Repeat x2 (that is what Lay from above is for; a smaller picture repeats up to
256 pixels); the button then says so. The table has room for 1024 textures: when it is full the button says so. A face whose picture is laid from the world does not turn or flip (the corners decide nothing):
Lay along the longest edge puts it back to the corners' layout first. In a course a mod's program builds (the connected rally's join editor) the Picture section makes *Texture of faces* entries of the mode's document (with `order`, `second_order` and, for a picture laid another way, a `record`) and the click on a texture of the game's list that the course's table lacks makes a *Texture added to the course's table* entry; the course built again carries them in its table past the first 256 (the course's own entries lay a kind's picture another way by a record of their own), and the texture is then chosen as on any stage (new faces and walls get it). The mode must take texture edits (the join editor does); another mode that does not refuses the section with that reason.

### Light shafts

The game's "god rays" (stage 22, Isle of Man 2, near Ballagyr: faces 40110, 40161, 40162 and 40229) are leaning faces about 7 m wide and
15 m tall that have **no picture of their own**. Their second picture (the one laid over) is TX0736's first cell, grey streaks whose texture record
adds its light to what lies beneath (byte `0x24` is 2: [Object and texture tables](Object-and-texture-tables)); the opacity at their corners
fades from 0 at the foot to about three fifths at the top; their type byte has bit 3 set and their switches are `0xC2` (not driven on).

The Item panel's **Face** section has a **Light shaft** button that makes the selected faces such shafts in one undo step: the first picture is taken
off, the picture over is the texture chosen in the browser if its record adds light (else the game's own, TX0736, added to the stage's table from
a stage that has it if the table lacks it; the button says so when the game has no such texture), the opacity goes from clear at the lowest
corners to 153 of 255 at the highest, the face is not driven on (the switches are the game's), and the picture is laid with its streaks along the
face's height. Draw the face first (the New face tool, leaning, a few metres wide and tall); a face with no height and a triangle are refused. The browser's "Default: Light (added)"
list shows the other textures that add light. In a mod's mode that takes whole looks (host edit `LOOKS`, as the connected rally's join editor
does) the shafts are entries of the mode's document; a course whose table lacks the shaft texture gets it by the mode first, and the shafts are
made once the course is built again with it.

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

**What is saved.** "Save the stage" writes the course in the game's own (plain) format whenever the stage fits it, and in the
[extended course format](Course-files#the-extended-course-format) only when something needs it, whatever format the file had
when it was opened. The **Format** line under the shelf's Save button says which now ("Original format", or "Extended format: N
reasons"); open it for the reasons, each with what it is, how many faces or textures, a **Show it** button (selects the faces and
looks at them) and what to do to drop it. What needs the extended format: faces using a texture numbered 256 or on (the
table's kinds up to the highest used go with it, and the frames of the animations among them, with their pictures, records and
tints), lines naming such a texture, and the carried textures' own traits (a place, a mirrored repeat, an info record of their
own, a picture of the stage's own, an animation, a tint), the object slots and picture skins the stage sets, and faces that carry
**picture corners of their own** (a face a builder cut out of a tile, which shows its part of the tile's picture with no texture of
its own for the cut: the reason says how many faces and *Show it* selects them; taking the corners away, which the editor has no
button for yet, shows the faces with their texture's whole picture again). Textures added
to the table but not used by any face are not kept in the original format. The edit list of a game stage carries such a texture
as a `[[texture]]` entry (a kind and a record) and the stage the game loads from it is in the original format when none of the
reasons holds; a list that names a texture the stage's table and its own entries lack is refused when saved with that reason.
The game reads either format from a stage's `cdat00c`; a file of the extended format that is not whole is
refused with the reason (the mod is refused at start, as for any course that is not one the game can run).

## The scene made again

Some edits cannot be shown by changing the stage's tables in place: faces added or deleted, objects taken
away or put back, a face moved into another cell. The panel then says so, and about a second after the last
edit (or at once with R, with nothing picked, or the button) the editor loads the stage again, with the edits in its course, and goes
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
