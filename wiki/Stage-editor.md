# Stage editor

*Category: Getting started*

The stage editor opens one of the game's stages with the car on the start line, a free camera and
no race: no clock, no computer drivers, no results, and none of the race's HUD (countdown, clock,
gauges, map). You pick faces of the stage with the mouse or a gamepad, read what they are, take them
away or put them back, move them (or a single corner), and save the changes into a [mod](Mods) as an
edit list. The stage with that mod switched on loads with those faces gone and those points moved;
with the mod off, or with no mod, it loads as the game has it, byte for byte.

The editor's steps so far are taking faces away and moving faces and corners. Adding faces, textures
and surface kinds, and new stages come in later steps. The editor is part of the builds that have the
[debug window](The-debug-window) (the 64-bit desktop builds: it draws its panel with the same
toolkit); the advanced page has no stage editor row on the handheld, the phones, the web build and
the 32-bit Windows build.

## Opening it

Options, Advanced, the second part: the last row, "stage editor". Its value is the stage's number
(the courses the game has; the left and right keys step through them) and Enter opens it. The stage
loads as for a race, with its loading picture, then the editor draws it.

Escape, or the Close button, leaves for the menus. Nothing is saved on leaving: the panel's
button saves.

## Flying

| Input | Does |
| --- | --- |
| W A S D | Fly forward, left, back, right along the way the camera looks |
| E, Q | Up, down |
| Shift | Four times faster |
| `[`, `]` | Slower, faster (5, 15, 40, 100, 300 units a second) |
| Right mouse button held, mouse moved | Turn the camera |
| C, or the panel's button | Put the camera behind the car again |

A unit is a metre of the stage.

### Gamepad

With a gamepad connected a cross is drawn at the middle of the screen: it is the cursor.

| Pad | Does |
| --- | --- |
| Left stick | Fly forward / back and sideways |
| Right stick | Turn the camera |
| Right / left trigger | Up / down |
| A | Pick the face (in the corner mode, the corner) under the cross |
| X | The next face under the cross |
| B | Take the face away, or put it back |
| Y | The move tool's mode: faces selected / one corner |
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

Several faces may lie along the line of sight: Tab (or the panel's button) steps to the next one,
farther along it. Objects are picked within a small sphere about where they stand. Shift+click adds
the face under the cursor to the selection (or takes it out again): the move tool moves all of the
selected faces.

## Taking faces away

Delete, or the panel's "Take away" button, takes the picked face away: it disappears from the
stage at once and is drawn as a faint blue wireframe, a ghost, which can be clicked and put back
with the same key or button. The ghosts can be hidden with the checkbox. Ctrl+Z undoes and Ctrl+Y
redoes, any number of steps.

Only drawn faces (ground, road, walls, fences) are taken away. Objects, checkpoints, cameras, lamps
and sound spots are picked and described, and can be moved (an object's marker has one point), but
not taken away.

## Moving

The move tool moves the points of what is chosen. The course's points are **shared**: a point is a
place that the faces which meet at it all use, so moving a face moves its corners, and every other
face that has one of those corners goes with them. The panel counts those faces and lists their numbers
("faces that follow"), and they are outlined in orange in the scene, so nothing moves without
being shown. (A ground point raised raises all the ground that meets at it: that is how the course is
built, one point for the faces that meet there. A corner a face shares with others cannot be moved for that
face alone.)

- **Faces selected** (default): all the corner points of the selected faces move together. The
  handle sits at the middle of the box they fill.
- **One corner**: pick a face, then one of its corners (click the small square at the corner, or
  its radio button in the panel). Only that point moves, and with it every face that uses it.

The handle has three axes, red x, green y (up) and blue z. Drag an axis with the left mouse button:
the points follow the mouse along it as you drag, as the line of sight allows (an axis that points
at the camera cannot be dragged: turn the view); letting go makes the drag one step. Escape or the
right button gives a drag up. "Snap drags to the step" rounds a drag to a multiple of the step.

For exact moves, the arrow keys nudge by the **step** (the panel's field, in units, 0.5 at first):
Left / Right along x, Down / Up along z, Page Down / Page Up along y; Shift makes it ten steps. The
panel's x-, x+, y-, y+, z-, z+ buttons do the same. The directions are the course's own axes, the
panel shows the place of the point (x, y up, z). Each nudge is one step, and Ctrl+Z / Ctrl+Y undo
and redo moves with the rest. A point moved back to where the stage has it leaves the list.

A face moved far from where it was is drawn from the place of its first corner's cell as the
stage is loaded: while the editor shows it live the cells are the stage's own, so a face that was
taken a whole cell (32 units) or more may be hidden early in the editor's view; saved and raced, the
stage rebuilds its cells from the moved points and shows it right.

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
a wall too.) The editor does not run physics, so its own view does not show it; race the stage with the mod on.

## Saving

The panel's "Mod" field names the folder `mods/<name>/` the edits are saved into: the mod that
already holds an edit list of this stage (if one is in force), else `stage_edits`. "Save into the
mod" writes the stage's edit list there. A folder that is not there is made, with a `mod.toml`; a
new mod is off until it is switched on on the advanced page (and, like every mod, counts from the
next start). A mod that is a `.zip` is refused: archives are read, never written. The list is the
whole of the stage's edits, so a face put back after an earlier save disappears from the file at the
next save, and a list with nothing in it removes the file.

If several mods hold an edit list for the same stage they are all applied, in the mods' order,
as long as no two of them change the same thing: every face number and point number is the stage
file's own, so lists that touch different faces and points give the same stage whichever comes
first. A mod whose list takes away a face, or moves a point, that an earlier mod's list already
does is **refused whole** at start, with the reason on the Mods page and in the Console ("its edit
list of stage 41 and the mod a's both take away face 12 ..."): there is no silent first-wins. The
editor itself starts from the list of the one mod it saves into.

## The edit list

`srclvls/levelNN/cdat00c.edit.toml` in the mod (`NN` the stage's two digits), beside where the
stage's own course file is read from:

```toml
format = 1
stage = 41

[[remove]]
face = 40775
kind = 8

[[move]]
point = 8123
from = [99877888, 3247276, 90234880]
to = [99877888, 3378348, 90234880]
```

`face` is the face's number in the course file (as the game or the mod's own `cdat00c` holds it),
`kind` its first byte, which is how the list refuses a stage it was not written for: a face that is
not there, whose first byte differs, or that is not a drawn face refuses the whole list, and the
stage does not load (the game goes back to the menus and the reason is in `rc2k.log`). `point` is a
point's number in the course file and `from` its place there (x, y, z as the file's 16.16 whole
numbers: 65536 is one unit, y is up, x and z may be negative), the same kind of check: a point that
is not there, or not at `from`, refuses the list. `to` is where it goes. A list with `[[move]]` only,
or `[[remove]]` only, is as good. The file is
in the course area of a mod, so it counts in the mod's fingerprint: a replay made with it is played
back only with the same edit.

The list is applied as the course file is read, before the game takes it apart: the points are
moved, the faces taken out, the cells' records rebuilt (a face belongs to the cell of its first
corner, a point to its own) and the faces' and points' numbers made anew, so the route's markers keep
to their faces. A stage with no list is not touched.

Code: `rc2k_core/src/stage_edit/` (the rules: the course file in lists, the edit list, undo and redo,
several mods' lists put together (`merge`), the move handle's geometry (`handle`), the gamepad's
mapping (`pad`), the words, picking and the view's projection), `src/mods/` (reads the mods' lists at
start), `src/editor/` (`load`: applying the list as a stage loads;
`run`: opening it and the loop; `panel`: the panel and the overlay; `save`: writing into the mod).
