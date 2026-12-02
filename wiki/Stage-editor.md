# Stage editor

*Category: Getting started*

The stage editor opens one of the game's stages with the car on the start line, a free camera and
no race: no clock, no computer drivers, no results. You pick faces of the stage with the mouse,
read what they are, take them away or put them back, and save the changes into a [mod](Mods) as an
edit list. The stage with that mod switched on loads with those faces gone; with the mod off, or
with no mod, it loads as the game has it, byte for byte.

This is the editor's first step: taking faces away. Moving them, adding faces, textures and
surface kinds, and new stages come in later steps. The editor is part of the builds that have the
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

A unit is a metre of the stage. The pad is not used by this step.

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
farther along it. Objects are picked within a small sphere about where they stand.

## Taking faces away

Delete, or the panel's "Take away" button, takes the picked face away: it disappears from the
stage at once and is drawn as a faint blue wireframe, a ghost, which can be clicked and put back
with the same key or button. The ghosts can be hidden with the checkbox. Ctrl+Z undoes and Ctrl+Y
redoes, any number of steps.

Only drawn faces (ground, road, walls, fences) are taken away in this step. Objects, checkpoints,
cameras, lamps and sound spots are picked and described but not edited.

## Saving

The panel's "Mod" field names the folder `mods/<name>/` the edits are saved into: the mod that
already holds an edit list of this stage (if one is in force), else `stage_edits`. "Save into the
mod" writes the stage's edit list there. A folder that is not there is made, with a `mod.toml`; a
new mod is off until it is switched on on the advanced page (and, like every mod, counts from the
next start). A mod that is a `.zip` is refused: archives are read, never written. The list is the
whole of the stage's edits, so a face put back after an earlier save disappears from the file at the
next save, and a list with nothing in it removes the file.

If several mods hold an edit list for the same stage, the first in the mods' order is read, as for
any file; the others' are ignored.

## The edit list

`srclvls/levelNN/cdat00c.edit.toml` in the mod (`NN` the stage's two digits), beside where the
stage's own course file is read from:

```toml
format = 1
stage = 41

[[remove]]
face = 40775
kind = 8
```

`face` is the face's number in the course file (as the game or the mod's own `cdat00c` holds it),
`kind` its first byte, which is how the list refuses a stage it was not written for: a face that is
not there, whose first byte differs, or that is not a drawn face refuses the whole list, and the
stage does not load (the game goes back to the menus and the reason is in `rc2k.log`). The file is
in the course area of a mod, so it counts in the mod's fingerprint: a replay made with it is played
back only with the same edit.

The list is applied as the course file is read, before the game takes it apart: the faces are taken
out, the cells' records rebuilt and the faces' and points' numbers made anew, so the route's
markers keep to their faces. A stage with no list is not touched.

Code: `rc2k_core/src/stage_edit/` (the rules: the course file in lists, the edit list, undo and redo,
the words, picking and the view's projection), `src/editor/` (`load`: applying the list as a stage loads;
`run`: opening it and the loop; `panel`: the panel and the overlay; `save`: writing into the mod).
